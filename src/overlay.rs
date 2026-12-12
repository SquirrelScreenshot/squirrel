use std::{num::NonZeroU32, rc::Rc};

use image::RgbaImage;
use softbuffer::{Context, Surface};
use winit::{
    event::{ElementState, KeyEvent, MouseButton, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{Key, NamedKey},
    monitor::MonitorHandle,
    window::{CursorIcon, Fullscreen, Window, WindowLevel},
};

const BORDER: u32 = 0xe06c22; // russet, from the logo

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    /// Selection between two cursor points, clamped to `bounds`. Cursor and screenshot are both physical pixels, so no scaling.
    pub fn from_drag(a: (f64, f64), b: (f64, f64), bounds: (u32, u32)) -> Rect {
        let cx = |v: f64| v.round().clamp(0.0, bounds.0 as f64) as u32;
        let cy = |v: f64| v.round().clamp(0.0, bounds.1 as f64) as u32;
        let (x0, x1) = (cx(a.0).min(cx(b.0)), cx(a.0).max(cx(b.0)));
        let (y0, y1) = (cy(a.1).min(cy(b.1)), cy(a.1).max(cy(b.1)));
        Rect {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        }
    }
}

pub enum Action {
    None,
    Cancel,
    Select(RgbaImage),
}

pub struct Overlay {
    pub window: Rc<Window>,
    surface: Surface<Rc<Window>, Rc<Window>>,
    shot: RgbaImage,
    dim: Vec<u32>, // the screenshot darkened, in softbuffer's 0RGB format; built once so each frame is a memcpy
    cursor: (f64, f64),
    drag: Option<(f64, f64)>,
    sel: Rect,
}

fn rgb(p: &[u8]) -> u32 {
    (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32
}

/// One overlay per screen, so a capture can start on any of them.
pub fn open_all(el: &ActiveEventLoop) -> Result<Vec<Overlay>, Box<dyn std::error::Error>> {
    // Capture every screen before any window exists so none can appear in a shot.
    let shots: Vec<_> = xcap::Monitor::all()?
        .into_iter()
        .filter_map(|m| match (m.x(), m.y(), m.capture_image()) {
            (Ok(x), Ok(y), Ok(shot)) => Some(((x, y), shot)),
            (.., Err(e)) | (_, Err(e), _) | (Err(e), ..) => {
                eprintln!("Skipping a screen: {e}");
                None
            }
        })
        .collect();
    let mut overlays = Vec::new();
    for (pos, shot) in shots {
        // shortcut: pairs xcap and winit screens by physical top-left corner, which both report on Windows; revisit if a platform gives xcap logical coordinates.
        match el.available_monitors().find(|m| {
            let p = m.position();
            (p.x, p.y) == pos
        }) {
            Some(monitor) => overlays.push(Overlay::open(el, monitor, shot)?),
            None => eprintln!("No window target for the screen at {pos:?}"),
        }
    }
    if overlays.is_empty() {
        return Err("no screens to capture".into());
    }
    Ok(overlays)
}

impl Overlay {
    fn open(
        el: &ActiveEventLoop,
        monitor: MonitorHandle,
        shot: RgbaImage,
    ) -> Result<Overlay, Box<dyn std::error::Error>> {
        let dim = shot
            .pixels()
            .map(|p| rgb(&p.0.map(|c| (c as u32 * 55 / 100) as u8)))
            .collect();

        let attrs = Window::default_attributes()
            .with_title("Squirrel")
            .with_window_icon(winit::window::Icon::from_rgba(crate::logo::render(32), 32, 32).ok()) // shown in Alt+Tab
            .with_decorations(false)
            .with_resizable(false)
            .with_fullscreen(Some(Fullscreen::Borderless(Some(monitor))))
            .with_window_level(WindowLevel::AlwaysOnTop);
        #[cfg(windows)]
        let attrs =
            winit::platform::windows::WindowAttributesExtWindows::with_skip_taskbar(attrs, true);
        let window = Rc::new(el.create_window(attrs)?);
        window.set_cursor(CursorIcon::Crosshair);
        let context = Context::new(window.clone())?;
        let surface = Surface::new(&context, window.clone())?;

        let mut o = Overlay {
            window,
            surface,
            shot,
            dim,
            cursor: (0.0, 0.0),
            drag: None,
            sel: Rect::default(),
        };
        o.draw();
        o.window.focus_window();
        Ok(o)
    }

    /// Window and screenshot should match exactly; clamp to both in case DPI awareness ever disagrees.
    fn bounds(&self) -> (u32, u32) {
        let s = self.window.inner_size();
        (
            s.width.min(self.shot.width()),
            s.height.min(self.shot.height()),
        )
    }

    pub fn handle(&mut self, event: WindowEvent) -> Action {
        match event {
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::CloseRequested => return Action::Cancel,
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key: Key::Named(NamedKey::Escape),
                        ..
                    },
                ..
            } => return Action::Cancel,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => return Action::Cancel,
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x, position.y);
                if let Some(start) = self.drag {
                    self.sel = Rect::from_drag(start, self.cursor, self.bounds());
                    self.window.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => self.drag = Some(self.cursor),
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } if self.drag.take().is_some() => {
                let r = self.sel;
                if r.w < 2 || r.h < 2 {
                    return Action::Cancel;
                } // a click, not a drag
                return Action::Select(
                    image::imageops::crop_imm(&self.shot, r.x, r.y, r.w, r.h).to_image(),
                );
            }
            _ => {}
        }
        Action::None
    }

    fn draw(&mut self) {
        let size = self.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        if let Err(e) = self.render(w, h) {
            eprintln!("Draw failed: {e}");
        }
    }

    fn render(&mut self, w: NonZeroU32, h: NonZeroU32) -> Result<(), softbuffer::SoftBufferError> {
        let (cw, ch) = self.bounds();
        let (cw, ch, iw) = (cw as usize, ch as usize, self.shot.width() as usize);
        self.surface.resize(w, h)?;
        let mut buf = self.surface.buffer_mut()?;
        let w = w.get() as usize;
        if cw < w || ch < h.get() as usize {
            buf.fill(0);
        }
        for y in 0..ch {
            buf[y * w..y * w + cw].copy_from_slice(&self.dim[y * iw..y * iw + cw]);
        }
        let Rect { x, y, w: sw, h: sh } = self.sel;
        let (x, y, sw, sh) = (x as usize, y as usize, sw as usize, sh as usize);
        if sw > 0 && sh > 0 {
            let raw = self.shot.as_raw();
            for row in y..y + sh {
                for col in x..x + sw {
                    buf[row * w + col] = rgb(&raw[(row * iw + col) * 4..]);
                }
            }
            for col in x..x + sw {
                buf[y * w + col] = BORDER;
                buf[(y + sh - 1) * w + col] = BORDER;
            }
            for row in y..y + sh {
                buf[row * w + x] = BORDER;
                buf[row * w + x + sw - 1] = BORDER;
            }
        }
        buf.present()
    }
}

#[cfg(test)]
mod tests {
    use super::Rect;

    #[test]
    fn drag_in_any_direction() {
        let r = Rect {
            x: 10,
            y: 20,
            w: 100,
            h: 50,
        };
        assert_eq!(
            Rect::from_drag((10.0, 20.0), (110.0, 70.0), (3840, 2160)),
            r
        );
        assert_eq!(
            Rect::from_drag((110.0, 70.0), (10.0, 20.0), (3840, 2160)),
            r
        );
    }

    #[test]
    fn clamps_to_bounds() {
        assert_eq!(
            Rect::from_drag((-50.0, 2100.0), (4000.0, 3000.0), (3840, 2160)),
            Rect {
                x: 0,
                y: 2100,
                w: 3840,
                h: 60
            }
        );
    }
}
