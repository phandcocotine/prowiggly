// Touch arbitration lives at the canvas boundary. Menus retain native egui input.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct TouchOptions {
    pan: bool,
    turn: bool,
    zoom: bool,
    history: bool,
    sample: bool,
    quick: bool,
    load: bool,
    pen_only: bool,
}
impl Default for TouchOptions {
    fn default() -> Self {
        Self {
            pan: true,
            turn: true,
            zoom: true,
            history: true,
            sample: true,
            quick: true,
            load: true,
            pen_only: false,
        }
    }
}
#[derive(Default)]
pub(super) struct Fingers {
    points: BTreeMap<u64, (Pos2, Pos2)>,
    pens: std::collections::BTreeSet<u64>,
    start: Option<Instant>,
    peak: usize,
    moved: bool,
    consumed: bool,
}
fn pen_pointer(id: u64) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Input::Pointer::*;
        let mut data = POINTER_PEN_INFO::default();
        return unsafe { GetPointerPenInfo(id as u32, &mut data) } != 0;
    }
    #[cfg(target_os="ios")]
    { crate::ipad::is_pen(id) }
    #[cfg(not(any(target_os="ios",windows)))]
    {
        let _ = id;
        false
    }
}
impl Fingers {
    fn pair(&self) -> Option<(Pos2, Vec2)> {
        if self.points.len() != 2 {
            return None;
        }
        let mut points = self.points.values();
        let a = points.next()?.1;
        let b = points.next()?.1;
        Some((a + (b - a) * 0.5, b - a))
    }
}
impl App {
    pub(super) fn touch_canvas(&mut self, ui: &Ui, rect: Rect, blocked: bool) -> bool {
        let ctx = ui.ctx();
        let opts = self.ws.prefs.opt.touch.clone();
        let g = &mut self.fingers;
        if !ctx.input(|i| i.focused) {
            *g = Default::default();
            return false;
        }
        let before = g.pair();
        let mut swallow = g.consumed;
        let mut changed = false;
        let events = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    Event::Touch { id, phase, pos, .. } => Some((id.0, *phase, *pos)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        });
        for (id, phase, pos) in events {
            use egui::TouchPhase::*;
            if phase == Start && pen_pointer(id) {
                g.pens.insert(id);
            }
            if g.pens.contains(&id) {
                if matches!(phase, End | Cancel) {
                    g.pens.remove(&id);
                }
                continue;
            }
            match phase {
                Start if !blocked && rect.contains(pos) && g.pens.is_empty() => {
                    if g.points.is_empty() {
                        g.start = Some(Instant::now());
                        g.peak = 0;
                        g.moved = false;
                        g.consumed = opts.pen_only;
                    }
                    g.points.insert(id, (pos, pos));
                    g.peak = g.peak.max(g.points.len());
                    g.consumed |= g.peak >= 2;
                    changed = true;
                }
                Move | End | Cancel => {
                    if let Some((origin, p)) = g.points.get_mut(&id) {
                        g.moved |= origin.distance(pos) > 7. || phase == Cancel;
                        *p = pos;
                        if phase != Move {
                            g.points.remove(&id);
                            changed = true;
                        }
                    }
                }
                _ => {}
            }
            swallow |= g.consumed;
        }
        let Some(start) = g.start else { return false };
        if blocked || !g.pens.is_empty() {
            g.moved = true;
        }
        if !blocked
            && !changed
            && g.moved
            && let (Some((from, a)), Some((to, b))) = (before, g.pair())
            && a.length() > 8.
            && b.length() > 8.
        {
            let sensitivity = self.ws.prefs.opt.sensitivity;
            let turn = if opts.turn {
                (b.angle() - a.angle())
                    .sin()
                    .atan2((b.angle() - a.angle()).cos())
                    * sensitivity
            } else {
                0.
            };
            let scale = if opts.zoom {
                (b.length() / a.length()).powf(sensitivity)
            } else {
                1.
            };
            let old = self.zoom;
            self.zoom = (old * scale).clamp(0.25, 5.);
            self.ws.rot = (self.ws.rot + turn.to_degrees() + 180.).rem_euclid(360.) - 180.;
            let v = (from - rect.center() - self.pan) * (self.zoom / old);
            let (s, c) = turn.sin_cos();
            self.pan = (if opts.pan { to } else { from })
                - rect.center()
                - vec2(c * v.x - s * v.y, s * v.x + c * v.y);
        }
        let mut action = None;
        let mut sample = None;
        if g.points.is_empty() {
            if !g.moved && opts.history && start.elapsed() < Duration::from_millis(300) {
                action = match g.peak {
                    2 => Some("undo"),
                    3 => Some("redo"),
                    _ => None,
                };
            }
            g.start = None;
            g.consumed = false;
        } else if !g.moved && g.peak == g.points.len() {
            if start.elapsed() >= Duration::from_millis(550) {
                match g.peak {
                    1 if opts.sample && !self.pointer.is_empty() => {
                        sample = g.points.values().next().map(|p| p.1)
                    }
                    2 if opts.quick => action = Some("quick"),
                    3 if opts.load => action = Some("load"),
                    _ => {}
                }
                if action.is_some() || sample.is_some() {
                    g.consumed = true;
                    g.moved = true;
                    swallow = true;
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(40));
            }
        }
        if swallow && !self.pointer.is_empty() {
            self.pointer.clear();
            self.dirty = true;
        }
        if let Some(action) = action {
            self.run(action, ctx);
        }
        if let Some(pos) = sample {
            let size = vec2(self.doc.width as f32, self.doc.height as f32);
            let scale = (rect.width() / size.x).min(rect.height() / size.y) * 0.955 * self.zoom;
            self.sample_color(
                view::View {
                    rect,
                    size,
                    scale,
                    origin: rect.center() + self.pan,
                    degrees: self.ws.rot,
                    flip: self.ws.flip,
                },
                pos,
            );
        }
        swallow
    }
}
