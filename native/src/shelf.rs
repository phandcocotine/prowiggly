const GROUP_NAMES: [&str; 8] = [
    "Paint",
    "Shapes and text",
    "Selection",
    "Transform and deform",
    "Adjustments and filters",
    "Drawing assistance",
    "Canvas and workspace",
    "Vector",
];
const SHELVES: [&[&str]; 8] = [
    &["brush", "erase", "smudge", "bucket", "gradient", "sample"],
    &[
        "art1_0", "art1_1", "art1_2", "art1_3", "art1_4", "art1_5", "art1_6", "letter",
    ],
    &["art2_0", "art2_1", "art2_2", "art2_3", "art2_4"],
    &["warp", "art3_1", "art3_2", "liquify"],
    &[
        "art4_0", "art4_1", "art4_2", "art4_3", "art4_4", "art4_5", "art4_6", "art4_7", "art4_8",
        "art4_9",
    ],
    &[
        "assistpaint",
        "art5_1",
        "art5_2",
        "art5_3",
        "art5_4",
        "art5_5",
        "quickshape",
    ],
    &[
        "canvasedit",
        "times",
        "reference",
        "setref",
        "annotate",
        "fit",
        "mirror",
        "colorspace",
    ],
    &[
        "vmove", "vnode", "vpen", "vbrush", "vrect", "voval", "vpoly", "vgrad", "vtrim", "vnew",
    ],
];
const CATEGORY: [&str; 8] = [
    "Paint",
    "Shapes",
    "Select",
    "Transform",
    "Adjust",
    "Assist",
    "Canvas",
    "Vector",
];
fn shelf_index(id: &str) -> Option<(usize, usize)> {
    SHELVES
        .iter()
        .enumerate()
        .find_map(|(i, v)| v.iter().position(|&s| s == id).map(|n| (i, n)))
}
fn known_tool(id: &str) -> Option<&'static str> {
    shelf_index(id).map(|(i, n)| SHELVES[i][n])
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct ToolShelf {
    expanded: bool,
    pin: bool,
    docked: bool,
    pos: Option<Pt>,
    category: usize,
    last: Vec<usize>,
    recent: Vec<String>,
    favorites: Vec<String>,
    sets: Vec<Loadout>,
    flat: bool,
}
impl Default for ToolShelf {
    fn default() -> Self {
        Self {
            expanded: false,
            pin: false,
            docked: true,
            pos: None,
            category: 0,
            last: vec![0; 8],
            recent: vec![],
            favorites: [
                "brush", "erase", "art2_0", "warp", "bucket", "gradient", "letter", "liquify",
            ]
            .map(str::to_string)
            .to_vec(),
            sets: vec![],
            flat: false,
        }
    }
}
impl ToolShelf {
    fn clean(&mut self) {
        self.sets.truncate(24);
        if self.last.len() == 7 && self.category >= 7 {
            self.category = self.category.saturating_add(1)
        }
        self.last.resize(8, 0);
        self.category = self.category.min(9 + self.sets.len());
        for (i, v) in self.last.iter_mut().enumerate() {
            *v = (*v).min(SHELVES[i].len() - 1);
        }
        for ids in [&mut self.favorites, &mut self.recent]
            .into_iter()
            .chain(self.sets.iter_mut().map(|s| &mut s.ids))
        {
            ids.retain(|s| known_tool(s).is_some());
            ids.truncate(48);
        }
        self.favorites.truncate(10);
    }
    fn remember(&mut self, c: usize, n: usize) {
        self.last[c] = n;
        let id = SHELVES[c][n];
        self.recent.retain(|x| x != id);
        self.recent.insert(0, id.into());
        self.recent.truncate(8);
        if self.category < 8 {
            self.category = c;
        }
        if !self.pin {
            self.expanded = false;
        }
    }
    fn items(&self, c: usize) -> Vec<&'static str> {
        if c < 8 {
            return SHELVES[c].to_vec();
        }
        let list = match c {
            8 => &self.favorites,
            9 => &self.recent,
            _ => &self.sets[c - 10].ids,
        };
        list.iter().filter_map(|id| known_tool(id)).collect()
    }
}
#[derive(Default)]
struct ShelfState {
    search: String,
    name: String,
    manage: bool,
    wheel: Option<ToolRing>,
    active: &'static str,
    fold: bool,
}
struct ToolRing {
    at: Pos2,
    category: Option<usize>,
    index: usize,
    keyboard: bool,
}
impl App {
    fn shelf_reset(&mut self) {
        self.kit.shelf.search.clear();
        self.kit.shelf.manage = false;
    }
    fn choose_tool(&mut self, id: &'static str, c: usize, n: usize, ctx: &Context) -> bool {
        if c == 2 && self.kit.p.tool != "selectarea" {
            self.kit.direct.previous = if self.kit.p.tool == "vector" {
                SHELVES[7][self.kit.vec_edit.mode]
            } else if self.erase {
                "erase"
            } else if self.kit.p.tool.is_empty() {
                "brush"
            } else {
                self.kit.p.tool
            };
        }
        self.ws.prefs.tools.remember(c, n);
        self.kit.shelf.active = id;
        self.kit.shelf.fold = false;
        self.shelf_reset();
        if c == 7 {
            self.vector_tool(n);
            return true;
        }
        if !id.starts_with("art") {
            return false;
        }
        let key = ["", "shapes", "selectarea", "warp", "adjust", "assistpaint"][c];
        self.start_tool(key);
        let k = &mut self.kit;
        match c {
            1 => k.p.shape = n,
            2 => k.p.mode = n,
            3 => {
                k.p.mode = n;
                k.p.warp.grid([0, 1, 3][n]);
            }
            4 => {
                k.p.fx = Effect::new(n);
            }
            5 => {
                k.assist.show = true;
                match n {
                    1 => k.assist.grid = true,
                    2 => k.assist.sym = 1,
                    _ => k.assist.persp = n - 2,
                }
                self.persist_guides();
            }
            _ => (),
        }
        ctx.request_repaint();
        true
    }
    fn open_wheel(&mut self, ctx: &Context) {
        self.ws.prefs.tools.expanded &= self.ws.prefs.tools.pin;
        let at = ctx
            .pointer_hover_pos()
            .unwrap_or(ctx.content_rect().center());
        self.ws.wheel = None;
        let s = &self.ws.prefs.tools;
        self.kit.shelf.wheel = Some(ToolRing {
            at,
            category: (s.flat && !s.favorites.is_empty()).then_some(8),
            index: 0,
            keyboard: false,
        });
    }
    fn wheel_choose(&mut self, n: usize, ctx: &Context) {
        let Some(w) = &mut self.kit.shelf.wheel else {
            return;
        };
        let s = &self.ws.prefs.tools;
        if let Some(c) = w.category {
            if let Some(&id) = s.items(c).get(n) {
                self.kit.shelf.wheel = None;
                self.ws.ctrl.suppress = true;
                self.run(id, ctx);
            }
        } else if n < 8 {
            w.category = Some(n);
            w.index = s.last[n];
            w.keyboard = true;
        }
    }
    fn wheel_key(&mut self, ctx: &Context, key: Key) {
        let Some(w) = &mut self.kit.shelf.wheel else {
            return;
        };
        let n = w
            .category
            .map_or(8, |c| self.ws.prefs.tools.items(c).len())
            .max(1);
        w.keyboard = true;
        match key {
            Key::Escape => self.kit.shelf.wheel = None,
            Key::Backspace => {
                w.category = None;
                w.index = 0;
            }
            Key::ArrowLeft | Key::ArrowUp => w.index = (w.index + n - 1) % n,
            Key::ArrowRight | Key::ArrowDown => w.index = (w.index + 1) % n,
            Key::Enter | Key::Space => {
                let i = w.index;
                self.wheel_choose(i, ctx);
            }
            _ => {
                if let Some(i) = [
                    Key::Num1,
                    Key::Num2,
                    Key::Num3,
                    Key::Num4,
                    Key::Num5,
                    Key::Num6,
                    Key::Num7,
                    Key::Num8,
                    Key::Num9,
                    Key::Num0,
                ]
                .iter()
                .position(|&a| a == key)
                {
                    self.wheel_choose(i, ctx)
                }
            }
        }
    }
    fn tool_ring(&mut self, ctx: &Context, canvas: Rect) {
        let Some(w) = &mut self.kit.shelf.wheel else {
            return;
        };
        self.ws.blocked = true;
        let c = self.ws.colors;
        let s = &self.ws.prefs.tools;
        let items = w.category.map(|i| s.items(i)).unwrap_or_default();
        let count = if w.category.is_none() { 8 } else { items.len() };
        if count == 0 {
            self.kit.shelf.wheel = None;
            return;
        }
        let bounds = if canvas.height() < 355. {
            ctx.content_rect()
        } else {
            canvas
        };
        let r = (bounds.width().min(bounds.height()) * 0.5 - 5.).clamp(50., 191.);
        let center = bounds.shrink(r + 4.).clamp(w.at);
        let p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::unique("tool ring"),
        ));
        let step = std::f32::consts::TAU / count as f32;
        let delta = ctx.pointer_hover_pos().unwrap_or(center) - center;
        let d = delta.length();
        if ctx.input(|i| i.pointer.delta().length() > 1.) {
            w.keyboard = false;
        }
        if d > r * 0.25 && !w.keyboard {
            w.index =
                ((delta.x.atan2(-delta.y) / step).round() as i32).rem_euclid(count as i32) as usize;
        }
        let hot = w.index.min(count - 1);
        p.circle_filled(center, r + 3., c.panel.gamma_multiply(0.97));
        p.circle_stroke(center, r + 3., Stroke::new(1., c.edge));
        let at = |a: f32, dist: f32| center + vec2(a.sin(), -a.cos()) * dist;
        for i in 0..count {
            let a = step * i as f32;
            let chosen = i == hot && (d > r * 0.25 || w.keyboard);
            if chosen {
                let mut wedge = vec![center];
                for j in 0..=24 {
                    wedge.push(at(a + step * (j as f32 / 24. - 0.5), r));
                }
                p.add(egui::Shape::convex_polygon(
                    wedge,
                    c.selection,
                    Stroke::NONE,
                ));
            }
            let (name, cat, idx) = if w.category.is_none() {
                (CATEGORY[i], i, if i == 1 { 6 } else { 0 })
            } else {
                let (g, j) = shelf_index(items[i]).unwrap();
                (cmd(items[i]).title, g, j)
            };
            let col = if chosen { c.accent } else { c.text };
            let xy = at(a, r * 0.67);
            tool_glyph(&self.ws, &p, cat, idx, xy - vec2(0., 9.), col);
            p.text(
                xy + vec2(0., 11.),
                Align2::CENTER_CENTER,
                short_label(name, if count > 8 { 10 } else { 13 }),
                semi(if r < 160. { 11. } else { 13. }),
                col,
            );
            p.text(
                at(a, r * 0.91),
                Align2::CENTER_CENTER,
                format!("{}", (i + 1) % 10),
                semi(10.),
                muted(c),
            );
        }
        p.circle_filled(center, r * 0.27, c.toolbar);
        let label = match w.category {
            None => "Tools",
            Some(8) => "Favorites",
            Some(i) => CATEGORY[i],
        };
        p.text(center, Align2::CENTER_CENTER, label, semi(13.), c.accent);
        if ctx
            .input(|i| i.pointer.primary_clicked() || i.pointer.primary_released() && d > r * 0.35)
        {
            if d > r + 8. {
                self.kit.shelf.wheel = None;
            } else if d < r * 0.27 {
                if w.category.is_some() {
                    w.category = None;
                    w.index = 0;
                } else {
                    self.kit.shelf.wheel = None;
                }
            } else {
                self.wheel_choose(hot, ctx);
            }
        }
    }
}

fn tool_glyph(ws: &Workspace, p: &egui::Painter, g: usize, i: usize, pt: Pos2, col: Color32) {
    if g == 0 && i < 3 && !ws.prefs.icons && ws.atlas.is_some() {
        let a = Rect::from_center_size(pt + vec2(0., 13.), vec2(20., 48.));
        ws.draw(
            &p.with_clip_rect(p.clip_rect().intersect(a.with_max_y(pt.y + 11.))),
            [41, 44, 42][i],
            a,
            Color32::WHITE,
        );
        return;
    }
    let st = Stroke::new(1.65, col);
    let line = |a: Vec2, b: Vec2| {
        p.line_segment([pt + a, pt + b], st);
    };
    let rect = |a: Vec2, b: Vec2, r: f32| {
        p.rect_stroke(
            Rect::from_min_max(pt + a, pt + b),
            r,
            st,
            egui::StrokeKind::Inside,
        );
    };
    let accent = if ws.prefs.icons {
        col
    } else {
        ws.colors.accent
    };
    match (g, i) {
        (1, 0) => {
            line(vec2(-8., 7.), vec2(8., -7.));
            for x in [-1., 1.] {
                p.circle_filled(pt + vec2(x * 8., -x * 7.), 2., accent);
            }
        }
        (1, 7) => {
            p.text(pt, Align2::CENTER_CENTER, "T", semi(20.), col);
        }
        (1, 1 | 2) | (2, 1) => rect(vec2(-9., -7.), vec2(9., 7.), if i == 2 { 4. } else { 1. }),
        (1, 3) | (2, 2) => {
            p.add(egui::Shape::ellipse_stroke(pt, vec2(9., 7.), st));
        }
        (1, _) | (2, 3) => {
            let n = if i == 4 {
                3
            } else if i == 6 {
                10
            } else {
                5
            };
            p.add(egui::Shape::closed_line(
                (0..n)
                    .map(|j| {
                        let a = j as f32 * std::f32::consts::TAU / n as f32;
                        pt + vec2(a.sin(), -a.cos()) * if n == 10 && j % 2 == 1 { 4.5 } else { 10. }
                    })
                    .collect(),
                st,
            ));
        }
        (2, 0) => {
            p.add(egui::Shape::ellipse_stroke(
                pt - vec2(0., 2.),
                vec2(9., 6.5),
                st,
            ));
            p.circle_stroke(pt + vec2(-3., 5.), 2.5, st);
            line(vec2(-3., 7.), vec2(-6., 10.));
        }
        (2, 4) => {
            line(vec2(-8., 9.), vec2(4., -3.));
            for j in 0..6 {
                let a = vec2((j as f32 * 1.047).sin(), (j as f32 * 1.047).cos());
                line(vec2(4., -4.) + a * 3., vec2(4., -4.) + a * 6.)
            }
        }
        (3, _) => {
            rect(vec2(-8., -7.), vec2(8., 7.), 1.);
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    p.circle_filled(pt + vec2(x * 7., y * 6.), 2., accent);
                }
            }
            if i > 0 {
                line(vec2(0., -7.), vec2(0., 7.));
                line(vec2(-7., 0.), vec2(7., 0.));
            }
        }
        (4, _) => {
            for j in 0..3 {
                let y = j as f32 * 6. - 6.;
                line(vec2(-8., y), vec2(8., y));
                p.circle_filled(
                    pt + vec2(if (j + i) % 2 == 0 { -3. } else { 4. }, y),
                    2.5,
                    accent,
                );
            }
        }
        (5, _) => {
            for x in [-9., 0., 9.] {
                line(vec2(0., -7.), vec2(x, 8.));
            }
            line(vec2(-10., -3.), vec2(10., -3.));
            p.circle_filled(pt + vec2(0., -7.), 2.5, accent);
        }
        (7, 6) => {
            p.add(egui::Shape::closed_line(
                (0..6)
                    .map(|n| {
                        let a = n as f32 * std::f32::consts::TAU / 6.;
                        pt + vec2(a.sin(), a.cos()) * 9.
                    })
                    .collect(),
                st,
            ));
        }
        (7, 7) => {
            line(vec2(-8., 6.), vec2(8., -6.));
            p.circle_filled(pt + vec2(-8., 6.), 3., accent);
            p.circle_stroke(pt + vec2(8., -6.), 3., st);
        }
        (7, 8) => {
            for k in [-1., 1.] {
                line(vec2(-8., 7. * k), vec2(4., -4. * k));
                p.circle_stroke(pt + vec2(6., -6. * k), 3., st);
            }
        }
        (7, 0) if i == 0 => {
            for k in [-1., 1.] {
                line(vec2(0., 0.), vec2(0., 9. * k));
                line(vec2(0., 0.), vec2(9. * k, 0.));
                p.circle_filled(pt + vec2(0., 9. * k), 2., accent);
                p.circle_filled(pt + vec2(9. * k, 0.), 2., accent);
            }
        }
        (7, 4) => rect(vec2(-9., -6.), vec2(9., 6.), 1.),
        (7, 5) => {
            p.circle_stroke(pt, 8., st);
        }
        (7, 9) => {
            line(vec2(-8., 0.), vec2(8., 0.));
            line(vec2(0., -8.), vec2(0., 8.));
        }
        (7, _) => {
            let a = pt + vec2(-9., 5.);
            let b = pt + vec2(9., -5.);
            p.add(egui::epaint::CubicBezierShape::from_points_stroke(
                [a, a - vec2(0., 17.), b + vec2(0., 17.), b],
                false,
                Color32::TRANSPARENT,
                st,
            ));
            for q in [a, b] {
                p.circle_filled(q, 2.6, accent);
            }
            if i == 1 {
                p.circle_filled(pt, 3., col);
            }
        }
        (6, _) => {
            rect(vec2(-9., -7.), vec2(6., 5.), 2.);
            line(vec2(-5., 8.), vec2(9., 8.));
            line(vec2(9., 8.), vec2(9., -3.));
        }
        _ => ws.draw(
            p,
            [4, 17, 16, 6, 7, 14][i],
            Rect::from_center_size(pt, vec2(22., 22.)),
            col,
        ),
    }
}
fn shelf_button(
    ws: &Workspace,
    ui: &mut Ui,
    g: usize,
    n: usize,
    w: f32,
    label: &str,
    hint: &str,
    on: bool,
) -> egui::Response {
    let r = ui
        .add_sized([w, 34.], Button::new("").frame(false))
        .on_hover_text(hint);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, hint));
    ws.feedback(ui, &r, on);
    let c = ws.colors;
    let col = if on { c.accent } else { c.text };
    let xy = if label.is_empty() {
        r.rect.center()
    } else {
        r.rect.left_center() + vec2(17., 0.)
    };
    tool_glyph(ws, ui.painter(), g, n, xy, col);
    if !label.is_empty() {
        ui.painter().text(
            xy + vec2(17., 0.),
            Align2::LEFT_CENTER,
            label,
            semi(13.),
            col,
        );
    }
    r
}
impl App {
    fn shelf_ui(&mut self, ctx: &Context, canvas: Rect) -> Rect {
        let mut s = std::mem::take(&mut self.ws.prefs.tools);
        let c = self.ws.colors;
        let left = self.ws.prefs.opt.side;
        let mut command = None;
        let state = &mut self.kit.shelf;
        let width = if s.expanded { 308. } else { 104. };
        let pos = pos2(
            if left {
                canvas.right() - width - 14.
            } else {
                canvas.left() + 12.
            },
            canvas.top() + 8.,
        );
        let mut area =
            egui::Area::new(egui::Id::unique("tool shelf").with((left, s.docked, s.expanded)))
                .order(egui::Order::Foreground)
                .constrain_to(canvas);
        area = if s.docked {
            area.fixed_pos(pos)
        } else {
            area.default_pos(s.pos.map(Pos2::from).unwrap_or(pos))
                .movable(true)
        };
        let old = s.expanded;
        let frame = area.show(ctx, |ui| {
            surface(c, true)
                .inner_margin(if old { 10. } else { 4. })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(4., 5.);
                    if !old {
                        if self
                            .ws
                            .icon(ui, 13, "Tools", &self.ws.hint("toolbox"), self.kit.open)
                        {
                            command = Some("toolbox")
                        }
                        return;
                    }
                    ui.set_width(288.);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Tool Shelf").font(semi(17.)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button("−")
                                .on_hover_text("Collapse shelf")
                                .clicked()
                            {
                                command = Some("toolbox");
                            }
                            ui.toggle_value(&mut s.pin, "Pin")
                                .on_hover_text("Stay open after switching tools");
                            if ui.button(if s.docked { "Float" } else { "Dock" }).clicked() {
                                s.docked = !s.docked;
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        for g in 0..8 {
                            let index = [0, 6, 0, 0, 0, 0, 0, 0][g];
                            let r = shelf_button(
                                &self.ws,
                                ui,
                                g,
                                index,
                                32.,
                                "",
                                GROUP_NAMES[g],
                                s.category == g && !state.manage,
                            );

                            if r.clicked() {
                                state.search.clear();
                                state.manage = false;
                                s.category = g;
                            }
                            if r.double_clicked() {
                                command = Some(SHELVES[g][s.last[g]]);
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.selectable_label(s.category == 8, "Favorites").clicked() {
                            s.category = 8;
                            state.search.clear();
                            state.manage = false
                        }
                        if ui.selectable_label(s.category == 9, "Recent").clicked() {
                            s.category = 9;
                            state.search.clear();
                            state.manage = false
                        }
                        ui.menu_button("Tool Loadouts", |ui| {
                            for (i, l) in s.sets.iter().enumerate() {
                                if ui.selectable_label(s.category == 10 + i, &l.name).clicked() {
                                    s.category = 10 + i;
                                    state.manage = false;
                                    state.search.clear();
                                    ui.close();
                                }
                            }
                            if ui.button("Edit loadouts & wheel…").clicked() {
                                if s.category < 10 {
                                    s.category = 8;
                                }
                                state.manage = true;
                                state.search.clear();
                                ui.close();
                            }
                        });
                    });
                    let category = s.category;
                    if state.manage {
                        ui.checkbox(&mut s.flat, "Use favorites as a flat Tool Wheel")
                            .on_hover_text("Up to ten tools in favorite order");
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.name)
                                    .hint_text("New tool loadout")
                                    .desired_width(165.)
                                    .char_limit(32),
                            );
                            if ui
                                .add_enabled(
                                    !state.name.trim().is_empty()
                                        && s.sets.len() < 24
                                        && !s.sets.iter().any(|l| l.name == state.name.trim()),
                                    Button::new("Create"),
                                )
                                .clicked()
                            {
                                s.sets.push(Loadout {
                                    name: state.name.trim().to_owned(),
                                    ids: vec![],
                                });
                                s.category = 9 + s.sets.len();
                                state.name.clear();
                            }
                            if ui.button("Done").clicked() {
                                state.manage = false;
                                state.search.clear();
                            }
                        });
                    }
                    let header = match category {
                        0..=7 => GROUP_NAMES[category],
                        8 => "Favorites",
                        9 => "Recently used",
                        _ => &s.sets[category - 10].name,
                    };
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(if !state.search.is_empty() && !state.manage {
                                "All tools"
                            } else {
                                header
                            })
                            .font(semi(14.))
                            .color(c.accent),
                        );
                        if category >= 10 || category == 8 {
                            ui.toggle_value(&mut state.manage, "Edit");
                        } else if category < 8 && !state.manage {
                            let last = SHELVES[category][s.last[category]];
                            if ui
                                .small_button(cmd(last).title)
                                .on_hover_text("Resume last tool")
                                .clicked()
                            {
                                command = Some(last);
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.search)
                                .hint_text("Search all tools")
                                .desired_width(243.),
                        );
                        if ui.small_button("×").on_hover_text("Clear search").clicked() {
                            state.search.clear();
                        }
                    });
                    let list: Vec<_> = if state.manage || !state.search.is_empty() {
                        SHELVES
                            .iter()
                            .flat_map(|v| v.iter().copied())
                            .filter(|id| {
                                let a = cmd(id);
                                format!("{} {} {}", a.title, a.aliases, a.group)
                                    .to_lowercase()
                                    .contains(&state.search.to_lowercase())
                            })
                            .collect()
                    } else {
                        s.items(category)
                    };
                    inspector_body(
                        ui,
                        egui::Id::unique(("shelf items", category, state.manage)),
                        canvas.height() - 84.,
                        false,
                        false,
                        |ui| {
                            if list.is_empty() {
                                ui.weak("No tools here yet.");
                            }
                            let custom = category >= 10;
                            let ids = if custom {
                                &mut s.sets[category - 10].ids
                            } else {
                                &mut s.favorites
                            };
                            if state.manage {
                                if !custom {
                                    ui.weak("Wheel favorites · clockwise from top");
                                }
                                let mut change = None;
                                for (i, id) in ids.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.add_sized([144., 25.], egui::Label::new(cmd(id).title));
                                        for (j, name) in ["↑", "↓", "Remove"].iter().enumerate()
                                        {
                                            if ui
                                                .add_enabled(
                                                    match j {
                                                        0 => i > 0,
                                                        1 => i + 1 < ids.len(),
                                                        _ => true,
                                                    },
                                                    Button::new(*name),
                                                )
                                                .clicked()
                                            {
                                                change = Some((i, j));
                                            }
                                        }
                                    });
                                }
                                if let Some((i, j)) = change {
                                    match j {
                                        0 => ids.swap(i, i - 1),
                                        1 => ids.swap(i, i + 1),
                                        _ => {
                                            ids.remove(i);
                                        }
                                    }
                                }
                                ui.separator();
                                for id in list {
                                    if !ids.iter().any(|x| x == id)
                                        && ui
                                            .add_enabled(
                                                custom || ids.len() < 10,
                                                Button::new(format!("+  {}", cmd(id).title))
                                                    .frame(false),
                                            )
                                            .clicked()
                                    {
                                        ids.push(id.into());
                                    }
                                }
                            } else {
                                for row in list.chunks(2) {
                                    ui.horizontal(|ui| {
                                        for &id in row {
                                            let (g, n) = shelf_index(id).unwrap();
                                            let r = shelf_button(
                                                &self.ws,
                                                ui,
                                                g,
                                                n,
                                                139.,
                                                cmd(id).title,
                                                &self.ws.hint(id),
                                                state.active == id,
                                            );

                                            if r.clicked() {
                                                command = Some(id);
                                            }
                                            r.context_menu(|ui| {
                                                let fav = &mut s.favorites;
                                                if fav.iter().any(|x| x == id) {
                                                    if ui.button("Remove favorite").clicked() {
                                                        fav.retain(|x| x != id);
                                                        ui.close();
                                                    }
                                                } else if ui
                                                    .add_enabled(
                                                        fav.len() < 10,
                                                        Button::new("Add favorite"),
                                                    )
                                                    .clicked()
                                                {
                                                    fav.push(id.into());
                                                    ui.close();
                                                }
                                                for set in &mut s.sets {
                                                    if !set.ids.iter().any(|x| x == id)
                                                        && ui
                                                            .button(format!("Add to {}", set.name))
                                                            .clicked()
                                                    {
                                                        set.ids.push(id.into());
                                                        ui.close();
                                                    }
                                                }
                                            });
                                        }
                                    });
                                }
                            }
                        },
                    );
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button(self.ws.hint("toolwheel")).clicked() {
                            command = Some("toolwheel");
                        }
                        if ui.button("Customize…").clicked() {
                            state.manage = true;
                            s.category = 8;
                        }
                    });
                });
        });
        let rect = frame.response.rect;
        self.guard(ctx, rect, false);
        if !s.docked {
            s.pos = Some(rect.min.into());
        }
        self.ws.prefs.tools = s;
        if let Some(id) = command {
            self.run(id, ctx);
        }
        rect
    }
}
