//! Simulator fallback for virtualized Macs without a Metal device.
//! Use winit and egui-winit like eframe, with the shared CPU document renderer.
use super::*;
use egui::{
    ColorImage, TextureId, ViewportId,
    epaint::{Primitive, Vertex},
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{collections::HashMap, sync::Arc};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

unsafe extern "C" {
    fn pw_has_metal() -> bool;
    fn pw_phone() -> bool;
    fn pw_safe_area(top_bottom: *mut f32);
    fn pw_layout_metal() -> bool;
    fn pw_present(view: *mut std::ffi::c_void, pixels: *const u8, w: u32, h: u32);
}
pub fn metal_available() -> bool {
    unsafe { pw_has_metal() }
}
pub fn phone() -> bool {
    unsafe { pw_phone() }
}

pub fn safe_area(ctx: &egui::Context, input: &mut egui::RawInput, metal: bool) {
    let Some(rect) = input.screen_rect.as_mut() else {
        return;
    };
    let mut insets = [0.; 4];
    unsafe { pw_safe_area(insets.as_mut_ptr()) }
    let [top, bottom, left, right] = insets.map(|p| p / ctx.zoom_factor());
    let origin = Vec2::new(left, top);
    let end = Vec2::new(right, bottom);
    if !metal {
        rect.min += origin;
        rect.max -= end;
        return;
    }
    // A landscape iPhone gains horizontal safe insets. Map every Pencil,
    // touch and pointer event to the same coordinates as the drawable.
    let ratio = (rect.size() - origin - end) / rect.size().max(Vec2::splat(1.));
    let fitted = unsafe { pw_layout_metal() };
    if fitted {
        rect.max -= origin + end;
    } else {
        rect.min += origin * ratio;
        rect.max = ((rect.max - end).to_vec2() * ratio).to_pos2();
    }
    for event in &mut input.events {
        match event {
            Event::PointerMoved(pos)
            | Event::PointerButton { pos, .. }
            | Event::Touch { pos, .. } => {
                if fitted {
                    *pos -= origin
                } else {
                    *pos = (pos.to_vec2() * ratio).to_pos2()
                }
            }
            _ => (),
        }
    }
}
struct Log;
impl log::Log for Log {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Warn
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            desktop::log(&r.args().to_string())
        }
    }
    fn flush(&self) {}
}
pub fn install_log() {
    if log::set_logger(&Log).is_ok() {
        log::set_max_level(log::LevelFilter::Warn)
    }
}
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    desktop::log("iPad · CPU presentation");
    let event_loop = EventLoop::new()?;
    event_loop.run_app(&mut Host::default())?;
    Ok(())
}
#[derive(Default)]
struct Host {
    live: Option<Box<Workspace>>,
    due: Option<Instant>,
}
struct Workspace {
    window: Window,
    input: egui_winit::State,
    ctx: egui::Context,
    app: App,
    images: HashMap<TextureId, Arc<ColorImage>>,
    surface: Vec<u8>,
}
impl ApplicationHandler for Host {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.live.is_none() {
            let window = el
                .create_window(Window::default_attributes().with_title("ProWiggly"))
                .unwrap();
            let ctx = egui::Context::default();
            let input = egui_winit::State::new(
                ctx.clone(),
                ViewportId::ROOT,
                el,
                Some(window.scale_factor() as f32),
                window.theme(),
                Some(8192),
            );
            let mut app = App::new(
                ipad::documents().join("Untitled.pwg").display().to_string(),
                "cpu".into(),
                None,
                None,
                None,
            );
            app.initialize_fonts(&ctx);
            app.restore_paint_preferences();
            app.start_desktop();
            self.live = Some(Box::new(Workspace {
                window,
                ctx,
                input,
                app,
                images: Default::default(),
                surface: vec![],
            }));
            desktop::log("Workspace ready");
        }
        self.live.as_ref().unwrap().window.request_redraw()
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(s) = self.live.as_mut() else { return };
        let response = s.input.on_window_event(&s.window, &event);
        if matches!(event, WindowEvent::RedrawRequested) {
            let delay = s
                .draw(el)
                .clamp(Duration::from_millis(16), Duration::from_millis(120));
            self.due = Some(Instant::now() + delay);
        } else if response.repaint {
            s.window.request_redraw()
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if let Some(t) = self.due {
            if t <= Instant::now() {
                if let Some(s) = &self.live {
                    s.window.request_redraw()
                }
                self.due = None;
                el.set_control_flow(ControlFlow::Wait)
            } else {
                el.set_control_flow(ControlFlow::WaitUntil(t))
            }
        }
    }
}
impl Workspace {
    fn draw(&mut self, el: &ActiveEventLoop) -> Duration {
        let mut input = self.input.take_egui_input(&self.window);
        egui_winit::update_viewport_info(
            input.viewports.entry(ViewportId::ROOT).or_default(),
            &self.ctx,
            &self.window,
            false,
        );
        safe_area(&self.ctx, &mut input, false);
        self.app.keys_input(&self.ctx, &mut input);
        let mut out = self.ctx.run_ui(input, |ui| self.app.paint_workspace(ui));
        self.input
            .handle_platform_output_with_event_loop(&self.window, el, out.platform_output);
        for (id, deltas) in out.textures_delta.set.drain() {
            for delta in deltas {
                let egui::ImageData::Color(img) = delta.image;
                if let Some([x, y]) = delta.pos {
                    if let Some(prev) = self.images.get_mut(&id) {
                        let prev = Arc::make_mut(prev);
                        let stride = prev.width();
                        for (row, line) in img.pixels.chunks(img.width()).enumerate() {
                            let index = (y + row) * stride + x;
                            prev.pixels[index..index + line.len()].copy_from_slice(line);
                        }
                    }
                } else {
                    self.images.insert(id, img);
                }
            }
        }
        let density = out.pixels_per_point;
        let size = self.window.outer_size();
        let w = (size.width as f32 / density).round() as usize;
        let h = (size.height as f32 / density).round() as usize;
        if w == 0 || h == 0 {
            return Duration::from_millis(50);
        }
        self.surface.resize(w * h * 4, 0);
        self.surface.fill(0);
        for shape in self.ctx.tessellate(out.shapes, density) {
            let Primitive::Mesh(mesh) = shape.primitive else {
                continue;
            };
            let Some(tex) = self.images.get(&mesh.texture_id) else {
                continue;
            };
            let clip = shape.clip_rect.intersect(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(w as f32, h as f32),
            ));
            for abc in mesh.indices.chunks_exact(3) {
                let v = |i: usize| mesh.vertices[abc[i] as usize];
                triangle(&mut self.surface, w, clip, tex, [v(0), v(1), v(2)])
            }
        }
        for id in out.textures_delta.free.drain() {
            self.images.remove(&id);
        }
        if let RawWindowHandle::UiKit(handle) = self.window.window_handle().unwrap().as_raw() {
            unsafe {
                pw_present(
                    handle.ui_view.as_ptr(),
                    self.surface.as_ptr(),
                    w as u32,
                    h as u32,
                )
            }
        }
        out.viewport_output[&ViewportId::ROOT].repaint_delay
    }
}

// Interpolate egui's premultiplied vertex colors and UVs at the pixel center.
fn triangle(dst: &mut [u8], width: usize, clip: Rect, tex: &ColorImage, [a, b, c]: [Vertex; 3]) {
    let edge = |v: Vec2, w: Vec2| v.x * w.y - v.y * w.x;
    let ab = b.pos - a.pos;
    let ac = c.pos - a.pos;
    let det = edge(ab, ac);
    if det.abs() < 0.00001 {
        return;
    }
    let min = a.pos.min(b.pos).min(c.pos).max(clip.min);
    let max = a.pos.max(b.pos).max(c.pos).min(clip.max);
    let ca = a.color.to_array();
    let cb = b.color.to_array();
    let cc = c.color.to_array();
    let tw = tex.width();
    let th = tex.height();
    for y in min.y.round() as usize..max.y.round() as usize {
        for x in min.x.round() as usize..max.x.round() as usize {
            let ap = Pos2::new(x as f32 + 0.5, y as f32 + 0.5) - a.pos;
            let u = edge(ap, ac) / det;
            let v = edge(ab, ap) / det;
            let t = 1. - u - v;
            if u < 0. || v < 0. || t < 0. {
                continue;
            }
            let uv = a.uv.to_vec2() * t + b.uv.to_vec2() * u + c.uv.to_vec2() * v;
            let src = if uv.x == 0. && uv.y == 0. {
                tex.pixels[0].to_array()
            } else {
                // The font atlas has Retina resolution even on the software surface.
                let tx = (uv.x * tw as f32 - 0.5).clamp(0., (tw - 1) as f32);
                let ty = (uv.y * th as f32 - 0.5).clamp(0., (th - 1) as f32);
                let (x0, y0) = (tx as usize, ty as usize);
                let (x1, y1) = ((x0 + 1).min(tw - 1), (y0 + 1).min(th - 1));
                let (fx, fy) = (tx.fract(), ty.fract());
                let row = |j: usize, i: usize| {
                    tex.pixels[j * tw + x0][i] as f32 * (1. - fx)
                        + tex.pixels[j * tw + x1][i] as f32 * fx
                };
                std::array::from_fn(|i| (row(y0, i) * (1. - fy) + row(y1, i) * fy).round() as u8)
            };
            let channel = |i: usize| -> u32 {
                let tint = if ca == cb && ca == cc {
                    ca[i] as u32
                } else {
                    (ca[i] as f32 * t + cb[i] as f32 * u + cc[i] as f32 * v).round() as u32
                };
                (src[i] as u32 * tint + 127) / 255
            };
            let inv = 255 - channel(3).min(255);
            let offset = (y * width + x) * 4;
            for i in 0..4 {
                dst[offset + i] =
                    (channel(i) + (dst[offset + i] as u32 * inv + 127) / 255).min(255) as u8
            }
        }
    }
}
