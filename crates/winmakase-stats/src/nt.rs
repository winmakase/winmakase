//! The questions Windows answers in one call for the whole system.

use std::ffi::c_void;

pub const PROCESSOR_PERFORMANCE: i32 = 8;
pub const PROCESSES: i32 = 5;
pub const PAGE_FILES: i32 = 18;
pub const MEMORY_LISTS: i32 = 80;

const TOO_SHORT: i32 = 0xC000_0004_u32 as i32;

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    fn NtQuerySystemInformation(
        class: i32,
        buffer: *mut c_void,
        length: u32,
        needed: *mut u32,
    ) -> i32;
    fn NtQuerySystemInformationEx(
        class: i32,
        input: *const c_void,
        input_length: u32,
        buffer: *mut c_void,
        length: u32,
        needed: *mut u32,
    ) -> i32;
}

/// Asks until the buffer is long enough, and says how many bytes the answer has.
/// `group` is the processor group it is about, for what is told by group.
pub fn query(class: i32, group: Option<u16>, buffer: &mut Vec<u64>) -> Result<usize, i32> {
    if buffer.is_empty() {
        buffer.resize(512, 0);
    }
    loop {
        let (mut needed, length) = (0, size_of_val(&buffer[..]) as u32);
        let into = buffer.as_mut_ptr().cast();
        // SAFETY: the buffer is as long as Windows is told and aligned for what it holds.
        let status = unsafe {
            match &group {
                Some(group) => NtQuerySystemInformationEx(
                    class,
                    std::ptr::from_ref(group).cast(),
                    size_of::<u16>() as u32,
                    into,
                    length,
                    &mut needed,
                ),
                None => NtQuerySystemInformation(class, into, length, &mut needed),
            }
        };
        match status {
            // Processes start between the two calls.
            TOO_SHORT if length < 64 << 20 => {
                let bytes = (needed.max(length) as usize) * 5 / 4;
                buffer.resize(bytes.div_ceil(8), 0);
            }
            0.. => return Ok(needed as usize),
            failed => return Err(failed),
        }
    }
}
