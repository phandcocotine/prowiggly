impl App {
    fn paper_ui(&mut self, ui: &mut Ui) {
        use prowiggly_engine::Paper;
        let selected = self.doc.paper();
        let colors = self.ws.colors;
        let mut visible = self.doc.paper_visible();
        egui::ScrollArea::vertical()
            .max_height(ui.available_height())
            .show(ui, |ui| {
                ui.weak(
                    "Light strokes catch the grain. Press harder or paint another pass to fill it.",
                );
                let key = egui::Id::unique("paper backing");
                if selected == Paper::None {
                    visible = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(true);
                }
                if ui.checkbox(&mut visible, "Show paper background").changed() {
                    ui.ctx().data_mut(|d| d.insert_temp(key, visible));
                    if selected != Paper::None {
                        let result = self.doc.set_surface(selected, visible);
                        self.apply(result, "Paper background updated");
                    }
                }
                ui.weak("Grain affects new marks, even with the background hidden.");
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
                            let mut doc = Document::new(72, 32);
                            doc.set_paper(paper).expect("small proof canvas");
                            let ink = prowiggly_engine::Brush {
                                radius: 10.,
                                spacing: 1.,
                                opacity: 1.,
                                color: [0.12, 0.19, 0.23],
                                dry: false,
                            };
                            let path = (0..=32)
                                .map(|i| {
                                    let t = i as f32 / 32.;
                                    prowiggly_engine::Sample {
                                        x: 5. + 58. * t,
                                        y: 20. - 8. * t,
                                        pressure: 0.25 + 0.65 * t,
                                        time: i * 3,
                                    }
                                })
                                .collect();
                            doc.paint_recipe(1, path, ink, Default::default(), 1, false, None, 0.)
                                .expect("proof brush");
                            let image = egui::ColorImage::from_rgba_unmultiplied(
                                [72, 32],
                                &doc.render(0, true),
                            );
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
                        match self.doc.set_surface(paper, visible) {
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
