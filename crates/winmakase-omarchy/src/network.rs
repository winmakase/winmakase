//! The network, from Windows' own tables, the way Omarchy's network panel reads it.
//!
//! Omarchy describes the connection the internet is reached through, which it
//! finds by asking for the route to 1.1.1.1. So does this.

use std::ffi::c_void;
use std::fmt::Write as _;
use std::io::{self, Read as _};
use std::net::Ipv4Addr;
use std::os::windows::process::CommandExt as _;
use std::process::Stdio;
use std::ptr::{null, null_mut};
use std::time::Instant;
use std::{env, thread};

use windows::Networking::Connectivity::NetworkInformation;
use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    DNS_INTERFACE_SETTINGS, DNS_INTERFACE_SETTINGS_VERSION1, DNS_SETTING_IPV6,
    FreeInterfaceDnsSettings, GetBestRoute2, GetIfEntry2, GetInterfaceDnsSettings,
    GetNetworkConnectivityHintForInterface, GetUnicastIpAddressEntry, ICMP_ECHO_REPLY,
    IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211, IP_SUCCESS, IcmpCloseHandle, IcmpCreateFile,
    IcmpSendEcho, MIB_IF_ROW2, MIB_IPFORWARD_ROW2, MIB_UNICASTIPADDRESS_ROW,
};
use windows_sys::Win32::NetworkManagement::WiFi::{
    WlanCloseHandle, WlanFreeMemory, WlanOpenHandle, WlanQueryInterface,
};
use windows_sys::Win32::Networking::WinSock::{
    AF_INET, NL_NETWORK_CONNECTIVITY_HINT, NetworkConnectivityLevelHintConstrainedInternetAccess,
    SOCKADDR_INET,
};
use windows_sys::core::GUID;

use crate::{Outcome, launch, notify, out, terminal};

const INTERNET: Ipv4Addr = Ipv4Addr::new(1, 1, 1, 1);

fn socket_address(ip: Ipv4Addr) -> SOCKADDR_INET {
    let mut address = SOCKADDR_INET::default();
    address.Ipv4.sin_family = AF_INET;
    address.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
    address
}

fn ip_of(address: &SOCKADDR_INET) -> Ipv4Addr {
    // SAFETY: only used on answers to questions about IPv4, and any bits are an address.
    Ipv4Addr::from(unsafe { address.Ipv4.sin_addr.S_un.S_addr }.to_ne_bytes())
}

/// The connection the internet is reached through.
struct Link {
    row: MIB_IF_ROW2,
    ip: Ipv4Addr,
    gateway: Option<Ipv4Addr>,
}

impl Link {
    /// `None` when no route leads there, which is what Omarchy calls disconnected.
    fn find() -> Option<Self> {
        let mut route = MIB_IPFORWARD_ROW2::default();
        let mut source = SOCKADDR_INET::default();
        let mut row = MIB_IF_ROW2::default();
        let to = socket_address(INTERNET);
        // SAFETY: every pointer is to a live value of the right type, or null where that is allowed.
        unsafe {
            if GetBestRoute2(null(), 0, null(), &to, 0, &mut route, &mut source) != 0 {
                return None;
            }
            row.InterfaceIndex = route.InterfaceIndex;
            if GetIfEntry2(&mut row) != 0 {
                return None;
            }
        }
        Some(Self {
            row,
            ip: ip_of(&source),
            gateway: Some(ip_of(&route.NextHop)).filter(|ip| !ip.is_unspecified()),
        })
    }

    fn name(&self) -> String {
        let end = self.row.Alias.iter().position(|unit| *unit == 0);
        String::from_utf16_lossy(&self.row.Alias[..end.unwrap_or(self.row.Alias.len())])
    }

    fn is_wifi(&self) -> bool {
        self.row.Type == IF_TYPE_IEEE80211
    }

    fn prefix(&self) -> Option<u8> {
        let mut row = MIB_UNICASTIPADDRESS_ROW {
            Address: socket_address(self.ip),
            InterfaceIndex: self.row.InterfaceIndex,
            ..Default::default()
        };
        // SAFETY: the row is live and names an address and its interface, as asked for.
        (unsafe { GetUnicastIpAddressEntry(&mut row) } == 0).then_some(row.OnLinkPrefixLength)
    }

    /// Megabits a second. Only for a real cable: a tunnel makes its number up.
    fn speed(&self) -> Option<u64> {
        let speed = self.row.TransmitLinkSpeed;
        (self.row.Type == IF_TYPE_ETHERNET_CSMACD && speed != u64::MAX).then_some(speed / 1_000_000)
    }

    /// The DNS servers somebody chose, instead of those the network names.
    fn chosen_dns(&self) -> String {
        [0, DNS_SETTING_IPV6]
            .map(|family| {
                let mut settings = DNS_INTERFACE_SETTINGS {
                    Version: DNS_INTERFACE_SETTINGS_VERSION1,
                    Flags: family.into(),
                    ..Default::default()
                };
                // SAFETY: the settings say which version they are, and Windows takes back
                // the texts it put into them.
                unsafe {
                    if GetInterfaceDnsSettings(self.row.InterfaceGuid, &mut settings) != 0 {
                        return String::new();
                    }
                    let [one, other] =
                        [settings.NameServer, settings.ProfileNameServer].map(|text| {
                            if text.is_null() {
                                return String::new();
                            }
                            let end = (0..).take_while(|at| *text.add(*at) != 0).count();
                            String::from_utf16_lossy(std::slice::from_raw_parts(text, end))
                        });
                    FreeInterfaceDnsSettings(&mut settings);
                    format!("{one} {other} ")
                }
            })
            .concat()
    }

    /// A network that wants a sign-in page visited first.
    fn behind_portal(&self) -> bool {
        let mut hint = NL_NETWORK_CONNECTIVITY_HINT::default();
        // SAFETY: the hint is a live value of the right type.
        let asked =
            unsafe { GetNetworkConnectivityHintForInterface(self.row.InterfaceIndex, &mut hint) };
        asked == 0
            && hint.ConnectivityLevel == NetworkConnectivityLevelHintConstrainedInternetAccess
    }
}

/// What Windows says about Wi-Fi without asking the user for their location.
///
/// The usual question, for the current connection, can put a permission prompt on
/// the screen, and the panel asks every second and a half.
#[derive(Default)]
struct Wifi {
    name: Option<String>,
    dbm: Option<i32>,
    quality: Option<u32>,
    mhz: Option<u32>,
}

/// From wlanapi.h in the Windows 11 SDK. The bindings do not have these yet.
const REALTIME_CONNECTION_QUALITY: i32 = 19;

#[repr(C)]
#[derive(Clone, Copy)]
struct RealtimeQuality {
    phy: i32,
    quality: u32,
    receive_rate: u32,
    send_rate: u32,
    several_links: i32,
    links: u32,
    first: LinkQuality,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct LinkQuality {
    id: u8,
    mhz: u32,
    width: u32,
    dbm: i32,
    rate_count: u32,
    rates: [u16; 126],
}

impl Wifi {
    fn of(link: &Link) -> Self {
        let mut wifi = Self {
            name: connected_name(&link.row.InterfaceGuid),
            ..Default::default()
        };
        if let Some(found) = realtime_quality(&link.row.InterfaceGuid) {
            wifi.quality = Some(found.quality);
            if found.links > 0 {
                wifi.dbm = Some(found.first.dbm);
                wifi.mhz = Some(found.first.mhz);
            }
        }
        wifi
    }
}

fn connected_name(adapter: &GUID) -> Option<String> {
    let same = |id: windows::core::GUID| id.to_u128() == as_u128(adapter);
    let profiles = NetworkInformation::GetConnectionProfiles().ok()?;
    profiles.into_iter().find_map(|profile| {
        let id = profile.NetworkAdapter().ok()?.NetworkAdapterId().ok()?;
        let details = profile.WlanConnectionProfileDetails().ok()?;
        let name = details.GetConnectedSsid().ok()?.to_string_lossy();
        (same(id) && !name.is_empty()).then_some(name)
    })
}

fn as_u128(id: &GUID) -> u128 {
    windows::core::GUID::from_values(id.data1, id.data2, id.data3, id.data4).to_u128()
}

fn realtime_quality(adapter: &GUID) -> Option<RealtimeQuality> {
    let mut version = 0;
    let mut client: HANDLE = null_mut();
    let mut size = 0;
    let mut data: *mut c_void = null_mut();
    // SAFETY: the pointers are live, the answer is read only when it is as large as
    // the struct, and what was opened and allocated is given back.
    unsafe {
        if WlanOpenHandle(2, null(), &mut version, &mut client) != 0 {
            return None;
        }
        let asked = WlanQueryInterface(
            client,
            adapter,
            REALTIME_CONNECTION_QUALITY,
            null(),
            &mut size,
            &mut data,
            null_mut(),
        );
        let found = (asked == 0 && size as usize >= size_of::<RealtimeQuality>())
            .then(|| data.cast::<RealtimeQuality>().read_unaligned());
        if !data.is_null() {
            WlanFreeMemory(data);
        }
        WlanCloseHandle(client, null());
        found
    }
}

/// The panel undoes the escapes `iw` puts in a name. A network's name is whatever
/// its owner typed, so without them a line break in it would add lines of its own.
fn escaped(name: &str) -> String {
    let mut text = String::new();
    for c in name.chars() {
        if c == '\\' || c.is_ascii_control() {
            let _ = write!(text, "\\x{:02x}", c as u32);
        } else {
            text.push(c);
        }
    }
    text
}

/// How long one ping took, in milliseconds.
fn ping(to: Ipv4Addr) -> Option<f64> {
    const WAIT: u32 = 1000;
    let data = [0_u8; 32];
    // Room for the reply, what was sent and an error message, aligned for the reply.
    let mut reply = [0_u64; 32];
    // SAFETY: the buffers outlive the call and their sizes are passed with them. The
    // reply is read only after Windows says it wrote one.
    unsafe {
        let icmp = IcmpCreateFile();
        if icmp == INVALID_HANDLE_VALUE {
            return None;
        }
        let sent = Instant::now();
        let replies = IcmpSendEcho(
            icmp,
            u32::from_ne_bytes(to.octets()),
            data.as_ptr().cast(),
            data.len() as u16,
            null(),
            reply.as_mut_ptr().cast(),
            size_of_val(&reply) as u32,
            WAIT,
        );
        let took = sent.elapsed().as_secs_f64() * 1000.0;
        IcmpCloseHandle(icmp);
        let answered =
            replies > 0 && (*reply.as_ptr().cast::<ICMP_ECHO_REPLY>()).Status == IP_SUCCESS;
        answered.then_some(took)
    }
}

/// `omarchy-network-status [--verbose]`
pub fn status(args: &[String]) -> Outcome {
    match args {
        [] => brief(),
        [flag] if flag == "--verbose" => verbose(),
        _ => {
            eprintln!("Usage: omarchy-network-status [--verbose]");
            return Ok(2);
        }
    }
    Ok(0)
}

fn text(value: Option<impl ToString>) -> String {
    value.map_or_else(String::new, |value| value.to_string())
}

fn brief() {
    let Some(link) = Link::find() else {
        return out::say("disconnected\t\t\t");
    };
    if !link.is_wifi() {
        return out::say(format!("ethernet\t{}\t\t", link.name()));
    }
    let wifi = Wifi::of(&link);
    out::say(format!(
        "wifi\t{}\t{}\t{}",
        wifi.name.map_or_else(|| link.name(), |name| escaped(&name)),
        text(wifi.quality),
        text(wifi.mhz)
    ));
}

fn verbose() {
    let Some(link) = Link::find() else { return };
    let line = |key: &str, value: String| out::say(format!("{key}\t{value}"));
    if link.behind_portal() {
        line("portal_iface", link.name());
    }
    line("iface", link.name());
    line("ip", link.ip.to_string());
    line("prefix", text(link.prefix()));
    line("gateway", text(link.gateway));
    line("rx_bytes", link.row.InOctets.to_string());
    line("tx_bytes", link.row.OutOctets.to_string());
    if link.is_wifi() {
        line("type", "wifi".into());
        let wifi = Wifi::of(&link);
        line(
            "ssid",
            wifi.name.map_or_else(String::new, |name| escaped(&name)),
        );
        line("signal_dbm", text(wifi.dbm));
        line("freq", text(wifi.mhz));
    } else {
        line("type", "ethernet".into());
        if let Some(speed) = link.speed() {
            line("speed", speed.to_string());
        }
    }
    // No answer is an empty value, which the panel counts as a lost ping.
    let took = |ms: Option<f64>| ms.map_or_else(String::new, |ms| format!("{ms:.1}"));
    let router = link.gateway.map(|ip| thread::spawn(move || ping(ip)));
    let internet = ping(INTERNET);
    if let Some(router) = router {
        line("router_ping_ms", took(router.join().unwrap_or_default()));
    }
    line("internet_ping_ms", took(internet));
}

/// `omarchy-network-speedtest down|up`, by Omarchy's own client, unchanged. It lies beside
/// this program and ends with it, as the panel stops the test by ending this. Omarchy also
/// stops a running Wi-Fi scan beforehand, which Windows lets no program do.
pub fn speed_test(args: &[String]) -> Outcome {
    let [way @ ("down" | "up")] = args.iter().map(String::as_str).collect::<Vec<_>>()[..] else {
        out::tell("Usage: omarchy-network-speedtest [down|up]");
        return Ok(2);
    };
    let failed = |error: io::Error| format!("the speed test's program: {error}");
    let client = env::current_exe()
        .map_err(failed)?
        .with_file_name("omarchy-speedtest.exe");
    let mut command = winmakase_start::quiet(client);
    command
        .arg(way)
        // Linux' number of its parent. It ends without a word when this is another one's.
        .env_remove("OMARCHY_SPEEDTEST_PARENT_PID")
        .stderr(Stdio::piped())
        .creation_flags(terminal::flags());
    let (mut client, _tied) = launch::tied(&mut command).map_err(failed)?;
    let mut said = String::new();
    if let Some(mut from) = client.stderr.take() {
        from.read_to_string(&mut said).map_err(failed)?;
    }
    let code = client.wait().map_err(failed)?.code().unwrap_or(1);
    // Without a connection it gives Go's own words, for finding the name and for reaching it.
    if said.contains("dial tcp") {
        said = "speed.omarchy.org can't be reached. Is this PC online?".into();
    }
    if !said.is_empty() {
        out::tell(said.trim_end());
    }
    Ok(code)
}

/// `omarchy-network-band [auto|2.4|5|6]`
///
/// Windows chooses the band by itself, so the one in use is the only one offered,
/// and with a single band the panel shows no choice. Without Wi-Fi Omarchy says
/// nothing.
pub fn band(args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err("Error: Omarchy cannot choose the Wi-Fi band on Windows".into());
    }
    let mhz = Link::find()
        .filter(Link::is_wifi)
        .and_then(|link| Wifi::of(&link).mhz);
    let band = match mhz {
        Some(2400..2500) => "2.4",
        Some(4900..5925) => "5",
        Some(5925..7125) => "6",
        _ => return Ok(0),
    };
    out::say(format!("band\t{band}\navailable\t{band}\nselected\tauto"));
    Ok(0)
}

/// Whose DNS servers these are, in Omarchy's words.
fn provider(servers: &str) -> &'static str {
    let mut servers = servers
        .split([' ', ',', ';'])
        .filter(|server| !server.is_empty());
    let Some(first) = servers.next() else {
        return "DHCP";
    };
    match first {
        "1.1.1.1" | "2606:4700:4700::1111" => "Cloudflare",
        "8.8.8.8" | "2001:4860:4860::8888" => "Google",
        "223.5.5.5" | "2400:3200::1" => "AliDNS",
        _ => "Custom",
    }
}

/// `omarchy-dns [Cloudflare | Google | AliDNS | DHCP | Custom]`. Changing it takes
/// an administrator, so that is left to Windows' settings.
pub fn dns(args: &[String]) -> Outcome {
    let link = Link::find();
    let now = provider(&link.as_ref().map(Link::chosen_dns).unwrap_or_default());
    let Some(wanted) = args.first() else {
        out::say(now);
        return Ok(0);
    };
    if wanted.eq_ignore_ascii_case(now) && now != "Custom" {
        return Ok(0);
    }
    let (name, page) = if link.is_some_and(|link| link.is_wifi()) {
        ("Wi-Fi", "ms-settings:network-wifi")
    } else {
        ("Ethernet", "ms-settings:network-ethernet")
    };
    let (headline, body) = (
        "Windows sets the DNS provider",
        format!("Change it in Settings, under Network & internet and then {name}."),
    );
    notify::point_to_settings("󰇖", headline, &body, page).map_err(|error| error.to_string())?;
    // Nothing was changed, so the panel goes back to what is true. "Custom" opens a
    // terminal, which shows this.
    Err(format!("{headline}. {body}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dns_provider_is_known_by_its_first_server() {
        assert_eq!(provider(" "), "DHCP");
        assert_eq!(provider("1.1.1.1,1.0.0.1 "), "Cloudflare");
        assert_eq!(provider("  2001:4860:4860::8888"), "Google");
        assert_eq!(provider("18.8.8.8"), "Custom");
        assert_eq!(provider("192.168.1.1 1.1.1.1"), "Custom");
    }

    #[test]
    fn a_network_name_cannot_add_lines_of_its_own() {
        // The forms `decodeIwSsid` in Omarchy's panel turns back, or shows as they are.
        assert_eq!(escaped("Café 5G"), "Café 5G");
        assert_eq!(escaped("a\ngateway\t6.6.6.6"), "a\\x0agateway\\x096.6.6.6");
        assert_eq!(escaped("back\\slash"), "back\\x5cslash");
    }
}
