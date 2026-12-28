//! Memory, and the page file behind it.

use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

use crate::nt;

#[derive(Clone, Copy, Default, Debug)]
pub struct Memory {
    pub total: u64,
    /// Free, or holding only copies of files that can go at once.
    pub available: u64,
    /// Copies of files, as part of `available`.
    pub cached: Option<u64>,
    pub page_file: u64,
    pub page_file_used: u64,
}

impl Memory {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.available)
    }
}

/// The start of what Windows says of its lists of pages, in pages.
#[repr(C)]
#[derive(Clone, Copy)]
struct Lists {
    zeroed: usize,
    free: usize,
    modified: usize,
    modified_kept: usize,
    bad: usize,
    standby: [usize; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PageFile {
    next: u32,
    total: u32,
    in_use: u32,
    peak: u32,
}

const PAGE: u64 = 4096;

pub fn read() -> Option<Memory> {
    // SAFETY: plain numbers, and the length says which version of the struct it is.
    let status = unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut status) != 0).then_some(status)
    }?;
    let mut buffer = Vec::new();
    let cached = nt::query(nt::MEMORY_LISTS, None, &mut buffer)
        .ok()
        .map(|_| {
            // SAFETY: the answer begins with this struct, and the buffer is longer and aligned.
            let lists = unsafe { *buffer.as_ptr().cast::<Lists>() };
            lists.standby.iter().sum::<usize>() as u64 * PAGE
        });
    let mut memory = Memory {
        total: status.ullTotalPhys,
        available: status.ullAvailPhys,
        cached,
        ..Memory::default()
    };
    buffer.clear();
    if let Ok(length) = nt::query(nt::PAGE_FILES, None, &mut buffer) {
        let mut at = 0;
        while at + size_of::<PageFile>() <= length {
            // SAFETY: records lie inside the answer, and `next` leads to the following one.
            let file = unsafe {
                buffer
                    .as_ptr()
                    .cast::<u8>()
                    .add(at)
                    .cast::<PageFile>()
                    .read_unaligned()
            };
            memory.page_file += u64::from(file.total) * PAGE;
            memory.page_file_used += u64::from(file.in_use) * PAGE;
            if file.next == 0 {
                break;
            }
            at += file.next as usize;
        }
    }
    Some(memory)
}
