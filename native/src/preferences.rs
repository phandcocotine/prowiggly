// Context sheets share the workspace surface, type scale and keyboard focus treatment.
const SECTIONS: [(&str, &str, usize); 9] = [
    (
        "General",
        "workspace preferences files reset import export",
        0,
    ),
    (
        "Appearance",
        "theme accent color custom text icons opacity border surface toolbar surround",
        39,
    ),
    (
        "Workspace",
        "panels position placement left handed dock density tools sidebar compact",
        10,
    ),
    ("Keyboard", "shortcuts keymaps guide bindings", 13),
    (
        "Input",
        "gestures wheel mouse pen buttons zoom rotate pan sensitivity",
        14,
    ),
    (
        "Accessibility",
        "scale contrast labels larger targets focus motion transitions opaque live wiggle",
        5,
    ),
    ("QuickMenu", "radial slots actions assign order", 6),
    (
        "Brushes",
        "loadout brush footprint radius step favorite",
        15,
    ),
    ("Performance", "hardware cache gpu renderer", 31),
];
fn heading(ui: &mut Ui, c: Colors, t: &str) {
    ui.add_space(3.);
    ui.label(egui::RichText::new(t).font(semi(15.)).color(c.accent));
    ui.add_space(1.);
}
fn focus_ring(ui: &Ui, r: &egui::Response, c: Colors) {
    if r.has_focus() {
        ui.painter().rect_stroke(
            r.rect.shrink(1.),
            9.,
            Stroke::new(1.6, c.accent),
            egui::StrokeKind::Inside,
        );
    }
}
fn field(ui: &mut Ui, q: &mut String, placeholder: &str, w: f32, first: bool) -> egui::Response {
    let r = ui.add_sized(
        [w, 36.],
        egui::TextEdit::singleline(q)
            .margin(egui::Margin::symmetric(12, 8))
            .hint_text(placeholder)
            .font(FontId::proportional(15.)),
    );
    if first {
        r.request_focus()
    }
    r
}
fn section_button(ui: &mut Ui, ws: &Workspace, name: &str, icon: usize, on: bool) -> bool {
    let c = ws.colors;
    let (a, r) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            if ws.prefs.opt.large { 46. } else { 38. },
        ),
        Sense::click(),
    );
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    ws.feedback(ui, &r, on);
    focus_ring(ui, &r, c);
    let col = if on { c.accent } else { c.text };
    ws.draw(
        ui.painter(),
        icon,
        Rect::from_center_size(a.left_center() + vec2(21., 0.), Vec2::splat(20.)),
        col,
    );
    ui.painter().text(
        a.left_center() + vec2(42., 0.),
        Align2::LEFT_CENTER,
        name,
        semi(14.),
        col,
    );
    if on {
        ui.painter().rect_filled(
            Rect::from_center_size(a.left_center() + vec2(2., 0.), vec2(3., 16.)),
            2.,
            c.accent,
        );
    }
    r.clicked()
}
fn keycap(p: &egui::Painter, c: Colors, end: &mut Pos2, key: &str) {
    let g = p.layout_no_wrap(key.into(), semi(12.5), c.text);
    let r = Rect::from_center_size(
        *end - vec2((g.size().x + 17.) / 2., 0.),
        vec2(g.size().x + 17., 25.),
    );
    p.rect_filled(r, 6., c.bar.lerp_to_gamma(c.text, 0.11));
    p.rect_stroke(r, 6., Stroke::new(1., c.edge), egui::StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2., g, c.text);
    end.x = r.left() - 5.;
}
impl App {
    fn dialogs(&mut self, ctx: &Context) {
        use SheetUi::*;
        let open = self.ws.ctrl.sheet.is_some();
        let Some(s) = self.ws.ctrl.sheet.or(self.ws.ctrl.last) else {
            return;
        };
        let t = motion(ctx, egui::Id::unique("workspace sheets"), open, 0.105);
        if !open && t <= 0. {
            self.ws.ctrl.last = None;
            return;
        }
        let c = self.ws.colors;
        let rect = ctx.content_rect();
        let (width, height, title) = match s {
            Studio => (1090., 666., "Brush Studio"),
            Paper => (338., 350., "Canvas texture"),
            Timelapse => (548., 504., "Time-lapse"),
            Publish => (864., 638., "Export artwork"),
            Guide => (864., 638., "Keyboard shortcuts"),
            Editor => (864., 638., "Edit shortcuts"),
            Commands => (660., 510., "Command palette"),
            Settings => (864., 638., "Settings"),
            New => (706., 466., "New Artwork"),
            Confirm => (466., 156., "Save changes?"),
            Recover => (480., 172., "Recover your artwork?"),
            Recent if phone_layout() => (560., 510., "Recent artwork"),
            Recent => (560., 510., "Gallery · recent artwork"),
            Failure => (460., 166., "Artwork files"),
        };
        let width = f32::min(width, rect.width() - 62.);
        let height = f32::min(height, rect.height() - 62.);
        let first = std::mem::take(&mut self.ws.ctrl.first);
        let popup = egui::Popup::is_any_open(ctx);
        let escaped = ctx.input(|i| i.key_pressed(Key::Escape)) && !popup;
        let id = egui::Id::unique(("pw modal", title));
        let mut area = egui::Modal::default_area(id).fade_in(false);
        if s == Commands {
            area = area.anchor(
                Align2::CENTER_TOP,
                vec2(0., ((rect.height() - height - 40.) * 0.48).max(8.)),
            );
        }
        let resp = egui::Modal::new(id)
            .area(area)
            .frame(egui::Frame::NONE)
            .backdrop_color(Color32::from_black_alpha((82. * t) as u8))
            .show(ctx, |ui| {
                ui.set_opacity(t);
                if !open {
                    ui.disable()
                }
                surface(
                    if s == Studio {
                        Colors { alpha: 1., ..c }
                    } else {
                        c
                    },
                    true,
                )
                .inner_margin(18.)
                .show(ui, |ui| {
                    ui.set_width(width);
                    if s == Commands {
                        ui.set_max_height(height)
                    } else {
                        ui.set_height(height)
                    }
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(title).font(semi(20.)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if s != Recover && self.ws.icon(ui, 21, "", "Close · Escape", false) {
                                self.dismiss_document(s)
                            }
                            if s == Guide && width > 410. && ui.button("Edit shortcuts").clicked() {
                                self.ws.show_sheet(Editor)
                            }
                            if s == Editor && ui.button("Guide").clicked() {
                                self.ws.show_sheet(Guide)
                            }
                            if s == Editor && width > 475. && ui.button("Keymaps").clicked() {
                                self.ws.show_sheet(Settings);
                                self.ws.ctrl.page = 3;
                            }
                            if s == Commands {
                                ui.weak("↑ ↓   Navigate     Enter   Run");
                            }
                        });
                    });
                    if !self.ws.ctrl.notice.is_empty() {
                        ui.colored_label(c.accent, &self.ws.ctrl.notice);
                    }
                    match s {
                        Guide | Editor | Commands => self.command_list(ui, s, first),
                        Settings => self.settings_ui(ui),
                        Publish => self.publish_ui(ui),
                        Timelapse => self.timelapse_ui(ui),
                        Paper => self.paper_ui(ui),
                        Studio => self.brush_editor(ui),
                        _ => self.document_dialog(ui, s, first),
                    }
                });
            });
        if open
            && self.ws.ctrl.sheet == Some(s)
            && !popup
            && s != Recover
            && (escaped || resp.backdrop_response.clicked())
        {
            self.dismiss_document(s)
        }
        if self.ws.ctrl.sheet.is_none() {
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        }
    }
    fn command_list(&mut self, ui: &mut Ui, s: SheetUi, first: bool) {
        let editor = s == SheetUi::Editor;
        let palette = s == SheetUi::Commands;
        let c = self.ws.colors;
        let h = &mut self.ws.ctrl;
        let width = ui.available_width();
        let small = width < 620.;
        let changed = ui
            .horizontal(|ui| {
                let resp = field(
                    ui,
                    &mut h.query,
                    if palette {
                        "Find a command…"
                    } else {
                        "Search actions, aliases or keys…"
                    },
                    width - if palette { 2. } else { 163. },
                    first && !editor,
                );
                if !palette {
                    egui::ComboBox::from_id_salt("category")
                        .width(144.)
                        .selected_text(if h.category.is_empty() {
                            "All actions"
                        } else {
                            &h.category
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut h.category, String::new(), "All actions");
                            let mut last = "";
                            for a in ACTIONS {
                                if a.group != last {
                                    last = a.group;
                                    ui.selectable_value(&mut h.category, last.into(), last);
                                }
                            }
                            ui.selectable_value(&mut h.category, "Unassigned".into(), "Unassigned");
                        });
                }
                resp.changed()
            })
            .inner;
        if changed {
            h.highlight = 0
        }
        let k = &self.ws.prefs.opt.keys;
        let recent = &self.ws.prefs.opt.recent;
        let mut matches = Vec::new();
        for a in ACTIONS {
            if palette && !a.assignable() {
                continue;
            }
            if !h.category.is_empty()
                && h.category != a.group
                && !(h.category == "Unassigned" && k.keys(a).is_empty())
            {
                continue;
            }
            if let Some(rank) = score(a, k, &h.query) {
                let order = if palette && h.query.is_empty() {
                    recent.iter().position(|id| id == a.id).unwrap_or(99)
                } else {
                    99
                };
                matches.push((rank, order, a))
            }
        }
        if palette {
            matches.sort_by_key(|x| (x.0, x.1));
        }
        let mut jump = false;
        if palette {
            let d = ui.input(|i| {
                i.key_pressed(Key::ArrowDown) as isize - i.key_pressed(Key::ArrowUp) as isize
            });
            if d != 0 {
                h.highlight = h.highlight.saturating_add_signed(d);
                jump = true
            }
            h.highlight = h.highlight.min(matches.len().saturating_sub(1));
        }
        let mut execute = None;
        let mut choose = None;
        if palette && ui.input(|i| i.key_pressed(Key::Enter)) {
            execute = matches.get(h.highlight).map(|v| v.2)
        }
        if editor && !self.ws.ctrl.selected.is_empty() {
            self.binding_editor(ui)
        }
        let max = ui.available_height().max(64.);
        let scroll = egui::ScrollArea::vertical()
            .id_salt(("commands", s as u8))
            .max_height(max)
            .auto_shrink([false, palette]);
        scroll.show(ui, |ui| {
            if matches.is_empty() {
                ui.weak("No matching actions");
            }
            if !palette && self.ws.ctrl.query.is_empty() && self.ws.ctrl.category.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.weak(format!("{} actions", ACTIONS.len()));
                    ui.weak("Select a row to customize");
                });
            }
            let mut prev = "";
            for (i, (_, order, a)) in matches.iter().enumerate() {
                let a = *a;
                let group = if *order < 99 {
                    "Recently used"
                } else if palette {
                    "Commands"
                } else {
                    a.group
                };
                if prev != group {
                    heading(ui, c, group);
                    prev = group
                }
                let enabled = self.reason(a);
                let selected = if palette {
                    i == self.ws.ctrl.highlight
                } else {
                    editor && self.ws.ctrl.selected == a.id
                };
                let bindings = self.ws.prefs.opt.keys.keys(a);
                let tall = small || bindings.len() > 2;
                let per_row = if small { 2 } else { 4 };
                let height = if tall {
                    82. + 30. * bindings.len().saturating_sub(1).div_euclid(per_row) as f32
                } else {
                    56.
                };
                let (rect, r) =
                    ui.allocate_exact_size(vec2(ui.available_width() - 8., height), Sense::click());
                if jump && selected {
                    r.scroll_to_me(Some(egui::Align::Center))
                }
                r.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::Button,
                        true,
                        selected,
                        self.ws.hint(a.id),
                    )
                });
                if ui.is_rect_visible(rect) {
                    let p = ui.painter();
                    if selected || r.hovered() {
                        p.rect_filled(rect, 10., if selected { c.selection } else { c.soft });
                    }
                    if selected {
                        p.rect_filled(
                            Rect::from_center_size(
                                rect.left_center() + vec2(2., 0.),
                                vec2(3., 22.),
                            ),
                            2.,
                            c.accent,
                        );
                    }
                    focus_ring(ui, &r, c);
                    let text = if palette && enabled.is_some() {
                        muted(c)
                    } else {
                        c.text
                    };
                    let top = rect.min + vec2(45., 17.);
                    self.ws.draw(
                        p,
                        a.icon,
                        Rect::from_center_size(rect.min + vec2(21., 27.), Vec2::splat(21.)),
                        if selected { c.accent } else { text },
                    );
                    let mut end = rect.right_top() + vec2(-8., if tall { 66. } else { 27. });
                    if bindings.is_empty() {
                        p.text(
                            end,
                            Align2::RIGHT_CENTER,
                            "Unassigned",
                            FontId::proportional(13.),
                            muted(c),
                        );
                        end.x -= 92.;
                    }
                    for (i, key) in bindings.iter().rev().enumerate() {
                        if i > 0 && i % per_row == 0 {
                            end.x = rect.right() - 8.;
                            end.y += 30.;
                        }
                        keycap(p, c, &mut end, key)
                    }
                    let p = p.with_clip_rect(Rect::from_min_max(
                        rect.min,
                        pos2(
                            if tall { rect.right() - 5. } else { end.x - 4. },
                            rect.bottom(),
                        ),
                    ));
                    let title = p.text(top, Align2::LEFT_CENTER, a.title, semi(15.), text);
                    let kind = match a.mode {
                        "hold" => "Hold",
                        "toggle" => "Toggle",
                        "repeat" => "Repeat",
                        _ => "",
                    };
                    let meta = if palette {
                        a.group.to_string()
                    } else if kind.is_empty() {
                        a.context().into()
                    } else {
                        format!("{} · {}", a.context(), kind)
                    };
                    p.text(
                        title.right_center() + vec2(10., 0.),
                        Align2::LEFT_CENTER,
                        meta,
                        FontId::proportional(12.),
                        muted(c),
                    );
                    p.text(
                        top + vec2(0., 21.),
                        Align2::LEFT_CENTER,
                        if palette {
                            enabled.unwrap_or(a.detail)
                        } else {
                            a.detail
                        },
                        FontId::proportional(13.),
                        muted(c),
                    );
                }

                if r.clicked() {
                    if palette {
                        execute = Some(a)
                    } else if a.id != "cancel" {
                        choose = Some(a.id)
                    }
                }
            }
        });

        if let Some(id) = choose {
            let q = self.ws.ctrl.query.clone();
            let cat = self.ws.ctrl.category.clone();
            self.ws.ctrl.selected = id.into();
            self.ws.show_sheet(SheetUi::Editor);
            self.ws.ctrl.query = q;
            self.ws.ctrl.category = cat;
        }
        if let Some(a) = execute {
            if let Some(reason) = self.reason(a) {
                self.ws.ctrl.notice = reason.into()
            } else {
                let v = &mut self.ws.prefs.opt.recent;
                v.retain(|s| s != a.id);
                v.insert(0, a.id.into());
                v.truncate(8);
                self.ws.close_sheet();
                self.run(a.id, ui.ctx())
            }
        }
    }
    fn binding_editor(&mut self, ui: &mut Ui) {
        let c = self.ws.colors;
        let h = &mut self.ws.ctrl;
        let a = cmd(&h.selected);
        let map = &mut self.ws.prefs.opt.keys;
        let mut update = h.conflict.take();
        let mut force = false;
        egui::Frame::NONE
            .fill(c.soft)
            .inner_margin(10.)
            .corner_radius(12.)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(a.title);
                    ui.weak(a.context());
                    for (i, k) in map.keys(a).iter().enumerate() {
                        if ui
                            .button(format!("{k}  ×"))
                            .on_hover_text("Remove binding")
                            .clicked()
                        {
                            let mut v = map.keys(a);
                            v.remove(i);
                            update = Some(v)
                        }
                    }
                    let rec = ui.button(if h.capture {
                        "Press keys…"
                    } else {
                        "+ Record"
                    });

                    if rec.clicked() {
                        h.capture = !h.capture;
                        h.notice.clear();
                        update = None
                    }
                    if ui.button("Restore default").clicked() {
                        update = Some(Keymap::default().keys(a))
                    }
                });
                if let Some(v) = &update {
                    let list = map.conflicts(a, v);
                    if !list.is_empty() {
                        ui.label(format!(
                            "{} conflicts with {}",
                            v.join(" / "),
                            list.iter()
                                .map(|b| format!("{} ({})", b.title, b.context()))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                        ui.horizontal(|ui| {
                            force = ui.button("Reassign").clicked();
                            if ui.button("Cancel").clicked() {
                                update = None
                            }
                        });
                        if !force {
                            h.conflict = update.take()
                        }
                    }
                }
            });
        if let Some(v) = update {
            h.notice = match map.assign(a, v, force) {
                Ok(()) => String::new(),
                Err(e) => e,
            }
        }
    }

    fn settings_ui(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let small = w < 640.;
        let h = &mut self.ws.ctrl;
        let r = field(ui, &mut h.query, "Search settings…", w - 1., false);
        let filtered = SECTIONS
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                format!("{} {}", s.0, s.1)
                    .to_lowercase()
                    .contains(&h.query.to_lowercase())
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if filtered.is_empty() {
            ui.weak("No matching settings");
            return;
        }
        if r.changed() || !filtered.contains(&h.page) {
            h.page = filtered[0]
        }
        let c = self.ws.colors;
        if small {
            egui::ComboBox::from_id_salt("prefpage")
                .width(w - 12.)
                .selected_text(SECTIONS[h.page].0)
                .show_ui(ui, |ui| {
                    for i in &filtered {
                        ui.selectable_value(&mut h.page, *i, SECTIONS[*i].0);
                    }
                });
        }
        let size = ui.available_size();
        ui.horizontal_top(|ui| {
            if !small {
                ui.allocate_ui_with_layout(
                    vec2(180., size.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("categories")
                            .show(ui, |ui| {
                                for i in filtered {
                                    let item = SECTIONS[i];
                                    if section_button(
                                        ui,
                                        &self.ws,
                                        item.0,
                                        item.2,
                                        self.ws.ctrl.page == i,
                                    ) {
                                        self.ws.ctrl.page = i;
                                        self.ws.ctrl.notice.clear();
                                        self.ws.ctrl.path.clear()
                                    }
                                }
                            });
                    },
                );
                ui.separator();
                ui.add_space(5.);
            }
            let page = self.ws.ctrl.page;
            ui.allocate_ui_with_layout(
                ui.available_size(),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("page", page))
                        .max_height(size.y - 5.)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width() - 12.);
                            heading(ui, c, SECTIONS[page].0);
                            self.settings_page(ui, page)
                        });
                },
            );
        });
    }
    fn settings_page(&mut self, ui: &mut Ui, page: usize) {
        let c = self.ws.colors;
        let p = &mut self.ws.prefs;
        let h = &mut self.ws.ctrl;
        match page {
            0 => {
                ui.label("Workspace preferences are saved locally, separately from your drawings.");
                if self.ws.stored.is_none() {
                    ui.colored_label(
                        c.accent,
                        "Settings unreadable. Using safe defaults for this session.",
                    );
                    if ui
                        .button("Replace invalid settings with defaults")
                        .clicked()
                    {
                        *p = Prefs::default();
                        if p.write(&self.ws.storage).is_ok() {
                            self.ws.stored = Some(p.clone());
                        }
                    }
                }
                ui.separator();
                transfer(ui, h, p, 0);
                self.action_button(ui, "command");
                self.action_button(ui, "keys");
            }
            1 => appearance(ui, c, h, p),
            2 => {
                let old = (p.left, p.opt.side);
                toggle(ui, c, &mut p.left, "Left-handed layout");
                toggle(ui, c, &mut p.icons, "Minimal tool icons");
                toggle(ui, c, &mut p.compact, "Compact spacing");
                ui.label("Painting toolbar");
                let mut dock = if p.opt.side {
                    2
                } else if p.top {
                    1
                } else {
                    0
                };
                tabs(ui, "dock", c, &mut dock, &["Bottom", "Top", "Side"]);
                p.top = dock == 1;
                p.opt.side = dock == 2;
                ui.separator();
                if ui.button("Reset workspace layout").clicked() {
                    p.vector_panel = Default::default();
                    p.left = false;
                    p.icons = false;
                    p.compact = false;
                    p.top = false;
                    p.opt.side = false;
                    p.panels = Default::default();
                    p.sidebar = None;
                    p.pin = false;
                    self.ws.sidebar = false;
                    p.shelf_mini = false;
                    self.ws.pin_reset = true;
                    self.ws.focus = false;
                }
                let reset = ui.button("Reset panel positions").clicked();
                if reset || old != (p.left, p.opt.side) {
                    if reset {
                        p.vector_panel = Default::default();
                    } else {
                        p.vector_panel.pos = None;
                    }
                    for item in &mut p.panels {
                        item.pos = None
                    }
                    p.sidebar = None;
                    self.ws.pin_reset = true;
                }
                for panel in [Library, Brush, Color] {
                    let x = &mut p.panels[panel.slot().unwrap()];
                    ui.horizontal_wrapped(|ui| {
                        ui.label(panel.title());
                        if ui
                            .button(if !x.open {
                                "Show"
                            } else if x.mini {
                                "Restore"
                            } else {
                                "Minimize"
                            })
                            .clicked()
                        {
                            x.mini = x.open && !x.mini;
                            x.open = true
                        }
                        if x.open && ui.button("Close").clicked() {
                            x.open = false
                        }
                        if ui.button("Center").clicked() {
                            x.pos = Some([0.5, 0.5]);
                            x.open = true;
                            x.mini = false
                        }
                    });
                }
            }
            3 => {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Shortcut guide").clicked() {
                        h.sheet = Some(SheetUi::Guide);
                        h.query.clear();
                        h.first = true;
                        h.last = h.sheet
                    }
                    if ui.button("Edit shortcuts").clicked() {
                        h.sheet = Some(SheetUi::Editor);
                        h.query.clear();
                        h.first = true;
                        h.last = h.sheet
                    }
                    if ui.button("Restore all defaults").clicked() {
                        p.opt.keys = Keymap::default();
                        h.notice = "Default shortcuts restored".into()
                    }
                });
                heading(ui, c, "Named keymaps");
                named(
                    ui,
                    &mut h.map_name,
                    &mut p.opt.maps,
                    &mut p.opt.keys,
                    &mut h.notice,
                );
                transfer(ui, h, p, 1);
            }
            4 => {
                toggle(ui, c, &mut p.opt.wheel, "Wheel zoom at pointer");
                toggle(ui, c, &mut p.opt.rotate, "Shift + wheel rotation");
                precision(
                    ui,
                    c,
                    "Sensitivity",
                    &mut p.opt.sensitivity,
                    0.25..=3.,
                    "×",
                    0.05,
                );
                ui.weak("On canvas, Ctrl + wheel or Ctrl + right drag changes brush size. Add Shift for opacity.");
                heading(ui, c, "Touch");
                let touch = &mut p.opt.touch;
                toggle(ui, c, &mut touch.pen_only, "Ignore finger painting");
                toggle(ui, c, &mut touch.zoom, "Pinch to zoom");
                toggle(ui, c, &mut touch.pan, "Two-finger pan");
                toggle(ui, c, &mut touch.turn, "Two-finger rotation");
                toggle(
                    ui,
                    c,
                    &mut touch.history,
                    "Two / three taps together to undo / redo",
                );
                toggle(ui, c, &mut touch.sample, "Hold one finger to sample color");
                toggle(ui, c, &mut touch.quick, "Hold two fingers for QuickMenu");
                toggle(
                    ui,
                    c,
                    &mut touch.load,
                    "Hold three fingers for brush loadouts",
                );
                heading(ui, c, "Pointer buttons");
                ui.weak("Pen buttons reported as mouse buttons use the same mapping.");
                for (i, name) in ["Right", "Middle", "Back", "Forward"].iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(*name);
                        action_picker(ui, ("mouse", i), &mut p.opt.buttons[i], true);
                        if ui.small_button("Reset").clicked() {
                            p.opt.buttons[i] = Options::default().buttons[i].clone()
                        }
                    });
                }
                let mut alt = p.opt.keys.keys(cmd("pick")).iter().any(|s| s == "Alt");
                if toggle(ui, c, &mut alt, "Hold Alt to sample") {
                    let mut keys = p.opt.keys.keys(cmd("pick"));
                    keys.retain(|s| s != "Alt");
                    if alt {
                        keys.push("Alt".into())
                    }
                    if let Err(e) = p.opt.keys.assign(cmd("pick"), keys, false) {
                        h.notice = e
                    }
                }
                if ui.button("Reset wheel settings").clicked() {
                    p.opt.wheel = true;
                    p.opt.rotate = true;
                    p.opt.sensitivity = 1.;
                }
                self.action_button(ui, "edit")
            }
            5 => {
                let o = &mut p.opt;
                let mut n = [100, 125, 150, 200]
                    .iter()
                    .position(|v| *v == o.scale)
                    .unwrap_or(0);
                ui.label("Interface scale");
                tabs(ui, "scale", c, &mut n, &["100%", "125%", "150%", "200%"]);
                o.scale = [100, 125, 150, 200][n];
                toggle(ui, c, &mut o.contrast, "High contrast");
                toggle(ui, c, &mut o.opaque, "Opaque panels");
                toggle(ui, c, &mut o.labels, "Always show tool labels");
                toggle(ui, c, &mut o.large, "Larger controls");
                ui.separator();
                heading(ui, c, "Motion");
                toggle(ui, c, &mut p.reduce, "Reduce interface motion");
                toggle(ui, c, &mut o.no_fx, "Disable UI transitions");
                if toggle(ui, c, &mut self.live_wiggle, "Live artwork wiggle") {
                    self.dirty = true
                }
                ui.weak("Artwork playback and exports keep their own timing.");
                if ui.button("Reset accessibility").clicked() {
                    o.scale = 100;
                    o.contrast = false;
                    o.opaque = false;
                    o.labels = false;
                    o.large = false;
                    p.reduce = false;
                    o.no_fx = false
                }
            }
            6 => {
                ui.label("Arrange clockwise from the top. Brush loadouts stay separate.");
                for i in 0..6 {
                    ui.push_id(i, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("{}   ", i + 1));
                            action_picker(ui, ("quick", i), &mut p.opt.slots[i], false);
                            if ui
                                .small_button("↑")
                                .on_hover_text("Move counterclockwise")
                                .clicked()
                            {
                                p.opt.slots.swap(i, (i + 5) % 6)
                            }
                            let mv = ui.small_button("↓").on_hover_text("Move clockwise");

                            if mv.clicked() {
                                p.opt.slots.swap(i, (i + 1) % 6)
                            }
                            if ui.small_button("Reset").clicked() {
                                p.opt.slots[i] = Options::default().slots[i].clone()
                            }
                        });
                    });
                }
                if ui.button("Restore default assignments").clicked() {
                    p.opt.slots = Options::default().slots
                }
                self.action_button(ui, "quick");
            }
            7 => {
                ui.weak("Brush loadouts open as a radial palette. Tap the center to open the floating sidebar.");
                toggle(ui, c, &mut p.opt.footprint, "Live brush footprint");
                precision(ui, c, "Radius step", &mut p.opt.step, 1.0..=8., " px", 1.);
                if ui.button("Reset size step").clicked() {
                    p.opt.step = 1.
                }
                self.action_button(ui, "library");
                self.action_button(ui, "sets");
                self.action_button(ui, "resetbrush");
            }
            _ => {
                ui.label(format!(
                    "Canvas renderer  ·  {}",
                    if self.gpu.is_some() {
                        self.backend.as_str()
                    } else {
                        "CPU reference"
                    }
                ));
                self.action_button(ui, "gpu")
            }
        }
    }
}
fn action_picker(ui: &mut Ui, id: (&str, usize), value: &mut String, mouse: bool) {
    egui::ComboBox::from_id_salt(id)
        .width(185.)
        .selected_text(if value.is_empty() {
            "Unassigned"
        } else {
            cmd(value).title
        })
        .show_ui(ui, |ui| {
            if mouse {
                ui.selectable_value(value, String::new(), "Unassigned");
            }
            let mut prev = "";
            for a in ACTIONS {
                if a.id == "cancel" || !mouse && (!a.assignable() || a.scope == "note") {
                    continue;
                }
                if prev != a.group {
                    prev = a.group;
                    ui.weak(prev);
                }
                ui.selectable_value(value, a.id.to_string(), a.title);
            }
        });
}
fn named<T: Clone>(
    ui: &mut Ui,
    name: &mut String,
    list: &mut BTreeMap<String, T>,
    active: &mut T,
    notice: &mut String,
) {
    ui.horizontal_wrapped(|ui| {
        field(ui, name, "Preset name", 160., false);
        if ui
            .add_enabled(
                legal_name(name) && list.len() < 32 && !list.contains_key(name),
                Button::new("Save copy"),
            )
            .clicked()
        {
            list.insert(name.clone(), active.clone());
            *notice = "Preset saved".into();
        }
        if ui
            .add_enabled(list.contains_key(name), Button::new("Update"))
            .clicked()
        {
            list.insert(name.clone(), active.clone());
            *notice = "Preset updated".into();
        }
    });
    let mut remove = None;
    let mut rename = None;
    for (n, v) in list.iter() {
        ui.push_id(n, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button(n).clicked() {
                    *name = n.clone();
                    *active = v.clone();
                }
                if legal_name(name)
                    && !list.contains_key(name)
                    && ui.small_button("Rename to input").clicked()
                {
                    rename = Some(n.clone())
                }
                if ui.small_button("Delete").clicked() {
                    remove = Some(n.clone())
                }
            })
        });
    }
    if let Some(n) = remove {
        list.remove(&n);
    }
    if let Some(n) = rename {
        let v = list.remove(&n).unwrap();
        list.insert(name.clone(), v);
    }
}
fn appearance(ui: &mut Ui, c: Colors, h: &mut Controls, p: &mut Prefs) {
    let mut base = p.theme;
    tabs(
        ui,
        "theme",
        c,
        &mut base,
        &["Light", "Dark", "Midnight", "System"],
    );
    if base != p.theme {
        p.apply_theme(&ThemeFile {
            base,
            ..Prefs::default().theme_file()
        });
    }
    let mut t = p.theme_file();
    let values = [
        c.accent,
        c.surround,
        c.bar,
        c.panel,
        c.toolbar,
        c.text,
        c.icons,
        c.edge,
        c.selection,
    ];
    for (i, n) in [
        "Accent",
        "Canvas surround",
        "Interface surface",
        "Panels",
        "Toolbar",
        "Text",
        "Icons",
        "Border",
        "Selection",
    ]
    .iter()
    .enumerate()
    {
        if i == 2 {
            toggle(ui, c, &mut h.advanced, "Advanced colors");
            if !h.advanced {
                break;
            }
        }
        ui.push_id(n, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut col = t.tokens[i].unwrap_or_else(|| {
                    let v = values[i];
                    [v.r(), v.g(), v.b()]
                });
                if ui.color_edit_button_srgb(&mut col).changed() {
                    t.tokens[i] = Some(col)
                }
                ui.label(*n);
                ui.weak(format!("#{:02X}{:02X}{:02X}", col[0], col[1], col[2]));
                if ui.small_button("Reset").clicked() {
                    t.tokens[i] = None
                }
            })
        });
    }
    if h.advanced {
        let mut opacity = t.opacity as f32;
        precision(ui, c, "Panel opacity", &mut opacity, 70.0..=100.0, "%", 1.);
        t.opacity = opacity.round() as u8;
        if ui.small_button("Reset opacity").clicked() {
            t.opacity = 96;
        }
    }
    if t.tokens
        .iter()
        .zip(values)
        .any(|(v, used)| v.is_some_and(|x| rgb(x) != used))
    {
        ui.colored_label(c.accent, "Contrast protection is adjusting the preview.");
    }
    if ui.button("Reset theme").clicked() {
        t = ThemeFile {
            base,
            ..Prefs::default().theme_file()
        }
    }
    heading(ui, c, "My themes");
    named(
        ui,
        &mut h.theme_name,
        &mut p.opt.themes,
        &mut t,
        &mut h.notice,
    );
    p.apply_theme(&t);
    transfer(ui, h, p, 2)
}
fn transfer(ui: &mut Ui, h: &mut Controls, p: &mut Prefs, kind: usize) {
    ui.separator();
    ui.label("Local file");
    if h.path.is_empty() {
        h.path = ["workspace.json", "keymap.json", "theme.json"][kind].into();
    }
    field(
        ui,
        &mut h.path,
        "Local .json path",
        ui.available_width() - 4.,
        false,
    );
    ui.horizontal_wrapped(|ui| {
        let save = ui.button("Export copy").clicked();
        if save || ui.button("Import").clicked() {
            let path = Path::new(h.path.trim());
            h.notice = match transfer_file(p, path, kind, save) {
                Ok(()) => {
                    if save {
                        "Exported a local copy".into()
                    } else {
                        "Imported settings".into()
                    }
                }
                Err(e) => e,
            };
        }
    });
}
fn transfer_file(p: &mut Prefs, path: &Path, kind: usize, save: bool) -> Result<(), String> {
    if path.extension().is_none_or(|s| s != "json") {
        return Err("Choose a .json file".into());
    }
    if save {
        use std::io::Write;
        let data = match kind {
            1 => serde_json::to_vec_pretty(&p.opt.keys),
            2 => serde_json::to_vec_pretty(&p.theme_file()),
            _ => serde_json::to_vec_pretty(p),
        }
        .map_err(|e| e.to_string())?;
        return std::fs::File::create_new(path)
            .and_then(|mut f| f.write_all(&data))
            .map_err(|e| e.to_string());
    }
    if !path.is_file() || std::fs::metadata(path).map_err(|e| e.to_string())?.len() > 1 << 20 {
        return Err("Choose a local file under 1 MB".into());
    }
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    match kind {
        1 => {
            let k: Keymap = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
            if !k.valid() {
                return Err("Invalid keymap or conflicting shortcuts".into());
            }
            p.opt.keys = k
        }
        2 => {
            let t: ThemeFile = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
            if !t.valid() {
                return Err("Unsupported theme".into());
            }
            p.apply_theme(&t)
        }
        _ => *p = Prefs::read(path)?,
    }
    Ok(())
}

impl App {
    fn slim_bar(&mut self, ui: &mut Ui, top: bool) {
        let ids: &[&str] = if top {
            if phone_layout() && ui.available_width()<570.{
                &["file","undo","redo","save","timeline","layers","settings"]
            }else if phone_layout(){
                &["file","undo","redo","save","fit","command","live","timeline","layers","settings","focus"]
            }else if ui.available_width() < 570. {
                &[
                    "file", "undo", "redo", "command", "live", "layers", "keys", "settings",
                ]
            } else {
                &[
                    "file", "undo", "redo", "fit", "annotate", "command", "live", "timeline",
                    "layers", "keys", "settings", "focus",
                ]
            }
        } else if self.notes.active {
            &[
                "pen", "line", "arrow", "distance", "angle", "rub", "measure", "annotate",
            ]
        } else if phone_layout() && ui.available_width()<560.{
            &["library","brush","erase","brushes","wig","sample","color"]
        } else if cfg!(target_os="ios") && ui.available_width()>=650. {
            &["toolbox","library","load","brush","erase","brushes","wig","smaller","bigger","less","more","quick","sample","color"]
        } else if ui.available_width() < 560. {
            &[
                "library", "brush", "erase", "brushes", "smaller", "bigger", "sample", "color",
            ]
        } else {
            &[
                "library", "load", "brush", "erase", "brushes", "smaller", "bigger", "less",
                "more", "quick", "sample", "color",
            ]
        };
        ui.spacing_mut().item_spacing.x = 2.;
        let w = ui.available_width() / ids.len() as f32 - 2.;
        for id in ids {
            self.slim_button(ui, id, w)
        }
    }
    fn slim_button(&mut self, ui: &mut Ui, id: &str, w: f32) {
        let a = cmd(id);
        let c = self.ws.colors;
        let (rect, r) = ui.allocate_exact_size(
            vec2(w, if self.ws.prefs.opt.labels { 54. } else { 44. }),
            Sense::click(),
        );
        if id == "file" {
            self.ws.ctrl.file_anchor = Some(rect);
        }
        let active = match id {
            "file" => self.ws.panel == Some(File),
            "erase" => self.erase,
            "sample" => self.ws.pick,
            "live" => self.live_wiggle,
            "wig" => self.animated_brush,
            "timeline" => self.ws.timeline,
            "annotate" => self.notes.active,
            "brush" => !self.erase && !self.ws.pick,
            _ => false,
        };
        let hint = self.ws.hint(id);
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, &hint));
        self.ws.feedback(ui, &r, active);
        focus_ring(ui, &r, c);
        let color = if active || id == "file" {
            c.accent
        } else {
            c.icons
        };
        let center = rect.center() - vec2(0., if self.ws.prefs.opt.labels { 8. } else { 0. });
        let p = ui.painter();
        let label = match id {
            "file" => "File",
            "save" => "Save",
            "command" => "Find",
            "keys" => "Keys",
            "settings" => "Setup",
            "library" => "Library",
            "brushes" => "Size",
            "smaller" => "Size −",
            "bigger" => "Size +",
            "less" => "Alpha −",
            "more" => "Alpha +",
            "live" => "Live",
            "toolbox" => "Tools",
            "wig" => "Wiggle",
            "fit" => "Fit",
            "annotate" => "Note",
            "load" => "Set",
            "quick" => "Menu",
            "sample" => "Pick",
            "focus" => "Focus",
            "timeline" => "Frames",
            "play" => "Play",
            "prev" => "Back",
            "next" => "Next",
            "create" => "New",
            "duplicate" => "Copy",
            "remove" => "Delete",
            "onion" => "Onion",
            "measure" => "Scale",
            "rub" => "Erase",
            "pen" => "Pen",
            "line" => "Line",
            "distance" => "Length",
            _ => a.title,
        };
        if id == "color" {
            p.circle_filled(center, 12., rgb(self.ink.color.map(|v| (v * 255.) as u8)));
            p.circle_stroke(center, 12., Stroke::new(1., c.edge));
        } else if id == "save" {
            let stroke = Stroke::new(1.7, color);
            let at = |x, y| center + vec2(x, y);
            p.line_segment([at(0., -10.), at(0., 3.)], stroke);
            p.line_segment([at(-5., -2.), at(0., 3.)], stroke);
            p.line_segment([at(5., -2.), at(0., 3.)], stroke);
            p.line_segment([at(-9., 3.), at(-9., 9.)], stroke);
            p.line_segment([at(-9., 9.), at(9., 9.)], stroke);
            p.line_segment([at(9., 9.), at(9., 3.)], stroke);
        } else if id == "keys" {
            let box_r = Rect::from_center_size(center, vec2(24., 16.));
            p.rect_stroke(
                box_r,
                3.,
                Stroke::new(1.4, color),
                egui::StrokeKind::Outside,
            );
            for x in -2..=2 {
                for y in [-4., 0.] {
                    p.circle_filled(center + vec2(x as f32 * 4., y), 0.9, color);
                }
            }
            p.line_segment(
                [center + vec2(-6., 4.), center + vec2(6., 4.)],
                Stroke::new(1.6, color),
            );
        } else if id == "brushes" {
            p.text(
                center,
                Align2::CENTER_CENTER,
                format!("{}px", (2. * self.ink.radius).round()),
                semi(13.),
                color,
            );
        } else {
            self.ws.draw(
                p,
                a.icon,
                Rect::from_center_size(center, Vec2::splat(24.)),
                color,
            );
        }
        if self.ws.prefs.opt.labels {
            p.text(
                rect.center_bottom() - vec2(0., 10.),
                Align2::CENTER_CENTER,
                label,
                semi(if w < 55. { 10.5 } else { 12. }),
                c.text,
            );
        }
        if active {
            p.rect_filled(
                Rect::from_center_size(rect.center_bottom(), vec2(15., 2.)),
                2.,
                c.accent,
            );
        }
        if r.on_hover_text(hint).clicked() {
            self.run(id, ui.ctx())
        }
    }
}
