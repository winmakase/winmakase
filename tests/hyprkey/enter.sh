#!/usr/bin/env bash
# Runs a command inside the Arch folder with no root: a user namespace that maps
# only our own user, its own mounts and its own processes. Everything in it ends
# with the command. Nothing outside ~/winmakase-hyprkey is visible to write to.
#
#   enter.sh root <command...>   as the namespace's root, for pacman
#   enter.sh user <command...>   as uid 1000, for Hyprland, which refuses root
set -euo pipefail

base=${HYPRKEY_HOME:-$HOME/winmakase-hyprkey}
as=$1
shift
export HYPRKEY_ROOT=$base/root HYPRKEY_SHARE=${HYPRKEY_SHARE:-$base/share} HYPRKEY_AS=$as
mkdir -p "$HYPRKEY_SHARE" "$HYPRKEY_ROOT"/{share,.old}

# A clean environment: WSL's own has WAYLAND_DISPLAY and DISPLAY in it, and with
# those Hyprland would open a window on the Windows desktop.
exec env -i HYPRKEY_ROOT="$HYPRKEY_ROOT" HYPRKEY_SHARE="$HYPRKEY_SHARE" HYPRKEY_AS="$as" \
  PATH=/usr/bin:/usr/sbin LANG=C.UTF-8 TERM=dumb \
  unshare --user --map-root-user --mount --pid --fork --kill-child bash -euo pipefail -c '
    r=$HYPRKEY_ROOT
    mount --make-rprivate /
    mount --rbind "$r" "$r"
    mount -t proc proc "$r/proc"
    mount --rbind /sys "$r/sys"
    # mode=755: in a sticky /dev the kernel refuses "> /dev/null".
    mount -t tmpfs -o mode=755 tmpfs "$r/dev"
    mkdir "$r"/dev/{shm,pts,dri}
    for node in null zero full random urandom tty; do
      touch "$r/dev/$node"
      mount --bind "/dev/$node" "$r/dev/$node"
    done
    mount --rbind /dev/pts "$r/dev/pts"
    ln -s /proc/self/fd "$r/dev/fd"
    ln -s /proc/self/fd/0 "$r/dev/stdin"
    ln -s /proc/self/fd/1 "$r/dev/stdout"
    ln -s /proc/self/fd/2 "$r/dev/stderr"
    # vgem, the kernel graphics node with no graphics card behind it. Our user
    # may open its first name and not its second, and Mesa asks for the second.
    for node in card0 renderD128; do
      touch "$r/dev/dri/$node"
      mount --bind /dev/dri/card0 "$r/dev/dri/$node"
    done
    mount -t tmpfs tmpfs "$r/run"
    mount -t tmpfs tmpfs "$r/tmp"
    mount --rbind "$HYPRKEY_SHARE" "$r/share"
    # pivot_root and not chroot: a chrooted process may not make the second
    # user namespace below.
    cd "$r"
    pivot_root . .old
    cd /
    umount -l /.old
    if [[ $HYPRKEY_AS == user ]]; then
      # And no network: Omarchy starts programs at login, and they get none.
      exec unshare --net --user --map-user=1000 --map-group=1000 "$@"
    fi
    exec "$@"
  ' enter "$@"
