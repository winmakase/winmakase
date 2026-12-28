//! The monitors as Windows describes them at this moment.

use crate::edid::{Identity, identity};
use crate::sys::rect_of;
use noren_core::MonitorSeen;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Device_Interface_PropertyW, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW,
    CM_Open_DevNode_Key, CM_REGISTRY_HARDWARE, CR_SUCCESS, RegDisposition_OpenExisting,
};
use windows_sys::Win32::Devices::Properties::DEVPKEY_Device_InstanceId;
use windows_sys::Win32::Foundation::{LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICEW, EnumDisplayDevicesW, EnumDisplayMonitors,
    GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows_sys::Win32::System::Registry::{KEY_QUERY_VALUE, RegCloseKey, RegQueryValueExW};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EDD_GET_DEVICE_INTERFACE_NAME, GetSystemMetrics, SM_CMONITORS, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};
use windows_sys::core::{BOOL, PCWSTR, w};

fn text(wide: &[u16]) -> String {
    let end = wide.iter().position(|unit| *unit == 0);
    String::from_utf16_lossy(&wide[..end.unwrap_or(wide.len())])
}

/// Every monitor there is. No program is asked, nor is Explorer.
pub fn monitors() -> Vec<MonitorSeen> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> BOOL {
        // SAFETY: `all` is the Vec below, and only this thread has it.
        unsafe { (*(all as *mut Vec<HMONITOR>)).push(monitor) };
        1
    }
    let mut all: Vec<HMONITOR> = Vec::new();
    // SAFETY: the callback runs inside this call only.
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(each), &raw mut all as LPARAM) };
    all.into_iter().filter_map(describe).collect()
}

/// How many monitors there are and the space they take together. Next to nothing to ask.
pub(crate) fn outline() -> [i32; 5] {
    [
        SM_CMONITORS,
        SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
        SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN,
    ]
    // SAFETY: only reads numbers.
    .map(|what| unsafe { GetSystemMetrics(what) })
}

fn describe(monitor: HMONITOR) -> Option<MonitorSeen> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let (mut across, mut down) = (96, 96);
    // SAFETY: each writes structs of the size it is told. One that went away since it
    // was listed makes them fail.
    unsafe {
        if GetMonitorInfoW(monitor, (&raw mut info).cast()) == 0 {
            return None;
        }
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut across, &mut down);
    }
    // While there is none, Windows shows one that is on no adapter.
    let mut adapters = devices(null(), 0);
    adapters.find(|adapter| adapter.DeviceName == info.szDevice)?;
    let device = text(&info.szDevice);
    let child = active_child(&info.szDevice);
    let path = child.map(|child| text(&child.DeviceID)).unwrap_or_default();
    let known = child.and_then(|child| identity(&edid(&child.DeviceID)?));
    // One that does not describe itself has the name its driver gives it.
    let named = || Identity {
        model: child.map(|c| text(&c.DeviceString)).unwrap_or_default(),
        ..Default::default()
    };
    let Identity {
        make,
        model,
        serial,
    } = known.unwrap_or_else(named);
    Some(MonitorSeen {
        make,
        model,
        serial,
        // Without a path the device name is all there is to tell two apart.
        path: if path.is_empty() {
            device.clone()
        } else {
            path
        },
        device,
        rect: rect_of(&info.monitorInfo.rcMonitor),
        work: rect_of(&info.monitorInfo.rcWork),
        dpi: across,
    })
}

/// The monitor in use on an adapter. An adapter also lists those it had before, and the
/// first need not be the one that is on.
fn active_child(adapter: &[u16; 32]) -> Option<DISPLAY_DEVICEW> {
    let mut all = devices(adapter.as_ptr(), EDD_GET_DEVICE_INTERFACE_NAME);
    all.find(|child| child.StateFlags & DISPLAY_DEVICE_ACTIVE != 0)
}

/// The monitors of an adapter, or all adapters. The name is null or ends with a zero.
fn devices(of: PCWSTR, flags: u32) -> impl Iterator<Item = DISPLAY_DEVICEW> {
    (0..).map_while(move |at| {
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // SAFETY: see above. Writes one struct of the size it is told.
        let there = unsafe { EnumDisplayDevicesW(of, at, &mut device, flags) };
        (there != 0).then_some(device)
    })
}

/// The description a monitor gave when it was plugged in, which Windows keeps with the
/// device. The interface name leads to the device, and the device to its key, so no path
/// in the registry is put together here.
fn edid(interface: &[u16]) -> Option<Vec<u8>> {
    let mut instance = [0u16; 256];
    let mut size = size_of_val(&instance) as u32;
    let mut data = vec![0u8; 1024];
    let mut length = data.len() as u32;
    let mut kind = 0;
    let mut device = 0;
    let mut key = null_mut();
    // SAFETY: both names end with a zero, every call writes at most as much as it is told
    // there is room for, and the key is closed once it was opened.
    let read = unsafe {
        let named = CM_Get_Device_Interface_PropertyW(
            interface.as_ptr(),
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            instance.as_mut_ptr().cast(),
            &mut size,
            0,
        );
        if named != CR_SUCCESS
            || CM_Locate_DevNodeW(&mut device, instance.as_ptr(), CM_LOCATE_DEVNODE_NORMAL)
                != CR_SUCCESS
            || CM_Open_DevNode_Key(
                device,
                KEY_QUERY_VALUE,
                0,
                RegDisposition_OpenExisting,
                &mut key,
                CM_REGISTRY_HARDWARE,
            ) != CR_SUCCESS
        {
            return None;
        }
        let read = RegQueryValueExW(
            key,
            w!("EDID"),
            null(),
            null_mut(),
            data.as_mut_ptr(),
            &mut length,
        );
        RegCloseKey(key);
        read
    };
    data.truncate(length as usize);
    (read == 0).then_some(data)
}
