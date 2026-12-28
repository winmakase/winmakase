# Not in the gate, as it tries the rig and no kit. The rig's builder runs it before a change of guest/screens.rs or of Put-Screens goes out.
# The rig's own pretend monitors (guest/screens.rs): do programs see them, with the C runtime inside or without, and does the rig
# notice one that doesn't? Every scenario with pretend monitors rests on this.
$four = '1 AAA0001 One 0 0 480 1066', '2 AAA0002 Two 480 0 480 1066', '3 AAA0003 Three 960 0 480 1066', '4 AAA0004 Four 1440 0 478 1066'
foreach ($e in 'count', 'count-inside') { New-Item -ItemType Directory -Force "C:\see\$e" | Out-Null; Copy-Item "C:\kit\rig\screens\$e.exe" "C:\see\$e" }
$env:PATH = "C:\t\qs\bin;$env:PATH" # count.exe needs vcruntime140.dll, which the Sandbox doesn't have
$say = { param($e) & "C:\see\$e\$e.exe" | Out-String }; $was = & $say 'count'; $in = & $say 'count-inside'
Check 'without the library a program sees the one screen' ($was -like '1 monitors*true*' -and $in -like '1 monitors*true*') "$($was.Trim()); $($in.Trim())"
Put-Screens C:\see\count\count.exe, C:\see\count-inside\count-inside.exe $four; $now = & $say 'count'; $in = & $say 'count-inside'
Check 'with it, one that asks for vcruntime140.dll sees four' ($now -like '4 monitors*true*') $now.Trim(); Check 'and so does one with the C runtime inside' ($in -like '4 monitors*true*') "$($in.Trim()). Beside it: $((Get-ChildItem C:\see\count-inside).Name -join ' ')"
$no = try { Copy-Item C:\Windows\System32\where.exe C:\see; Put-Screens C:\see\where.exe; 'nothing' } catch { "$_" }; Check 'a program that asks for neither is refused by name' ($no -like "*where.exe can't be shown pretend monitors*") $no

# The real ones. A stand-in with the C runtime inside is the one that needs the second way.
Put-Screens $(Hypr-Exe), C:\t\qs\bin\quickshell.exe; Start-Shell | Out-Null; Start-Sleep 3
Note 'the stand-in asks for' "vcruntime140.dll: $((Asks-For (Hypr-Exe)) -contains 'vcruntime140.dll')"; Check-Screens 4 'with the library beside it'; Shot 'four'
$sees = & { function Check([string]$n, $p, $v) { "$([bool]$p)" }; Check-Screens 5 'which is not so' }; Check 'and the rig notices when they see another number' ("$sees" -eq 'False') "with 5 expected it says $sees"
Remove-Item C:\screens\screens.txt # without it the library does nothing, for whoever is next here
