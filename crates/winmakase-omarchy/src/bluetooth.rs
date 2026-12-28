//! `omarchy-bluetooth`, for what the shell's panel asks of it. Omarchy's own is
//! Python and talks to Linux' Bluetooth service.
//!
//! Windows has no one call to connect a device. Headphones and speakers are
//! connected through their sound driver, as Windows' own sound settings do it.
//! Everything else, such as a mouse, connects by itself.

use std::mem::size_of;
use std::thread;
use std::time::{Duration, Instant};

use windows::Devices::Bluetooth::{BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::{
    DeviceInformation, DeviceInformationKind, DevicePairingKinds, DevicePairingRequestedEventArgs,
    DevicePairingResultStatus, DeviceUnpairingResultStatus,
};
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Foundation::{IPropertyValue, TypedEventHandler};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATE_UNPLUGGED, IDeviceTopology, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, eAll,
};
use windows::Win32::Media::KernelStreaming::{
    IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0, KSPROPERTY_ONESHOT_DISCONNECT,
    KSPROPERTY_ONESHOT_RECONNECT, KSPROPERTY_TYPE_GET, KSPROPSETID_BtAudio,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ,
};
use windows::Win32::System::Variant::VT_CLSID;
use windows::core::{GUID, HSTRING, Interface};
use windows_collections::IIterable;
use windows_sys::Win32::Devices::Bluetooth::{
    BLUETOOTH_FIND_RADIO_PARAMS, BluetoothFindFirstRadio, BluetoothFindNextRadio,
    BluetoothFindRadioClose,
};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::IO::DeviceIoControl;

use crate::{Outcome, notify};

const USAGE: &str = "Usage: omarchy-bluetooth <on|off|toggle>
       omarchy-bluetooth <pair|connect|disconnect|forget> <device>
The other commands of Omarchy's only work on Linux.";

type Answer<T> = Result<T, String>;

/// One entry of Windows' list. A device can have two, one for each kind of
/// Bluetooth, under the same address.
#[derive(Clone, Debug, PartialEq)]
struct Device {
    id: HSTRING,
    name: String,
    address: String,
    /// What Windows calls the thing all of a device's parts belong to.
    container: Option<GUID>,
    classic: bool,
    connected: bool,
}

#[derive(Debug, PartialEq)]
enum Request<'a> {
    Switch(Option<bool>),
    Pair(&'a str),
    Connect(&'a str),
    Disconnect(&'a str),
    Forget(&'a str),
}

fn parse<'a>(args: &[&'a str]) -> Option<Request<'a>> {
    let (verb, rest) = args.split_first()?;
    let rest = rest.strip_prefix(&["--"]).unwrap_or(rest);
    Some(match (*verb, rest) {
        ("on", []) => Request::Switch(Some(true)),
        ("off", []) => Request::Switch(Some(false)),
        ("toggle", []) => Request::Switch(None),
        ("pair", [device]) => Request::Pair(device),
        ("connect", [device]) => Request::Connect(device),
        ("disconnect", [device]) => Request::Disconnect(device),
        ("forget", [device]) => Request::Forget(device),
        _ => return None,
    })
}

/// An address the way Windows' list has it, or `None` for a name.
fn address(text: &str) -> Option<String> {
    let parts: Vec<&str> = text.trim().split([':', '-']).collect();
    let hex = |part: &&str| part.len() == 2 && part.bytes().all(|b| b.is_ascii_hexdigit());
    (parts.len() == 6 && parts.iter().all(hex)).then(|| parts.join(":").to_ascii_uppercase())
}

/// The address as the one number the driver takes.
fn number(address: &str) -> Option<u64> {
    u64::from_str_radix(&address.replace(':', ""), 16).ok()
}

/// The entries of the device that is meant, the classic one first: that is the
/// one with the sound. Two things of the same name are not one device.
fn meant(devices: &[Device], wanted: &str) -> Answer<Vec<Device>> {
    let is = |device: &&Device| match address(wanted) {
        Some(address) => device.address == address,
        None => device.name.eq_ignore_ascii_case(wanted.trim()),
    };
    let mut found: Vec<Device> = devices.iter().filter(is).cloned().collect();
    if found
        .iter()
        .any(|device| device.address != found[0].address)
    {
        let addresses: Vec<&str> = found.iter().map(|device| &*device.address).collect();
        return Err(format!(
            "several Bluetooth devices are called {wanted}: {}",
            addresses.join(", ")
        ));
    }
    found.sort_by_key(|device| !device.classic);
    Ok(found)
}

fn said(error: windows::core::Error) -> String {
    format!("Windows said: {}", error.message())
}

fn adapter(kind: RadioKind, name: &str) -> Answer<Radio> {
    let radios = Radio::GetRadiosAsync().and_then(|asked| asked.get());
    radios
        .map_err(said)?
        .into_iter()
        .find(|radio| radio.Kind() == Ok(kind))
        .ok_or_else(|| format!("no {name} adapter found"))
}

/// `None` turns it to what it isn't.
pub fn switch_radio(kind: RadioKind, name: &str, on: Option<bool>) -> Answer<()> {
    let radio = adapter(kind, name)?;
    let is = radio.State().map_err(said)? == RadioState::On;
    let on = on.unwrap_or(!is);
    if is == on {
        return Ok(());
    }
    let state = if on { RadioState::On } else { RadioState::Off };
    let allowed = Radio::RequestAccessAsync()
        .and_then(|asked| asked.get())
        .map_err(said)?;
    let done = if allowed == RadioAccessStatus::Allowed {
        radio
            .SetStateAsync(state)
            .and_then(|asked| asked.get())
            .map_err(said)?
    } else {
        allowed
    };
    if done == RadioAccessStatus::Allowed {
        Ok(())
    } else {
        Err(format!("Windows doesn't let programs switch {name}"))
    }
}

/// The devices that are paired, or those near by that are not, which takes up to
/// half a minute.
fn devices(paired: bool) -> windows::core::Result<Vec<Device>> {
    const ADDRESS: &str = "System.Devices.Aep.DeviceAddress";
    const CONTAINER: &str = "System.Devices.Aep.ContainerId";
    const CONNECTED: &str = "System.Devices.Aep.IsConnected";
    let mut all = Vec::new();
    for classic in [true, false] {
        let selector = if classic {
            BluetoothDevice::GetDeviceSelectorFromPairingState(paired)
        } else {
            BluetoothLEDevice::GetDeviceSelectorFromPairingState(paired)
        }?;
        let wanted = IIterable::<HSTRING>::from(vec![
            HSTRING::from(ADDRESS),
            HSTRING::from(CONTAINER),
            HSTRING::from(CONNECTED),
        ]);
        let found = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
            &selector,
            &wanted,
            DeviceInformationKind::AssociationEndpoint,
        )?
        .get()?;
        for device in found {
            let properties = device.Properties()?;
            let property = |name: &str| -> Option<IPropertyValue> {
                properties.Lookup(&HSTRING::from(name)).ok()?.cast().ok()
            };
            all.push(Device {
                id: device.Id()?,
                name: device.Name()?.to_string(),
                address: property(ADDRESS)
                    .and_then(|value| value.GetString().ok())
                    .map(|address| address.to_string().to_ascii_uppercase())
                    .unwrap_or_default(),
                container: property(CONTAINER).and_then(|value| value.GetGuid().ok()),
                classic,
                connected: property(CONNECTED).is_some_and(|value| value.GetBoolean() == Ok(true)),
            });
        }
    }
    Ok(all)
}

fn paired(wanted: &str) -> Answer<Vec<Device>> {
    meant(&devices(true).map_err(said)?, wanted)
}

fn known(wanted: &str) -> Answer<Vec<Device>> {
    let found = paired(wanted)?;
    if found.is_empty() {
        return Err(format!("no paired Bluetooth device is called {wanted}"));
    }
    Ok(found)
}

/// Wait until Windows says that the device is connected, or that it isn't.
fn becomes(wanted: &str, connected: bool, limit: Duration) -> Answer<bool> {
    let asked = Instant::now();
    loop {
        if paired(wanted)?.iter().any(|device| device.connected) == connected {
            return Ok(true);
        }
        if asked.elapsed() > limit {
            return Ok(false);
        }
        thread::sleep(Duration::from_millis(500));
    }
}

fn container_of(device: &IMMDevice) -> windows::core::Result<Option<GUID>> {
    // DEVPKEY_Device_ContainerId
    const KEY: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c),
        pid: 2,
    };
    // SAFETY: the value says itself that it holds a GUID, and is freed when dropped.
    unsafe {
        let value = device.OpenPropertyStore(STGM_READ)?.GetValue(&KEY)?;
        let inner = &value.Anonymous.Anonymous;
        let id = inner.Anonymous.puuid;
        Ok((inner.vt == VT_CLSID && !id.is_null()).then(|| *id))
    }
}

/// The Bluetooth driver behind a sound device, which can connect it.
fn driver_of(
    devices: &IMMDeviceEnumerator,
    device: &IMMDevice,
) -> windows::core::Result<IKsControl> {
    // SAFETY: plain calls on live interfaces. The name is ours to free.
    unsafe {
        let topology: IDeviceTopology = device.Activate(CLSCTX_ALL, None)?;
        let name = topology.GetConnector(0)?.GetDeviceIdConnectedTo()?;
        let driver = devices.GetDevice(name);
        CoTaskMemFree(Some(name.0.cast()));
        driver?.Activate(CLSCTX_ALL, None)
    }
}

/// Connect or disconnect the sound devices of a pair of headphones: one for
/// music, and for a headset more for calls. False if there are none.
fn link_sound(container: GUID, connect: bool) -> windows::core::Result<bool> {
    let which = if connect {
        KSPROPERTY_ONESHOT_RECONNECT
    } else {
        KSPROPERTY_ONESHOT_DISCONNECT
    };
    let property = KSIDENTIFIER {
        Anonymous: KSIDENTIFIER_0 {
            Anonymous: KSIDENTIFIER_0_0 {
                Set: KSPROPSETID_BtAudio,
                Id: which.0.cast_unsigned(),
                Flags: KSPROPERTY_TYPE_GET,
            },
        },
    };
    let mut linked = false;
    // SAFETY: plain calls on live interfaces, with a property that outlives them.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        // One that isn't connected counts as unplugged.
        let states = DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0);
        let found = devices.EnumAudioEndpoints(eAll, states)?;
        for at in 0..found.GetCount()? {
            let device = found.Item(at)?;
            if container_of(&device).ok().flatten() != Some(container) {
                continue;
            }
            let mut size = 0;
            linked |= driver_of(&devices, &device)
                .and_then(|driver| {
                    let length = size_of::<KSIDENTIFIER>() as u32;
                    driver.KsProperty(&property, length, std::ptr::null_mut(), 0, &mut size)
                })
                .is_ok();
        }
    }
    Ok(linked)
}

/// End the link to a device of any kind.
fn drop_link(address: u64) -> bool {
    // CTL_CODE(FILE_DEVICE_BLUETOOTH, 3, METHOD_BUFFERED, FILE_ANY_ACCESS), from bthioctl.h.
    const IOCTL_BTH_DISCONNECT_DEVICE: u32 = 0x0041_000C;
    let wanted = BLUETOOTH_FIND_RADIO_PARAMS {
        dwSize: size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32,
    };
    let mut radio: HANDLE = std::ptr::null_mut();
    let mut dropped = false;
    // SAFETY: every pointer is to a live value of the size given, and each handle is
    // closed once.
    unsafe {
        let search = BluetoothFindFirstRadio(&wanted, &mut radio);
        if search.is_null() {
            return false;
        }
        loop {
            let mut size = 0;
            dropped |= DeviceIoControl(
                radio,
                IOCTL_BTH_DISCONNECT_DEVICE,
                (&raw const address).cast(),
                size_of::<u64>() as u32,
                std::ptr::null_mut(),
                0,
                &mut size,
                std::ptr::null_mut(),
            ) != 0;
            CloseHandle(radio);
            if dropped || BluetoothFindNextRadio(search, &mut radio) == 0 {
                break;
            }
        }
        BluetoothFindRadioClose(search);
    }
    dropped
}

fn sound(found: &[Device], connect: bool) -> Answer<bool> {
    let containers = found.iter().find_map(|device| device.container);
    containers.map_or(Ok(false), |id| link_sound(id, connect).map_err(said))
}

fn connect(wanted: &str) -> Answer<()> {
    switch_radio(RadioKind::Bluetooth, "Bluetooth", Some(true))?;
    let found = known(wanted)?;
    if found.iter().any(|device| device.connected) {
        return Ok(());
    }
    let name = &found[0].name;
    if !sound(&found, true)? {
        return Err(format!("{name} connects by itself when it is switched on"));
    }
    if becomes(wanted, true, Duration::from_secs(20))? {
        Ok(())
    } else {
        Err(format!("{name} didn't answer. Is it switched on and near?"))
    }
}

fn disconnect(wanted: &str) -> Answer<()> {
    let found = known(wanted)?;
    // The panel disconnects at the same moment, so it may be done already.
    if found.iter().all(|device| !device.connected) {
        return Ok(());
    }
    if !sound(&found, false)?
        && let Some(address) = number(&found[0].address)
    {
        drop_link(address);
    }
    if becomes(wanted, false, Duration::from_secs(10))? {
        Ok(())
    } else {
        Err(format!("{} is still connected", found[0].name))
    }
}

fn pair(wanted: &str) -> Answer<()> {
    switch_radio(RadioKind::Bluetooth, "Bluetooth", Some(true))?;
    if !paired(wanted)?.is_empty() {
        return connect(wanted);
    }
    let near = meant(&devices(false).map_err(said)?, wanted)?;
    let device = near
        .first()
        .ok_or_else(|| format!("no Bluetooth device called {wanted} is near"))?;
    let status = ask_to_pair(&device.id).map_err(said)?;
    if !matches!(
        status,
        DevicePairingResultStatus::Paired | DevicePairingResultStatus::AlreadyPaired
    ) {
        return Err(format!("could not pair with {}", device.name));
    }
    // Most things connect once they are paired. Headphones may want to be asked.
    let new = paired(wanted)?;
    if new.iter().all(|device| !device.connected) {
        let _ = sound(&new, true);
    }
    Ok(())
}

fn ask_to_pair(id: &HSTRING) -> windows::core::Result<DevicePairingResultStatus> {
    let pairing = endpoint(id)?.Pairing()?;
    let custom = pairing.Custom()?;
    custom.PairingRequested(&TypedEventHandler::new(
        |_, request: windows::core::Ref<'_, DevicePairingRequestedEventArgs>| {
            request.ok()?.Accept()
        },
    ))?;
    // Without a code first, as Omarchy does it. If the device wants one, Windows
    // asks the user.
    let status = custom
        .PairAsync(DevicePairingKinds::ConfirmOnly)?
        .get()?
        .Status()?;
    if status == DevicePairingResultStatus::RequiredHandlerNotRegistered {
        return pairing.PairAsync()?.get()?.Status();
    }
    Ok(status)
}

fn endpoint(id: &HSTRING) -> windows::core::Result<DeviceInformation> {
    DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(
        id,
        &IIterable::<HSTRING>::from(vec![]),
        DeviceInformationKind::AssociationEndpoint,
    )?
    .get()
}

fn forget(wanted: &str) -> Answer<()> {
    for device in known(wanted)? {
        let status = endpoint(&device.id)
            .and_then(|found| found.Pairing()?.UnpairAsync()?.get()?.Status())
            .map_err(said)?;
        if !matches!(
            status,
            DeviceUnpairingResultStatus::Unpaired | DeviceUnpairingResultStatus::AlreadyUnpaired
        ) {
            return Err(format!("Windows didn't forget {}", device.name));
        }
    }
    Ok(())
}

/// `omarchy-bluetooth <on|off|toggle>` and `<pair|connect|disconnect|forget> <device>`
pub fn run(args: &[String]) -> Outcome {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let Some(request) = parse(&args) else {
        eprintln!("{USAGE}");
        return Ok(2);
    };
    // SAFETY: once, before anything uses COM on this thread, which ends with the
    // process.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let done = match request {
        Request::Switch(on) => switch_radio(RadioKind::Bluetooth, "Bluetooth", on),
        Request::Pair(device) => pair(device),
        Request::Connect(device) => connect(device),
        Request::Disconnect(device) => disconnect(device),
        Request::Forget(device) => forget(device),
    };
    // The panel starts this and never looks back, so nobody would see why.
    if let Err(why) = &done {
        notify::failure("Bluetooth", why);
    }
    done.map(|()| 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, address: &str, classic: bool) -> Device {
        Device {
            id: HSTRING::from(format!("{address}{classic}")),
            name: name.into(),
            address: address.into(),
            container: None,
            classic,
            connected: false,
        }
    }

    #[test]
    fn the_panels_calls_are_understood() {
        let to = "AA:BB:CC:00:11:22";
        assert_eq!(parse(&["connect", "--", to]), Some(Request::Connect(to)));
        assert_eq!(parse(&["forget", to]), Some(Request::Forget(to)));
        assert_eq!(parse(&["off"]), Some(Request::Switch(Some(false))));
        assert_eq!(parse(&["connect"]), None);
        assert_eq!(parse(&["scan"]), None);
    }

    #[test]
    fn a_device_is_found_by_address_or_name_and_only_if_there_is_one() {
        let all = [
            device("Buds", "AA:BB:CC:00:11:22", false),
            device("Mouse", "AA:BB:CC:00:11:33", false),
            device("Buds", "AA:BB:CC:00:11:22", true),
            device("Mouse", "AA:BB:CC:00:11:44", false),
        ];
        let both = vec![all[2].clone(), all[0].clone()];
        assert_eq!(meant(&all, "aa-bb-cc-00-11-22"), Ok(both.clone()));
        assert_eq!(meant(&all, "buds"), Ok(both));
        assert_eq!(meant(&all, "AA:BB:CC:00:11:55"), Ok(vec![]));
        assert!(meant(&all, "Mouse").is_err());
    }

    #[test]
    fn the_driver_gets_the_address_as_a_number() {
        assert_eq!(number("00:1A:7D:DA:71:13"), Some(0x001A_7DDA_7113));
    }
}
