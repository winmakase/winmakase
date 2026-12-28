#!/usr/bin/env bash
# Records what real Hyprland answers, in WSL, after setup.sh. From Windows:
#
#   wsl -d Ubuntu -- bash /mnt/d/.../tests/hyprkey/run.sh
#
# Takes about ten minutes and replaces the fixtures. A second run gives the
# same files, so what git diff shows is a change in Hyprland or Omarchy.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
base=${HYPRKEY_HOME:-$HOME/winmakase-hyprkey}
modes=("$@")
((${#modes[@]})) || modes=(one two hotplug focus still click away corner jump beside rank turned lone pin drag homes covers tile log defaults)

for mode in "${modes[@]}"; do
  export HYPRKEY_SHARE=$base/runs/$(date +%m%d-%H%M%S)-$mode
  mkdir -p "$HYPRKEY_SHARE"
  cp -r "$base/bin" "$HYPRKEY_SHARE/bin"
  cp "$here"/{record,one,two,hotplug,focus,click,away,corner,jump,beside,rank,turned,lone,pin,drag,homes,covers,tile}.sh "$HYPRKEY_SHARE/"
  echo "$(date +%T) recording $mode in $HYPRKEY_SHARE"
  timeout --foreground 600 "$here/enter.sh" user bash /share/record.sh "$mode"

  tag=$("$here/enter.sh" user Hyprland --version-json | sed -n 's/.*"tag": "v\([^"]*\)".*/\1/p')
  commit=$("$here/enter.sh" user Hyprland --version-json | sed -n 's/.*"commit": "\([^"]*\)".*/\1/p')
  fixtures=$here/fixtures/$tag-${commit:0:8}
  case $mode in
    one) to=$fixtures/one-monitor ;;
    two) to=$fixtures/two-monitors ;;
    hotplug | homes) to=$fixtures/hotplug ;;
    focus | still | click | away | corner | jump | beside | rank) to=$fixtures/focus ;;
    turned) to=$fixtures/turned ;;
    lone) to=$fixtures/lone ;;
    pin) to=$fixtures/pin ;;
    drag) to=$fixtures/drag ;;
    covers | tile) to=$fixtures/full ;;
    log) to=$fixtures/load ;;
    defaults) to=$fixtures/defaults ;;
  esac
  mkdir -p "$to"
  if [[ $mode == log ]]; then
    { echo "# What Hyprland $tag ($commit) says is wrong while it starts and loads Omarchy's config,"
      echo "# but for $(grep -c XCursor "$HYPRKEY_SHARE/out/hyprland.log") lines about cursor pictures, which are not installed here."
      grep -E '^(WARN|ERR|CRIT)' "$HYPRKEY_SHARE/out/hyprland.log" | grep -v XCursor || true
      echo "# Printed, not logged:"
      grep xkbcommon "$HYPRKEY_SHARE/hyprland.out" | sort | uniq -c; } >"$to/warnings.txt"
  elif [[ $mode == defaults ]]; then
    cp "$HYPRKEY_SHARE/out/options.txt" "$to/"
    sed -i "1i # Hyprland $tag, commit $commit" "$to/options.txt"
  elif [[ $mode == hotplug || $mode == focus || $mode == still || $mode == click || $mode == away || $mode == corner || $mode == jump || $mode == beside || $mode == rank || $mode == turned || $mode == lone || $mode == pin || $mode == drag || $mode == homes || $mode == covers || $mode == tile ]]; then
    cp "$HYPRKEY_SHARE/out/$mode.txt" "$to/"
    sed -i "1i # Hyprland $tag, commit $commit" "$to/$mode.txt"
  else
    cp "$HYPRKEY_SHARE"/out/* "$to/"
    sed -i "1i # Hyprland $tag, commit $commit" "$to"/{start,windows,session}.txt
  fi
done
cp "$base/share/packages.txt" "$fixtures/packages.txt"
echo "$(date +%T) done: $fixtures"
