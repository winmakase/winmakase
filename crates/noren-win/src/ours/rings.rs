//! The hand owns the windows and the composition tree. Behind the strokes on
//! the tile layer, each faded tile shows part of the same wallpaper brush.

mod wallpaper;
use wallpaper::Wallpaper;
use windows::UI::Composition::ContainerVisual;

use super::*;
use noren_core::Ring;
use std::collections::BTreeMap;
use windows::System::DispatcherQueueController;
use windows::UI::Color;
use windows::UI::Composition::{Compositor, Desktop::DesktopWindowTarget, ShapeVisual};
use windows::Win32::System::WinRT::{
    Composition::ICompositorDesktopInterop, CreateDispatcherQueueController, DQTAT_COM_STA,
    DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::core::{Interface, Result as WinResult};
use windows_numerics::Vector2;
use windows_sys::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, RGN_DIFF, RGN_OR, SetWindowRgn,
};

type Target = (Hwnd, (u32, u32));

pub(super) fn fixed(surface: Surface) -> bool {
    matches!(
        surface,
        Surface::SpecialRings(_) | Surface::FloatingRings(_) | Surface::TileRings(_)
    )
}

pub(super) fn make() -> Hwnd {
    // HTTRANSPARENT alone cannot pass input to another thread. The same pair
    // as the dimmer leaves the covered resize border to its own program.
    let ex = WS_EX_TOOLWINDOW
        | WS_EX_NOACTIVATE
        | WS_EX_TRANSPARENT
        | WS_EX_LAYERED
        | WS_EX_NOREDIRECTIONBITMAP;
    let hwnd = create(w!("noren-rings"), WS_POPUP, ex, 0, message);
    // SAFETY: our own surface. The brush alone supplies the stroke's alpha.
    unsafe { SetLayeredWindowAttributes(raw(hwnd), 0, 255, LWA_ALPHA) };
    hwnd
}

unsafe extern "system" fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        // SAFETY: the arguments are Windows' own.
        _ => unsafe { on_message(hwnd, msg, wp, lp) },
    }
}

impl Ours {
    pub(crate) fn draws_frames(&self) -> bool {
        self.hand
            .ask(|| SCENE.with_borrow_mut(|scene| scene.get_or_insert_with(Scene::new).is_ok()))
    }

    pub(crate) fn rings(&mut self, rings: &[Ring], target: Option<Target>, blur: bool) {
        // The active stroke can be above its window. Its patch must stay below it.
        let front = rings
            .iter()
            .find(|r| r.front)
            .map(|r| Ring { blur: false, ..*r })
            .zip(target);
        if self.strokes != rings || self.blur != blur {
            let release = self.blur && !blur;
            self.blur = blur;
            self.strokes.clear();
            self.strokes.extend_from_slice(rings);
            let mut layers = BTreeMap::<Hwnd, Vec<Ring>>::new();
            for &(surface, hwnd) in &self.windows {
                if fixed(surface) {
                    layers.insert(hwnd, Vec::new());
                }
            }
            for mut ring in rings.iter().copied().filter(|r| !r.front || r.blur) {
                if let Some(hwnd) = self.handle(ring.surface) {
                    if ring.front {
                        ring.width = 0;
                        ring.outside = 0;
                        ring.front = false;
                    }
                    layers.entry(hwnd).or_default().push(ring);
                }
            }
            self.hand.run(move || {
                if release {
                    SCENE.with_borrow_mut(|scene| {
                        if let Some(Ok(scene)) = scene {
                            for layer in scene.layers.values_mut() {
                                if layer.paper.take().is_some() {
                                    layer.last.clear();
                                    let _ = layer.root.Children().and_then(|v| v.RemoveAll());
                                }
                            }
                        }
                    });
                }
                for (hwnd, strokes) in layers {
                    if strokes.is_empty() || !show(hwnd, &strokes, None) {
                        hide(hwnd);
                    }
                }
            });
        }
        if front.is_some() && self.front.is_none() {
            self.front = Some(self.hand.ask(make));
        }
        if let Some(hwnd) = self.front {
            self.hand.run(move || {
                if let Some((stroke, target)) = front
                    && show(hwnd, &[stroke], Some(target))
                {
                    return;
                }
                hide(hwnd);
            });
        }
    }
}

fn hide(hwnd: Hwnd) {
    if sys::is_visible(hwnd) {
        position(hwnd, None, None, SWP_HIDEWINDOW).ok();
    }
}

fn above(hwnd: Hwnd) -> Hwnd {
    // SAFETY: only asks for the preceding window, even if this one has gone.
    unsafe { GetWindow(raw(hwnd), GW_HWNDPREV) as Hwnd }
}

fn show(hwnd: Hwnd, strokes: &[Ring], target: Option<Target>) -> bool {
    let rect = if target.is_some() {
        let Ring {
            bounds: b,
            outside: d,
            ..
        } = strokes[0];
        Rect::new(b.x - d, b.y - d, b.w + 2 * d, b.h + 2 * d)
    } else if let Some(rect) = sys::outer(hwnd) {
        rect
    } else {
        return false;
    };
    if !SCENE.with_borrow_mut(|scene| {
        scene
            .get_or_insert_with(Scene::new)
            .as_mut()
            .is_ok_and(|scene| scene.draw(hwnd, rect, strokes).is_ok())
    }) {
        return false;
    }
    let mut after = None;
    if let Some((win, owner)) = target {
        if sys::belongs_to(win) != owner
            || !sys::is_visible(win)
            || sys::styles(win).1 & WS_EX_TOPMOST != 0
        {
            return false;
        }
        let prev = above(win);
        if prev != hwnd {
            // Inserting behind a topmost window can confer topmost on ours.
            after = Some(if prev == 0 || sys::styles(prev).1 & WS_EX_TOPMOST != 0 {
                HWND_TOP
            } else {
                raw(prev)
            });
        }
    }
    let resize = (target.is_some() && sys::outer(hwnd) != Some(rect)).then_some(&rect);
    if (after.is_some() || resize.is_some() || !sys::is_visible(hwnd))
        && position(hwnd, after, resize, SWP_SHOWWINDOW).is_err()
    {
        return false;
    }
    target.is_none_or(|(win, owner)| above(win) == hwnd && sys::belongs_to(win) == owner)
}

thread_local! {
    static SCENE: RefCell<Option<WinResult<Scene>>> = const { RefCell::new(None) };
}

pub(super) fn end() {
    SCENE.take();
}

struct Scene {
    layers: BTreeMap<Hwnd, Layer>,
    compositor: Compositor,
    _queue: DispatcherQueueController,
}

struct Layer {
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    visual: ShapeVisual,
    paper: Option<Wallpaper>,
    last: Vec<Ring>,
    rect: Rect,
}

impl Scene {
    fn new() -> WinResult<Self> {
        let options = DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        };
        // SAFETY: only once on the hand, which pumps messages until its windows go.
        let queue = unsafe { CreateDispatcherQueueController(options)? };
        let compositor = Compositor::new()?;
        // Check both facilities before any native line is removed.
        compositor.cast::<ICompositorDesktopInterop>()?;
        compositor.CreateShapeVisual()?;
        Ok(Self {
            layers: BTreeMap::new(),
            compositor,
            _queue: queue,
        })
    }

    fn draw(&mut self, hwnd: Hwnd, rect: Rect, strokes: &[Ring]) -> WinResult<()> {
        let c = &self.compositor;
        if let std::collections::btree_map::Entry::Vacant(slot) = self.layers.entry(hwnd) {
            let desktop: ICompositorDesktopInterop = c.cast()?;
            // SAFETY: made on this thread. The target goes before the window.
            let target = unsafe {
                desktop
                    .CreateDesktopWindowTarget(windows::Win32::Foundation::HWND(raw(hwnd)), false)?
            };
            let visual = c.CreateShapeVisual()?;
            let root = c.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            slot.insert(Layer {
                _target: target,
                root,
                paper: None,
                visual,
                last: Vec::new(),
                rect,
            });
        }
        let layer = self.layers.get_mut(&hwnd).unwrap();
        if layer.rect == rect && layer.last == strokes {
            return Ok(());
        }
        layer.last.clear();
        let size = Vector2::new(rect.w as f32, rect.h as f32);
        layer.visual.SetSize(size)?;
        layer.root.SetSize(size)?;
        let children = layer.root.Children()?;
        children.RemoveAll()?;
        children.InsertAtTop(&layer.visual)?;
        if (layer.rect.w, layer.rect.h) != (rect.w, rect.h) {
            layer.paper = None;
        }
        let shapes = layer.visual.Shapes()?;
        shapes.Clear()?;
        for &ring in strokes {
            let b = ring.bounds;
            if ring.blur {
                if layer.paper.is_none() {
                    layer.paper = Wallpaper::new(c, rect.w, rect.h).ok();
                }
                if let Some(paper) = &layer.paper {
                    let patch = c.CreateSpriteVisual()?;
                    patch.SetSize(size)?;
                    patch.SetBrush(&paper.brush)?;
                    let clip = c.CreateRoundedRectangleGeometry()?;
                    clip.SetOffset(Vector2::new((b.x - rect.x) as f32, (b.y - rect.y) as f32))?;
                    clip.SetSize(Vector2::new(b.w as f32, b.h as f32))?;
                    let radius = ring.radius as f32;
                    clip.SetCornerRadius(Vector2::new(radius, radius))?;
                    patch.SetClip(&c.CreateGeometricClipWithGeometry(&clip)?)?;
                    children.InsertAtBottom(&patch)?;
                }
            }
            if ring.width == 0 {
                continue;
            }
            let width = ring.width as f32;
            let inset = width / 2.0 - ring.outside as f32;
            let radius = if ring.radius == 0 {
                0.0
            } else {
                (ring.radius as f32 - inset).max(0.0)
            };
            let geometry = c.CreateRoundedRectangleGeometry()?;
            geometry.SetOffset(Vector2::new(
                (b.x - rect.x) as f32 + inset,
                (b.y - rect.y) as f32 + inset,
            ))?;
            geometry.SetSize(Vector2::new(
                (b.w as f32 - 2.0 * inset).max(0.0),
                (b.h as f32 - 2.0 * inset).max(0.0),
            ))?;
            geometry.SetCornerRadius(Vector2::new(radius, radius))?;
            let shape = c.CreateSpriteShapeWithGeometry(&geometry)?;
            shape.SetStrokeThickness(width)?;
            let paint = ring.colour;
            if paint.from == paint.to {
                shape.SetStrokeBrush(&c.CreateColorBrushWithColor(colour(paint.from))?)?;
            } else {
                let brush = c.CreateLinearGradientBrush()?;
                let (y, x) = (paint.millidegrees as f32 / 1000.0).to_radians().sin_cos();
                let span = (x.abs() + y.abs()) * 0.5;
                brush.SetStartPoint(Vector2::new(0.5 - x * span, 0.5 - y * span))?;
                brush.SetEndPoint(Vector2::new(0.5 + x * span, 0.5 + y * span))?;
                let stops = brush.ColorStops()?;
                for (at, argb) in [(0.0, paint.from), (1.0, paint.to)] {
                    stops
                        .Append(&c.CreateColorGradientStopWithOffsetAndColor(at, colour(argb))?)?;
                }
                shape.SetStrokeBrush(&brush)?;
            }
            shapes.Append(&shape)?;
        }
        clip(hwnd, rect, strokes)?;
        layer.last.extend_from_slice(strokes);
        layer.rect = rect;
        Ok(())
    }
}

fn colour(argb: u32) -> Color {
    let [a, r, g, b] = argb.to_be_bytes();
    Color {
        A: a,
        R: r,
        G: g,
        B: b,
    }
}

/// Keep the holes for DirectFlip wherever we draw only a rim. A patch fills
/// just its tile, even on a monitor with both solid and faded windows.
fn clip(hwnd: Hwnd, rect: Rect, strokes: &[Ring]) -> WinResult<()> {
    // SAFETY: the two temporary regions are ours. The union passes to Windows only on success.
    unsafe {
        let all = CreateRectRgn(0, 0, 0, 0);
        for ring in strokes {
            let d = ring.outside;
            let b = ring.bounds;
            let (x, y) = (b.x - rect.x - d, b.y - rect.y - d);
            let (r, s) = (b.right() - rect.x + d, b.bottom() - rect.y + d);
            let pad = (ring.radius + d).max(ring.width);
            let diameter = 2 * (ring.radius + d);
            let outer = if ring.blur && diameter > 0 {
                CreateRoundRectRgn(x, y, r + 1, s + 1, diameter, diameter)
            } else {
                CreateRectRgn(x, y, r, s)
            };
            let inner = CreateRectRgn(x + pad, y + pad, r - pad, s - pad);
            let ok = (ring.blur
                || r - x <= 2 * pad
                || s - y <= 2 * pad
                || CombineRgn(outer, outer, inner, RGN_DIFF) != 0)
                && CombineRgn(all, all, outer, RGN_OR) != 0;
            DeleteObject(inner);
            DeleteObject(outer);
            if !ok {
                DeleteObject(all);
                return Err(windows::core::Error::from_win32());
            }
        }
        if SetWindowRgn(raw(hwnd), all, 1) == 0 {
            DeleteObject(all);
            return Err(windows::core::Error::from_win32());
        }
    }
    Ok(())
}
