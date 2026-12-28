//! The batteries that this PC runs on.

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::io::AsRawHandle as _;
use std::ptr::{from_mut, from_ref, null_mut};

use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Power::{
    BATTERY_CAPACITY_RELATIVE, BATTERY_CHARGING, BATTERY_DISCHARGING, BATTERY_INFORMATION,
    BATTERY_IS_SHORT_TERM, BATTERY_QUERY_INFORMATION, BATTERY_STATUS, BATTERY_SYSTEM_BATTERY,
    BATTERY_UNKNOWN_CAPACITY, BATTERY_UNKNOWN_RATE, BATTERY_UNKNOWN_VOLTAGE, BATTERY_WAIT_STATUS,
    BatteryDeviceName, BatteryInformation, GUID_DEVICE_BATTERY, GetSystemPowerStatus,
    IOCTL_BATTERY_QUERY_INFORMATION, IOCTL_BATTERY_QUERY_STATUS, IOCTL_BATTERY_QUERY_TAG,
    SYSTEM_POWER_STATUS,
};

use crate::device;

/// One battery. Energy is in mWh, power in mW and voltage in mV.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Battery {
    pub name: String,
    pub chemistry: String,
    pub charging: bool,
    pub discharging: bool,
    pub energy: Option<u32>,
    pub full: Option<u32>,
    pub design: Option<u32>,
    /// How fast it fills or empties.
    pub power: Option<u32>,
    pub voltage: Option<u32>,
    pub cycles: Option<u32>,
}

/// What Windows knows without asking a battery.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Supply {
    pub mains: Option<bool>,
    pub percent: Option<u8>,
    pub has_battery: bool,
}

pub fn supply() -> Supply {
    // SAFETY: plain numbers.
    let status = unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut status) == 0 {
            return Supply::default();
        }
        status
    };
    Supply {
        mains: match status.ACLineStatus {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        },
        percent: (status.BatteryLifePercent <= 100).then_some(status.BatteryLifePercent),
        // 128 is "no battery", and 255 "can't say".
        has_battery: status.BatteryFlag != 255 && status.BatteryFlag & 128 == 0,
    }
}

/// Asks a device one thing. Says how many bytes the answer has.
pub(crate) fn ask<Q, A>(device: &File, code: u32, question: &Q, answer: &mut A) -> Option<usize> {
    let mut length = 0;
    // SAFETY: both are plain data, and as long as Windows is told.
    let answered = unsafe {
        DeviceIoControl(
            device.as_raw_handle(),
            code,
            from_ref(question).cast(),
            size_of::<Q>() as u32,
            from_mut(answer).cast(),
            size_of::<A>() as u32,
            &mut length,
            null_mut(),
        )
    };
    (answered != 0).then_some(length as usize)
}

fn one(path: &str) -> Option<Battery> {
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    // Windows gives the tag only to somebody who may write, though nothing is written.
    let device = OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(share)
        .open(path)
        .ok()?;
    let mut tag = 0_u32;
    ask(&device, IOCTL_BATTERY_QUERY_TAG, &0_u32, &mut tag)?;
    // An empty bay.
    if tag == 0 {
        return None;
    }
    let question = |level| BATTERY_QUERY_INFORMATION {
        BatteryTag: tag,
        InformationLevel: level,
        AtRate: 0,
    };
    let mut info = BATTERY_INFORMATION::default();
    ask(
        &device,
        IOCTL_BATTERY_QUERY_INFORMATION,
        &question(BatteryInformation),
        &mut info,
    )?;
    let system = info.Capabilities & BATTERY_SYSTEM_BATTERY != 0;
    if !system || info.Capabilities & BATTERY_IS_SHORT_TERM != 0 {
        return None;
    }
    let mut name = [0_u16; 128];
    let named = ask(
        &device,
        IOCTL_BATTERY_QUERY_INFORMATION,
        &question(BatteryDeviceName),
        &mut name,
    );
    // SAFETY: plain numbers. Without a time to wait it answers at once.
    let wait: BATTERY_WAIT_STATUS = BATTERY_WAIT_STATUS {
        BatteryTag: tag,
        ..unsafe { std::mem::zeroed() }
    };
    // SAFETY: plain numbers.
    let mut status: BATTERY_STATUS = unsafe { std::mem::zeroed() };
    ask(&device, IOCTL_BATTERY_QUERY_STATUS, &wait, &mut status)?;
    let chemistry = info.Chemistry.map(|letter| {
        if letter.is_ascii_graphic() {
            letter
        } else {
            b' '
        }
    });
    Some(from_answers(
        &info,
        &status,
        named.map(|_| crate::text(&name)).unwrap_or_default(),
        String::from_utf8_lossy(&chemistry).trim().to_owned(),
    ))
}

fn from_answers(
    info: &BATTERY_INFORMATION,
    status: &BATTERY_STATUS,
    name: String,
    chemistry: String,
) -> Battery {
    // Some only say how full they are, and not in mWh.
    let in_mwh = info.Capabilities & BATTERY_CAPACITY_RELATIVE == 0;
    let energy =
        |value: u32| (in_mwh && value != 0 && value != BATTERY_UNKNOWN_CAPACITY).then_some(value);
    let rate = (in_mwh && status.Rate as u32 != BATTERY_UNKNOWN_RATE)
        .then_some(status.Rate.unsigned_abs());
    Battery {
        name: name.trim().to_owned(),
        chemistry,
        charging: status.PowerState & BATTERY_CHARGING != 0,
        discharging: status.PowerState & BATTERY_DISCHARGING != 0,
        energy: (in_mwh && status.Capacity != BATTERY_UNKNOWN_CAPACITY).then_some(status.Capacity),
        full: energy(info.FullChargedCapacity),
        design: energy(info.DesignedCapacity),
        power: rate,
        voltage: (status.Voltage != BATTERY_UNKNOWN_VOLTAGE && status.Voltage != 0)
            .then_some(status.Voltage),
        cycles: (info.CycleCount != 0).then_some(info.CycleCount),
    }
}

/// Every battery that runs this PC. Not those of a mouse, and not a UPS.
pub fn read() -> Vec<Battery> {
    device::paths(&GUID_DEVICE_BATTERY)
        .iter()
        .filter_map(|path| one(path))
        .collect()
}

/// What a battery is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Charging,
    Discharging,
    Full,
    /// The mains are there and it doesn't charge, though it isn't full: a laptop that
    /// spares its battery.
    Held,
    Unknown,
}

impl Battery {
    /// How full it is: as Windows says it beside the clock, or else worked out.
    pub fn percent(&self, supply: &Supply) -> Option<f64> {
        let own = || Some((f64::from(self.energy?) / f64::from(self.full?) * 100.0).min(100.0));
        supply.percent.map(f64::from).or_else(own)
    }

    /// How much it still takes, in percent of what it took when it was new. Many a new one
    /// takes more than its maker says, and nothing is healthier than whole.
    pub fn health(&self) -> Option<f64> {
        Some((f64::from(self.full?) / f64::from(self.design?) * 100.0).min(100.0))
    }

    pub fn state(&self, supply: &Supply) -> State {
        let percent = self.percent(supply);
        if self.charging {
            State::Charging
        } else if self.discharging {
            State::Discharging
        } else if percent.is_some_and(|percent| percent >= 99.0) {
            State::Full
        } else if supply.mains == Some(true) {
            State::Held
        } else {
            State::Unknown
        }
    }

    /// Until it is empty, or full.
    pub fn minutes(&self) -> Option<u32> {
        let power = self.power.filter(|power| *power > 0)?;
        let energy = if self.discharging {
            self.energy?
        } else if self.charging {
            self.full?.saturating_sub(self.energy?)
        } else {
            return None;
        };
        Some((f64::from(energy) / f64::from(power) * 60.0).round() as u32)
    }
}

/// Two batteries, which some laptops have, as the one that people think of.
pub fn together(batteries: &[Battery]) -> Option<Battery> {
    let (first, others) = batteries.split_first()?;
    let mut all = first.clone();
    let add = |a: Option<u32>, b: Option<u32>| Some(a? + b?);
    for one in others {
        all.energy = add(all.energy, one.energy);
        all.full = add(all.full, one.full);
        all.design = add(all.design, one.design);
        all.power = add(all.power, one.power);
        all.charging |= one.charging;
        all.discharging |= one.discharging;
        all.cycles = all.cycles.max(one.cycles);
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_batteries_count_as_one() {
        let one = Battery {
            discharging: true,
            energy: Some(20_000),
            full: Some(40_000),
            design: Some(50_000),
            power: Some(6_000),
            ..Battery::default()
        };
        let idle = Battery {
            power: Some(0),
            discharging: false,
            energy: Some(40_000),
            ..one.clone()
        };
        let all = together(&[one, idle]).unwrap();
        let percent = all.percent(&Supply::default());
        assert_eq!((percent, all.health()), (Some(75.0), Some(80.0)));
        // 60 Wh at 6 W.
        assert_eq!(all.minutes(), Some(600));
    }

    #[test]
    fn a_battery_better_than_promised_is_whole() {
        // As a Samsung 960XHA has it. OmaStats' own sampler stops at 100 too.
        let better = Battery {
            full: Some(76_048),
            design: Some(73_906),
            ..Battery::default()
        };
        assert_eq!(better.health(), Some(100.0));
    }

    #[test]
    fn a_battery_that_is_spared_is_not_full() {
        let supply = Supply {
            mains: Some(true),
            percent: Some(80),
            has_battery: true,
        };
        let held = Battery::default();
        assert_eq!(held.state(&supply), State::Held);
        let percent = Some(100);
        assert_eq!(held.state(&Supply { percent, ..supply }), State::Full);
    }
}
