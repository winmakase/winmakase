#!/usr/bin/env bash
# Builds the answer key's environment from nothing: Arch Linux with Omarchy's
# Hyprland in ~/winmakase-hyprkey, inside WSL, with no root.
# Run it again to continue where it stopped.
set -euo pipefail

# Pins. Omarchy d7fd1fb6 (2026-12-22) is written against Hyprland 0.57.2
# (default/hypr/wide-gamut.lua names it) and installs Arch's own package, so the
# packages are Arch's as they stood the day before.
bootstrap=2026.12.01
bootstrap_sha256=9aae9261f3cbbbec396f73ca0173834f0f451e33679ad753f1a80a0dec7eeb0c
bootstrap_signer=3E80CA1A8B89F69CBA57D98A76A5EF9054449A5C # Pierre Schmitz
snapshot=2026/12/21
packages=(hyprland)
here=$(cd "$(dirname "$0")" && pwd)
# For a shared lab, set OMARCHY_TARBALL to the archive's path inside WSL.
omarchy=${OMARCHY_TARBALL:-$here/../../.wip/dl/omarchy-d7fd1fb6b7.tar.gz}
omarchy_sha256=684a18b8ca83e9bec399864dd55a697a75189501fb3d6f9a2aca3eb63c22420b
# Three protocols the recorder's own clients speak, from Hyprland's source at its tag.
protocols=https://raw.githubusercontent.com/hyprwm/Hyprland/v0.57.2/protocols
keyboard_sha256=7ad7870003ecd592cae47dc19d277a609b7f18fd7b7be012623cf3225a7294f5
layer_sha256=87e0b9c837aecd6977f76f3c47d73088b7159871f5d979dc1840f6cadb5e2ed8
pointer_sha256=3ff6d540be0bc5228195bf072bde42117ea17945a5c2061add5d3cf97d6bb524

base=${HYPRKEY_HOME:-$HOME/winmakase-hyprkey}
root=$base/root
archive=https://archive.archlinux.org
mkdir -p "$base"/{dl,share,gnupg,bin,build}
chmod 700 "$base/gnupg"
say() { printf '%s %s\n' "$(date +%T)" "$*"; }

file=archlinux-bootstrap-$bootstrap-x86_64.tar.zst
if [[ ! -e $base/dl/$file ]]; then
  say "fetching $file"
  curl -fsS --retry 3 -o "$base/dl/$file.part" "$archive/iso/$bootstrap/$file"
  curl -fsS --retry 3 -o "$base/dl/$file.sig" "$archive/iso/$bootstrap/$file.sig"
  mv "$base/dl/$file.part" "$base/dl/$file"
fi
sha256sum --quiet -c <<<"$bootstrap_sha256  $base/dl/$file"
export GNUPGHOME=$base/gnupg
gpg --list-keys "$bootstrap_signer" &>/dev/null ||
  gpg --batch --quiet --auto-key-locate clear,wkd --locate-external-key pierre@archlinux.org >/dev/null
gpg --batch --status-fd 1 --verify "$base/dl/$file.sig" "$base/dl/$file" 2>/dev/null |
  grep -q "^\[GNUPG:\] VALIDSIG .*$bootstrap_signer" || { echo "the bootstrap's signature is not good" >&2; exit 1; }
gpgconf --kill all
say "bootstrap verified"

if [[ ! -e $base/unpacked ]]; then
  say "unpacking"
  mkdir -p "$root"
  gcc -O2 -o "$base/build/unzstd" "$here/unzstd.c" -l:libzstd.so.1
  "$base/build/unzstd" <"$base/dl/$file" |
    unshare --user --map-root-user tar -x --no-same-owner --strip-components=1 -C "$root"
  touch "$base/unpacked"
fi

# One user is mapped, so pacman can't drop to its download user or sandbox itself.
sed -i -e 's/^DownloadUser/#&/' -e 's/^#DisableSandbox.*/DisableSandbox/' -e 's/^CheckSpace/#&/' "$root/etc/pacman.conf"
grep -q '^DisableSandbox' "$root/etc/pacman.conf" || sed -i 's/^\[options\]/&\nDisableSandbox/' "$root/etc/pacman.conf"
echo "Server = $archive/repos/$snapshot/\$repo/os/\$arch" >"$root/etc/pacman.d/mirrorlist"
cat /etc/resolv.conf >"$root/etc/resolv.conf"

if [[ ! -e $base/keyed ]]; then
  say "making pacman's keyring"
  "$here/enter.sh" root pacman-key --init
  "$here/enter.sh" root pacman-key --populate archlinux
  touch "$base/keyed"
fi
if [[ ! -e $base/installed ]]; then
  say "installing ${packages[*]} from $snapshot"
  "$here/enter.sh" root pacman -Syu --noconfirm --needed "${packages[@]}"
  touch "$base/installed"
fi
"$here/enter.sh" root pacman -Q >"$base/share/packages.txt"

sha256sum --quiet -c <<<"$omarchy_sha256  $omarchy"
mkdir -p "$root/usr/share/omarchy"
tar -xzf "$omarchy" --strip-components=1 -C "$root/usr/share/omarchy"

say "building the recorder's clients"
fetch() { [[ -e $base/build/$1 ]] || curl -fsS --retry 3 -o "$base/build/$1" "$protocols/$1"; sha256sum --quiet -c <<<"$2  $base/build/$1"; }
fetch virtual-keyboard-unstable-v1.xml "$keyboard_sha256"
fetch wlr-layer-shell-unstable-v1.xml "$layer_sha256"
fetch wlr-virtual-pointer-unstable-v1.xml "$pointer_sha256"
cp "$root"/usr/share/wayland-protocols/{stable/xdg-shell/xdg-shell,staging/xdg-activation/xdg-activation-v1,unstable/pointer-constraints/pointer-constraints-unstable-v1}.xml "$base/build/"
HYPRKEY_SHARE=$base/build "$here/enter.sh" root bash -euc '
  cd /share
  for each in xdg:xdg-shell layer:wlr-layer-shell-unstable-v1 keys:virtual-keyboard-unstable-v1 mouse:wlr-virtual-pointer-unstable-v1 \
    activation:xdg-activation-v1 constraints:pointer-constraints-unstable-v1; do
    wayland-scanner client-header "${each#*:}.xml" "${each%%:*}.h"
    wayland-scanner private-code "${each#*:}.xml" "${each%%:*}.c"
  done'
build=(gcc -O2 -Wall -I "$base/build" -idirafter "$root/usr/include")
wayland=("$root/usr/lib/libwayland-client.so.0" -Wl,--allow-shlib-undefined)
"${build[@]}" -o "$base/bin/talk" "$here/talk.c"
"${build[@]}" -o "$base/bin/window" "$here/window.c" "$base"/build/{xdg,layer,activation,constraints}.c "${wayland[@]}"
"${build[@]}" -o "$base/bin/keyboard" "$here/keyboard.c" "$base/build/keys.c" "${wayland[@]}"
"${build[@]}" -o "$base/bin/pointer" "$here/pointer.c" "$base/build/mouse.c" "${wayland[@]}"
"${build[@]}" -shared -fPIC -o "$base/bin/node.so" "$here/node.c"
say "ready: $(grep '^hyprland ' "$base/share/packages.txt")"
