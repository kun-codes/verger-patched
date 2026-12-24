#!/bin/bash
# Starts the app with the settings a Linux desktop needs, or recovers a copy that hangs. Set up by install.sh.
#   start.sh          start
#   start.sh --quit   stop everything that belongs to this Wine prefix
# It stays while the app runs: it starts again when a start stalls (three starts in all), and after a crash. Logs: logs/kept/.
{   # bash reads to the closing brace before it runs anything: this script stays for hours, and would otherwise read on in a
    # file that was replaced meanwhile
H="$(cd "$(dirname "$0")" && pwd)"; V="$(cd "$H/.." && pwd)"
export PATH="/usr/local/bin:/usr/bin:/bin:$PATH"   # the system's python3 runs the media-key bridge, not one from conda or similar
LOCK="$H/.start.lock"
# libwayland before 1.23 lacks one function; without it Wine's Wayland driver cannot load (see wlqueue.c)
# Found by its name through LD_LIBRARY_PATH, because LD_PRELOAD cannot hold a path with a space.
# The same library shows the desktop's own mouse pointer; env.sh gives Wine a home folder of its own, so tell it which one that is.
export VERGER_CURSOR_THEME="$(gsettings get org.gnome.desktop.interface cursor-theme 2>/dev/null | tr -d "'")"
export VERGER_CURSOR_SIZE="$(gsettings get org.gnome.desktop.interface cursor-size 2>/dev/null)"
[ -n "$VERGER_CURSOR_THEME" ] || unset VERGER_CURSOR_THEME
# When the picture stood still and that library had to help, it writes a line there (time and reason).
export VERGER_NOTES="$V/logs/hang-watch.txt"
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
# Wine writes this line when the app builds the pages of its window, 2 to 3 seconds after the start: it was in every start
# that worked and in none that stalled. (The audio process's "ASL logging to file" is no such sign: a start within ten
# seconds of a normal close takes over the old audio process, and the line is missing.)
came_up() { grep -aqm1 'AMP\.UI\.Views\.VideoPlaybackPage' "$V/logs/last-run.log" 2>/dev/null; }
# That line is one of Wine's "err" lines. With a WINEDEBUG of your own that leaves them out, the log cannot say whether a
# start came up, and a log without it is not taken for a start that failed.
err_on() { grep -aqm1 '^[0-9a-f]*:err:' "$V/logs/last-run.log" 2>/dev/null; }
ended() { for _ in $(seq "$1"); do [ -n "$(running AppleMusic.exe)" ] || return 0; sleep 0.5; done; return 1; }
quit_all() { : >"$H/.stopped"; "$V/env.sh" wineserver -k 8>&- 9>&-; ended 20; }
stopped_at() { stat -c %Y "$H/.stopped" 2>/dev/null || echo 0; }   # when this script last stopped the app
say_error() { zenity --error --text="$1" 2>/dev/null 9>&- || kdialog --error "$1" 2>/dev/null 9>&- || echo "$1" >&2; }
note() { notify-send -a "Apple Music (Verger)" "Apple Music" "$1" >/dev/null 2>&1 9>&- || true; }
# 0: the window answers, 1: there is none, else: it hangs. With "shown" only a window that the app has put on the screen counts.
window() { timeout 15 "$V/env.sh" wine "$H/alive.exe" "$@" >/dev/null 2>&1 9>&-; }
# The same for a start: no only for a missing window ($1 = shown) or one that does not answer (2, or 124: no result in 15
# seconds). A probe that could not run says nothing about the app, and the copy is left alone.
fine() { window "$@"; case $? in 2|124) return 1;; 1) [ "${1:-}" != shown ];; esac; }

# apple-music.sh keeps the logs of the last two starts only, so the log of a crash was gone after two clicks. The log of a
# start that crashed, waited for a lock or never came up, or that the user stopped, is copied to logs/kept/ (prints the copy's
# path); the newest ten stay.
# Like every log of the app it can name the account: look through it before you share it.
keep_log() {   # $1: the reason, or nothing: taken from the log
  local log="$V/logs/last-run.log" k="$V/logs/kept"
  [ -s "$log" ] && mkdir -p "$k" || return 0
  ( flock -w 5 7 || exit 0   # a start and a "Force quit" at the same moment keep it once
    why="${1:-}"
    id=$(stat -c %i.%W "$log" 2>/dev/null) || exit 0
    [ "$(cat "$k/.last" 2>/dev/null)" != "$id" ] || exit 0   # this log is there already
    if [ -z "$why" ]; then
      if crash_logged; then why=crash
      elif grep -aqm1 'RtlpWaitForCriticalSection .* wait timed out' "$log"; then why=lock
      elif err_on && ! came_up; then why=no-start
      else exit 0; fi
    fi
    dst="$k/$(date -r "$log" +%Y-%m-%d_%H%M%S)-$why"; while [ -e "$dst.log" ]; do dst="$dst+"; done; dst="$dst.log"
    if [ "$(stat -c %s "$log")" -le 30000000 ]; then cp "$log" "$dst"
    else { head -c 5000000 "$log"; printf '\n[... the middle of the log is left out ...]\n'; tail -c 20000000 "$log"; } >"$dst"; fi
    echo "$id" >"$k/.last"
    ls -1t "$k"/*.log 2>/dev/null | tail -n +11 | while IFS= read -r f; do rm -f "$f" "${f%.log}.stacks.txt"; done
    echo "$dst"
  ) 7>>"$k/.lock" 8>&- 9>&-
}
# Next to a kept log ($1): where every thread of the app stands, as module+offset. Only while the app still runs. $2: seconds.
# Linux's own list stands before and after it: which threads have run in between, and what the others wait for.
stacks_to() {
  local p; [ -n "${1:-}" ] && [ -f "$H/stacks.exe" ] && p=$(running AppleMusic.exe) && [ -n "$p" ] || return 0
  { "$H/hang-watch.sh" --threads "$p"
    WINEDEBUG=-all timeout "${2:-12}" "$V/env.sh" wine "$H/stacks.exe" $("$H/hang-watch.sh" --locks "$p") AppleMusic.exe AMPLibraryAgent.exe
    "$H/hang-watch.sh" --threads "$p"; } >"${1%.log}.stacks.txt" 2>/dev/null 8>&- 9>&-
}

if [ "${1:-}" = "--quit" ]; then
  # A start in progress holds the lock and has no app process yet: go on until none was in progress.
  exec 8>>"$LOCK"
  log=$(keep_log); case "$log" in *-no-start*.log) stacks_to "$log";; esac   # a start that never came up: say where it waits
  # "Force quit" on a copy that runs: something was wrong with it, even if its window still answers. Keep what can tell.
  [ -z "$log" ] && [ -n "$(running AppleMusic.exe)" ] && ! crash_logged && stacks_to "$(keep_log force-quit)" 5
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
    if [ -n "$crashed" ]; then keep_log crash >/dev/null; elif [ $w != 0 ]; then stacks_to "$(keep_log hang)"; else stacks_to "$(keep_log restart)" 5; fi
    quit_all || { say_error "The old Apple Music process did not stop."; exit 1; }
  fi
fi
# Nothing of the app is left, or only the audio process of a copy that crashed: start with a fresh Wine. Otherwise the new copy
# waits for the dead audio process for ever (a spinner), or takes over the old one and stays silent. After a normal end the
# audio process goes on for about ten seconds, and a new copy can use it.
if [ -z "$(running AppleMusic.exe)" ] && { [ -z "$(running AMPLibraryAgent)" ] || [ -n "$(running winedbg)" ] || crash_logged; }; then
  quit_all >/dev/null 2>&1; timeout 10 "$V/env.sh" wineserver -w >/dev/null 2>&1 9>&-
fi

keep_log >/dev/null   # of the start before this one, which apple-music.sh now moves away
# The mark "this log is kept" holds for the log that is there now. On a file system without birth times a later log can get
# the same number, and would then not be kept.
rm -f "$V/logs/kept/.last"
began=$(date +%s)
# Wine's server first, with memory instead of files in /tmp for what the app's processes share (see memsect.c). Only the server
# gets the library. If this fails, Wine starts its server by itself, as without it.
[ -f "$H/libmemsect.so" ] && LD_LIBRARY_PATH="$H${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" LD_PRELOAD="libmemsect.so${LD_PRELOAD:+:$LD_PRELOAD}" timeout 10 "$V/env.sh" wineserver >/dev/null 2>&1 9>&-
# apple-music.sh writes logs/last-run.log; without the redirect a second copy goes to the system journal.
"$V/apple-music.sh" >/dev/null 2>&1 9>&- &
session=$!
# Keeps the lock until the new process is visible to the check above, or until this start has ended without one.
( for _ in $(seq 120); do
    [ -z "$(running AppleMusic.exe)" ] && kill -0 $session 2>/dev/null || break
    sleep 0.5
  done ) >/dev/null 2>&1 &
exec 9>&-

# This script stays while the app runs, for two things that have happened: a start that stalls before the window works (the
# only way out was "Force quit" and a second try), and a crash, after which the app only says that it has to be reopened.
pid=
for _ in $(seq 240); do
  pid=$(running AppleMusic.exe); [ -z "$pid" ] && kill -0 $session 2>/dev/null || break
  sleep 0.5
done
[ -n "$pid" ] || exit 0
# A start that works writes its line (see came_up) after 2 to 3 seconds; a WINEDEBUG of your own without "err" leaves it
# out. A start is stalled when
#   - it has not written that line after 20 seconds and has no window on the screen that answers, in two probes; or
#   - it has written it, also later than that, but its window does not answer in four probes over 15 seconds or more. (On 21
#     December the window of such a start never answered: its window thread waited inside CoreMessaging.) A window that
#     answers once, or none (closed meanwhile), is no stall.
# A stalled start: keep its log and where its threads wait, stop it, and start again, three starts in all. Each stalled
# start takes about 25 to 80 seconds. After the third the copy is left as it is, and a click on the icon offers to restart it.
# A start whose window is there and answers is left alone, whatever it shows.
for _ in $(seq 40); do came_up && break; kill -0 "$pid" 2>/dev/null || break; sleep 0.5; done
tries=${VERGER_RETRIED:-0}; case "$tries" in [0-9]) ;; *) tries=0;; esac   # starts before this one that stalled
stalled=
if kill -0 "$pid" 2>/dev/null; then
  came_up || fine shown || { sleep 5; came_up || fine shown; } || stalled=1
  if [ -z "$stalled" ] && came_up; then
    stalled=1
    for k in 1 2 3 4; do
      fine && { stalled=; break; }
      [ "$k" = 4 ] || sleep 5
    done
  fi
fi
if [ -n "$stalled" ] && kill -0 "$pid" 2>/dev/null && [ "$(stopped_at)" -le "$began" ]; then
  if [ "$tries" -lt 2 ]; then
    note "The start stalled. Trying again ($((tries + 2)) of 3)."
    stacks_to "$(keep_log stall)"
    # A "Force quit" while the note was up wins: no new start. (A copy that ended by itself meanwhile is started again.)
    [ "$(stopped_at)" -le "$began" ] || exit 0
    quit_all
    VERGER_RETRIED=$((tries + 1)) exec "$H/$(basename "$0")"
  fi
  note "The start stalled three times. Click the icon again to restart it (choose Restart if asked)."
fi
# Writes down where the app waits when its window stops answering (logs/kept/*-hung*); it only looks.
[ -x "$H/hang-watch.sh" ] && { "$H/hang-watch.sh" "$pid" >/dev/null 2>&1 9>&- & }
# Until the app's process has ended. (tail looks once a second and starts nothing; the loop is for a tail without --pid.)
tail --pid="$pid" -f /dev/null 2>/dev/null; while kill -0 "$pid" 2>/dev/null; do sleep 2; done
agent=$(running AMPLibraryAgent)   # after a normal close the audio process goes on for about ten seconds
sleep 1
# Ended by a crash: start it again, as the app's own message asks ("You'll need to reopen Apple Music"). A crash is: the
# audio process had crashed (the log holds a crash and that process is gone), or the window process ended in a fault (the
# crash stands at the end of the log). Not after a stop from this script, not after less than a minute, and not more than
# twice in ten minutes, so that a crash that comes back does not go round for ever. (A fault while the app closes after a
# normal close would count as a crash too; none was seen.)
by_fault() { tail -n 60 "$V/logs/last-run.log" 2>/dev/null | grep -aq '^wine: Unhandled '; }
if crash_logged && { [ -z "$agent" ] || by_fault; } && [ "$(stopped_at)" -le "$began" ] && [ $(( $(date +%s) - began )) -ge 60 ]; then
  now=$(date +%s); recent=$(awk -v t=$((now - 600)) '$1 >= t' "$H/.reopened" 2>/dev/null)
  if [ "$(printf '%s\n' $recent | grep -c .)" -lt 2 ]; then
    printf '%s\n' $recent "$now" >"$H/.reopened"
    note "It had crashed. Starting it again."
    unset VERGER_RETRIED; exec "$H/$(basename "$0")"
  fi
  keep_log crash >/dev/null
  note "It crashed again. Not started again: its logs are in logs/kept."
fi
exit 0
}
