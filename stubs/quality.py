"""Shows in the desktop's top bar what the app is playing: "ALAC 24/96" for a lossless stream, "AAC 256" for a lossy one, and
sends one notification when lossy playback begins. The text comes from the app itself: its audio process logs the format of the
stream it decodes, and stubs/amshim/src/logging.rs passes that line to mpris.py, which calls Quality.format() here.
Needs a desktop with StatusNotifierItem support (KDE; GNOME with the AppIndicator extension, as on Ubuntu).
VERGER_QUALITY=0 switches it off."""
import os, re, sys
from gi.repository import Gio, GLib

CODECS = {"qlac": "ALAC", "alac": "ALAC", "qaac": "AAC", "aac": "AAC", "qach": "HE-AAC", "aach": "HE-AAC", "aacp": "HE-AAC", "zaac": "AAC", "zach": "HE-AAC", "zacp": "HE-AAC",
          "ec-3": "Dolby", "qec3": "Dolby", "ac-3": "Dolby"}
NO_LOSSLESS = ("zaac", "zach", "zacp")     # radio and radio episodes: there is no better version, so no notification
SETTLE = 10     # seconds; the first song after a start begins in AAC and changes to lossless by itself

ITEM = "org.kde.StatusNotifierItem"
MENU = "com.canonical.dbusmenu"
XML = """<node>
<interface name="org.kde.StatusNotifierItem">
<property name="Category" type="s" access="read"/><property name="Id" type="s" access="read"/>
<property name="Title" type="s" access="read"/><property name="Status" type="s" access="read"/>
<property name="IconName" type="s" access="read"/><property name="ItemIsMenu" type="b" access="read"/>
<property name="Menu" type="o" access="read"/><property name="ToolTip" type="(sa(iiay)ss)" access="read"/>
<property name="XAyatanaLabel" type="s" access="read"/><property name="XAyatanaLabelGuide" type="s" access="read"/>
<method name="Activate"><arg direction="in" type="i"/><arg direction="in" type="i"/></method>
<method name="SecondaryActivate"><arg direction="in" type="i"/><arg direction="in" type="i"/></method>
<method name="ContextMenu"><arg direction="in" type="i"/><arg direction="in" type="i"/></method>
<method name="Scroll"><arg direction="in" type="i"/><arg direction="in" type="s"/></method>
<signal name="NewStatus"><arg type="s"/></signal><signal name="NewIcon"/><signal name="NewToolTip"/>
<signal name="XAyatanaNewLabel"><arg type="s"/><arg type="s"/></signal>
</interface>
<interface name="com.canonical.dbusmenu">
<property name="Version" type="u" access="read"/><property name="Status" type="s" access="read"/>
<property name="TextDirection" type="s" access="read"/>
<method name="GetLayout"><arg direction="in" type="i"/><arg direction="in" type="i"/><arg direction="in" type="as"/>
<arg direction="out" type="u"/><arg direction="out" type="(ia{sv}av)"/></method>
<method name="GetGroupProperties"><arg direction="in" type="ai"/><arg direction="in" type="as"/><arg direction="out" type="a(ia{sv})"/></method>
<method name="GetProperty"><arg direction="in" type="i"/><arg direction="in" type="s"/><arg direction="out" type="v"/></method>
<method name="Event"><arg direction="in" type="i"/><arg direction="in" type="s"/><arg direction="in" type="v"/><arg direction="in" type="u"/></method>
<method name="EventGroup"><arg direction="in" type="a(isvu)"/><arg direction="out" type="ai"/></method>
<method name="AboutToShow"><arg direction="in" type="i"/><arg direction="out" type="b"/></method>
<method name="AboutToShowGroup"><arg direction="in" type="ai"/><arg direction="out" type="ai"/><arg direction="out" type="ai"/></method>
<signal name="LayoutUpdated"><arg type="u"/><arg type="i"/></signal>
</interface>
</node>"""


def parse(text):
    """The app's line -> (label for the bar, sentence for the menu, lossless, worth a notification), or None when it names no format."""
    def field(pattern):
        m = re.search(pattern, text)
        return m.group(1).strip() if m else ""
    code = field(r"asbdFormatID = ([^,]*)").lower()
    if not code:
        return None
    codec, rate = CODECS.get(code, code.upper()), field(r"asbdSampleRate = ([\d.]+) kHz")
    rate = rate[:-2] if rate.endswith(".0") else rate
    if codec == "ALAC":
        depth = field(r"sdBitDepth = (\d+) bit")
        return ("ALAC " + "/".join(x for x in (depth, rate) if x)).strip(), "Lossless: ALAC" + (", %s-bit" % depth if depth else "") + (", %s kHz" % rate if rate else ""), True, False
    kbps = field(r"sdBitRate = (\d+) kbps")
    return (codec + " " + kbps).strip(), "Lossy: " + codec + (", %s kbps" % kbps if kbps else "") + (", %s kHz" % rate if rate else ""), False, code not in NO_LOSSLESS


class Quality:
    def __init__(self, conn):
        self.conn, self.now, self.playing, self.revision = conn, None, False, 1
        self.timer, self.told, self.notification = 0, False, 0
        self.name = "%s-%d-1" % (ITEM, os.getpid())
        item, menu = Gio.DBusNodeInfo.new_for_xml(XML).interfaces
        conn.register_object("/StatusNotifierItem", item, lambda *a: a[-1].return_value(None), lambda *a: self.item(a[-1]), None)
        conn.register_object("/MenuBar", menu, self.menu, lambda *a: {"Version": GLib.Variant("u", 3), "Status": GLib.Variant("s", "normal"),
                                                                     "TextDirection": GLib.Variant("s", "ltr")}.get(a[-1]), None)
        Gio.bus_own_name_on_connection(conn, self.name, Gio.BusNameOwnerFlags.NONE, None, None)
        # again whenever the bar (re)starts, for example after the screen was locked
        Gio.bus_watch_name_on_connection(conn, "org.kde.StatusNotifierWatcher", Gio.BusNameWatcherFlags.NONE, lambda *a: self.register(), None)

    def register(self):
        self.conn.call("org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher", "org.kde.StatusNotifierWatcher", "RegisterStatusNotifierItem",
                       GLib.Variant("(s)", (self.name,)), None, Gio.DBusCallFlags.NONE, -1, None, None)

    def lines(self):
        return [self.now[1] if self.now else "Nothing is playing"]

    def item(self, name):
        label = self.now[0] if self.now else ""
        return {"Category": GLib.Variant("s", "ApplicationStatus"), "Id": GLib.Variant("s", "verger-quality"), "Title": GLib.Variant("s", "Apple Music quality"),
                "Status": GLib.Variant("s", "Active" if self.now and self.playing else "Passive"),
                "IconName": GLib.Variant("s", "dialog-warning-symbolic" if self.now and self.now[3] else "audio-headphones-symbolic"),
                "ItemIsMenu": GLib.Variant("b", True), "Menu": GLib.Variant("o", "/MenuBar"),
                "ToolTip": GLib.Variant("(sa(iiay)ss)", ("", [], "Apple Music", self.lines()[0])),
                "XAyatanaLabel": GLib.Variant("s", label), "XAyatanaLabelGuide": GLib.Variant("s", "ALAC 24/176.4")}.get(name)

    def menu(self, conn, sender, path, iface, method, params, inv):
        props = lambda i: {"children-display": GLib.Variant("s", "submenu")} if i == 0 else \
            {"label": GLib.Variant("s", self.lines()[i - 1]), "enabled": GLib.Variant("b", False)} if i <= len(self.lines()) else {}
        if method == "GetLayout":
            root = params.unpack()[0]
            kids = [GLib.Variant("(ia{sv}av)", (i + 1, props(i + 1), [])) for i in range(len(self.lines()))] if root == 0 else []
            out = GLib.Variant("(u(ia{sv}av))", (self.revision, (root, props(root), kids)))
        elif method == "GetGroupProperties":
            out = GLib.Variant("(a(ia{sv}))", ([(i, props(i)) for i in params.unpack()[0] or range(len(self.lines()) + 1)],))
        elif method == "GetProperty":
            i, name = params.unpack()
            out = GLib.Variant("(v)", (props(i).get(name, GLib.Variant("s", "")),))
        else:
            out = {"AboutToShow": GLib.Variant("(b)", (False,)), "EventGroup": GLib.Variant("(ai)", ([],)),
                   "AboutToShowGroup": GLib.Variant("(aiai)", ([], []))}.get(method)
        inv.return_value(out)

    def changed(self):
        self.revision += 1
        for path, iface, name, args in (("/StatusNotifierItem", ITEM, "XAyatanaNewLabel", GLib.Variant("(ss)", (self.now[0] if self.now else "", "ALAC 24/176.4"))),
                                        ("/StatusNotifierItem", ITEM, "NewIcon", None), ("/StatusNotifierItem", ITEM, "NewToolTip", None),
                                        ("/StatusNotifierItem", ITEM, "NewStatus", GLib.Variant("(s)", (self.item("Status").unpack(),))),
                                        ("/MenuBar", MENU, "LayoutUpdated", GLib.Variant("(ui)", (self.revision, 0)))):
            self.conn.emit_signal(None, path, iface, name, args)
        # The notification: after SETTLE seconds of lossy playback, once, until something lossless has played again.
        if self.now and self.now[2]:
            self.told = False
        lossy = bool(self.now and self.playing and self.now[3] and not self.told)
        if lossy and not self.timer:
            self.timer = GLib.timeout_add_seconds(SETTLE, self.tell)
        elif not lossy and self.timer:
            GLib.source_remove(self.timer)
            self.timer = 0

    def tell(self):
        self.timer, self.told = 0, True
        title = "Not lossless: " + self.now[0] + (" kbps" if self.now[0][-1:].isdigit() else "")
        self.conn.call("org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify",
                       GLib.Variant("(susssasa{sv}i)", ("Apple Music", self.notification, "dialog-warning-symbolic", title, "Usual reasons: a slow connection, or the audio quality set in Settings > Playback.", [],
                                                       {"transient": GLib.Variant("b", True)}, -1)),
                       GLib.VariantType("(u)"), Gio.DBusCallFlags.NONE, -1, None, self.sent)
        return False

    def sent(self, conn, result):
        try:
            self.notification = conn.call_finish(result).unpack()[0]
        except GLib.Error as e:
            print("quality: no notification:", e.message, file=sys.stderr)

    def format(self, text):
        now = parse(text)
        if now and now != self.now:
            self.now = now
            self.changed()

    def status(self, playing):
        if playing != self.playing:
            self.playing = playing
            self.changed()
