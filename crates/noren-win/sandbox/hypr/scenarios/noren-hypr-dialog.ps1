# The stand-in's own hypr-dialog with Noren behind it: a program that asks something gets the key that answers it. Its first half runs a
# pair of programs without the rule for dialogs, to compare, and is left out. Noren has no pairs, so neither is the script that swaps them.
. C:\t\tiler\behind.ps1
. (Behind 'hypr-dialog' @(
    @('$pair = if ($now -eq ''rule'') { ''next'' } else { ''before-agree'' }; . C:\t\hypr-tools\trial.ps1; ', ''),
    @('. C:\t\hypr-tools\trial.ps1', ''),
    @('foreach ($now in ''without'', ''rule'') {', 'foreach ($now in ''rule'') {'),
    @('$deaf = @($found[''without''].Keys | Where-Object { -not $found[''without''][$_].Good }); ', ''),
    @('$earned = $found.Count -eq 2 -and $deaf.Count -gt 0 -and $still.Count -eq 0', ''),
    @('Note ''the rule for dialogs'' "$(if ($earned) { ''earns its place'' } else { ''makes no difference here'' }): deaf without it: $($deaf -join '', ''); deaf with it: $($still -join '', '')"', ''),
    @('foreach ($name in $found[$not].Keys) { Note "$not, $name" $found[$not][$name].Said }', ''),
    @('GlazeWM has it', 'Noren has it')
  ))
