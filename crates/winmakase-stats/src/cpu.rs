//! The processor: how busy, how fast, and what it is.

use windows_sys::Win32::System::Power::{
    CallNtPowerInformation, PROCESSOR_POWER_INFORMATION, ProcessorInformation,
};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows_sys::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, RelationProcessorCore,
    SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
use windows_sys::Win32::System::Threading::{
    GetActiveProcessorCount, GetActiveProcessorGroupCount,
};
use windows_sys::w;

use crate::nt;

/// How long one logical processor has done what since Windows started, in units of 100 ns.
/// `kernel` has `idle` in it.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Times {
    idle: i64,
    kernel: i64,
    user: i64,
    deferred: i64,
    interrupts: i64,
    interrupt_count: u32,
}

/// Percent of the time since the last look.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Load {
    pub busy: f64,
    pub user: f64,
    pub system: f64,
}

#[derive(Clone, Default, Debug)]
pub struct Reading {
    pub all: Load,
    /// Busy, for each logical processor.
    pub each: Vec<f64>,
}

/// What stays the same while Windows runs.
#[derive(Clone, Default, Debug)]
pub struct About {
    pub name: String,
    pub cores: usize,
    pub threads: usize,
    /// The logical processors on the slower, thriftier cores, where there are two kinds.
    pub efficiency: Vec<usize>,
    /// The speed it is sold with.
    pub base_mhz: u32,
}

#[derive(Default)]
pub struct Cpu {
    before: Vec<Times>,
    buffer: Vec<u64>,
}

fn load(before: &[Times], now: &[Times]) -> Load {
    let grown = |of: fn(&Times) -> i64| -> f64 {
        let pairs = now.iter().zip(before);
        pairs
            .map(|(now, before)| (of(now) - of(before)).max(0) as f64)
            .sum()
    };
    let (idle, kernel, user) = (grown(|t| t.idle), grown(|t| t.kernel), grown(|t| t.user));
    let total = kernel + user;
    if total <= 0.0 {
        return Load::default();
    }
    let share = |part: f64| (part / total * 100.0).clamp(0.0, 100.0);
    Load {
        busy: share(total - idle),
        user: share(user),
        system: share(kernel - idle),
    }
}

impl Cpu {
    fn times(&mut self) -> Vec<Times> {
        let mut found = Vec::new();
        // SAFETY: takes no pointers.
        for group in 0..unsafe { GetActiveProcessorGroupCount() } {
            let Ok(bytes) = nt::query(nt::PROCESSOR_PERFORMANCE, Some(group), &mut self.buffer)
            else {
                return Vec::new();
            };
            let count = bytes / size_of::<Times>();
            // SAFETY: the answer is an array of this struct, and the buffer is aligned for it.
            let times =
                unsafe { std::slice::from_raw_parts(self.buffer.as_ptr().cast::<Times>(), count) };
            found.extend_from_slice(times);
        }
        found
    }

    /// Hundredths of a second since Windows started, of all logical processors together:
    /// those in which nothing ran, and all.
    pub fn since_start(&mut self) -> Option<(i64, i64)> {
        let times = self.times();
        let sum = |of: fn(&Times) -> i64| times.iter().map(of).sum::<i64>() / 100_000;
        (!times.is_empty()).then(|| (sum(|t| t.idle), sum(|t| t.kernel + t.user)))
    }

    /// The load since the last call. Nothing the first time.
    pub fn read(&mut self) -> Option<Reading> {
        let now = self.times();
        let before = std::mem::replace(&mut self.before, now);
        let now = &self.before;
        if now.is_empty() || before.len() != now.len() {
            return None;
        }
        let each = now.iter().zip(&before);
        Some(Reading {
            all: load(&before, now),
            each: each
                .map(|(now, before)| load(&[*before], &[*now]).busy)
                .collect(),
        })
    }
}

pub fn about() -> About {
    let mut name = [0_u16; 256];
    let mut size = size_of_val(&name) as u32;
    // SAFETY: the strings end in a zero and size is the buffer's.
    let named = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
            w!("ProcessorNameString"),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            name.as_mut_ptr().cast(),
            &mut size,
        )
    } == 0;
    let mut about = About {
        name: if named {
            tidy(&crate::text(&name))
        } else {
            String::new()
        },
        // SAFETY: takes no pointers. 0xFFFF asks for every group.
        threads: unsafe { GetActiveProcessorCount(0xFFFF) } as usize,
        ..About::default()
    };
    cores(&mut about);

    // SAFETY: plain numbers, for which zeros are fine.
    let mut power: Vec<PROCESSOR_POWER_INFORMATION> =
        vec![unsafe { std::mem::zeroed() }; about.threads.max(1)];
    // SAFETY: the buffer is as long as Windows is told.
    let status = unsafe {
        CallNtPowerInformation(
            ProcessorInformation,
            std::ptr::null(),
            0,
            power.as_mut_ptr().cast(),
            size_of_val(&power[..]) as u32,
        )
    };
    if status == 0 {
        about.base_mhz = power.iter().map(|one| one.MaxMhz).max().unwrap_or(0);
    }
    about
}

/// As OmaStats' own sampler writes it.
fn tidy(name: &str) -> String {
    let plain = ["(R)", "(TM)", "(tm)"]
        .iter()
        .fold(name.to_owned(), |name, mark| name.replace(mark, ""));
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cores(about: &mut About) {
    let mut length = 0;
    // SAFETY: with no buffer it only says how long one has to be.
    unsafe {
        GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &mut length)
    };
    let mut buffer = vec![0_u64; (length as usize).div_ceil(8)];
    // SAFETY: the buffer has the length that was asked for.
    let found = unsafe {
        GetLogicalProcessorInformationEx(
            RelationProcessorCore,
            buffer.as_mut_ptr().cast(),
            &mut length,
        )
    };
    if found == 0 {
        about.cores = about.threads;
        return;
    }
    // SAFETY: takes no pointers.
    let first_of = |group: u16| -> usize {
        (0..group)
            .map(|group| unsafe { GetActiveProcessorCount(group) } as usize)
            .sum()
    };
    let (mut at, mut found) = (0, Vec::new());
    while at < length as usize {
        // SAFETY: records follow one another, each with its own length, up to `length`.
        let (core, size) = unsafe {
            let record = buffer
                .as_ptr()
                .cast::<u8>()
                .add(at)
                .cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>();
            ((*record).Anonymous.Processor, (*record).Size as usize)
        };
        let threads: Vec<usize> = (0..usize::BITS as usize)
            .filter(|bit| core.GroupMask[0].Mask >> bit & 1 == 1)
            .map(|bit| first_of(core.GroupMask[0].Group) + bit)
            .collect();
        found.push((core.EfficiencyClass, threads));
        at += size.max(1);
    }
    about.cores = found.len();
    let fastest = found.iter().map(|(class, _)| *class).max().unwrap_or(0);
    let slower = found.into_iter().filter(|(class, _)| *class < fastest);
    about.efficiency = slower.flat_map(|(_, threads)| threads).collect();
    about.efficiency.sort_unstable();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_time_is_not_counted_as_work_of_windows() {
        let before = Times {
            idle: 100,
            kernel: 150,
            user: 50,
            ..Times::default()
        };
        // 1000 later: 700 idle, 200 at work for Windows, 100 for programs.
        let now = Times {
            idle: 800,
            kernel: 1050,
            user: 150,
            ..Times::default()
        };
        let load = load(&[before], &[now]);
        assert_eq!((load.busy, load.system, load.user), (30.0, 20.0, 10.0));
    }
}
