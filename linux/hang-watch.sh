#!/bin/bash
# hang-watch.sh [PID]: watches one copy of Apple Music and writes down what it was waiting for when its window hangs.
# hang-watch.sh --threads PID | --locks PID: only prints where its threads stand | where Wine's locks lie, for stacks.exe.
# Every 10 seconds it looks at the two threads a window needs (about 0.04 s of CPU):
#   window   the one that draws and takes clicks: alive.exe sends it a message
#   events   the one in which Wine reads what the desktop sends. It also answers GNOME's "is it still there?", so GNOME's
#            "is not responding" box is about this one. Healthy, it waits in poll(); stuck, it waits elsewhere and never runs.
#            wlqueue.c names it verger-events. Without that name it is taken to be the only thread with the app's name that waits
#            in poll(), the same one in two looks in a row.
# One of them stuck in two looks in a row: logs/kept/<time>-hung.stacks.txt (last healthy look, where every thread
# stands, twice), at most three times per run. When the app has ended, its log goes next to the first of them
# (<time>-hung.log, at most 12 MB; it can name the account), unless the start script has kept that log already.
# Of its own files the newest three logs and ten lists stay; it deletes no other file.
# It stops and restarts nothing. Each run writes a few lines to logs/hang-watch.txt. Started by start.sh.
{
H="$(cd "$(dirname "$0")" && pwd)"; V="$(dirname "$H")"
EVERY=${HANG_EVERY:-10}; K="$V/logs/kept"; NOTE="$V/logs/hang-watch.txt"
case ${1:-} in --*) pid=${2:-0};; *) pid=${1:-};; esac
if [ -z "$pid" ]; then
  for p in $(pgrep -u "$UID" -x AppleMusic.exe); do
    tr '\0' '\n' 2>/dev/null <"/proc/$p/environ" | grep -qxF "WINEPREFIX=$V/prefix" && { pid=$p; break; }
  done
fi
proc() {   # state and start time of the process, without starting a program
  local l; [ -n "$pid" ] && read -r l <"/proc/$pid/stat" 2>/dev/null || return 1
  l=${l##*) }; set -f; set -- $l; set +f; state=$1; birth=${20}
}
switches() { awk '/ctxt/{s+=$2} END{print s+0}' "$1/status"; }
threads() {   # the last number is how often the thread has run: it shows who still moves
  local t; echo "thread name state wait switches"
  for t in /proc/"$pid"/task/[0-9]*; do
    echo "${t##*/} $(tr ' ' '_' <"$t/comm") $(awk '/^State/{print $2}' "$t/status") $(cat "$t/wchan") $(switches "$t")"
  done 2>/dev/null
}
locks() {   # for stacks.exe: where Wine's own locks lie in this process, as name+offset@address (two locks have the same name); it
            # prints which thread holds each. Needs nm (binutils)
  local so l f; for so in win32u winewayland; do
    l=$(grep -m1 "/x86_64-unix/$so\.so$" "/proc/$pid/maps") || continue; f="/${l#*/}"; l=$((16#${l%%-*}))
    nm "$f" | while read -r a _ n; do
      case $n in user_mutex|surfaces_lock|display_lock|win_data_mutex) printf '%s+%x@%x ' "$so.$n" $((16#$a)) $((16#$a + l));; esac
    done
  done 2>/dev/null
}
case ${1:-} in --threads) threads; exit;; --locks) locks; exit;; esac   # start.sh, for the record of a "Force quit"
proc || exit 0; start=$birth
here() { proc && [ "$birth" = "$start" ] && [ "$state" != Z ] && [ "$state" != X ]; }   # this very process, still running
mkdir -p "$K"; LOCK="$V/logs/.hang-watch.$pid"; exec 6>>"$LOCK"; flock -n 6 || exit 0     # one recorder per copy of the app
{ exec 5<"$V/logs/last-run.log"; } 2>/dev/null   # this run's log, also after the next start has moved it away
agent() {   # an audio process of this copy's Wine prefix still runs
  local p; for p in $(pgrep -u "$UID" -x AMPLibraryAgent); do
    tr '\0' '\n' 2>/dev/null <"/proc/$p/environ" | grep -qxF "WINEPREFIX=$V/prefix" && return 0
  done; return 1
}
say() { echo "$(date '+%F %T') $*" >>"$NOTE"; }
find_reader() {   # the only thread with the app's own name that waits in poll()
  local t c l=; for t in /proc/"$pid"/task/*; do
    c=$(cat "$t/comm"); [ "$c" = verger-events ] && { echo "$t"; return; }
    [ "$c" = AppleMusic.exe ] && case "$(cat "$t/wchan")" in *poll*) l="$l $t";; esac
  done 2>/dev/null; set -- $l; [ $# = 1 ] && echo "$1"
}
look() {   # sets window and events to ok, STUCK, none (no window yet or any more) or unknown
  local s
  here || { window=none; events=unknown; return; }
  timeout 15 "$V/env.sh" wine "$H/alive.exe" >/dev/null 2>&1 5<&- 6>&-
  case $? in 0) window=ok;; 1) window=none;; 2|124) window=STUCK;; *) window=unknown;; esac   # others: the probe could not run
  events=unknown
  [ -z "$reader" ] || [ -d "$reader" ] || reader=
  if [ -z "$reader" ]; then   # a busy reader or another thread in poll() at that moment must not decide it
    c=$(find_reader)
    if [ -n "$c" ] && [ "$c" = "$cand" ]; then times=$((times + 1)); else cand=$c; times=1; fi
    [ -n "$c" ] && { [ $times -ge 2 ] || [ "$(cat "$c/comm" 2>/dev/null)" = verger-events ]; } && { reader=$c; seen=; say "events thread ${reader##*/}"; }
  fi
  if [ -n "$reader" ] && s=$(switches "$reader" 2>/dev/null); then
    case "$(cat "$reader/wchan" 2>/dev/null)" in
      *poll*) events=ok;;
      *) [ "$s" = "$seen" ] && events=STUCK || events=ok;;    # not waiting for the desktop, and it has not run since the last look
    esac
    seen=$s
  fi
}
stacks() {   # not killed when it takes long: the threads it has just stopped for reading would stay stopped
  local s i; command -v nm >/dev/null || echo "(who holds Wine's locks is missing: nm is not installed, it is in the package binutils)"
  WINEDEBUG=-all "$V/env.sh" wine "$H/stacks.exe" $(locks) AppleMusic.exe AMPLibraryAgent.exe 2>/dev/null 5<&- 6>&- & s=$!
  for i in $(seq 40); do kill -0 $s 2>/dev/null || return 0; sleep 0.5; done; echo "(the list takes longer than 20 s)"
}
record() {
  local i d="$K/$(date +%Y-%m-%d_%H%M%S)-hung"; first=${first:-$d}
  say "HANG (window $window, events $events), last healthy look $ok, written to ${d##*/}.stacks.txt"
  { echo "Apple Music (process $pid, started $(ps -o lstart= -p "$pid")) hangs: window $window, events $events (thread ${reader##*/})."
    echo "last healthy look: $ok   recorded: $(date '+%F %T')"
    echo "--- memory and graphics card"; grep -E 'VmRSS|VmSwap|Threads' "/proc/$pid/status"; timeout 5 nvidia-smi --query-gpu=utilization.gpu,memory.used --format=csv,noheader 2>/dev/null
    echo "--- default sound output"; timeout 5 pactl get-default-sink 2>/dev/null
    for i in 1 2; do
      echo "=== look $i, $(date +%T)"
      here || { echo "the app has ended"; break; }
      threads; here && stacks
      here || echo "the app ended during this look: what is above can belong to a newer copy"
      [ $i = 1 ] && sleep 5
    done; } >"$d.stacks.txt" 2>&1
  ls -1t "$K"/*-hung.stacks.txt 2>/dev/null | tail -n +11 | while IFS= read -r i; do rm -f "$i"; done
}
keep_hang_log() {   # once, at the end of a run that hung
  local n; [ -n "$first" ] && [ -e /proc/self/fd/5 ] && [ ! -e "$first.log" ] || return 0
  # the audio process writes on for about ten seconds after the window has gone: wait until it has ended and the log is quiet
  local a b=x i; for i in $(seq 20); do
    a=$(stat -L -c %s /proc/self/fd/5); [ "$a" = "$b" ] && ! agent && break; b=$a; sleep 1
  done
  [ "$(stat -L -c %i.%W /proc/self/fd/5)" != "$(cat "$K/.last" 2>/dev/null)" ] || return 0   # the start script has it
  # the start script may have kept this log already (crash, Restart): the same text, or the same beginning
  for n in $(ls -1t "$K" | grep '\.log$' | head -n 3); do cmp -s -n "$(stat -c %s "$K/$n")" "$K/$n" /proc/self/fd/5 && return 0; done
  n=$(stat -L -c %s /proc/self/fd/5)
  if [ "$n" -le 12000000 ]; then cat <&5; else head -c 2000000 /proc/self/fd/5; printf '\n[... the middle of the log is left out ...]\n'; tail -c 10000000 /proc/self/fd/5; fi >"$first.log"
  ls -1t "$K"/*-hung.log 2>/dev/null | tail -n +4 | while IFS= read -r n; do rm -f "$n"; done   # the newest three
}
ok="none since $(date '+%F %T')"; bad=0; n=0; hung=; first=; reader=; seen=; cand=; times=0
say "watching process $pid"
while here; do
  look; here || break
  if [ $window = STUCK ] || [ $events = STUCK ]; then
    bad=$((bad + 1))
    [ $bad = 1 ] && say "no answer (window $window, events $events), last healthy look $ok"
    if [ $bad = 2 ]; then
      hung=1
      if [ $n -lt 3 ]; then n=$((n + 1)); record; else say "HANG (window $window, events $events), not written down: three are enough"; fi
    fi
  else
    [ $bad -gt 0 ] && say "answers again"
    bad=0; hung=; [ $window = ok ] && ok=$(date '+%F %T')
  fi
  here && timeout "$EVERY" tail --pid="$pid" -f /dev/null 2>/dev/null 5<&- 6>&-   # returns early when the app ends
done
say "process $pid has ended; last healthy look $ok$([ $bad -gt 0 ] && echo ' (it did not answer at the end)')"
keep_hang_log
rm -f "$LOCK"
exit 0
}
