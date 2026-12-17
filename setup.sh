#!/usr/bin/env bash
set -euo pipefail
D="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$D"

APP_VERSION=1.1792.39941.0
PKG=AppleInc.AppleMusicWin_nzyj5cx40ttqa
WINE_URL=https://github.com/Kron4ek/Wine-Builds/releases/download/11.18/wine-11.18-staging-tkg-amd64-wow64.tar.xz
WINE_SHA=a903e2c6f555ee897e764b3525f1163c8ca129fd257933ea570d4070bf47e1c3
FIREFOX_URL="https://download-installer.cdn.mozilla.net/pub/firefox/releases/62.0.3/win64/ach/Firefox%20Setup%2062.0.3.exe"
FIREFOX_SHA=721977f36c008af2b637aedd3f1b529f3cfed6feb10f68ebe17469acb1934986
D3DC_SHA=0427b16ffb7d2f6f2d611cc9f0520f42c70bcbfbdc2fc0d47e8735fd1c79a308
SELAWIK_URL=https://github.com/microsoft/Selawik/releases/download/1.01/Selawik_Release.zip
VCREDIST_URL=https://aka.ms/vs/17/release/vc_redist.x64.exe
WEBVIEW2_URL="https://go.microsoft.com/fwlink/?linkid=2124701"
EULA_URL=https://www.apple.com/legal/internet-services/itunes/
DL="$D/.setup-downloads"
R="$D/stubs/redist"
VCRT="vcruntime140 vcruntime140_1 msvcp140 msvcp140_1 msvcp140_2 msvcp140_atomic_wait msvcp140_codecvt_ids"

say()  { printf '\n\033[1;35m==> %s\033[0m\n' "$*"; }
warn() { printf '\033[1;33mwarning: %s\033[0m\n' "$*"; }
die()  { printf '\033[1;31merror: %s\033[0m\n' "$*" >&2; exit 1; }

usage() {
  cat <<EOF
usage: ./setup.sh [AppleMusic.msixbundle] [--no-deps] [--accept-eula]

  AppleMusic.msixbundle  your copy of the app (default: ./AppleMusic.msixbundle)
  --no-deps              do not install system packages (unknown distro, or done by hand)
  --accept-eula          accept Apple's terms without asking ($EULA_URL)

Safe to run again: finished steps are skipped.
EOF
  exit "${1:-0}"
}

BUNDLE="" DEPS=1 EULA=""
for a in "$@"; do
  case $a in
    --no-deps) DEPS=0 ;;
    --accept-eula) EULA=y ;;
    -h|--help) usage ;;
    -*) usage 1 ;;
    *) BUNDLE=$a ;;
  esac
done

get() {
  local url=$1 out="$DL/$2" sha=${3:-}
  mkdir -p "$DL"
  if [ ! -s "$out" ]; then
    curl -fL --retry 3 -o "$out.part" "$url"
    mv "$out.part" "$out"
  fi
  if [ -n "$sha" ] && ! echo "$sha  $out" | sha256sum -c --quiet 2>/dev/null; then
    rm -f "$out"; die "checksum mismatch for $2"
  fi
}

apt_pick() {
  local p alt out=()
  for p in "$@"; do
    for alt in ${p//|/ }; do
      if apt-cache show "$alt" >/dev/null 2>&1; then out+=("$alt"); break; fi
    done
  done
  echo "${out[@]}"
}

install_deps() {
  . /etc/os-release
  case " ${ID:-} ${ID_LIKE:-} " in
    *" arch "*)
      say "Packages (pacman)"
      sudo pacman -S --needed rustup gcc mingw-w64-gcc zenity python-fonttools python-gobject unzip 7zip cabextract curl xz git \
        libpulse ffmpeg flac noto-fonts noto-fonts-cjk \
        freetype2 fontconfig gnutls vulkan-icd-loader wayland libxkbcommon alsa-lib mesa libunwind
      ;;
    *" debian "*|*" ubuntu "*)
      say "Packages (apt)"
      sudo apt-get update
      sudo apt-get install -y --no-install-recommends $(apt_pick \
        gcc libc6-dev zenity gcc-mingw-w64-x86-64 binutils-mingw-w64-x86-64 mingw-w64-x86-64-dev mingw-w64-tools \
        python3-fonttools python3-gi unzip p7zip-full cabextract curl xz-utils git ca-certificates \
        pulseaudio-utils ffmpeg flac fonts-noto-core fonts-noto-cjk \
        libfreetype6 libfontconfig1 'libgnutls30t64|libgnutls30' libvulkan1 libwayland-client0 \
        libxkbcommon0 libpulse0 'libasound2t64|libasound2' libgl1 'libunwind8|libunwind-18' rustup)
      if ! command -v rustup >/dev/null; then
        curl --proto '=https' -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none --no-modify-path
      fi
      ;;
    *)
      die "unknown distribution '${ID:-?}': install the packages listed in the README, then run ./setup.sh --no-deps"
      ;;
  esac
}

if [ -e /etc/NIXOS ]; then
  if [ -z "${VERGER_FHS:-}" ]; then
    say "NixOS: entering the FHS environment from shell.nix"
    F="$(nix-build --no-out-link "$D/shell.nix")"
    exec "$F/bin/verger-fhs" "$D/setup.sh" "$@"
  fi
elif [ "$DEPS" = 1 ]; then
  install_deps
fi
export PATH="$HOME/.cargo/bin:$PATH"

say "Checking tools"
for t in rustup x86_64-w64-mingw32-gcc x86_64-w64-mingw32-dlltool x86_64-w64-mingw32-objdump python3 unzip 7z cabextract curl tar sha256sum; do
  command -v "$t" >/dev/null || die "'$t' not found"
done
python3 -c "import fontTools" 2>/dev/null || die "Python module fontTools not found"
rustup default >/dev/null 2>&1 || rustup default stable
rustup target add x86_64-pc-windows-gnu

say "Wine 11.18 staging-tkg"
if [ ! -x wine/bin/wine ]; then
  get "$WINE_URL" wine.tar.xz "$WINE_SHA"
  rm -rf wine && mkdir wine
  tar xf "$DL/wine.tar.xz" -C wine --strip-components=1
fi
[ -d wine/include/wine/windows ] || die "wine/include/wine/windows missing: this Wine has no headers"
wine/bin/wine --version

say "Apple Music app"
identver() { grep -o '<Identity [^>]*' | head -1 | grep -o ' Version="[^"]*"' | cut -d'"' -f2; }
appver() { identver 2>/dev/null < app/AppxManifest.xml; }
[ -n "$BUNDLE" ] || [ -f app/AppxManifest.xml ] || BUNDLE=$D/AppleMusic.msixbundle
if [ -n "$BUNDLE" ]; then
  [ -f "$BUNDLE" ] || die "$BUNDLE not found: pass the path of your AppleMusic.msixbundle, see the README"
fi
if [ -n "$BUNDLE" ] && [ "$(appver)" != "$(unzip -p "$BUNDLE" AppxMetadata/AppxBundleManifest.xml | identver)" ]; then
  rm -rf bundle app
  unzip -q "$BUNDLE" -d bundle
  unzip -q bundle/MusicPackage_*_x64.msix -d app
fi
v=$(appver)
echo "version $v"
[ "$v" = "$APP_VERSION" ] || { [ "$v" = 1.1792.39942.0 ] && echo "app $v: tested with this fork, see README.md"; } || warn "this project targets $APP_VERSION; with $v the in-memory patches are skipped and things may break"

say "d3dcompiler_47.dll"
if [ ! -f "$R/d3dcompiler_47.dll" ]; then
  get "$FIREFOX_URL" firefox-62.0.3.exe "$FIREFOX_SHA"
  rm -rf "$DL/ff" && mkdir -p "$DL/ff"
  7z e -y -o"$DL/ff" "$DL/firefox-62.0.3.exe" core/d3dcompiler_47.dll >/dev/null
  echo "$D3DC_SHA  $DL/ff/d3dcompiler_47.dll" | sha256sum -c --quiet || die "checksum mismatch for d3dcompiler_47.dll"
  cp "$DL/ff/d3dcompiler_47.dll" "$R/"
fi

say "Segoe UI fonts (from Selawik)"
if ! ls "$R"/fonts/segoeui*.ttf >/dev/null 2>&1; then
  get "$SELAWIK_URL" selawik.zip
  rm -rf "$DL/sel" "$DL/selflat" && mkdir -p "$DL/selflat" "$R/fonts"
  unzip -q "$DL/selawik.zip" -d "$DL/sel"
  find "$DL/sel" -iname 'selawk*.ttf' -exec cp {} "$DL/selflat/" \;
  python3 stubs/segoe.py "$DL/selflat" "$R/fonts"
fi

say "Visual C++ runtime"
if ! ls "$R"/vcrt/vcruntime140_1.dll >/dev/null 2>&1 || grep -q "Wine builtin DLL" "$R"/vcrt/*.dll; then
  get "$VCREDIST_URL" vc_redist.x64.exe
  rm -rf "$DL/vc" && mkdir -p "$DL/vc/inner" "$R/vcrt"
  cabextract -q -d "$DL/vc/outer" "$DL/vc_redist.x64.exe"
  for c in "$DL/vc/outer"/*; do cabextract -q -d "$DL/vc/inner" "$c" 2>/dev/null || true; done
  for f in $VCRT; do
    cp "$DL/vc/inner/$f.dll_amd64" "$R/vcrt/$f.dll" || die "$f.dll not found in vc_redist"
  done
fi

say "Wine prefix"
[ -f prefix/system.reg ] || ./env.sh wineboot -i
./env.sh wineserver -w

say "Building and installing the shims"
stubs/build.sh
bad=$(x86_64-w64-mingw32-objdump -p prefix/drive_c/windows/system32/{amshim,pkgshim,winrtstubs,inspps,webauthn}.dll \
  | grep -iE "DLL Name: lib(mcfgthread|winpthread|gcc_s|stdc)" || true)
[ -z "$bad" ] || die "the shims depend on a MinGW DLL that is not in the prefix: $bad"

say "WebView2 (used by the Apple sign-in page)"
if ! ls -d "prefix/drive_c/Program Files (x86)/Microsoft/EdgeWebView/Application/"[0-9]* >/dev/null 2>&1; then
  get "$WEBVIEW2_URL" webview2.exe
  ./env.sh wine "$DL/webview2.exe" /silent /install || warn "WebView2 installer failed; signing in may not work"
  ./env.sh wineserver -k
fi

say "Apple Music terms"
U=$(id -un)
S="prefix/drive_c/users/$U/AppData/Local/Packages/$PKG/Settings"
if ! grep -q "AgreedToEULA" "$S/amshim-settings.txt" 2>/dev/null; then
  if [ "$EULA" = y ]; then
    mkdir -p "$S"
    printf 'L\tAgreedToEULA\t11\t1\n' >> "$S/amshim-settings.txt"
    echo "recorded"
  else
    echo "the app shows them on first launch ($EULA_URL)"
  fi
fi

say "System checks"
[ -e /dev/ntsync ] && echo "ntsync: ok" || warn "/dev/ntsync missing: Wine works but slower (load the ntsync kernel module)"
pactl info >/dev/null 2>&1 && echo "sound: ok" || warn "no PipeWire/PulseAudio server reachable: no sound"
fc-list : family 2>/dev/null | grep -i "noto sans cjk" >/dev/null && echo "CJK fonts: ok" || warn "Noto CJK fonts missing: Asian titles will show as boxes"

say "Done"
echo "next:   linux/install.sh --scale 150    (the scale of your monitor; sharp picture, repairs for Wine, launcher)"
echo "start:  linux/start.sh, or from the app menu"
echo "quit:   linux/start.sh --quit"
