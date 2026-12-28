//! Devices, by what they can do, and what Windows knows of them without asking them.

use std::ptr::null;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_DevNode_PropertyW,
    CM_Get_Device_Interface_List_SizeW, CM_Get_Device_Interface_ListW,
    CM_Get_Device_Interface_PropertyW, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW,
};
use windows_sys::Win32::Foundation::DEVPROPKEY;
use windows_sys::Win32::System::Power::{CM_POWER_DATA, PowerDeviceD0};
use windows_sys::core::GUID;

// devpkey.h
const fn key(pid: u32) -> DEVPROPKEY {
    DEVPROPKEY {
        fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
        pid,
    }
}
const BUS: DEVPROPKEY = key(23);
const ADDRESS: DEVPROPKEY = key(30);
const POWER: DEVPROPKEY = key(32);
const INSTANCE: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x78c34fc8_104a_4aca_9ea4_524d52996e57),
    pid: 256,
};

/// The paths of the devices of a kind that are there.
pub fn paths(kind: &GUID) -> Vec<String> {
    let mut length = 0;
    // SAFETY: the out-pointer is valid.
    let status = unsafe {
        CM_Get_Device_Interface_List_SizeW(
            &mut length,
            kind,
            null(),
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    };
    if status != 0 || length < 2 {
        return Vec::new();
    }
    let mut names = vec![0_u16; length as usize];
    // SAFETY: the buffer is as long as Windows is told.
    let status = unsafe {
        CM_Get_Device_Interface_ListW(
            kind,
            null(),
            names.as_mut_ptr(),
            length,
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    };
    if status != 0 {
        return Vec::new();
    }
    let names = names
        .split(|unit| *unit == 0)
        .filter(|name| !name.is_empty());
    names.map(String::from_utf16_lossy).collect()
}

fn property<T: Default>(device: u32, key: &DEVPROPKEY) -> Option<T> {
    let (mut value, mut kind, mut length) = (T::default(), 0, size_of::<T>() as u32);
    // SAFETY: the value is plain data, as long as Windows is told.
    let status = unsafe {
        let value = (&raw mut value).cast();
        CM_Get_DevNode_PropertyW(device, key, &mut kind, value, &mut length, 0)
    };
    (status == 0).then_some(value)
}

fn node(path: &str) -> Option<u32> {
    let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let (mut name, mut kind) = ([0_u16; 256], 0);
    let mut length = size_of_val(&name) as u32;
    let mut node = 0;
    // SAFETY: the path ends in a zero, the buffer is as long as Windows is told, and what
    // comes back in it ends in a zero.
    let status = unsafe {
        let name_at = name.as_mut_ptr().cast();
        CM_Get_Device_Interface_PropertyW(
            path.as_ptr(),
            &INSTANCE,
            &mut kind,
            name_at,
            &mut length,
            0,
        )
    };
    if status != 0 {
        return None;
    }
    // SAFETY: as above.
    let status = unsafe { CM_Locate_DevNodeW(&mut node, name.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
    (status == 0).then_some(node)
}

/// The device of a kind at a place on the PCI bus.
pub fn on_the_bus(kind: &GUID, bus: u32, device: u32, function: u32) -> Option<u32> {
    let nodes = paths(kind);
    nodes.iter().filter_map(|path| node(path)).find(|node| {
        property(*node, &BUS) == Some(bus)
            && property(*node, &ADDRESS) == Some(device << 16 | function)
    })
}

/// Whether a device is switched off to save power. Asking this doesn't wake it.
pub fn asleep(device: u32) -> bool {
    let told: Option<CM_POWER_DATA> = property(device, &POWER);
    told.is_some_and(|told| told.PD_MostRecentPowerState > PowerDeviceD0)
}
