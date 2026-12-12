// The Loudio Bar on GNOME. A normal window cannot stay above the others on
// Wayland, so the Bar is drawn by the shell itself, and Loudio tells it what to
// show over D-Bus. extension.js loads this file.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const BUS_NAME = 'io.github.sudsarkar13.Loudio';
const OBJECT_PATH = '/io/github/sudsarkar13/Loudio';
const INTERFACE = 'io.github.sudsarkar13.Loudio.Bar';

const INTERFACE_XML = `
<node>
  <interface name="${INTERFACE}">
    <method name="GetState">
      <arg type="s" direction="out"/><arg type="b" direction="out"/><arg type="s" direction="out"/>
      <arg type="s" direction="out"/><arg type="b" direction="out"/><arg type="b" direction="out"/>
      <arg type="b" direction="out"/>
    </method>
    <method name="ToggleDictation"/>
    <method name="ToggleNotes"/>
    <method name="PasteLast"/>
    <method name="Attach"/>
    <method name="Detach"/>
    <signal name="Changed">
      <arg type="s"/><arg type="b"/><arg type="s"/><arg type="s"/><arg type="b"/><arg type="b"/><arg type="b"/>
    </signal>
    <signal name="Level"><arg type="d"/></signal>
  </interface>
</node>`;

const BarProxy = Gio.DBusProxy.makeProxyWrapper(INTERFACE_XML);

// What Loudio asks the shell in return: the text around the cursor.
const CONTEXT_PATH = '/io/github/sudsarkar13/LoudioBar';
const CONTEXT_XML = `
<node>
  <interface name="io.github.sudsarkar13.LoudioBar">
    <method name="AroundCursor">
      <arg type="b" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/>
    </method>
  </interface>
</node>`;
// Enough to tell how the sentence goes on, and no more.
const BEFORE_CHARS = 400;
const AFTER_CHARS = 40;

const LEVEL_BARS = 9;
// The Bar sits this far above the bottom edge, so pointing at it does not
// bring up a hidden dock instead.
const LIFT = 12;
const CLOSE_DELAY_MS = 150;
// The Bar's motion, as on macOS: the panel pops in with a little give, and goes
// back more quickly than it came; the dash grows back in.
const POP_MS = 200;
const FADE_MS = 140;
const APPEAR_MS = 220;
// Opacity comes up faster than the panel rises, and the dash gives way quickly,
// so there is no moment with neither on screen.
const POP_FADE_MS = 110;
const DASH_AWAY_MS = 80;

/** Brings `actor` in: it fades up from a little below and settles with a small overshoot. */
function popIn(actor) {
    actor.remove_all_transitions();
    actor.set_pivot_point(0.5, 1);
    // Coming back while it is still going out: carry on from where it is.
    if (!actor.visible) {
        actor.set({opacity: 0, translation_y: 6, scale_x: 0.92, scale_y: 0.92});
        actor.visible = true;
    }
    actor.ease({
        opacity: 255,
        duration: POP_FADE_MS,
        mode: Clutter.AnimationMode.EASE_OUT_QUAD,
    });
    actor.ease({
        translation_y: 0,
        scale_x: 1,
        scale_y: 1,
        duration: POP_MS,
        mode: Clutter.AnimationMode.EASE_OUT_BACK,
    });
}

/** Takes `actor` away, then hides it and calls `done`. */
function fadeOut(actor, done) {
    actor.remove_all_transitions();
    actor.set_pivot_point(0.5, 1);
    actor.ease({
        opacity: 0,
        translation_y: 4,
        scale_x: 0.96,
        scale_y: 0.96,
        duration: FADE_MS,
        mode: Clutter.AnimationMode.EASE_IN_QUAD,
        onComplete: () => {
            actor.visible = false;
            actor.set({opacity: 255, translation_y: 0, scale_x: 1, scale_y: 1});
            done();
        },
    });
}

/** The level, 0 to 1, shaped so quiet speech still moves the bars. */
function shape(level) {
    return Math.min(1, Math.sqrt(Math.max(0, level)) * 1.4);
}

function icon(name, size) {
    return new St.Icon({icon_name: name, icon_size: size});
}

function escapeMarkup(text) {
    return GLib.markup_escape_text(text, -1);
}

/**
 * The text around the cursor, as the focused app tells input methods: whether
 * it is known, what is before and what is after. Never a password field's.
 */
function aroundCursor() {
    const method = Main.inputMethod;
    const text = method._surroundingText;
    if (text === null || text === undefined ||
        method.content_purpose === Clutter.InputContentPurpose.PASSWORD ||
        method.content_purpose === Clutter.InputContentPurpose.PIN ||
        method.content_hints & Clutter.InputContentHintFlags.HIDDEN_TEXT)
        return [false, '', ''];
    // Positions count characters, not the units of a JavaScript string.
    const chars = Array.from(text);
    const start = Math.min(method._surroundingTextCursor, method._surroundingTextAnchor);
    const end = Math.max(method._surroundingTextCursor, method._surroundingTextAnchor);
    return [
        true,
        chars.slice(Math.max(0, start - BEFORE_CHARS), start).join(''),
        chars.slice(end, end + AFTER_CHARS).join(''),
    ];
}

/** The dock's actors, if there is one: it sits where the Bar does. */
function docks() {
    return Main.layoutManager.uiGroup.get_children()
        .filter(actor => actor.name === 'dashtodockContainer');
}

export class Bar {
    constructor() {
        this._now = {
            state: 'idle',
            locked: false,
            message: '',
            key: '',
            notes: false,
            enabled: false,
            always: false,
        };
        this._proxy = null;
        this._signalIds = [];
        this._open = false;
        this._closeTimer = 0;
        this._placeTimer = 0;
        this._dotsTimer = 0;
        this._dotStep = 0;
        this._heights = new Array(LEVEL_BARS).fill(0.12);
        this._destroyed = false;

        this._build();
        Main.layoutManager.addChrome(this._root, {trackFullscreen: true});
        this._monitorsId = Main.layoutManager.connect('monitors-changed', () => this._place());
        this._context = Gio.DBusExportedObject.wrapJSObject(CONTEXT_XML, this);
        this._context.export(Gio.DBus.session, CONTEXT_PATH);
        this._dockIds = [];
        this._watchDocks();
        // The dock is made again when its settings change.
        this._groupId = Main.layoutManager.uiGroup.connect('child-added', () => this._watchDocks());
        this._render();

        this._watchId = Gio.bus_watch_name(
            Gio.BusType.SESSION,
            BUS_NAME,
            Gio.BusNameWatcherFlags.NONE,
            () => this._connect(),
            () => this._disconnect());
    }

    _build() {
        this._root = new St.BoxLayout({
            vertical: true,
            reactive: true,
            track_hover: true,
            visible: false,
        });
        this._root.connect('notify::hover', () => this._onHover());
        this._root.connect('notify::allocation', () => this._place());

        // Opened by pointing at the dash: what to press, and what each does.
        this._panel = new St.BoxLayout({
            vertical: true,
            style_class: 'loudio-panel',
            x_align: Clutter.ActorAlign.CENTER,
            y_align: Clutter.ActorAlign.END,
            x_expand: true,
            y_expand: true,
        });
        this._hint = new St.Label({
            style_class: 'loudio-hint',
            x_align: Clutter.ActorAlign.CENTER,
        });
        const actions = new St.BoxLayout({
            style_class: 'loudio-actions',
            x_align: Clutter.ActorAlign.CENTER,
        });
        this._micButton = this._button('audio-input-microphone-symbolic', 18, 'loudio-button-mic');
        this._micButton.connect('clicked', () => this._call('ToggleDictationRemote'));
        this._notesButton = this._button('document-edit-symbolic', 16);
        this._notesButton.connect('clicked', () => this._call('ToggleNotesRemote'));
        this._pasteButton = this._button('edit-paste-symbolic', 16);
        this._pasteButton.connect('clicked', () => this._call('PasteLastRemote'));
        actions.add_child(this._micButton);
        actions.add_child(this._notesButton);
        actions.add_child(this._pasteButton);
        this._panel.add_child(this._hint);
        this._panel.add_child(actions);

        // What dictation is doing: listening, working, done or failed.
        this._pill = new St.Button({
            style_class: 'loudio-pill',
            can_focus: false,
            reactive: false,
            x_align: Clutter.ActorAlign.CENTER,
        });
        const inside = new St.BoxLayout({style_class: 'loudio-pill-inside'});
        this._levels = new St.BoxLayout({
            style_class: 'loudio-levels',
            y_align: Clutter.ActorAlign.CENTER,
        });
        this._bars = [];
        for (let index = 0; index < LEVEL_BARS; index++) {
            const bar = new St.Widget({style_class: 'loudio-level'});
            bar.set_pivot_point(0.5, 0.5);
            bar.scale_y = this._heights[index];
            this._bars.push(bar);
            this._levels.add_child(bar);
        }
        this._dots = new St.BoxLayout({
            style_class: 'loudio-dots',
            y_align: Clutter.ActorAlign.CENTER,
        });
        this._dotWidgets = [];
        for (let index = 0; index < 3; index++) {
            const dot = new St.Widget({style_class: 'loudio-dot'});
            this._dotWidgets.push(dot);
            this._dots.add_child(dot);
        }
        this._text = new St.Label({y_align: Clutter.ActorAlign.CENTER});
        inside.add_child(this._levels);
        inside.add_child(this._dots);
        inside.add_child(this._text);
        this._pill.set_child(inside);
        this._pill.connect('clicked', () => this._call('ToggleDictationRemote'));

        // At rest: a thin dash, with a larger area around it to point at.
        this._dashArea = new St.BoxLayout({
            vertical: true,
            style_class: 'loudio-dash-area',
            x_align: Clutter.ActorAlign.CENTER,
            y_align: Clutter.ActorAlign.END,
            x_expand: true,
            y_expand: true,
        });
        this._dash = new St.Widget({
            style_class: 'loudio-dash',
            x_align: Clutter.ActorAlign.CENTER,
        });
        this._dashArea.add_child(this._dash);

        // The panel takes the dash's place, resting on the same line, so the two
        // share one cell and the pointer stays over the Bar while it opens.
        this._rest = new St.Widget({layout_manager: new Clutter.BinLayout()});
        this._rest.add_child(this._dashArea);
        this._rest.add_child(this._panel);

        this._root.add_child(this._pill);
        this._root.add_child(this._rest);
    }

    _button(iconName, size, extraClass = '') {
        return new St.Button({
            style_class: `loudio-button ${extraClass}`.trim(),
            child: icon(iconName, size),
            can_focus: false,
            reactive: true,
            track_hover: true,
        });
    }

    _call(method) {
        try {
            this._proxy?.[method](() => {});
        } catch (error) {
            console.error(`Loudio Bar: ${method} failed: ${error}`);
        }
    }

    _connect() {
        new BarProxy(Gio.DBus.session, BUS_NAME, OBJECT_PATH, (proxy, error) => {
            if (error || this._destroyed) {
                if (error)
                    console.error(`Loudio Bar: could not reach Loudio: ${error}`);
                return;
            }
            this._proxy = proxy;
            this._signalIds.push(proxy.connectSignal('Changed', (_proxy, _sender, args) => {
                this._set(args);
            }));
            this._signalIds.push(proxy.connectSignal('Level', (_proxy, _sender, [value]) => {
                this._onLevel(value);
            }));
            proxy.AttachRemote(() => {});
            proxy.GetStateRemote((result, failure) => {
                if (!failure && result)
                    this._set(result);
            });
        });
    }

    _disconnect() {
        if (this._proxy) {
            for (const id of this._signalIds)
                this._proxy.disconnectSignal(id);
        }
        this._signalIds = [];
        this._proxy = null;
        this._open = false;
        this._render();
    }

    _set([state, locked, message, key, notes, enabled, always]) {
        this._now = {state, locked, message, key, notes, enabled, always};
        if (state !== 'listening')
            this._resetLevels();
        this._render();
    }

    _resetLevels() {
        this._heights.fill(0.12);
        this._bars.forEach(bar => (bar.scale_y = 0.12));
    }

    _onLevel(value) {
        if (this._now.state !== 'listening')
            return;
        const level = shape(value);
        const middle = Math.floor(LEVEL_BARS / 2);
        for (let index = 0; index < LEVEL_BARS; index++) {
            const distance = Math.abs(index - middle);
            const target = Math.max(0.12, level * (1 - distance * 0.13));
            this._heights[index] = this._heights[index] * 0.45 + target * 0.55;
            this._bars[index].scale_y = this._heights[index];
        }
    }

    _onHover() {
        if (this._root.hover) {
            this._cancelClose();
            if (!this._open) {
                this._open = true;
                this._render();
            }
        } else {
            this._cancelClose();
            this._closeTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, CLOSE_DELAY_MS, () => {
                this._closeTimer = 0;
                this._open = false;
                this._render();
                return GLib.SOURCE_REMOVE;
            });
        }
    }

    _cancelClose() {
        if (this._closeTimer) {
            GLib.source_remove(this._closeTimer);
            this._closeTimer = 0;
        }
    }

    _render() {
        const now = this._now;
        const connected = this._proxy !== null && now.enabled;
        const active = ['listening', 'working', 'done', 'error'].includes(now.state);
        const showPill = connected && active;
        const showPanel = connected && !active && now.always && this._open;
        const showDash = connected && !active && now.always;

        this._show(this._pill, showPill);
        this._show(this._panel, showPanel);
        // The dash's area stays, so the pointer never leaves it; only the dash
        // itself gives way to the panel and comes back.
        this._dashArea.visible = showDash;
        this._showDash(showDash && !showPanel);
        this._updateRoot();

        this._dash.style_class = now.notes ? 'loudio-dash loudio-dash-notes' : 'loudio-dash';

        if (showPanel) {
            const key = escapeMarkup(now.key || 'the shortcut');
            this._hint.clutter_text.set_markup(`Click or hold <b>${key}</b> to dictate`);
            this._notesButton.child = icon(
                now.notes ? 'media-playback-stop-symbolic' : 'document-edit-symbolic',
                now.notes ? 14 : 16);
            this._notesButton.style_class = now.notes ?
                'loudio-button loudio-button-notes-on' : 'loudio-button';
        }

        if (showPill) {
            const listening = now.state === 'listening';
            const working = now.state === 'working';
            this._pill.style_class = `loudio-pill loudio-pill-${now.state}`;
            this._pill.reactive = listening && now.locked;
            this._levels.visible = listening;
            this._dots.visible = working;
            this._text.text = this._label(now);
        }

        if (showPill && now.state === 'working')
            this._startDots();
        else
            this._stopDots();

        this._place();
        // The size can settle a moment after the widgets change.
        this._placeSoon();
    }

    /** Shows or hides `actor` with its motion; does nothing if it already is. */
    _show(actor, shown) {
        if (actor._shown === shown)
            return;
        actor._shown = shown;
        if (shown)
            popIn(actor);
        else if (actor.visible)
            fadeOut(actor, () => this._updateRoot());
        else
            actor.visible = false;
    }

    /** The dash grows back in when it returns, and fades while the panel is open. */
    _showDash(shown) {
        if (this._dashShown === shown)
            return;
        this._dashShown = shown;
        this._dash.remove_all_transitions();
        this._dash.set_pivot_point(0.5, 0.5);
        if (shown) {
            this._dash.set({opacity: 0, scale_x: 0.6});
            this._dash.ease({
                opacity: 255,
                scale_x: 1,
                duration: APPEAR_MS,
                mode: Clutter.AnimationMode.EASE_OUT_QUAD,
            });
        } else {
            this._dash.ease({
                opacity: 0,
                duration: DASH_AWAY_MS,
                mode: Clutter.AnimationMode.EASE_OUT_QUAD,
            });
        }
    }

    /** The Bar is on screen while any part of it is, including one on its way out. */
    _updateRoot() {
        if (this._destroyed || !this._root)
            return;
        this._root.visible = this._pill.visible || this._panel.visible || this._dashArea.visible;
        this._place();
        this._placeSoon();
    }

    _placeSoon() {
        if (this._placeTimer)
            GLib.source_remove(this._placeTimer);
        this._placeTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 40, () => {
            this._placeTimer = 0;
            this._place();
            return GLib.SOURCE_REMOVE;
        });
    }

    _label(now) {
        switch (now.state) {
        case 'done':
            return now.message || 'Typed';
        case 'error':
            return now.message || 'Something went wrong';
        case 'working':
            return now.message || 'Working…';
        default:
            return now.locked ? 'Listening · click to finish' : 'Listening';
        }
    }

    _startDots() {
        if (this._dotsTimer)
            return;
        this._dotsTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 170, () => {
            this._dotStep = (this._dotStep + 1) % 3;
            this._dotWidgets.forEach((dot, index) => {
                dot.opacity = index === this._dotStep ? 255 : 90;
            });
            return GLib.SOURCE_CONTINUE;
        });
    }

    _stopDots() {
        if (this._dotsTimer) {
            GLib.source_remove(this._dotsTimer);
            this._dotsTimer = 0;
        }
    }

    /** Asked by Loudio as it types; no one else is told. */
    AroundCursorAsync(_params, invocation) {
        const around = invocation.get_sender() === this._proxy?.g_name_owner ?
            aroundCursor() : [false, '', ''];
        invocation.return_value(new GLib.Variant('(bss)', around));
    }

    _watchDocks() {
        for (const [dock, id] of this._dockIds)
            dock.disconnect(id);
        this._dockIds = docks().map(dock =>
            [dock, dock.connect('notify::allocation', () => this._place())]);
        for (const entry of this._dockIds) {
            const [dock] = entry;
            dock.connectObject('destroy', () => {
                this._dockIds = this._dockIds.filter(other => other !== entry);
            }, this);
        }
    }

    /** How far the dock reaches up from the bottom of `monitor` now; it slides in and out. */
    _dockHeight(monitor) {
        const bottom = monitor.y + monitor.height;
        const middle = monitor.x + monitor.width / 2;
        let height = 0;
        for (const dock of docks()) {
            if (!dock.visible)
                continue;
            const [x, y] = dock.get_transformed_position();
            const [width, tall] = dock.get_transformed_size();
            const atBottom = y > monitor.y + monitor.height / 2 && y < bottom && y + tall >= bottom - 1;
            if (atBottom && x < middle && x + width > middle)
                height = Math.max(height, bottom - y);
        }
        return height;
    }

    _place() {
        const monitor = Main.layoutManager.primaryMonitor;
        if (!monitor || !this._root.visible)
            return;
        const [, width] = this._root.get_preferred_width(-1);
        const [, height] = this._root.get_preferred_height(width);
        const x = Math.round(monitor.x + (monitor.width - width) / 2);
        const y = Math.round(monitor.y + monitor.height - this._dockHeight(monitor) - height - LIFT);
        // Moving changes the allocation, which asks to be placed again.
        if (x !== this._root.x || y !== this._root.y)
            this._root.set_position(x, y);
    }

    destroy() {
        this._destroyed = true;
        if (this._watchId)
            Gio.bus_unwatch_name(this._watchId);
        this._watchId = 0;
        this._call('DetachRemote');
        // The shell may already have taken its widgets down: touch none of them.
        if (this._proxy) {
            for (const id of this._signalIds)
                this._proxy.disconnectSignal(id);
        }
        this._signalIds = [];
        this._proxy = null;
        this._cancelClose();
        this._stopDots();
        if (this._placeTimer)
            GLib.source_remove(this._placeTimer);
        this._placeTimer = 0;
        this._context.unexport();
        try {
            Main.layoutManager.uiGroup.disconnect(this._groupId);
            for (const [dock, id] of this._dockIds) {
                dock.disconnect(id);
                dock.disconnectObject(this);
            }
        } catch (_error) {
            // The shell has already taken its widgets down.
        }
        this._dockIds = [];
        try {
            if (this._monitorsId)
                Main.layoutManager.disconnect(this._monitorsId);
        } catch (_error) {
            // As above.
        }
        this._monitorsId = 0;
        try {
            Main.layoutManager.removeChrome(this._root);
            this._root.destroy();
        } catch (_error) {
            // The shell has already taken its widgets down.
        }
        this._root = null;
    }
}
