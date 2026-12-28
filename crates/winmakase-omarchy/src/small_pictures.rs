//! The small pictures of the shell's picture picker.
//!
//! It shows nothing until those in sight are read, and a wallpaper of four million dots takes
//! a while. Omarchy has them made by vips, once. Here Windows does it.

use std::fs;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR,
    IWICImagingFactory, WICBitmapEncoderNoCache, WICBitmapInterpolationModeFant,
    WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::StructuredStorage::{IPropertyBag2, PROPBAG2};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::{HSTRING, Result, w};
use windows_sys::Win32::Foundation::{LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetThreadDpiAwarenessContext,
};

use crate::{md5, session};

/// What the picker shows of the one in the middle, at a scale of 100 %: its card is 768 by 475
/// (ImagePicker.qml), and cuts off the sides. It reads all that are in sight before it shows
/// any, and a larger one takes longer and looks the same.
const CARD: (u32, u32) = (846, 476);
/// As large as Omarchy makes them, whatever the screen, and as good.
const LARGEST: (u32, u32) = (1536, 864);
const QUALITY: f32 = 0.82;

fn size(dpi: u32) -> (u32, u32) {
    let card = |length: u32| (length * dpi).div_ceil(96);
    if card(CARD.0) < LARGEST.0 {
        (card(CARD.0), card(CARD.1))
    } else {
        LARGEST
    }
}

/// That of the screen with the greatest scale, as the picker can open on each.
fn dpi() -> u32 {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, most: LPARAM) -> i32 {
        let (mut dpi, mut same) = (96, 96);
        // SAFETY: Windows fills in what is ours, and `most` is there until all were asked.
        unsafe {
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            let most = most as *mut u32;
            *most = (*most).max(dpi);
        }
        1
    }
    let mut most = 96;
    // SAFETY: as above. Whoever is not aware of scales is told 96 for every screen.
    unsafe {
        let was = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        EnumDisplayMonitors(null_mut(), null(), Some(each), &raw mut most as LPARAM);
        SetThreadDpiAwarenessContext(was);
    }
    most
}

/// Somebody may be waiting for the list. What is not made by then is shown as it is.
pub const PATIENCE: Duration = Duration::from_secs(1);

fn folder() -> PathBuf {
    session::home().join(".cache/omarchy/image-selector")
}

fn name(picture: &Path) -> String {
    md5::hex(session::posix(picture).as_bytes())
}

/// One for each picture, by its path, and for each size. It is as old as the picture, so one
/// that was changed gets another.
fn place(picture: &Path, size: (u32, u32)) -> PathBuf {
    folder().join(format!("{}-{}.jpg", name(picture), size.1))
}

/// What to show for each of these: its small picture, made now if there is none, or the
/// picture itself where Windows can't make one.
pub fn of(pictures: &[PathBuf], patience: Option<Duration>) -> Vec<PathBuf> {
    let size = size(dpi());
    let small = pictures.iter().map(|picture| place(picture, size));
    let small: Vec<PathBuf> = small.collect();
    let is_there = |at: usize| {
        let changed = |path: &Path| fs::metadata(path).and_then(|file| file.modified()).ok();
        let made = changed(&small[at]);
        made.is_some() && made == changed(&pictures[at])
    };
    let missing: Vec<usize> = (0..pictures.len()).filter(|at| !is_there(*at)).collect();
    if let Some(dir) = missing.first().and_then(|at| small[*at].parent()) {
        let _ = fs::create_dir_all(dir);
    }
    let (began, next) = (Instant::now(), AtomicUsize::new(0));
    let cores = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        for _ in 0..(cores / 2).clamp(1, 4).min(missing.len()) {
            scope.spawn(|| {
                while patience.is_none_or(|patience| began.elapsed() < patience)
                    && let Some(at) = missing.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let _ = make(&pictures[*at], &small[*at], size);
                }
            });
        }
    });
    let shown = small.iter().enumerate().zip(pictures);
    shown
        .map(|((at, small), picture)| if is_there(at) { small } else { picture })
        .cloned()
        .collect()
}

pub fn forget(picture: &Path) {
    let name = name(picture);
    let all = fs::read_dir(folder()).into_iter().flatten().flatten();
    for small in all.filter(|small| small.file_name().to_string_lossy().starts_with(&name)) {
        let _ = fs::remove_file(small.path());
    }
}

fn make(picture: &Path, small: &Path, size: (u32, u32)) -> std::io::Result<()> {
    let new = small.with_extension(format!("{}.new", std::process::id()));
    let done = write(picture, &new, size)
        .map_err(std::io::Error::from)
        .and_then(|()| {
            let changed = fs::metadata(picture)?.modified()?;
            let file = fs::OpenOptions::new().write(true).open(&new)?;
            file.set_modified(changed)?;
            drop(file);
            fs::rename(&new, small)
        });
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    done
}

/// How large the whole becomes, and which part of it is kept: the middle, in the shape of
/// `size`. Nothing is made larger than it is.
fn fitted((width, height): (u32, u32), size: (u32, u32)) -> ((u32, u32), WICRect) {
    let of = |to: u32, from: u32| f64::from(to) / f64::from(from.max(1));
    let times = of(size.0, width).max(of(size.1, height)).min(1.0);
    let scaled = |length: u32| ((f64::from(length) * times).round() as u32).max(1);
    let (width, height) = (scaled(width), scaled(height));
    let (kept_width, kept_height) = (width.min(size.0), height.min(size.1));
    let middle = WICRect {
        X: ((width - kept_width) / 2) as i32,
        Y: ((height - kept_height) / 2) as i32,
        Width: kept_width as i32,
        Height: kept_height as i32,
    };
    ((width, height), middle)
}

fn write(picture: &Path, small: &Path, size: (u32, u32)) -> Result<()> {
    // SAFETY: every object is asked for and used on this thread, and what is passed on lives
    // until the call is over.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let windows: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let from = windows.CreateDecoderFromFilename(
            &HSTRING::from(picture),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = from.GetFrame(0)?;
        let mut whole = (0, 0);
        frame.GetSize(&mut whole.0, &mut whole.1)?;
        let (scaled, middle) = fitted(whole, size);

        let plain = WICConvertBitmapSource(&GUID_WICPixelFormat24bppBGR, &frame)?;
        let scaler = windows.CreateBitmapScaler()?;
        scaler.Initialize(&plain, scaled.0, scaled.1, WICBitmapInterpolationModeFant)?;
        let clipper = windows.CreateBitmapClipper()?;
        clipper.Initialize(&scaler, &middle)?;

        let file = windows.CreateStream()?;
        file.InitializeFromFilename(&HSTRING::from(small), GENERIC_WRITE.0)?;
        let to = windows.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
        to.Initialize(&file, WICBitmapEncoderNoCache)?;
        let mut new = None;
        let mut options: Option<IPropertyBag2> = None;
        to.CreateNewFrame(&mut new, &mut options)?;
        let new = new.ok_or_else(windows::core::Error::empty)?;
        if let Some(options) = &options {
            let quality = PROPBAG2 {
                pstrName: windows::core::PWSTR(w!("ImageQuality").as_ptr().cast_mut()),
                ..Default::default()
            };
            options.Write(1, &quality, &QUALITY.into())?;
        }
        new.Initialize(options.as_ref())?;
        new.SetSize(middle.Width as u32, middle.Height as u32)?;
        let mut format = GUID_WICPixelFormat24bppBGR;
        new.SetPixelFormat(&mut format)?;
        new.WriteSource(&clipper, std::ptr::null())?;
        new.Commit()?;
        to.Commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fills_the_card_at_every_scale_and_is_never_larger_than_omarchys() {
        for scale in [100, 125, 150, 175, 200, 300] {
            let (width, height) = size(96 * scale / 100);
            // The card's height on that screen, as Qt rounds it, up to where Omarchy's ends.
            let card = (475 * scale).div_ceil(100).min(864);
            assert!((card..card + 5).contains(&height), "{scale} %: {height}");
            assert!((width * 9).abs_diff(height * 16) < 32 && width <= 1536);
        }
        assert_eq!(size(192), (1536, 864));
    }

    #[test]
    fn the_middle_is_kept_and_nothing_gets_larger() {
        let kept = |size| {
            let (scaled, middle) = fitted(size, LARGEST);
            (scaled, (middle.X, middle.Y, middle.Width, middle.Height))
        };
        assert_eq!(kept((2560, 1440)), ((1536, 864), (0, 0, 1536, 864)));
        assert_eq!(kept((3840, 1600)), ((2074, 864), (269, 0, 1536, 864)));
        assert_eq!(kept((1440, 2560)), ((1440, 2560), (0, 848, 1440, 864)));
        assert_eq!(kept((640, 480)), ((640, 480), (0, 0, 640, 480)));
    }

    /// A picture as Windows wrote them in 1990: 24 bits a dot, the left half red, the rest blue.
    fn picture(width: u32, height: u32) -> Vec<u8> {
        let row = (width * 3).next_multiple_of(4);
        let mut file = b"BM".to_vec();
        for number in [54 + row * height, 0, 54, 40, width, height, 1 | 24 << 16] {
            file.extend(number.to_le_bytes());
        }
        file.resize(54, 0);
        for _ in 0..height {
            for x in 0..width {
                file.extend(if x < width / 2 {
                    [0, 0, 255]
                } else {
                    [255, 0, 0]
                });
            }
            file.resize(file.len() + (row - width * 3) as usize, 0);
        }
        file
    }

    #[test]
    fn a_small_picture_is_as_old_as_its_picture_and_a_broken_one_has_none() {
        let dir = std::env::temp_dir().join(format!("winmakase-small-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (large, small) = (dir.join("large.bmp"), dir.join("small.jpg"));
        fs::write(&large, picture(2560, 1440)).unwrap();
        make(&large, &small, LARGEST).unwrap();
        let changed = |path: &Path| fs::metadata(path).unwrap().modified().unwrap();
        assert_eq!(changed(&small), changed(&large));
        let made = fs::read(&small).unwrap();
        assert!(made.starts_with(&[0xFF, 0xD8]) && made.len() < 100_000);
        // Its height and width, after the mark that begins the frame.
        let frame = made.windows(2).position(|two| two == [0xFF, 0xC0]).unwrap();
        assert_eq!(made[frame + 5..frame + 9], [0x03, 0x60, 0x06, 0x00]);

        fs::write(&large, "no picture").unwrap();
        fs::remove_file(&small).unwrap();
        assert!(make(&large, &small, LARGEST).is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
