// Helper for Murchyk: on Wayland, apps can't see the cursor over other apps' windows.
// This extension exposes over D-Bus (ua.murchyk.Pointer) only the cursor position
// and whether the focused window is fullscreen.
import Gio from 'gi://Gio';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const IFACE = `
<node>
  <interface name="ua.murchyk.Pointer">
    <method name="Get">
      <arg type="i" direction="out" name="x"/>
      <arg type="i" direction="out" name="y"/>
    </method>
    <method name="Fullscreen">
      <arg type="b" direction="out" name="fullscreen"/>
    </method>
  </interface>
</node>`;

export default class MurchykHelper extends Extension {
    enable() {
        this._object = Gio.DBusExportedObject.wrapJSObject(IFACE, {
            Get() {
                const [x, y] = global.get_pointer();
                return [x, y];
            },
            Fullscreen() {
                const w = global.display.focus_window;
                return w ? w.is_fullscreen() : false;
            },
        });
        this._object.export(Gio.DBus.session, '/ua/murchyk/Pointer');
        this._owner = Gio.bus_own_name(Gio.BusType.SESSION, 'ua.murchyk.Pointer', Gio.BusNameOwnerFlags.NONE, null, null, null);
    }

    disable() {
        if (this._owner) {
            Gio.bus_unown_name(this._owner);
            this._owner = 0;
        }
        this._object?.unexport();
        this._object = null;
    }
}
