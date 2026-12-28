# Who asks for the taskbar's setting while the shell runs hears it from Explorer, through the shell. When Explorer hangs they have to hear that nobody answered, and not that the taskbar is always there.
# Red on 3aad63a4: a zero for both. So after a stop two seconds behind a KVM switch the taskbar went on hiding itself on lane1, and our log said that it was as before (27 December, 08:36).
# It alone catches a word of Explorer's that Explorer never gave. The Explorer here is one of ours, so nobody has to hold Windows' own.
# Not in the gate, as nobody has said yet that it should be.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
$dir = 'C:\t\run\silent'; New-Item -ItemType Directory -Force $dir | Out-Null; $say = "$dir\say.txt"; [IO.File]::WriteAllText($say, '2')
& C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe /out:$dir\explorer.exe C:\t\port\Silent.cs | Out-Host; Must 'set-up: our own Explorer is built' ($LASTEXITCODE -eq 0) "exit $LASTEXITCODE"
Add-Type -Namespace Port -Name Bar -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct D { public int size; public IntPtr h; public uint msg, edge; public int l, t, r, b; public IntPtr p; } [DllImport("shell32")] static extern UIntPtr SHAppBarMessage(uint m, ref D d); public static long Ask(uint m) { var d = new D(); d.size = Marshal.SizeOf(d); return (long)SHAppBarMessage(m, ref d).ToUInt64(); }'
# What a program hears that asks for the state, and how long it waited.
function Heard { $w = [Diagnostics.Stopwatch]::StartNew(); $v = [Port.Bar]::Ask(4); @{ is = $v; ms = $w.ElapsedMilliseconds } }
$ours = Start-Process $dir\explorer.exe -PassThru; Must 'set-up: our own Explorer has a tray' ((Until 10 { Test-Path $dir\ready.txt }) -ge 0) ''
Must 'set-up: the shell starts' ((Start-Shell) -ge 0) ''
$h = @{}; $ms = Until 15 { $h.was = Heard; $h.was.is -eq 2 }; Must 'set-up: the shell passes a question on to it' ($ms -ge 0 -and (Get-Content $dir\asked.txt) -match '^4 2') "it heard $($h.was.is); first in the row: $((Get-Content $dir\asked.txt | Select-Object -First 3) -join ', ')"
[IO.File]::WriteAllText($say, '0'); $there = Heard; Check 'a taskbar that is always there is heard as that' ($there.is -eq 0) "$($there.is) after $($there.ms) ms"
[IO.File]::WriteAllText($say, 'hang'); $none = Heard
Check 'an Explorer that does not answer is not heard as "always there"' ($none.is -ne 0) "$($none.is) after $($none.ms) ms"
Check 'it is said in the bit that we agreed on, and who only asks whether the taskbar hides reads what they did' ($none.is -eq 0x40000000) "$($none.is)"
[IO.File]::WriteAllText($say, '1'); $ms = Until 30 { $h.now = Heard; $h.now.is -eq 1 }; Check 'once it answers again, its word is heard' ($ms -ge 0) "$($h.now.is) after $ms ms"
Check 'the shell is alive' (Shell-Alive) ''; End-Shell; Stop-Process -Id $ours.Id -Force
