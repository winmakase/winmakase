# The box in which Explorer says that its taskbar can't hide, as another one hides at that edge already. Dot-sourced before Lay-Out.
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class Box {
  [StructLayout(LayoutKind.Sequential)] struct D { public int size; public IntPtr h; public uint msg, edge; public int l, t, r, b; public IntPtr p; }
  [DllImport("shell32")] static extern UIntPtr SHAppBarMessage(uint m, ref D d);
  // 4 asks how the taskbar is, and 10 has it hide by itself (1) or not (0).
  public static long Ask(uint m, long p) { D d = new D(); d.size = Marshal.SizeOf(d); d.p = new IntPtr(p); return (long)SHAppBarMessage(m, ref d).ToUInt64(); }
  // A window that hides by itself at the lower edge, or no longer does.
  public static long Holds(IntPtr w, bool on) { D d = new D(); d.size = Marshal.SizeOf(d); d.h = w; d.edge = 3; if (on) SHAppBarMessage(0, ref d); d.p = new IntPtr(on ? 1 : 0); long r = (long)SHAppBarMessage(8, ref d).ToUInt64(); if (!on) SHAppBarMessage(1, ref d); return r; }
  delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  static string Class(IntPtr h) { StringBuilder s = new StringBuilder(300); GetClassNameW(h, s, 300); return s.ToString(); }
  // Boxes of this program that can be seen: handle, and the class of the window it belongs to.
  public static string[] Of(uint process) { var all = new System.Collections.Generic.List<string>(); EnumWindows(delegate(IntPtr h, IntPtr l) { uint p; GetWindowThreadProcessId(h, out p); if (p == process && IsWindowVisible(h) && Class(h) == "#32770") all.Add(h.ToInt64() + " " + Class(GetWindow(h, 4))); return true; }, IntPtr.Zero); return all.ToArray(); }
}
'@
# "handle, class of whose it is" for each, by whichever Explorer has the taskbar.
function Boxes { $e = Taskbar-Of; if ($e) { @([Box]::Of($e)) } }
function Close-Boxes { foreach ($b in Boxes) { $null = [Box]::PostMessageW([IntPtr][long]($b -split ' ')[0], 0x10, [IntPtr]::Zero, [IntPtr]::Zero) } }
# A program that hides at the lower edge, as any may, gets there first. Then the taskbar is told to hide.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Hold-Edge { $script:edgeOf = New-Object Windows.Forms.Form; $edgeOf.FormBorderStyle = 'None'; $edgeOf.ShowInTaskbar = $false; $edgeOf.StartPosition = 'Manual'; $s = [Desk]::Screen()[0]; $edgeOf.Bounds = New-Object Drawing.Rectangle ($s.L + 300), ($s.B - 2), 400, 2; $edgeOf.Show(); [Windows.Forms.Application]::DoEvents(); $null = [Box]::Ask(10, 0); [Box]::Holds($edgeOf.Handle, $true) }
function Free-Edge { if ($edgeOf) { $null = [Box]::Holds($edgeOf.Handle, $false); $edgeOf.Close(); $script:edgeOf = $null } }
