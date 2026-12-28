# The volume keys, from the press to what Windows says its volume is: up and down by 5, with Alt by 1, and mute, each with Omarchy's own display. Shift with mute takes the next output and names it.
# Red means: a volume key does nothing, goes by another step than Omarchy's, or Omarchy does not show it, or Shift with mute mutes, as it does where Windows has it (fourteen and before).
# Must have run: quickshell, winmakase-hypr
# Only on lane2, as no other lane has a sound device. Nothing is played
. C:\kit\rig\ledger-keys.ps1 -JudgedBy C:\t\keys\right.ps1 -OnlyThese '^none of them$'
Must 'set-up: Windows has a sound device' ([bool][Sound]::Now()) ''
foreach ($n in 1..60) { if ([Sound]::Now()[0] -le 40) { break }; Chord ([int[]]@(, 0xAE)); Pause 40 'one step at a time' }
$at = [Sound]::Now(); Must 'set-up: there is room above and below, and it is not muted' ($at[0] -ge 10 -and $at[0] -le 60 -and -not $at[1]) "$($at[0]) $(if ($at[1]) { 'muted' })"
. C:\t\keys\given.ps1 -Only 'Volume|AudioMute'
$went = @{}; foreach ($i in $items) { if ($i.item -like 'key *') { $went[$i.item.Substring(4)] = "$($i.why)" } }
function Step-Of([string]$Key) { if ($went[$Key] -match 'went from (\d+)(?: muted)? to (\d+)') { [int]$Matches[2] - [int]$Matches[1] } else { 0 } }
function Shown([string]$Key) { $went[$Key] -match "Omarchy's display shows it" }
foreach ($k in @('Volume up', 'XF86AudioRaiseVolume', 5), @('Volume down', 'XF86AudioLowerVolume', -5), @('Volume up precise, with Alt', 'Alt+XF86AudioRaiseVolume', 1), @('Volume down precise, with Alt', 'Alt+XF86AudioLowerVolume', -1)) {
  Check "$($k[0]) goes by $([math]::Abs($k[2]))" ((Step-Of $k[1]) -eq $k[2]) $went[$k[1]]; Check "$($k[0]): Omarchy shows it" (Shown $k[1]) $went[$k[1]]
}
Check 'Mute' ($went['XF86AudioMute'] -match 'went from \d+ to \d+ muted') $went['XF86AudioMute']; Check 'Mute: Omarchy shows it' (Shown 'XF86AudioMute') $went['XF86AudioMute']
# Windows says which outputs there are. The Sandbox has one, so the next one is the same: that the sound goes to another is for a PC with two.
if ([Sound]::Now()[1]) { Chord ([int[]]@(, 0xAD)); $null = Until 3 { -not [Sound]::Now()[1] } }; $null = Until 5 { (Ipc osd state) -match 'closed' }
Add-Type 'using System; using System.Runtime.InteropServices; public static class Wave { [DllImport("winmm")] static extern uint waveOutGetNumDevs(); [DllImport("winmm")] static extern uint waveOutGetDevCapsW(IntPtr n, byte[] caps, uint size); public static string[] Names() { var all = new string[waveOutGetNumDevs()]; for (int n = 0; n < all.Length; n++) { var c = new byte[84]; waveOutGetDevCapsW(new IntPtr(n), c, 84); all[n] = System.Text.Encoding.Unicode.GetString(c, 8, 64).Split((char)0)[0]; } return all; } }'
$outputs = @([Wave]::Names()); $was = [Sound]::Now() # the first 31 letters of each name
Chord ([int[]]@(0xA0, 0xAD)); $ms = Until 5 { (Ipc osd state) -match 'open' }; Shot 'output'; $shown = @(Texts (See).windows) -join ' | '; $ms = if (@($outputs | Where-Object { $_ -and $shown.Contains($_) })) { $ms } else { -1 }
Check 'Shift and mute: Omarchy names the output' ($ms -ge 0) "'$shown' after $ms ms; Windows has: $($outputs -join ', ')"
$now = [Sound]::Now(); Check 'and nothing is muted, nor louder' ("$now" -eq "$was") "$was, then $now"
if ([Sound]::Now()[1]) { Chord ([int[]]@(, 0xAD)) }
$null = Until 3 { -not @([Desk]::Held()).Count }; Check 'no key stays down' (-not @([Desk]::Held()).Count) "held: $([Desk]::Held() -join ' ')"
