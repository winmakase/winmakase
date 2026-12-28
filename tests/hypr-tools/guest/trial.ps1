# What the scenarios with real keys share: what is left over from before is ended by its id, a window is brought up by a click, and Caps Lock is off when they begin.
# Windows' own sounds off, in the Sandbox only: its "you can't do that" comes out of the host's speakers (the operator heard it on 24 December).
if ($env:USERNAME -eq 'WDAGUtilityAccount') {
  Get-ChildItem HKCU:\AppEvents\Schemes\Apps -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -eq '.Current' } | ForEach-Object { Set-ItemProperty -LiteralPath $_.PSPath -Name '(default)' -Value '' }
  Set-ItemProperty HKCU:\AppEvents\Schemes -Name '(default)' -Value '.None'; Set-ItemProperty 'HKCU:\Control Panel\Sound' -Name Beep -Value 'no'
  (Add-Type -PassThru -Name Beeps -Namespace Quiet -MemberDefinition '[DllImport("user32")] public static extern bool SystemParametersInfo(uint a, uint b, IntPtr c, uint d);')::SystemParametersInfo(2, 0, [IntPtr]::Zero, 0) | Out-Null
}
# PowerShell takes a process that has set its exit code for gone, and its Stop-Process then does nothing. GlazeWM's watcher could
# stay like that. So programs are ended by id here, and count as gone when Windows says so.
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices;
public static class Ours {
  [DllImport("kernel32", SetLastError = true)] static extern IntPtr OpenProcess(uint access, bool inherit, int id);
  [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32")] static extern bool GetExitCodeProcess(IntPtr h, out uint code);
  [DllImport("kernel32", SetLastError = true)] static extern bool TerminateProcess(IntPtr h, uint code);
  [DllImport("kernel32")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
  public static bool Gone(int id) {
    var h = OpenProcess(0x100000, false, id); if (h == IntPtr.Zero) return Marshal.GetLastWin32Error() == 87;
    var gone = WaitForSingleObject(h, 0) == 0; CloseHandle(h); return gone;
  }
  public static string Code(int id) {
    var h = OpenProcess(0x1000, false, id); if (h == IntPtr.Zero) return "can't be opened, error " + Marshal.GetLastWin32Error();
    uint code; GetExitCodeProcess(h, out code); CloseHandle(h); return code == 259 ? "no exit code yet" : "exit code 0x" + code.ToString("X8") + " is set";
  }
  // What Windows answers to the kill, and whether it is gone after it.
  public static string End(int id) {
    var h = OpenProcess(0x100001, false, id); if (h == IntPtr.Zero) return "can't be opened to end it, error " + Marshal.GetLastWin32Error();
    var w = Stopwatch.StartNew(); var ok = TerminateProcess(h, 1); var error = Marshal.GetLastWin32Error(); var gone = WaitForSingleObject(h, 5000) == 0; CloseHandle(h);
    return (ok ? "ended by id" : "refused, error " + error) + (gone ? ", gone after " + w.ElapsedMilliseconds + " ms" : ", still there after 5 s");
  }
}
'@
function Tell-Of([int]$Id) { $p = Get-CimInstance Win32_Process -Filter "ProcessId=$Id"; $t = Get-CimInstance Win32_Thread -Filter "ProcessHandle='$Id'" -ErrorAction SilentlyContinue; "$([Ours]::Code($Id)), $($p.ThreadCount) threads (wait reason $(($t | ForEach-Object { $_.ThreadWaitReason }) -join ' ')), $($p.HandleCount) handles, since $($p.CreationDate)" }
# Ends the stand-in and its GlazeWM, gives the watcher the time to go by itself, and ends it by id if it stays. Closes what Windows opened, too: that keeps the keyboard, also in the next
# scenario of the turn (hypr-behind-admin-1224-200654).
function Stop-Ours {
  foreach ($i in 1..5) { if ([Desk]::Describe([Desk]::GetForegroundWindow()).Class -ne 'Windows.UI.Core.CoreWindow') { break }; [CapsLock]::Escape(); if ($i -eq 5) { Note 'still in front after five times Escape' "$([Desk]::Describe([Desk]::GetForegroundWindow()).Title)" } }
  foreach ($p in @(Get-Process winmakase-hypr, glazewm -ErrorAction SilentlyContinue)) { [Ours]::End($p.Id) | Out-Null }
  Until 3 { -not (Get-Process glazewm-watcher -ErrorAction SilentlyContinue) } | Out-Null
  foreach ($p in @(Get-Process glazewm-watcher -ErrorAction SilentlyContinue)) { Note "a watcher that stayed, $($p.Id)" "$(Tell-Of $p.Id); $([Ours]::End($p.Id))" }
  if ((Until 3 { -not (Get-Process winmakase-hypr, glazewm, glazewm-watcher -ErrorAction SilentlyContinue) }) -lt 0) { throw "NOT A RESULT: still there from before: $((Get-Process winmakase-hypr, glazewm, glazewm-watcher -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name) $($_.Id)" }) -join ', ')" }
}
# Brings a window to the front with a click, for a part of a scenario to begin with. What Windows has opened over it is closed first, and named: a slow first start of Narrator or of a
# flyout comes after the part that asked for it (hypr-chords-ours-1224-211545).
function Bring([string]$Title) {
  foreach ($i in 1..5) {
    $p = Place $Title; if ($p) { Click ($p.X + $p.W - 60) ($p.Y + $p.H - 60); if ((Until 3 { (Foreground) -eq $Title }) -ge 0) { Start-Sleep -Milliseconds 300; return } }
    $f = Front; Note "in front in place of '$Title', and closed" (Say-Front $f) | Out-Host; [CapsLock]::Escape(); if ($f -and $f.Process -notin $PID, 0) { Close-Of $f.Process }
  }
  throw "NOT A RESULT: '$Title' is not in front after five clicks, '$(Say-Front (Front))' is"
}
# Ends a program that a chord of Windows' own has started. Explorer and the parts of the shell are asked with Escape only.
function Close-Of([int]$Id) { $p = Get-Process -Id $Id -ErrorAction SilentlyContinue; if ($p -and $p.ProcessName -match '^(Narrator|SnippingTool|ScreenClipping|GameBar|EaseOfAccess|sethc)') { Stop-Process -Id $Id -Force -ErrorAction SilentlyContinue } }
# Asked on a thread of its own: this one has no window, and doesn't hear that the lock has changed.
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
public static class CapsLock {
  [DllImport("user32")] static extern short GetKeyState(int vk); [DllImport("user32")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  public static bool On() { var on = false; var t = new Thread(delegate() { on = (GetKeyState(0x14) & 1) != 0; }); t.Start(); t.Join(); return on; }
  public static void Escape() { keybd_event(0x1B, 0x01, 0, UIntPtr.Zero); keybd_event(0x1B, 0x01, 2, UIntPtr.Zero); Thread.Sleep(500); }
  // With nothing of ours running, or a keyboard hook keeps it.
  public static void Tap() { keybd_event(0x14, 0x3A, 0, UIntPtr.Zero); keybd_event(0x14, 0x3A, 2, UIntPtr.Zero); Thread.Sleep(200); }
}
'@
Stop-Ours
# Left on by a scenario before, it turns every letter round.
if ([CapsLock]::On()) { [CapsLock]::Tap(); Note 'Caps Lock' "was on, now on: $([CapsLock]::On())" }
