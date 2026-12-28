#!/usr/bin/env bash
# Runs inside the namespace (run.sh starts it): Hyprland with Omarchy's config,
# untouched, and one recording. Everything said to it and heard from it lands in
# /share/out.
#
#   record.sh one      a monitor, two windows, everything the shell asks
#   record.sh two      two monitors
#   record.sh hotplug  the second monitor going away and coming back
#   record.sh focus    who has the keyboard, with and without a surface of the shell
#   record.sh still    the same, and the mouse stays where it is when a window gets the focus.
#                      Where the two differ, Hyprland's jump of the mouse has decided it
#   record.sh click    the same with two monitors, and clicks: beside a surface that covers
#                      little, and on the other monitor
#   record.sh away     the same, and somebody goes to another workspace while a surface is open
#   record.sh corner   the same with a surface that covers little and wants the keyboard for itself
#   record.sh jump     where the mouse is after each of Omarchy's keys for windows and workspaces
#   record.sh beside   the same with two monitors, for the keys that go from one to the other
#   record.sh turned   what is said of two monitors when they are turned or scaled
#   record.sh lone     where the only tile is when it is to have a shape
#   record.sh pin      where a pinned window goes, and who has the keyboard then
#   record.sh drag     what Super does with the mouse: its buttons and its wheel
#   record.sh rank     which of two surfaces has the keyboard when both want it for themselves
#   record.sh homes    where each workspace and window is while its monitor is away, and
#                      after: three monitors, one gone, then all of them, back in two orders
#   record.sh covers   a window fills the monitor, and a new window, a notice, a menu and
#                      another workspace come beside it
#   record.sh tile     a tile, or a floating window, fills the monitor and is small again
#   record.sh log      only what Hyprland logs while the config loads
#   record.sh defaults every option there is and its value, with an empty config in Omarchy's place
#
# A transcript is made of steps with an empty line between them:
#   # why
#   > what was sent to the request socket
#   < its reply, whole. A reply that ends in a newline ends in an empty "< "
#   $ hyprctl's arguments, a tab between them, "< " its output, "= " its exit code
#   ! what happened some other way: a window opened, a key pressed
#   * every event that followed, in order
#   @ what the keyboard told a window or a surface, by its name (all from focus on but log and defaults)
#   ? who hears a letter typed now, and which window Hyprland calls the active one
set -uo pipefail

mode=$1
out=/share/out
export HOME=/home/omarchy USER=omarchy XDG_RUNTIME_DIR=/share/run
export OMARCHY_PATH=/usr/share/omarchy PATH=/share/bin:/usr/bin:/usr/sbin

# A home as Omarchy's installer leaves it. /share is new for every run.
mkdir -p "$out" /share/home "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
ln -sfn /share/home /home/omarchy
mkdir -p "$HOME"/.config "$HOME"/.local/state/omarchy/{current,toggles/hypr}
cp -r "$OMARCHY_PATH/config/hypr" "$HOME/.config/hypr"
cp -r "$OMARCHY_PATH/themes/tokyo-night" "$HOME/.local/state/omarchy/current/theme"
printf tokyo-night >"$HOME/.local/state/omarchy/current/theme.name"
# Our two monitors are ones Omarchy has met before. Hyprland makes up a monitor
# called FALLBACK while it has none, and Omarchy would give that one, being the
# first it sees, workspaces 1 to 10, and ours 11 to 20.
mkdir -p "$HOME/.local/state/omarchy/monitors"
printf '0\t\tKEY-1\n1\t\tKEY-2\n' >"$HOME/.local/state/omarchy/monitors/workspaces"
[[ $mode != homes ]] || printf '2\t\tKEY-3\n' >>"$HOME/.local/state/omarchy/monitors/workspaces"
cd "$HOME"

if [[ $mode == focus || $mode == still || $mode == click || $mode == away || $mode == corner || $mode == jump || $mode == beside || $mode == rank || $mode == pin || $mode == drag ||
  $mode == homes || $mode == covers || $mode == tile ]]; then
  export KEYS_TO=/share/keys # for window.c
  : >"$KEYS_TO"
fi

# --- Hyprland

# node.so and Mesa's software renderer stand in for a graphics card. The rest:
# there is no systemd here to tell, and no one to show a crash to.
hyprland() {
  env LD_PRELOAD=/share/bin/node.so GBM_ALWAYS_SOFTWARE=1 LIBGL_ALWAYS_SOFTWARE=1 \
    HYPRLAND_NO_SD_NOTIFY=1 HYPRLAND_NO_SD_VARS=1 HYPRLAND_NO_CRASHREPORTER=1 \
    Hyprland "$@" >/share/hyprland.out 2>&1
}

config=()
if [[ $mode == log ]]; then
  # Hyprland logs nothing unless told to, so this one time something comes
  # before Omarchy's config. The other recordings load it with nothing around it.
  cat >/share/log.lua <<'LUA'
hl.config({ debug = { disable_logs = false } })
dofile(os.getenv("HOME") .. "/.config/hypr/hyprland.lua")
LUA
  config=(--config /share/log.lua)
elif [[ $mode == defaults ]]; then
  : >/share/empty.lua
  config=(--config /share/empty.lua)
fi
hyprland "${config[@]}" &
hyprland_pid=$!

dir=
for ((i = 0; i < 100; i++)); do
  for found in "$XDG_RUNTIME_DIR"/hypr/*/.socket.sock; do
    [[ -S $found ]] && dir=${found%/*}
  done
  [[ $dir ]] && talk raw "$dir" j/status 2>/dev/null | grep -q configProvider && break
  sleep 0.1
done
[[ $dir ]] || { echo "Hyprland did not start:" >&2; tail -20 /share/hyprland.out >&2; exit 1; }
export HYPRLAND_INSTANCE_SIGNATURE=${dir##*/}
events=/share/events
talk listen "$dir" >"$events" &
for display in "$XDG_RUNTIME_DIR"/wayland-*; do
  [[ -S $display ]] && export WAYLAND_DISPLAY=${display##*/}
done

# --- Writing it down

mark=0 keyed=0
[[ ${KEYS_TO:-} ]] && calm=2 || calm=4
settle() { # until nothing has been heard for 0.4 s, or 0.2 with only the focus to hear of, or for 5 s in all
  local was=-1 now quiet=0
  for ((i = 0; i < 50 && quiet < calm; i++)); do
    now=$(stat -c %s "$events" ${KEYS_TO:+"$KEYS_TO"})
    [[ $now == "$was" ]] && ((++quiet)) || quiet=0
    was=$now
    sleep 0.1
  done
}
heard() {
  settle
  note
}
note() {
  tail -c +$((mark + 1)) "$events" | sed 's/^/* /' >>"$file"
  mark=$(stat -c %s "$events")
  [[ ${KEYS_TO:-} ]] || return 0
  # Each writes for itself, so between two of them there is no order to keep.
  # The letter is told in its own line, by look.
  tail -c +$((keyed + 1)) "$KEYS_TO" | grep -v ' hears 30$' | sort -s -k1,1 | sed 's/^/@ /' >>"$file"
  keyed=$(stat -c %s "$KEYS_TO")
}
begin() { file=$out/$1; printf '# %s\n' "${@:2}" >"$file"; settle; mark=$(stat -c %s "$events"); }
why() { printf '\n# %s' "$*" >>"$file"; }
ask() {
  { printf '\n'; sed 's/^/> /' <<<"$1"; talk ask "$dir" "$1"; } >>"$file"
  heard
}
ctl() {
  local text code
  text=$(hyprctl "$@" 2>&1; code=$?; printf x; exit $code)
  code=$?
  text=${text%x}
  { printf '\n$ %s' "$1"; (($# > 1)) && printf '\t%s' "${@:2}"; printf '\n'
    [[ $text ]] && printf '%s' "$text" | sed 's/^/< /'
    [[ $text && $text != *$'\n' ]] && printf '\n'
    printf '= %s\n' "$code"; } >>"$file"
  heard
}
look() { # a letter is typed, and it is not in the "@" lines
  local before hears active surfaces
  before=$(stat -c %s "$KEYS_TO")
  echo "0 30" >&"$board"
  settle
  hears=$(tail -c +$((before + 1)) "$KEYS_TO" | sed -n 's/ hears 30$//p' | paste -sd' ')
  active=$(talk raw "$dir" j/activewindow | sed -n 's/^ *"class": "\(.*\)",$/\1/p')
  surfaces=$(talk raw "$dir" j/layers | sed -n 's/.*"namespace": "\([^"]*\)".*/\1/p' | paste -sd' ')
  printf '\n? letter: %s | active: %s | surfaces: %s | mouse: %s\n' "${hears:-nobody}" "${active:-none}" \
    "$surfaces" "$(talk raw "$dir" cursorpos)" >>"$file"
  note
}
save() { talk raw "$dir" "$2" >"$out/$1"; }

# --- Windows and keys

declare -A line_to pid_of address_of called # by what the recorder calls a window; the last is its class
# The same window has the same number in every recording, as long as a real one.
number_of() { case $1 in alacritty) echo a1 ;; chrome) echo b1 ;; second) echo d1 ;; late) echo e1 ;; *) echo c1 ;; esac; }
process_of() { case $1 in alacritty) echo 1001 ;; chrome) echo 1002 ;; second) echo 1004 ;; late) echo 1005 ;; *) echo 1003 ;; esac; }
numbered() { # what sed does for that. The ~ keeps a real process id from being taken for one of these.
  [[ ${address_of[$1]} == 0x ]] || printf 's/%s/5e00000000%s/g\n' "${address_of[$1]#0x}" "$(number_of "$1")"
  printf 's/\\("pid": \\|pid: \\)%s\\b/\\1~%s/\n' "${pid_of[$1]}" "$(process_of "$1")"
}
open() { # name, then what window takes
  local name=$1 before
  shift
  before=$(stat -c %s "$events")
  mkfifo "/share/$name.in"
  window "$@" <"/share/$name.in" &
  pid_of[$name]=$!
  exec {fd}>"/share/$name.in"
  line_to[$name]=$fd
  [[ $1 == --* ]] && called[$name]=$2 || called[$name]=$1
  printf '\n! open %s\n' "$*" >>"$file"
  heard
  address_of[$name]=0x$(tail -c +$((before + 1)) "$events" | sed -n 's/^openwindow>>\([0-9a-f]*\),.*/\1/p' | tail -1)
}
shut() { # what open opened: it quits by itself
  printf '\n! close %s\n' "${called[$1]}" >>"$file"
  exec {line_to[$1]}>&-
  wait "${pid_of[$1]}" 2>/dev/null
  rm "/share/$1.in"
  heard
  # The next window may get its address.
  sed -i -f <(numbered "$1") "$file"
  address_of[$1]=0x
}
wish() { # how a surface wants the keyboard from now on
  printf '\n! %s wants the keyboard: %s\n' "${called[$1]}" "$2" >>"$file"
  echo "$2" >&"${line_to[$1]}"
  heard
}
front() { # who asks to be there, and who gave it the word for that: a name, or nobody
  local who=$1 giver=$2 ask=:word how="with a word from ${called[$2]:-}"
  [[ $giver == "$who" ]] && how="by the last key or focus it had"
  [[ $giver == nobody ]] && giver=$who ask=:bare how="with nothing to show for it"
  printf '\n! %s asks to come to the front, %s\n' "${called[$who]}" "$how" >>"$file"
  rm -f /share/word
  echo "$ask /share/word" >&"${line_to[$giver]}"
  for ((i = 0; i < 100; i++)); do [[ -s /share/word ]] && break; sleep 0.02; done
  echo ":front /share/word" >&"${line_to[$who]}"
  heard
}
game() { # who, and whether it is to hold the mouse or free it
  printf '\n! %s is to %s the mouse\n' "${called[$1]}" "$2" >>"$file"
  echo ":$2" >&"${line_to[$1]}"
  heard
}
mouse() { # to X Y, or by X Y
  printf '\n! mouse %s %s,%s\n' "$1" "$2" "$3" >>"$file"
  echo "$1 $2 $3" >&"$rat"
  heard
}
click() { # where the mouse is
  printf '\n! click\n' >>"$file"
  echo "click 0 0" >&"$rat"
  heard
}
held() { # what is held from here on, as it is called and as a mask
  printf '\n! held: %s\n' "$1" >>"$file"
  echo "$2 0" >&"$board"
  heard
}
button() { # down or up, and which
  printf '\n! button %s %s\n' "$1" "$2" >>"$file"
  echo "$1 $2 0" >&"$rat"
  heard
}
wheel() { # notches: towards the hand, or away with a minus
  printf '\n! wheel %s\n' "$1" >>"$file"
  echo "wheel $1 0" >&"$rat"
  heard
}
fills() { # who, and whether it asks for the whole monitor itself or for the size it had
  printf '\n! %s asks to be %s\n' "${called[$1]}" "$2" >>"$file"
  echo ":$2" >&"${line_to[$1]}"
  heard
}
key() { # what it is called, mask, code
  printf '\n! key %s\n' "$1" >>"$file"
  echo "$2 $3" >&"$board"
  heard
}
keyboard_on() {
  exec {board}> >(keyboard)
  sleep 0.5
}

mouse_on() { # the width and height of all monitors
  exec {rat}> >(pointer "$1" "$2")
  sleep 0.5
}

finish() {
  local name
  sed -i -f <(
    echo "s/$HYPRLAND_INSTANCE_SIGNATURE/INSTANCE/g"
    for name in "${!address_of[@]}"; do numbered "$name"; done
    echo 's/\("pid": \|pid: \)~/\1/'
  ) "$out"/*
  # Devices, layers and Lua functions have addresses too: 0x5f..., counted from 1.
  gawk -i inplace 'BEGINFILE { delete seen; n = 0 } {
    rest = $0; line = ""
    while (match(rest, /0x[0-9a-f]{12}\y/)) {
      was = substr(rest, RSTART, RLENGTH)
      if (was !~ /^0x5e00000000/ && !(was in seen)) seen[was] = sprintf("0x5f%010d", ++n)
      line = line substr(rest, 1, RSTART - 1) (was in seen ? seen[was] : was)
      rest = substr(rest, RSTART + RLENGTH)
    }
    print line rest
  }' "$out"/{binds.json,binds.txt,devices.json,layers.json,keys.txt} 2>/dev/null
  # A Lua bind's argument is a number out of Lua's registry, and differs from start to start.
  [[ ! -e $out/binds.json ]] || gawk -i inplace 'BEGINFILE { n = 0 }
    { if (match($0, /^ *"arg": "|^\targ: /) && substr($0, RLENGTH + 1) ~ /^[0-9]+"?$/) sub(/[0-9]+/, ++n) } 1' "$out"/binds.{json,txt}
  kill "$hyprland_pid"
  wait "$hyprland_pid" 2>/dev/null
}

# --- Recordings

if [[ $mode == log ]]; then
  file=/dev/null
  talk raw "$dir" "output create headless KEY-1" >/dev/null
  sleep 6
  sed -E 's/\x1b\[[0-9;]*m//g' "$dir/hyprland.log" >"$out/hyprland.log"
  finish
  exit 0
fi

save version.json j/version
if [[ $mode == defaults ]]; then
  save descriptions.json j/descriptions
  begin options.txt "Every option by Hyprland's own list (j/descriptions), with an empty config: what it does when nobody says anything."
  option() {
    for request in "j/getoption $1" "getoption $1"; do
      { printf '\n> %s\n' "$request"; talk ask "$dir" "$request"; } >>"$file"
    done
  }
  while read -r name; do option "$name"; done < <(sed -n 's/^ *"name": "\([^"]*\)",$/\1/p' "$out/descriptions.json" | sort)
  why "Which other spellings of a name it takes: a dot for a colon, a colon for a dot, _ for - and - for _."
  for name in general.gaps_in decoration.shadow.offset decoration:shadow.offset general.col.active_border general:col:active_border \
    input:touchpad:tap_to_click input.touchpad.tap_to_click input_capture:capture_modifiers general:gaps-in; do option "$name"; done
  lua() { # what a script is told, with the kind of it
    ask "eval local function say(v) if type(v) ~= 'table' then return type(v) .. ' ' .. tostring(v) end local parts = {} for k, p in pairs(v) do parts[#parts + 1] = tostring(k) .. ' = ' .. say(p) end table.sort(parts) return '{' .. table.concat(parts, ', ') .. '}' end error(say(hl.get_config('$1')))"
  }
  some="animations.enabled general.border_size decoration.active_opacity general.gaps_in general.gaps_out general.col.active_border general.col.inactive_border decoration.shadow.offset input.kb_layout input.kb_variant misc.background_color"
  sleep 3 # FALLBACK comes and goes
  mark=$(stat -c %s "$events")
  why "What a script is told of one of each kind that nobody has set, and of one there is not."
  for name in $some no.such_option; do lua "$name"; done
  why "And when somebody has set them."
  ask 'eval hl.config({ general = { border_size = 2, gaps_in = 3, gaps_out = { top = 1, right = 2, bottom = 3, left = 4 }, col = { active_border = { colors = { "rgba(33ccffee)", "rgb(00ff99)" }, angle = 45 }, inactive_border = "rgba(595959aa)" } }, decoration = { active_opacity = 0.9, shadow = { offset = { 2, 3 } } }, input = { kb_layout = "de", kb_variant = "" }, animations = { enabled = false }, misc = { background_color = "rgba(11223344)" } })'
  for name in $some; do option "$name"; lua "$name"; done
  finish
  exit 0
fi
sleep 3 # FALLBACK comes and goes
begin start.txt "Omarchy's config has loaded and there is no monitor yet."
ask j/status
ask j/configerrors
ask j/monitors
ask j/activeworkspace
ask j/activewindow
why "The first monitor. Its name is ours to choose."
ask "output create headless KEY-1"
ask j/workspaces
ask j/activeworkspace
ask j/activewindow
ask j/clients
why "A bar along the top, 26 high, as Omarchy's is."
open bar --layer omarchy-bar
keyboard_on
heard

if [[ $mode == two || $mode == hotplug || $mode == click || $mode == beside || $mode == turned || $mode == pin || $mode == drag || $mode == homes ]]; then
  file=$out/start.txt
  why "The second monitor."
  ask "output create headless KEY-2"
  ask j/monitors
  ask j/workspaces
  ask j/clients
fi

begin windows.txt "Two windows open, one after the other."
open alacritty Alacritty "~"
ask j/activewindow
open chrome chrome Omarchy
ask j/clients
why "A title changes."
printf '\n! title of chrome: Omarchy Manual\n' >>"$file"
echo "Omarchy Manual" >&"${line_to[chrome]}"
heard
printf '\n! title of chrome: Omarchy\n' >>"$file"
echo Omarchy >&"${line_to[chrome]}"
heard
a=${address_of[alacritty]} b=${address_of[chrome]}

# What there is with two windows open on workspace 1, the second focused.
for what in monitors workspaces clients activewindow activeworkspace devices layers status binds; do
  save "$what.json" "j/$what"
done
save binds.txt binds

# shellcheck source=/dev/null
source "/share/${mode/still/focus}.sh"
finish
exit 0
