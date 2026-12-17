#!/bin/bash
# Window frame for Wine's Wayland driver: dark, and as wide as whole logical pixels, because a frame of 3.33 pixels makes the
# desktop resample (blur) the whole window. Run while the app is closed; takes effect at its next start.
#   set-frame.sh [PERCENT]   PERCENT = scale of the monitor (default 100): 4 logical pixels, at least Wine's 5 real ones
#   set-frame.sh --undo      Wine's own values again (light frame, 5 px)
V="$(cd "$(dirname "$0")/.." && pwd)"; export PATH=/usr/local/bin:/usr/bin:/bin WINEDEBUG=-all
color() { "$V/env.sh" wine reg add 'HKCU\Control Panel\Colors' /v "$1" /t REG_SZ /d "$2" /f >/dev/null 2>&1 || echo "failed: $1"; }
width() { "$V/env.sh" wine reg add 'HKCU\Control Panel\Desktop\WindowMetrics' /v BorderWidth /t REG_SZ /d "$1" /f >/dev/null 2>&1 || echo "failed: BorderWidth"; }
if [ "${1:-}" = "--undo" ]; then
  width 1
  for c in ActiveBorder InactiveBorder ButtonHilight Window Menu MenuBar InfoWindow; do color $c "255 255 255"; done
  for c in ButtonText WindowText MenuText InfoText; do color $c "0 0 0"; done
  color GrayText "106 106 106"; color ButtonFace "245 245 245"; color ButtonLight "227 227 227"; color ButtonShadow "166 166 166"; color ButtonDkShadow "106 106 106"
else
  px=$((4 * ${1:-100} / 100)); [ $px -ge 5 ] || px=5
  width $((px - 4))   # Wine adds 4
  # Wine draws the frame with the first six; the rest keep its own dialogs and menus readable on the dark face colour.
  for c in ActiveBorder InactiveBorder ButtonLight ButtonHilight ButtonShadow ButtonDkShadow ButtonFace Window Menu MenuBar InfoWindow; do color $c "32 32 32"; done
  for c in ButtonText WindowText MenuText InfoText; do color $c "240 240 240"; done
  color GrayText "150 150 150"
fi
