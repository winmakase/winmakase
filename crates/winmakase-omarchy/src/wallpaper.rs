//! A wallpaper for a theme that has none: Omarchy's mark on the theme's own
//! background, as `omarchy-theme-bg-generate` draws it with ImageMagick.

use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Graphics::GdiPlus as gdi;
use windows_sys::core::GUID;

use crate::palette::Colors;
use crate::session;

const WIDTH: i32 = 3840;
const HEIGHT: i32 = 2160;
/// The mark's place in Omarchy's own font.
const MARK: u16 = 0xe900;
pub const PNG: GUID = GUID::from_u128(0x557c_f406_1a04_11d3_9a73_0000_f81e_f32e);
const UNIT_PIXEL: i32 = 2;
const CENTER: i32 = 1;
const ANTIALIAS: i32 = 4;

fn argb(color: &str) -> Option<u32> {
    let digits = color.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    Some(0xff00_0000 | u32::from_str_radix(digits, 16).ok()?)
}

pub fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt as _;
    path.as_os_str().encode_wide().chain([0]).collect()
}

pub fn check(status: gdi::Status) -> Result<(), String> {
    if status == gdi::Ok {
        Ok(())
    } else {
        Err(format!("could not draw the picture (GDI+ status {status})"))
    }
}

/// Do something with GDI+, which wants to be started and stopped.
pub fn with_gdi<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let mut token = 0;
    let input = gdi::GdiplusStartupInput {
        GdiplusVersion: 1,
        DebugEventCallback: 0,
        SuppressBackgroundThread: 0,
        SuppressExternalCodecs: 0,
    };
    // SAFETY: a plain start, and the stop that belongs to it.
    unsafe {
        check(gdi::GdiplusStartup(&mut token, &input, null_mut()))?;
        let done = work();
        gdi::GdiplusShutdown(token);
        done
    }
}

pub fn draw(colors: &Colors, target: &Path) -> Result<(), String> {
    let color = |name: &str| {
        colors
            .get(name)
            .and_then(|color| argb(color))
            .ok_or_else(|| format!("the theme has no {name} colour"))
    };
    let (background, accent) = (color("background")?, color("accent")?);
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    }
    let font = session::omarchy_dir()
        .ok_or("OMARCHY_PATH is not set")?
        .join("default/fonts/omarchy/omarchy.ttf");
    let (font, target) = (wide(&font), wide(target));

    // SAFETY: GDI+ runs, and both names end in a NUL.
    with_gdi(|| unsafe { paint(background, accent, &font, &target) })
}

/// # Safety
/// GDI+ must be running, and both names must end in a NUL.
unsafe fn paint(background: u32, accent: u32, font: &[u16], target: &[u16]) -> Result<(), String> {
    let mut bitmap = null_mut();
    let mut canvas = null_mut();
    let mut brush = null_mut();
    let mut fonts = null_mut();
    let mut family = null_mut();
    let mut mark = null_mut();
    let mut format = null_mut();
    const PIXEL_FORMAT_24BPP_RGB: i32 = 0x0002_1808;
    // SAFETY: each object is made before it is used and freed once at the end;
    // the free functions accept the null a failed step leaves behind.
    unsafe {
        let drawn = (|| {
            check(gdi::GdipCreateBitmapFromScan0(
                WIDTH,
                HEIGHT,
                0,
                PIXEL_FORMAT_24BPP_RGB,
                null(),
                &mut bitmap,
            ))?;
            check(gdi::GdipGetImageGraphicsContext(bitmap.cast(), &mut canvas))?;
            check(gdi::GdipGraphicsClear(canvas, background))?;
            check(gdi::GdipSetTextRenderingHint(canvas, ANTIALIAS))?;
            check(gdi::GdipCreateSolidFill(accent, &mut brush))?;
            check(gdi::GdipNewPrivateFontCollection(&mut fonts))?;
            check(gdi::GdipPrivateAddFontFile(fonts, font.as_ptr()))?;
            let mut found = 0;
            check(gdi::GdipGetFontCollectionFamilyList(
                fonts,
                1,
                &mut family,
                &mut found,
            ))?;
            check(gdi::GdipCreateFont(family, 432.0, 0, UNIT_PIXEL, &mut mark))?;
            check(gdi::GdipCreateStringFormat(0, 0, &mut format))?;
            check(gdi::GdipSetStringFormatAlign(format, CENTER))?;
            check(gdi::GdipSetStringFormatLineAlign(format, CENTER))?;
            let everywhere = gdi::RectF {
                X: 0.0,
                Y: 0.0,
                Width: WIDTH as f32,
                Height: HEIGHT as f32,
            };
            check(gdi::GdipDrawString(
                canvas,
                [MARK].as_ptr(),
                1,
                mark,
                &everywhere,
                format,
                brush.cast(),
            ))?;
            check(gdi::GdipSaveImageToFile(
                bitmap.cast(),
                target.as_ptr(),
                &PNG,
                null(),
            ))
        })();
        gdi::GdipDeleteStringFormat(format);
        gdi::GdipDeleteFont(mark);
        gdi::GdipDeletePrivateFontCollection(&mut fonts);
        gdi::GdipDeleteBrush(brush.cast());
        gdi::GdipDeleteGraphics(canvas);
        gdi::GdipDisposeImage(bitmap.cast());
        drawn
    }
}
