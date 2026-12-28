//! The numbers beside those of Windows' own tools, on the PC this runs on.
//!
//! `cargo test -p winmakase-stats --test windows_agrees -- --ignored --nocapture`

use std::process::{Child, Stdio};
use std::time::Duration;

use winmakase_stats::*;

/// What Windows' own counters say over a few seconds, in the order asked.
fn counters(paths: &[&str], seconds: u32) -> Child {
    let paths = paths.iter().map(|path| format!("'{path}'"));
    let script = format!(
        "Get-Counter -Counter {} -SampleInterval {seconds} | % CounterSamples | % {{ $_.CookedValue.ToString([cultureinfo]::InvariantCulture) }}",
        paths.collect::<Vec<_>>().join(",")
    );
    let powershell = winmakase_start::quiet("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .stdout(Stdio::piped())
        .spawn();
    powershell.unwrap()
}

#[test]
#[ignore = "looks at the PC it runs on, which has to do about the same for ten seconds"]
fn windows_own_counters_say_the_same() {
    let asked = counters(
        &[
            r"\Processor(_Total)\% Processor Time",
            r"\Memory\Available Bytes",
            r"\PhysicalDisk(_Total)\Disk Bytes/sec",
            r"\System\Processes",
        ],
        8,
    );
    let mut cpu = cpu::Cpu::default();
    let mut disks = disk::Disks::default();
    disks.find();
    // PowerShell takes about this long before it looks for the first time.
    std::thread::sleep(Duration::from_secs(2));
    cpu.read();
    disks.read();
    std::thread::sleep(Duration::from_secs(8));
    let busy = cpu.read().unwrap().all.busy;
    let memory = memory::read().unwrap();
    let drives = disks.read();
    let drives = drives.iter().filter_map(|(_, work)| work.as_ref());
    let drives: f64 = drives.map(|work| work.read + work.write).sum();
    let programs = process::Processes::default().read(1).len();

    let said = asked.wait_with_output().unwrap();
    let said = String::from_utf8(said.stdout).unwrap();
    let said: Vec<f64> = said
        .lines()
        .filter_map(|line| line.trim().parse().ok())
        .collect();
    println!("processor {busy:.1}, Windows {:.1} percent", said[0]);
    let available = memory.available as f64;
    println!(
        "available {:.0}, Windows {:.0} MB",
        available / 1048576.0,
        said[1] / 1048576.0
    );
    println!(
        "drives {:.1}, Windows {:.1} MB/s",
        drives / 1e6,
        said[2] / 1e6
    );
    // Windows counts the one that idles.
    println!("{programs} programs, Windows {:.0}", said[3]);
    assert!((busy - said[0]).abs() < 10.0);
    assert!((available / said[1] - 1.0).abs() < 0.05);
}
