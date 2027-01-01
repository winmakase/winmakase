//! `wl-paste`, as far as Omarchy uses it: what lies on the clipboard, and a
//! program that is run for every new copy, which fills the clipboard history. And
//! the two commands that put an entry of that history back.
//!
//! What a password manager marks as secret does not get past [`read`], whoever
//! asks for it. A secret of our own gets past [`paste`] for one question.

use std::ffi::c_void;
use std::fs;
use std::io::{self, Write as _};
use std::process::Stdio;
use std::ptr::{null, null_mut};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use windows::Win32::System::Com::{STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::Interface as _;
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HBITMAP, ReleaseDC,
};
use windows_sys::Win32::Graphics::GdiPlus as gdi;
use windows_sys::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, CountClipboardFormats, EmptyClipboard,
    GetClipboardData, GetClipboardOwner, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
    OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CopyImage, CreateWindowExW, GetMessageW, HWND_MESSAGE, IMAGE_BITMAP, LR_CREATEDIBSECTION, MSG,
    PostMessageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_CLIPBOARDUPDATE, WM_NULL,
};
use windows_sys::w;

use crate::wallpaper::{PNG, check, with_gdi};
use crate::{Outcome, history, input, launch, out, session, system};

const CF_BITMAP: u32 = 2;
const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;

/// The formats that say "keep this out of any history". The first two say it by
/// being there, the others with a 0 in them. The second is what password managers
/// used before Windows had a history of its own.
const SECRET: [(&str, bool); 4] = [
    ("ExcludeClipboardContentFromMonitorProcessing", false),
    ("Clipboard Viewer Ignore", false),
    ("CanIncludeInClipboardHistory", true),
    ("CanUploadToCloudClipboard", true),
];

/// Beside those marks, on a secret that our own `wl-copy` put there.
const OURS: &str = "Winmakase Secret";

#[derive(Clone, Copy)]
enum Kind {
    Text,
    Picture,
}

enum Copy {
    Secret,
    /// Something else than what was asked for.
    Other,
    Data(Vec<u8>),
}

/// The open clipboard. Nobody else can use it meanwhile, so nothing slow may
/// happen while one of these is alive.
struct Board;

impl Board {
    /// Always with a window, also to read. Two programs that open the clipboard
    /// without one are both let in, and the first then finds nothing in it.
    fn open(window: HWND) -> Result<Self, String> {
        if window.is_null() {
            return Err("no window to open the clipboard with".into());
        }
        for _ in 0..20 {
            // SAFETY: the window is ours.
            if unsafe { OpenClipboard(window) } != 0 {
                return Ok(Self);
            }
            thread::sleep(Duration::from_millis(10));
        }
        Err("another program is using the clipboard".into())
    }

    fn bytes(&self, format: u32) -> Option<Vec<u8>> {
        // SAFETY: the clipboard is open, and what it hands out is only read while
        // it is, for as long as Windows says it is.
        unsafe {
            let data = GetClipboardData(format);
            let start = GlobalLock(data).cast::<u8>();
            if start.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(start, GlobalSize(data)).to_vec();
            GlobalUnlock(data);
            Some(bytes)
        }
    }

    /// A copy of the picture, to be deleted by whoever asked.
    fn bitmap(&self) -> Option<HBITMAP> {
        // SAFETY: the clipboard is open and keeps the original.
        let copy = unsafe {
            CopyImage(
                GetClipboardData(CF_BITMAP),
                IMAGE_BITMAP,
                0,
                0,
                LR_CREATEDIBSECTION,
            )
        };
        (!copy.is_null()).then_some(copy)
    }

    /// Put bytes on the clipboard, which owns them from then on.
    fn put(&self, format: u32, bytes: &[u8]) -> Result<(), String> {
        // SAFETY: the memory is as long as what is written to it, and freed only
        // when the clipboard did not take it.
        unsafe {
            let data = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            let start = GlobalLock(data).cast::<u8>();
            if start.is_null() {
                return Err("no memory for the clipboard".into());
            }
            start.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            GlobalUnlock(data);
            if SetClipboardData(format, data).is_null() {
                let error = io::Error::last_os_error();
                GlobalFree(data);
                return Err(format!("cannot copy: {error}"));
            }
        }
        Ok(())
    }

    /// None means private. Never wait for the owner or register formats while
    /// holding the clipboard. The marks must still belong to this copy.
    fn for_read(window: HWND, sequence: u32, mark: Mark) -> Result<Option<Self>, String> {
        let values = match mark {
            Mark::Secret => return Ok(None),
            Mark::Values(_) if !owner_answers() => return Ok(None),
            Mark::Values(values) => values,
            Mark::None => Vec::new(),
        };
        if number() != sequence {
            return Err("clipboard changed".into());
        }
        let board = Self::open(window)?;
        if number() != sequence {
            return Err("clipboard changed".into());
        }
        if values.iter().any(|&id| !allows(board.bytes(id).as_deref())) {
            return Ok(None);
        }
        Ok(Some(board))
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        // SAFETY: opened by us.
        unsafe { CloseClipboard() };
    }
}

/// A program may announce something and hand it over when asked. Asking one that
/// is busy would keep the clipboard from everybody until it is done.
fn owner_answers() -> bool {
    // SAFETY: a message without a meaning, to a window that may be gone.
    unsafe {
        let owner = GetClipboardOwner();
        owner.is_null()
            || SendMessageTimeoutW(owner, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, 100, null_mut()) != 0
    }
}

fn named(name: &str) -> u32 {
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: the name ends in a NUL.
    unsafe { RegisterClipboardFormatW(name.as_ptr()) }
}

fn has(format: u32) -> bool {
    // SAFETY: a plain question.
    unsafe { IsClipboardFormatAvailable(format) != 0 }
}

/// A mark with a number in it allows the history with anything but 0. One that
/// can't be read allows nothing.
fn allows(mark: Option<&[u8]>) -> bool {
    mark.and_then(|mark| mark.first_chunk())
        .is_some_and(|number| u32::from_le_bytes(*number) != 0)
}

fn utf8(text: &[u8]) -> Vec<u8> {
    let units: Vec<u16> = text
        .as_chunks()
        .0
        .iter()
        .map(|unit| u16::from_le_bytes(*unit))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units).into_bytes()
}

/// An error means that the clipboard is in use.
fn read(kind: Kind, window: HWND, sequence: u32, mark: Mark) -> Result<Copy, String> {
    let png_format = matches!(kind, Kind::Picture).then(|| named("PNG"));
    let Some(board) = Board::for_read(window, sequence, mark)? else {
        return Ok(Copy::Secret);
    };
    let Some(png_format) = png_format else {
        let text = board.bytes(CF_UNICODETEXT);
        drop(board);
        return Ok(text.map_or(Copy::Other, |text| Copy::Data(utf8(&text))));
    };
    if let Some(png) = has(png_format).then(|| board.bytes(png_format)).flatten() {
        return Ok(Copy::Data(png));
    }
    let bitmap = has(CF_BITMAP).then(|| board.bitmap()).flatten();
    drop(board);
    let Some(bitmap) = bitmap else {
        return Ok(Copy::Other);
    };
    let png = with_gdi(|| png(bitmap));
    // SAFETY: our own copy, and nothing uses it any more.
    unsafe { DeleteObject(bitmap) };
    Ok(png.map_or_else(
        |error| {
            eprintln!("wl-paste: {error}");
            Copy::Other
        },
        Copy::Data,
    ))
}

fn png(bitmap: HBITMAP) -> Result<Vec<u8>, String> {
    // SAFETY: GDI+ runs. The picture is made before it is used and freed once,
    // and the stream is as long as it says.
    unsafe {
        let stream = SHCreateMemStream(None).ok_or("no memory for the picture")?;
        let mut picture = null_mut();
        check(gdi::GdipCreateBitmapFromHBITMAP(
            bitmap,
            null_mut(),
            &mut picture,
        ))?;
        let saved = check(gdi::GdipSaveImageToStream(
            picture.cast(),
            stream.as_raw(),
            &PNG,
            null(),
        ));
        gdi::GdipDisposeImage(picture.cast());
        saved?;

        let mut about = STATSTG::default();
        let read = stream.Stat(&mut about, STATFLAG_NONAME).and_then(|()| {
            let mut bytes = vec![0; about.cbSize as usize];
            stream.Seek(0, STREAM_SEEK_SET, None)?;
            stream
                .Read(
                    bytes.as_mut_ptr().cast::<c_void>(),
                    bytes.len() as u32,
                    None,
                )
                .ok()?;
            Ok(bytes)
        });
        read.map_err(|error| error.message())
    }
}

/// Windows counts every change of the clipboard.
fn number() -> u32 {
    // SAFETY: a plain question.
    unsafe { GetClipboardSequenceNumber() }
}

/// Windows can tell us which formats are there without holding up a paste.
fn offered(kind: Kind, available: impl Fn(u32) -> bool, png: impl Fn() -> u32) -> bool {
    match kind {
        Kind::Text => available(CF_UNICODETEXT),
        Kind::Picture => available(png()) || available(CF_BITMAP),
    }
}

enum Mark {
    None,
    Secret,
    Values(Vec<u32>),
}

fn mark(present: impl Fn(&str) -> Option<u32>) -> Mark {
    let mut values = Vec::new();
    for (name, by_value) in SECRET {
        if let Some(id) = present(name) {
            if !by_value {
                return Mark::Secret;
            }
            values.push(id);
        }
    }
    if values.is_empty() {
        Mark::None
    } else {
        Mark::Values(values)
    }
}

fn current_mark() -> Mark {
    mark(|name| {
        let id = named(name);
        has(id).then_some(id)
    })
}

/// None means a newer copy needs its own turn. Some programs add a secret
/// mark late. Check the number on both sides of the unlocked format queries.
fn watched(
    sequence: u32,
    offered: bool,
    number: impl Fn() -> u32,
    mark: impl Fn() -> Mark,
    open: impl FnOnce(Mark) -> Result<Copy, String>,
    open_marks: impl Fn(Mark) -> Result<bool, String>,
) -> Result<Option<Copy>, String> {
    let first = mark();
    if matches!(first, Mark::Secret) {
        return Ok(Some(Copy::Secret));
    }
    let copy = if offered { open(first)? } else { Copy::Other };
    if matches!(copy, Copy::Secret) {
        return Ok(Some(copy));
    }
    thread::sleep(Duration::from_millis(150));
    while number() == sequence {
        let secret = match mark() {
            Mark::None => false,
            Mark::Secret => true,
            // The other watcher has nothing to send or log about this copy.
            Mark::Values(_) if !offered => true,
            values @ Mark::Values(_) => match open_marks(values) {
                Ok(secret) => secret,
                Err(_) => continue,
            },
        };
        return Ok((number() == sequence).then_some(if secret { Copy::Secret } else { copy }));
    }
    Ok(None)
}

/// Only a test sets this, which waits for what it says. It names the file in which the
/// watchers write down when they heard of a copy and what became of it, not what it was.
const LOG: &str = "WINMAKASE_CLIPBOARD_LOG";

fn note(what: &str) {
    let Some(path) = std::env::var_os(LOG) else {
        return;
    };
    let log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(session::to_windows(&path.to_string_lossy()));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    if let Ok(mut log) = log {
        let line = format!("{} {} {what}\n", now.as_millis(), std::process::id());
        let _ = log.write_all(line.as_bytes());
    }
}

/// What Omarchy's own script prints for a copied text. The script starts a dozen
/// programs for it, asks for the clipboard once more, which may have something else
/// by then, and keeps the text in a file meanwhile.
fn omarchys_line(command: &[String], copy: &[u8]) -> Option<String> {
    let [script, kind] = command else {
        return None;
    };
    if kind != "text" || !script.ends_with("/shell/plugins/clipboard/capture.sh") {
        return None;
    }
    let line = if copy.is_empty() {
        json!({"type": "disarm"})
    } else {
        json!({"type": "text", "text": String::from_utf8_lossy(copy)})
    };
    Some(format!("{line}\n"))
}

fn print(bytes: &[u8]) -> io::Result<()> {
    let mut output = io::stdout();
    output.write_all(bytes).and_then(|()| output.flush())
}

fn hand_over(command: &[String], copy: &[u8]) -> io::Result<()> {
    if let Some(line) = omarchys_line(command, copy) {
        let printed = print(line.as_bytes());
        note(&format!("{} bytes printed, {printed:?}", line.len()));
        return printed;
    }
    let started = Instant::now();
    let done = run(command, copy);
    let ms = started.elapsed().as_millis();
    note(&match &done {
        Ok((code, printed)) => {
            format!("program ended with {code:?} after {ms} ms, {printed} bytes printed")
        }
        Err(error) => format!("program failed after {ms} ms: {error}"),
    });
    done.map(drop)
}

/// Run the program with the copy as its input. Omarchy's is a script, which only
/// bash can start.
fn run(command: &[String], copy: &[u8]) -> io::Result<(Option<i32>, usize)> {
    let bash = session::bash().ok_or_else(|| io::Error::other("QS_BASH does not name a bash"))?;
    let mut bash = winmakase_start::quiet(bash);
    winmakase_start::say(&mut bash, ["-c", r#"exec "$0" "$@""#]);
    let mut child = winmakase_start::say(&mut bash, command)
        .env("CLIPBOARD_STATE", "data")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let input = child.stdin.take();
    let ended = thread::scope(|scope| {
        scope.spawn(move || {
            // A program that wants no more of it is free to say so.
            let _ = input.map(|mut input| input.write_all(copy));
        });
        child.wait_with_output()
    })?;
    print(&ended.stdout)?;
    Ok((ended.status.code(), ended.stdout.len()))
}

/// A window that is never on a screen. It hears of changes, and owns what we copy.
fn window() -> HWND {
    // SAFETY: Windows has the class, and nothing is passed along.
    unsafe {
        CreateWindowExW(
            0,
            w!("STATIC"),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null(),
        )
    }
}

/// Run the program for what is copied now and for every new copy, until somebody ends us.
fn watch(kind: Kind, command: Vec<String>) -> Outcome {
    system::ask_after_the_apps(system::Asked::BeforeTheShell);
    // Copies wait here while the program is busy with the one before. If this many
    // wait, some program copies without end, and then a few may be missed.
    let (queue, copies) = mpsc::sync_channel::<Vec<u8>>(16);
    thread::spawn(move || {
        for copy in copies {
            if let Err(error) = hand_over(&command, &copy) {
                eprintln!("wl-paste: {error}");
            }
        }
    });

    let window = window();
    // SAFETY: the window is ours and lives as long as we do.
    if window.is_null() || unsafe { AddClipboardFormatListener(window) } == 0 {
        return Err(format!(
            "cannot listen to the clipboard: {}",
            io::Error::last_os_error()
        ));
    }
    // Windows tells of changes only, and what came before we listened is nobody's then. The
    // shell looks once by itself, but as it starts us, so a copy can fall between the two.
    // SAFETY: a message without anything in it, to our own window.
    unsafe { PostMessageW(window, WM_CLIPBOARDUPDATE, 0, 0) };

    let mut seen = None;
    let mut replaced = 0;
    let mut message = MSG::default();
    // SAFETY: the message is ours to fill.
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
        if message.message != WM_CLIPBOARDUPDATE {
            continue;
        }
        loop {
            // Some programs copy in several steps, each with a message. Reading a
            // moment later keeps out of their way and gives them one entry.
            thread::sleep(Duration::from_millis(50));
            let number = number();
            if seen == Some(number) {
                break;
            }
            if !history::is_kept() {
                seen = Some(number);
                break;
            }
            let available = offered(kind, has, || named("PNG"));
            // SAFETY: a plain question, without opening the clipboard.
            if !available && unsafe { CountClipboardFormats() } == 0 {
                seen = Some(number);
                note(&format!("copy {number} is empty"));
                break;
            }
            let copy = match watched(
                number,
                available,
                self::number,
                current_mark,
                |mark| read(kind, window, number, mark),
                |mark| Board::for_read(window, number, mark).map(|board| board.is_none()),
            ) {
                Ok(Some(copy)) => copy,
                Ok(None) => {
                    replaced += 1;
                    continue;
                }
                Err(_) => {
                    note("the clipboard is in use");
                    continue;
                }
            };
            seen = Some(number);
            match copy {
                // Not even that there was one.
                Copy::Secret => {}
                Copy::Other => note(&format!("copy {number} is something else")),
                Copy::Data(copy) => {
                    let length = copy.len();
                    let sent = queue.try_send(copy).is_ok();
                    note(&format!(
                        "copy {number} has {length} bytes, passed on: {sent}, replaced too soon so far: {replaced}"
                    ));
                }
            }
            break;
        }
    }
    Ok(0)
}

/// A code copied from a notification is one. Omarchy's shell takes it off the clipboard
/// after a minute, but only when it is told that the code is still there.
fn our_secret() -> Result<Option<Vec<u8>>, String> {
    let board = Board::open(window())?;
    let text = has(named(OURS)).then(|| board.bytes(CF_UNICODETEXT));
    Ok(text.flatten().map(|text| utf8(&text)))
}

/// `wl-paste [--list-types | [--type <type>] [--no-newline | --watch <program> ...]]`
pub fn paste(args: &[String]) -> Outcome {
    let mut kind = Kind::Text;
    let mut newline = true;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--list-types" => return list(),
            "--no-newline" => newline = false,
            "--type" => {
                kind = match rest.next().map(String::as_str) {
                    Some("image/png") => Kind::Picture,
                    Some(name) if name.starts_with("text") => Kind::Text,
                    _ => {
                        return Err(
                            "wl-paste: only text and image/png can be asked for here".into()
                        );
                    }
                };
            }
            "--watch" if !rest.as_slice().is_empty() => {
                return watch(kind, rest.cloned().collect());
            }
            _ => return Err(format!("wl-paste: {arg} is not known here")),
        }
    }
    // The words of that question (notifications/Service.qml), which nothing else of
    // Omarchy's asks in. The history has a type in its own.
    if matches!(args, [only] if only == "--no-newline")
        && let Some(secret) = our_secret()?
    {
        let _ = print(&secret);
        return Ok(0);
    }
    // The shell asks once at its start as well, and keeps the answer.
    if !history::is_kept() {
        eprintln!("There is no clipboard history, and no wl-paste without it");
        return Ok(1);
    }
    let Copy::Data(mut copy) = read(kind, window(), number(), current_mark())? else {
        eprintln!("Nothing suitable is copied");
        return Ok(1);
    };
    if newline && matches!(kind, Kind::Text) {
        copy.push(b'\n');
    }
    let _ = print(&copy);
    Ok(0)
}

fn list() -> Outcome {
    let Some(board) = Board::for_read(window(), number(), current_mark())? else {
        // What Linux' password managers put there, and Omarchy looks for.
        out::say("x-kde-passwordManagerHint");
        return Ok(0);
    };
    // SAFETY: a plain question.
    if unsafe { CountClipboardFormats() } == 0 {
        drop(board);
        eprintln!("Nothing is copied");
        return Ok(1);
    }
    drop(board);
    if has(named("PNG")) || has(CF_BITMAP) {
        out::say("image/png");
    }
    if has(CF_UNICODETEXT) {
        out::say("text/plain;charset=utf-8\ntext/plain");
    }
    Ok(0)
}

fn start_over(window: HWND) -> Result<Board, String> {
    let board = Board::open(window)?;
    // SAFETY: the clipboard is open.
    unsafe { EmptyClipboard() };
    Ok(board)
}

/// Copy a text. A secret one gets every mark, so that it can be pasted and no history
/// keeps it, neither Omarchy's nor Windows'.
pub fn copy(text: &str, secret: bool) -> Result<(), String> {
    let units: Vec<u8> = text
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    let board = start_over(window())?;
    if secret {
        for (name, _) in SECRET {
            board.put(named(name), &0_u32.to_le_bytes())?;
        }
        board.put(named(OURS), &[1])?;
    }
    board.put(CF_UNICODETEXT, &units)
}

const PNG_MARK: &[u8] = b"\x89PNG";

/// `wl-copy [--type <type>] [--trim-newline] [--sensitive] [--clear] [text...]`. Without a
/// text it copies what it is sent.
pub fn put_in(args: &[String]) -> Outcome {
    let (mut kind, mut trims, mut secret) = (None, false, false);
    let mut rest = args.iter();
    let mut words: Vec<&str> = Vec::new();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-t" | "--type" => kind = rest.next().map(String::as_str),
            "-n" | "--trim-newline" => trims = true,
            "--sensitive" => secret = true,
            // Windows keeps a copy until the next one, and has no second clipboard for
            // what is marked.
            "-f" | "--foreground" | "-o" | "--paste-once" => {}
            "-s" | "--seat" => drop(rest.next()),
            "-p" | "--primary" => return Ok(0),
            "-c" | "--clear" => {
                if !launch::dry_run("clear the clipboard") {
                    start_over(window())?;
                }
                return Ok(0);
            }
            "--" => words.extend(rest.by_ref().map(String::as_str)),
            option if option.starts_with("--type=") => kind = Some(&option[7..]),
            option if option.starts_with('-') && option.len() > 1 => {
                return Err(format!("wl-copy: {option} is not known here"));
            }
            word => words.push(word),
        }
    }
    let mut copy = words.join(" ").into_bytes();
    if words.is_empty() {
        io::Read::read_to_end(&mut io::stdin(), &mut copy).map_err(|error| error.to_string())?;
    }
    let is_picture = match kind {
        Some(kind) => kind.starts_with("image/"),
        None => copy.starts_with(PNG_MARK),
    };
    let what = if is_picture { "picture" } else { "text" };
    if launch::dry_run(&format!("copy {what}")) {
        return Ok(0);
    }
    if is_picture {
        return copy_picture(&copy).map(|()| 0);
    }
    let mut text = &*String::from_utf8_lossy(&copy);
    if trims {
        text = text.strip_suffix('\n').unwrap_or(text);
    }
    self::copy(text, secret).map(|()| 0)
}

/// The text of one entry in the shell's own clipboard history.
fn entry(index: &str) -> Option<String> {
    let file = session::home().join(".local/state/omarchy/clipboard-history.json");
    let history: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    let entry = history.get(index.parse::<usize>().ok()?)?;
    (entry["type"] == "text").then(|| entry["text"].as_str().map(str::to_owned))?
}

/// `omarchy-clipboard-paste-text [--shift-insert | --universal] [--copy-only]
/// [--history-index <index> | <text>]`
pub fn paste_text(args: &[String]) -> Outcome {
    let (mut keys, mut copy_only, mut index) = (false, false, None);
    let mut rest = args.iter();
    let text = loop {
        match rest.next().map(String::as_str) {
            // Shift+Insert pastes everywhere, in terminals too.
            Some("--shift-insert" | "--universal") => keys = true,
            Some("--copy-only") => copy_only = true,
            Some("--history-index") => index = rest.next(),
            word => break word.map(str::to_owned),
        }
    };
    let text = index.map_or(text, |index| entry(index));
    let Some(text) = text.filter(|text| !text.is_empty()) else {
        return Ok(0);
    };
    if launch::dry_run(&format!("copy text, paste {}", !copy_only)) {
        return Ok(0);
    }
    copy(&text, false)?;
    if copy_only {
        Ok(0)
    } else if index.is_some() {
        input::paste(input::Meant::Before)
    } else if keys {
        input::paste(input::Meant::Now)
    } else {
        input::text(&text)
    }
}

/// `omarchy-clipboard-paste-file [--copy-only] <mime-type> <path>`
pub fn paste_file(args: &[String]) -> Outcome {
    let (copy_only, rest) = match args {
        [flag, rest @ ..] if flag == "--copy-only" => (true, rest),
        _ => (false, args),
    };
    let [mime, path] = rest else {
        return Err("Usage: omarchy-clipboard-paste-file [--copy-only] <mime-type> <path>".into());
    };
    if !mime.starts_with("image/") {
        return Err("omarchy-clipboard-paste-file: only a picture can be copied here".into());
    }
    if launch::dry_run(&format!("copy picture, paste {}", !copy_only)) {
        return Ok(0);
    }
    let bytes = fs::read(session::to_windows(path)).map_err(|error| format!("{path}: {error}"))?;
    copy_picture(&bytes)?;
    if copy_only {
        Ok(0)
    } else {
        input::paste(input::Meant::Before)
    }
}

fn copy_picture(file: &[u8]) -> Result<(), String> {
    let picture = with_gdi(|| bitmap(file))?;
    let pixels = pixels(picture);
    // SAFETY: ours, and nothing uses it any more.
    unsafe { DeleteObject(picture) };
    let pixels = pixels.ok_or("cannot read the picture")?;
    let board = start_over(window())?;
    // Few programs know PNG, but it keeps what is see-through.
    if file.starts_with(PNG_MARK) {
        board.put(named("PNG"), file)?;
    }
    // Pixels and not the bitmap itself, whose memory would go when we end. Windows
    // makes a bitmap of them for whoever wants one.
    board.put(CF_DIB, &pixels)
}

/// The picture as the clipboard wants it: a header, and rows of blue, green and red
/// from the bottom up.
fn pixels(bitmap: HBITMAP) -> Option<Vec<u8>> {
    const HEADER: usize = size_of::<BITMAPINFOHEADER>();
    // SAFETY: the bitmap is there, and the buffer has the size that the header says.
    unsafe {
        let mut about: BITMAP = std::mem::zeroed();
        let size = size_of::<BITMAP>() as i32;
        if GetObjectW(bitmap, size, (&raw mut about).cast()) == 0 {
            return None;
        }
        let row = (about.bmWidth as usize * 3).next_multiple_of(4);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: HEADER as u32,
            biWidth: about.bmWidth,
            biHeight: about.bmHeight,
            biPlanes: 1,
            biBitCount: 24,
            biCompression: BI_RGB,
            ..info.bmiHeader
        };
        let mut bytes = vec![0; HEADER + row * about.bmHeight as usize];
        let screen = GetDC(null_mut());
        let rows = GetDIBits(
            screen,
            bitmap,
            0,
            about.bmHeight as u32,
            bytes[HEADER..].as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(null_mut(), screen);
        let header = (&raw const info.bmiHeader).cast::<u8>();
        bytes[..HEADER].copy_from_slice(std::slice::from_raw_parts(header, HEADER));
        (rows == about.bmHeight).then_some(bytes)
    }
}

/// The picture in a file's bytes.
fn bitmap(file: &[u8]) -> Result<HBITMAP, String> {
    let (mut picture, mut bitmap) = (null_mut(), null_mut());
    // SAFETY: GDI+ runs, the stream has a copy of the bytes and lives until the picture
    // is freed, and the picture is made before it is used and freed once.
    unsafe {
        let stream = SHCreateMemStream(Some(file)).ok_or("no memory for the picture")?;
        check(gdi::GdipCreateBitmapFromStream(
            stream.as_raw(),
            &mut picture,
        ))?;
        let made = check(gdi::GdipCreateHBITMAPFromBitmap(
            picture,
            &mut bitmap,
            0xffff_ffff,
        ));
        gdi::GdipDisposeImage(picture.cast());
        made?;
    }
    Ok(bitmap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_watcher_that_can_use_the_copy_opens_it() {
        const PNG_FORMAT: u32 = 50_000;
        for (format, expected) in [
            (CF_UNICODETEXT, [1, 0]),
            (PNG_FORMAT, [0, 1]),
            (CF_BITMAP, [0, 1]),
        ] {
            let opens = [Kind::Text, Kind::Picture].map(|kind| {
                let mut count = 0;
                let copy = watched(
                    7,
                    offered(kind, |f| f == format, || PNG_FORMAT),
                    || 7,
                    || mark(|_| None),
                    |_| {
                        count += 1;
                        Ok(Copy::Data(vec![1]))
                    },
                    |_| panic!("reopened an unmarked copy"),
                )
                .unwrap();
                assert_eq!(matches!(copy, Some(Copy::Data(_))), count == 1);
                count
            });
            assert_eq!(opens, expected);
        }
    }

    #[test]
    fn a_mark_only_needs_an_extra_open_to_read_its_value() {
        use std::cell::Cell;

        let exclude = "ExcludeClipboardContentFromMonitorProcessing";
        for (name, late, value, expected) in [
            ("Clipboard Viewer Ignore", false, None, 0),
            (exclude, true, None, 1),
            ("CanIncludeInClipboardHistory", false, Some(0u32), 1),
            ("CanUploadToCloudClipboard", true, None, 2),
            ("CanIncludeInClipboardHistory", true, Some(1), 2),
        ] {
            let opens = Cell::new(0);
            let bytes = value.map(u32::to_le_bytes);
            let denied = !allows(bytes.as_ref().map(|n| &n[..]));
            let copy = watched(
                7,
                true,
                || 7,
                || mark(|format| (format == name && (!late || opens.get() > 0)).then_some(1)),
                |first| {
                    opens.set(opens.get() + 1);
                    Ok(if matches!(first, Mark::Values(_)) && denied {
                        Copy::Secret
                    } else {
                        Copy::Data(vec![1])
                    })
                },
                |_| {
                    opens.set(opens.get() + 1);
                    Ok(denied)
                },
            )
            .unwrap()
            .expect("same copy");
            assert_eq!(opens.get(), expected, "{name}");
            assert_eq!(matches!(copy, Copy::Secret), value != Some(1));
        }
    }

    #[test]
    fn a_copy_replaced_during_the_second_look_never_reaches_history() {
        let sequence = std::cell::Cell::new(7);
        let copy = watched(
            7,
            true,
            || sequence.replace(8),
            || Mark::None,
            |_| Ok(Copy::Data(vec![1])),
            |_| panic!("opened a replacement"),
        )
        .unwrap();
        assert!(copy.is_none());
    }

    #[test]
    fn a_text_is_printed_as_omarchys_script_does() {
        let script = "/t/omarchy/shell/plugins/clipboard/capture.sh";
        let line = |kind: &str, copy: &str| {
            omarchys_line(&[script.to_owned(), kind.to_owned()], copy.as_bytes())
        };
        // Recorded from the script itself.
        let recorded = r#"{"type":"text","text":"a \"q\" \\ täxt 日本 😀\r\n\tline two"}"#;
        assert_eq!(
            line("text", "a \"q\" \\ täxt 日本 😀\r\n\tline two").as_deref(),
            Some(format!("{recorded}\n").as_str())
        );
        assert_eq!(
            line("text", "a\x01b\x08c\x0cd\x7fe/f").as_deref(),
            Some("{\"type\":\"text\",\"text\":\"a\\u0001b\\bc\\fd\x7fe/f\"}\n")
        );
        assert_eq!(line("text", "").as_deref(), Some("{\"type\":\"disarm\"}\n"));
        assert_eq!(line("image/png", "x"), None);
    }

    #[test]
    fn a_picture_is_put_back_from_the_bottom_up_in_rows_of_four() {
        // One red pixel over a blue one, as .NET saves it.
        const RED_OVER_BLUE: &[u8] = &[
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x02, 0x08, 0x02, 0x00, 0x00,
            0x00, 0x16, 0xe3, 0x21, 0x70, 0x00, 0x00, 0x00, 0x01, 0x73, 0x52, 0x47, 0x42, 0x00,
            0xae, 0xce, 0x1c, 0xe9, 0x00, 0x00, 0x00, 0x04, 0x67, 0x41, 0x4d, 0x41, 0x00, 0x00,
            0xb1, 0x8f, 0x0b, 0xfc, 0x61, 0x05, 0x00, 0x00, 0x00, 0x09, 0x70, 0x48, 0x59, 0x73,
            0x00, 0x00, 0x0e, 0xc3, 0x00, 0x00, 0x0e, 0xc3, 0x01, 0xc7, 0x6f, 0xa8, 0x64, 0x00,
            0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x18, 0x57, 0x63, 0xf8, 0xcf, 0x00, 0x02,
            0xff, 0x01, 0x08, 0x00, 0x01, 0xff, 0xf6, 0x55, 0x1d, 0x75, 0x00, 0x00, 0x00, 0x00,
            0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ];
        let picture = with_gdi(|| bitmap(RED_OVER_BLUE)).unwrap();
        let bytes = pixels(picture).unwrap();
        assert_eq!(bytes[..4], 40_u32.to_le_bytes());
        assert_eq!(bytes[40..], [255, 0, 0, 0, 0, 0, 255, 0]);
    }

    #[test]
    fn only_a_readable_number_other_than_0_allows_the_history() {
        assert!(allows(Some(&[1, 0, 0, 0])));
        // Windows rounds the size of what is copied up.
        assert!(allows(Some(&[1, 0, 0, 0, 0, 0, 0, 0])));
        assert!(!allows(Some(&[0, 0, 0, 0])));
        assert!(!allows(Some(&[1])));
        assert!(!allows(None));
    }
}
