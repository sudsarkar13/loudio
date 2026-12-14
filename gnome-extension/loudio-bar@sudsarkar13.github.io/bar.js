// The Loudio Bar on GNOME. A normal window cannot stay above the others on
// Wayland, so the Bar is drawn by the shell itself, and Loudio tells it what to
// show over D-Bus. extension.js loads this file.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Graphene from 'gi://Graphene';
import Meta from 'gi://Meta';
import Pango from 'gi://Pango';
import Shell from 'gi://Shell';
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
    <method name="Cancel"/>
    <method name="KeyUp"/>
    <method name="ToggleNotes"/>
    <method name="PasteLast"/>
    <method name="FixLearned"/>
    <method name="TakeNotes"/>
    <method name="Attach"/>
    <method name="Detach"/>
    <signal name="Changed">
      <arg type="s"/><arg type="b"/><arg type="s"/><arg type="s"/><arg type="b"/><arg type="b"/><arg type="b"/>
    </signal>
    <signal name="Level"><arg type="d"/></signal>
    <signal name="Learned">
      <arg type="s"/><arg type="s"/><arg type="b"/><arg type="s"/><arg type="a(su)"/>
    </signal>
    <signal name="Tip"><arg type="s"/></signal>
    <signal name="Offer"><arg type="s"/></signal>
  </interface>
</node>`;

const BarProxy = Gio.DBusProxy.makeProxyWrapper(INTERFACE_XML);

// What Loudio asks the shell in return: the text of the field and what is
// selected, whether it is a password, to type into one, to put a fixed word in
// place, whether the app in use is a terminal, to have a text
// ready for one to paste, and whether anything was done since Loudio typed.
const CONTEXT_PATH = '/io/github/sudsarkar13/LoudioBar';
const CONTEXT_XML = `
<node>
  <interface name="io.github.sudsarkar13.LoudioBar">
    <method name="Field">
      <arg type="b" direction="out"/><arg type="s" direction="out"/>
      <arg type="u" direction="out"/><arg type="u" direction="out"/>
    </method>
    <method name="InPassword">
      <arg type="b" direction="out"/>
    </method>
    <method name="TypePassword">
      <arg type="s" direction="in"/><arg type="b" direction="out"/>
    </method>
    <method name="Replace">
      <arg type="u" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/>
      <arg type="b" direction="out"/>
    </method>
    <method name="Terminal">
      <arg type="u" direction="out"/>
    </method>
    <method name="SelectForTerminal">
      <arg type="s" direction="in"/><arg type="b" direction="out"/>
    </method>
    <method name="Typed"/>
    <method name="Untouched">
      <arg type="b" direction="out"/>
    </method>
    <method name="TypedHere">
      <arg type="b" direction="out"/>
    </method>
  </interface>
</node>`;
// The keys Loudio pastes with have all arrived by then.
const TYPED_SETTLES_MS = 60;
// A dictation started later than this begins afresh.
const TYPED_LASTS_MS = 180000;
// The key that starts a dictation is pressed this shortly before Loudio asks.
const START_KEY_MS = 400;

// While the dictation key is held, how often to look for what hides its release.
const KEY_CHECK_MS = 100;
// A dictation starts this soon after its key is pressed, if a key started it.
const KEY_STARTS_MS = 1000;
const MODIFIERS = Clutter.ModifierType.SHIFT_MASK | Clutter.ModifierType.CONTROL_MASK |
    Clutter.ModifierType.MOD1_MASK | Clutter.ModifierType.SUPER_MASK | Clutter.ModifierType.MOD4_MASK;
// The kernel's number for an unknown key, which no app does anything with.
const UNKNOWN_KEY = 240;
// Everywhere but the lock and login screens: GNOME gives an app's shortcut to
// ordinary windows only, not to the overview, the window switcher or a menu.
const KEY_MODES = Shell.ActionMode.ALL & ~(Shell.ActionMode.LOCK_SCREEN |
    Shell.ActionMode.UNLOCK_SCREEN | Shell.ActionMode.LOGIN_SCREEN);

const LEVEL_BARS = 9;
// The Bar sits this far above the bottom edge, so pointing at it does not
// bring up a hidden dock instead.
const LIFT = 12;
const CLOSE_DELAY_MS = 60;
// How long a card above the Bar stays unless closed; longer while pointed at.
const LEARNED_FOR_MS = 15000;
const TIP_FOR_MS = 8000;
// Not for the whole call: the call's own buttons are often underneath.
const OFFER_FOR_MS = 30000;
// Of the dictation, the card shows about this much around the fix.
const CARD_CHARS = 220;
// The Bar's motion is the one in app/globals.css, curve for curve.
const OUT = [0.2, 0.8, 0.2, 1];
const SPRING = [0.3, 1.35, 0.5, 1];
// Opacity cannot go past full, so it takes the spring without its overshoot.
const SPRING_FADE = [0.3, 1, 0.5, 1];
const OPEN_MS = 200;
const APPEAR_MS = 220;
const PRESS_MS = 120;
const DOT_MS = 500;
const DOT_DELAY_MS = 150;
const DOT_DIM = 77;
const DOT_STILL = 179;
// The ring around the red dot: from the dot's edge to 10 px out.
const PULSE_MS = 1600;
const PULSE_OPACITY = 140;
const PULSE_SCALE = 34 / 14;
// Drawn at every frame of the screen, the ring took 8% of a processor core for
// the whole call. At this many a second it looks the same.
const PULSE_FRAMES = 12;

/** Moves `actor` to `target` along a CSS cubic-bezier curve. */
function glide(actor, target, duration, [x1, y1, x2, y2]) {
    actor.ease({...target, duration, mode: Clutter.AnimationMode.LINEAR});
    for (const name of Object.keys(target)) {
        actor.get_transition(name.replaceAll('_', '-'))?.set_cubic_bezier_progress(
            new Graphene.Point({x: x1, y: y1}), new Graphene.Point({x: x2, y: y2}));
    }
}

/** Brings `actor` in from a little below, with a small overshoot. */
function popIn(actor) {
    actor.remove_all_transitions();
    actor.set_pivot_point(0.5, 0.5);
    actor.set({opacity: 0, translation_y: 6, scale_x: 0.92, scale_y: 0.92});
    glide(actor, {translation_y: 0, scale_x: 1, scale_y: 1}, OPEN_MS, SPRING);
    glide(actor, {opacity: 255}, OPEN_MS, SPRING_FADE);
}

function animates() {
    return St.Settings.get().enable_animations;
}

/** CSS `ease-out`, cubic-bezier(0, 0, 0.58, 1), at `time` from 0 to 1. */
function easeOut(time) {
    let [low, high] = [0, 1];
    for (let step = 0; step < 12; step++) {
        const middle = (low + high) / 2;
        const x = 3 * (1 - middle) * middle * middle * 0.58 + middle ** 3;
        if (x < time)
            low = middle;
        else
            high = middle;
    }
    return 3 * (1 - low) * low * low + low ** 3;
}

/** The level, 0 to 1, shaped so quiet speech still moves the bars. */
function shape(level) {
    return Math.min(1, Math.sqrt(Math.max(0, level)) * 1.4);
}

// The icons of the app and of the Bar on macOS: Lucide, ISC licence.
const ICONS = {
    mic: '<path d="M12 19v3"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><rect x="9" y="2" width="6" height="13" rx="3"/>',
    notes: '<path d="M13.4 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-7.4"/><path d="M2 6h4"/>' +
        '<path d="M2 10h4"/><path d="M2 14h4"/><path d="M2 18h4"/><path d="M21.378 5.626a1 1 0 1 0-3.004-3.004' +
        'l-5.01 5.012a2 2 0 0 0-.506.854l-.837 2.87a.5.5 0 0 0 .62.62l2.87-.837a2 2 0 0 0 .854-.506z"/>',
    paste: '<path d="M11 14h10"/><path d="M16 4h2a2 2 0 0 1 2 2v1.344"/><path d="m17 18 4-4-4-4"/>' +
        '<path d="M8 4H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 1.793-1.113"/>' +
        '<rect x="8" y="2" width="8" height="4" rx="1"/>',
    stop: '<rect width="18" height="18" x="3" y="3" rx="2"/>',
    close: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>',
};
const ICON_COLOUR = '#e6edf3';
const ICON_NOTES_ON = '#ff938a';
const ICON_CLOSE = '#9da7b3';

function icon(name, size, colour = ICON_COLOUR) {
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="0 0 24 24" fill="none" ` +
        `stroke="${colour}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${ICONS[name]}</svg>`;
    return new St.Icon({
        gicon: Gio.BytesIcon.new(new GLib.Bytes(new TextEncoder().encode(svg))),
        icon_size: size,
    });
}

function escapeMarkup(text) {
    return GLib.markup_escape_text(text, -1);
}

/** Whether the field last told about is a password or a PIN. */
function isSecret(method) {
    return method.content_purpose === Clutter.InputContentPurpose.PASSWORD ||
        method.content_purpose === Clutter.InputContentPurpose.PIN ||
        (method.content_hints & Clutter.InputContentHintFlags.HIDDEN_TEXT) !== 0;
}

/** Whether a password field is in use now, not one that was left. */
function inPassword() {
    const method = Main.inputMethod;
    return Boolean(method.currentFocus) && isSecret(method);
}

/** The process of the terminal in use, or 0 in any other app. */
function focusedTerminal() {
    const categories = Shell.WindowTracker.get_default().focus_app?.app_info?.get_categories();
    if (!categories?.split(';').includes('TerminalEmulator'))
        return 0;
    return Math.max(0, global.display.focus_window?.get_pid() ?? 0);
}

/** "Ctrl+Alt+Space" as the modifiers the shell knows, "<Control><Alt>". */
function modifiersOf(key) {
    return key.split('+').slice(0, -1)
        .map(name => `<${name === 'Ctrl' ? 'Control' : name}>`)
        .join('');
}

/**
 * The focused field, as its app tells input methods: its characters and where
 * the selection starts and ends. Null if unknown, and for a password.
 */
function focusedField() {
    const method = Main.inputMethod;
    const text = method._surroundingText;
    if (text === null || text === undefined || isSecret(method))
        return null;
    return {
        // Positions count characters, not the units of a JavaScript string.
        chars: Array.from(text),
        start: Math.min(method._surroundingTextCursor, method._surroundingTextAnchor),
        end: Math.max(method._surroundingTextCursor, method._surroundingTextAnchor),
    };
}

/** Whether it is known, the field's text, and where its selection starts and ends. */
function wholeField() {
    const field = focusedField();
    return field ? [true, field.chars.join(''), field.start, field.end] : [false, '', 0, 0];
}

/**
 * Puts `text` in place of `old`, `from` characters into the field, if it is
 * still there. An app only lets the text touching the cursor be replaced, so
 * what lies between is put back as it was.
 */
function replaceInField(from, old, text) {
    const field = focusedField();
    if (!field || field.start !== field.end)
        return false;
    const {chars, start: cursor} = field;
    const to = from + Array.from(old).length;
    if (chars.slice(from, to).join('') !== old)
        return false;
    const before = cursor < from ? chars.slice(cursor, from).join('') : '';
    const after = cursor > to ? chars.slice(to, cursor).join('') : '';
    // Taking out a line break could join two paragraphs for good.
    if ((before + old + after).includes('\n'))
        return false;
    const first = Math.min(from, cursor);
    Main.inputMethod.delete_surrounding(first - cursor, Math.max(to, cursor) - first);
    Main.inputMethod.commit(before + text + after);
    return true;
}

const GOOD_COLOUR = '#1c4a2b';
const LEFT_COLOUR = '#5a4416';

/** The dictation around the fix, as markup with the fixed word and what is left marked. */
function markFixes(text, intended, left) {
    const chars = Array.from(text);
    const at = Array.from(text.slice(0, Math.max(0, text.indexOf(intended)))).length;
    const first = chars.length <= CARD_CHARS ? 0 : Math.max(0, Math.min(at - 60, chars.length - CARD_CHARS));
    const shown = chars.slice(first, first + CARD_CHARS).join('');
    const words = [intended, ...left]
        .filter(word => word.trim())
        .sort((a, b) => b.length - a.length)
        .map(word => word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
    const pattern = new RegExp(`(?<![\\p{L}\\p{N}])(${words.join('|')})(?![\\p{L}\\p{N}])`, 'giu');
    const marked = shown.split(pattern).map((part, index) => {
        if (index % 2 === 0)
            return escapeMarkup(part);
        const colour = part.toLowerCase() === intended.toLowerCase() ? GOOD_COLOUR : LEFT_COLOUR;
        return `<span bgcolor="${colour}">${escapeMarkup(part)}</span>`;
    }).join('');
    return `${first > 0 ? '…' : ''}${marked}${first + CARD_CHARS < chars.length ? '…' : ''}`;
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
        this._dotsOn = false;
        this._pulseTimer = 0;
        // Above the Bar: a fix just learned, a tip, or the offer to take notes.
        this._cardUp = false;
        // What the offer says, until it is answered or has been up long enough.
        this._offer = '';
        this._offerUp = false;
        this._cardTimer = 0;
        this._heights = new Array(LEVEL_BARS).fill(0.12);
        // Escape is taken from the apps only while Loudio listens.
        this._escapeActions = [];
        this._escapeId = 0;
        // The dictation keys by their action, once each has started a dictation,
        // and the shell shortcut last pressed, which may turn out to be one.
        this._keys = new Map();
        this._lastPress = {action: 0, at: 0};
        this._keyTimer = 0;
        this._keyboard = null;
        this._keyIds = [
            global.display.connect('accelerator-activated', (_display, action) => this._onPress(action)),
            global.display.connect('accelerator-deactivated', (_display, action) => this._onRelease(action)),
        ];
        // The window Loudio last typed into, and when something was done since.
        this._typedWindow = null;
        this._touchedAt = 0;
        this._activityWatch = 0;
        this._typedTimer = 0;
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
        this._micButton = this._button('mic', 18, 'loudio-button-mic');
        this._micButton.connect('clicked', () => this._call('ToggleDictationRemote'));
        this._notesButton = this._button('notes', 16);
        this._notesButton.connect('clicked', () => this._call('ToggleNotesRemote'));
        this._pasteButton = this._button('paste', 16);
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
            layout_manager: new Clutter.BinLayout(),
            x_align: Clutter.ActorAlign.CENTER,
        });
        this._ring = new St.Widget({
            style_class: 'loudio-dash-ring',
            visible: false,
            x_expand: true,
            y_expand: true,
        });
        this._ring.set_pivot_point(0.5, 0.5);
        this._dash.add_child(this._ring);
        this._dashArea.add_child(this._dash);

        // The panel takes the dash's place, resting on the same line, so the two
        // share one cell and the pointer stays over the Bar while it opens.
        this._rest = new St.Widget({layout_manager: new Clutter.BinLayout()});
        this._rest.add_child(this._dashArea);
        this._rest.add_child(this._panel);

        this._card = new St.BoxLayout({
            vertical: true,
            style_class: 'loudio-card',
            x_align: Clutter.ActorAlign.CENTER,
        });

        this._root.add_child(this._card);
        this._root.add_child(this._pill);
        this._root.add_child(this._rest);
    }

    _button(iconName, size, extraClass = '', colour = ICON_COLOUR) {
        const button = new St.Button({
            style_class: `loudio-button ${extraClass}`.trim(),
            child: icon(iconName, size, colour),
            can_focus: false,
            reactive: true,
            track_hover: true,
        });
        button.set_pivot_point(0.5, 0.5);
        button.connect('notify::pressed', () => {
            const scale = button.pressed ? 0.92 : 1;
            button.ease({
                scale_x: scale,
                scale_y: scale,
                duration: PRESS_MS,
                mode: Clutter.AnimationMode.EASE,
            });
        });
        return button;
    }

    /** A line of a card; long ones wrap. */
    _line(styleClass, markup) {
        const label = new St.Label({style_class: styleClass, x_expand: true});
        label.clutter_text.set_markup(markup);
        label.clutter_text.line_wrap = true;
        label.clutter_text.line_wrap_mode = Pango.WrapMode.WORD_CHAR;
        label.clutter_text.ellipsize = Pango.EllipsizeMode.NONE;
        return label;
    }

    /** A card's first line, with the button that closes it. */
    _cardHead(children, name) {
        const head = new St.BoxLayout({style_class: 'loudio-card-head'});
        children.forEach(child => head.add_child(child));
        const close = new St.Button({
            style_class: 'loudio-card-close',
            child: icon('close', 13, ICON_CLOSE),
            accessible_name: name,
            can_focus: false,
            y_align: Clutter.ActorAlign.START,
        });
        close.connect('clicked', () => this._closeCard());
        head.add_child(close);
        return head;
    }

    /** What was learned, the text it was learned in, and what is left to fix. */
    _showLearned([heard, intended, noted, text, left]) {
        const count = left.reduce((sum, [, times]) => sum + times, 0);
        const title = new St.Label({
            text: noted ? 'Noted' : 'Learned',
            style_class: noted ? 'loudio-card-title loudio-card-title-noted' : 'loudio-card-title',
        });
        const fix = this._line('loudio-card-fix',
            `<s>${escapeMarkup(heard)}</s> → <b>${escapeMarkup(intended)}</b>`);
        this._card.destroy_all_children();
        this._card.add_child(this._cardHead([title, fix], 'Close fix'));
        this._card.add_child(this._line('loudio-card-text',
            markFixes(text, intended, left.map(([from]) => from))));
        if (count > 0) {
            const words = left.map(([from, times]) =>
                `<span bgcolor="${LEFT_COLOUR}">${escapeMarkup(from)}</span>${times > 1 ? ` ×${times}` : ''}`);
            this._card.add_child(this._line('loudio-card-note', `Still here: ${words.join(', ')}`));
        }
        const again = noted ? 'Fix it once more and Loudio will use it. ' : '';
        this._card.add_child(this._line('loudio-card-note', escapeMarkup(
            `${again}Select any text and say “fix ${intended}”, or “fix spelling” for every learned word.`)));
        if (count > 0) {
            const button = new St.Button({
                label: count === 1 ? 'Fix it' : `Fix all ${count}`,
                style_class: 'loudio-card-action',
                can_focus: false,
                x_align: Clutter.ActorAlign.START,
            });
            button.connect('clicked', () => {
                this._closeCard();
                this._call('FixLearnedRemote');
            });
            this._card.add_child(button);
        }
        this._openCard('loudio-card loudio-card-learned', LEARNED_FOR_MS);
    }

    /** Only where the Bar stays on screen, and never over a fix or a dictation. */
    _showTip(text) {
        if (!this._now.always || this._now.state !== 'idle' || this._cardUp)
            return;
        this._card.destroy_all_children();
        this._card.add_child(this._cardHead([this._line('loudio-card-fix', escapeMarkup(text))], 'Close tip'));
        this._openCard('loudio-card loudio-card-tip', TIP_FOR_MS);
    }

    /** Offers to take notes in a call; empty once the call or the question is over. */
    _setOffer(text) {
        if (this._offerUp)
            this._closeCard();
        this._offer = text;
        this._showOffer();
    }

    /** The offer waits for a dictation, and for a card already up. */
    _showOffer() {
        if (!this._offer || this._now.state !== 'idle' || this._cardUp || !this._proxy)
            return;
        this._card.destroy_all_children();
        const button = this._button('notes', 14, 'loudio-button-notes-on', ICON_NOTES_ON);
        button.accessible_name = 'Take notes';
        button.connect('clicked', () => {
            this._closeCard();
            this._call('TakeNotesRemote');
        });
        this._card.add_child(this._cardHead(
            [this._line('loudio-card-fix', escapeMarkup(this._offer)), button], 'Not now'));
        this._openCard('loudio-card loudio-card-tip', OFFER_FOR_MS);
        this._offerUp = true;
    }

    _openCard(styleClass, stay) {
        this._card.style_class = styleClass;
        this._cardUp = true;
        this._offerUp = false;
        this._stopCardTimer();
        this._cardTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, stay, () => {
            if (this._root.hover) {
                // Looked at: ask again in a second.
                this._cardTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 1000, () => {
                    if (this._root.hover)
                        return GLib.SOURCE_CONTINUE;
                    this._cardTimer = 0;
                    this._closeCard();
                    return GLib.SOURCE_REMOVE;
                });
                return GLib.SOURCE_REMOVE;
            }
            this._cardTimer = 0;
            this._closeCard();
            return GLib.SOURCE_REMOVE;
        });
        this._render();
    }

    _closeCard() {
        this._stopCardTimer();
        this._cardUp = false;
        if (this._offerUp)
            this._offer = '';
        this._offerUp = false;
        // The pointer is on it still: the buttons must not jump up under it.
        this._open = false;
        this._render();
        this._showOffer();
    }

    _stopCardTimer() {
        if (this._cardTimer)
            GLib.source_remove(this._cardTimer);
        this._cardTimer = 0;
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
            this._signalIds.push(proxy.connectSignal('Learned', (_proxy, _sender, args) => {
                this._showLearned(args);
            }));
            this._signalIds.push(proxy.connectSignal('Tip', (_proxy, _sender, [text]) => {
                this._showTip(text);
            }));
            this._signalIds.push(proxy.connectSignal('Offer', (_proxy, _sender, [text]) => {
                this._setOffer(text);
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
        this._cardUp = false;
        this._offer = '';
        this._offerUp = false;
        this._stopCardTimer();
        this._releaseEscape();
        this._forgetKeys();
        this._render();
    }

    /** A shortcut of some app was pressed, or repeats because it is held. */
    _onPress(action) {
        if (this._escapeActions.includes(action))
            return;
        const key = this._keys.get(action);
        if (key && !key.down) {
            key.down = true;
            this._stopRepeat();
            this._watchKeys();
        }
        if (this._lastPress.action !== action || !key)
            this._lastPress = {action, at: Date.now()};
    }

    _onRelease(action) {
        const key = this._keys.get(action);
        if (key)
            key.down = false;
    }

    /** The shortcut that just started a dictation is a dictation key. */
    _learnKey() {
        const {action, at} = this._lastPress;
        if (!action || this._keys.has(action) || Date.now() - at > KEY_STARTS_MS)
            return;
        const held = global.get_pointer()[2] & MODIFIERS;
        for (let code = 9; code < 256; code++) {
            if (global.display.get_keybinding_action(code, held) !== action)
                continue;
            Main.wm.allowKeybinding(Meta.external_binding_name_for_action(action), KEY_MODES);
            this._keys.set(action, {code, modifiers: held, down: true, hidden: false});
            this._stopRepeat();
            this._watchKeys();
            return;
        }
    }

    /**
     * The shell tells of a key let go only if no other modifier is down then, so
     * letting go with Alt still held from Alt+Tab went unnoticed and Loudio kept
     * listening. Once the modifier is up, the key is pressed and let go again for
     * the person: the shell drops both if it is still held, and otherwise tells.
     */
    _watchKeys() {
        if (this._keyTimer)
            return;
        this._keyTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, KEY_CHECK_MS, () => {
            const held = global.get_pointer()[2] & MODIFIERS;
            let down = false;
            for (const key of this._keys.values()) {
                if (!key.down)
                    continue;
                if ((held & key.modifiers) !== key.modifiers) {
                    // Of "Ctrl+Alt+D", a Ctrl let go first hides the rest.
                    key.down = false;
                    this._call('KeyUpRemote');
                    continue;
                }
                down = true;
                if (held !== key.modifiers) {
                    key.hidden = true;
                } else if (key.hidden) {
                    key.hidden = false;
                    // The shell counts from 8, the keyboard from 0.
                    this._tapKey(key.code - 8);
                }
            }
            if (down)
                return GLib.SOURCE_CONTINUE;
            this._keyTimer = 0;
            return GLib.SOURCE_REMOVE;
        });
    }

    /**
     * GNOME only brings a window forward if nothing newer was done since. A tap
     * on the dock reaches it some 200 ms late, and by then a held key has
     * repeated, so no app would open. Another key let go ends the repeats.
     */
    _stopRepeat() {
        this._tapKey(UNKNOWN_KEY);
    }

    _tapKey(code) {
        this._keyboard ??= Clutter.get_default_backend().get_default_seat()
            .create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        const now = GLib.get_monotonic_time();
        this._keyboard.notify_key(now, code, Clutter.KeyState.PRESSED);
        this._keyboard.notify_key(now, code, Clutter.KeyState.RELEASED);
    }

    _forgetKeys() {
        if (this._keyTimer)
            GLib.source_remove(this._keyTimer);
        this._keyTimer = 0;
        this._keys.clear();
    }

    _set([state, locked, message, key, notes, enabled, always]) {
        if (state === 'listening' && this._now.state !== 'listening')
            this._learnKey();
        // Another key was chosen.
        if (key !== this._now.key)
            this._forgetKeys();
        this._now = {state, locked, message, key, notes, enabled, always};
        if (state === 'listening') {
            this._takeEscape();
        } else {
            this._releaseEscape();
            this._resetLevels();
        }
        // A new dictation, or what the card's button did, takes its place.
        if (state !== 'idle' && this._cardUp) {
            this._cardUp = false;
            this._offerUp = false;
            this._stopCardTimer();
        }
        this._render();
        this._showOffer();
    }

    /** Escape, alone or with the dictation key's own modifiers held, cancels. */
    _takeEscape() {
        if (this._escapeId)
            return;
        this._escapeId = global.display.connect('accelerator-activated', (_display, action) => {
            if (this._escapeActions.includes(action))
                this._call('CancelRemote');
        });
        const held = this._now.key.split(' or ').map(key => `${modifiersOf(key)}Escape`);
        for (const keys of new Set(['Escape', ...held])) {
            const action = global.display.grab_accelerator(keys, Meta.KeyBindingFlags.NONE);
            // None where the desktop uses those keys itself.
            if (action === Meta.KeyBindingAction.NONE)
                continue;
            Main.wm.allowKeybinding(
                Meta.external_binding_name_for_action(action), Shell.ActionMode.ALL);
            this._escapeActions.push(action);
        }
    }

    _releaseEscape() {
        if (!this._escapeId)
            return;
        global.display.disconnect(this._escapeId);
        this._escapeId = 0;
        for (const action of this._escapeActions) {
            Main.wm.allowKeybinding(
                Meta.external_binding_name_for_action(action), Shell.ActionMode.NONE);
            global.display.ungrab_accelerator(action);
        }
        this._escapeActions = [];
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
        const active = ['listening', 'working', 'learning', 'done', 'error'].includes(now.state);
        const showPill = connected && active;
        const showCard = connected && !active && this._cardUp;
        const showPanel = connected && !active && now.always && this._open && !showCard;
        const showDash = connected && !active && now.always;

        this._show(this._card, showCard);
        this._show(this._pill, showPill);
        this._show(this._panel, showPanel);
        // The dash's area stays, so the pointer never leaves it; only the dash
        // itself gives way to the panel and comes back.
        this._dashArea.visible = showDash;
        this._showDash(showDash && !showPanel);
        this._updateRoot();

        this._dash.style_class = now.notes ? 'loudio-dash loudio-dash-notes' : 'loudio-dash';
        this._pulse(now.notes && showDash && !showPanel);

        if (showPanel) {
            const key = escapeMarkup(now.key || 'fn');
            this._hint.clutter_text.set_markup(`Click or hold <b>${key}</b> to dictate`);
            this._notesButton.child = now.notes ?
                icon('stop', 14, ICON_NOTES_ON) : icon('notes', 16);
            this._notesButton.style_class = now.notes ?
                'loudio-button loudio-button-notes-on' : 'loudio-button';
        }

        if (showPill) {
            const listening = now.state === 'listening';
            const working = now.state === 'working' || now.state === 'learning';
            this._pill.style_class = `loudio-pill loudio-pill-${now.state}`;
            this._pill.reactive = listening && now.locked;
            this._levels.visible = listening;
            this._dots.visible = working;
            this._text.text = this._label(now);
        }

        if (showPill && (now.state === 'working' || now.state === 'learning'))
            this._startDots();
        else
            this._stopDots();

        this._place();
        // The size can settle a moment after the widgets change.
        this._placeSoon();
    }

    /** Shows or hides `actor`; what opens pops in, and everything goes at once. */
    _show(actor, shown) {
        if (actor.visible === shown)
            return;
        actor.visible = shown;
        if (shown && actor !== this._pill)
            popIn(actor);
    }

    /** The dash grows back in when it returns. */
    _showDash(shown) {
        if (this._dashShown === shown)
            return;
        this._dashShown = shown;
        this._dash.remove_all_transitions();
        this._dash.set_pivot_point(0.5, 0.5);
        this._dash.set({opacity: 0, scale_x: shown ? 0.6 : 1});
        if (shown)
            glide(this._dash, {opacity: 255, scale_x: 1}, APPEAR_MS, OUT);
    }

    /** A ring that grows out of the dot and fades, over and over. */
    _pulse(on) {
        if (on && !animates())
            on = false;
        if (on === (this._pulseTimer !== 0))
            return;
        this._ring.visible = on;
        if (!on) {
            this._stopPulse();
            return;
        }
        const started = GLib.get_monotonic_time();
        const draw = () => {
            const time = (GLib.get_monotonic_time() - started) / 1000 % PULSE_MS / PULSE_MS;
            const out = easeOut(time);
            const scale = 1 + (PULSE_SCALE - 1) * out;
            this._ring.set({opacity: PULSE_OPACITY * (1 - out), scale_x: scale, scale_y: scale});
            return GLib.SOURCE_CONTINUE;
        };
        draw();
        this._pulseTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 1000 / PULSE_FRAMES, draw);
    }

    _stopPulse() {
        if (this._pulseTimer)
            GLib.source_remove(this._pulseTimer);
        this._pulseTimer = 0;
    }

    /** The Bar is on screen while any part of it is. */
    _updateRoot() {
        if (this._destroyed || !this._root)
            return;
        this._root.visible = this._card.visible || this._pill.visible || this._panel.visible ||
            this._dashArea.visible;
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
        case 'learning':
            return now.message || 'Learning your fix…';
        default:
            return now.locked ? 'Listening · click to finish' : 'Listening';
        }
    }

    _startDots() {
        if (this._dotsOn)
            return;
        this._dotsOn = true;
        if (!animates()) {
            this._dotWidgets.forEach(dot => (dot.opacity = DOT_STILL));
            return;
        }
        this._dotWidgets.forEach((dot, index) => {
            dot.opacity = DOT_DIM;
            dot.ease({
                opacity: 255,
                duration: DOT_MS,
                delay: index * DOT_DELAY_MS,
                mode: Clutter.AnimationMode.EASE_IN_OUT,
                repeatCount: -1,
                autoReverse: true,
            });
        });
    }

    _stopDots() {
        if (!this._dotsOn)
            return;
        this._dotsOn = false;
        this._dotWidgets.forEach(dot => dot.remove_all_transitions());
    }

    /** Whether Loudio is asking; no one else is told, or may change anything. */
    _isLoudio(invocation) {
        return invocation.get_sender() === this._proxy?.g_name_owner;
    }

    FieldAsync(_params, invocation) {
        const field = this._isLoudio(invocation) ? wholeField() : [false, '', 0, 0];
        invocation.return_value(new GLib.Variant('(bsuu)', field));
    }

    InPasswordAsync(_params, invocation) {
        const secret = this._isLoudio(invocation) && inPassword();
        invocation.return_value(new GLib.Variant('(b)', [secret]));
    }

    /**
     * Types into a password field, or a terminal where Loudio has seen one asked
     * for, without the clipboard, whose history apps would keep it.
     */
    TypePasswordAsync([text], invocation) {
        const typed = this._isLoudio(invocation) && Boolean(Main.inputMethod.currentFocus) &&
            (inPassword() || focusedTerminal() !== 0);
        if (typed)
            Main.inputMethod.commit(text);
        invocation.return_value(new GLib.Variant('(b)', [typed]));
    }

    ReplaceAsync([from, old, text], invocation) {
        const done = this._isLoudio(invocation) && replaceInField(from, old, text);
        invocation.return_value(new GLib.Variant('(b)', [done]));
    }

    TerminalAsync(_params, invocation) {
        const terminal = this._isLoudio(invocation) ? focusedTerminal() : 0;
        invocation.return_value(new GLib.Variant('(u)', [terminal]));
    }

    TypedAsync(_params, invocation) {
        if (this._isLoudio(invocation)) {
            this._forgetTyped();
            this._typedWindow = global.display.focus_window;
            this._typedTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, TYPED_SETTLES_MS, () => {
                this._typedTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, TYPED_LASTS_MS, () => {
                    this._typedTimer = 0;
                    this._forgetTyped();
                    return GLib.SOURCE_REMOVE;
                });
                this._watchActivity();
                return GLib.SOURCE_REMOVE;
            });
        }
        invocation.return_value(null);
    }

    UntouchedAsync(_params, invocation) {
        const untouched = this._isLoudio(invocation) && this._isTypedWindow() &&
            (this._touchedAt === 0 || Date.now() - this._touchedAt < START_KEY_MS);
        invocation.return_value(new GLib.Variant('(b)', [untouched]));
    }

    TypedHereAsync(_params, invocation) {
        const here = this._isLoudio(invocation) && this._isTypedWindow();
        invocation.return_value(new GLib.Variant('(b)', [here]));
    }

    _isTypedWindow() {
        return this._typedWindow !== null && this._typedWindow === global.display.focus_window;
    }

    /**
     * Waits for the first click or key press. The shell says only that something
     * was done, not what: if the pointer moved, it was that, and is not counted.
     */
    _watchActivity() {
        const [x, y] = global.get_pointer();
        this._activityWatch = global.backend.get_core_idle_monitor().add_user_active_watch(() => {
            this._activityWatch = 0;
            const [newX, newY, held] = global.get_pointer();
            const pressed = held & (Clutter.ModifierType.BUTTON1_MASK |
                Clutter.ModifierType.BUTTON2_MASK | Clutter.ModifierType.BUTTON3_MASK);
            if ((newX === x && newY === y) || pressed)
                this._touchedAt = Date.now();
            else
                this._watchActivity();
        });
    }

    _forgetTyped() {
        if (this._typedTimer)
            GLib.source_remove(this._typedTimer);
        if (this._activityWatch)
            global.backend.get_core_idle_monitor().remove_watch(this._activityWatch);
        this._typedTimer = 0;
        this._activityWatch = 0;
        this._typedWindow = null;
        this._touchedAt = 0;
    }

    /** Most terminals paste the selection, not the clipboard, with Shift+Insert. */
    SelectForTerminalAsync([text], invocation) {
        const ready = this._isLoudio(invocation) && focusedTerminal() !== 0;
        if (ready)
            St.Clipboard.get_default().set_text(St.ClipboardType.PRIMARY, text);
        invocation.return_value(new GLib.Variant('(b)', [ready]));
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
        this._forgetTyped();
        this._releaseEscape();
        this._forgetKeys();
        this._keyIds.forEach(id => global.display.disconnect(id));
        this._keyboard = null;
        this._stopCardTimer();
        this._stopPulse();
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
