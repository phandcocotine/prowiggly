impl App {
    fn paper_ui(&mut self, ui: &mut Ui) {
        use prowiggly_engine::Paper;
        let selected = self.doc.paper();
        let colors = self.ws.colors;
        egui::ScrollArea::vertical()
            .max_height(ui.available_height())
            .show(ui, |ui| {
                ui.weak("Shared across frames. Adds a background to transparent areas.");
                ui.add_space(4.);
                for paper in Paper::ALL {
                    let active = paper == selected;
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Button, true, active, paper.name())
                    });
                    if active || response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            8.,
                            if active {
                                colors.selection
                            } else {
                                colors.text.gamma_multiply(0.06)
                            },
                        );
                    }
                    let sample =
                        Rect::from_center_size(rect.left_center() + vec2(44., 0.), vec2(72., 32.));
                    if paper == Paper::None {
                        checker(ui.painter(), sample, 6.);
                    } else {
                        let key = egui::Id::unique("paper swatch").with(paper.name());
                        let cached = ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(key));
                        let tex = cached.unwrap_or_else(|| {
                            let pixels = (0..72 * 32)
                                .map(|n| {
                                    let [r, g, b, _] = paper.pixel(n % 72, n / 72);
                                    rgb([r, g, b].map(|v| {
                                        (prowiggly_engine::srgb(v as f32 / 255.) * 255.).round()
                                            as u8
                                    }))
                                })
                                .collect::<Vec<_>>();
                            let image = egui::ColorImage::new([72, 32], pixels);
                            let tex = ui.ctx().load_texture(
                                paper.name(),
                                image,
                                egui::TextureOptions::LINEAR,
                            );
                            ui.ctx().data_mut(|d| d.insert_temp(key, tex.clone()));
                            tex
                        });
                        ui.painter().image(
                            tex.id(),
                            sample,
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                            Color32::WHITE,
                        );
                    }
                    ui.painter().text(
                        rect.left_center() + vec2(94., 0.),
                        Align2::LEFT_CENTER,
                        paper.name(),
                        semi(15.),
                        colors.text,
                    );
                    if active {
                        ui.painter().circle_filled(
                            rect.right_center() - vec2(14., 0.),
                            4.,
                            colors.accent,
                        );
                    }
                    focus_ring(ui, &response, colors);
                    if response.clicked() {
                        match self.doc.set_paper(paper) {
                            Ok(()) => {
                                if !self.doc.layers.iter().any(|l| l.id == self.layer) {
                                    if let Some(layer) = self.doc.layers.iter().find(|l| !l.shared)
                                    {
                                        self.select(layer.id);
                                    }
                                }
                                self.dirty = true;
                                self.ws.close_sheet();
                                self.status = paper.name().to_string();
                            }
                            Err(e) => self.ws.ctrl.notice = e,
                        }
                    }
                }
            });
    }
}
