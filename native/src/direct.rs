// Live tools keep a single immutable source. Document history owns completed edits.
struct Source {
    doc: Document,
    layer: u64,
    mask: Option<Arc<Mask>>,
    seed: u32,
}
#[derive(Default)]
struct Direct {
    source: Option<Source>,
    identity: Option<(u64, usize, u64)>,
    begin: Option<(Params, Vec<Sample>, Assist)>,
    changed: bool,
    compare: bool,
    focus_text: bool,
    modifier: Option<usize>,
    guide_drag: Option<usize>,
    guide_log: BTreeMap<u64, Option<Assist>>,
    mask_log: BTreeMap<u64, Option<Arc<Mask>>>,
    edges: Vec<usize>,
    feather_base: Option<Arc<Mask>>,
    tint: u8,
    phase: usize,
    hold: Option<(usize, u8)>,
    snap: [bool; 2],
    previous: &'static str,
    suppress: bool,
    blocking: bool,
}
impl Direct {
    fn clear(&mut self) {
        self.hold = None;
        self.source = None;
        self.identity = None;
        self.begin = None;
        self.changed = false;
        self.compare = false;
        self.focus_text = false;
        self.modifier = None;
        self.guide_drag = None;
        self.snap = [false; 2];
    }
}
impl Assist {
    pub(crate) fn valid(&self) -> bool {
        matches!(self.vanish.len(), 0 | 3)
            && self.persp <= self.vanish.len()
            && self.sym <= 4
            && self.rays <= 16
            && self.density <= 24
            && self.vanish.iter().flatten().all(|v| v.abs() <= 100000.)
    }
    fn horizon(&self) -> [Pt; 2] {
        let a = self.vanish[0];
        let b = self.vanish[1];
        let center = if self.persp == 1 { a } else { mid(a, b) };
        let angle = bearing(a, b).to_radians();
        [
            center,
            add(center, [angle.cos() * 112., angle.sin() * 112.]),
        ]
    }
}
fn moved_mask(m: &Mask, w: &Warp) -> Mask {
    let src = Surface {
        w: m.w,
        h: m.h,
        px: m.data.iter().map(|&a| [a; 4]).collect(),
    };
    let out = w.apply(&src, None, m.w, m.h);
    Mask {
        w: m.w,
        h: m.h,
        data: out.px.iter().map(|px| px[3]).collect(),
    }
}
impl Kit {
    fn begin_interaction(&mut self) {
        if self.direct.begin.is_none() {
            self.direct.begin = Some((self.p.clone(), self.path.clone(), self.assist.clone()));
        }
    }
    fn changed(&mut self) {
        self.direct.changed = true;
        self.request();
    }
    pub(super) fn editing(&self) -> bool {
        self.vec_edit.active()
            || self.requested
            || self.preview.is_some()
            || self.job.as_ref().is_some_and(|j| j.0 == self.generation)
    }
}
impl App {
    fn cancel_interaction(&mut self) {
        let k = &mut self.kit;
        k.generation += 1;
        k.automatic = false;
        k.requested = false;
        k.preview = None;
        k.origin = None;
        k.direct.hold = None;
        k.drag = None;
        k.paths.clear();
        k.held = false;
        k.confirm = false;
        k.direct.changed = false;
        k.direct.modifier = None;
        k.direct.guide_drag = None;
        k.direct.suppress = true;
        if let Some((p, path, g)) = k.direct.begin.take() {
            k.p = p;
            k.path = path;
            k.assist = g;
        }
        if k.p.tool == "selectarea" {
            k.path.clear();
        }
        k.error.clear();
        self.dirty = true;
    }
    pub(super) fn finish_pending(&mut self) {
        if self.kit.vec_edit.active() {
            self.vector_finish();
        }
        if let Some((frame, n)) = self.kit.direct.hold.take()
            && frame == self.doc.selected_frame()
            && n != self.doc.hold(frame)
        {
            if let Err(e) = self.doc.set_hold(n) {
                self.status = e;
            }
            self.dirty = true;
        }
        if self.kit.p.tool == "assistpaint" && self.kit.direct.changed {
            self.persist_guides();
        }
        if !self.kit.editing() {
            return;
        }
        // Only a boundary that cannot be deferred (save, close, another tool) waits.
        self.kit.direct.blocking = true;
        self.kit.automatic = true;
        let ctx = Context::default();
        while self.kit.requested
            || self
                .kit
                .job
                .as_ref()
                .is_some_and(|j| j.0 == self.kit.generation)
        {
            self.preview_job(&ctx);
        }
        self.kit.direct.blocking = false;
        if let Some((d, id)) = self.kit.preview.take() {
            if self.kit.origin == Some(self.identity()) {
                self.seed = self.seed.wrapping_add(1);
                if let Err(e) = self.commit_edit(d, id) {
                    self.status = e;
                }
            }
        }
        self.kit.automatic = false;
    }
    fn commit_boundary(&mut self, ctx: &Context) {
        if self.kit.direct.hold.is_some()
            && !ctx.input(|i| i.pointer.primary_down())
            && !ctx.text_edit_focused()
        {
            self.finish_pending();
        }
        if self
            .kit
            .direct
            .identity
            .is_some_and(|x| x != self.identity())
        {
            let key = self.kit.p.tool;
            self.kit.reset();
            if matches!(key, "warp" | "letter" | "adjust" | "gradient" | "shapes") {
                self.start_tool(key);
            }
        }
        if !self.kit.direct.changed
            || self.kit.automatic
            || self.kit.held
            || self.kit.drag.is_some()
            || self.kit.direct.guide_drag.is_some()
            || ctx.input(|i| i.pointer.primary_down())
            || ctx.text_edit_focused()
        {
            return;
        }
        if self.kit.p.tool == "assistpaint" {
            self.persist_guides();
            return;
        }
        if self.kit.requested
            || self
                .kit
                .job
                .as_ref()
                .is_some_and(|j| j.0 == self.kit.generation)
        {
            self.kit.automatic = true;
        } else {
            self.finish_pending();
        }
    }
    fn persist_guides(&mut self) {
        let k = &mut self.kit;
        k.direct.changed = false;
        k.direct.begin = None;
        if self.notes.data.guides.as_ref() == Some(&k.assist) {
            return;
        }
        let before = self.doc.content_id();
        if let Err(e) = self.doc.install(self.doc.snapshot()) {
            self.status = e;
            return;
        }
        k.direct
            .guide_log
            .insert(before, self.notes.data.guides.clone());
        self.notes.data.guides = Some(k.assist.clone());
        k.direct
            .guide_log
            .insert(self.doc.content_id(), self.notes.data.guides.clone());
        while k.direct.guide_log.len() > 66 {
            k.direct.guide_log.pop_first();
        }
        self.dirty = true;
    }
    fn restore_interaction(&mut self, prior: u64) {
        let id = self.doc.content_id();
        let key = self.kit.p.tool;
        self.kit.reset();
        if self.kit.direct.guide_log.contains_key(&prior)
            && let Some(g) = self.kit.direct.guide_log.get(&id)
        {
            self.notes.data.guides = g.clone();
            self.kit.assist = g.clone().unwrap_or_default();
        }
        if self.kit.direct.mask_log.contains_key(&prior)
            && let Some(m) = self.kit.direct.mask_log.get(&id)
        {
            self.kit.mask = m.clone();
            self.kit.direct.feather_base = m.clone();
            self.kit.mask_tex = None;
            self.kit.recipe = None;
        }
        self.refresh_selection();
        if matches!(
            key,
            "letter" | "warp" | "adjust" | "assistpaint" | "canvasedit" | "vector"
        ) {
            self.start_tool(key);
        }
    }
}
fn add(a: Pt, b: Pt) -> Pt {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1]]
}
fn times_pt(a: Pt, k: f32) -> Pt {
    a.map(|x| x * k)
}
fn mid(a: Pt, b: Pt) -> Pt {
    times_pt(add(a, b), 0.5)
}
fn turn(p: Pt, degrees: f32) -> Pt {
    let (s, c) = degrees.to_radians().sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}
fn bearing(a: Pt, b: Pt) -> f32 {
    (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees()
}
fn angle(x: f32, shift: bool) -> f32 {
    let a = (x + 180.).rem_euclid(360.) - 180.;
    if shift { (a / 15.).round() * 15. } else { a }
}
fn corners([[a, b], [x, y]]: [Pt; 2]) -> [Pt; 4] {
    [[a, b], [x, b], [a, y], [x, y]]
}
fn box_handles(points: [Pt; 4], scale: f32) -> [Pt; 5] {
    let [a, b, c, d] = points;
    let top = mid(a, b);
    let edge = sub(top, mid(c, d));
    [
        a,
        b,
        c,
        d,
        add(
            top,
            times_pt(edge, 28. / (scale * art::dist(top, mid(c, d)).max(0.01))),
        ),
    ]
}
fn type_box(t: &TypeLayer) -> [Pt; 4] {
    corners([[0.; 2], lettering::extent(t)]).map(|p| add(t.pos, turn(p, t.angle)))
}
fn type_hit(t: &TypeLayer, q: Pt) -> bool {
    let local = turn(sub(q, t.pos), -t.angle);
    let size = lettering::extent(t);
    (0..2).all(|i| local[i] >= -3. && local[i] <= size[i] + 3.)
}
fn snap_move(q: &mut Pt, bounds: [Pt; 4], size: Vec2, scale: f32) -> [bool; 2] {
    let [a, b] = art::bounds(&bounds);
    std::array::from_fn(|i| {
        for (src, dst) in [(mid(a, b)[i], size[i] / 2.), (a[i], 0.), (b[i], size[i])] {
            if (src - dst).abs() * scale < 6. {
                q[i] += dst - src;
                return true;
            }
        }
        false
    })
}

impl App {
    fn guide_input(&mut self, ui: &Ui, v: view::View, blocked: bool) -> bool {
        let k = &mut self.kit;
        if k.p.tool != "assistpaint" || !k.assist.show || k.assist.persp == 0 {
            return false;
        }
        let mut used = k.direct.guide_drag.is_some();
        for e in ui.input(|i| i.events.clone()) {
            match e {
                Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    pos,
                    ..
                } if !blocked && v.rect.contains(pos) => {
                    let g = &k.assist;
                    let [center, rot] = g.horizon();
                    let line = turn(sub(v.point(pos), center), -bearing(center, rot));
                    let d = g
                        .vanish
                        .iter()
                        .take(g.persp)
                        .position(|&q| v.screen(q).distance(pos) < 14.)
                        .or_else(|| (v.screen(rot).distance(pos) < 14.).then_some(4))
                        .or_else(|| (line[1].abs() * v.scale < 6.).then_some(3));
                    if d.is_some() {
                        k.begin_interaction();
                        k.direct.guide_drag = d;
                        k.start = v.point(pos);
                        used = true;
                    }
                }
                Event::PointerMoved(pos)
                | Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    pos,
                    ..
                } if k.direct.guide_drag.is_some() => {
                    let original = &k.direct.begin.as_ref().unwrap().2;
                    let q = v.point(pos);
                    let delta = sub(q, k.start);
                    let g = &mut k.assist;
                    let j = k.direct.guide_drag.unwrap();
                    let [center, rot] = original.horizon();
                    if j < 3 {
                        g.vanish[j] = add(original.vanish[j], delta);
                        if g.persp == 1 {
                            g.vanish[1] = add(original.vanish[1], delta);
                        }
                    } else {
                        for i in 0..2 {
                            let a = original.vanish[i];
                            g.vanish[i] = if j == 3 {
                                add(a, delta)
                            } else {
                                add(
                                    center,
                                    turn(sub(a, center), bearing(center, q) - bearing(center, rot)),
                                )
                            };
                        }
                    }
                    k.direct.changed = *original != *g;
                    if matches!(e, Event::PointerButton { .. }) {
                        k.direct.guide_drag = None;
                        if !k.direct.changed {
                            k.direct.begin = None;
                        }
                    }
                }
                _ => (),
            }
        }
        used
    }
    fn start_type_drag(&mut self, q: Pt, scale: f32, double: bool) {
        let t = &self.kit.p.text;
        let handles = box_handles(type_box(t), scale);
        let hit = (!t.body.is_empty())
            .then(|| handles.iter().position(|&h| art::dist(h, q) * scale < 12.))
            .flatten();
        let inside = !t.body.is_empty() && type_hit(t, q);
        if hit.is_none() && !inside {
            let target = self
                .doc
                .editing_layers()
                .filter(|l| l.visible)
                .filter_map(|l| l.text.as_ref().map(|t| (l.id, t)))
                .filter(|(_, t)| type_hit(t, q))
                .last()
                .map(|(id, _)| id);
            if let Some(id) = target {
                self.select(id);
                self.start_tool("letter");
            } else {
                let k = &mut self.kit;
                if k.p.existing {
                    k.p.text.body.clear();
                    k.p.existing = false;
                }
                k.p.text.pos = q;
                k.direct.focus_text = true;
            }
        }
        let k = &mut self.kit;
        k.begin_interaction();
        k.start = q;
        k.drag = Some(hit.map_or(0, |i| i + 1));
        k.direct.focus_text |= double;
    }
    fn fit_handles(&mut self, canvas: Rect) {
        let k = &self.kit;
        let points = match k.p.tool {
            "warp" => {
                let w = &k.p.warp;
                if w.nodes.is_empty() {
                    corners(w.rect).map(|q| w.map(q, false)).to_vec()
                } else {
                    w.nodes.iter().map(|&q| w.map(q, false)).collect()
                }
            }
            "letter" => type_box(&k.p.text).to_vec(),
            "assistpaint" => k
                .assist
                .vanish
                .iter()
                .take(k.assist.persp)
                .copied()
                .collect(),
            _ => k.path.iter().map(pt).collect(),
        };
        if points.is_empty() {
            return;
        }
        let size = vec2(self.doc.width as f32, self.doc.height as f32);
        let v = view::View {
            size,
            origin: Pos2::ZERO,
            rect: canvas,
            scale: 1.,
            flip: self.ws.flip,
            degrees: self.ws.rot,
        };
        let [a, b] = art::bounds(
            &points
                .iter()
                .map(|&p| v.screen(p).into())
                .collect::<Vec<_>>(),
        );
        let fit = (canvas.width() / size.x).min(canvas.height() / size.y) * 0.955;
        let gutter = (canvas.width() * 0.36).min(330.);
        self.zoom = (((canvas.width() - gutter - 60.) / (b[0] - a[0]).max(1.))
            .min((canvas.height() - 110.) / (b[1] - a[1]).max(1.))
            / fit)
            .clamp(0.25, 5.);
        self.pan = vec2(
            if self.ws.prefs.opt.side {
                -gutter
            } else {
                gutter
            } * 0.5,
            0.,
        ) - Vec2::from(mid(a, b)) * fit * self.zoom;
    }
}
impl Kit {
    fn warp_drag(&mut self, drag: usize, q: Pt, v: view::View, shift: bool) {
        let base = &self.direct.begin.as_ref().unwrap().0.warp;
        let w = &mut self.p.warp;
        if drag == 0 {
            w.offset = add(base.offset, sub(q, self.start));
            if self.p.snap {
                let pts = corners(w.rect).map(|p| w.map(p, false));
                self.direct.snap = snap_move(&mut w.offset, pts, v.size, v.scale);
            }
        } else if w.mesh > 0 {
            w.nodes[drag - 1] = w.map(q, true);
        } else if drag == 5 {
            let c = base.map(mid(base.rect[0], base.rect[1]), false);
            w.degrees = angle(base.degrees + bearing(c, q) - bearing(c, self.start), shift);
        } else {
            let pts = corners(base.rect);
            let anchor = pts[4 - drag];
            let fixed = base.map(anchor, false);
            let delta = turn(sub(q, fixed), -base.degrees);
            let d = sub(pts[drag - 1], anchor);
            let ratio =
                art::dist(q, fixed) / art::dist(base.map(pts[drag - 1], false), fixed).max(0.01);
            for i in 0..2 {
                let s = if self.p.lock || shift {
                    base.scale[i] * ratio
                } else {
                    delta[i] / d[i]
                };
                w.scale[i] = s.signum() * s.abs().clamp(0.01, 10.);
            }
            w.offset = add(w.offset, sub(fixed, w.map(anchor, false)));
        }
    }
    fn type_drag(&mut self, drag: usize, q: Pt, v: view::View, shift: bool) {
        let base = &self.direct.begin.as_ref().unwrap().0.text;
        let t = &mut self.p.text;
        let pts = type_box(base);
        if drag == 0 {
            t.pos = add(base.pos, sub(q, self.start));
            if self.p.snap {
                let bounds = type_box(t);
                self.direct.snap = snap_move(&mut t.pos, bounds, v.size, v.scale);
            }
        } else if drag == 5 {
            let c = mid(pts[0], pts[3]);
            t.angle = angle(base.angle + bearing(c, q) - bearing(c, self.start), shift);
            t.pos = add(c, turn(sub(base.pos, c), t.angle - base.angle));
        } else {
            let fixed = pts[4 - drag];
            t.scale = (base.scale * art::dist(q, fixed) / art::dist(pts[drag - 1], fixed).max(1.))
                .clamp(0.05, 6.);
            t.pos = add(t.pos, sub(fixed, type_box(t)[4 - drag]));
        }
    }
}
