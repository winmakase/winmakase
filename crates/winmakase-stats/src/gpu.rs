//! The graphics cards, by the calls the Task Manager uses.
//!
//! They ask Windows and not the card's driver, so a card that sleeps in a laptop goes on
//! sleeping. Only temperature and fan come from the driver.

use std::collections::HashMap;
use std::time::Instant;

use windows_sys::Wdk::Graphics::Direct3D::{
    D3DKMT_ADAPTER_PERFDATA, D3DKMT_ADAPTERADDRESS, D3DKMT_ADAPTERINFO, D3DKMT_ADAPTERREGISTRYINFO,
    D3DKMT_ADAPTERTYPE, D3DKMT_CLOSEADAPTER, D3DKMT_ENUMADAPTERS2, D3DKMT_OPENADAPTERFROMLUID,
    D3DKMT_QUERY_DEVICE_IDS, D3DKMT_QUERYADAPTERINFO, D3DKMT_QUERYSTATISTICS,
    D3DKMT_QUERYSTATISTICS_ADAPTER, D3DKMT_QUERYSTATISTICS_NODE, D3DKMT_QUERYSTATISTICS_SEGMENT,
    D3DKMT_QUERYSTATISTICS_TYPE, D3DKMT_SEGMENTSIZEINFO, D3DKMTCloseAdapter, D3DKMTEnumAdapters2,
    D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo, D3DKMTQueryStatistics,
    KMTQAITYPE_ADAPTERADDRESS, KMTQAITYPE_ADAPTERPERFDATA, KMTQAITYPE_ADAPTERREGISTRYINFO,
    KMTQAITYPE_ADAPTERTYPE, KMTQAITYPE_GETSEGMENTSIZE, KMTQAITYPE_PHYSICALADAPTERDEVICEIDS,
};
use windows_sys::Win32::Devices::Display::GUID_DEVINTERFACE_DISPLAY_ADAPTER;
use windows_sys::Win32::Foundation::LUID;

use crate::counters::Counters;
use crate::device;

/// Windows' number for a card, until it restarts.
type Id = (i32, u32);

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Card {
    luid: Id,
    /// Its place on the PCI bus, as Linux writes it.
    pub place: String,
    pub name: String,
    pub vendor: &'static str,
    pub integrated: bool,
    /// Windows' handle on it as a device.
    device: Option<u32>,
    engines: u32,
    segments: u32,
    pub memory: u64,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Reading {
    pub card: Card,
    /// Percent of the time that its busiest engine worked, as the Task Manager says it.
    pub busy: Option<f64>,
    pub memory_used: Option<u64>,
    pub mhz: Option<f64>,
    pub max_mhz: Option<f64>,
    /// Switched off, as the second card of a laptop is most of the time.
    pub asleep: bool,
}

/// What only the card's driver knows.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Warmth {
    pub celsius: Option<f64>,
    pub fan_rpm: Option<u32>,
}

#[derive(Default)]
pub struct Gpu {
    cards: Vec<Card>,
    before: HashMap<(Id, u32), i64>,
    at: Option<Instant>,
}

fn luid((high, low): Id) -> LUID {
    LUID {
        LowPart: low,
        HighPart: high,
    }
}

/// Asks the driver's side of a card one thing.
fn ask<A>(adapter: u32, what: i32, answer: &mut A) -> bool {
    let mut question = D3DKMT_QUERYADAPTERINFO {
        hAdapter: adapter,
        Type: what,
        pPrivateDriverData: std::ptr::from_mut(answer).cast(),
        PrivateDriverDataSize: size_of::<A>() as u32,
    };
    // SAFETY: the answer is plain data, as long as Windows is told.
    unsafe { D3DKMTQueryAdapterInfo(&mut question) == 0 }
}

fn statistics(
    card: Id,
    what: D3DKMT_QUERYSTATISTICS_TYPE,
    part: u32,
) -> Option<Box<D3DKMT_QUERYSTATISTICS>> {
    let mut question = Box::<D3DKMT_QUERYSTATISTICS>::default();
    question.Type = what;
    question.AdapterLuid = luid(card);
    // Engine and segment are asked for by a number in the same place.
    question.Anonymous.QueryNode.NodeId = part;
    // SAFETY: the struct is whole, and says itself what is asked.
    (unsafe { D3DKMTQueryStatistics(&*question) } == 0).then_some(question)
}

fn close(adapter: u32) {
    // SAFETY: opened by us, and closed once.
    unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: adapter }) };
}

fn about(found: &D3DKMT_ADAPTERINFO) -> Option<Card> {
    let card = (found.AdapterLuid.HighPart, found.AdapterLuid.LowPart);
    let mut kind = D3DKMT_ADAPTERTYPE::default();
    ask(found.hAdapter, KMTQAITYPE_ADAPTERTYPE, &mut kind);
    // SAFETY: both views of it are the same number.
    let kind = unsafe { kind.Anonymous.Value };
    // d3dkmthk.h: RenderSupported, SoftwareDevice, HybridDiscrete, HybridIntegrated.
    let is = |bit: u32| kind >> bit & 1 == 1;
    if !is(0) || is(2) {
        return None;
    }
    let mut names = D3DKMT_ADAPTERREGISTRYINFO::default();
    ask(found.hAdapter, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut names);
    let mut place = D3DKMT_ADAPTERADDRESS::default();
    let placed = ask(found.hAdapter, KMTQAITYPE_ADAPTERADDRESS, &mut place);
    let mut sizes = D3DKMT_SEGMENTSIZEINFO::default();
    ask(found.hAdapter, KMTQAITYPE_GETSEGMENTSIZE, &mut sizes);
    let mut ids = D3DKMT_QUERY_DEVICE_IDS::default();
    ask(
        found.hAdapter,
        KMTQAITYPE_PHYSICALADAPTERDEVICEIDS,
        &mut ids,
    );
    let vendor = match ids.DeviceIds.VendorID {
        0x10DE => "nvidia",
        0x1002 | 0x1022 => "amd",
        0x8086 => "intel",
        _ => "",
    };
    let counted = statistics(card, D3DKMT_QUERYSTATISTICS_ADAPTER, 0)?;
    // SAFETY: this is the answer to what was asked.
    let counted = unsafe { counted.QueryResult.AdapterInformation };
    Some(Card {
        luid: card,
        place: if placed {
            format!(
                "0000:{:02x}:{:02x}.{:x}",
                place.BusNumber, place.DeviceNumber, place.FunctionNumber
            )
        } else {
            format!("{:08x}{:08x}", card.0, card.1)
        },
        name: crate::text(&names.AdapterString),
        vendor,
        // One inside the processor has next to no memory of its own.
        integrated: is(5) || (!is(4) && sizes.DedicatedVideoMemorySize <= 512 << 20),
        device: placed
            .then(|| {
                let (bus, device, function) =
                    (place.BusNumber, place.DeviceNumber, place.FunctionNumber);
                device::on_the_bus(&GUID_DEVINTERFACE_DISPLAY_ADAPTER, bus, device, function)
            })
            .flatten(),
        engines: counted.NodeCount.min(64),
        segments: counted.NbSegments.min(64),
        memory: sizes.DedicatedVideoMemorySize,
    })
}

fn warmth(card: Id) -> Warmth {
    let mut open = D3DKMT_OPENADAPTERFROMLUID {
        AdapterLuid: luid(card),
        hAdapter: 0,
    };
    // SAFETY: the struct is whole.
    if unsafe { D3DKMTOpenAdapterFromLuid(&mut open) } != 0 {
        return Warmth::default();
    }
    let mut told = D3DKMT_ADAPTER_PERFDATA::default();
    let known = ask(open.hAdapter, KMTQAITYPE_ADAPTERPERFDATA, &mut told);
    close(open.hAdapter);
    // Tenths of a degree. 0 from a driver that doesn't say.
    let celsius = f64::from(told.Temperature) / 10.0;
    Warmth {
        celsius: (known && celsius > 0.0 && celsius < 150.0).then_some(celsius),
        fan_rpm: (known && told.FanRPM > 0).then_some(told.FanRPM),
    }
}

impl Card {
    fn asleep(&self) -> bool {
        self.device.is_some_and(device::asleep)
    }
}

impl Gpu {
    /// Looks which cards there are.
    pub fn find(&mut self) {
        let mut adapters = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut list = D3DKMT_ENUMADAPTERS2 {
            NumAdapters: 16,
            pAdapters: adapters.as_mut_ptr(),
        };
        // SAFETY: the array has as many as Windows is told.
        if unsafe { D3DKMTEnumAdapters2(&mut list) } != 0 {
            return;
        }
        let adapters = &adapters[..list.NumAdapters as usize];
        self.cards = adapters.iter().filter_map(about).collect();
        adapters.iter().for_each(|adapter| close(adapter.hAdapter));
    }

    /// Temperature and fan, by the card's place. A card that sleeps isn't asked.
    pub fn warmth(&self) -> HashMap<String, Warmth> {
        let awake = self.cards.iter().filter(|card| !card.asleep());
        awake
            .map(|card| (card.place.clone(), warmth(card.luid)))
            .collect()
    }

    pub fn read(&mut self) -> Vec<Reading> {
        let now = Instant::now();
        let ticks = self
            .at
            .replace(now)
            .map(|at| now.duration_since(at).as_secs_f64() * 1e7);
        let cards = self.cards.clone();
        cards
            .into_iter()
            .map(|card| self.one(card, ticks))
            .collect()
    }

    fn one(&mut self, card: Card, ticks: Option<f64>) -> Reading {
        let mut reading = Reading {
            asleep: card.asleep(),
            ..Reading::default()
        };
        for engine in 0..card.engines {
            let Some(told) = statistics(card.luid, D3DKMT_QUERYSTATISTICS_NODE, engine) else {
                continue;
            };
            // SAFETY: this is the answer to what was asked.
            let told = unsafe { told.QueryResult.NodeInformation };
            let ran = told.GlobalInformation.RunningTime;
            let before = self.before.insert((card.luid, engine), ran);
            if let (Some(before), Some(ticks @ 1.0..)) = (before, ticks) {
                let busy = ((ran - before) as f64 / ticks * 100.0).clamp(0.0, 100.0);
                reading.busy = Some(reading.busy.unwrap_or(0.0).max(busy));
            }
            // The first engine is the one that draws.
            if engine == 0 {
                let mhz = |hertz: u64| (hertz > 0).then_some(hertz as f64 / 1e6);
                reading.mhz = mhz(told.NodePerfData.Frequency);
                reading.max_mhz = mhz(told.NodePerfData.MaxFrequency);
            }
        }
        if !card.integrated {
            let segments = (0..card.segments).filter_map(|segment| {
                statistics(card.luid, D3DKMT_QUERYSTATISTICS_SEGMENT, segment)
            });
            // SAFETY: this is the answer to what was asked.
            let segments = segments.map(|told| unsafe { told.QueryResult.SegmentInformation });
            let own = segments.filter(|segment| segment.Aperture == 0);
            reading.memory_used = Some(own.map(|segment| segment.BytesResident).sum());
        }
        reading.card = card;
        reading
    }
}

/// What each process does on which card. It costs more than all the rest, so it is only
/// for a page that shows it.
pub struct Users(Counters);

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Use {
    pub busy: f64,
    pub memory: f64,
}

impl Users {
    pub fn open() -> Option<Self> {
        Counters::open(&[
            r"\GPU Engine(*)\Utilization Percentage",
            // Not "Dedicated Usage", which counts what is shared once for each that shares
            // it: 17.9 GB for one program on a card with 16.
            r"\GPU Process Memory(*)\Local Usage",
        ])
        .ok()
        .map(Self)
    }

    /// By the card's place and the process id.
    pub fn read(&mut self, cards: &[Reading]) -> HashMap<(String, u32), Use> {
        let mut found: HashMap<(String, u32), Use> = HashMap::new();
        self.0.look();
        let place = |card: Id| {
            let known = cards.iter().find(|known| known.card.luid == card);
            known.map(|known| known.card.place.clone())
        };
        // The first look has nothing to compare with.
        for (name, busy) in self.0.values(0) {
            if let Some((process, card)) = whose(&name)
                && let Some(place) = place(card)
            {
                let entry = found.entry((place, process)).or_default();
                entry.busy = entry.busy.max(busy.clamp(0.0, 100.0));
            }
        }
        for (name, bytes) in self.0.values(1) {
            if let Some((process, card)) = whose(&name)
                && let Some(place) = place(card)
            {
                found.entry((place, process)).or_default().memory += bytes;
            }
        }
        found
    }
}

/// `pid_1234_luid_0x00000000_0x0000D1F2_phys_0_eng_3_engtype_VideoDecode`
fn whose(name: &str) -> Option<(u32, Id)> {
    let mut parts = name.split('_');
    let process = parts
        .by_ref()
        .skip_while(|part| *part != "pid")
        .nth(1)?
        .parse()
        .ok()?;
    let mut number = || u32::from_str_radix(parts.next()?.strip_prefix("0x")?, 16).ok();
    // "luid" comes in between.
    number();
    Some((process, (number()? as i32, number()?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_counters_name_says_whose_it_is() {
        // As Windows 11 26100 writes them.
        let engine = "pid_13004_luid_0x00000000_0x0001549E_phys_0_eng_7_engtype_VideoDecode";
        assert_eq!(whose(engine), Some((13004, (0, 0x1549E))));
        assert_eq!(
            whose("pid_4_luid_0x00000001_0x0001549E_phys_0"),
            Some((4, (1, 0x1549E)))
        );
        assert_eq!(whose("_Total"), None);
    }
}
