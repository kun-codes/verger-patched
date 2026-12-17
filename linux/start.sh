#!/bin/bash
# Starts the app with the settings a Linux desktop needs, or recovers a copy that hangs. Set up by install.sh.
#   start.sh          start
#   start.sh --quit   stop everything that belongs to this Wine prefix
H="$(cd "$(dirname "$0")" && pwd)"; V="$(cd "$H/.." && pwd)"
export PATH="/usr/local/bin:/usr/bin:/bin:$PATH"   # the system's python3 runs the media-key bridge, not one from conda or similar
LOCK="$H/.start.lock"
# libwayland before 1.23 lacks one function; without it Wine's Wayland driver cannot load (see wlqueue.c)
# Found by its name through LD_LIBRARY_PATH, because LD_PRELOAD cannot hold a path with a space.
[ -f "$H/libwlqueue.so" ] && export LD_LIBRARY_PATH="$H${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" LD_PRELOAD="libwlqueue.so${LD_PRELOAD:+:$LD_PRELOAD}"
# NVIDIA's EGL otherwise waits for the desktop's frame callback in every buffer swap. GNOME sends none while the window is
# minimised or covered, so the app froze. The app's frames are paced in stubs/amshim/src/d3d.rs (wait_vblank).
export __GL_SYNC_TO_VBLANK=0
# After a crash Wine starts its debugger, which hung here and kept the dead process: no sound, and the next start failed too.
# Without it the process ends at once and the app says that it has to be reopened. For a backtrace use ./apple-music.sh.
export WINEDLLOVERRIDES="winedbg.exe=d${WINEDLLOVERRIDES:+;$WINEDLLOVERRIDES}"

running() {   # the process of this folder's copy, not of another one; without dead processes nobody has collected
  local p
  for p in $(pgrep -u "$UID" -r D,R,S,T,t,I -x "$1"); do
    if tr '\0' '\n' 2>/dev/null <"/proc/$p/environ" | grep -qxF "WINEPREFIX=$V/prefix"; then echo "$p"; return; fi
  done
}
crash_logged() { grep -aqm1 '^wine: Unhandled ' "$V/logs/last-run.log" 2>/dev/null; }   # in the last start
ended() { for _ in $(seq "$1"); do [ -n "$(running AppleMusic.exe)" ] || return 0; sleep 0.5; done; return 1; }
quit_all() { "$V/env.sh" wineserver -k 8>&- 9>&-; ended 20; }
say_error() { zenity --error --text="$1" 2>/dev/null 9>&- || kdialog --error "$1" 2>/dev/null 9>&- || echo "$1" >&2; }
window() { timeout 15 "$V/env.sh" wine "$H/alive.exe" >/dev/null 2>&1 9>&-; }   # 0: answers, 1: there is none, else: hangs

if [ "${1:-}" = "--quit" ]; then
  # A start in progress holds the lock and has no app process yet: go on until none was in progress.
  exec 8>>"$LOCK"
  for _ in $(seq 40); do
    flock -n 8 && idle=1 || idle=0
    quit_all; r=$?
    [ $idle = 1 ] && exit $r
    sleep 0.5
  done
  exit 1
fi

# One start at a time: a second click while a start is in progress does nothing. While a start only waits for the answer to
# its question, that question may be hidden behind the app's window: close it and ask again, in front.
exec 9>>"$LOCK"
if ! flock -n 9; then
  pkill -u "$UID" -f '^(zenity|kdialog) .*--title[= ]Apple Music .Verger. ' || exit 0
  flock -w 5 9 || exit 0
fi

# The app allows one copy: while an old one is still there, a new one exits at once and nothing appears.
pid=$(running AppleMusic.exe)
if [ -n "$pid" ]; then
  age=$(ps -o etimes= -p "$pid" | tr -d ' ')
  agent=$(running AMPLibraryAgent)
  # The audio process has crashed: nothing plays any more, and the app only says that it has to be reopened. Replace it at once.
  crashed=; [ -z "$agent" ] && crash_logged && crashed=1
  if [ -z "$agent$crashed" ] && [ "${age:-0}" -lt 30 ]; then exit 0; fi   # still starting
  w=2; [ -n "$crashed" ] || { window; w=$?; }
  # No window any more: it is ending. Give it time, so that nobody is asked about a window that is gone.
  [ $w = 1 ] && [ -n "$agent" ] && ended 20 && pid=
  # Never stop a copy that may still work without asking. Only one that has crashed, or that has neither an audio process nor
  # an answering window, is replaced at once.
  if [ -n "$pid" ]; then
    if [ -n "$agent" ] || [ $w = 0 ]; then
      title="Apple Music (Verger)"
      text="Apple Music is already running."$'\n'"Restart it if its window is frozen or gone, or if it plays no sound."
      if command -v zenity >/dev/null; then
        zenity --question --title="$title" --ok-label="Restart" --cancel-label="Leave it" --text="$text" 2>/dev/null 9>&- &
      elif command -v kdialog >/dev/null; then
        kdialog --title "$title" --yes-label "Restart" --no-label "Leave it" --yesno "$text" 2>/dev/null 9>&- &
      else   # nothing to ask with: leave a window that answers alone, replace one that does not
        [ $w != 0 ] &
      fi
      z=$!
      # The question goes away by itself when the app ends meanwhile. Left open, it would hold the lock and no click would start.
      while kill -0 $z 2>/dev/null; do [ -n "$(running AppleMusic.exe)" ] || { kill $z; exit 0; }; sleep 0.5; done
      wait $z || exit 0
    fi
    quit_all || { say_error "The old Apple Music process did not stop."; exit 1; }
  fi
fi
# Nothing of the app is left, or only the audio process of a copy that crashed: start with a fresh Wine. Otherwise the new copy
# waits for the dead audio process for ever (a spinner), or takes over the old one and stays silent. After a normal end the
# audio process goes on for about ten seconds, and a new copy can use it.
if [ -z "$(running AppleMusic.exe)" ] && { [ -z "$(running AMPLibraryAgent)" ] || [ -n "$(running winedbg)" ] || crash_logged; }; then
  quit_all >/dev/null 2>&1; timeout 10 "$V/env.sh" wineserver -w >/dev/null 2>&1 9>&-
fi

# Keeps the lock until the new process is visible to the check above, or until this start has ended without one.
( for _ in $(seq 120); do
    [ -z "$(running AppleMusic.exe)" ] && kill -0 $$ 2>/dev/null || break
    sleep 0.5
  done ) >/dev/null 2>&1 &
# apple-music.sh writes logs/last-run.log; without the redirect a second copy goes to the system journal.
exec "$V/apple-music.sh" >/dev/null 2>&1 9>&-
