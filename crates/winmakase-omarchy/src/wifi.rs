//! `omarchy-network-wifi`, for what the shell's panel does with it. Omarchy's own is Python
//! and talks to NetworkManager.
//!
//! Nothing here asks which networks are near by: Windows takes that for a question about where
//! the user is, and asks him for his permission. So a new network's kind isn't known, and its
//! profile has to fit both of the kinds that take a passphrase.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use windows::Devices::Radios::RadioKind;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    ConvertInterfaceAliasToLuid, ConvertInterfaceLuidToGuid,
};
use windows_sys::Win32::NetworkManagement::WiFi::{
    L2_NOTIFICATION_DATA, WLAN_CONNECTION_NOTIFICATION_DATA, WLAN_CONNECTION_PARAMETERS,
    WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST, WLAN_NOTIFICATION_SOURCE_ACM, WLAN_PROFILE_INFO,
    WLAN_PROFILE_INFO_LIST, WLAN_REASON_CODE_MSMSEC_PSK_MISMATCH_SUSPECTED,
    WLAN_REASON_CODE_SUCCESS, WlanConnect, WlanDeleteProfile, WlanDisconnect, WlanEnumInterfaces,
    WlanFreeMemory, WlanGetProfile, WlanGetProfileList, WlanOpenHandle, WlanReasonCodeToString,
    WlanRegisterNotification, WlanSetProfile, dot11_BSS_type_infrastructure,
    wlan_connection_mode_profile, wlan_interface_state_connected,
    wlan_notification_acm_connection_attempt_fail, wlan_notification_acm_connection_complete,
};
use windows_sys::core::GUID;

use crate::bluetooth::switch_radio;
use crate::{Outcome, network, notify};

const USAGE: &str = "Usage: omarchy network wifi <on|off|toggle|band>
       omarchy network wifi connect [--password-stdin] [--hidden] [--interface <name>] <ssid>
       omarchy network wifi disconnect [interface]
       omarchy network wifi forget <ssid>";

/// As long as Omarchy lets NetworkManager try. The panel gives up after 35 seconds.
const PATIENCE: Duration = Duration::from_secs(28);

/// The panel looks for these words, and asks for the passphrase again.
const WRONG_KEY: &str = "Secrets were required, and these were not accepted";

type Answer<T> = Result<T, String>;

#[derive(Debug, Default, PartialEq)]
struct Join<'a> {
    ssid: &'a str,
    interface: Option<&'a str>,
    /// The passphrase is the first line of the input.
    asks_key: bool,
    hidden: bool,
    /// Networks of companies want a user's name as well.
    company: bool,
}

#[derive(Debug, PartialEq)]
enum Request<'a> {
    Switch(Option<bool>),
    Connect(Join<'a>),
    Disconnect(Option<&'a str>),
    Forget(&'a str),
}

fn parse<'a>(args: &[&'a str]) -> Option<Request<'a>> {
    let (verb, rest) = args.split_first()?;
    let plain = rest.strip_prefix(&["--"]).unwrap_or(rest);
    Some(match (*verb, plain) {
        ("on", []) => Request::Switch(Some(true)),
        ("off", []) => Request::Switch(Some(false)),
        ("toggle", []) => Request::Switch(None),
        ("disconnect", []) => Request::Disconnect(None),
        ("disconnect", [interface]) => Request::Disconnect(Some(interface)),
        ("forget", ["--ssid", "--", ssid] | ["--ssid", ssid] | [ssid]) => Request::Forget(ssid),
        ("connect", _) => Request::Connect(parse_join(rest)?),
        _ => return None,
    })
}

fn parse_join<'a>(mut rest: &[&'a str]) -> Option<Join<'a>> {
    let mut join = Join::default();
    loop {
        rest = match rest {
            ["--password-stdin", rest @ ..] => {
                join.asks_key = true;
                rest
            }
            ["--hidden", rest @ ..] => {
                join.hidden = true;
                rest
            }
            ["--identity", _, rest @ ..] => {
                join.company = true;
                rest
            }
            ["--interface", name, rest @ ..] => {
                join.interface = Some(name);
                rest
            }
            ["--", ssid] => {
                join.ssid = ssid;
                break;
            }
            [ssid] if !ssid.starts_with('-') => {
                join.ssid = ssid;
                break;
            }
            _ => return None,
        }
    }
    (!join.ssid.is_empty()).then_some(join)
}

/// Omarchy's own rules, in its words.
fn check_key(key: &str) -> Answer<()> {
    if key.is_empty() {
        return Err("passphrase cannot be empty".into());
    }
    if key != key.trim() {
        return Err("passphrase cannot start or end with whitespace".into());
    }
    if is_raw(key) || (8..=63).contains(&key.len()) {
        return Ok(());
    }
    Err("Wi-Fi passphrase must be 8-63 characters (or 64 hex characters)".into())
}

/// The key itself, not the words it is made from.
fn is_raw(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

fn for_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn shared_key(key: &str) -> String {
    let kind = if is_raw(key) {
        "networkKey"
    } else {
        "passPhrase"
    };
    format!(
        "<sharedKey><keyType>{kind}</keyType><protected>false</protected>\
         <keyMaterial>{}</keyMaterial></sharedKey>",
        for_xml(key)
    )
}

/// What Windows is to remember of a new network. With a key it is what Windows 11 itself
/// writes for a network that takes both WPA3 and WPA2.
fn new_profile(ssid: &str, key: Option<&str>, hidden: bool) -> String {
    let hex: String = ssid.bytes().map(|b| format!("{b:02X}")).collect();
    let name = for_xml(ssid);
    let security = match key {
        None => "<authEncryption><authentication>open</authentication>\
                 <encryption>none</encryption><useOneX>false</useOneX></authEncryption>"
            .to_owned(),
        Some(key) => format!(
            "<authEncryption><authentication>WPA3SAE</authentication>\
             <encryption>AES</encryption><useOneX>false</useOneX>\
             <transitionMode xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v4\">\
             true</transitionMode></authEncryption>{}",
            shared_key(key)
        ),
    };
    format!(
        "<?xml version=\"1.0\"?>\
         <WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\">\
         <name>{name}</name>\
         <SSIDConfig><SSID><hex>{hex}</hex><name>{name}</name></SSID>\
         <nonBroadcast>{hidden}</nonBroadcast></SSIDConfig>\
         <connectionType>ESS</connectionType><connectionMode>auto</connectionMode>\
         <MSM><security>{security}</security></MSM></WLANProfile>"
    )
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(start)?;
    Some(rest.split_once(end)?.0)
}

/// Whose profile it is. Its name is often the network's, but doesn't have to be.
fn is_of(profile: &str, ssid: &str) -> bool {
    let hex: String = ssid.bytes().map(|b| format!("{b:02X}")).collect();
    between(profile, "<SSID>", "</SSID>")
        .and_then(|named| between(named, "<hex>", "</hex>"))
        .is_some_and(|its| its.eq_ignore_ascii_case(&hex))
}

/// The profile with another key and everything else as it was, or `None` if it is of a
/// network that takes no passphrase.
fn with_key(profile: &str, key: &str) -> Option<String> {
    let (before, rest) = profile.split_once("<sharedKey>")?;
    let (_, after) = rest.split_once("</sharedKey>")?;
    Some(format!("{before}{}{after}", shared_key(key)))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn text_of(wide: &[u16]) -> String {
    let end = wide.iter().position(|unit| *unit == 0);
    String::from_utf16_lossy(&wide[..end.unwrap_or(wide.len())])
}

fn same(one: &GUID, other: &GUID) -> bool {
    (one.data1, one.data2, one.data3, one.data4)
        == (other.data1, other.data2, other.data3, other.data4)
}

/// Windows' answer to a call, where 0 is yes.
fn asked(what: &str, answer: u32) -> Answer<()> {
    if answer == 0 {
        return Ok(());
    }
    let error = std::io::Error::from_raw_os_error(answer.cast_signed());
    Err(format!("{what}: {error}"))
}

/// Windows' words for why a connection or a profile came to nothing.
fn reason(code: u32) -> String {
    if code == WLAN_REASON_CODE_MSMSEC_PSK_MISMATCH_SUSPECTED {
        return WRONG_KEY.into();
    }
    let mut text = [0u16; 512];
    // SAFETY: Windows writes no more than the length it is given.
    unsafe { WlanReasonCodeToString(code, 512, text.as_mut_ptr(), null()) };
    format!("{} ({code})", text_of(&text))
}

struct Profile {
    name: Vec<u16>,
    flags: u32,
    xml: String,
}

/// What became of an attempt to connect with this profile.
struct Attempt {
    profile: String,
    last: bool,
    reason: u32,
}

/// Windows' Wi-Fi service, and the adapter that is meant. The program ends soon, and Windows
/// closes this with it.
struct Wifi {
    service: HANDLE,
    adapter: GUID,
}

impl Wifi {
    /// The adapter of that name; without a name the one that is connected, or else the first.
    fn open(name: Option<&str>) -> Answer<Self> {
        const NONE: &str = "no Wi-Fi interface found";
        let mut version = 0;
        let mut service: HANDLE = null_mut();
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
        // SAFETY: the pointers are live, and the list is as long as it says until it is freed.
        let all: Vec<WLAN_INTERFACE_INFO> = unsafe {
            if WlanOpenHandle(2, null(), &mut version, &mut service) != 0
                || WlanEnumInterfaces(service, null(), &mut list) != 0
            {
                return Err(NONE.into());
            }
            let first = (&raw const (*list).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>();
            let all = std::slice::from_raw_parts(first, (*list).dwNumberOfItems as usize).to_vec();
            WlanFreeMemory(list.cast());
            all
        };
        let wanted = name.map(guid_of).transpose()?;
        let is = |adapter: &&WLAN_INTERFACE_INFO| match &wanted {
            Some(wanted) => same(&adapter.InterfaceGuid, wanted),
            None => adapter.isState == wlan_interface_state_connected,
        };
        let any = all.first().filter(|_| wanted.is_none());
        let adapter = all.iter().find(is).or(any).ok_or(NONE)?.InterfaceGuid;
        Ok(Self { service, adapter })
    }

    /// The profiles for this network, in the order Windows tries them.
    fn profiles(&self, ssid: &str) -> Answer<Vec<Profile>> {
        let mut list: *mut WLAN_PROFILE_INFO_LIST = null_mut();
        // SAFETY: the pointers are live, and what Windows allocated is read before it is freed.
        // The key in the text stays encrypted, as nothing asks for it in the clear.
        unsafe {
            let answer = WlanGetProfileList(self.service, &self.adapter, null(), &mut list);
            asked("the saved networks can't be read", answer)?;
            let first = (&raw const (*list).ProfileInfo).cast::<WLAN_PROFILE_INFO>();
            let all = std::slice::from_raw_parts(first, (*list).dwNumberOfItems as usize).to_vec();
            WlanFreeMemory(list.cast());
            let read = |info: WLAN_PROFILE_INFO| {
                let name = wide(&text_of(&info.strProfileName));
                let mut text: *mut u16 = null_mut();
                let mut flags = 0;
                let answer = WlanGetProfile(
                    self.service,
                    &self.adapter,
                    name.as_ptr(),
                    null(),
                    &mut text,
                    &mut flags,
                    null_mut(),
                );
                if answer != 0 {
                    return None;
                }
                let length = (0..).take_while(|at| *text.add(*at) != 0).count();
                let xml = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
                WlanFreeMemory(text.cast());
                Some(Profile { name, flags, xml })
            };
            let ours = |profile: &Profile| is_of(&profile.xml, ssid);
            Ok(all.into_iter().filter_map(read).filter(ours).collect())
        }
    }

    fn save(&self, xml: &str, flags: u32, over: bool) -> Answer<()> {
        let xml = wide(xml);
        let mut why = 0;
        // SAFETY: the text ends in a zero, and the number is live.
        let answer = unsafe {
            WlanSetProfile(
                self.service,
                &self.adapter,
                flags,
                xml.as_ptr(),
                null(),
                over.into(),
                null(),
                &mut why,
            )
        };
        if answer != 0 && why != 0 {
            return Err(format!("Windows doesn't take the network: {}", reason(why)));
        }
        asked("Windows doesn't take the network", answer)
    }

    fn delete(&self, name: &[u16]) -> Answer<()> {
        // SAFETY: the name ends in a zero.
        let answer =
            unsafe { WlanDeleteProfile(self.service, &self.adapter, name.as_ptr(), null()) };
        asked("the network can't be forgotten", answer)
    }

    /// Connect, and wait until Windows says what came of it.
    fn connect(&self, name: &[u16]) -> Answer<()> {
        let (tell, hear) = channel::<Attempt>();
        let what = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: name.as_ptr(),
            pDot11Ssid: null_mut(),
            pDesiredBssidList: null_mut(),
            dot11BssType: dot11_BSS_type_infrastructure,
            dwFlags: 0,
        };
        let tell: *const Sender<Attempt> = Box::into_raw(Box::new(tell));
        // SAFETY: the sender is never freed, as Windows may call until the program ends. The
        // name ends in a zero.
        unsafe {
            let answer = WlanRegisterNotification(
                self.service,
                WLAN_NOTIFICATION_SOURCE_ACM,
                0,
                Some(hears),
                tell.cast(),
                null(),
                null_mut(),
            );
            asked("Windows doesn't say what becomes of it", answer)?;
            let answer = WlanConnect(self.service, &self.adapter, &what, null());
            asked("Windows doesn't connect", answer)?;
        }
        let name = text_of(name);
        let until = Instant::now() + PATIENCE;
        let mut failed = None;
        while let Ok(attempt) = hear.recv_timeout(until.saturating_duration_since(Instant::now())) {
            if attempt.profile != name {
                continue;
            }
            if attempt.reason != WLAN_REASON_CODE_SUCCESS {
                failed.get_or_insert(attempt.reason);
            }
            if attempt.last {
                return failed.map_or(Ok(()), |code| Err(reason(code)));
            }
        }
        Err(failed.map_or_else(|| "the network doesn't answer".into(), reason))
    }
}

/// The adapter with the name that Windows shows, such as "Wi-Fi 2".
fn guid_of(name: &str) -> Answer<GUID> {
    let mut guid = GUID::from_u128(0);
    let alias = wide(name);
    // SAFETY: the name ends in a zero, and both numbers are live.
    let answer = unsafe {
        let mut luid = std::mem::zeroed();
        match ConvertInterfaceAliasToLuid(alias.as_ptr(), &mut luid) {
            0 => ConvertInterfaceLuidToGuid(&luid, &mut guid),
            error => error,
        }
    };
    asked(&format!("no Wi-Fi interface is called {name}"), answer)?;
    Ok(guid)
}

/// Windows calls this from a thread of its own.
unsafe extern "system" fn hears(told: *mut L2_NOTIFICATION_DATA, tell: *mut c_void) {
    // SAFETY: Windows hands over a live message, with the data its size says; the sender lives
    // as long as the program.
    unsafe {
        let told = &*told;
        let code = told.NotificationCode.cast_signed();
        let last = code == wlan_notification_acm_connection_complete;
        let about = last || code == wlan_notification_acm_connection_attempt_fail;
        if !about
            || told.NotificationSource != WLAN_NOTIFICATION_SOURCE_ACM
            || (told.dwDataSize as usize) < size_of::<WLAN_CONNECTION_NOTIFICATION_DATA>()
        {
            return;
        }
        let data = told
            .pData
            .cast::<WLAN_CONNECTION_NOTIFICATION_DATA>()
            .read_unaligned();
        let attempt = Attempt {
            profile: text_of(&data.strProfileName),
            last,
            reason: data.wlanReasonCode,
        };
        let _ = (*tell.cast::<Sender<Attempt>>()).send(attempt);
    }
}

fn join(join: &Join) -> Answer<()> {
    if join.company {
        return Err(format!(
            "{} asks for a user name. That doesn't work from here yet: join it in Windows' own \
             Wi-Fi settings.",
            join.ssid
        ));
    }
    let key = if join.asks_key {
        let mut line = String::new();
        std::io::stdin()
            .read_line(&mut line)
            .map_err(|error| format!("no passphrase came: {error}"))?;
        let key = line.trim_end_matches(['\r', '\n']).to_owned();
        check_key(&key)?;
        Some(key)
    } else {
        None
    };
    switch_radio(RadioKind::WiFi, "Wi-Fi", Some(true))?;
    let wifi = Wifi::open(join.interface)?;
    let known = wifi.profiles(join.ssid)?;
    let Some(key) = key else {
        if let Some(profile) = known.first() {
            return wifi.connect(&profile.name);
        }
        return add(&wifi, join, None);
    };
    // As Omarchy does it, a wrong passphrase stays too, until the next one is typed.
    for profile in &known {
        if let Some(xml) = with_key(&profile.xml, &key) {
            wifi.save(&xml, profile.flags, true)?;
            return wifi.connect(&profile.name);
        }
    }
    add(&wifi, join, Some(&key))
}

/// A network that Windows doesn't know. It is remembered only if it could be joined.
fn add(wifi: &Wifi, join: &Join, key: Option<&str>) -> Answer<()> {
    let name = wide(join.ssid);
    wifi.save(&new_profile(join.ssid, key, join.hidden), 0, false)?;
    let done = wifi.connect(&name);
    if done.is_err() {
        // Why it couldn't be joined is what the user has to hear.
        let _ = wifi.delete(&name);
    }
    done
}

fn disconnect(interface: Option<&str>) -> Answer<()> {
    let wifi = Wifi::open(interface)?;
    // SAFETY: both belong to a service that is open.
    let answer = unsafe { WlanDisconnect(wifi.service, &wifi.adapter, null()) };
    asked("Windows doesn't disconnect", answer)
}

fn forget(ssid: &str) -> Answer<()> {
    let wifi = Wifi::open(None)?;
    let known = wifi.profiles(ssid)?;
    if known.is_empty() {
        return Err(format!("no saved Wi-Fi profile matching '{ssid}'"));
    }
    known
        .iter()
        .try_for_each(|profile| wifi.delete(&profile.name))
}

/// `omarchy-network-wifi <on|off|toggle|connect|disconnect|forget|band>`
pub fn run(args: &[String]) -> Outcome {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if let ["band", ..] = words[..] {
        return network::band(&args[1..]);
    }
    let Some(request) = parse(&words) else {
        eprintln!("{USAGE}");
        return Ok(2);
    };
    // SAFETY: once, before anything uses COM on this thread, which ends with the process.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let done = match &request {
        Request::Switch(on) => switch_radio(RadioKind::WiFi, "Wi-Fi", *on),
        Request::Connect(to) => join(to),
        Request::Disconnect(interface) => disconnect(*interface),
        Request::Forget(ssid) => forget(ssid),
    };
    // The panel has no more than "Failed to connect", and for the switch nothing at all. After
    // a wrong passphrase it asks again, which says enough.
    if let Err(why) = &done
        && why != WRONG_KEY
    {
        notify::failure("Wi-Fi", why);
    }
    done.map(|()| 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panels_calls_are_understood() {
        let home = Join {
            ssid: "--my net",
            interface: Some("Wi-Fi 2"),
            ..Join::default()
        };
        let call = ["connect", "--interface", "Wi-Fi 2", "--", "--my net"];
        assert_eq!(parse(&call), Some(Request::Connect(home)));
        let with_key = ["connect", "--password-stdin", "--", "net"];
        let Some(Request::Connect(join)) = parse(&with_key) else {
            panic!("{with_key:?}");
        };
        assert!(join.asks_key && join.ssid == "net");
        let company = [
            "connect",
            "--identity",
            "me",
            "--password-stdin",
            "--",
            "net",
        ];
        let Some(Request::Connect(join)) = parse(&company) else {
            panic!("{company:?}");
        };
        assert!(join.company);
        let forget = ["forget", "--ssid", "--", "--ssid"];
        assert_eq!(parse(&forget), Some(Request::Forget("--ssid")));
        let off = ["disconnect", "--", "Wi-Fi"];
        assert_eq!(parse(&off), Some(Request::Disconnect(Some("Wi-Fi"))));
        assert_eq!(parse(&["connect", "--"]), None);
        assert_eq!(parse(&["connect", "--password", "secret", "net"]), None);
        assert_eq!(parse(&["scan"]), None);
    }

    /// Written by hand after what `netsh wlan export profile` gives out.
    const SAVED: &str = "<?xml version=\"1.0\"?>\r\n<WLANProfile>\r\n\t<name>Home 2</name>\r\n\
        \t<SSIDConfig>\r\n\t\t<SSID>\r\n\t\t\t<hex>436166C3A9</hex>\r\n\t\t\t<name>Café</name>\r\n\
        \t\t</SSID>\r\n\t</SSIDConfig>\r\n\t<connectionMode>manual</connectionMode>\r\n\
        \t<sharedKey>\r\n\t\t<protected>true</protected>\r\n\
        \t\t<keyMaterial>01000000D08C</keyMaterial>\r\n\t</sharedKey>\r\n</WLANProfile>";

    #[test]
    fn a_profile_is_found_by_its_network_and_not_by_its_name() {
        assert!(is_of(SAVED, "Café"));
        assert!(!is_of(SAVED, "Home 2"));
    }

    #[test]
    fn a_new_key_changes_nothing_else() {
        let new = with_key(SAVED, "a<b&c d>e").unwrap();
        assert!(new.contains("<keyMaterial>a&lt;b&amp;c d&gt;e</keyMaterial>"));
        assert!(new.contains("<protected>false</protected>"));
        assert!(!new.contains("01000000D08C"));
        assert!(new.contains("<connectionMode>manual</connectionMode>"));
        assert_eq!(with_key("<WLANProfile></WLANProfile>", "12345678"), None);
    }

    #[test]
    fn a_new_network_says_what_it_is() {
        let new = new_profile("A&B", Some("pass word"), true);
        assert!(is_of(&new, "A&B"));
        assert!(new.contains("<name>A&amp;B</name>"));
        assert!(new.contains("<keyType>passPhrase</keyType>"));
        assert!(new.contains("<nonBroadcast>true</nonBroadcast>"));
        let open = new_profile("Guests", None, false);
        assert!(open.contains("<authentication>open</authentication>"));
        assert!(!open.contains("sharedKey"));
        assert!(shared_key(&"0f".repeat(32)).contains("networkKey"));
    }

    #[test]
    fn a_passphrase_follows_omarchys_rules() {
        for bad in ["", "1234567", " 12345678", &"x".repeat(64)] {
            assert!(check_key(bad).is_err(), "{bad:?}");
        }
        for good in ["12345678", "pass word", &"0f".repeat(32)] {
            assert!(check_key(good).is_ok(), "{good:?}");
        }
    }
}
