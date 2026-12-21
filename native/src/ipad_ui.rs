impl App {
    pub(super) fn ipad_tick(&mut self, ctx: &Context) {
        use crate::ipad;
        if ipad::suspended() {
            self.ws.persist(true);
            if let Some(r) = &mut self.desk.recovery {
                r.due = Instant::now()
            }
        }
        if !ipad::pending() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(50));
        let Some((task, first, error)) = ipad::ready() else {
            return;
        };
        if let Some(e) = error {
            self.file_error(e)
        } else if task == "name" {
            let after = self.desk.ipad_after.take();
            let file =
                first.map(|name| ipad::destination(&format!("{}.pwg", name.display()), "pwg"));
            self.submit_save(Ok(file), after)
        } else if let Some(path) = first {
            match task {
                "grain" | "tip" => {
                    if let Some(e) = self.ws.editor.as_mut() {
                        e.error = e
                            .load_texture(task == "grain", &path)
                            .err()
                            .unwrap_or_default()
                    }
                }
                "open" if ext(&path) == "pwg" => {
                    // The Files picker returns an ephemeral copy. Reuse the local original
                    // only if its bytes still match. Otherwise keep a separate, named copy.
                    match ipad::keep_artwork(&path) {
                        Ok(local) => self.request_change(Intent::Open(local)),
                        Err(error) => self.file_error(error),
                    }
                }
                "icc" => {
                    if let Err(e) = self.color.set_printer(&path) {
                        self.file_error(e)
                    }
                }
                "reference" => {
                    ipad::purpose("reference");
                    self.run(task, ctx)
                }
                _ => self.run(task, ctx),
            }
        }
        ipad::clear()
    }
}

// Keep both quantities in thumb reach, including while an eraser is active.
impl App {
    fn phone_brush_controls(&mut self, ui: &mut Ui, rect: Rect, editable: bool) {
        let c = self.ws.colors;
        let mut diameter = self.ink.radius * 2.;
        let mut opacity = self.ink.opacity * 100.;
        let mut changed = false;
        for (index, (label, v, max, unit)) in [
            ("Size", &mut diameter, 128., "px"),
            (
                if self.erase { "Strength" } else { "Opacity" },
                &mut opacity,
                100.,
                "%",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let min = if index == 0 { 2. } else { 5. };
            let x = rect.left() + rect.width() * 0.5 * index as f32;
            let area =
                Rect::from_min_size(pos2(x, rect.top()), vec2(rect.width() * 0.5, rect.height()));
            let r = ui.interact(
                area,
                ui.scope_id().with(("phone brush", index)),
                if editable {
                    Sense::click_and_drag()
                } else {
                    Sense::hover()
                },
            );
            let a = area.shrink2(vec2(11., 4.));
            if (r.clicked() || r.dragged())
                && let Some(pt) = r.interact_pointer_pos()
            {
                *v = egui::remap_clamp(pt.x, a.x_range(), min..=max).round();
                changed = true;
            }
            r.widget_info(|| egui::WidgetInfo::slider(editable, *v as f64, label));
            let p = ui.painter();
            let y = a.bottom() - 7.;
            let tip = pos2(egui::remap_clamp(*v, min..=max, a.x_range()), y);
            p.text(a.left_top(), Align2::LEFT_TOP, label, semi(13.), c.text);
            p.text(
                a.right_top(),
                Align2::RIGHT_TOP,
                format!("{v:.0}{unit}"),
                semi(13.),
                c.accent,
            );
            p.line_segment(
                [pos2(a.left(), y), pos2(a.right(), y)],
                Stroke::new(4., c.edge),
            );
            p.line_segment([pos2(a.left(), y), tip], Stroke::new(4., c.accent));
            p.circle_filled(tip, if r.dragged() { 7. } else { 5. }, c.text);
        }
        if changed {
            self.ink.radius = diameter * 0.5;
            self.ink.opacity = opacity / 100.;
            self.remember();
        }
    }
}
