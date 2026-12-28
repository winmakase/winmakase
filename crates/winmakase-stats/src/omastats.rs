//! The sampler of OmaStats, a plugin for Omarchy's bar by Carmine Paolino (MIT), with
//! Windows' numbers.
//!
//! The plugin comes with one that reads Linux' /proc and /sys, and starts it as
//! `python3 sampler.py --interval 1`. This one speaks the same, so nothing of the plugin
//! changes: a line of JSON for each interval, and orders on its input.
//!
//!     detail 0|1|2    0 = the panel is closed, 1 = the busiest programs, 2 = all of them
//!     focus <page>    the page that the panel shows
//!     interval <sec>  0.1 to 30
//!     quit
//!
//! `pubip`, which asks a server on the internet for the PC's address there, is not
//! answered: nothing here ever asks anybody.
//!
//! It runs as long as the desktop does, also on a battery. So with the panel closed what
//! nobody sees is looked at seldom or not at all.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};
use windows_sys::Win32::System::SystemInformation::GetTickCount64;

use crate::battery::{self, Battery, State, Supply};
use crate::cpu::{self, Cpu};
use crate::disk::{self, Disks, Drive, Volume, Work};
use crate::gpu::{self, Gpu};
use crate::hardware::{Hardware, Zone};
use crate::memory;
use crate::net::{Addresses, Network};
use crate::process::{Process, Processes};

/// How many programs a list has, and the list of all.
const BUSIEST: usize = 6;
const ALL: usize = 400;

/// Between the two looks that the first shares of a program come from.
const WARM_UP: Duration = Duration::from_millis(250);

const COUNTERS_WAIT: Duration = Duration::from_secs(3);

/// How long a share on the network may take to say how full it is.
const SHARE_PATIENCE: Duration = Duration::from_millis(800);

#[derive(Debug, PartialEq)]
enum Order {
    Detail(u8),
    Focus(String),
    Interval(f64),
    Quit,
}

fn order(line: &str) -> Option<Order> {
    let mut words = line.split_whitespace();
    match (words.next()?, words.next()) {
        ("detail", Some(level)) => Some(Order::Detail(match level {
            "2" | "full" | "all" => 2,
            "1" | "true" | "on" => 1,
            _ => 0,
        })),
        ("focus", Some(page)) => Some(Order::Focus(page.to_owned())),
        ("interval", Some(seconds)) => seconds.parse().ok().and_then(interval).map(Order::Interval),
        ("quit", _) => Some(Order::Quit),
        _ => None,
    }
}

fn interval(seconds: f64) -> Option<f64> {
    seconds.is_finite().then(|| seconds.clamp(0.1, 30.0))
}

fn round(value: f64, digits: i32) -> f64 {
    let scale = 10_f64.powi(digits);
    (value * scale).round() / scale
}

/// Something that is looked at only now and then.
struct Seldom<T> {
    value: T,
    at: Option<Instant>,
}

impl<T> Seldom<T> {
    fn new(value: T) -> Self {
        Self { value, at: None }
    }

    fn after(&mut self, wait: Duration, look: impl FnOnce(&mut T)) -> &T {
        // A tick comes a little early or late.
        let due = |at: Instant| at.elapsed() + Duration::from_millis(50) >= wait;
        if self.at.is_none_or(due) {
            look(&mut self.value);
            self.at = Some(Instant::now());
        }
        &self.value
    }
}

struct Sampler {
    about: cpu::About,
    cpu: Cpu,
    disks: Disks,
    network: Network,
    gpu: Gpu,
    users: Option<gpu::Users>,
    hardware: Option<Hardware>,
    opening: Receiver<Option<Hardware>>,
    processes: Processes,

    drives: Seldom<()>,
    cards: Seldom<()>,
    card_work: Seldom<Vec<gpu::Reading>>,
    volumes: Seldom<Vec<Volume>>,
    shares: Seldom<Shares>,
    warmth: Seldom<Warmth>,
    addresses: Seldom<Addresses>,
    batteries: Seldom<Vec<Battery>>,
    supply: Supply,

    detail: u8,
    focus: String,
    sequence: u64,
    last: Instant,
}

#[derive(Default)]
struct Warmth {
    zones: Vec<Zone>,
    speed: Option<f64>,
    drives: BTreeMap<u32, f64>,
    cards: HashMap<String, gpu::Warmth>,
}

/// The shares on the network. Each is asked on a thread of its own, and one that doesn't
/// answer isn't asked again until it has.
#[derive(Default)]
struct Shares {
    asked: BTreeMap<char, Receiver<Option<Volume>>>,
    known: BTreeMap<char, Volume>,
}

impl Shares {
    fn look(&mut self) {
        let letters = disk::letters()
            .into_iter()
            .filter(|(_, kind)| *kind == disk::REMOTE);
        let letters: Vec<char> = letters.map(|(letter, _)| letter).collect();
        self.known.retain(|letter, _| letters.contains(letter));
        for letter in letters {
            self.asked.entry(letter).or_insert_with(|| {
                let (tell, told) = channel();
                std::thread::spawn(move || tell.send(disk::volume(letter, disk::REMOTE)));
                told
            });
        }
        let until = Instant::now() + SHARE_PATIENCE;
        self.asked.retain(|letter, told| {
            match told.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(Some(volume)) => {
                    self.known.insert(*letter, volume);
                    false
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.known.remove(letter);
                    true
                }
                Ok(None) | Err(RecvTimeoutError::Disconnected) => {
                    self.known.remove(letter);
                    false
                }
            }
        });
    }
}

fn drive_name(number: u32) -> String {
    format!("Disk {number}")
}

fn secs(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

impl Sampler {
    fn new() -> Self {
        // Windows takes a third of a second of processor time for its first counter. That is
        // better spent once the desktop stands, and not in the way of the first line.
        let (tell, opening) = channel();
        std::thread::spawn(move || {
            std::thread::sleep(COUNTERS_WAIT);
            tell.send(Hardware::open())
        });
        let mut sampler = Self {
            about: cpu::about(),
            cpu: Cpu::default(),
            disks: Disks::default(),
            network: Network::default(),
            gpu: Gpu::default(),
            users: None,
            hardware: None,
            opening,
            processes: Processes::default(),
            drives: Seldom::new(()),
            cards: Seldom::new(()),
            card_work: Seldom::new(Vec::new()),
            volumes: Seldom::new(Vec::new()),
            shares: Seldom::new(Shares::default()),
            warmth: Seldom::new(Warmth::default()),
            addresses: Seldom::new(HashMap::new()),
            batteries: Seldom::new(Vec::new()),
            supply: Supply::default(),
            detail: 0,
            focus: String::new(),
            sequence: 0,
            last: Instant::now(),
        };
        // So that the first line has something to compare with.
        sampler.drives.after(secs(0), |()| sampler.disks.find());
        sampler.cards.after(secs(0), |()| sampler.gpu.find());
        sampler.cpu.read();
        sampler.disks.read();
        sampler.network.read();
        sampler.gpu.read();
        sampler
    }

    fn open(&self) -> bool {
        self.detail > 0
    }

    /// Takes an order. Says whether to end.
    fn take(&mut self, order: Order, interval: &mut f64) -> bool {
        match order {
            Order::Detail(level) => {
                // What was seldom looked at is wanted now.
                if level > 0 && self.detail == 0 {
                    self.warmth.at = None;
                    self.batteries.at = None;
                }
                self.detail = level;
            }
            Order::Focus(page) => self.focus = page,
            Order::Interval(seconds) => *interval = seconds,
            Order::Quit => return true,
        }
        false
    }

    fn line(&mut self, interval: f64) -> String {
        // The shares of programs are the difference of two looks. When the panel opens they
        // are taken one after the other, and not a second later.
        let on_cards = self.open() && self.focus == "gpu";
        let cold = self.open() && self.processes.is_cold();
        if cold {
            self.processes.read(self.about.threads);
        }
        let cold_cards = on_cards && self.users.is_none();
        if cold_cards {
            self.users = gpu::Users::open();
            if let Some(users) = &mut self.users {
                users.read(&[]);
            }
        }
        if cold || cold_cards {
            std::thread::sleep(WARM_UP);
        }
        if !self.open() {
            self.processes.forget();
        }
        if !on_cards {
            self.users = None;
        }

        let elapsed = self.last.elapsed().as_secs_f64();
        self.last = Instant::now();
        let warmth = if self.open() { secs(2) } else { secs(5) };
        // The panel shows them, and otherwise nobody does.
        self.drives.after(secs(10), |()| self.disks.find());
        self.cards.after(secs(60), |()| self.gpu.find());

        let programs = self.open().then(|| self.processes.read(self.about.threads));
        // Of all that is looked at for the bar this takes the most, by far.
        let often = if self.open() { secs(0) } else { secs(3) };
        let cards = self
            .card_work
            .after(often, |known| *known = self.gpu.read())
            .clone();
        self.look_at_warmth(warmth);

        let mut line = json!({
            "seq": self.sequence,
            "t": SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |now| now.as_secs_f64()),
            "elapsed": round(elapsed, 3),
            "interval": interval,
            "errors": [],
        });
        line["cpu"] = self.processor();
        let cards = self.cards_told(&cards, programs.as_deref());
        line["gpu"] = cards.first().cloned().unwrap_or(Value::Null);
        line["sensors"] = self.sensors(&cards);
        line["gpus"] = cards.into();
        line["mem"] = memory::read().map_or(Value::Null, |memory| memory_told(&memory));
        line["disks"] = self.storage();
        line["net"] = self.interfaces();
        line["battery"] = self.power_source();
        // Windows tells nobody but its drivers what the parts of a processor draw.
        line["power"] = json!({ "zones": {}, "psu": null });
        line["procs"] = programs.map_or(Value::Null, |programs| {
            told_by_name(&programs, self.detail > 1)
        });
        self.sequence += 1;
        line.to_string()
    }

    fn look_at_warmth(&mut self, wait: Duration) {
        let Self {
            warmth,
            hardware,
            opening,
            disks,
            gpu,
            ..
        } = self;
        warmth.after(wait, |warmth| {
            if let Ok(opened) = opening.try_recv() {
                *hardware = opened;
            }
            if let Some(hardware) = hardware {
                hardware.look();
                warmth.zones = hardware.zones();
                warmth.speed = hardware.speed();
            }
            warmth.drives = disks.temperatures();
            warmth.cards = gpu.warmth();
        });
    }

    fn processor(&mut self) -> Value {
        let load = self.cpu.read();
        let share = |of: fn(&cpu::Load) -> f64| load.as_ref().map(|load| round(of(&load.all), 1));
        let warmth = &self.warmth.value;
        let hottest = warmth
            .zones
            .iter()
            .map(|zone| zone.celsius)
            .fold(f64::NAN, f64::max);
        let mhz = warmth
            .speed
            .map(|percent| (percent / 100.0 * f64::from(self.about.base_mhz)).round());
        let mut told = json!({
            "total": share(|all| all.busy),
            "user": share(|all| all.user),
            "system": share(|all| all.system),
            "iowait": null,
            "pressureSome": null,
            "cores": load.iter().flat_map(|load| &load.each).map(|busy| round(*busy, 1)).collect::<Vec<_>>(),
            "mhz": mhz.unwrap_or(0.0),
            // Windows knows the speed it is sold with, and not how far a boost goes.
            "maxMhz": null,
            "load": null,
            // SAFETY: takes no arguments.
            "uptime": unsafe { GetTickCount64() } as f64 / 1000.0,
            "model": self.about.name,
            "coreCount": self.about.cores,
            "threadCount": self.about.threads,
            "efficiency": self.about.efficiency,
            "power": null,
            "powerLimit": null,
        });
        // As the plugin's own sampler does where only the firmware measures. It takes null for
        // 0 degrees.
        if hottest.is_finite() {
            told["temp"] = json!(round(hottest, 1));
        }
        told
    }

    fn cards_told(&mut self, cards: &[gpu::Reading], programs: Option<&[Process]>) -> Vec<Value> {
        let users = self.users.as_mut().map(|users| users.read(cards));
        let names: HashMap<u32, &str> = programs
            .unwrap_or_default()
            .iter()
            .map(|one| (one.id, one.name.as_str()))
            .collect();
        let told = cards.iter().map(|reading| {
            let card = &reading.card;
            let celsius = self
                .warmth
                .value
                .cards
                .get(&card.place)
                .and_then(|card| card.celsius);
            let mut told = json!({
                "id": card.place,
                "name": card.name.replace("(R)", "").replace("(TM)", ""),
                "vendor": card.vendor,
                "integrated": card.integrated,
                "asleep": reading.asleep,
                "util": reading.busy.map(|busy| round(busy, 1)),
                "memUsed": reading.memory_used,
                "memTotal": reading.memory_used.map(|_| card.memory),
                "power": null,
                "powerLimit": null,
                "mhz": reading.mhz.map(f64::round),
                "maxMhz": reading.max_mhz.map(f64::round),
                "fan": null,
            });
            if let Some(celsius) = celsius {
                told["temp"] = json!(round(celsius, 1));
            }
            if let Some(users) = &users {
                told["procs"] = card_users(users, &card.place, &names);
            }
            told
        });
        let mut told: Vec<Value> = told.collect();
        // The first is the one that counts where only one is shown.
        told.sort_by_key(|card| card["integrated"] == true);
        told
    }

    fn sensors(&self, cards: &[Value]) -> Value {
        let warmth = &self.warmth.value;
        let mut temps: Vec<Value> = Vec::new();
        for zone in &warmth.zones {
            // `\_TZ.TZ00`
            let label = zone.name.rsplit('.').next().unwrap_or(&zone.name);
            temps.push(json!({
                "chip": "ACPI", "id": format!("acpitz/{label}"), "label": label,
                "value": round(zone.celsius, 1), "max": 0,
            }));
        }
        for drive in self.disks.drives() {
            let Some(celsius) = warmth.drives.get(&drive.number) else {
                continue;
            };
            let name = drive_name(drive.number);
            temps.push(json!({
                "chip": name, "id": format!("drive@{}/temp1", drive.id), "label": name,
                "value": celsius, "max": 0,
            }));
        }
        let mut fans: Vec<Value> = Vec::new();
        for card in cards {
            let (place, name) = (card["id"].as_str().unwrap_or_default(), &card["name"]);
            // The plugin adds NVIDIA's by itself.
            if card["vendor"] != "nvidia" && card["temp"].is_number() {
                temps.push(json!({
                    "chip": "GPU", "id": format!("gpu@{place}/temp1"), "label": name,
                    "value": card["temp"], "max": 0,
                }));
            }
            if let Some(rpm) = warmth.cards.get(place).and_then(|card| card.fan_rpm) {
                fans.push(json!({
                    "chip": "GPU", "id": format!("gpu@{place}/fan1"),
                    "label": format!("{} fan", name.as_str().unwrap_or("GPU")), "rpm": rpm,
                }));
            }
        }
        let gpu = cards.iter().find(|card| card["temp"].is_number());
        json!({ "temps": temps, "fans": fans, "gpuTemp": gpu.map(|card| card["temp"].clone()) })
    }

    fn storage(&mut self) -> Value {
        let work = self.disks.read();
        let volumes = self.volumes.after(secs(10), |volumes| {
            let here = disk::letters().into_iter();
            let here = here.filter(|(_, kind)| matches!(*kind, disk::FIXED | disk::REMOVABLE));
            *volumes = here
                .filter_map(|(letter, kind)| disk::volume(letter, kind))
                .collect();
        });
        let mut volumes = volumes.clone();
        // Asking a share can wake a server, or a connection.
        if self.detail > 0 {
            let shares = self.shares.after(secs(10), Shares::look);
            volumes.extend(shares.known.values().cloned());
        }
        let warmth = &self.warmth.value.drives;
        let each = work.iter().map(|(drive, work)| {
            (
                drive_name(drive.number),
                drive_told(drive, work.as_ref(), warmth.get(&drive.number)),
            )
        });
        let each: Map<String, Value> = each.collect();
        let sum = |of: fn(&Work) -> f64| {
            work.iter()
                .filter_map(|(_, work)| work.as_ref())
                .map(of)
                .sum::<f64>()
        };
        json!({
            "volumes": volumes.iter().map(|volume| {
                let drive = work.iter().map(|(drive, _)| drive).find(|drive| Some(drive.number) == volume.drive);
                volume_told(volume, drive, volume.drive.and_then(|number| warmth.get(&number)))
            }).collect::<Vec<_>>(),
            "read": sum(|work| work.read),
            "write": sum(|work| work.write),
            "perDisk": each,
            "pressureSome": null,
            "pressureFull": null,
        })
    }

    fn interfaces(&mut self) -> Value {
        let found = self.network.read();
        // They are only on the network's page.
        if self.detail > 0 {
            self.addresses
                .after(secs(10), |addresses| *addresses = crate::net::addresses());
        }
        let default = found.iter().find(|one| one.default);
        let sum = |of: fn(&crate::net::Interface) -> f64| match default {
            Some(one) => of(one),
            None => found.iter().map(of).sum(),
        };
        let told = found.iter().map(|one| {
            let (four, six) = self.addresses.value.get(&one.index).cloned().unwrap_or_default();
            json!({
                "name": one.name, "up": one.up, "default": one.default, "wireless": one.wireless,
                "speed": one.speed / 1_000_000,
                "rx": one.receiving, "tx": one.sending, "rxTotal": one.received, "txTotal": one.sent,
                "ipv4": four, "ipv6": six,
            })
        });
        json!({
            "ifaces": told.collect::<Vec<_>>(),
            "default": default.map_or("", |one| &one.name),
            "rx": sum(|one| one.receiving),
            "tx": sum(|one| one.sending),
            "online": found.iter().any(|one| one.up),
            "publicIp": "",
            // What each program sends Windows tells only an administrator. An empty list
            // would say that there is no traffic.
            "procs": null,
        })
    }

    fn power_source(&mut self) -> Value {
        let supply = battery::supply();
        // Plugged in or out: all of it is different now.
        if supply.mains != self.supply.mains || supply.has_battery != self.supply.has_battery {
            self.batteries.at = None;
        }
        self.supply = supply;
        if !supply.has_battery {
            return Value::Null;
        }
        // A look at the battery itself asks the laptop's firmware.
        let wait = if self.open() { secs(5) } else { secs(30) };
        let batteries = self.batteries.after(wait, |known| *known = battery::read());
        battery::together(batteries).map_or(Value::Null, |battery| battery_told(&battery, &supply))
    }
}

fn memory_told(memory: &memory::Memory) -> Value {
    let cached = memory.cached.map(|cached| cached.min(memory.available));
    json!({
        "total": memory.total,
        "free": memory.available - cached.unwrap_or(0),
        "available": memory.available,
        "used": memory.used(),
        // The page's ring adds these up with what is free.
        "apps": memory.used(),
        "cached": cached,
        "shared": null,
        "swapTotal": memory.page_file,
        "swapUsed": memory.page_file_used,
        "compressed": null,
        "compressedSize": null,
        "pressureSome": null,
        "pressureFull": null,
    })
}

fn drive_told(drive: &Drive, work: Option<&Work>, celsius: Option<&f64>) -> Value {
    json!({
        "id": drive.id,
        "read": work.map_or(0.0, |work| work.read),
        "write": work.map_or(0.0, |work| work.write),
        "temp": celsius,
        "latency": work.and_then(|work| work.latency).map(|latency| round(latency, 2)),
        "queue": work.map(|work| round(work.queue, 2)),
        "busy": work.map(|work| round(work.busy, 1)),
    })
}

fn volume_told(volume: &Volume, drive: Option<&Drive>, celsius: Option<&f64>) -> Value {
    let name = drive
        .map(|drive| drive_name(drive.number))
        .unwrap_or_default();
    let device = volume.mount.trim_end_matches('\\');
    json!({
        "mount": volume.mount,
        "device": device,
        "fstype": volume.format,
        "size": volume.size,
        "used": volume.size.saturating_sub(volume.free),
        "avail": volume.free,
        "disk": name,
        "key": if name.is_empty() { device } else { &name },
        "kind": match drive {
            _ if volume.network => "network",
            Some(drive) if drive.external => "external",
            _ if volume.removable => "external",
            _ => "internal",
        },
        "model": drive.map_or("", |drive| &drive.model),
        "rotational": drive.is_some_and(|drive| drive.rotational),
        "removable": volume.removable,
        "temp": celsius,
        "checks": [],
    })
}

fn battery_told(battery: &Battery, supply: &Supply) -> Value {
    let watt_hours = |energy: Option<u32>| round(f64::from(energy.unwrap_or(0)) / 1000.0, 2);
    let percent = battery.percent(supply).unwrap_or(0.0);
    json!({
        "present": true,
        "name": battery.name,
        "percent": percent.round(),
        "status": match battery.state(supply) {
            State::Charging => "Charging",
            State::Discharging => "Discharging",
            State::Full => "Full",
            State::Held => "Not charging",
            State::Unknown => "Unknown",
        },
        "energyNow": watt_hours(battery.energy),
        "energyFull": watt_hours(battery.full),
        "energyDesign": watt_hours(battery.design),
        "power": watt_hours(battery.power),
        "voltage": round(f64::from(battery.voltage.unwrap_or(0)) / 1000.0, 2),
        "timeToEmpty": battery.minutes().filter(|_| battery.discharging).unwrap_or(0),
        "timeToFull": battery.minutes().filter(|_| !battery.discharging).unwrap_or(0),
        "cycles": battery.cycles.unwrap_or(0),
        "health": battery.health().map(|health| round(health, 1)),
        "acOnline": supply.mains.unwrap_or(false),
        "model": battery.name,
        "technology": battery.chemistry,
        "peripherals": [],
    })
}

/// Programs of one name are one row, as people think of them.
struct Row<'a> {
    name: &'a str,
    biggest: &'a Process,
    count: usize,
    cpu: f64,
    memory: u64,
    reads: f64,
    writes: f64,
}

fn told_by_name(programs: &[Process], all: bool) -> Value {
    let mut rows: BTreeMap<&str, Row> = BTreeMap::new();
    for one in programs {
        let row = rows.entry(&one.name).or_insert(Row {
            name: &one.name,
            biggest: one,
            count: 0,
            cpu: 0.0,
            memory: 0,
            reads: 0.0,
            writes: 0.0,
        });
        row.count += 1;
        row.cpu += one.cpu;
        row.memory += one.memory;
        row.reads += one.reads;
        row.writes += one.writes;
        if one.memory > row.biggest.memory {
            row.biggest = one;
        }
    }
    let told = |row: &&Row| {
        json!({
            "name": row.name, "pid": row.biggest.id, "count": row.count,
            "cpu": round(row.cpu, 1), "mem": row.memory,
            "read": row.reads.round(), "write": row.writes.round(),
        })
    };
    let mut list: Vec<&Row> = rows.values().collect();
    list.sort_by_key(|row| std::cmp::Reverse(row.memory));
    let memory: Vec<Value> = list.iter().take(BUSIEST).map(told).collect();
    list.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
    let busy = list.iter().take(BUSIEST).take_while(|row| row.cpu > 0.0);
    let busy: Vec<Value> = busy.map(told).collect();
    let moved = |row: &Row| row.reads + row.writes;
    let mut movers = list.clone();
    movers.sort_by(|a, b| moved(b).total_cmp(&moved(a)));
    let movers = movers
        .iter()
        .take(BUSIEST)
        .take_while(|row| moved(row) > 0.0);
    let mut answer = json!({
        "cpu": busy,
        "mem": memory,
        "io": movers.map(told).collect::<Vec<_>>(),
        "total": list.len(),
    });
    if all {
        answer["all"] = list.iter().take(ALL).map(told).collect();
    }
    answer
}

fn card_users(
    users: &HashMap<(String, u32), gpu::Use>,
    place: &str,
    names: &HashMap<u32, &str>,
) -> Value {
    let mut rows: BTreeMap<&str, (u32, usize, gpu::Use)> = BTreeMap::new();
    for ((card, process), used) in users {
        let Some(name) = names.get(process).filter(|_| card == place) else {
            continue;
        };
        let row = rows
            .entry(name)
            .or_insert((*process, 0, gpu::Use::default()));
        row.1 += 1;
        row.2.busy = (row.2.busy + used.busy).min(100.0);
        row.2.memory += used.memory;
    }
    let mut rows: Vec<_> = rows.into_iter().collect();
    rows.retain(|(_, (_, _, used))| used.busy >= 0.05 || used.memory > 0.0);
    rows.sort_by(|(_, (_, _, a)), (_, (_, _, b))| {
        b.busy
            .total_cmp(&a.busy)
            .then(b.memory.total_cmp(&a.memory))
    });
    let told = rows.iter().take(ALL).map(|(name, (process, count, used))| {
        json!({ "name": name, "pid": process, "count": count, "util": round(used.busy, 1), "mem": used.memory })
    });
    told.collect()
}

/// `omastats-sampler [--interval <seconds>]`
pub fn run(args: &[String]) -> Result<i32, String> {
    let given = args.iter().skip_while(|arg| *arg != "--interval").nth(1);
    let interval = given
        .and_then(|given| given.parse().ok())
        .and_then(interval)
        .unwrap_or(1.0);
    serve(
        std::io::BufReader::new(std::io::stdin()),
        std::io::stdout().lock(),
        interval,
    );
    Ok(0)
}

/// Until it is told to quit, or nobody reads what it says. The end of the orders is no order.
fn serve(input: impl BufRead + Send + 'static, mut out: impl Write, mut interval: f64) {
    let (tell, orders) = channel();
    std::thread::spawn(move || {
        for line in input.lines().map_while(Result::ok) {
            if let Some(order) = order(&line)
                && tell.send(order).is_err()
            {
                return;
            }
        }
        // Keeps the other end waiting for its time and not for us.
        std::mem::forget(tell);
    });

    let mut sampler = Sampler::new();
    let mut wait = Duration::from_secs_f64(interval.min(1.0));
    loop {
        // An order counts at once, and so do those right behind it.
        let mut order = orders.recv_timeout(wait);
        while let Ok(given) = order {
            if sampler.take(given, &mut interval) {
                return;
            }
            order = orders.recv_timeout(Duration::from_millis(5));
        }
        let begun = Instant::now();
        let line = sampler.line(interval);
        if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
            return;
        }
        wait = Duration::from_secs_f64(interval)
            .saturating_sub(begun.elapsed())
            .max(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_on_after_the_last_order_until_nobody_listens() {
        /// What the plugin sees, until it goes away behind the second line.
        struct Reader(std::sync::Arc<std::sync::Mutex<Vec<Value>>>);
        impl Write for Reader {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                Ok(bytes.len())
            }
            fn write_fmt(&mut self, line: std::fmt::Arguments) -> std::io::Result<()> {
                let mut seen = self.0.lock().unwrap();
                seen.push(serde_json::from_str(&line.to_string()).unwrap());
                if seen.len() < 2 {
                    Ok(())
                } else {
                    Err(std::io::ErrorKind::BrokenPipe.into())
                }
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let seen = std::sync::Arc::default();
        // `pubip` and what nobody knows change nothing.
        let orders = std::io::Cursor::new("interval 0.1\npubip\nwhat\ndetail 2\nfocus cpu\n");
        serve(orders, Reader(std::sync::Arc::clone(&seen)), 30.0);
        let seen = seen.lock().unwrap();
        let [first, second] = &seen[..] else { panic!() };
        assert_eq!((&first["seq"], &second["seq"]), (&json!(0), &json!(1)));
        assert_eq!(second["net"]["publicIp"], "");
        // This test is a program that runs, and it was busy.
        let this = std::env::current_exe().unwrap();
        let this = this.file_stem().unwrap().to_str().unwrap();
        let all = second["procs"]["all"].as_array().unwrap();
        let own = all.iter().find(|one| one["name"] == this).unwrap();
        assert!(own["mem"].as_u64().unwrap() > 0);
        assert!(second["procs"]["cpu"].as_array().unwrap().len() <= BUSIEST);
    }

    /// The plugin takes null for 0, and says "CPU 0°".
    #[test]
    fn a_temperature_that_nobody_knows_is_left_out() {
        let mut sampler = Sampler::new();
        sampler.warmth.value = Warmth::default();
        let cards = sampler.gpu.read();
        let mut told = sampler.cards_told(&cards, None);
        told.push(sampler.processor());
        for one in told {
            assert_eq!(one.get("temp"), None, "{one}");
        }
    }

    /// The plugin's page of the disks says "No disk activity" when nobody is in this list.
    #[test]
    fn who_writes_is_told() {
        let file = std::env::temp_dir().join(format!("winmakase-writes-{}", std::process::id()));
        let mut programs = Processes::default();
        programs.read(1);
        let since = std::time::Instant::now();
        std::fs::write(&file, vec![7; 32 << 20]).unwrap();
        std::fs::remove_file(&file).unwrap();
        let told = told_by_name(&programs.read(1), false);
        let took = since.elapsed().as_secs_f64();
        let this = std::env::current_exe().unwrap();
        let this = this.file_stem().unwrap().to_str().unwrap();
        let all = told["io"].as_array().unwrap();
        let own = all.iter().find(|one| one["name"] == this);
        let written = own.expect("it wrote 32 MB")["write"].as_f64().unwrap() * took;
        assert!(
            written > f64::from(32 << 20) * 0.9,
            "{written} bytes in {took} s"
        );
    }

    /// Not a test: what the one below starts.
    #[test]
    #[ignore = "only for the test that starts it"]
    fn says_two_lines() {
        let mut sampler = Sampler::new();
        for _ in 0..2 {
            eprintln!("{}", sampler.line(1.0));
        }
    }

    #[test]
    fn it_needs_nothing_from_its_environment() {
        let told = winmakase_start::quiet(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "--nocapture"])
            .arg("omastats::tests::says_two_lines")
            .env_clear()
            .output()
            .unwrap();
        let said = String::from_utf8(told.stderr).unwrap();
        assert!(told.status.success(), "{said}");
        let lines = said
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok());
        assert_eq!(lines.count(), 2, "{said}");
    }

    /// `cargo test -p winmakase-stats --lib -- --ignored --nocapture`
    #[test]
    #[ignore = "looks at the PC it runs on, for half a minute"]
    fn what_it_says_and_costs() {
        use windows_sys::Win32::System::ProcessStatus::{
            K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        use windows_sys::Win32::System::WindowsProgramming::QueryProcessCycleTime;

        // The times of a process come in steps of 16 ms. Its cycles don't, and they are
        // counted at the processor's base speed.
        let base = f64::from(cpu::about().base_mhz) * 1000.0;
        let spent = || {
            let mut cycles = 0;
            // SAFETY: the out-pointer is valid.
            unsafe { QueryProcessCycleTime(GetCurrentProcess(), &mut cycles) };
            cycles as f64 / base
        };
        let held = || {
            let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
            let length = size_of_val(&memory) as u32;
            // SAFETY: the struct is as long as Windows is told.
            unsafe {
                K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut memory).cast(), length)
            };
            memory.PrivateUsage / 1024
        };
        let part = |what: &str, run: &mut dyn FnMut()| {
            let begun = spent();
            run();
            println!("  {what}: {:.2} ms", spent() - begun);
        };
        part("opens the counters", &mut || drop(Hardware::open()));
        let begun = spent();
        let mut sampler = Sampler::new();
        println!("to begin: {:.1} ms, {} KB", spent() - begun, held());
        part("processor", &mut || drop(sampler.cpu.read()));
        part("network", &mut || drop(sampler.network.read()));
        part("cards", &mut || drop(sampler.gpu.read()));
        part("drives", &mut || drop(sampler.disks.read()));
        part("memory", &mut || assert!(memory::read().is_some()));
        part("counters", &mut || {
            sampler.hardware.iter_mut().for_each(Hardware::look)
        });
        part("drives' warmth", &mut || drop(sampler.disks.temperatures()));
        part("cards' warmth", &mut || drop(sampler.gpu.warmth()));
        part("processes", &mut || drop(sampler.processes.read(32)));
        for (detail, page) in [
            (0, "none"),
            (1, "cpu"),
            (1, "network"),
            (2, "gpu"),
            (0, "none"),
        ] {
            sampler.take(Order::Detail(detail), &mut 1.0);
            sampler.take(Order::Focus(page.into()), &mut 1.0);
            let first = Instant::now();
            let mut line = sampler.line(1.0);
            let first = first.elapsed();
            std::thread::sleep(Duration::from_secs(1));
            let begun = spent();
            let mut busy = 0.0;
            for _ in 0..6 {
                line = sampler.line(1.0);
                busy += serde_json::from_str::<Value>(&line).unwrap()["cpu"]["total"]
                    .as_f64()
                    .unwrap()
                    / 6.0;
                std::thread::sleep(Duration::from_secs(1));
            }
            println!(
                "detail {detail}, {page}: first line after {first:.0?}, then {:.1} ms of processor a line, {} KB held, {} characters, processor {busy:.1}",
                (spent() - begun) / 6.0,
                held(),
                line.len()
            );
            if std::env::var_os("WHOLE").is_some() {
                println!("{:#}", serde_json::from_str::<Value>(&line).unwrap());
            }
        }
    }
}
