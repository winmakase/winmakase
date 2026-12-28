#!/usr/bin/env bash
set -eu
export _NT_SYMBOL_PATH=
lab=${WINMAKASE_LAB:-$(git -C "$(dirname "$0")" config --get winmakase.lab || true)}
: "${lab:?Set WINMAKASE_LAB or git config winmakase.lab}"
B=$(cygpath -w "$lab/builders/port/sym/e89e119")
T=$(cygpath -w "$lab/qt6111/bin")
"$(cygpath -u "$LOCALAPPDATA")/Microsoft/WindowsApps/cdbX64.exe" -z "$(cygpath -w "$1")" -y "$B;$T" -i "$B;$T" -c "$2"
