//! A piece of the screen or the color of one point, chosen with the mouse over a picture
//! that stands still. For Omarchy that is `hyprpicker`, `slurp` and `grim`.
//!
//! Not Windows' Snipping Tool. It leaves the picture on the clipboard, from where it
//! gets into every history, and as it comes also in a file. What is on the picture may be
//! the code for somebody's second factor.

use std::cell::RefCell;
use std::ffi::c_void;
use std::io;
use std::mem::zeroed;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CAPTUREBLT, CreateCompatibleDC,
    CreateDIBSection, CreateFontIndirectW, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE,
    DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, ExcludeClipRect, FrameRect, GdiFlush,
    GetDC, GetMonitorInfoW, GetStockObject, HALFTONE, HBITMAP, HDC, InvalidateRect, LOGFONTW,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, PAINTSTRUCT, ReleaseDC, SRCCOPY,
    SelectObject, SetBkMode, SetBrushOrgEx, SetStretchBltMode, SetTextColor, StretchBlt,
    TRANSPARENT, WHITE_BRUSH,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, SetCapture, VK_ESCAPE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos,
    GetMessageW, GetSystemMetrics, IDC_CROSS, LoadCursorW, MSG, PostMessageW, PostQuitMessage,
    RegisterClassExW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SW_SHOWNOACTIVATE, SetCursor, ShowWindow, WM_CLOSE, WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_HOTKEY,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONDOWN, WM_SETCURSOR,
    WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows_sys::core::PCWSTR;
use windows_sys::w;

const CLASS: PCWSTR = w!("winmakase-region");

/// Blue, green, red and nothing for each point, in rows from the top.
pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

/// A picture that Windows can draw on.
struct Sheet {
    dc: HDC,
    bitmap: HBITMAP,
    pixels: *mut u8,
    width: i32,
    height: i32,
}

impl Sheet {
    fn new(width: i32, height: i32) -> Result<Self, String> {
        // SAFETY: the header describes what is asked for, and both are freed in `drop`.
        unsafe {
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Below zero: from the top.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..info.bmiHeader
            };
            let mut pixels: *mut c_void = null_mut();
            let usage = DIB_RGB_COLORS;
            let bitmap = CreateDIBSection(null_mut(), &info, usage, &mut pixels, null_mut(), 0);
            if bitmap.is_null() {
                return Err(format!("no memory for a picture of {width} by {height}"));
            }
            let dc = CreateCompatibleDC(null_mut());
            SelectObject(dc, bitmap);
            Ok(Self {
                dc,
                bitmap,
                pixels: pixels.cast(),
                width,
                height,
            })
        }
    }

    fn copy(&self, from: HDC, x: i32, y: i32) -> Result<(), String> {
        let (width, height) = (self.width, self.height);
        // SAFETY: both are there. CAPTUREBLT has windows that are partly see-through too.
        let done = unsafe {
            BitBlt(
                self.dc,
                0,
                0,
                width,
                height,
                from,
                x,
                y,
                SRCCOPY | CAPTUREBLT,
            )
        };
        if done == 0 {
            let error = io::Error::last_os_error();
            return Err(format!("no picture of the screen: {error}"));
        }
        Ok(())
    }

    fn pixels(&mut self) -> &mut [u8] {
        let length = self.width as usize * self.height as usize * 4;
        // SAFETY: Windows made the picture this long, and has finished drawing on it.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.pixels, length)
        }
    }

    /// Red, green and blue of a point.
    fn color(&mut self, at: POINT) -> Option<[u8; 3]> {
        if !(0..self.width).contains(&at.x) || !(0..self.height).contains(&at.y) {
            return None;
        }
        let first = (at.y as usize * self.width as usize + at.x as usize) * 4;
        let point = &self.pixels()[first..];
        Some([point[2], point[1], point[0]])
    }

    /// Write a line into the middle of `room`.
    fn write(&mut self, line: &str, mut room: RECT, size: i32, [red, green, blue]: [u8; 3]) {
        let line: Vec<u16> = line.encode_utf16().collect();
        let place = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
        // SAFETY: the text is as long as is said, and the font goes when nothing uses it.
        unsafe {
            let mut about: LOGFONTW = zeroed();
            // Below zero: the height of the letters, without the room above them.
            about.lfHeight = -size;
            for (to, letter) in about.lfFaceName.iter_mut().zip("Consolas".encode_utf16()) {
                *to = letter;
            }
            let font = CreateFontIndirectW(&about);
            let before = SelectObject(self.dc, font);
            SetBkMode(self.dc, TRANSPARENT as i32);
            SetTextColor(self.dc, u32::from_le_bytes([red, green, blue, 0]));
            DrawTextW(self.dc, line.as_ptr(), line.len() as i32, &mut room, place);
            SelectObject(self.dc, before);
            DeleteObject(font);
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        // SAFETY: ours, and in this order nothing uses the picture any more.
        unsafe {
            DeleteDC(self.dc);
            DeleteObject(self.bitmap);
        }
    }
}

/// What was marked.
pub struct Piece(Sheet);

impl Piece {
    pub fn longest_side(&self) -> i32 {
        self.0.width.max(self.0.height)
    }

    /// The picture, that many times as large.
    pub fn picture(&self, times: f64) -> Result<Picture, String> {
        let from = &self.0;
        let sized = |side: i32| ((f64::from(side) * times) as i32).max(1);
        let mut sheet = Sheet::new(sized(from.width), sized(from.height))?;
        let (width, height) = (sheet.width, sheet.height);
        // SAFETY: both are there, and Windows wants the brush set after the mode.
        unsafe {
            SetStretchBltMode(sheet.dc, HALFTONE);
            SetBrushOrgEx(sheet.dc, 0, 0, null_mut());
            let (dc, wide, high) = (from.dc, from.width, from.height);
            StretchBlt(sheet.dc, 0, 0, width, height, dc, 0, 0, wide, high, SRCCOPY);
        }
        Ok(Picture {
            width,
            height,
            pixels: sheet.pixels().to_vec(),
        })
    }
}

/// How many points are seen through the glass from side to side. The one in the middle is
/// the one that is picked.
const SEEN: i32 = 11;

/// The points around the pointer, each as a large square, in a frame of the middle one's
/// color that has its name on it.
struct Glass {
    sheet: Sheet,
    place: RECT,
}

impl Glass {
    /// `monitor` is the one the pointer is on, and `dpi` its scale.
    fn over(screen: &mut Sheet, at: POINT, monitor: RECT, dpi: i32) -> Result<Self, String> {
        let picked = screen.color(at).ok_or("the pointer is off the screen")?;
        let ink = if is_light(picked) { [0; 3] } else { [255; 3] };
        let square = 12 * dpi / 96;
        let (inner, label) = (SEEN * square, 2 * square);
        let (width, height) = (inner + 2 * square, inner + 2 * square + label);
        // The name is below, or above where there is no room.
        let above = at.y - inner / 2 - square;
        let shift = if above + height > monitor.bottom {
            label
        } else {
            0
        };
        let (left, top) = (at.x - width / 2, above - shift);

        let middle = SEEN / 2;
        let seen: Vec<[u8; 3]> = (0..SEEN * SEEN)
            .map(|nth| POINT {
                x: at.x + nth % SEEN - middle,
                y: at.y + nth / SEEN - middle,
            })
            .map(|at| screen.color(at).unwrap_or_default())
            .collect();

        let mut sheet = Sheet::new(width, height)?;
        let all = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        for (point, (x, y)) in sheet.pixels().as_chunks_mut::<4>().0.iter_mut().zip(all) {
            let (across, down) = (x - square, y - square - shift);
            let is_edge = x == 0 || y == 0 || x == width - 1 || y == height - 1;
            let is_seen = (0..inner).contains(&across) && (0..inner).contains(&down);
            let (column, row) = (across / square, down / square);
            let is_line = |at: i32| at % square == 0 || at % square == square - 1;
            let is_mark =
                is_seen && (column, row) == (middle, middle) && (is_line(across) || is_line(down));
            let [red, green, blue] = if is_edge || is_mark {
                ink
            } else if is_seen {
                seen[(row * SEEN + column) as usize]
            } else {
                picked
            };
            *point = [blue, green, red, 0];
        }
        let start = if shift > 0 { 0 } else { inner + square };
        let room = RECT {
            left: 0,
            top: start,
            right: width,
            bottom: start + label + square,
        };
        sheet.write(&name(picked), room, label * 3 / 4, ink);
        Ok(Self {
            sheet,
            place: RECT {
                left,
                top,
                right: left + width,
                bottom: top + height,
            },
        })
    }
}

fn is_light([red, green, blue]: [u8; 3]) -> bool {
    3 * u32::from(red) + 6 * u32::from(green) + u32::from(blue) > 1280
}

/// As `hyprpicker` writes a color.
fn name([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

enum Way {
    /// A piece of the screen is asked for. This is the screen, darker, for all around it.
    Piece(Sheet),
    /// A single point is.
    Point(Option<Glass>),
}

struct Marking {
    screen: Sheet,
    /// Where the picture's first point is among all monitors.
    origin: POINT,
    way: Way,
    from: Option<POINT>,
    to: POINT,
}

impl Marking {
    /// The pointer is here now.
    fn go(&mut self, to: POINT) {
        self.to = to;
        if let Way::Point(glass) = &mut self.way {
            let (monitor, dpi) = monitor(self.origin, to);
            *glass = Glass::over(&mut self.screen, to, monitor, dpi).ok();
        }
    }

    fn area(&self) -> Option<RECT> {
        let (from, to) = (self.from?, self.to);
        Some(RECT {
            left: from.x.min(to.x).max(0),
            top: from.y.min(to.y).max(0),
            right: from.x.max(to.x).min(self.screen.width),
            bottom: from.y.max(to.y).min(self.screen.height),
        })
    }

    /// Have the window drawn again where something lies over the screen.
    fn redraw(&self, window: HWND) {
        let part = match &self.way {
            Way::Piece(_) => self.area().map(around),
            Way::Point(glass) => glass.as_ref().map(|glass| glass.place),
        };
        if let Some(part) = part {
            // SAFETY: the window is ours.
            unsafe { InvalidateRect(window, &part, 0) };
        }
    }

    fn draw(&self, dc: HDC, part: RECT) {
        let copy = |from: &Sheet, area: RECT| {
            let (width, height) = (area.right - area.left, area.bottom - area.top);
            let (x, y) = (area.left, area.top);
            // SAFETY: both are there, and Windows cuts off what is outside.
            unsafe { BitBlt(dc, x, y, width, height, from.dc, x, y, SRCCOPY) };
        };
        match &self.way {
            Way::Piece(dimmed) => {
                copy(dimmed, part);
                if let Some(area) = self.area() {
                    // SAFETY: Windows has the brush.
                    unsafe { FrameRect(dc, &around(area), GetStockObject(WHITE_BRUSH)) };
                    copy(&self.screen, area);
                }
            }
            Way::Point(glass) => {
                if let Some(Glass { sheet, place }) = glass {
                    let (x, y, width, height) = (place.left, place.top, sheet.width, sheet.height);
                    // SAFETY: both are there. No point is drawn twice, or it would flicker.
                    unsafe {
                        BitBlt(dc, x, y, width, height, sheet.dc, 0, 0, SRCCOPY);
                        ExcludeClipRect(dc, x, y, place.right, place.bottom);
                    }
                }
                copy(&self.screen, part);
            }
        }
    }
}

/// The monitor a point of the picture is on, as a part of the picture, and its scale.
fn monitor(origin: POINT, at: POINT) -> (RECT, i32) {
    let at = POINT {
        x: at.x + origin.x,
        y: at.y + origin.y,
    };
    let (mut dpi, mut same) = (96, 96);
    // SAFETY: Windows fills in what is ours, and the structure says how long it is.
    let area = unsafe {
        let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        let mut about: MONITORINFO = zeroed();
        about.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut about);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        about.rcMonitor
    };
    let part = RECT {
        left: area.left - origin.x,
        top: area.top - origin.y,
        right: area.right - origin.x,
        bottom: area.bottom - origin.y,
    };
    (part, dpi as i32)
}

/// With the line that goes around it.
fn around(area: RECT) -> RECT {
    RECT {
        left: area.left - 1,
        top: area.top - 1,
        right: area.right + 1,
        bottom: area.bottom + 1,
    }
}

thread_local! {
    static MARKING: RefCell<Option<Marking>> = const { RefCell::new(None) };
}

/// Windows calls this again while it does some of what is asked for here, so the marking
/// is only borrowed where that cannot happen, or shared.
unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wide: WPARAM,
    long: LPARAM,
) -> LRESULT {
    let place = POINT {
        x: i32::from(long as i16),
        y: i32::from((long >> 16) as i16),
    };
    let change = |change: &dyn Fn(&mut Marking)| {
        MARKING.with_borrow_mut(|marking| {
            if let Some(marking) = marking {
                marking.redraw(window);
                change(marking);
                marking.redraw(window);
            }
        });
    };
    let begun =
        || MARKING.with_borrow(|marking| marking.as_ref().is_some_and(|it| it.from.is_some()));
    let is_point = || {
        MARKING.with_borrow(|marking| {
            marking
                .as_ref()
                .is_some_and(|it| matches!(it.way, Way::Point(_)))
        })
    };
    // SAFETY: called by Windows with a window of ours, on the thread that made it.
    unsafe {
        match message {
            WM_LBUTTONDOWN => {
                SetCapture(window);
                change(&|marking| {
                    marking.from = Some(place);
                    marking.go(place);
                });
            }
            WM_MOUSEMOVE => change(&|marking| marking.go(place)),
            // The glass is where the pointer would be.
            WM_SETCURSOR if is_point() => {
                SetCursor(null_mut());
                return 1;
            }
            // The button may have gone down before this window was there.
            WM_LBUTTONUP if begun() => {
                change(&|marking| marking.go(place));
                PostQuitMessage(1);
            }
            WM_HOTKEY | WM_RBUTTONDOWN | WM_DISPLAYCHANGE | WM_CLOSE => PostQuitMessage(0),
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = zeroed();
                let dc = BeginPaint(window, &mut paint);
                MARKING.with_borrow(|marking| {
                    if let Some(marking) = marking {
                        marking.draw(dc, paint.rcPaint);
                    }
                });
                EndPaint(window, &paint);
            }
            WM_ERASEBKGND => return 1,
            _ => return DefWindowProcW(window, message, wide, long),
        }
    }
    0
}

/// The window of a program that asks for something here already.
fn asking() -> Option<HWND> {
    // SAFETY: the name ends with a zero.
    let window = unsafe { FindWindowW(CLASS, null()) };
    (!window.is_null()).then_some(window)
}

/// Have a piece of the screen marked. Nothing, if the user leaves it with Escape, the
/// right button or a mere click.
pub fn pick() -> Result<Option<Piece>, String> {
    if asking().is_some() {
        return Ok(None);
    }
    let marking = mark(|screen| {
        let mut dimmed = Sheet::new(screen.width, screen.height)?;
        dimmed.copy(screen.dc, 0, 0)?;
        dimmed.pixels().iter_mut().for_each(|part| *part /= 2);
        Ok(Way::Piece(dimmed))
    })?;
    let Some((marking, area)) = marking.and_then(|it| it.area().map(|area| (it, area))) else {
        return Ok(None);
    };
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    if width < 4 || height < 4 {
        return Ok(None);
    }
    let piece = Sheet::new(width, height)?;
    piece.copy(marking.screen.dc, area.left, area.top)?;
    Ok(Some(Piece(piece)))
}

/// Have a point of the screen picked, for its color as `#RRGGBB`. Nothing, if the user
/// leaves it. Asked for once more, the first one goes away, as Omarchy has it.
pub fn point() -> Result<Option<String>, String> {
    if let Some(window) = asking() {
        // SAFETY: a plain message, and no harm if the window has gone meanwhile.
        unsafe { PostMessageW(window, WM_CLOSE, 0, 0) };
        return Ok(None);
    }
    let marking = mark(|_| Ok(Way::Point(None)))?;
    Ok(marking.and_then(|mut it| it.screen.color(it.to)).map(name))
}

/// Show the screen as it is now, and let the user do something on it. Nothing, if he
/// leaves it.
fn mark(way: impl FnOnce(&Sheet) -> Result<Way, String>) -> Result<Option<Marking>, String> {
    // SAFETY: plain questions. From here on this thread counts in real points, whatever a
    // monitor's scale is.
    let (x, y, width, height) = unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // The menu that asked for this has just closed, and is in sight until Windows
        // has drawn the screen without it.
        DwmFlush();
        DwmFlush();
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    let screen = Sheet::new(width, height)?;
    let mut pointer = POINT { x, y };
    // SAFETY: the whole desktop's, and given back.
    unsafe {
        let desktop = GetDC(null_mut());
        let copied = screen.copy(desktop, x, y);
        ReleaseDC(null_mut(), desktop);
        copied?;
        GetCursorPos(&mut pointer);
    }
    let mut marking = Marking {
        way: way(&screen)?,
        screen,
        origin: POINT { x, y },
        from: None,
        to: POINT { x: 0, y: 0 },
    };
    marking.go(POINT {
        x: pointer.x - x,
        y: pointer.y - y,
    });
    MARKING.set(Some(marking));

    // SAFETY: the class and the window are made as Windows asks for them, and used on
    // this thread alone. The window is gone before what it draws is.
    let marked = unsafe {
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(on_message),
            hCursor: LoadCursorW(null_mut(), IDC_CROSS),
            lpszClassName: CLASS,
            ..zeroed()
        };
        RegisterClassExW(&class);
        // It never takes the keyboard from the window the user is in, so that Escape
        // has to come as a hot key.
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            null(),
            WS_POPUP,
            x,
            y,
            width,
            height,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        if window.is_null() {
            return Err(format!("no window: {}", io::Error::last_os_error()));
        }
        RegisterHotKey(window, 1, 0, u32::from(VK_ESCAPE));
        ShowWindow(window, SW_SHOWNOACTIVATE);
        let mut message: MSG = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
        DestroyWindow(window);
        message.wParam == 1
    };
    Ok(MARKING.take().filter(|_| marked))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture in memory, 40 points wide and 60 high.
    fn screen() -> Sheet {
        let mut screen = Sheet::new(40, 60).unwrap();
        for (nth, point) in screen
            .pixels()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            // Blue is the column and green the row.
            *point = [(nth % 40) as u8, (nth / 40) as u8, 200, 0];
        }
        screen
    }

    #[test]
    fn what_the_glass_has_in_the_middle_is_what_is_picked() {
        let mut screen = screen();
        let monitor = RECT {
            left: 0,
            top: 0,
            right: 40,
            bottom: 400,
        };
        for (at, below) in [
            ((7, 9), true),
            ((39, 59), true),
            ((0, 0), true),
            ((7, 9), false),
        ] {
            let at = POINT { x: at.0, y: at.1 };
            let monitor = RECT {
                bottom: if below { 400 } else { 60 },
                ..monitor
            };
            let mut glass = Glass::over(&mut screen, at, monitor, 96).unwrap();
            // Where the pointer is on the screen, and one of the glass's squares beside it.
            let (x, y) = (at.x - glass.place.left, at.y - glass.place.top);
            let color = [200, at.y as u8, at.x as u8];
            assert_eq!(glass.sheet.color(POINT { x, y }), Some(color));
            let left = glass.sheet.color(POINT { x: x - 12, y });
            let expected = if at.x == 0 {
                [0; 3]
            } else {
                [200, at.y as u8, at.x as u8 - 1]
            };
            assert_eq!(left, Some(expected));
        }
        assert_eq!(name([1, 171, 255]), "#01ABFF");
    }
}
