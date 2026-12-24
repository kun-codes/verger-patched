#!/bin/bash
D="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$D/logs"; [ -f "$D/logs/last-run.log" ] && mv "$D/logs/last-run.log" "$D/logs/prev-run.log"
# warn+pulse: Wine writes a line with "Underflow" each time the sound ran dry (a gap one can hear). Count: grep -c Underflow logs/last-run.log
export WINEDEBUG="${WINEDEBUG:-fixme-all,err+all,warn+debugstr,warn+seh,warn+cryptnet,warn+chain,warn+secur32,warn+pulse}"
L=1; gdbus call --session --dest org.freedesktop.portal.Desktop --object-path /org/freedesktop/portal/desktop --method org.freedesktop.portal.Settings.ReadOne org.freedesktop.appearance color-scheme 2>/dev/null | grep -q "uint32 1" && L=0
"$D/env.sh" wine reg add 'HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' /v AppsUseLightTheme /t REG_DWORD /d $L /f >/dev/null 2>&1
B=(); python3 -c "import gi" 2>/dev/null && B=(python3 "$D/stubs/mpris.py")
# Wine writes every debug string of the app twice: as OutputDebugString, and as the exception behind it. The copy is left out.
cd "$D/app" && "${B[@]}" "$D/env.sh" wine AppleMusic.exe "$@" 2>&1 | LC_ALL=C grep -a --line-buffered -vE '^[0-9a-f]{4}:warn:seh:dispatch_exception "' | tee "$D/logs/last-run.log"
