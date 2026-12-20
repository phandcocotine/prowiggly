// The three groups share the tray material. Secondary actions stay icon-sized.
impl App {
    fn top(&mut self, ui: &mut Ui) {
        let c = self.ws.colors;
        let a = ui.max_rect();
        let compact = self.ws.prefs.compact;
        let narrow = a.width() < 900.;
        let button = if compact { 34. } else { 40. };
        let gap = if narrow { 2. } else { 4. };
        let step = button + gap;
        let doc_w = if narrow { 160. } else { 178. };
        let status = if !self.saving.is_empty() {
            "Saving…"
        } else if self.modified() {
            if self.saved.is_some() {
                "Edited"
            } else {
                "Unsaved"
            }
        } else if self.saved.is_some() {
            "Saved"
        } else {
            "New"
        };
        let name = self.artwork_name();
        let split_left = a.left() + doc_w + step * 2. + 16.;
        let live_w = if narrow { button } else { button + 82. };
        let split_right = a.right() - 5. * step - live_w - 18.;
        let part = |start, end| {
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    pos2(start, a.top()),
                    pos2(end, a.bottom()),
                ))
                .layout(egui::Layout::left_to_right(egui::Align::Center))
        };
        for x in [split_left, split_right] {
            ui.painter().vline(
                x,
                a.center().y - 13. ..=a.center().y + 13.,
                Stroke::new(1., c.text.gamma_multiply(0.15)),
            );
        }
        let mut doc = ui.new_child(part(a.left(), split_left));
        doc.spacing_mut().item_spacing.x = gap;
        let title = doc
            .add_sized([doc_w, button], Button::new("").frame(false))
            .on_hover_text(format!(
                "{name} · {status}\n{} · {}",
                self.ws.hint("file"),
                self.ws.hint("save")
            ));
        title.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                format!("Document · {name} · {status}"),
            )
        });
        self.ws.feedback(&doc, &title, self.ws.panel == Some(File));
        let r = title.rect;
        self.ws.ctrl.file_anchor=Some(r);
        let p = doc.painter();
        self.ws.draw(
            p,
            0,
            Rect::from_center_size(r.left_center() + vec2(18., 0.), Vec2::splat(32.)),
            c.accent,
        );
        let mut caption = name.to_owned();
        let font = semi(14.5);
        let limit = doc_w - 72.;
        if p.layout_no_wrap(caption.clone(), font.clone(), c.text)
            .size()
            .x
            > limit
        {
            caption = name.chars().take(25).collect();
            while !caption.is_empty()
                && p.layout_no_wrap(format!("{caption}…"), font.clone(), c.text)
                    .size()
                    .x
                    > limit
            {
                caption.pop();
            }
            caption.push('…');
        }
        p.text(
            r.left_center() + vec2(43., -7.),
            Align2::LEFT_CENTER,
            caption,
            font,
            c.text,
        );
        let indicator = r.left_center() + vec2(46., 10.);
        let changed = matches!(status, "Edited" | "Unsaved" | "Saving…");
        p.circle_filled(indicator, 2.7, if changed { c.accent } else { muted(c) });
        p.text(
            indicator + vec2(8., 0.),
            Align2::LEFT_CENTER,
            status,
            FontId::proportional(11.5),
            muted(c),
        );
        self.ws.draw(
            p,
            32,
            Rect::from_center_size(r.right_center() - vec2(13., 0.), Vec2::splat(16.)),
            muted(c),
        );
        if title.clicked() {
            self.run("file", ui.ctx());
        }
        if self.ws.icon(&mut doc, 1, "", &self.ws.hint("undo"), false) {
            self.run("undo", ui.ctx())
        }
        if self.ws.icon(&mut doc, 2, "", &self.ws.hint("redo"), false) {
            self.run("redo", ui.ctx())
        }
        let eye = self.notes.active || !self.notes.data.marks.is_empty();
        let tools = if self.notes.active { 3 } else { 4 } + usize::from(eye);
        let zoom_width = button + 44.;
        let width = zoom_width + step * tools as f32;
        let mut edit = ui.new_child(part((split_left + split_right - width) * 0.5, split_right));
        edit.spacing_mut().item_spacing.x = gap;
        let zoom = edit
            .add_sized([zoom_width, button], Button::new("").frame(false))
            .on_hover_text(&self.ws.hint("zoom"));
        zoom.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, "Zoom and rotation")
        });
        self.ws.feedback(&edit, &zoom, self.ws.panel == Some(View));
        self.ws.draw(
            edit.painter(),
            20,
            Rect::from_center_size(zoom.rect.left_center() + vec2(16., 0.), Vec2::splat(18.)),
            c.text,
        );
        edit.painter().text(
            zoom.rect.left_center() + vec2(33., 0.),
            Align2::LEFT_CENTER,
            format!("{:.0}%", self.zoom * 100.),
            semi(13.5),
            c.text,
        );
        if zoom.clicked() {
            self.run("zoom", ui.ctx());
        }
        if self.ws.icon(&mut edit, 31, "", &self.ws.hint("fit"), false) {
            self.run("fit", ui.ctx());
        }
        let mirror = edit
            .add_sized([button, button], Button::new("").frame(false))
            .on_hover_text(&self.ws.hint("mirror"));
        mirror.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, self.ws.flip, "Mirror canvas view")
        });
        self.ws.feedback(&edit, &mirror, self.ws.flip);
        let mid = mirror.rect.center();
        let edge = Stroke::new(1.5, if self.ws.flip { c.accent } else { c.text });
        for sign in [-1., 1.] {
            let vertices = vec![
                mid + vec2(3. * sign, -7.),
                mid + vec2(9. * sign, 6.),
                mid + vec2(3. * sign, 6.),
            ];
            edit.painter().add(egui::Shape::convex_polygon(
                vertices,
                if (sign > 0.) == self.ws.flip {
                    edge.color
                } else {
                    Color32::TRANSPARENT
                },
                edge,
            ));
        }
        edit.painter()
            .vline(mid.x, mid.y - 9. ..=mid.y + 9., Stroke::new(1., muted(c)));
        if mirror.clicked() {
            self.run("mirror", ui.ctx());
        }
        if !self.notes.active
            && self.ws.icon(
                &mut edit,
                3,
                "",
                &self.ws.hint("quick"),
                self.ws.wheel.is_some_and(|(_, b)| !b),
            )
        {
            self.run("quick", ui.ctx())
        }
        if self.ws.icon(
            &mut edit,
            4,
            "",
            &self.ws.hint("annotate"),
            self.notes.active,
        ) {
            self.run("annotate", ui.ctx());
        }
        if eye
            && self.ws.icon(
                &mut edit,
                if self.notes.visible { 5 } else { 6 },
                "",
                &self.ws.hint("visible"),
                !self.notes.visible,
            )
        {
            self.run("visible", ui.ctx());
        }
        let mut desk = ui.new_child(part(split_right + 12., a.right()));
        desk.spacing_mut().item_spacing.x = gap;
        let r = desk
            .add_sized([live_w, button], Button::new("").frame(false))
            .on_hover_text(&self.ws.hint("live"));
        r.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::Button,
                true,
                self.live_wiggle,
                "Live wiggle preview",
            )
        });
        self.ws.feedback(&desk, &r, self.live_wiggle);
        let col = if self.live_wiggle { c.accent } else { c.text };
        self.ws.draw(
            desk.painter(),
            if self.live_wiggle { 7 } else { 8 },
            Rect::from_center_size(
                r.rect.left_center() + vec2(button / 2., 0.),
                Vec2::splat(22.),
            ),
            col,
        );
        if !narrow {
            desk.painter().text(
                r.rect.left_center() + vec2(36., 0.),
                Align2::LEFT_CENTER,
                if self.live_wiggle {
                    "Live wiggle"
                } else {
                    "Frozen"
                },
                semi(14.),
                col,
            );
        }
        if r.clicked() {
            self.run("live", ui.ctx());
            self.dirty = true;
        }
        if self.ws.icon(
            &mut desk,
            9,
            "",
            &self.ws.hint("timeline"),
            self.ws.timeline,
        ) {
            self.run("timeline", ui.ctx());
        }
        if self.ws.icon(
            &mut desk,
            10,
            "",
            &self.ws.hint("layers"),
            self.ws.panel == Some(Layers),
        ) {
            self.run("layers", ui.ctx());
        }
        let kb = desk
            .add_sized([button, button], Button::new("").frame(false))
            .on_hover_text(&self.ws.hint("keys"));
        kb.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, &self.ws.hint("keys"))
        });
        self.ws.feedback(&desk, &kb, self.ws.panel == Some(Keys));
        let pt = kb.rect.center();
        let p = desk.painter();
        p.rect_stroke(
            Rect::from_center_size(pt, vec2(21., 15.)),
            3.,
            Stroke::new(1.5, c.text),
            egui::StrokeKind::Inside,
        );
        for x in -2..=2 {
            for y in [-3., 0.] {
                p.circle_filled(pt + vec2(x as f32 * 3.1, y), 0.87, c.text);
            }
        }
        p.line_segment(
            [pt + vec2(-4., 3.), pt + vec2(4., 3.)],
            Stroke::new(1.4, c.text),
        );
        if kb.clicked() {
            self.run("keys", ui.ctx())
        }
        if self.ws.icon(
            &mut desk,
            11,
            "",
            &self.ws.hint("settings"),
            self.ws.panel == Some(Settings),
        ) {
            self.run("settings", ui.ctx())
        }
        if self
            .ws
            .icon(&mut desk, 12, "", &self.ws.hint("focus"), false)
        {
            self.run("focus", ui.ctx());
        }
    }
}
