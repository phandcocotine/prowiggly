use prowiggly_engine::vector as vg;
#[derive(Default)]
struct VecEdit {
    mode: usize,
    selection: Vec<usize>,
    path: usize,
    node: usize,
    pen: bool,
    drag: Option<(Pt, Grip)>,
    draft: Option<Document>,
    confirm: bool,
    loose: bool,
    guide: [Option<f32>; 2],
    preset: usize,
    smoothing: f32,
    stabilize: f32,
}
#[derive(Clone, Copy)]
enum Grip {
    Move,
    Corner(usize),
    Rotate,
    Node,
    Handle(bool),
    Add,
    Brush,
    Shape,
    Gradient(bool),
}
// Warp grids store the bottom row left-to-right. Paths and opposite handles use winding order.
fn perimeter(bounds: [Pt; 2]) -> [Pt; 4] {
    let [tl, tr, bl, br] = corners(bounds);
    [tl, tr, br, bl]
}
fn vb(sc: &vg::Scene, sel: &[usize]) -> [Pt; 2] {
    art::bounds(
        &sel.iter()
            .flat_map(|i| sc.items[*i].bounds())
            .collect::<Vec<_>>(),
    )
}
impl VecEdit {
    fn active(&self) -> bool {
        self.drag.is_some() || self.draft.is_some()
    }
    fn cancel(&mut self) {
        self.drag = None;
        self.draft = None;
        self.guide = [None; 2];
        self.confirm = false;
    }
    fn pick(&mut self, i: usize) {
        self.selection = vec![i];
        self.node = 0;
        self.path = 0;
        self.pen = false;
    }
    fn check(&mut self, sc: &vg::Scene) {
        self.selection.retain(|&i| i < sc.items.len());
        if let Some(&i) = self.selection.last() {
            let paths = &sc.items[i].paths;
            self.path = self.path.min(paths.len() - 1);
            self.node = self.node.min(paths[self.path].nodes.len() - 1);
        } else {
            self.pen = false;
        }
    }
    fn snap(&mut self, p: Pt, sc: &vg::Scene, size: Pt, tol: f32) -> Pt {
        self.guide = [None; 2];
        if self.loose {
            return p;
        }
        let mut best = [tol; 2];
        let mut out = p;
        for [a, b] in std::iter::once([[0., 0.], size]).chain(
            sc.items
                .iter()
                .enumerate()
                .filter(|(i, _)| !self.selection.contains(i))
                .take(200)
                .map(|(_, it)| it.bounds()),
        ) {
            for x in [a, b, mid(a, b)] {
                for k in 0..2 {
                    let d = (x[k] - p[k]).abs();
                    if d < best[k] {
                        best[k] = d;
                        self.guide[k] = Some(x[k]);
                        out[k] = x[k];
                    }
                }
            }
        }
        out
    }
}
impl App {
    fn vector_file(&mut self, id: &str) -> ResultT<()> {
        self.finish_pending();
        if id == "colorspace" {
            self.color.open = true;
            self.color.target = self.doc.working_space;
            self.color.confirm = None;
            return Ok(());
        }
        let import = id == "svgopen";
        let Some(path) = desktop::choose(
            if import {
                Picker::Svg
            } else {
                Picker::Output("svg")
            },
            &self.desk.locations.images,
            if import { "" } else { "Artwork.svg" },
        )?
        else {
            return Ok(());
        };
        if import {
            use std::io::Read;
            let mut xml = String::new();
            std::fs::File::open(&path)
                .map_err(|e| e.to_string())?
                .take(12 * 1024 * 1024 + 1)
                .read_to_string(&mut xml)
                .map_err(|e| e.to_string())?;
            if xml.len() > 12 * 1024 * 1024 {
                return Err("SVG exceeds 12 MiB".into());
            }
            let id = crate::svg::import(&mut self.doc, &xml)?;
            self.select(id);
            self.vector_tool(0);
            self.status = "Imported editable SVG in document coordinates".into();
        } else {
            use std::io::Write;
            let s = crate::svg::export(
                &self.doc,
                self.doc.selected_frame(),
                self.frame,
                self.live_wiggle,
            )?;
            let mut f = std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&path)
                .map_err(|e| format!("Choose a new SVG file name · {e}"))?;
            f.write_all(s.as_bytes())
                .and_then(|_| f.sync_all())
                .map_err(|e| e.to_string())?;
            self.status = "Static SVG saved · current pose, no animation".into();
        }
        self.desk.locations.images = path.parent().unwrap_or(Path::new("")).into();
        Ok(())
    }
    fn vector_tool(&mut self, n: usize) {
        self.finish_pending();
        if n == 9 || self.doc.scene(self.layer).is_none() {
            match self.doc.add_vector("Vector") {
                Ok(id) => {
                    self.select(id);
                    self.kit.vec_edit.selection.clear();
                }
                Err(e) => {
                    self.status = e;
                    return;
                }
            }
        }
        self.doc.mask_target = None;
        self.start_tool("vector");
        let v = &mut self.kit.vec_edit;
        v.mode = if n == 9 { 2 } else { n };
        v.pen = false;
        self.kit.shelf.active = SHELVES[7][v.mode];
        self.status = "Edit base geometry · Shift selects more · Esc cancels".into();
    }
    fn vector_finish(&mut self) {
        let d = self.kit.vec_edit.draft.take();
        self.kit.vec_edit.cancel();
        if let Some(d) = d {
            if self.kit.direct.identity == Some(self.identity()) {
                if let Err(e) = self.doc.install(d) {
                    self.kit.error = e;
                }
            }
            self.dirty = true;
            self.ws.layer_rev = None;
        }
        self.kit.direct.identity = Some(self.identity());
    }
    fn vector_preview(&mut self, sc: vg::Scene) {
        let mut d = self.doc.snapshot();
        match d.set_scene(self.layer, sc) {
            Ok(()) => {
                self.kit.vec_edit.draft = Some(d);
                self.kit.error.clear();
            }
            Err(e) => {
                self.kit.error = e;
                self.kit.vec_edit.cancel();
            }
        }
        self.dirty = true;
    }
    fn vector_events(&mut self, ui: &Ui, v: view::View, blocked: bool, input: &SensorFrame) {
        let ctx = ui.ctx();
        let events = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: m,
                    } => Some((*pos, *pressed, *pressed, m.shift, m.alt)),
                    Event::PointerMoved(pos) => {
                        Some((*pos, false, true, i.modifiers.shift, i.modifiers.alt))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        });
        for (pos, press, down, shift, alt) in events {
            self.vector_pointer(v, blocked, input, Some(pos), press, down, shift, alt);
        }
        if self.kit.vec_edit.drag.is_some() && !ctx.input(|i| i.pointer.primary_down()) {
            self.vector_finish();
        }
    }
    fn vector_pointer(
        &mut self,
        v: view::View,
        blocked: bool,
        input: &SensorFrame,
        pos: Option<Pos2>,
        press: bool,
        down: bool,
        shift: bool,
        alt: bool,
    ) {
        if self.play || self.pending_paint.is_some() {
            return;
        }
        let ve = &mut self.kit.vec_edit;
        if ve.drag.is_none() && (!press || blocked || pos.is_none_or(|x| !v.rect.contains(x))) {
            return;
        }
        let Some(pos) = pos else {
            if !down {
                self.vector_finish()
            }
            return;
        };
        let Some(base) = self.doc.scene(self.layer) else {
            return;
        };
        let p = v.point(pos);
        let tol = 10. / v.scale;
        let mut sc = if ve.drag.is_some() && matches!(ve.mode, 2 | 3 | 4 | 5 | 6 | 7) {
            ve.draft
                .as_ref()
                .and_then(|d| d.scene(self.layer))
                .unwrap_or(base)
        } else {
            base
        }
        .clone();
        ve.check(&sc);
        let mut changed = false;
        if press {
            let hit = sc.items.iter().rposition(|it| it.hit(p, tol * 0.65));
            let mut grip = Grip::Move;
            match ve.mode {
                0 => {
                    let mut picked = false;
                    if !ve.selection.is_empty() {
                        let h = box_handles(perimeter(vb(&sc, &ve.selection)), v.scale);
                        if let Some(i) = h.iter().position(|&q| art::dist(q, p) < tol) {
                            grip = if i == 4 {
                                Grip::Rotate
                            } else {
                                Grip::Corner(i)
                            };
                            picked = true;
                        }
                    }
                    if !picked {
                        let Some(i) = hit else {
                            ve.selection.clear();
                            return;
                        };
                        let g = sc.items[i].group;
                        if shift && ve.selection.contains(&i) {
                            ve.selection
                                .retain(|&j| j != i && (alt || g == 0 || sc.items[j].group != g));
                            return;
                        }
                        if !shift && !ve.selection.contains(&i) {
                            ve.selection.clear();
                        }
                        for (j, item) in sc.items.iter().enumerate() {
                            if (i == j || !alt && g != 0 && item.group == g)
                                && !ve.selection.contains(&j)
                            {
                                ve.selection.push(j);
                            }
                        }
                    }
                }
                1 | 8 => {
                    let mut found = None;
                    for &i in ve.selection.iter().rev() {
                        for (j, c) in sc.items[i].paths.iter().enumerate() {
                            for (k, n) in c.nodes.iter().enumerate() {
                                if art::dist(n.p, p) < tol {
                                    found = Some((i, j, k, Grip::Node));
                                } else if ve.mode == 1 && j == ve.path && k == ve.node {
                                    for (out, q) in [(true, n.out), (false, n.incoming)] {
                                        if art::dist(q, p) < tol {
                                            found = Some((i, j, k, Grip::Handle(out)))
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if let Some((i, j, k, g)) = found {
                        ve.pick(i);
                        ve.path = j;
                        ve.node = k;
                        grip = g;
                        if ve.mode == 8 {
                            let paths = &mut sc.items[i].paths;
                            if let Some(rest) = paths[j].trim(k) {
                                paths.push(rest)
                            }
                            self.vector_preview(sc);
                            self.vector_finish();
                            return;
                        }
                    } else {
                        if let Some(i) = hit {
                            ve.pick(i)
                        } else {
                            ve.selection.clear()
                        }
                        return;
                    }
                }
                7 => {
                    let mut end = true;
                    let existing = ve
                        .selection
                        .last()
                        .and_then(|&i| sc.items[i].gradient.as_ref());
                    if let Some(g) =
                        existing.filter(|g| art::dist(g.a, p) < tol || art::dist(g.b, p) < tol)
                    {
                        end = art::dist(g.b, p) < art::dist(g.a, p);
                    } else {
                        if let Some(i) = hit {
                            ve.pick(i)
                        }
                        let Some(&i) = ve.selection.last() else {
                            return;
                        };
                        let it = &mut sc.items[i];
                        let [r, g, b] = rgba(self.ink);
                        it.fill.get_or_insert([255; 4]);
                        it.gradient = Some(vg::Gradient {
                            a: p,
                            b: add(p, [1., 0.]),
                            radial: false,
                            stops: vec![(0., it.fill.unwrap_or([255; 4])), (1., [r, g, b, 255])],
                        });
                        changed = true;
                    }
                    grip = Grip::Gradient(end);
                }
                _ => {
                    let q = ve.snap(
                        p,
                        &sc,
                        [self.doc.width as f32, self.doc.height as f32],
                        5. / v.scale,
                    );
                    let [r, g, b] = rgba(self.ink);
                    let mut n = vg::Node::at(q);
                    if ve.mode == 2 && ve.pen && !ve.selection.is_empty() {
                        let c = &mut sc.items[*ve.selection.last().unwrap()].paths[ve.path];
                        if c.nodes.len() > 2 && art::dist(p, c.nodes[0].p) < tol {
                            c.closed = true;
                            ve.pen = false;
                            self.vector_preview(sc);
                            self.vector_finish();
                            return;
                        }
                        ve.node = c.nodes.len();
                        c.nodes.push(n);
                        grip = Grip::Add;
                    } else {
                        let variable = ve.mode == 3;
                        if variable {
                            n.pressure = input.pressure(pos, 0.85)
                        }
                        let mut it = vg::Item {
                            paths: vec![vg::Contour {
                                nodes: vec![n],
                                closed: false,
                            }],
                            stroke: Some([r, g, b, 255]),
                            opacity: self.ink.opacity,
                            width: (2. * self.ink.radius).clamp(0.1, 2048.),
                            variable,
                            seed: (self.doc.revision_number() as u32).wrapping_mul(7919)
                                ^ sc.items.len() as u32,
                            ..Default::default()
                        };
                        if variable {
                            it.taper = [[0., 0.], [0.15, 0.4], [0.6, 0.1]][ve.preset];
                        }
                        ve.pick(sc.items.len());
                        sc.items.push(it);
                        ve.pen = ve.mode == 2;
                        grip = match ve.mode {
                            2 => Grip::Add,
                            3 => Grip::Brush,
                            _ => Grip::Shape,
                        };
                    }
                    changed = true;
                }
            }
            ve.drag = Some((p, grip));
        }
        let Some((a, grip)) = ve.drag else { return };
        if !press
            && (p != a
                || matches!(
                    grip,
                    Grip::Move | Grip::Corner(_) | Grip::Node | Grip::Handle(_) | Grip::Rotate
                ) && ve.draft.is_some())
            && !ve.selection.is_empty()
        {
            changed = true;
            let i = *ve.selection.last().unwrap();
            let sel = ve.selection.clone();
            let size = [self.doc.width as f32, self.doc.height as f32];
            let mut q = if matches!(grip, Grip::Brush) {
                p
            } else {
                ve.snap(p, &sc, size, 5. / v.scale)
            };
            match grip {
                Grip::Move | Grip::Corner(_) | Grip::Rotate => {
                    let b = vb(&sc, &sel);
                    let m = mid(b[0], b[1]);
                    let mut origin = m;
                    let mut scale = [1., 1.];
                    let mut delta = [0., 0.];
                    let mut rotation = 0.;
                    let mut shear = 0.;
                    match grip {
                        Grip::Move => {
                            let t = add(m, sub(p, a));
                            delta = sub(ve.snap(t, &sc, size, 5. / v.scale), m);
                        }
                        Grip::Rotate => {
                            rotation = angle(bearing(m, p) - bearing(m, a), shift);
                        }
                        Grip::Corner(k) => {
                            origin = perimeter(b)[(k + 2) % 4];
                            for j in 0..2 {
                                if (a[j] - origin[j]).abs() > 0.001 {
                                    scale[j] = (q[j] - origin[j]) / (a[j] - origin[j]);
                                }
                            }
                            if alt && (a[1] - origin[1]).abs() > 0.001 {
                                shear = (q[0] - a[0]) / (a[1] - origin[1]);
                                scale = [1., 1.];
                            } else if shift {
                                scale[1] = scale[0];
                            }
                        }
                        _ => (),
                    }
                    for j in sel {
                        sc.items[j].map(
                            |x| {
                                let [x, y] = sub(x, origin);
                                add(
                                    add(origin, delta),
                                    turn([x * scale[0] + shear * y, y * scale[1]], rotation),
                                )
                            },
                            (scale[0] * scale[1]).abs().sqrt(),
                        );
                    }
                }
                Grip::Node | Grip::Handle(_) | Grip::Add => {
                    let node = &mut sc.items[i].paths[ve.path].nodes[ve.node];
                    if matches!(grip, Grip::Node) {
                        node.map(|x| add(x, sub(q, a)));
                    } else {
                        if matches!(grip, Grip::Add) {
                            node.linked = true;
                        }
                        if alt {
                            node.linked = false;
                        }
                        node.handle(!matches!(grip, Grip::Handle(false)), q);
                        if matches!(grip, Grip::Add) && node.linked {
                            node.incoming = sub(node.p, sub(q, node.p))
                        }
                    }
                }
                Grip::Brush => {
                    let c = &mut sc.items[i].paths[0];
                    let k = c.nodes.len() - 1;
                    let last = c.nodes[k].p;
                    q = vg::mix(last, p, if down { 1. - ve.stabilize } else { 1. });
                    if art::dist(q, last) > 2. / v.scale {
                        let mut node = vg::Node::at(q);
                        node.pressure = input.pressure(pos, 0.85);
                        c.nodes.push(node);
                        if k > 0 {
                            c.smooth(k, ve.smoothing)
                        }
                        ve.node = k + 1;
                    }
                }
                Grip::Shape => {
                    if shift {
                        let r = (q[0] - a[0]).abs().max((q[1] - a[1]).abs());
                        q = [
                            a[0] + r * (q[0] - a[0]).signum(),
                            a[1] + r * (q[1] - a[1]).signum(),
                        ];
                    }
                    sc.items[i].paths[0] = match ve.mode {
                        4 => vg::Contour::poly(&perimeter([a, q]), true),
                        5 => vg::Contour::ellipse(a, q),
                        _ => vg::Contour::poly(
                            &(0..6)
                                .map(|i| add(a, turn(sub(q, a), 60. * i as f32)))
                                .collect::<Vec<_>>(),
                            true,
                        ),
                    };
                }
                Grip::Gradient(end) => {
                    if let Some(g) = &mut sc.items[i].gradient {
                        if end { g.b = q } else { g.a = q }
                    }
                }
            }
        }
        if changed {
            if &sc != base {
                self.vector_preview(sc)
            } else {
                self.kit.vec_edit.draft = None;
                self.dirty = true;
            }
        }
        if !down {
            self.vector_finish();
        }
    }
    fn vector_overlay(&self, p: &egui::Painter, v: view::View) {
        if self.play {
            return;
        }
        let ve = &self.kit.vec_edit;
        let Some(sc) = ve.draft.as_ref().unwrap_or(&self.doc).scene(self.layer) else {
            return;
        };
        if ve.selection.is_empty() || ve.selection.iter().any(|&i| i >= sc.items.len()) {
            return;
        }
        let col = self.ws.colors.accent;
        let line = |a, b| {
            p.line_segment([v.screen(a), v.screen(b)], Stroke::new(1.4, col));
        };
        let dot = |q, active| {
            let q = v.screen(q);
            let r = if active { 5. } else { 3.6 };
            p.circle(
                q,
                r,
                if active { col } else { Color32::WHITE },
                Stroke::new(1.5, if active { Color32::WHITE } else { col }),
            );
        };
        if ve.mode == 0 {
            let h = box_handles(perimeter(vb(sc, &ve.selection)), v.scale);
            for i in 0..4 {
                line(h[i], h[(i + 1) % 4])
            }
            line(mid(h[0], h[1]), h[4]);
            for q in h {
                dot(q, true)
            }
        }
        for &i in &ve.selection {
            let it = &sc.items[i];
            if ve.mode == 7 {
                if let Some(g) = &it.gradient {
                    line(g.a, g.b);
                    dot(g.a, true);
                    dot(g.b, false)
                }
                continue;
            }
            for (j, c) in it.paths.iter().enumerate() {
                let points = c
                    .flatten(0.6 / v.scale)
                    .into_iter()
                    .map(|(q, _)| v.screen(q))
                    .collect::<Vec<_>>();
                if points.len() > 1 {
                    p.add(egui::Shape::line(points, Stroke::new(1.3, col)));
                }
                if matches!(ve.mode, 1 | 2 | 8) {
                    for (k, n) in c.nodes.iter().enumerate() {
                        let selected = j == ve.path && ve.node == k;
                        if selected {
                            for t in [n.incoming, n.out] {
                                if t != n.p {
                                    line(n.p, t);
                                    dot(t, false)
                                }
                            }
                        }
                        dot(n.p, selected);
                    }
                }
            }
        }
        if let Some(x) = ve.guide[0] {
            line([x, -50000.], [x, 50000.])
        }
        if let Some(y) = ve.guide[1] {
            line([-50000., y], [50000., y])
        }
    }
    fn vector_panel(&mut self, ctx: &Context, canvas: Rect, left: bool, expanded: bool) {
        let c = self.ws.colors;
        let id = egui::Id::unique("Vector studio");
        let mut layout = self.ws.prefs.vector_panel;
        let mode = self.kit.vec_edit.mode;
        let bounds = canvas.shrink(8.);
        let manual = layout.sizes[mode].map(Vec2::from);
        let natural = match mode {
            1 | 2 | 8 => 394.,
            3 => 374.,
            7 => 366.,
            _ => 352.,
        };
        let side = left ^ self.ws.prefs.left;
        let preferred = manual.map_or(natural, |v| v.x);
        let width = if manual.is_some() {
            preferred
        } else {
            travel(ctx, id.with("width"), preferred)
        };
        let width = width.max(326.).min(bounds.width());
        let w = width - 28.;
        let off = if expanded && canvas.width() > width + 348. {
            318.
        } else {
            0.
        };
        let anchor = pos2(
            if side {
                bounds.right() - width - 4. - off
            } else {
                bounds.left() + 4. + off
            },
            bounds.top() + if off > 0. { 0. } else { 50. },
        );
        let pos = layout.pos.map(Pos2::from).unwrap_or(anchor);
        let height = manual
            .map_or(bounds.height(), |v| v.y.max(244.))
            .min(bounds.height());
        let reveal = motion(ctx, id.with("unfold"), !layout.mini, OPEN);

        let mut command = None;
        let mut raster = false;
        let ve = &mut self.kit.vec_edit;
        let scene = ve.draft.as_ref().unwrap_or(&self.doc).scene(self.layer);
        let missing = scene.is_none();
        let mut sc = scene.cloned().unwrap_or_default();
        ve.check(&sc);
        let [r, g, b] = rgba(self.ink);
        let area = egui::Area::new(id)
            .order(egui::Order::Foreground)
            .default_size(vec2(width, 52.))
            .current_pos(pos)
            .constrain_to(bounds)
            .movable(true)
            .show(ctx, |ui| {
                let panel = surface(c, true)
                    .inner_margin(egui::Margin {
                        left: 14,
                        right: 14,
                        top: 10,
                        bottom: 15,
                    })
                    .show(ui, |ui| {
                        ui.set_width(w);
                        ui.spacing_mut().item_spacing = vec2(7., 6.);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(cmd(SHELVES[7][mode]).title)
                                    .font(semi(17.))
                                    .color(c.accent),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .button("Done")
                                        .on_hover_text("Return to painting")
                                        .clicked()
                                    {
                                        command = Some("brush");
                                    }
                                    if ui
                                        .button(if layout.mini { "+" } else { "−" })
                                        .on_hover_text(if layout.mini {
                                            "Restore vector settings"
                                        } else {
                                            "Minimize vector settings"
                                        })
                                        .clicked()
                                    {
                                        layout.mini = !layout.mini;
                                    }
                                    if manual.is_some()
                                        && !layout.mini
                                        && ui
                                            .button("Auto")
                                            .on_hover_text("Fit this tool to its contents")
                                            .clicked()
                                    {
                                        layout.sizes[mode] = None;
                                    }
                                },
                            );
                        });
                        if reveal <= 0. {
                            return;
                        }
                        if missing {
                            ui.label("Select a vector layer to edit its paths.");
                            if ui.button("+ Vector layer").clicked() {
                                command = Some("vnew")
                            }
                            return;
                        }
                        ui.horizontal(|ui| {
                            for (k, title) in
                                ["Move", "Nodes", "Pen", "Brush", "Fill"].iter().enumerate()
                            {
                                let m = [0, 1, 2, 3, 7][k];
                                if ui
                                    .selectable_label(ve.mode == m, *title)
                                    .on_hover_text(cmd(SHELVES[7][m]).title)
                                    .clicked()
                                {
                                    command = Some(SHELVES[7][m])
                                }
                            }
                        });
                        ui.separator();
                        let room = (height - 27.).max(80.);
                        inspector_body(
                            ui,
                            id.with(mode),
                            room * reveal,
                            manual.is_some(),
                            true,
                            |ui| {
                                ui.set_width(w - 7.);
                                ui.spacing_mut().slider_width = (w - 156.).max(130.);
                                ui.weak(
                                    [
                                        "Shift adds · Alt isolates or skews a corner",
                                        "Drag points or handles · Alt unlinks",
                                        "Click to add · Drag for a curve",
                                        "Pressure paths · Choose Paint for texture",
                                        "Drag a box · Shift for a square",
                                        "Drag bounds · Shift for a circle",
                                        "Drag from the center",
                                        "Drag across a shape to set the fill",
                                        "Pick a path, then a node to split",
                                    ][ve.mode],
                                );
                                if ve.mode == 2
                                    && ve.pen
                                    && ui.button("Start another path").clicked()
                                {
                                    ve.pen = false;
                                    ve.selection.clear();
                                }
                                if ve.mode == 3 {
                                    chips(ui, &mut ve.preset, &["Round", "Ink", "Flick"]);
                                    vector_slider(
                                        ui,
                                        "Smoothing",
                                        egui::Slider::new(&mut ve.smoothing, 0.0..=1.)
                                            .fixed_decimals(2),
                                    );
                                    vector_slider(
                                        ui,
                                        "Stabilization",
                                        egui::Slider::new(&mut ve.stabilize, 0.0..=0.9)
                                            .fixed_decimals(2),
                                    );
                                }
                                if let Some(&i) = ve.selection.last() {
                                    if ve.mode == 0 {
                                        let [a, b] = vb(&sc, &ve.selection);
                                        let mut xy = a;
                                        ui.horizontal(|ui| {
                                            for (j, label) in ["X ", "Y "].iter().enumerate() {
                                                ui.add(
                                                    egui::DragValue::new(&mut xy[j])
                                                        .speed(0.2)
                                                        .prefix(*label),
                                                );
                                            }
                                        });
                                        if xy != a {
                                            let diff = sub(xy, a);
                                            for &j in &ve.selection {
                                                sc.items[j].map(|x| add(x, diff), 1.);
                                            }
                                        }
                                        ui.weak(format!(
                                            "{:.1} × {:.1} px · control bounds",
                                            b[0] - a[0],
                                            b[1] - a[1]
                                        ));
                                    }
                                    if matches!(ve.mode, 1 | 2 | 8) {
                                        let paths = &mut sc.items[i].paths;
                                        let path = &mut paths[ve.path];
                                        let k = ve.node;
                                        ui.horizontal(|ui| {
                                            ui.strong(format!(
                                                "Node {} / {}",
                                                k + 1,
                                                path.nodes.len()
                                            ));
                                            ui.checkbox(
                                                &mut path.nodes[k].linked,
                                                "Linked handles",
                                            );
                                        });
                                        ui.horizontal(|ui| {
                                            if ui.button("Smooth").clicked() {
                                                path.smooth(k, 1.);
                                            }
                                            if ui.button("Corner").clicked() {
                                                path.nodes[k].linked = false;
                                            }
                                            if ui.button("Straight").clicked() {
                                                let n = &mut path.nodes[k];
                                                n.linked = false;
                                                n.incoming = n.p;
                                                n.out = n.p;
                                            }
                                        });
                                        let mut part = None;
                                        ui.horizontal_wrapped(|ui| {
                                            let len = path.nodes.len();
                                            if ui
                                                .add_enabled(
                                                    len > 1 && (path.closed || k + 1 < len),
                                                    Button::new("Insert"),
                                                )
                                                .on_hover_text("Bisect the next curve")
                                                .clicked()
                                            {
                                                ve.node = path.insert(k, 0.5);
                                            }
                                            if ui
                                                .add_enabled(len > 1, Button::new("Remove"))
                                                .clicked()
                                            {
                                                path.nodes.remove(k);
                                                ve.node = k.saturating_sub(1);
                                            }
                                            if ui.button("Break").clicked() {
                                                part = path.trim(k);
                                            }
                                            if ui
                                                .button(if path.closed { "Open" } else { "Close" })
                                                .clicked()
                                            {
                                                path.closed = !path.closed;
                                                ve.pen = false;
                                            }
                                        });
                                        let node = &mut path.nodes[ve.node];
                                        let mut q = node.p;
                                        ui.horizontal(|ui| {
                                            for (j, l) in ["X ", "Y "].iter().enumerate() {
                                                ui.add(
                                                    egui::DragValue::new(&mut q[j])
                                                        .prefix(*l)
                                                        .speed(0.2),
                                                );
                                            }
                                        });
                                        if q != node.p {
                                            let d = sub(q, node.p);
                                            node.map(|x| add(x, d));
                                        }
                                        if let Some(c) = part {
                                            paths.push(c)
                                        }
                                        if paths.len() > 1
                                            && paths.iter().all(|c| !c.closed)
                                            && ui.button("Join subpaths").clicked()
                                        {
                                            let c = paths.remove(1);
                                            paths[0].nodes.extend(c.nodes);
                                            ve.path = 0;
                                            ve.node = 0;
                                        }
                                    }
                                    let it = &mut sc.items[i];
                                    ui.separator();
                                    ui.horizontal(|ui| {
                                        for (l, x) in
                                            [("Fill", &mut it.fill), ("Stroke", &mut it.stroke)]
                                        {
                                            let mut enabled = x.is_some();
                                            if ui.checkbox(&mut enabled, l).changed() {
                                                *x = enabled.then_some([r, g, b, 255]);
                                                if l == "Fill" {
                                                    it.gradient = None;
                                                }
                                            }
                                            if let Some(ink) = x {
                                                ui.color_edit_button_srgba_unmultiplied(ink);
                                            }
                                        }
                                    });
                                    if let Some(g) = &mut it.gradient {
                                        let mut clear = false;
                                        ui.horizontal(|ui| {
                                            ui.checkbox(&mut g.radial, "Radial");
                                            ui.color_edit_button_srgba_unmultiplied(
                                                &mut g.stops[0].1,
                                            );
                                            ui.color_edit_button_srgba_unmultiplied(
                                                &mut g.stops.last_mut().unwrap().1,
                                            );
                                            clear = ui.button("Solid").clicked();
                                        });
                                        if clear {
                                            it.fill = Some(g.stops[0].1);
                                            it.gradient = None;
                                        }
                                    }
                                    if it.stroke.is_some() {
                                        vector_slider(
                                            ui,
                                            "Width",
                                            egui::Slider::new(&mut it.width, 0.1..=256.)
                                                .clamping(egui::SliderClamping::Edits)
                                                .logarithmic(true)
                                                .suffix(" px"),
                                        );
                                    }
                                    vector_slider(
                                        ui,
                                        "Opacity",
                                        egui::Slider::new(&mut it.opacity, 0.0..=1.)
                                            .fixed_decimals(2),
                                    );
                                    use prowiggly_engine::BrushPlayback;
                                    ui.horizontal_wrapped(|ui| {
                                        let mut wig = it.wig.is_some();
                                        if ui
                                            .checkbox(&mut wig, "Wiggle")
                                            .on_hover_text(
                                                "Three held positions · edit the base path",
                                            )
                                            .changed()
                                        {
                                            it.wig = wig.then(Default::default);
                                        }
                                        if let Some(w) = &mut it.wig {
                                            let mut random =
                                                w.playback == BrushPlayback::Randomized;
                                            if ui.checkbox(&mut random, "Seeded shuffle").changed()
                                            {
                                                w.playback = if random {
                                                    BrushPlayback::Randomized
                                                } else {
                                                    BrushPlayback::Sequential
                                                };
                                            }
                                        }
                                    });
                                    if let Some(w) = &mut it.wig {
                                        vector_slider(
                                            ui,
                                            "Drift",
                                            egui::Slider::new(&mut w.position, 0.0..=16.)
                                                .suffix(" px"),
                                        );
                                        vector_slider(
                                            ui,
                                            "Cycles",
                                            egui::Slider::new(
                                                &mut w.cycles,
                                                1..=(self.doc.frames / 3).clamp(1, 64),
                                            ),
                                        );
                                        vector_slider(
                                            ui,
                                            "Phase",
                                            egui::Slider::new(&mut w.phase_degrees, 0..=359)
                                                .suffix("°"),
                                        );
                                    }
                                }
                                let has_selection = !ve.selection.is_empty();
                                ui.separator();
                                let detail_id = id.with(("details", mode));
                                let mut details = ctx
                                    .data_mut(|d| d.get_temp::<Option<usize>>(detail_id))
                                    .unwrap_or_else(|| (mode == 0).then_some(1));
                                ui.horizontal_wrapped(|ui| {
                                    for (k, title) in ["Stroke & blend", "Objects", "Layer"]
                                        .into_iter()
                                        .enumerate()
                                    {
                                        if k < 2 && !has_selection {
                                            continue;
                                        }
                                        let on = details == Some(k);
                                        let sign = if on { "−" } else { "+" };
                                        if ui
                                            .selectable_label(on, format!("{title}  {sign}"))
                                            .clicked()
                                        {
                                            details = (!on).then_some(k);
                                            ctx.data_mut(|d| d.insert_temp(detail_id, details));
                                        }
                                    }
                                });
                                if let Some(&i) = ve.selection.last() {
                                    let it = &mut sc.items[i];
                                    if details == Some(0) {
                                        ui.scope(|ui| {
                                            use prowiggly_engine::Blend::*;
                                            egui::ComboBox::from_id_salt("blend vector")
                                                .selected_text(format!("{:?}", it.blend))
                                                .show_ui(ui, |ui| {
                                                    for b in [
                                                        Normal, Multiply, Screen, Overlay, Darken,
                                                        Lighten, Difference,
                                                    ] {
                                                        ui.selectable_value(
                                                            &mut it.blend,
                                                            b,
                                                            format!("{b:?}"),
                                                        );
                                                    }
                                                });
                                            if it.stroke.is_none() {
                                                return;
                                            }
                                            ui.checkbox(&mut it.variable, "Pressure outline");
                                            if it.variable {
                                                ui.add(
                                                    egui::Slider::new(
                                                        &mut it.paths[ve.path].nodes[ve.node]
                                                            .pressure,
                                                        0.0..=2.,
                                                    )
                                                    .text("Pressure"),
                                                );
                                                for (j, title) in
                                                    ["Start taper", "End taper"].iter().enumerate()
                                                {
                                                    ui.add(
                                                        egui::Slider::new(
                                                            &mut it.taper[j],
                                                            0.0..=1.,
                                                        )
                                                        .text(*title),
                                                    );
                                                }
                                            } else {
                                                ui.weak("Ends");
                                                chips(
                                                    ui,
                                                    &mut it.cap,
                                                    &["Butt", "Round", "Square"],
                                                );
                                                ui.weak("Joins");
                                                chips(
                                                    ui,
                                                    &mut it.join,
                                                    &["Miter", "Round", "Bevel"],
                                                );
                                                let mut on = !it.dash.is_empty();
                                                if ui.checkbox(&mut on, "Dashed").changed() {
                                                    it.dash =
                                                        if on { vec![12., 8.] } else { vec![] }
                                                }
                                                if on {
                                                    ui.horizontal(|ui| {
                                                        for (j, l) in
                                                            ["Dash ", "Gap "].iter().enumerate()
                                                        {
                                                            ui.add(
                                                                egui::DragValue::new(
                                                                    &mut it.dash[j],
                                                                )
                                                                .range(0.01..=4096.)
                                                                .prefix(*l),
                                                            );
                                                        }
                                                    });
                                                }
                                            }
                                        });
                                    }
                                    if details == Some(1) {
                                        ui.separator();
                                        if ve.selection.len() > 1 {
                                            ui.label(format!(
                                                "{} objects · style edits last",
                                                ve.selection.len()
                                            ));
                                        }
                                        if let Err(e) = vector_ops(ui, ve, &mut sc) {
                                            self.kit.error = e;
                                        }
                                    }
                                }
                                if details == Some(2) {
                                    ui.scope(|ui|{
                                let mut snap = !ve.loose;
                                if ui
                                    .checkbox(&mut snap, "Snap to centers and edges")
                                    .changed()
                                {
                                    ve.loose = !snap;
                                }
                                ui.horizontal(|ui| {
                                    if ui.button("+ Layer").clicked() {
                                        command = Some("vnew")
                                    }
                                    if ui.button("Static SVG…").clicked() {
                                        command = Some("svgout")
                                    }
                                });
                                if !ve.confirm {
                                    if ui.button("Rasterize…").clicked() {
                                        ve.confirm = true;
                                    }
                                } else {
                                    ui.label("Replace paths and motion with pixels at this pose?");
                                    if ui.button("Rasterize frame").clicked() {
                                        raster = true;
                                    }
                                }
                            });
                                }
                                if !self.kit.error.is_empty() {
                                    ui.colored_label(c.accent, &self.kit.error);
                                }
                            },
                        );
                    });
                if !layout.mini && reveal >= 1. && !missing {
                    layout.resize(ui, panel.response.rect, mode, bounds, side, c);
                }
            });
        if area.response.dragged() {
            layout.pos = Some(area.response.rect.min.into());
        }
        self.ws.prefs.vector_panel = layout;
        self.guard(ctx, area.response.rect, false);
        if self
            .kit
            .vec_edit
            .draft
            .as_ref()
            .unwrap_or(&self.doc)
            .scene(self.layer)
            .is_some_and(|s| s != &sc)
        {
            self.vector_preview(sc);
        }
        if self.kit.vec_edit.drag.is_none()
            && self.kit.vec_edit.draft.is_some()
            && !ctx.input(|i| i.pointer.primary_down())
            && !ctx.text_edit_focused()
        {
            self.vector_finish();
        }
        if raster {
            self.vector_finish();
            let mut d = self.doc.snapshot();
            match d
                .rasterize(self.layer, self.frame)
                .and_then(|_| self.doc.install(d))
            {
                Ok(()) => {
                    self.dirty = true;
                    self.stop_tool()
                }
                Err(e) => self.kit.error = e,
            }
        }
        if let Some(id) = command {
            self.run(id, ctx);
        }
    }
}
fn vector_slider(ui: &mut Ui, label: &str, slider: egui::Slider<'_>) {
    ui.horizontal(|ui| {
        let x = ui.next_widget_position().x;
        let r = ui.label(label);
        ui.add_space((x + 90. - ui.next_widget_position().x).max(0.));
        ui.spacing_mut().slider_width = (ui.available_width() - 74.).max(110.);
        ui.add(slider).labelled_by(r.id);
    });
}
fn vector_ops(ui: &mut Ui, ve: &mut VecEdit, s: &mut vg::Scene) -> ResultT<()> {
    let mut sel = ve.selection.clone();
    sel.sort_unstable();
    let mut action = "";
    ui.horizontal(|ui| {
        for key in ["Duplicate", "Delete", "Back", "Front"] {
            if ui.button(key).clicked() {
                action = key
            }
        }
    });
    let mut op = None;
    if sel.len() > 1 {
        ui.horizontal(|ui| {
            for key in ["Group", "Align X", "Align Y"] {
                if ui.button(key).clicked() {
                    action = key
                }
            }
        });
        if sel.len() == 2 {
            ui.collapsing("Combine paths", |ui| {
                ui.weak("Closed curves are flattened to line segments. Uses the lower style.");
                ui.horizontal_wrapped(|ui| {
                    for (j, l) in ["Union", "Subtract", "Intersect", "Exclude"]
                        .iter()
                        .enumerate()
                    {
                        if ui.button(*l).clicked() {
                            op = Some(j)
                        }
                    }
                    if ui.button("Join open ends").clicked() {
                        action = "join";
                    }
                });
            });
        }
    }
    if sel.iter().any(|i| s.items[*i].group != 0) && ui.button("Ungroup").clicked() {
        action = "ungroup";
    }
    let id = s
        .items
        .iter()
        .map(|it| it.group)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    if op.is_some() || action == "join" {
        let a = sel[0];
        let b = sel[1];
        for &i in &sel {
            let it = &s.items[i];
            if it.wig.is_some() || it.paths.len() != 1 || !it.clip.is_empty() || it.variable {
                return Err("Combine two static, unclipped, constant-width paths".into());
            }
        }
        let mut c = s.items[a].paths[0].clone();
        let d = &s.items[b].paths[0];
        let paths = if let Some(op) = op {
            vg::boolean(&c, d, op)?
        } else {
            if c.closed || d.closed {
                return Err("Choose two open paths".into());
            }
            c.nodes.extend(d.nodes.iter().cloned());
            vec![c]
        };
        s.items[a].paths = paths;
        s.items[a].evenodd = true;
        s.items.remove(b);
        ve.pick(a);
    } else {
        match action {
            "Align X" | "Align Y" => {
                let [a, b] = vb(s, &sel);
                let k = usize::from(action == "Align Y");
                for i in sel {
                    let [u, v] = s.items[i].bounds();
                    let mut delta = [0., 0.];
                    delta[k] = mid(a, b)[k] - mid(u, v)[k];
                    s.items[i].map(|x| add(x, delta), 1.);
                }
            }
            "Group" | "ungroup" => {
                for i in sel {
                    s.items[i].group = if action == "Group" { id } else { 0 }
                }
            }
            "Front" | "Back" | "Delete" | "Duplicate" => {
                let mut items = sel.iter().map(|&i| s.items[i].clone()).collect::<Vec<_>>();
                if action == "Duplicate" {
                    for it in &mut items {
                        it.map(|p| add(p, [14., 14.]), 1.);
                        if it.group > 0 {
                            it.group = id
                        }
                    }
                } else {
                    for &i in sel.iter().rev() {
                        s.items.remove(i);
                    }
                }
                if action == "Delete" {
                    ve.selection.clear()
                } else {
                    let start = if action == "Back" { 0 } else { s.items.len() };
                    ve.selection = (start..start + items.len()).collect();
                    s.items.splice(start..start, items);
                }
            }
            _ => (),
        }
    }
    Ok(())
}

impl App {
    pub(super) fn proof_left(&self) -> bool {
        self.ws.prefs.opt.side
    }
}
impl Kit {
    pub(super) fn clear_vector_selection(&mut self) {
        self.vec_edit.selection.clear();
        self.vec_edit.pen = false;
    }
}
