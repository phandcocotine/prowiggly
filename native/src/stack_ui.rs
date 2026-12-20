use prowiggly_engine::MODES;
#[derive(Default)]
struct StackUi {
    multi: Vec<u64>,
    drag: Option<u64>,
    focus_name: bool,
    edit: String,
    text: String,
    collapsed: Vec<String>,
    confirm: Option<u64>,
}
impl App {
    fn selected_layers(&self) -> Vec<u64> {
        if self.ws.stack.multi.contains(&self.layer) {
            self.doc
                .layers
                .iter()
                .filter(|l| self.ws.stack.multi.contains(&l.id))
                .map(|l| l.id)
                .collect()
        } else {
            vec![self.layer]
        }
    }
    fn stack_action(&mut self, key: &str) {
        self.ws.panel = Some(Layers);
        self.play = false;
        let id = self.layer;
        let ids = self.selected_layers();
        let Some(i) = self.doc.layers.iter().position(|l| l.id == id) else {
            return;
        };
        let style = self.doc.layers[i].style.clone();
        let r = (|| -> Result<(), String> {
            match key {
                "import" => {
                    let Some(path) =
                        desktop::choose(Picker::Image, &self.desk.locations.images, "")?
                    else {
                        return Ok(());
                    };
                    if ext(&path) == "psd" {
                        self.read_psd(path, true, false);
                        return Ok(());
                    }
                    let pic = crate::media::load_into(&path, self.doc.working_space)?;
                    let name = path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .chars()
                        .take(30)
                        .collect::<String>();
                    let n = self.doc.place(pic, &name)?;
                    self.desk.locations.images = path.parent().unwrap_or(Path::new("")).to_owned();
                    self.desk.locations.store(&self.desk.root);
                    self.select(n);
                    self.ws.stack.multi.clear();
                    self.ws.stack.edit = "place".into();
                }
                "rename" | "group" | "place" => {
                    self.ws.stack.focus_name = true;
                    self.ws.stack.edit = key.into();
                    self.ws.stack.text = match key {
                        "rename" => self.doc.layers[i].name.clone(),
                        "group" => {
                            if style.group.is_empty() {
                                "Group".into()
                            } else {
                                style.group
                            }
                        }
                        _ => String::new(),
                    };
                }
                "copylayer" => {
                    let n = self.doc.duplicate_layer(id)?;
                    self.select(n);
                    self.ws.stack.multi.clear()
                }
                "dellayer" => {
                    self.doc.remove_layers(&ids)?;
                    self.ws.stack.multi.clear();
                    self.select(
                        self.doc.layers[i.saturating_sub(1).min(self.doc.layers.len() - 1)].id,
                    )
                }
                "layerup" | "layerdown" => self.doc.reorder(
                    id,
                    if key == "layerup" {
                        i + 1
                    } else {
                        i.saturating_sub(1)
                    },
                )?,
                "merge" => match self.doc.merge_down(id, false) {
                    Ok(n) => self.select(n),
                    Err(e) => {
                        if e.starts_with("Conversion") {
                            self.ws.stack.confirm = Some(id)
                        }
                        return Err(e);
                    }
                },
                "mask" => {
                    if self.doc.mask_target == Some(id) {
                        self.doc.mask_target = None;
                    } else {
                        self.doc.style_many(&[id], |s| s.masked = true)?;
                        self.doc.mask_target = Some(id)
                    }
                }
                "dropmask" => {
                    self.doc.style_many(&[id], |s| s.masked = false)?;
                    self.doc.mask_target = None
                }
                "lock" | "solo" | "alpha" | "clip" | "ungroup" => {
                    self.doc.style_many(&ids, |s| match key {
                        "lock" => s.locked = !style.locked,
                        "solo" => s.solo = !style.solo,
                        "alpha" => s.alpha = !style.alpha,
                        "clip" => s.clip = !style.clip,
                        _ => s.group.clear(),
                    })?
                }
                _ => return Err("Unknown layer operation".into()),
            }
            Ok(())
        })();
        self.apply(r, "Layers updated");
        self.ws.layer_rev = None
    }
    fn layer_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(195.);
        let Some(l) = self.drawing_layer() else {
            return;
        };
        let style = l.style.clone();
        for group in [
            &["rename", "copylayer", "merge", "solo", "lock"][..],
            &["alpha", "clip", "mask", "dropmask", "place"],
            &["group", "ungroup", "layerup", "layerdown"],
            &["dellayer"],
        ] {
            if group[0] != "rename" {
                ui.separator();
            }
            for &key in group {
                if matches!(key, "place" | "dropmask") && self.reason(cmd(key)).is_some() {
                    continue;
                }
                if key == "ungroup" && style.group.is_empty() {
                    continue;
                }
                let label = match key {
                    "solo" if style.solo => "Exit isolation".to_string(),
                    "solo" => "Isolate layer".to_string(),
                    "lock" if style.locked => "Unlock layer".to_string(),
                    "mask" if self.doc.mask_target == Some(self.layer) => {
                        "Paint on artwork".to_string()
                    }
                    "mask" if !style.masked => "Add mask".to_string(),
                    "clip" if style.clip => "Release clipping".to_string(),
                    "alpha" if style.alpha => "Unlock alpha".to_string(),
                    _ => self.ws.hint(key),
                };
                if ui
                    .add_enabled(self.reason(cmd(key)).is_none(), Button::new(label))
                    .on_hover_text(cmd(key).detail)
                    .clicked()
                {
                    self.run(key, ui.ctx());
                    ui.close()
                }
            }
        }
    }
    fn stack_controls(&mut self, ui: &mut Ui, c: Colors) {
        let ids = self.selected_layers();
        let id = self.layer;
        let Some(l) = self.drawing_layer() else {
            return;
        };
        let mut style = l.style.clone();
        let old = style.clone();
        let image = l.image.as_ref().map(|im| (im.x, im.y, im.scale));
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("composite mode")
                .width(145.)
                .selected_text(MODES.iter().find(|m| m.0 == style.blend).unwrap().1)
                .show_ui(ui, |ui| {
                    for (mode, title) in MODES {
                        ui.selectable_value(&mut style.blend, mode, title);
                    }
                });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button(" ••• ", |ui| self.layer_menu(ui))
                    .response
                    .on_hover_text("Layer actions · Right-click a layer");
                ui.menu_button("+  Add", |ui| {
                    if ui.button("Vector layer").clicked() {
                        self.vector_tool(9);
                        ui.close();
                    }
                    for key in ["addlayer", "background", "import", "group"] {
                        if ui.button(self.ws.hint(key)).clicked() {
                            self.run(key, ui.ctx());
                            ui.close()
                        }
                    }
                });
            });
        });
        let mut opacity = 100. * style.opacity;
        if precision(ui, c, "Opacity", &mut opacity, 0.0..=100.0, "%", 1.) {
            style.opacity = opacity / 100.;
        }
        if style != old {
            let r = self.doc.style_many(&ids, |s| {
                if old.opacity != style.opacity {
                    s.opacity = style.opacity
                }
                if old.blend != style.blend {
                    s.blend = style.blend
                }
            });
            self.dirty = true;
            if let Err(e) = r {
                self.status = e
            }
        }
        if self.doc.mask_target == Some(id) {
            ui.colored_label(c.accent, "Mask active · paint hides, erase reveals");
        }
        if self.ws.stack.confirm == Some(id) {
            ui.label("Merge as pixels at pose zero in every drawing? This bakes motion, masks and image placement.");
            ui.horizontal(|ui| {
                if ui.button("Convert and merge").clicked() {
                    match self.doc.merge_down(id, true) {
                        Ok(n) => {
                            self.select(n);
                            self.dirty = true
                        }
                        Err(e) => self.status = e,
                    }
                    self.ws.stack.confirm = None
                }
                if ui.button("Cancel").clicked() {
                    self.ws.stack.confirm = None
                }
            });
        }
        let edit = self.ws.stack.edit.clone();
        if edit == "place" {
            if let Some((mut x, mut y, mut scale)) = image {
                let initial = (x, y, scale);
                let mut percent = scale * 100.;
                precision(ui, c, "Horizontal", &mut x, -4096.0..=4096.0, " px", 1.);
                precision(ui, c, "Vertical", &mut y, -4096.0..=4096.0, " px", 1.);
                precision(ui, c, "Scale", &mut percent, 0.1..=800.0, "%", 0.1);
                if percent != scale * 100. {
                    scale = percent / 100.
                }
                if initial != (x, y, scale) {
                    let r = self.doc.position(id, x, y, scale);
                    self.apply(r, "Image placed")
                }
            }
            if ui.button("Done").clicked() {
                self.ws.stack.edit.clear()
            }
        } else if !edit.is_empty() {
            ui.horizontal(|ui| {
                let first = std::mem::take(&mut self.ws.stack.focus_name);
                let r = field(
                    ui,
                    &mut self.ws.stack.text,
                    if edit == "rename" {
                        "Layer name"
                    } else {
                        "Group name"
                    },
                    ui.available_width() - 132.,
                    first,
                );
                if ui.button("Done").clicked()
                    || r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                {
                    let name = self.ws.stack.text.trim().to_string();
                    let res = if edit == "rename" {
                        self.doc.rename(id, &name)
                    } else if legal_name(&name) {
                        self.doc.style_many(&ids, |s| s.group = name.clone())
                    } else {
                        Err("Enter a valid group name".into())
                    };
                    if res.is_ok() {
                        self.ws.stack.edit.clear();
                    }
                    self.apply(res, "Layer updated")
                }
                if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.ws.stack.edit.clear();
                }
            });
        }
        if ids.len() > 1 {
            ui.horizontal(|ui| {
                ui.colored_label(c.accent, format!("{} selected", ids.len()));
                for (k, label) in [("group", "Group"), ("lock", "Lock"), ("dellayer", "Delete")] {
                    if ui.small_button(label).clicked() {
                        self.run(k, ui.ctx())
                    }
                }
            });
        }
        ui.separator();
        const LABELS: [[u8; 3]; 8] = [
            [140, 140, 140],
            [237, 104, 99],
            [242, 171, 67],
            [253, 220, 104],
            [63, 193, 122],
            [69, 171, 231],
            [156, 129, 230],
            [238, 116, 169],
        ];
        ui.horizontal(|ui| {
            field(
                ui,
                &mut self.kit.search,
                "Search layers",
                ui.available_width() - 116.,
                false,
            );
            ui.menu_button("Label", |ui| {
                for (j, name) in [
                    "None", "Red", "Orange", "Yellow", "Green", "Blue", "Purple", "Pink",
                ]
                .iter()
                .enumerate()
                {
                    if ui
                        .button(egui::RichText::new(*name).color(rgb(LABELS[j])))
                        .clicked()
                    {
                        let mut d = self.doc.snapshot();
                        for &i in &ids {
                            if let Some(l) = d.layers.iter_mut().find(|l| l.id == i) {
                                l.label = j as u8
                            }
                        }
                        if let Err(e) = self.doc.install(d) {
                            self.status = e
                        }
                        self.dirty = true;
                        ui.close()
                    }
                }
            });
            if ui
                .selectable_label(self.kit.p.reference == id, "Ref")
                .on_hover_text("Reference layer for fills")
                .clicked()
            {
                self.art_command("setref", ui.ctx())
            }
        });
        let rows: Vec<_> = self
            .doc
            .editing_layers()
            .enumerate()
            .map(|(i, l)| {
                (
                    i,
                    l.id,
                    l.name.clone(),
                    l.visible,
                    l.style.clone(),
                    l.image.is_some(),
                    l.shared,
                    l.moving(true),
                )
            })
            .collect();
        let mut last = String::new();
        let mut drop_at = None;
        for (i, lid, name, visible, s, im, shared, moving) in rows.into_iter().rev() {
            if !name
                .to_lowercase()
                .contains(&self.kit.search.to_lowercase())
            {
                continue;
            }
            if !s.group.is_empty() && s.group != last {
                let folded = self.ws.stack.collapsed.contains(&s.group);
                let (bar, group) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::click());
                let p = ui.painter();
                let tip = bar.left_center() + vec2(13., 0.);
                let points = if folded {
                    [vec2(-2., -4.), vec2(2., 0.), vec2(-2., 4.)]
                } else {
                    [vec2(-4., -2.), vec2(0., 2.), vec2(4., -2.)]
                };
                p.add(egui::Shape::line(
                    points.map(|v| tip + v).to_vec(),
                    Stroke::new(1.6, muted(c)),
                ));
                let folder = bar.left_center() + vec2(35., 1.);
                p.rect_stroke(
                    Rect::from_center_size(folder, vec2(17., 12.)),
                    2.,
                    Stroke::new(1.3, muted(c)),
                    egui::StrokeKind::Inside,
                );
                p.line_segment(
                    [folder + vec2(-7., -7.), folder + vec2(-2., -7.)],
                    Stroke::new(1.5, muted(c)),
                );
                let count = self
                    .doc
                    .layers
                    .iter()
                    .filter(|l| l.style.group == s.group)
                    .count();
                p.text(
                    bar.left_center() + vec2(53., 0.),
                    Align2::LEFT_CENTER,
                    &s.group,
                    semi(14.),
                    c.text,
                );
                p.text(
                    bar.right_center() - vec2(15., 0.),
                    Align2::RIGHT_CENTER,
                    count.to_string(),
                    semi(13.),
                    muted(c),
                );
                group.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        format!("{} · {count} layers", s.group),
                    )
                });
                if group.clicked() {
                    if group
                        .interact_pointer_pos()
                        .is_none_or(|v| v.x < bar.left() + 50.)
                        || folded
                    {
                        if folded {
                            self.ws.stack.collapsed.retain(|v| v != &s.group)
                        } else {
                            self.ws.stack.collapsed.push(s.group.clone())
                        }
                    } else {
                        self.ws.stack.multi = self
                            .doc
                            .layers
                            .iter()
                            .filter(|l| l.style.group == s.group)
                            .map(|l| l.id)
                            .collect();
                        self.select(lid)
                    }
                }
                group.on_hover_text("Chevron to collapse · Name to select group");
            }
            last = s.group.clone();
            if self.ws.stack.collapsed.contains(&s.group) {
                continue;
            }
            ui.push_id(lid, |ui| {
                ui.horizontal(|ui| {
                    let w = ui.available_width() - 90.;
                    let (rect, r) = ui.allocate_exact_size(vec2(w, 54.), Sense::click_and_drag());
                    r.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::Button,
                            true,
                            ids.contains(&lid),
                            &name,
                        )
                    });
                    let row = Rect::from_min_max(rect.min, pos2(rect.right() + 88., rect.bottom()));
                    if ids.contains(&lid) {
                        ui.painter().rect_filled(
                            row,
                            9.,
                            c.accent.gamma_multiply(if lid == id { 0.17 } else { 0.09 }),
                        );
                        ui.painter().rect_filled(
                            Rect::from_center_size(
                                row.left_center() + vec2(2., 0.),
                                vec2(3., if lid == id { 32. } else { 16. }),
                            ),
                            1.5,
                            c.accent,
                        );
                    }
                    if !s.group.is_empty() {
                        ui.painter().line_segment(
                            [
                                rect.min + vec2(13., -4.),
                                rect.left_bottom() + vec2(13., 3.),
                            ],
                            Stroke::new(1., c.text.gamma_multiply(0.16)),
                        );
                    }
                    self.ws.feedback(ui, &r, false);
                    let p = ui.painter();
                    let x = if s.group.is_empty() { 10. } else { 26. };
                    let thumb = Rect::from_min_size(rect.min + vec2(x, 8.), vec2(56., 38.));
                    checker(p, thumb, 5.);
                    let label = self.doc.layers[i].label;
                    if label > 0 {
                        p.circle_filled(
                            rect.left_center() + vec2(6., 0.),
                            4.,
                            rgb(LABELS[label as usize]),
                        );
                    }
                    if let Some(t) = self.ws.layer_tiles.get(&lid) {
                        egui::Image::new((t.id(), thumb.size()))
                            .corner_radius(1)
                            .paint_at(ui, thumb);
                    }
                    if lid == id {
                        p.rect_stroke(
                            thumb.expand(2.),
                            3.,
                            Stroke::new(1.5, c.accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let title = if name.chars().count() > 21 {
                        format!("{}…", name.chars().take(19).collect::<String>())
                    } else {
                        name
                    };
                    let vector = self.doc.scene(lid).is_some();
                    let mut sub = if vector {
                        "Vector"
                    } else if shared {
                        "Shared"
                    } else if im {
                        "Image"
                    } else {
                        "Paint"
                    }
                    .to_string();
                    let mut badges = String::new();
                    for (ok, label) in [
                        (moving, "Motion"),
                        (s.masked, "Mask"),
                        (s.clip, "Clip"),
                        (s.alpha, "α"),
                        (s.solo, "Solo"),
                    ] {
                        if ok {
                            badges.push_str("   ");
                            badges.push_str(label)
                        }
                    }
                    if self.doc.mask_target == Some(lid) {
                        sub = "Editing mask".into();
                    }
                    let text = p.with_clip_rect(rect);
                    text.text(
                        thumb.right_center() + vec2(12., -9.),
                        Align2::LEFT_CENTER,
                        title,
                        semi(14.5),
                        c.text,
                    );
                    text.text(
                        thumb.right_center() + vec2(12., 10.),
                        Align2::LEFT_CENTER,
                        sub,
                        FontId::proportional(12.),
                        muted(c),
                    );
                    let offset = if self.doc.mask_target == Some(lid) {
                        74.
                    } else if shared || vector {
                        45.
                    } else {
                        33.
                    };
                    text.text(
                        thumb.right_center() + vec2(12. + offset, 10.),
                        Align2::LEFT_CENTER,
                        badges,
                        semi(11.5),
                        if lid == id { c.accent } else { muted(c) },
                    );
                    if r.secondary_clicked() {
                        if !ids.contains(&lid) {
                            self.ws.stack.multi.clear()
                        }
                        self.select(lid);
                        self.ws.stack.edit.clear();
                        self.ws.stack.confirm = None;
                    }
                    r.context_menu(|ui| self.layer_menu(ui));
                    if r.clicked() {
                        if ui.input(|i| i.modifiers.ctrl || i.modifiers.shift) {
                            let mut group = self.selected_layers();
                            if group.contains(&lid) && group.len() > 1 {
                                group.retain(|v| *v != lid);
                                self.select(group[0])
                            } else if !group.contains(&lid) {
                                group.push(lid);
                                self.select(lid)
                            }
                            self.ws.stack.multi = group;
                        } else {
                            self.ws.stack.multi.clear();
                            self.select(lid)
                        }
                        self.ws.stack.edit.clear();
                        self.ws.stack.confirm = None;
                    }
                    if r.double_clicked() {
                        self.select(lid);
                        self.stack_action("rename")
                    }
                    if r.drag_started() {
                        self.select(lid);
                        self.ws.stack.multi.clear();
                        self.ws.stack.drag = Some(lid)
                    }
                    if let Some(source) = self.ws.stack.drag
                        && let Some(pos) = ui.ctx().pointer_interact_pos()
                        && row.expand2(vec2(0., 4.)).contains(pos)
                    {
                        let above = pos.y < rect.center().y;
                        let y = if above { rect.top() } else { rect.bottom() };
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        ui.painter()
                            .circle_filled(pos2(row.left() + 4., y), 3., c.accent);
                        ui.painter().line_segment(
                            [pos2(row.left() + 4., y), pos2(row.right(), y)],
                            Stroke::new(2., c.accent),
                        );
                        if ui.input(|i| i.pointer.any_released())
                            && let Some(from) = self.doc.layers.iter().position(|l| l.id == source)
                        {
                            let dst = i + usize::from(above);
                            drop_at = Some((source, dst - usize::from(dst > from)));
                        }
                    }
                    r.on_hover_text(
                        "Drag to move · Ctrl-click to select multiple · Double-click to rename",
                    );
                    let (b, lock) = ui.allocate_exact_size(vec2(28., 38.), Sense::click());
                    self.ws.feedback(ui, &lock, s.locked);
                    let edge = Stroke::new(1.5, if s.locked { c.accent } else { muted(c) });
                    let mid = b.center();
                    let latch = Rect::from_center_size(
                        mid - vec2(if s.locked { 0. } else { 3. }, 4.),
                        vec2(9., 10.),
                    );
                    ui.painter()
                        .rect_stroke(latch, 5., edge, egui::StrokeKind::Inside);
                    ui.painter().rect_filled(
                        Rect::from_center_size(mid + vec2(0., 4.), vec2(14., 11.)),
                        3.,
                        if s.locked { c.accent } else { c.bar },
                    );
                    ui.painter().rect_stroke(
                        Rect::from_center_size(mid + vec2(0., 4.), vec2(14., 11.)),
                        3.,
                        edge,
                        egui::StrokeKind::Inside,
                    );
                    lock.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Button,
                            true,
                            if s.locked {
                                "Unlock layer"
                            } else {
                                "Lock layer"
                            },
                        )
                    });
                    if lock
                        .on_hover_text(if s.locked {
                            "Unlock layer"
                        } else {
                            "Lock layer"
                        })
                        .clicked()
                    {
                        let r = self.doc.style_many(&[lid], |s| s.locked = !s.locked);
                        self.apply(r, "Layer lock updated")
                    }
                    if self.ws.icon(
                        ui,
                        if visible { 5 } else { 6 },
                        "",
                        &self.ws.hint("visibility"),
                        false,
                    ) {
                        let r = self.doc.visibility(lid, !visible);
                        self.apply(r, "Layer updated")
                    }
                });
            });
        }
        if let Some((source, to)) = drop_at {
            let r = self.doc.reorder(source, to);
            self.apply(r, "Stack updated")
        }
        if !ui.input(|i| i.pointer.any_down()) {
            self.ws.stack.drag = None
        }
    }
}
