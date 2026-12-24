import os, signal, socket, subprocess, sys, threading, time
from gi.repository import Gio, GLib
import quality

XML = """<node>
<interface name="org.mpris.MediaPlayer2">
<method name="Raise"/><method name="Quit"/>
<property name="CanQuit" type="b" access="read"/><property name="CanRaise" type="b" access="read"/>
<property name="HasTrackList" type="b" access="read"/><property name="Identity" type="s" access="read"/>
<property name="SupportedUriSchemes" type="as" access="read"/><property name="SupportedMimeTypes" type="as" access="read"/>
</interface>
<interface name="org.mpris.MediaPlayer2.Player">
<method name="Next"/><method name="Previous"/><method name="Pause"/><method name="PlayPause"/><method name="Stop"/><method name="Play"/>
<method name="Seek"><arg direction="in" type="x"/></method>
<method name="SetPosition"><arg direction="in" type="o"/><arg direction="in" type="x"/></method>
<method name="OpenUri"><arg direction="in" type="s"/></method>
<signal name="Seeked"><arg type="x"/></signal>
<property name="PlaybackStatus" type="s" access="read"/><property name="Rate" type="d" access="read"/>
<property name="Metadata" type="a{sv}" access="read"/><property name="Volume" type="d" access="read"/>
<property name="Position" type="x" access="read"/><property name="MinimumRate" type="d" access="read"/>
<property name="MaximumRate" type="d" access="read"/><property name="CanGoNext" type="b" access="read"/>
<property name="CanGoPrevious" type="b" access="read"/><property name="CanPlay" type="b" access="read"/>
<property name="CanPause" type="b" access="read"/><property name="CanSeek" type="b" access="read"/>
<property name="CanControl" type="b" access="read"/>
</interface>
</node>"""
ROOT, PLAYER = "org.mpris.MediaPlayer2", "org.mpris.MediaPlayer2.Player"
PATH = "/org/mpris/MediaPlayer2"
STATUS = {3: "Playing", 4: "Paused"}
BUTTON = {"Play": 0, "Pause": 1, "Stop": 2, "Next": 6, "Previous": 7}

sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
sock.bind(("127.0.0.1", 0))
state = {"peer": None, "status": "Stopped", "meta": ("", "", "", ""), "track": 0, "conn": None, "quality": None, "idle": None, "played": None, "since": 0}


def metadata():
    title, artist, album, album_artist = state["meta"]
    if not album and " — " in artist:
        artist, album = artist.split(" — ", 1)
        album_artist = ""
    m = {"mpris:trackid": GLib.Variant("o", "/org/mpris/MediaPlayer2/Track/%d" % state["track"])}
    if title: m["xesam:title"] = GLib.Variant("s", title)
    if artist: m["xesam:artist"] = GLib.Variant("as", [artist])
    if album: m["xesam:album"] = GLib.Variant("s", album)
    if album_artist: m["xesam:albumArtist"] = GLib.Variant("as", [album_artist])
    return m


def prop(iface, name):
    if iface == ROOT:
        return {"CanQuit": GLib.Variant("b", False), "CanRaise": GLib.Variant("b", False), "HasTrackList": GLib.Variant("b", False),
                "Identity": GLib.Variant("s", "Apple Music"), "SupportedUriSchemes": GLib.Variant("as", []),
                "SupportedMimeTypes": GLib.Variant("as", [])}.get(name)
    ready = state["peer"] is not None
    return {"PlaybackStatus": GLib.Variant("s", state["status"]), "Rate": GLib.Variant("d", 1.0), "Metadata": GLib.Variant("a{sv}", metadata()),
            "Volume": GLib.Variant("d", 1.0), "Position": GLib.Variant("x", 0), "MinimumRate": GLib.Variant("d", 1.0),
            "MaximumRate": GLib.Variant("d", 1.0), "CanGoNext": GLib.Variant("b", ready), "CanGoPrevious": GLib.Variant("b", ready),
            "CanPlay": GLib.Variant("b", ready), "CanPause": GLib.Variant("b", ready), "CanSeek": GLib.Variant("b", False),
            "CanControl": GLib.Variant("b", True)}.get(name)


def call(conn, sender, path, iface, method, params, inv):
    if method == "PlayPause":
        method = "Pause" if state["status"] == "Playing" else "Play"
    if method in BUTTON and state["peer"]:
        sock.sendto(str(BUTTON[method]).encode(), state["peer"])
    inv.return_value(None)


def get(conn, sender, path, iface, name):
    return prop(iface, name)


def received(fd, cond):
    data, peer = sock.recvfrom(65536)
    if data.startswith(b"format\n"):    # from the audio process, see logging.rs
        if state["quality"]:
            state["quality"].format(data[7:].decode("utf-8", "replace"))
        return True
    state["peer"] = peer
    parts = data.decode("utf-8", "replace").split("\n")
    if len(parts) != 5:
        return True
    status, meta = STATUS.get(int(parts[0]) if parts[0].isdigit() else 0, "Stopped"), tuple(parts[1:])
    # With nothing loaded the app still answers "Play" with "Playing", before it looks for a song. Its title is then the one it shows
    # when nothing is loaded ("Not Playing", in the language of the app); with a song the app sends the song's own title too.
    now = time.monotonic()
    if state["status"] == "Playing" and now - state["since"] >= 3:   # a song: the title of "nothing loaded" never plays that long
        state["played"] = state["meta"]
    if status == "Stopped" and not any(meta[1:]) and meta != state["played"]:
        state["idle"] = meta
    elif status == "Playing" and meta == state["idle"]:
        status = "Stopped"
    if (status, meta) != (state["status"], state["meta"]):
        state["since"] = now
    if meta != state["meta"]:
        state["track"] += 1
    state["status"], state["meta"] = status, meta
    if state["quality"]:
        state["quality"].status(status == "Playing")
    if state["conn"]:
        changed = {k: prop(PLAYER, k) for k in ("PlaybackStatus", "Metadata", "CanGoNext", "CanGoPrevious", "CanPlay", "CanPause")}
        state["conn"].emit_signal(None, PATH, "org.freedesktop.DBus.Properties", "PropertiesChanged",
                                  GLib.Variant("(sa{sv}as)", (PLAYER, changed, [])))
    return True


def acquired(conn, name):
    state["conn"] = conn
    for i in Gio.DBusNodeInfo.new_for_xml(XML).interfaces:
        conn.register_object(PATH, i, call, get, None)
    if os.environ.get("VERGER_QUALITY", "1") != "0":
        state["quality"] = quality.Quality(conn)


signal.signal(signal.SIGINT, signal.SIG_IGN)
loop = GLib.MainLoop()
child = subprocess.Popen(sys.argv[1:], env=dict(os.environ, AMSHIM_MPRIS=str(sock.getsockname()[1])))
threading.Thread(target=lambda: (child.wait(), GLib.idle_add(loop.quit)), daemon=True).start()
GLib.io_add_watch(sock.fileno(), GLib.PRIORITY_DEFAULT, GLib.IO_IN, received)
Gio.bus_own_name(Gio.BusType.SESSION, "org.mpris.MediaPlayer2.applemusic", Gio.BusNameOwnerFlags.NONE, acquired, None, None)
loop.run()
sys.exit(child.returncode)
