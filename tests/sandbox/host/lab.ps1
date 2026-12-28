#Requires -Version 7
# Says where the lab is: the folder outside git with the built programs, the lanes and every run's results. It is WINMAKASE_LAB, or what this PC's own copy of the
# repository was told once, for all its worktrees and in no commit:  git config --local winmakase.lab <folder>
$lab = $env:WINMAKASE_LAB ? $env:WINMAKASE_LAB : (git -C $PSScriptRoot config --get winmakase.lab)
if (-not $lab) { throw 'nobody has said where the lab is: -Lab <folder>, or WINMAKASE_LAB, or once for this PC: git config --local winmakase.lab <folder>' }
$lab.Replace([char]92, [char]47).TrimEnd('/')
