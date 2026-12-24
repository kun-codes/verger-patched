#!/usr/bin/env bash
set -euo pipefail

D="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT=${1:-"$D/verger.deb"}

command -v apt-cache >/dev/null 2>&1 || {
  echo "error: apt-cache is required to build the Debian metapackage" >&2
  exit 1
}
command -v dpkg-deb >/dev/null 2>&1 || {
  echo "error: dpkg-deb is required to build the Debian metapackage" >&2
  exit 1
}

apt_pick() {
  local p alt found
  resolved=()
  missing=()
  for p in "$@"; do
    found=
    for alt in ${p//|/ }; do
      if apt-cache show "$alt" >/dev/null 2>&1; then
        resolved+=("$alt")
        found=1
        break
      fi
    done
    [ -n "$found" ] || missing+=("$p")
  done
}

packages=()
while IFS= read -r p; do
  [ -z "$p" ] || packages+=("$p")
done < "$D/dependencies"

apt_pick "${packages[@]}"
for p in "${missing[@]}"; do
  # rustup is installed from rustup.rs on releases without a package.
  if [ "$p" != rustup ]; then
    echo "error: no available package for dependency '$p'" >&2
    exit 1
  fi
done

deps=
for p in "${resolved[@]}"; do
  deps+="${deps:+, }$p"
done
if [ -z "$deps" ]; then
  echo "error: no dependencies resolved for the Debian metapackage" >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir -p "$work/DEBIAN" "$(dirname "$OUT")"
chmod 755 "$work" "$work/DEBIAN"   # mktemp and a strict umask leave them closed, which dpkg-deb refuses
sed "s|@DEPENDS@|$deps|" "$D/control.in" > "$work/DEBIAN/control"
dpkg-deb --root-owner-group --build "$work" "$OUT"
