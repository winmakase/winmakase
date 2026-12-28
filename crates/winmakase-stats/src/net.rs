//! The network interfaces, and what goes through them.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
    GetAdaptersAddresses, GetBestInterfaceEx, GetIfEntry2, GetIfTable2, IP_ADAPTER_ADDRESSES_LH,
    IP_ADAPTER_UNICAST_ADDRESS_LH, MIB_IF_ROW2, MIB_IF_TABLE2,
};
use windows_sys::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, IpSuffixOriginRandom, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6,
};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Interface {
    pub index: u32,
    pub name: String,
    pub up: bool,
    /// The way out to the internet.
    pub default: bool,
    pub wireless: bool,
    /// Bits a second.
    pub speed: u64,
    pub received: u64,
    pub sent: u64,
    /// Bytes a second since the last look.
    pub receiving: f64,
    pub sending: f64,
}

/// The list of all interfaces takes 3 ms, as every filter in front of a card has a place in
/// it. One interface takes a hundredth of that.
const LIST_AGAIN: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct Network {
    known: Vec<Interface>,
    listed: Option<Instant>,
    before: HashMap<u32, (u64, u64)>,
    at: Option<Instant>,
}

/// The interface that a packet out to the internet would take. Nothing is sent.
fn way_out() -> Option<u32> {
    // SAFETY: plain numbers.
    let mut to: SOCKADDR_IN = unsafe { std::mem::zeroed() };
    to.sin_family = AF_INET;
    // Set aside for examples (RFC 5737), so only the default route leads there.
    to.sin_addr.S_un.S_addr = u32::from_ne_bytes([192, 0, 2, 1]);
    let mut index = 0;
    // SAFETY: the address is a whole one of its family.
    let status =
        unsafe { GetBestInterfaceEx(std::ptr::from_ref(&to).cast::<SOCKADDR>(), &mut index) };
    (status == 0).then_some(index)
}

const LOOPBACK: u32 = 24;
const WIFI: u32 = 71;

fn interface(row: &MIB_IF_ROW2, way_out: Option<u32>) -> Option<Interface> {
    let default = way_out == Some(row.InterfaceIndex);
    // The first bit is a real card. The rest are filters in front of one, and tunnels, of
    // which only the way out counts.
    let real = row.InterfaceAndOperStatusFlags._bitfield & 1 == 1;
    if row.Type == LOOPBACK || !(real || default) {
        return None;
    }
    Some(Interface {
        index: row.InterfaceIndex,
        name: crate::text(&row.Alias),
        up: row.OperStatus == 1,
        default,
        wireless: row.Type == WIFI,
        // One that isn't connected says that it has no end.
        speed: if row.ReceiveLinkSpeed == u64::MAX {
            0
        } else {
            row.ReceiveLinkSpeed
        },
        received: row.InOctets,
        sent: row.OutOctets,
        ..Interface::default()
    })
}

fn list(way_out: Option<u32>) -> Vec<Interface> {
    let mut table: *mut MIB_IF_TABLE2 = null_mut();
    // SAFETY: Windows makes the table, and it is given back below.
    if unsafe { GetIfTable2(&mut table) } != 0 {
        return Vec::new();
    }
    // SAFETY: the table has this many rows, the first of them in the struct itself.
    unsafe {
        let first = (&raw const (*table).Table).cast();
        let rows = std::slice::from_raw_parts(first, (*table).NumEntries as usize);
        let found = rows
            .iter()
            .filter_map(|row| interface(row, way_out))
            .collect();
        FreeMibTable(table.cast());
        found
    }
}

fn entry(index: u32, way_out: Option<u32>) -> Option<Interface> {
    let mut row = MIB_IF_ROW2 {
        InterfaceIndex: index,
        ..MIB_IF_ROW2::default()
    };
    // SAFETY: the row is whole, and says itself which one is asked for.
    (unsafe { GetIfEntry2(&mut row) } == 0).then(|| interface(&row, way_out))?
}

/// By interface: those of version 4, and those of version 6.
pub type Addresses = HashMap<u32, (Vec<String>, Vec<String>)>;

/// The addresses of each interface, version 4 first, without those only for the local wire
/// and those that change every day.
pub fn addresses() -> Addresses {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut buffer = vec![0_u64; 4096];
    let mut found: Addresses = HashMap::new();
    for _ in 0..3 {
        let mut length = size_of_val(&buffer[..]) as u32;
        let first = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: the buffer is as long as Windows is told, and aligned.
        match unsafe { GetAdaptersAddresses(0, flags, null(), first, &mut length) } {
            0 => {}
            ERROR_BUFFER_OVERFLOW => {
                buffer.resize((length as usize).div_ceil(8) + 512, 0);
                continue;
            }
            _ => return found,
        }
        // SAFETY: Windows links the records inside the buffer, and the last has no next.
        unsafe {
            let mut adapter = first.cast_const();
            while let Some(one) = adapter.as_ref() {
                let index = one.Anonymous1.Anonymous.IfIndex.max(one.Ipv6IfIndex);
                let (four, six) = found.entry(index).or_default();
                let mut address = one.FirstUnicastAddress.cast_const();
                while let Some(each) = address.as_ref() {
                    match written(each) {
                        Some(IpAddr::V4(address)) => four.push(address.to_string()),
                        Some(IpAddr::V6(address)) => six.push(address.to_string()),
                        None => {}
                    }
                    address = each.Next;
                }
                adapter = one.Next;
            }
        }
        break;
    }
    found
}

/// # Safety
/// The record has to be one that Windows filled.
unsafe fn written(record: &IP_ADAPTER_UNICAST_ADDRESS_LH) -> Option<IpAddr> {
    let socket = record.Address.lpSockaddr;
    // SAFETY: an address begins with its family, which says how it goes on.
    unsafe {
        match (*socket).sa_family {
            AF_INET => {
                let address = (*socket.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr;
                let address = Ipv4Addr::from(address.to_ne_bytes());
                (!address.is_link_local()).then_some(address.into())
            }
            AF_INET6 => {
                let address = (*socket.cast::<SOCKADDR_IN6>()).sin6_addr.u.Byte;
                let address = Ipv6Addr::from(address);
                let passing = record.SuffixOrigin == IpSuffixOriginRandom;
                (!address.is_unicast_link_local() && !passing).then_some(address.into())
            }
            _ => None,
        }
    }
}

impl Network {
    pub fn read(&mut self) -> Vec<Interface> {
        let now = Instant::now();
        let way_out = way_out();
        let listed = self
            .listed
            .is_some_and(|at| now.duration_since(at) < LIST_AGAIN);
        let known = |index| self.known.iter().any(|one| one.index == index && one.up);
        let entries = || {
            let known = self.known.iter();
            // Nothing goes through one that is down.
            let again = known.map(|one| {
                if one.up {
                    entry(one.index, way_out)
                } else {
                    Some(one.clone())
                }
            });
            again.collect()
        };
        let still = listed && way_out.is_none_or(known);
        let mut found = match still.then(entries).flatten() {
            Some(found) => found,
            // Time for it, or a card came or went.
            None => {
                self.listed = Some(now);
                self.known = list(way_out);
                self.known.clone()
            }
        };
        let seconds = self
            .at
            .replace(now)
            .map(|at| now.duration_since(at).as_secs_f64());
        for one in &mut found {
            let before = self.before.insert(one.index, (one.received, one.sent));
            if let (Some((received, sent)), Some(seconds @ 0.001..)) = (before, seconds) {
                one.receiving = one.received.saturating_sub(received) as f64 / seconds;
                one.sending = one.sent.saturating_sub(sent) as f64 / seconds;
            }
        }
        found.sort_by(|a, b| (!a.default, !a.up, &a.name).cmp(&(!b.default, !b.up, &b.name)));
        found
    }
}
