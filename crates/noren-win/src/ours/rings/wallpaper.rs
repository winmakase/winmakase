//! One picture per tile layer. Moving a border only changes the clip. The
//! wallpaper link is replaced even when a change doesn't reload the theme.

use std::fs;
use std::io::Read;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::UI::Composition::*;
use windows::Win32::Foundation::{GENERIC_READ, HMODULE, POINT};
use windows::Win32::Graphics::Direct2D::{Common::*, *};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::WinRT::{
    Composition::{ICompositionDrawingSurfaceInterop, ICompositorInterop},
    RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize,
};
use windows::core::{Interface, PCWSTR, Result};
use windows_numerics::Vector2;
use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FindCloseChangeNotification,
    FindFirstChangeNotificationW, FindNextChangeNotification,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects,
};

pub(super) struct Wallpaper {
    pub brush: CompositionSurfaceBrush,
    stop: Arc<OwnedHandle>,
}

impl Wallpaper {
    pub fn new(c: &Compositor, width: i32, height: i32) -> Result<Self> {
        let brush = c.CreateSurfaceBrush()?;
        brush.SetStretch(CompositionStretch::Fill)?;
        // SAFETY: unnamed event, owned until both the hand and the reader let go.
        let stop = unsafe {
            let event = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
            if event.is_null() {
                return Err(windows::core::Error::from_win32());
            }
            Arc::new(OwnedHandle::from_raw_handle(event))
        };
        let paper = Self {
            brush: brush.clone(),
            stop: stop.clone(),
        };
        let c = c.clone();
        std::thread::Builder::new()
            .name("wallpaper".into())
            .spawn(move || {
                // SAFETY: a fresh worker. Release the composition objects before leaving its apartment.
                unsafe {
                    if RoInitialize(RO_INIT_MULTITHREADED).is_ok() {
                        watch(c, brush, width, height, &stop);
                        RoUninitialize();
                    }
                }
            })
            .map_err(|_| windows::core::Error::from_win32())?;
        Ok(paper)
    }
}

impl Drop for Wallpaper {
    fn drop(&mut self) {
        // SAFETY: our shared event. The hand never waits for file or graphics work.
        unsafe {
            SetEvent(self.stop.as_raw_handle());
        }
    }
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn native(path: String) -> PathBuf {
    winmakase_paths::to_windows(&path).unwrap_or(path).into()
}

fn background(folder: &Path) -> Option<(PathBuf, SystemTime, u64)> {
    let link = folder.join("background");
    let target = if let Ok(target) = fs::read_link(&link) {
        target
    } else {
        let mut data = Vec::new();
        fs::File::open(link)
            .ok()?
            .take(65536)
            .read_to_end(&mut data)
            .ok()?;
        native(winmakase_paths::msys_target(&data)?)
    };
    let file = folder.join(target);
    let info = file.metadata().ok()?;
    Some((file, info.modified().ok()?, info.len()))
}

fn failed(operation: &str, error: &windows::core::Error) {
    if let Some(warn) = crate::WALLPAPER_WARNING.get() {
        let code = error.code().0 as u32;
        warn(&format!("wallpaper {operation} failed 0x{code:08X}"));
    }
}

fn watch(
    c: Compositor,
    brush: CompositionSurfaceBrush,
    width: i32,
    height: i32,
    stop: &OwnedHandle,
) {
    let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) else {
        return;
    };
    let folder = native(home).join(".local/state/omarchy/current");
    // SAFETY: arm before reading to cover a replacement during decode. The
    // notification belongs to this thread until FindCloseChangeNotification.
    unsafe {
        let changed = FindFirstChangeNotificationW(
            wide(&folder).as_ptr(),
            0,
            FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE,
        );
        if changed == INVALID_HANDLE_VALUE {
            return;
        }
        let events = [stop.as_raw_handle(), changed];
        let mut last = None;
        loop {
            let now = background(&folder);
            if now != last {
                let surface = now.as_ref().and_then(|(file, ..)| {
                    picture(&c, file, width, height)
                        .inspect_err(|error| failed("picture", error))
                        .ok()
                });
                let applied = match &surface {
                    Some(surface) => brush.SetSurface(surface),
                    None => brush.SetSurface(None::<&ICompositionSurface>),
                };
                // Cache only what the brush shows. Clearing after a failed read
                // leaves the same picture eligible on the next notification.
                match applied {
                    Ok(()) => last = surface.and(now),
                    Err(error) => failed("SetSurface", &error),
                }
            }
            if WaitForMultipleObjects(2, events.as_ptr(), 0, INFINITE) != WAIT_OBJECT_0 + 1
                || FindNextChangeNotification(changed) == 0
            {
                break;
            }
        }
        FindCloseChangeNotification(changed);
    }
}

/// Match the shell's centred PreserveAspectCrop. A Gaussian this wide needs
/// little resolution. At quarter scale a 4K monitor keeps a 2 MiB picture.
fn crop(w: u32, h: u32, width: i32, height: i32) -> WICRect {
    let scale = (w as f64 / width as f64).min(h as f64 / height as f64);
    let cw = (width as f64 * scale).round().max(1.) as i32;
    let ch = (height as f64 * scale).round().max(1.) as i32;
    WICRect {
        X: (w as i32 - cw) / 2,
        Y: (h as i32 - ch) / 2,
        Width: cw,
        Height: ch,
    }
}

fn picture(
    c: &Compositor,
    path: &Path,
    width: i32,
    height: i32,
) -> Result<CompositionDrawingSurface> {
    // SAFETY: the worker is in the MTA. WIC reads a terminated path and
    // retains its own references to each stage until the bitmap is copied.
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = wic.CreateDecoderFromFilename(
            PCWSTR(wide(path).as_ptr()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnLoad,
        )?;
        let frame = decoder.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        let clip = wic.CreateBitmapClipper()?;
        clip.Initialize(&frame, &crop(w, h, width, height))?;
        let scaler = wic.CreateBitmapScaler()?;
        let (x, y) = ((width as u32).div_ceil(4), (height as u32).div_ceil(4));
        scaler.Initialize(&clip, x, y, WICBitmapInterpolationModeFant)?;
        let pixels = wic.CreateFormatConverter()?;
        pixels.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.,
            WICBitmapPaletteTypeCustom,
        )?;

        let device = |kind| -> Result<IDXGIDevice> {
            let mut output = None;
            D3D11CreateDevice(
                None,
                kind,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut output),
                None,
                None,
            )?;
            output.unwrap().cast()
        };
        let dxgi = device(D3D_DRIVER_TYPE_WARP)?;
        let d2d = D2D1CreateDevice(&dxgi, None)?;
        let graphics = c.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d2d)?;
        let surface = graphics.CreateDrawingSurface(
            Size {
                Width: x as f32,
                Height: y as f32,
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )?;
        let draw: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let mut offset = POINT::default();
        let dc: ID2D1DeviceContext = draw.BeginDraw(None, &mut offset)?;
        let painted = (|| -> Result<()> {
            let bitmap = dc.CreateBitmapFromWicBitmap(&pixels, None)?;
            let blur = dc.CreateEffect(&CLSID_D2D1GaussianBlur)?;
            blur.SetInput(0, &bitmap, true);
            blur.SetValue(
                D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                D2D1_PROPERTY_TYPE_FLOAT,
                &(27f32 / 4.).to_ne_bytes(),
            )?;
            blur.SetValue(
                D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                D2D1_PROPERTY_TYPE_ENUM,
                &D2D1_BORDER_MODE_HARD.0.to_ne_bytes(),
            )?;
            let at = Vector2::new(offset.x as f32, offset.y as f32);
            dc.DrawImage(
                &blur.GetOutput()?,
                Some(&at),
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_COPY,
            );
            Ok(())
        })();
        draw.EndDraw()?;
        painted?;
        Ok(surface)
    }
}
