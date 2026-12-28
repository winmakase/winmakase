//! The drives, how hard they work, and the volumes on them.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::ptr::null_mut;

use windows_sys::Win32::Storage::FileSystem::{
    BusTypeSd, BusTypeUsb, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDiskFreeSpaceExW, GetDriveTypeW,
    GetLogicalDrives, GetVolumeInformationW, GetVolumeNameForVolumeMountPointW, GetVolumePathNameW,
    IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
};
use windows_sys::Win32::System::Ioctl::{
    DEVICE_SEEK_PENALTY_DESCRIPTOR, DISK_PERFORMANCE, IOCTL_DISK_PERFORMANCE,
    IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_PROPERTY_QUERY,
    STORAGE_TEMPERATURE_DATA_DESCRIPTOR, StorageDeviceProperty, StorageDeviceSeekPenaltyProperty,
    StorageDeviceTemperatureProperty, VOLUME_DISK_EXTENTS,
};

use crate::battery::ask;

/// What a drive has done since Windows started. Times are in units of 100 ns.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Counted {
    read: i64,
    written: i64,
    /// What all requests took together.
    waited: i64,
    idle: i64,
    requests: u64,
    at: i64,
}

/// How hard a drive worked since the last look.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Work {
    /// Bytes a second.
    pub read: f64,
    pub write: f64,
    /// Milliseconds for one request. None when there was none.
    pub latency: Option<f64>,
    /// How many requests were on their way, on average.
    pub queue: f64,
    /// Percent of the time.
    pub busy: f64,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Drive {
    pub number: u32,
    pub model: String,
    /// The same after a restart, when Windows may number the drives differently.
    pub id: String,
    pub rotational: bool,
    pub external: bool,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Volume {
    /// `C:\`
    pub mount: String,
    pub format: String,
    pub size: u64,
    pub free: u64,
    /// The drive it is on. None for a share on the network.
    pub drive: Option<u32>,
    pub network: bool,
    pub removable: bool,
}

struct Open {
    drive: Drive,
    device: File,
    before: Option<Counted>,
}

#[derive(Default)]
pub struct Disks {
    open: BTreeMap<u32, Open>,
}

/// Opened without the right to read or write, which anybody may, and which is enough to
/// ask about it.
fn open(path: &str) -> Option<File> {
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    OpenOptions::new()
        .access_mode(0)
        .share_mode(share)
        .open(path)
        .ok()
}

fn counted(device: &File) -> Option<Counted> {
    let mut found = DISK_PERFORMANCE::default();
    ask(device, IOCTL_DISK_PERFORMANCE, &(), &mut found)?;
    Some(Counted {
        read: found.BytesRead,
        written: found.BytesWritten,
        waited: found.ReadTime + found.WriteTime,
        idle: found.IdleTime,
        requests: u64::from(found.ReadCount) + u64::from(found.WriteCount),
        at: found.QueryTime,
    })
}

pub fn work(before: &Counted, now: &Counted) -> Work {
    let ticks = (now.at - before.at) as f64;
    if ticks <= 0.0 {
        return Work::default();
    }
    let grown = |now: i64, before: i64| (now - before).max(0) as f64;
    let a_second = |bytes: f64| bytes / ticks * 1e7;
    let waited = grown(now.waited, before.waited);
    let requests = now.requests.saturating_sub(before.requests);
    Work {
        read: a_second(grown(now.read, before.read)),
        write: a_second(grown(now.written, before.written)),
        latency: (requests > 0).then(|| waited / requests as f64 / 1e4),
        queue: waited / ticks,
        busy: (100.0 - grown(now.idle, before.idle) / ticks * 100.0).clamp(0.0, 100.0),
    }
}

/// The text at a place in what a drive says about itself.
fn told(answer: &[u8], at: u32) -> String {
    let text = answer
        .get(at as usize..)
        .filter(|_| at != 0)
        .unwrap_or_default();
    let end = text
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(text.len());
    let text = String::from_utf8_lossy(&text[..end]);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A name for the settings: the model, and a few letters worked out from the serial
/// number, which is nobody's business there.
fn lasting_id(model: &str, serial: &str) -> String {
    let hash = serial.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let model: String = model
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter
            } else {
                '_'
            }
        })
        .collect();
    format!("{model}-{hash:08x}")
}

fn property<A>(device: &File, property: i32, answer: &mut A) -> Option<usize> {
    let question = STORAGE_PROPERTY_QUERY {
        PropertyId: property,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    ask(device, IOCTL_STORAGE_QUERY_PROPERTY, &question, answer)
}

fn about(number: u32, device: &File) -> Drive {
    // STORAGE_DEVICE_DESCRIPTOR: four offsets from the fourth number on, then the bus.
    let mut answer = [0_u32; 256];
    let known = property(device, StorageDeviceProperty, &mut answer).is_some();
    let bytes: Vec<u8> = answer.iter().flat_map(|part| part.to_le_bytes()).collect();
    let (vendor, product, serial) = (
        told(&bytes, answer[3]),
        told(&bytes, answer[4]),
        told(&bytes, answer[6]),
    );
    let model = format!("{vendor} {product}").trim().to_owned();
    let mut seek = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
    let rotational = property(device, StorageDeviceSeekPenaltyProperty, &mut seek).is_some();
    Drive {
        number,
        id: if model.is_empty() {
            format!("disk{number}")
        } else {
            lasting_id(&model, &serial)
        },
        model,
        rotational: rotational && seek.IncursSeekPenalty,
        external: known && [BusTypeUsb, BusTypeSd].contains(&(answer[7] as i32)),
    }
}

/// Degrees, for the drives that say.
fn temperature(device: &File) -> Option<f64> {
    let mut answer = [0_u64; 64];
    property(device, StorageDeviceTemperatureProperty, &mut answer)?;
    // SAFETY: the answer begins with this struct, and the buffer is longer and aligned.
    let told = unsafe {
        &*answer
            .as_ptr()
            .cast::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>()
    };
    let degrees = told.TemperatureInfo[0].Temperature;
    (told.InfoCount > 0 && degrees > 0 && degrees < 150).then_some(f64::from(degrees))
}

impl Disks {
    /// Looks which drives there are. Cheap, but once in a few seconds is enough.
    pub fn find(&mut self) {
        // Drives are numbered from 0, with a gap where one was taken out.
        for number in 0..32 {
            if self.open.contains_key(&number) {
                continue;
            }
            let Some(device) = open(&format!(r"\\.\PhysicalDrive{number}")) else {
                continue;
            };
            let drive = about(number, &device);
            self.open.insert(
                number,
                Open {
                    drive,
                    device,
                    before: None,
                },
            );
        }
    }

    /// The work since the last call. A drive that is new has none yet.
    pub fn read(&mut self) -> Vec<(Drive, Option<Work>)> {
        let mut found = Vec::new();
        // One that was pulled out answers no more.
        self.open.retain(|_, open| {
            let Some(now) = counted(&open.device) else {
                return false;
            };
            let before = open.before.replace(now);
            found.push((open.drive.clone(), before.map(|before| work(&before, &now))));
            true
        });
        found
    }

    pub fn drives(&self) -> impl Iterator<Item = &Drive> {
        self.open.values().map(|open| &open.drive)
    }

    /// Degrees, by number, for the drives that say.
    pub fn temperatures(&self) -> BTreeMap<u32, f64> {
        let open = self.open.iter();
        open.filter_map(|(number, open)| Some((*number, temperature(&open.device)?)))
            .collect()
    }
}

/// The letters in use, with what kind of drive Windows says is behind each.
pub fn letters() -> Vec<(char, u32)> {
    // SAFETY: takes no pointers.
    let used = unsafe { GetLogicalDrives() };
    let letters = (b'A'..=b'Z')
        .filter(|letter| used >> (letter - b'A') & 1 == 1)
        .map(char::from);
    letters
        .map(|letter| {
            let root: Vec<u16> = format!("{letter}:\\").encode_utf16().chain([0]).collect();
            // SAFETY: the path ends in a zero.
            (letter, unsafe { GetDriveTypeW(root.as_ptr()) })
        })
        .collect()
}

pub const REMOVABLE: u32 = 2;
pub const FIXED: u32 = 3;
pub const REMOTE: u32 = 4;

/// What is on a letter. For a share on the network this can take as long as its server likes.
pub fn volume(letter: char, kind: u32) -> Option<Volume> {
    let mount = format!("{letter}:\\");
    let root: Vec<u16> = mount.encode_utf16().chain([0]).collect();
    let (mut free, mut size) = (0, 0);
    // SAFETY: the path ends in a zero, and the out-pointers are valid.
    let known = unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut size, null_mut()) };
    if known == 0 || size == 0 {
        return None;
    }
    let mut format = [0_u16; 64];
    // SAFETY: as above, and the buffer is as long as Windows is told.
    unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            null_mut(),
            format.as_mut_ptr(),
            format.len() as u32,
        )
    };
    let network = kind == REMOTE;
    let drive = (!network)
        .then(|| open(&format!(r"\\.\{letter}:")))
        .flatten();
    let drive = drive.and_then(|device| drive_under(&device));
    Some(Volume {
        mount,
        format: crate::text(&format),
        size,
        free,
        drive,
        network,
        removable: kind == REMOVABLE,
    })
}

/// The number of the drive that a volume is on.
fn drive_under(volume: &File) -> Option<u32> {
    let mut extents = VOLUME_DISK_EXTENTS::default();
    ask(
        volume,
        IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
        &(),
        &mut extents,
    )?;
    // Volumes that only pretend, such as Google Drive's, name a drive and no place on it.
    let on = extents.Extents[0];
    (extents.NumberOfDiskExtents > 0 && on.ExtentLength > 0).then_some(on.DiskNumber)
}

/// The volume that a folder is on, for whoever watches it at work.
pub struct Behind {
    volume: File,
    /// The model of the drive under it, or the volume's letter where Windows names none.
    pub model: String,
    /// What the user may still write there, in bytes.
    pub free: u64,
}

impl Behind {
    /// None for a share on the network and for one that only pretends to be a disk.
    pub fn of(folder: &Path) -> Option<Self> {
        let folder: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
        let (mut mount, mut name, mut free) = ([0_u16; 1024], [0_u16; 64], 0);
        // SAFETY: the paths end in a zero, the buffers are as long as Windows is told, and
        // the out-pointer is valid.
        let known = unsafe {
            GetVolumePathNameW(folder.as_ptr(), mount.as_mut_ptr(), mount.len() as u32) != 0
                && GetVolumeNameForVolumeMountPointW(
                    mount.as_ptr(),
                    name.as_mut_ptr(),
                    name.len() as u32,
                ) != 0
                && GetDiskFreeSpaceExW(mount.as_ptr(), &mut free, null_mut(), null_mut()) != 0
        };
        if !known {
            return None;
        }
        // With the \ at its end it is the folder at the top and not the volume.
        let volume = open(crate::text(&name).trim_end_matches('\\'))?;
        let model = drive_under(&volume)
            .and_then(|number| {
                Some(about(
                    number,
                    &open(&format!(r"\\.\PhysicalDrive{number}"))?,
                ))
            })
            .map(|drive| drive.model)
            .filter(|model| !model.is_empty())
            .unwrap_or_else(|| crate::text(&mount).trim_end_matches('\\').to_owned());
        counted(&volume)?;
        Some(Self {
            volume,
            model,
            free,
        })
    }

    pub fn counted(&self) -> Option<Counted> {
        counted(&self.volume)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_behind_a_folder_counts_what_it_does() {
        let behind = Behind::of(&std::env::temp_dir()).expect("no volume behind the temp folder");
        assert!(behind.free > 0 && !behind.model.is_empty());
        let now = behind.counted().unwrap();
        assert!(now.at > 0 && now.read > 0, "{now:?}");
        assert!(Behind::of(Path::new(r"\\localhost\no-such-share\folder")).is_none());
    }

    #[test]
    fn work_is_what_grew_since_the_last_look() {
        let before = Counted {
            read: 1000,
            written: 0,
            waited: 0,
            idle: 0,
            requests: 10,
            at: 0,
        };
        // Two seconds later: 4 MB read by 100 requests of 5 ms, and idle for three quarters.
        let now = Counted {
            read: 4_001_000,
            written: 0,
            waited: 5_000_000,
            idle: 15_000_000,
            requests: 110,
            at: 20_000_000,
        };
        let work = work(&before, &now);
        assert_eq!((work.read, work.write), (2_000_000.0, 0.0));
        assert_eq!(
            (work.latency, work.queue, work.busy),
            (Some(5.0), 0.25, 25.0)
        );
    }

    #[test]
    fn a_drive_is_known_again_without_its_serial_number() {
        let id = lasting_id("Samsung SSD 990 PRO 2TB", "S7KHNJ0X123456");
        assert!(id.starts_with("Samsung_SSD_990_PRO_2TB-"));
        assert!(!id.contains("S7KHNJ0X123456") && !id.contains(','));
        assert_ne!(id, lasting_id("Samsung SSD 990 PRO 2TB", "S7KHNJ0X123457"));
    }
}
