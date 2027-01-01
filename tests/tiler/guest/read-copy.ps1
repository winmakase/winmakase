# Polling Get-Clipboard opens the clipboard while the editor may still be trying to copy.
# Observe the sequence without opening it. Read the completed copy just once.
Add-Type -Namespace Rig -Name Copy -MemberDefinition @'
[DllImport("user32.dll")] public static extern uint GetClipboardSequenceNumber();
[DllImport("user32.dll")] public static extern IntPtr GetOpenClipboardWindow();
'@
function Read-AfterCopy([int]$Seconds) {
  $before = [Rig.Copy]::GetClipboardSequenceNumber()
  $null = Press 'Ctrl+C'
  $elapsed = Until $Seconds {
    [Rig.Copy]::GetClipboardSequenceNumber() -ne $before -and [Rig.Copy]::GetOpenClipboardWindow() -eq [IntPtr]::Zero
  }
  $after = [Rig.Copy]::GetClipboardSequenceNumber()
  $text = if ($elapsed -ge 0) { Get-Clipboard -Raw -ErrorAction Stop }
  Note 'native copy' "sequence $before to $after, after $elapsed ms, read length $(([string]$text).Length)" | Out-Host
  [pscustomobject]@{ ms = $elapsed; text = $text }
}
