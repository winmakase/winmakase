#Requires -Version 7
# Packs the kit of now into one file for build-vm.ps1 -Finish, with the list of what is in it, so that the machine has it in its checkpoint and a run brings only
# what is new since.
param([Parameter(Mandatory)][string]$To, [string]$Lane = 'vm', [string]$Set, # the lane it is for: its folder is laid out anew, so not one that runs
  [string]$Lab = (& "$PSScriptRoot/lab.ps1"))
$ErrorActionPreference = 'Stop'; $boxDir = "$Lab/box-$Lane"; New-Item -ItemType Directory -Force "$boxDir/out" | Out-Null; . "$PSScriptRoot/box-hyperv.ps1"
$kit = & "$PSScriptRoot/../prepare.ps1" -Lab $Lab -Box $boxDir -Set $Set
$want = Kit-Files; [IO.File]::WriteAllText("$boxDir/have.tsv", (As-List $want))
Pack $To $boxDir (@($want.Keys | Where-Object { $_.StartsWith('kit/') } | Sort-Object) + 'have.tsv'); Pack $To "$Lab/box" @($want.Keys | Where-Object { $_.StartsWith('git/') } | Sort-Object) '-rf'
"kit $($kit.version), $($want.Count) files, $([int]((Get-Item $To).Length / 1MB)) MB, SHA-256 $((Get-FileHash $To).Hash)"
