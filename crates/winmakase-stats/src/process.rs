//! The programs that run, and what each takes.

use std::collections::HashMap;
use std::time::Instant;

use crate::nt;

/// How Windows tells of one process. Its threads follow, and then the next one.
#[repr(C)]
#[derive(Clone, Copy)]
struct Told {
    next: u32,
    threads: u32,
    own_memory: i64,
    hard_faults: u32,
    most_threads: u32,
    cycles: u64,
    started: i64,
    user: i64,
    kernel: i64,
    name_length: u16,
    name_room: u16,
    name: *const u16,
    priority: i32,
    id: usize,
    parent: usize,
    handles: u32,
    session: u32,
    key: usize,
    virtual_peak: usize,
    virtual_size: usize,
    faults: u32,
    working_peak: usize,
    working: usize,
    quotas: [usize; 4],
    page_file: usize,
    page_file_peak: usize,
    private_pages: usize,
    counts: [i64; 3],
    bytes_read: i64,
    bytes_written: i64,
    bytes_other: i64,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Process {
    pub id: u32,
    pub parent: u32,
    /// With the id it names one process for good, as Windows uses ids again.
    pub started: i64,
    /// The file it runs, without `.exe`.
    pub name: String,
    /// Which sign-in it belongs to.
    pub session: u32,
    /// What only it holds, as the Task Manager counts.
    pub memory: u64,
    /// Percent of all processors together, since the last look.
    pub cpu: f64,
    /// Bytes a second since the last look, of files and of whatever else is read and written the
    /// same way, such as a pipe. Windows tells only an administrator how much was a disk's.
    pub reads: f64,
    pub writes: f64,
    /// Time on a processor since it started, in units of 100 ns.
    pub time: i64,
    /// Bytes read and written since it started.
    bytes: (i64, i64),
}

/// The time and the bytes of one look.
type Before = (i64, (i64, i64));

#[derive(Default)]
pub struct Processes {
    before: HashMap<(u32, i64), Before>,
    at: Option<Instant>,
    buffer: Vec<u64>,
}

/// Every process of the moment, without its share of the processor.
fn all(buffer: &mut Vec<u64>) -> Vec<Process> {
    let Ok(length) = nt::query(nt::PROCESSES, None, buffer) else {
        return Vec::new();
    };
    let (mut found, mut at) = (Vec::new(), 0);
    while at + size_of::<Told>() <= length {
        // SAFETY: records lie inside the answer, each where the one before says. A name is
        // in the same buffer.
        let (told, name) = unsafe {
            let told = buffer
                .as_ptr()
                .cast::<u8>()
                .add(at)
                .cast::<Told>()
                .read_unaligned();
            let name = if told.name.is_null() {
                String::new()
            } else {
                let units =
                    std::slice::from_raw_parts(told.name, usize::from(told.name_length) / 2);
                String::from_utf16_lossy(units)
            };
            (told, name)
        };
        // The first is no program: its time is what nobody used.
        if told.id != 0 {
            let plain = name
                .len()
                .checked_sub(4)
                .filter(|at| name.is_char_boundary(*at));
            let plain = plain.filter(|at| name[*at..].eq_ignore_ascii_case(".exe"));
            found.push(Process {
                id: told.id as u32,
                parent: told.parent as u32,
                started: told.started,
                name: plain.map_or(name.as_str(), |at| &name[..at]).to_owned(),
                session: told.session,
                memory: told.own_memory.max(0) as u64,
                cpu: 0.0,
                reads: 0.0,
                writes: 0.0,
                time: told.user + told.kernel,
                bytes: (told.bytes_read, told.bytes_written),
            });
        }
        if told.next == 0 {
            break;
        }
        at += told.next as usize;
    }
    found
}

/// Every program of the moment, without its share of the processor.
pub fn all_now() -> Vec<Process> {
    all(&mut Vec::new())
}

impl Processes {
    /// `processors` is how many there are, so that all of them busy is 100 percent.
    pub fn read(&mut self, processors: usize) -> Vec<Process> {
        let mut found = all(&mut self.buffer);
        let now = Instant::now();
        let seconds = self
            .at
            .replace(now)
            .map(|at| now.duration_since(at).as_secs_f64());
        let seconds = seconds.unwrap_or(0.0);
        let room = seconds * 1e7 * processors.max(1) as f64;
        for one in &mut found {
            if let Some((time, (read, written))) = self.before.get(&(one.id, one.started))
                && room > 0.0
            {
                one.cpu = ((one.time - time) as f64 / room * 100.0).clamp(0.0, 100.0);
                one.reads = (one.bytes.0 - read) as f64 / seconds;
                one.writes = (one.bytes.1 - written) as f64 / seconds;
            }
        }
        self.before = found
            .iter()
            .map(|one| ((one.id, one.started), (one.time, one.bytes)))
            .collect();
        found
    }

    /// Whether there is nothing yet to compare with.
    pub fn is_cold(&self) -> bool {
        self.at.is_none()
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }
}
