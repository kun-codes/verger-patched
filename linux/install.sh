#!/usr/bin/env bash
# Second step, after ../setup.sh: sharp picture on Wayland, three patches for Wine, and a launcher in the app menu.
set -euo pipefail
H="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"; V="$(cd "$H/.." && pwd)"
WINEDLLS="$V/wine/lib/wine/x86_64-windows"; WINESOS="$V/wine/lib/wine/x86_64-unix"
ENTRY="${XDG_DATA_HOME:-$HOME/.local/share}/applications/verger-patched.desktop"
die() { echo "error: $*" >&2; exit 1; }
usage() {
  cat <<END
usage: linux/install.sh [--scale PERCENT]   PERCENT = scale of your monitor in the desktop settings
                                            (without it: the one set before, 100 the first time)
       linux/install.sh --undo              take all of this back
END
  exit "${1:-0}"
}
SCALE= UNDO=0
while [ $# -gt 0 ]; do
  case $1 in
    --scale) SCALE=${2:-}; shift; [[ "$SCALE" =~ ^[1-9][0-9]{2}$ ]] || usage 1 ;;
    --undo) UNDO=1 ;;
    -h|--help) usage ;;
    *) usage 1 ;;
  esac
  shift
done
[ -x "$V/wine/bin/wine" ] && [ -f "$V/prefix/system.reg" ] || die "run ./setup.sh first"
for p in $(pgrep -u "$UID" -r D,R,S,T,t,I -x 'AppleMusic.exe|AMPLibraryAgent'); do   # only this folder's copy counts
  ! tr '\0' '\n' 2>/dev/null <"/proc/$p/environ" | grep -qxF "WINEPREFIX=$V/prefix" || die "close Apple Music first"
done
[[ "$V" != *[\"\`\$\\%:]* ]] || die "the folder's path contains one of \" \` \$ \\ % : and a launcher cannot hold that; move it"
export WINEDEBUG=-all
reg() { "$V/env.sh" wine reg "$@" /f >/dev/null 2>&1; }

if [ $UNDO = 1 ]; then
  reg delete 'HKCU\Software\Wine\Drivers' /v Graphics || true
  reg delete 'HKCU\Control Panel\Desktop' /v LogPixels || true
  "$H/set-frame.sh" --undo
  "$V/env.sh" wineserver -k || true; "$V/env.sh" wineserver -w
  for f in "$WINEDLLS"/{ntdll,rpcrt4}.dll "$WINESOS/winewayland.so"; do [ ! -f "$f.orig" ] || mv -f "$f.orig" "$f"; done
  ! grep -qsF "Exec=\"$H/start.sh\"" "$ENTRY" || rm -f "$ENTRY"   # only this folder's launcher
  rm -f "$H/libwlqueue.so" "$H/alive.exe" "$H/stacks.exe" "$H/.stopped" "$H/.reopened"
  echo "undone; ./apple-music.sh still starts the app"; exit
fi

echo "==> helpers"
x86_64-w64-mingw32-gcc -O2 -s -mwindows -o "$H/alive.exe" "$H/alive.c"
x86_64-w64-mingw32-gcc -O2 -s -o "$H/stacks.exe" "$H/stacks.c" -ldbghelp -lpsapi
if python3 -I -c 'import ctypes; ctypes.CDLL("libwayland-client.so.0").wl_display_create_queue_with_name' 2>/dev/null; then
  rm -f "$H/libwlqueue.so"; echo "libwayland is new enough"
else
  cc -O2 -s -shared -fPIC -o "$H/libwlqueue.so" "$H/wlqueue.c" -l:libwayland-client.so.0 2>/dev/null ||
    cc -O2 -s -shared -fPIC -o "$H/libwlqueue.so" "$H/wlqueue.c"
  echo "libwayland lacks one function: added by linux/libwlqueue.so"
fi

echo "==> patches for Wine"
"$V/env.sh" wineserver -k || true; "$V/env.sh" wineserver -w   # nothing may run on the old files
patch() {   # patch <file> <script>; the first file stays as .orig, and a Wine fetched later by setup.sh replaces it
  local f="$1" n="$(basename "$1")"
  if python3 -I "$H/winefix/$2" "$f" "$f.new" 2>/dev/null; then cp -p "$f" "$f.orig"
  elif [ -f "$f.orig" ] && python3 -I "$H/winefix/$2" "$f.orig" "$f.new" >/dev/null && cmp -s "$f.new" "$f"; then rm -f "$f.new"; echo "$n: patched already"; return
  else rm -f "$f.new"; echo "$n: left as it is, this Wine build is not the one the patch was made for"; return; fi
  chmod --reference="$f.orig" "$f.new"; mv -f "$f.new" "$f"
}
patch "$WINEDLLS/ntdll.dll" ntfix.py
patch "$WINEDLLS/rpcrt4.dll" rpcfix.py
patch "$WINESOS/winewayland.so" wlfix.py

if [ -z "$SCALE" ]; then
  dpi=$("$V/env.sh" wine reg query 'HKCU\Control Panel\Desktop' /v LogPixels 2>/dev/null | tr -d '\r' | sed -n 's/.*REG_DWORD *0x//p') || true
  SCALE=$(( (16#${dpi:-60} * 100 + 95) / 96 ))
fi
echo "==> Wayland driver, scale $SCALE %"
reg add 'HKCU\Software\Wine\Drivers' /v Graphics /t REG_SZ /d wayland,x11 || die "could not write to the registry"
reg add 'HKCU\Control Panel\Desktop' /v LogPixels /t REG_DWORD /d $((96 * SCALE / 100)) || die "could not write to the registry"
"$H/set-frame.sh" "$SCALE"
"$V/env.sh" wineserver -w

echo "==> launcher"
mkdir -p "$(dirname "$ENTRY")"
cat > "$ENTRY" <<END
[Desktop Entry]
Type=Application
Name=Apple Music (Verger)
Comment=The Windows app running in Wine
Exec="$H/start.sh"
Icon=$V/app/Images/Square44x44Logo.targetsize-256_altform-unplated.png
Terminal=false
Categories=AudioVideo;Audio;Player;
StartupWMClass=applemusic.exe
Actions=ForceQuit;

[Desktop Action ForceQuit]
Name=Force quit (if frozen)
Exec="$H/start.sh" --quit
END
echo "done: start it from the app menu, or with linux/start.sh"
