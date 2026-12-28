//! Windows' performance counters, for the few numbers that nothing else has.

use std::ptr::{null, null_mut};

use windows_sys::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW,
};

/// Not cut off at 100 percent (pdh.h).
const PDH_FMT_NOCAP100: u32 = 0x8000;

/// Some counters that are looked at together.
pub struct Counters {
    query: PDH_HQUERY,
    /// None for one that this PC hasn't got.
    counters: Vec<Option<PDH_HCOUNTER>>,
}

// SAFETY: the handles belong to the process, and only one thread at a time has this.
unsafe impl Send for Counters {}

impl Counters {
    /// The paths are the English ones, whatever language Windows speaks.
    pub fn open(paths: &[&str]) -> Result<Self, u32> {
        let mut query = null_mut();
        // SAFETY: the out-pointer is valid.
        let status = unsafe { PdhOpenQueryW(null(), 0, &mut query) };
        if status != 0 {
            return Err(status);
        }
        let mut open = Self {
            query,
            counters: Vec::new(),
        };
        for path in paths {
            let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
            let mut counter = null_mut();
            // SAFETY: the path ends in a zero, and the query is open.
            let status =
                unsafe { PdhAddEnglishCounterW(open.query, path.as_ptr(), 0, &mut counter) };
            open.counters.push((status == 0).then_some(counter));
        }
        Ok(open)
    }

    pub fn look(&mut self) {
        // SAFETY: the query is open. If it fails there are no values to get.
        unsafe { PdhCollectQueryData(self.query) };
    }

    /// The instances of a counter and their values, as of the last look. Nothing for one
    /// that compares two looks, after the first.
    pub fn values(&self, counter: usize) -> Vec<(String, f64)> {
        let (mut length, mut count) = (0, 0);
        let format = PDH_FMT_DOUBLE | PDH_FMT_NOCAP100;
        let Some(counter) = self.counters[counter] else {
            return Vec::new();
        };
        // SAFETY: with no buffer it only says how long one has to be.
        let status = unsafe {
            PdhGetFormattedCounterArrayW(counter, format, &mut length, &mut count, null_mut())
        };
        if status != PDH_MORE_DATA {
            return Vec::new();
        }
        let mut buffer = vec![0_u64; (length as usize).div_ceil(8)];
        let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        // SAFETY: the buffer has the length that was asked for.
        let status = unsafe {
            PdhGetFormattedCounterArrayW(counter, format, &mut length, &mut count, items)
        };
        if status != 0 {
            return Vec::new();
        }
        // SAFETY: Windows filled in this many, and their names lie behind them in the buffer.
        let items = unsafe { std::slice::from_raw_parts(items, count as usize) };
        items
            .iter()
            .filter(|item| item.FmtValue.CStatus <= 1)
            .map(|item| {
                // SAFETY: a name ends in a zero, and the value is the kind that was asked for.
                unsafe {
                    (
                        crate::text_at(item.szName),
                        item.FmtValue.Anonymous.doubleValue,
                    )
                }
            })
            .collect()
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        // SAFETY: closed once.
        unsafe { PdhCloseQuery(self.query) };
    }
}
