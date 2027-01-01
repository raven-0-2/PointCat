import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Clutter from 'gi://Clutter';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const service = 'local.pointcat.Desktop';
const object = '/local/pointcat/Desktop';

export default class PointCat extends Extension {
    enable() {
        this._cancel = new Gio.Cancellable();
        this._owner = null;
        this._active = false;
        this._last = null;
        this._watch = Gio.bus_watch_name(Gio.BusType.SESSION, service,
            Gio.BusNameWatcherFlags.NONE, (_bus, _name, owner) => {
                this._owner = owner;
                this._check();
            }, () => {
                this._owner = null;
                this._active = false;
                this._last = null;
            });
        this._poll = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 500, () => {
            if (this._owner) this._check();
            return GLib.SOURCE_CONTINUE;
        });
        this._tick = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 20, () => {
            if (this._active && this._owner && !Main.sessionMode.isLocked) this._send(0);
            return GLib.SOURCE_CONTINUE;
        });
        this._scroll = global.stage.connect('scroll-event', (_stage, event) => {
            if (this._active && this._owner && !Main.sessionMode.isLocked) {
                const direction = event.get_scroll_direction();
                if (direction === Clutter.ScrollDirection.DOWN) this._send(-120);
                else if (direction === Clutter.ScrollDirection.UP) this._send(120);
                else if (direction === Clutter.ScrollDirection.SMOOTH) {
                    const [, dy] = event.get_scroll_delta();
                    if (dy) this._send(Math.round(-120 * dy));
                }
            }
            return Clutter.EVENT_PROPAGATE;
        });
        this._settings = this.getSettings();
        Main.wm.addKeybinding('pointcat-toggle', this._settings, Meta.KeyBindingFlags.NONE,
            Shell.ActionMode.NORMAL, () => { if (this._owner) this._call('Toggle', null); });
    }
    _call(method, args, then) {
        const owner = this._owner;
        Gio.DBus.session.call(owner, object, service, method, args, null,
            Gio.DBusCallFlags.NO_AUTO_START, 450, this._cancel, (bus, response) => {
                if (owner !== this._owner) return;
                try {
                    const reply = bus.call_finish(response);
                    if (then) then(reply.deepUnpack()[0]);
                } catch (_) { this._active = false; }
            });
    }
    _check() {
        this._call('Active', null, active => {
            this._active = active;
            this._last = null; // a heartbeat even if the mouse is stationary
        });
    }
    _send(wheel) {
        const [x, y, flags] = global.get_pointer();
        const m = Clutter.ModifierType;
        const buttons = (flags & m.BUTTON1_MASK ? 1 : 0) |
            (flags & m.BUTTON3_MASK ? 2 : 0) | (flags & m.BUTTON2_MASK ? 4 : 0);
        const data = JSON.stringify([Math.round(x),Math.round(y),buttons,wheel]);
        if (!wheel && data === this._last) return;
        this._last = data;
        this._call('Pointer', new GLib.Variant('(s)', [data]));
    }
    disable() {
        this._owner = null;
        this._cancel.cancel();
        GLib.Source.remove(this._poll);
        GLib.Source.remove(this._tick);
        Gio.bus_unwatch_name(this._watch);
        global.stage.disconnect(this._scroll);
        Main.wm.removeKeybinding('pointcat-toggle');
        this._settings = this._last = this._cancel = null;
    }
}
