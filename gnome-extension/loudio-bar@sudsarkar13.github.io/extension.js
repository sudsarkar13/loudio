// Loads the Bar from bar.js. GNOME keeps a module it has loaded for as long as
// the shell runs, so bar.js is copied to a new name each time the extension is
// turned on: an updated bar.js then takes effect without logging out and in.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

export default class LoudioBarExtension extends Extension {
    enable() {
        this._cancelled = false;
        const source = this.dir.get_child('bar.js');
        const copy = Gio.File.new_for_path(
            GLib.build_filenamev([GLib.get_user_cache_dir(), `loudio-bar-${Date.now()}.js`]));
        try {
            source.copy(copy, Gio.FileCopyFlags.OVERWRITE, null, null);
        } catch (error) {
            console.error(`Loudio Bar: could not read bar.js: ${error}`);
            return;
        }
        import(copy.get_uri()).then(module => {
            if (!this._cancelled)
                this._bar = new module.Bar();
        }).catch(error => {
            console.error(`Loudio Bar: could not start: ${error}\n${error.stack}`);
        }).finally(() => {
            try {
                copy.delete(null);
            } catch (_error) {
                // Already gone.
            }
        });
    }

    disable() {
        this._cancelled = true;
        this._bar?.destroy();
        this._bar = null;
    }
}
