//! The brightness of a laptop's own screen.
//!
//! Windows tells it, and takes another, through WMI. Screens on a cable have no part in
//! this. Read and set on one laptop so far, a Samsung 960XHA, and Windows said the same.

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    CoSetProxyBlanket, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WBEM_FLAG_CONNECT_USE_MAX_WAIT,
    WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_FLAG_RETURN_WBEM_COMPLETE,
    WbemLocator,
};
use windows::core::{BSTR, PCWSTR, w};
use windows_sys::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED, DISPLAYCONFIG_PATH_INFO,
    DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo,
    GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};

/// How long WMI may take to answer, in milliseconds.
const PATIENCE: i32 = 3000;

/// A screen that is part of the PC.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// `\\.\DISPLAY1`
    pub device: String,
    /// `DISPLAY\SDC4180\4&1234&0&UID8388688`, which names it among all devices.
    instance: String,
}

impl Screen {
    /// Whether the session means this one. The shell calls it `eDP-1`, and until the shell has
    /// said so it goes by its device.
    pub fn is(&self, name: &str) -> bool {
        built_in(name) || name == self.device
    }
}

/// Whether a monitor of the session's is part of a laptop. This is Omarchy's own rule, by
/// what Linux calls the connector.
pub fn built_in(name: &str) -> bool {
    ["eDP-", "LVDS-", "DSI-"]
        .iter()
        .any(|kind| name.starts_with(kind))
}

/// `\\?\DISPLAY#SDC4180#4&1234&0&UID8388688#{guid}` as devices are named otherwise.
fn instance(path: &str) -> Option<String> {
    let mut parts = path.strip_prefix(r"\\?\")?.split('#');
    Some([parts.next()?, parts.next()?, parts.next()?].join(r"\"))
}

/// The screen that is part of this PC, if there is one and it is on. This asks no driver.
pub fn own_screen() -> Option<Screen> {
    // SAFETY: both arrays have the lengths the first call gave, each request header carries
    // its own size, and every struct is plain data.
    unsafe {
        let (mut paths, mut modes) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) != 0 {
            return None;
        }
        let mut path_list: Vec<DISPLAYCONFIG_PATH_INFO> = vec![std::mem::zeroed(); paths as usize];
        let mut mode_list: Vec<DISPLAYCONFIG_MODE_INFO> = vec![std::mem::zeroed(); modes as usize];
        let status = QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut paths,
            path_list.as_mut_ptr(),
            &mut modes,
            mode_list.as_mut_ptr(),
            std::ptr::null_mut(),
        );
        if status != 0 {
            return None;
        }
        let built_in = [
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
        ];
        let mut own = path_list[..path_list.len().min(paths as usize)].iter();
        let path = own.find(|path| built_in.contains(&path.targetInfo.outputTechnology))?;
        let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = std::mem::zeroed();
        source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
        source.header.size = size_of_val(&source) as u32;
        source.header.adapterId = path.sourceInfo.adapterId;
        source.header.id = path.sourceInfo.id;
        let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = std::mem::zeroed();
        target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
        target.header.size = size_of_val(&target) as u32;
        target.header.adapterId = path.targetInfo.adapterId;
        target.header.id = path.targetInfo.id;
        if DisplayConfigGetDeviceInfo(&mut source.header) != 0
            || DisplayConfigGetDeviceInfo(&mut target.header) != 0
        {
            return None;
        }
        Some(Screen {
            device: crate::text(&source.viewGdiDeviceName),
            instance: instance(&crate::text(&target.monitorDevicePath))?,
        })
    }
}

fn connect(folder: &str) -> windows::core::Result<IWbemServices> {
    // SAFETY: plain COM. That this thread has COM already, of either kind, is fine.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let nothing = BSTR::new();
        let services = locator.ConnectServer(
            &BSTR::from(folder),
            &nothing,
            &nothing,
            &nothing,
            WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
            &nothing,
            None,
        )?;
        CoSetProxyBlanket(
            &services,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )?;
        Ok(services)
    }
}

fn all_of(services: &IWbemServices, class: &str) -> windows::core::Result<Vec<IWbemClassObject>> {
    let query = BSTR::from(format!("SELECT * FROM {class}"));
    let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
    let mut found = Vec::new();
    // SAFETY: plain COM, and the out-pointers are valid.
    unsafe {
        let answer = services.ExecQuery(&BSTR::from("WQL"), &query, flags, None)?;
        loop {
            let (mut one, mut count) = ([None], 0);
            answer.Next(PATIENCE, &mut one, &mut count).ok()?;
            match one {
                [Some(one)] if count == 1 => found.push(one),
                _ => return Ok(found),
            }
        }
    }
}

fn value(of: &IWbemClassObject, name: PCWSTR) -> windows::core::Result<VARIANT> {
    let mut value = VARIANT::default();
    // SAFETY: the name ends in a zero, and the out-pointer is valid.
    unsafe { of.Get(name, 0, &mut value, None, None)? };
    Ok(value)
}

/// What WMI has of a class for this screen. It writes a `_0` behind the screen's name.
fn of_screen(
    services: &IWbemServices,
    class: &str,
    screen: &Screen,
) -> windows::core::Result<Option<IWbemClassObject>> {
    let own = screen.instance.to_lowercase();
    let found = all_of(services, class)?.into_iter().find(|one| {
        let name = value(one, w!("InstanceName")).and_then(|name| BSTR::try_from(&name));
        name.is_ok_and(|name| {
            let name = name.to_string().to_lowercase();
            name.strip_prefix(&own)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
        })
    });
    Ok(found)
}

/// Percent. None when Windows can't say.
pub fn level(screen: &Screen) -> Option<u32> {
    let services = connect(r"root\WMI").ok()?;
    let told = of_screen(&services, "WmiMonitorBrightness", screen).ok()??;
    let level = u32::try_from(&value(&told, w!("CurrentBrightness")).ok()?).ok()?;
    (level <= 100).then_some(level)
}

/// Whether it did.
pub fn set(screen: &Screen, percent: u32) -> bool {
    try_set(screen, percent).is_ok_and(|done| done)
}

fn try_set(screen: &Screen, percent: u32) -> windows::core::Result<bool> {
    const CLASS: &str = "WmiMonitorBrightnessMethods";
    let services = connect(r"root\WMI")?;
    let Some(own) = of_screen(&services, CLASS, screen)? else {
        return Ok(false);
    };
    let path = BSTR::try_from(&value(&own, w!("__PATH"))?)?;
    // SAFETY: plain COM, the names end in a zero and the out-pointers are valid.
    unsafe {
        let mut class = None;
        let wait = WBEM_FLAG_RETURN_WBEM_COMPLETE;
        services.GetObject(&BSTR::from(CLASS), wait, None, Some(&mut class), None)?;
        let mut takes = None;
        if let Some(class) = class {
            class.GetMethod(w!("WmiSetBrightness"), 0, &mut takes, std::ptr::null_mut())?;
        }
        let Some(takes) = takes else {
            return Ok(false);
        };
        let given = takes.SpawnInstance(0)?;
        // Seconds in which Windows may do it. WMI has unsigned numbers as signed ones.
        given.Put(w!("Timeout"), 0, &VARIANT::from(1_i32), 0)?;
        given.Put(
            w!("Brightness"),
            0,
            &VARIANT::from(percent.min(100) as u8),
            0,
        )?;
        services.ExecMethod(
            &path,
            &BSTR::from("WmiSetBrightness"),
            wait,
            None,
            &given,
            None,
            None,
        )?;
    }
    Ok(true)
}

/// Where a step leads: `+5%`, `5%-`, `40%`. Omarchy's steps of 5 are steps of 1 near the
/// dark end, and no step switches the screen off.
pub fn target(step: &str, now: u32) -> Option<u32> {
    let number = |text: &str| {
        text.strip_suffix('%')?
            .parse::<u32>()
            .ok()
            .filter(|by| *by <= 100)
    };
    let to = if let Some(up) = step.strip_prefix('+') {
        let by = number(up)?;
        now + if by == 5 && now < 5 { 1 } else { by }
    } else if let Some(down) = step.strip_suffix('-') {
        let by = number(down)?;
        now.saturating_sub(if by == 5 && now <= 5 { 1 } else { by })
    } else {
        number(step)?
    };
    Some(to.clamp(1, 100))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_omarchys() {
        // From BrightnessModel.js: raise is current < 5 ? +1 : +5, lower is <= 5 ? -1 : -5.
        for (step, now, to) in [
            ("+5%", 4, 5),
            ("+5%", 5, 10),
            ("+5%", 98, 100),
            ("5%-", 6, 1),
            ("5%-", 5, 4),
            ("5%-", 1, 1),
            ("+1%", 50, 51),
            ("1%-", 50, 49),
            ("40%", 90, 40),
            ("0%", 90, 1),
        ] {
            assert_eq!(target(step, now), Some(to), "{step} from {now}");
        }
        for wrong in ["", "%", "40", "+%", "x%", "400%", "-5%"] {
            assert_eq!(target(wrong, 50), None, "{wrong}");
        }
    }

    #[test]
    fn a_screen_is_found_by_the_name_that_wmi_has() {
        let path =
            r"\\?\DISPLAY#SDC4180#4&35b2a01a&0&UID8388688#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
        let found = instance(path).unwrap();
        assert_eq!(found, r"DISPLAY\SDC4180\4&35b2a01a&0&UID8388688");
        assert_eq!(instance("something else"), None);
    }

    #[test]
    fn the_session_means_it_by_the_shells_name() {
        let screen = Screen {
            device: r"\\.\DISPLAY1".to_owned(),
            instance: String::new(),
        };
        for (name, own) in [
            ("eDP-1", true),
            (r"\\.\DISPLAY1", true),
            (r"\\.\DISPLAY2", false),
            ("Panel 00002+", false),
            ("", false),
        ] {
            assert_eq!(screen.is(name), own, "{name}");
        }
    }

    /// Proves the way to WMI on a PC without a screen of its own.
    #[test]
    #[ignore = "asks WMI on the PC it runs on"]
    fn wmi_answers() {
        let services = connect(r"root\cimv2").unwrap();
        let system = all_of(&services, "Win32_OperatingSystem").unwrap();
        let name = BSTR::try_from(&value(&system[0], w!("Caption")).unwrap()).unwrap();
        let processes = value(&system[0], w!("NumberOfProcesses")).unwrap();
        println!("{name}, {} programs", u32::try_from(&processes).unwrap());
        println!("own screen: {:?}", own_screen());
        let services = connect(r"root\WMI").unwrap();
        let told = all_of(&services, "WmiMonitorBrightness").map(|found| found.len());
        println!("WmiMonitorBrightness: {told:?}");
    }
}
