//! `omarchy-disk-speedtest`: how fast the disk reads and writes, measured as Omarchy does.
//!
//! Four files of 256 MB on the disk, each with a thread that reads it over and over in
//! pieces of 4 MB, past Windows' cache, and then writes it the same way. What is said is
//! what the volume itself has counted, once a second for eight seconds, so whatever else
//! the PC does with the disk is in it. The last line of each is the average, without the
//! first second, in which disks and processors only get going.

use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::{FileExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use std::{env, io, process, thread};

use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_NO_BUFFERING, FILE_SHARE_DELETE};
use winmakase_stats::disk::{Behind, Work, work};

use crate::{Outcome, out, session};

const FILES: usize = 4;
const FILE: usize = 256 << 20;
const PIECE: usize = 4 << 20;
const SECONDS: usize = 8;

/// Past the cache a disk takes only what begins and ends where its own sectors do.
#[repr(C, align(4096))]
#[derive(Clone, Copy)]
struct Page([u8; 4096]);

struct Pages(Vec<Page>);

impl Pages {
    fn new(size: usize) -> Self {
        Self(vec![Page([0; 4096]); size / size_of::<Page>()])
    }

    fn bytes(&mut self) -> &mut [u8] {
        let size = size_of_val(&*self.0);
        // SAFETY: the pages lie one behind the other and are nothing but bytes.
        unsafe { std::slice::from_raw_parts_mut(self.0.as_mut_ptr().cast(), size) }
    }
}

#[derive(Clone, Copy)]
enum Way {
    Read,
    Write,
}

impl Way {
    fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
        }
    }

    /// MB a second, of a million bytes each.
    fn rate(self, work: &Work) -> String {
        let rate = match self {
            Self::Read => work.read,
            Self::Write => work.write,
        } / 1e6;
        if rate < 10.0 {
            format!("{rate:.1}")
        } else {
            format!("{rate:.0}")
        }
    }
}

/// A file that has lost its name as soon as it is open. So its room is free again when this
/// program ends, however it ends.
fn nameless(folder: &Path, number: usize) -> io::Result<File> {
    let path = folder.join(format!("disk-speedtest-{}-{number}.dat", process::id()));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .share_mode(FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_NO_BUFFERING)
        .open(&path)?;
    fs::remove_file(&path)?;
    Ok(file)
}

/// Once over the whole file, or until it is told to stop.
fn pass(way: Way, file: &File, data: &[u8], own: &mut [u8], stop: &AtomicBool) -> io::Result<()> {
    for (at, piece) in (0..).step_by(PIECE).zip(data.as_chunks::<PIECE>().0) {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let done = match way {
            Way::Read => file.seek_read(own, at)?,
            Way::Write => file.seek_write(piece, at)?,
        };
        if done != PIECE {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
    }
    Ok(())
}

fn measure(way: Way, disk: &Behind, files: &[File], data: &[u8]) -> Result<(), String> {
    let name = way.name();
    let failed = || format!("Disk {name} test failed before finishing");
    let stop = AtomicBool::new(false);
    thread::scope(|scope| {
        let work_on = |file| {
            let stop = &stop;
            scope.spawn(move || {
                let mut own = Pages::new(PIECE);
                while !stop.load(Ordering::Relaxed) {
                    pass(way, file, data, own.bytes(), stop)?;
                }
                Ok::<_, io::Error>(())
            })
        };
        let workers: Vec<_> = files.iter().map(work_on).collect();
        let mut seen = vec![disk.counted()];
        // One that ends by itself has failed: a full disk, or one that was pulled out.
        while seen.len() <= SECONDS && !workers.iter().any(|worker| worker.is_finished()) {
            thread::sleep(Duration::from_secs(1));
            seen.push(disk.counted());
            if let [.., Some(before), Some(now)] = &seen[..] {
                out::say(format!("{name} {}", way.rate(&work(before, now))));
            }
        }
        stop.store(true, Ordering::Relaxed);
        let ended = workers.into_iter().map(|worker| worker.join());
        // All of them are waited for, also behind one that failed.
        let ended: Vec<_> = ended.map(|end| end.is_ok_and(|end| end.is_ok())).collect();
        match &seen[..] {
            [_, Some(first), .., Some(last)] if !ended.contains(&false) => {
                out::say(format!("{name} {}", way.rate(&work(first, last))));
                Ok(())
            }
            _ => Err(failed()),
        }
    })
}

/// Numbers that nothing on the way to the disk can make smaller.
fn noise() -> Result<Pages, String> {
    let mut data = Pages::new(FILE);
    let bytes = data.bytes();
    // SAFETY: the buffer is as long as Windows is told.
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status == 0 {
        Ok(data)
    } else {
        Err(format!("Windows gave no random numbers ({status:#x})"))
    }
}

pub fn run(args: &[String]) -> Outcome {
    let folder = match args {
        [] => env::var_os("XDG_CACHE_HOME")
            .map_or_else(|| session::home().join(".cache"), PathBuf::from)
            .join("omarchy"),
        [folder] if Path::new(folder).is_dir() => folder.into(),
        _ => {
            out::tell("Usage: omarchy-disk-speedtest [target-dir]");
            return Ok(2);
        }
    };
    let place = folder.display();
    fs::create_dir_all(&folder).map_err(|error| format!("{place}: {error}"))?;
    let disk = Behind::of(&folder).ok_or_else(|| format!("Cannot find a disk behind {place}"))?;
    let needed = 2 * FILES * FILE;
    if disk.free < needed as u64 {
        return Err(format!("Need at least {}MB free on {place}", needed >> 20));
    }
    out::say(format!("disk {}", disk.model));
    let mut data = noise()?;
    let data = &*data.bytes();
    let files: io::Result<Vec<File>> = (0..FILES).map(|at| nameless(&folder, at)).collect();
    let files = files.map_err(|error| format!("{place}: {error}"))?;
    // The reading comes first, so there has to be something to read.
    let laid = thread::scope(|scope| {
        let lay = |file| {
            scope.spawn(move || pass(Way::Write, file, data, &mut [], &AtomicBool::new(false)))
        };
        let laying: Vec<_> = files.iter().map(lay).collect();
        let laid = laying.into_iter().map(|worker| worker.join());
        laid.fold(true, |all, end| all & end.is_ok_and(|end| end.is_ok()))
    });
    if !laid {
        return Err(format!("Direct disk I/O is not available on {place}"));
    }
    measure(Way::Read, &disk, &files, data)?;
    measure(Way::Write, &disk, &files, data)?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_without_a_name_can_be_written_and_read() {
        let folder = env::temp_dir().join(format!("winmakase-disk-test-{}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = nameless(&folder, 0).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0, "it has a name");
        let (mut data, mut own) = (Pages::new(PIECE), Pages::new(PIECE));
        data.bytes().fill(7);
        let go = AtomicBool::new(false);
        pass(Way::Write, &file, data.bytes(), &mut [], &go).unwrap();
        pass(Way::Read, &file, data.bytes(), own.bytes(), &go).unwrap();
        assert!(own.bytes() == data.bytes());
        drop(file);
        fs::remove_dir(&folder).unwrap();
    }

    #[test]
    fn a_rate_is_in_millions_of_bytes_with_a_decimal_below_ten() {
        let work = |read| Work {
            read,
            ..Work::default()
        };
        assert_eq!(Way::Read.rate(&work(0.0)), "0.0");
        assert_eq!(Way::Read.rate(&work(9_940_000.0)), "9.9");
        assert_eq!(Way::Read.rate(&work(3_512_400_000.0)), "3512");
        assert_eq!(Way::Write.rate(&work(3_512_400_000.0)), "0.0");
    }
}
