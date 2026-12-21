// Shared geometry and motion for the desktop workspace. All distances are logical points.
const PAD: f32 = 16.;
const GAP: f32 = 8.;
const ROW: f32 = 52.;
const CORNER: u8 = 18;
const GLYPH: f32 = 20.;
const HAIR: f32 = 1.;
const FEEDBACK: f32 = 0.12;
const OPEN: f32 = 0.18;
const SHIFT: f32 = 0.21;
const BODY: f32 = 14.;
const TITLE: f32 = 17.;
const UV: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(1., 1.),
};
#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
struct Placement {
    open: bool,
    mini: bool,
    pos: Option<[f32; 2]>,
}
impl Panel {
    fn slot(self) -> Option<usize> {
        match self {
            Library => Some(0),
            Brush => Some(1),
            Color => Some(2),
            _ => None,
        }
    }
    fn key(self) -> egui::Id {
        egui::Id::unique(("surface", self.title()))
    }
}
fn motion(ctx: &Context, id: egui::Id, on: bool, seconds: f32) -> f32 {
    let t = ctx.animate_bool_with_time(
        id,
        on,
        if ctx.global_style().animation_time == 0. {
            0.
        } else {
            seconds
        },
    );
    t * t * (3. - 2. * t)
}
fn travel(ctx: &Context, id: egui::Id, x: f32) -> f32 {
    ctx.animate_value_with_time(
        id,
        x,
        if ctx.global_style().animation_time == 0. {
            0.
        } else {
            OPEN
        },
    )
}
fn semi(s: f32) -> FontId {
    FontId::new(s, egui::FontFamily::Name("Semibold".into()))
}
fn muted(c: Colors) -> Color32 {
    c.bar.lerp_to_gamma(c.text, 0.71)
}
fn surface(c: Colors, high: bool) -> egui::Frame {
    let dark = c.text == Color32::WHITE;
    let base = if high { c.panel } else { c.toolbar };
    egui::Frame::NONE
        .fill(base.gamma_multiply(if high || c.alpha == 1. {
            c.alpha
        } else {
            c.alpha * 0.974
        }))
        .corner_radius(CORNER)
        .stroke(Stroke::new(HAIR, c.edge))
        .shadow(egui::epaint::Shadow {
            offset: [0, if high { 9 } else { 5 }],
            blur: if high { 28 } else { 17 },
            spread: 0,
            color: Color32::from_black_alpha(if dark { 78 } else { 41 }),
        })
}
impl Workspace {
    fn shown(&self, p: Panel) -> bool {
        p.slot().map_or(self.panel == Some(p), |i| {
            self.prefs.panels[i].open && !self.prefs.panels[i].mini
        })
    }
    fn feedback(&self, ui: &Ui, r: &egui::Response, on: bool) -> f32 {
        let c = self.colors;
        let hot = motion(
            ui.ctx(),
            r.id.with("hot"),
            r.hovered() || r.has_focus(),
            FEEDBACK,
        );
        let t = motion(ui.ctx(), r.id.with("selected"), on, OPEN);
        let press = r.is_pointer_button_down_on();
        let a = r.rect.shrink(if press { 1.5 } else { 0. });
        let p = ui.painter();
        p.rect_filled(
            a,
            10.,
            c.text
                .gamma_multiply(if press { 0.15 } else { hot * 0.073 }),
        );
        p.rect_filled(a, 10., c.accent.gamma_multiply(t * 0.16));
        if r.has_focus() {
            p.rect_stroke(a, 10., Stroke::new(1.5, c.accent), egui::StrokeKind::Inside);
        }
        t
    }
    fn brush_row(&self, ui: &mut Ui, i: usize, width: f32, selected: bool) -> egui::Response {
        let preset = &self.book.list[i];
        let title = short_label(&preset.name, 13);
        let r = ui
            .add_sized([width, ROW], Button::new("").frame(false))
            .on_hover_text(if preset.wiggle {
                "Animated brush"
            } else {
                "Ordinary brush"
            });
        r.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, r.enabled(), selected, title.as_str())
        });
        let a = r.rect;
        let c = self.colors;
        let t = self.feedback(ui, &r, selected);
        let p = ui.painter();
        p.rect_filled(
            Rect::from_center_size(a.left_center() + vec2(2., 0.), vec2(3., 22. * t)),
            2.,
            c.accent.gamma_multiply(t),
        );
        p.text(
            a.left_center() + vec2(12., 0.),
            Align2::LEFT_CENTER,
            title.as_str(),
            semi(14.),
            c.text,
        );
        if preset.wiggle {
            self.draw(
                p,
                7,
                Rect::from_center_size(a.left_center() + vec2(108., 0.), Vec2::splat(16.)),
                c.accent,
            );
        }
        let w = width - 126.;
        p.image(
            self.preview(i, p.ctx()),
            Rect::from_center_size(
                a.right_center() - vec2(w * 0.5 + 6., 0.),
                vec2(w, (w * 0.27).min(37.)),
            ),
            UV,
            c.text,
        );
        r
    }
    fn transition(&mut self, ctx: &Context, light: bool) {
        let target = Colors::new(&self.prefs, light);
        let blend = |key: &str, color: Color32| {
            let [r, g, b, _] = color.to_array();
            rgb(std::array::from_fn(|i| {
                ctx.animate_value_with_time(
                    egui::Id::unique((key, i)),
                    [r, g, b][i] as f32,
                    if self.prefs.reduce || self.prefs.opt.no_fx {
                        0.
                    } else {
                        SHIFT
                    },
                )
                .round() as u8
            }))
        };
        let mut theme = target;
        theme.bar = blend("chrome", target.bar);
        theme.panel = blend("panels", target.panel);
        theme.toolbar = blend("toolbar", target.toolbar);
        theme.surround = blend("ground", target.surround);
        theme.accent = blend("tint", target.accent);
        if ratio(theme.text, theme.bar) < 4.5 {
            theme.text = if theme.text == Color32::WHITE {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
        }
        if ratio(theme.accent, theme.bar) < 4.5 {
            theme.accent = theme.text;
        }
        theme.selection = blend("selection", target.selection);
        theme.soft = blend("raised", target.soft);
        self.colors = theme;
    }
}
fn tabs(ui: &mut Ui, key: &str, c: Colors, n: &mut usize, labels: &[&str]) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 34.), Sense::hover());
    let cell = w / labels.len() as f32;
    let x = travel(ui.ctx(), ui.scope_id().with(key), *n as f32);
    let area = |i: f32| Rect::from_min_size(r.min + vec2(cell * i, 0.), vec2(cell, r.height()));
    ui.painter()
        .rect_filled(r, 10., c.text.gamma_multiply(0.052));
    ui.painter()
        .rect_filled(area(x).shrink(2.), 8., c.selection);
    for (i, label) in labels.iter().enumerate() {
        let a = area(i as f32);
        let b = ui.interact(a, ui.scope_id().with((key, i)), Sense::click());
        b.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *n == i, *label));
        if b.hovered() || b.has_focus() {
            ui.painter()
                .rect_stroke(a, 9., Stroke::new(1., c.accent), egui::StrokeKind::Inside);
        }
        if b.clicked() {
            *n = i
        }
        ui.painter().text(
            a.center(),
            Align2::CENTER_CENTER,
            label,
            semi(if cell < 60. { 12.5 } else { 14. }),
            if *n == i { c.accent } else { c.text },
        );
    }
}
fn toggle(ui: &mut Ui, c: Colors, v: &mut bool, label: &str) -> bool {
    let (a, r) = ui.allocate_exact_size(
        vec2(ui.available_width(), ui.spacing().interact_size.y.max(32.)),
        Sense::click(),
    );
    let changed = r.clicked();
    if changed {
        *v = !*v;
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *v, label));
    let t = motion(ui.ctx(), r.id, *v, OPEN);
    let p = ui.painter();
    let rail = Rect::from_center_size(a.right_center() - vec2(21., 0.), vec2(40., 23.));
    p.text(
        a.left_center(),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(BODY),
        c.text,
    );
    p.rect_filled(
        rail,
        12.,
        c.bar.lerp_to_gamma(c.text, 0.25).lerp_to_gamma(c.accent, t),
    );
    p.circle_filled(
        rail.left_center() + vec2(11.5 + 17. * t, 0.),
        if r.is_pointer_button_down_on() {
            8.
        } else {
            9.
        },
        c.text.lerp_to_gamma(c.bar, t),
    );
    if r.has_focus() || r.hovered() {
        p.rect_stroke(
            rail.expand(2.),
            13.,
            Stroke::new(1., c.accent),
            egui::StrokeKind::Outside,
        );
    }
    changed
}
fn precision(
    ui: &mut Ui,
    c: Colors,
    label: &str,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    unit: &str,
    step: f32,
) -> bool {
    let old = *v;
    let w = ui.available_width();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 1.;
        ui.spacing_mut().interact_size.y = 22.;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).font(semi(13.5)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.visuals_mut().override_text_color = Some(c.accent);
                ui.add(
                    egui::DragValue::new(v)
                        .speed(step * 0.35)
                        .range(range.clone())
                        .max_decimals(if step < 0.1 || step == 0.25 {
                            2
                        } else if step < 1. {
                            1
                        } else {
                            0
                        })
                        .suffix(unit),
                )
                .on_hover_text("Click to type · Shift-drag for precision");
            });
        });
        let (a, r) = ui.allocate_exact_size(vec2(w, 22.), Sense::click_and_drag());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, label));
        let track = a.shrink2(vec2(7., 9.));
        let (min, max) = (*range.start(), *range.end());
        if (r.is_pointer_button_down_on() || r.clicked())
            && let Some(pt) = r.interact_pointer_pos()
        {
            let x = egui::remap_clamp(pt.x, track.x_range(), min..=max);
            *v = ((x / step).round() * step).clamp(min, max);
        }
        if r.has_focus() {
            let d = ui.input(|i| {
                i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32
            });
            *v = (*v + step * d as f32).clamp(min, max);
        }
        let t = motion(
            ui.ctx(),
            r.id,
            r.hovered() || r.dragged() || r.has_focus(),
            FEEDBACK,
        );
        let p = ui.painter();
        let x = egui::remap_clamp(*v, min..=max, track.x_range());
        p.rect_filled(track, 3., c.text.gamma_multiply(0.26));
        p.rect_filled(
            Rect::from_min_max(track.min, pos2(x, track.max.y)),
            3.,
            c.accent,
        );
        let pt = pos2(x, track.center().y);
        p.circle_filled(pt, 10. + 2. * t, c.accent.gamma_multiply(0.22 * t));
        p.circle_filled(pt, 7. + t, c.bar);
        p.circle_filled(pt, 5.75 + t, if r.dragged() { c.accent } else { c.text });
    });
    old != *v
}

// A floating Area starts each pass at its previous minimum size. Give the scroll
// viewport fresh bounds so a short tool or collapsed panel cannot cap the next one.
fn inspector_body(
    ui: &mut Ui,
    key: egui::Id,
    height: f32,
    fixed: bool,
    animate: bool,
    add: impl FnOnce(&mut Ui),
) {
    let start = ui.next_widget_position();
    let limit = (height - (start.y - ui.min_rect().top())).max(32.);
    let measure = ui.scope_id().with("content extent");
    let prior = ui.ctx().data_mut(|d| d.get_temp::<f32>(measure));
    let target = if fixed {
        limit
    } else {
        prior.unwrap_or(limit).min(limit)
    };
    let h = if animate && !fixed && prior.is_some() {
        travel(ui.ctx(), measure.with("size"), target).clamp(1., limit)
    } else {
        target
    };
    let rect = Rect::from_min_size(start, vec2(ui.available_width(), h));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let out = egui::ScrollArea::vertical()
        .id_salt(key)
        .auto_shrink([false, !fixed && (!animate || prior.is_none())])
        .min_scrolled_height(0.)
        .max_height(h)
        .show(&mut child, add);
    ui.advance_cursor_after_rect(child.min_rect());
    let extent = out.content_size.y.ceil();
    if animate && prior != Some(extent) {
        ui.ctx().data_mut(|d| d.insert_temp(measure, extent));
        ui.ctx().request_repaint();
    }
    #[cfg(test)]
    ui.ctx()
        .data_mut(|d| d.insert_temp(key.with("metrics"), (out.inner_rect, out.content_size)));
}

#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
struct VectorPanel {
    // Keep a manual fit for each tool, including across constrained windows.
    sizes: [Option<Pt>; 9],
    pos: Option<Pt>,
    mini: bool,
}
impl VectorPanel {
    fn resize(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        mode: usize,
        bounds: Rect,
        right: bool,
        c: Colors,
    ) {
        let dir = if right { -1. } else { 1. };
        let corner = if right {
            rect.left_bottom()
        } else {
            rect.right_bottom()
        };
        let area = Rect::from_center_size(corner - vec2(dir * 13., 13.), vec2(26., 26.));
        let id = ui.scope_id().with("resize vector");
        let r = ui
            .interact(area, id, Sense::click_and_drag())
            .on_hover_cursor(if right {
                egui::CursorIcon::ResizeNeSw
            } else {
                egui::CursorIcon::ResizeNwSe
            })
            .on_hover_text("Resize · Double-click to fit contents");
        let tone = if r.hovered() || r.dragged() {
            c.accent
        } else {
            muted(c)
        };
        for offset in [7., 12.] {
            let p = corner - vec2(dir * 7., 7.);
            ui.painter().line_segment(
                [p - vec2(dir * offset, 0.), p - vec2(0., offset)],
                Stroke::new(1.6, tone),
            );
        }
        if r.double_clicked() {
            self.sizes[mode] = None;
        }
        if let Some(delta) = r.total_drag_delta() {
            let from = ui.ctx().data_mut(|d| *d.get_temp_mut_or::<Rect>(id, rect));
            let cap = if right {
                from.right() - bounds.left()
            } else {
                bounds.right() - from.left()
            };
            let max = vec2(cap, bounds.bottom() - from.top());
            let size = (from.size() + vec2(delta.x * dir, delta.y))
                .max(vec2(326., 244.))
                .min(max);
            self.sizes[mode] = Some([size.x, size.y]);
            self.pos = Some([
                if right {
                    from.right() - size.x
                } else {
                    from.left()
                },
                from.top(),
            ]);
            ui.ctx().request_repaint();
        } else {
            ui.ctx().data_mut(|d| d.remove::<Rect>(id));
        }
    }
}
fn clamp_panel(bounds: Rect, pos: Pos2, size: Vec2) -> Pos2 {
    pos.clamp(bounds.min, (bounds.max - size).max(bounds.min))
}
impl App {
    fn contexts(&mut self, ctx: &Context, canvas: Rect, editable: bool) {
        if self.ws.panel != Some(Loadouts) {
            self.ws.loadout_search = None;
        }
        let c = self.ws.colors;
        let bounds = canvas.shrink(10.);
        let mut transient = None;
        for p in [
            Library, Brush, Color, Layers, View, Timing, Settings, Loadouts, Measure, Keys,
        ] {
            let key = p.key();
            let slot = p.slot();
            let state = slot.map(|i| self.ws.prefs.panels[i]).unwrap_or_default();
            let show = if slot.is_some() {
                state.open
            } else {
                self.ws.panel == Some(p)
            };
            let alpha = motion(ctx, key.with("open"), show, OPEN);
            if alpha <= 0. {
                continue;
            }
            let body = motion(ctx, key.with("body"), !state.mini, SHIFT);
            let full = match p {
                Library => 368.,
                Color => 316.,
                Brush => 312.,
                Layers => 380.,
                _ => 336.,
            };
            let full=if phone_layout(){f32::min(full,(bounds.width()-2.*PAD).max(150.))}else{full};
            let width = 232. + body * (full + 2. * PAD - 232.);
            let stack = bounds.width() < 1140.
                && self.ws.shown(Color)
                && self.ws.shown(Library)
                && self.ws.shown(Brush)
                && matches!(p, Library | Brush)
                && self.ws.prefs.panels[0].pos.is_none()
                && self.ws.prefs.panels[1].pos.is_none();
            let section = if stack {
                (bounds.height() - 12.) / 2.
            } else {
                bounds.height()
            };
            let height = (section - 80.).min(620.).max(76.);
            let side = matches!(p, File | View | Loadouts | Library | Brush) ^ self.ws.prefs.left;
            let mut offset = if p == Brush && self.ws.shown(Library) && !stack {
                412.
            } else {
                0.
            };
            if p == Loadouts && self.ws.sidebar {
                offset = 262.;
            }
            let base = pos2(
                if side {
                    bounds.left() + offset + 6.
                } else {
                    bounds.right() - width - offset - 6.
                },
                bounds.top()
                    + if stack && p == Brush {
                        section + 12.
                    } else {
                        2.
                    },
            );
            let pos = if state.pos == Some([0.5, 0.5]) {
                bounds.center() - vec2(width / 2., (height + 52.) / 2.)
            } else {
                state.pos.map(Pos2::from).unwrap_or(base)
            };
            let origin = clamp_panel(bounds, pos, vec2(width, 52.));
            let mut close = false;
            let mut mini = false;
            let mut drag = Vec2::ZERO;
            let panel_area = egui::Area::new(key)
                .fixed_pos(origin + vec2(0., (1. - alpha) * 9.))
                .default_size(vec2(width, 52.))
                .constrain_to(bounds)
                .movable(false)
                .fade_in(false)
                .enabled(show)
                .interactable(show);
            let out = panel_area.show(ctx, |ui| {
                ui.set_opacity(alpha);
                ui.spacing_mut().item_spacing.y = 0.;
                surface(c, true)
                    .inner_margin(egui::Margin::symmetric(16, 6))
                    .show(ui, |ui| {
                        ui.set_width(width - 2. * PAD);
                        let (a, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::hover());
                        let b = a.right_center() - vec2(16., 0.);
                        let title = Rect::from_min_max(
                            a.min,
                            a.max - vec2(if slot.is_some() { 72. } else { 36. }, 0.),
                        );
                        if slot.is_some() {
                            let h = ui
                                .interact(title, key.with("grip"), Sense::drag())
                                .on_hover_cursor(egui::CursorIcon::Grab);

                            if h.dragged() {
                                drag = h.drag_delta();
                            }
                            self.ws.draw(
                                ui.painter(),
                                34,
                                Rect::from_center_size(
                                    a.left_center() + vec2(6., 0.),
                                    Vec2::splat(17.),
                                ),
                                muted(c),
                            );
                        }
                        ui.painter().text(
                            title.left_center() + vec2(if slot.is_some() { 20. } else { 0. }, 0.),
                            Align2::LEFT_CENTER,
                            p.title(),
                            semi(if body < 0.9 { 14. } else { TITLE }),
                            c.text,
                        );
                        for (j, tip) in ["Close", if state.mini { "Restore" } else { "Minimize" }]
                            .into_iter()
                            .enumerate()
                        {
                            if j > 0 && slot.is_none() {
                                break;
                            }
                            let center = b - vec2(35. * j as f32, 0.);
                            let r = ui
                                .interact(
                                    Rect::from_center_size(center, Vec2::splat(32.)),
                                    key.with(j),
                                    Sense::click(),
                                )
                                .on_hover_text(tip);
                            r.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::Button,
                                    true,
                                    format!("{} {}", tip, p.title()),
                                )
                            });
                            self.ws.feedback(ui, &r, false);
                            if j == 0 || state.mini {
                                self.ws.draw(
                                    ui.painter(),
                                    if j == 0 { 21 } else { 32 },
                                    Rect::from_center_size(center, Vec2::splat(18.)),
                                    c.text,
                                );
                            } else {
                                ui.painter().line_segment(
                                    [center - vec2(6., 0.), center + vec2(6., 0.)],
                                    Stroke::new(1.7, c.text),
                                );
                            }
                            if j == 0 {
                                close = r.clicked()
                            } else {
                                mini = r.clicked()
                            }
                        }
                        if body > 0. {
                            ui.painter().hline(
                                a.x_range(),
                                a.bottom() + 4.,
                                Stroke::new(1., c.text.gamma_multiply(0.11 * body)),
                            );
                            ui.add_space(14. * body);
                            let start = ui.next_widget_position();
                            let mut inner = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(Rect::from_min_size(start, vec2(full, height))),
                            );
                            // Keep the mask and the material in sync, even for short panels.
                            let height_id = key.with("measured height");
                            let measured = if body < 1. {
                                ctx.data_mut(|data| data.get_temp::<f32>(height_id))
                                    .unwrap_or(height)
                                    .min(height)
                            } else {
                                height
                            };
                            inner.set_clip_rect(
                                inner.clip_rect().intersect(
                                    Rect::from_min_size(
                                        start,
                                        vec2(width - 2. * PAD, measured * body),
                                    )
                                    .expand(2.),
                                ),
                            );
                            inner.set_opacity(body * alpha);
                            inner.spacing_mut().item_spacing = vec2(8., 8.);
                            inner.style_mut().visuals.disabled_alpha = 1.;
                            if !editable || state.mini {
                                inner.disable()
                            }
                            let content_height =
                                if p == Loadouts && self.ws.loadout_search.is_some() {
                                    inner.set_width(full - 4.);
                                    self.loadout_picker(&mut inner);
                                    inner.min_size().y
                                } else {
                                    egui::ScrollArea::vertical()
                                        .id_salt(p.title())
                                        .max_height(height)
                                        .auto_shrink([false, true])
                                        .show(&mut inner, |ui| {
                                            ui.set_width(full - 4.);
                                            self.panel_contents(ui, p);
                                        })
                                        .content_size
                                        .y
                                };
                            let extent = if body < 1. {
                                measured
                            } else {
                                content_height.min(height)
                            };
                            if body >= 1. {
                                ctx.data_mut(|data| data.insert_temp(height_id, extent));
                            }
                            ui.allocate_space(vec2(1., (extent + 10.) * body));
                        }
                    });
            });
            let rect = out.response.rect;
            if show {
                self.guard(ctx, rect, false);
            }
            if let Some(i) = slot {
                if self.ws.raise == Some(p) {
                    ctx.move_to_top(out.response.layer_id);
                    self.ws.raise = None;
                }
                let s = &mut self.ws.prefs.panels[i];
                if drag != Vec2::ZERO {
                    s.pos = Some(clamp_panel(bounds, rect.min + drag, rect.size()).into());
                }
                if mini {
                    s.mini = !s.mini;
                    if s.pos.is_none() {
                        s.pos = Some(rect.min.into())
                    }
                }
                if close {
                    s.open = false;
                }
            } else if show {
                transient = Some(rect);
                if close {
                    self.ws.panel = None
                }
            }
        }
        if let Some(rect) = transient {
            self.guard(ctx, rect, true)
        }
    }
    fn panel_contents(&mut self, ui: &mut Ui, p: Panel) {
        match p {
            File => unreachable!("Document menu is anchored to the title"),
            Keys => self.ws.show_sheet(SheetUi::Guide),
            Library => self.library(ui),
            Layers => self.layers(ui),
            Timing => self.timing(ui),
            Loadouts => self.loadouts(ui),
            Measure => self.measure_panel(ui),
            Color => self.color_panel(ui),
            Settings => self.ws.show_sheet(SheetUi::Settings),
            Brush => self.brush_settings(ui),
            View => {
                let c = self.ws.colors;
                let mut z = self.zoom * 100.;
                if precision(ui, c, "Zoom", &mut z, 25.0..=500.0, "%", 1.) {
                    self.zoom = z / 100.;
                }
                precision(ui, c, "Rotation", &mut self.ws.rot, -180.0..=180.0, "°", 1.);
                let hint = self.ws.hint("mirror");
                toggle(ui, c, &mut self.ws.flip, &hint);
                if ui.button(self.ws.hint("fit")).clicked() {
                    self.fit()
                }
                ui.label(self.ws.hint("pan"));
            }
        }
    }
    fn brush_settings(&mut self, ui: &mut Ui) {
        let c = self.ws.colors;
        let i = self.ws.index;
        if self.erase {
            ui.label(egui::RichText::new("Round eraser").font(semi(16.)));
        } else {
            ui.horizontal(|ui| {
                if ui
                    .button("Brush Studio")
                    .on_hover_text("Edit and test this brush")
                    .clicked()
                {
                    self.open_editor();
                }
                if ui.button("Library").clicked() {
                    self.switch(Library)
                }
                if ui.button("Bookmark size").clicked() {
                    self.bookmark();
                }
            });
            ui.label(egui::RichText::new(&self.ws.book.list[i].name).font(semi(16.)));
            self.size_stops(ui);
        }
        let short = ui.available_height() < 230.;
        let mut d = self.ink.radius * 2.;
        let mut o = self.ink.opacity * 100.;
        if precision(ui, c, "Size", &mut d, 2.0..=128.0, " px", 1.) {
            self.ink.radius = d * 0.5;
            self.ws.footprint = true;
            self.remember();
        }
        if precision(
            ui,
            c,
            if self.erase { "Strength" } else { "Opacity" },
            &mut o,
            5.0..=100.0,
            "%",
            1.,
        ) {
            self.ink.opacity = o * 0.01;
            self.remember();
        }
        if !short {
            ui.separator();
        }
        if self.erase {
            let mut soft = self.ws.prefs.eraser_softness * 100.;
            if precision(ui, c, "Softness", &mut soft, 0.0..=100.0, "%", 1.) {
                self.set_eraser_softness(soft * 0.01);
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Full erase")
                    .on_hover_text("Hard edge, 100% strength")
                    .clicked()
                {
                    self.set_eraser_softness(0.);
                    self.ink.opacity = 1.;
                    self.sync_eraser();
                }
                if ui.button(&self.ws.hint("brush")).clicked() {
                    self.leave_eraser();
                }
            });
            return;
        }
        if self.drawing_layer().is_some_and(|l| l.shared) {
            ui.weak("Shared backgrounds stay static.");
            return;
        }

        let mut enabled = self.animated_brush;
        if toggle(ui, c, &mut enabled, "Wiggle new strokes") {
            self.set_animated_brush(enabled);
        }
        if !enabled {
            ui.collapsing("Line Boil", |ui| {
                precision(ui, c, "New strokes", &mut self.boil, 0.0..=24.0, " px", 0.5);
            });
        }
        if self.animated_brush {
            self.studio_wiggle(ui);
        }
        if ui.button(&self.ws.hint("timing")).clicked() {
            self.switch(Timing)
        }
    }
    fn studio_wiggle(&mut self, ui: &mut Ui) {
        let c = self.ws.colors;
        let v = &mut self.variation;
        precision(ui, c, "Intensity", &mut v.position, 0.0..=16.0, " px", 0.1);
        let mut cycles = v.cycles as f32;
        let mut angle = v.phase_degrees as f32;
        let max = (self.doc.frames / 3).clamp(1, 64);
        if v.cycles > max {
            ui.colored_label(
                c.accent,
                format!("Choose at most {max} cycles for this loop."),
            );
            if ui.button("Fit to loop").clicked() {
                v.cycles = max;
                cycles = max as f32;
            }
        }
        if max > 1
            && precision(
                ui,
                c,
                "Cycles per loop",
                &mut cycles,
                1.0..=max as f32,
                "",
                1.,
            )
        {
            v.cycles = cycles as _;
        }
        if precision(ui, c, "Phase offset", &mut angle, 0.0..=359.0, "°", 1.) {
            v.phase_degrees = angle as _;
        }
        let mut mode = usize::from(v.playback == BrushPlayback::Randomized);
        tabs(ui, "order", c, &mut mode, &["Sequential", "Seeded random"]);
        v.playback = if mode == 0 {
            BrushPlayback::Sequential
        } else {
            BrushPlayback::Randomized
        };
    }
    fn library(&mut self, ui: &mut Ui) {
        self.brush_library(ui)
    }
}
fn hex_value(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 || !s.bytes().all(|v| v.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(s, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}
fn disc_hs(d: Vec2) -> (f32, f32) {
    (
        (-d.angle() / std::f32::consts::TAU).rem_euclid(1.),
        d.length().min(1.),
    )
}
fn hsv(h: f32, s: f32, v: f32) -> [u8; 3] {
    egui::ecolor::rgb_from_hsv((h, s, v)).map(|x| (x * 255.).round() as u8)
}
impl App {
    fn color_panel(&mut self, ui: &mut Ui) {
        ui.collapsing("Color harmonies", |ui| {
            ui.weak("Base · analogous · triadic · complement");
            swatch_line(ui, &harmonies(rgba(self.ink)), &mut self.ink.color);
            if ui.button("Extract palette from image…").clicked() {
                self.art_command("reference", ui.ctx())
            }
        });
        let c = self.ws.colors;
        let initial = self.ink.color.map(|v| (v * 255.).round() as u8);
        let mut s = initial;
        let (h, sat, v) = egui::ecolor::hsv_from_rgb(self.ink.color);
        if v > 0. {
            self.ws.sat = sat;
            if sat > 0. {
                self.ws.hue = h
            }
        }
        if self.ws.disc.is_none() {
            let mut pix = Vec::with_capacity(400 * 400 * 4);
            for y in 0..400 {
                for x in 0..400 {
                    let d = vec2(x as f32 - 199.5, y as f32 - 199.5) / 199.;
                    let (h, s) = disc_hs(d);
                    pix.extend(hsv(h, s, 1.));
                    pix.push(((1. - d.length()) * 199. * 255.) as u8);
                }
            }
            self.ws.disc = Some(ui.ctx().load_texture(
                "Hue and saturation",
                egui::ColorImage::from_rgba_unmultiplied([400, 400], &pix),
                Default::default(),
            ));
        }
        let small = ui.ctx().content_rect().height() < 710.;
        if small {
            ui.spacing_mut().item_spacing.y = 4.;
        }
        let diameter = if small { 118. } else { 216. };
        let (row, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), diameter + 4.), Sense::hover());
        let a = Rect::from_center_size(row.center(), Vec2::splat(diameter));
        let r = ui
            .interact(a, ui.scope_id().with("picker"), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::Crosshair);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Hue and saturation"));
        if (r.is_pointer_button_down_on() || r.clicked())
            && let Some(pt) = r.interact_pointer_pos()
        {
            (self.ws.hue, self.ws.sat) = disc_hs((pt - a.center()) / (diameter * 0.5));
            s = hsv(self.ws.hue, self.ws.sat, v);
        }
        let p = ui.painter();
        p.image(
            self.ws.disc.as_ref().unwrap().id(),
            a,
            UV,
            Color32::from_gray((v * 255.).round() as u8),
        );
        let cursor = a.center()
            + Vec2::angled(-self.ws.hue * std::f32::consts::TAU)
                * self.ws.sat
                * (diameter * 0.5 - 1.);
        p.circle_stroke(cursor, 8., Stroke::new(4., Color32::from_black_alpha(115)));
        p.circle_stroke(cursor, 8., Stroke::new(2., Color32::WHITE));
        let mut bright = v * 100.;
        if precision(ui, c, "Brightness", &mut bright, 0.0..=100.0, "%", 1.) {
            s = hsv(self.ws.hue, self.ws.sat, bright / 100.);
        }
        ui.horizontal(|ui| {
            let (a, _) = ui.allocate_exact_size(vec2(62., 32.), Sense::hover());
            ui.painter().rect_filled(a, 8., rgb(s));
            let id = ui.scope_id().with("hex");
            if !ui.memory(|m| m.has_focus(id)) {
                self.ws.hex = format!("#{:02X}{:02X}{:02X}", s[0], s[1], s[2]);
            }
            let edit = ui
                .add(
                    egui::TextEdit::singleline(&mut self.ws.hex)
                        .id(id)
                        .char_limit(7)
                        .desired_width(92.)
                        .margin(7.),
                )
                .on_hover_text("HEX color");
            if edit.changed()
                && let Some(color) = hex_value(&self.ws.hex)
            {
                s = color
            }
            if edit.has_focus() && hex_value(&self.ws.hex).is_none() {
                ui.colored_label(c.accent, "6 digits");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self
                    .ws
                    .icon(ui, 14, "", &self.ws.hint("sample"), self.ws.pick)
                {
                    self.ws.pick = !self.ws.pick
                }
            });
        });
        ui.horizontal(|ui| {
            for (v, label) in s.iter_mut().zip(["R", "G", "B"]) {
                ui.label(egui::RichText::new(label).color(muted(c)));
                ui.add_sized([76., 30.], egui::DragValue::new(v).range(0..=255))
                    .on_hover_text(format!("{label} · Click to type"));
            }
        });
        if !small {
            ui.separator();
        }
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("My palette").font(semi(15.)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let has = self.ws.prefs.palette.contains(&s);
                if ui
                    .button(if has { "Remove swatch" } else { "+ Add swatch" })
                    .clicked()
                {
                    if has {
                        self.ws.prefs.palette.retain(|x| *x != s)
                    } else {
                        self.ws.prefs.palette.push(s)
                    }
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8., if small { 4. } else { 8. });
            if small {
                ui.spacing_mut().interact_size.y = 24.;
            }
            for &sw in &self.ws.prefs.palette {
                let label = format!("#{:02X}{:02X}{:02X}", sw[0], sw[1], sw[2]);
                let (a, r) = ui
                    .allocate_exact_size(vec2(44., if small { 24. } else { 36. }), Sense::click());
                r.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, s == sw, label.as_str())
                });
                let r = r.on_hover_text(label);
                ui.painter().rect_filled(a, 8., rgb(sw));
                if r.hovered() || r.has_focus() {
                    ui.painter().rect_stroke(
                        a.expand(2.),
                        9.,
                        Stroke::new(1., c.text),
                        egui::StrokeKind::Outside,
                    );
                }
                if r.clicked() {
                    s = sw;
                }
                if sw == s {
                    self.ws.draw(
                        ui.painter(),
                        37,
                        Rect::from_center_size(a.center(), Vec2::splat(21.)),
                        if ratio(rgb(sw), Color32::WHITE) > 4.5 {
                            Color32::WHITE
                        } else {
                            Color32::BLACK
                        },
                    );
                }
            }
        });
        if !self.ws.prefs.opt.colors.is_empty() {
            ui.weak("Recent colors");
            ui.horizontal_wrapped(|ui| {
                for sw in &self.ws.prefs.opt.colors {
                    if ui
                        .add_sized([25., 25.], Button::new("").fill(rgb(*sw)))
                        .on_hover_text(format!("#{:02X}{:02X}{:02X}", sw[0], sw[1], sw[2]))
                        .clicked()
                    {
                        s = *sw;
                    }
                }
            });
        }
        if initial != s {
            self.ink.color = s.map(|v| v as f32 / 255.);
        }
    }
    fn palette_windows(&mut self, ctx: &Context) {
        let c = self.ws.colors;
        let screen = ctx.content_rect();
        let show = motion(ctx, egui::Id::unique("show shelf"), self.ws.sidebar, OPEN);
        let expand = motion(
            ctx,
            egui::Id::unique("expand shelf"),
            !self.ws.prefs.shelf_mini,
            SHIFT,
        );
        if show > 0. {
            let base = pos2(
                if self.ws.prefs.left {
                    screen.right() - 276.
                } else {
                    16.
                },
                screen.top() + 84.,
            );
            let mut open = true;
            let mut win = egui::Window::new("Loadouts")
                .id(egui::Id::unique("floating brushes"))
                .frame(surface(c, true).inner_margin(14))
                .default_width(230.)
                .default_pos(self.ws.prefs.sidebar.map(Pos2::from).unwrap_or(base))
                .open(&mut open)
                .resizable(false)
                .collapsible(false)
                .fade_in(false)
                .fade_out(false);
            if self.ws.pin_reset {
                win = win.current_pos(base);
                self.ws.pin_reset = false;
            }
            let out = win.show(ctx, |ui| {
                ui.set_width(230.);
                ui.set_opacity(show);
                if !self.ws.sidebar {
                    ui.disable();
                }
                ui.horizontal(|ui| {
                    self.set_selector(ui);
                    if self.ws.icon(
                        ui,
                        if self.ws.prefs.shelf_mini { 32 } else { 33 },
                        "",
                        "Collapse or expand",
                        false,
                    ) {
                        self.ws.prefs.shelf_mini = !self.ws.prefs.shelf_mini;
                    }
                });
                if expand > 0. {
                    ui.set_opacity(expand * show);
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(
                                self.ws.prefs.pin,
                                if self.ws.prefs.pin { "Pinned" } else { "Pin" },
                            )
                            .clicked()
                        {
                            self.ws.prefs.pin = !self.ws.prefs.pin;
                        }
                        if self.ws.icon(ui, 13, "Manage", "Edit loadout", false) {
                            self.ws.panel = Some(Loadouts)
                        }
                    });
                    let ids = self.ws.prefs.active_set().ids.clone();
                    egui::ScrollArea::vertical()
                        .max_height(
                            ((screen.height() - 320.).max(110.)).min(ids.len().max(1) as f32 * 60.)
                                * expand,
                        )
                        .show(ui, |ui| {
                            if ids.is_empty() {
                                ui.label("Use Manage to add brushes.");
                            }
                            for id in ids {
                                if let Some(i) = self.ws.book.find(&id) {
                                    let row = self.ws.brush_row(ui, i, 226., i == self.ws.index);
                                    if row.clicked() {
                                        self.select_preset(i)
                                    }
                                } else {
                                    ui.weak("Missing brush").on_hover_text(id);
                                }
                            }
                        });
                }
            });
            if let Some(o) = out {
                self.ws.prefs.sidebar = Some(o.response.rect.min.into());
                let over = ctx
                    .pointer_interact_pos()
                    .is_some_and(|p| o.response.rect.expand(3.).contains(p));
                if over {
                    self.ws.blocked = true;
                } else if !self.ws.prefs.pin
                    && self.ws.panel.is_none()
                    && self.ws.wheel.is_none()
                    && !self.ws.blocked
                    && ctx.input(|i| i.pointer.primary_pressed())
                {
                    self.ws.blocked = true;
                    open = false;
                }
            }
            if !open {
                self.ws.sidebar = false;
                self.ws.prefs.pin = false;
            }
        }
        let visible = self.ws.wheel.is_some();
        let t = motion(ctx, egui::Id::unique("radial open"), visible, OPEN);
        if visible {
            self.ws.last_wheel = self.ws.wheel
        }
        if t <= 0. {
            return;
        }
        let Some((center, brushes)) = self.ws.last_wheel else {
            return;
        };
        let side = if brushes { 340. } else { 272. };
        let out = egui::Area::new(egui::Id::unique(("radial", brushes)))
            .fixed_pos(center - Vec2::splat(side / 2.))
            .default_size(Vec2::splat(side))
            .order(egui::Order::Foreground)
            .movable(false)
            .fade_in(false)
            .enabled(visible)
            .show(ctx, |ui| {
                ui.set_opacity(t);
                let (a, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
                let center = a.center();
                let ids = self.ws.prefs.active_set().ids.clone();
                let pages = ids.len().div_ceil(6).max(1);
                self.ws.page = self.ws.page.min(pages - 1);
                let slots = if brushes {
                    ids.len().saturating_sub(self.ws.page * 6).min(6)
                } else {
                    6
                };
                let radius = (if brushes { 118. } else { 88. }) * (0.86 + 0.14 * t);
                let actions = self.ws.prefs.opt.slots.clone().map(|s| cmd(&s));
                let p = ui.painter().clone();
                if !brushes {
                    p.circle_filled(center, radius + 41., c.bar.gamma_multiply(0.94));
                    p.circle_stroke(
                        center,
                        radius + 41.,
                        Stroke::new(1., c.text.gamma_multiply(0.15)),
                    );
                } else {
                    p.circle_stroke(center, radius, Stroke::new(3., c.bar.gamma_multiply(0.7)));
                    if slots == 0 {
                        p.text(
                            center - vec2(0., 70.),
                            Align2::CENTER_CENTER,
                            "Empty loadout",
                            semi(15.),
                            c.text,
                        );
                    }
                }
                for n in 0..slots {
                    let angle = n as f32 * std::f32::consts::TAU / slots as f32;
                    let pos = center + vec2(angle.sin(), -angle.cos()) * radius;
                    let rect = Rect::from_center_size(
                        pos,
                        if brushes {
                            vec2(97., 62.)
                        } else {
                            vec2(70., 66.)
                        },
                    );
                    let brush = if brushes {
                        self.ws.book.find(&ids[self.ws.page * 6 + n])
                    } else {
                        None
                    };
                    let label = if brushes {
                        brush.map_or("Missing", |i| self.ws.book.list[i].name.as_str())
                    } else {
                        actions[n].title
                    };
                    let r = ui.interact(rect, ui.scope_id().with(n), Sense::click());
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                    let r = if brushes {
                        r
                    } else {
                        r.on_hover_text(
                            self.reason(actions[n])
                                .map(str::to_string)
                                .unwrap_or_else(|| self.ws.hint(actions[n].id)),
                        )
                    };
                    let active = brush == Some(self.ws.index);
                    let label = if brushes {
                        label
                    } else {
                        match actions[n].id {
                            "library" => "Brushes",
                            "sample" => "Sample",
                            "live" => "Wiggle",
                            "command" => "Find",
                            "brushes" => "Settings",
                            "timeline" => "Frames",
                            "load" => "Loadout",
                            "keys" => "Keys",
                            _ => label,
                        }
                    };
                    let short = if !brushes && label.chars().count() > 9 {
                        format!("{}…", label.chars().take(7).collect::<String>())
                    } else {
                        label.to_owned()
                    };
                    let label = short.as_str();
                    let hot = motion(
                        ctx,
                        r.id.with("hover"),
                        r.hovered() || r.has_focus(),
                        FEEDBACK,
                    );
                    let color = if active || r.hovered() {
                        c.accent
                    } else {
                        c.text
                    };
                    if brushes {
                        p.add(surface(c, true).paint(rect));
                    }
                    p.rect_filled(
                        rect,
                        16.,
                        c.accent
                            .gamma_multiply(if active { 0.2 } else { 0.13 * hot }),
                    );
                    if active || r.has_focus() {
                        p.rect_stroke(
                            rect,
                            16.,
                            Stroke::new(1.5, c.accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if let Some(i) = brush {
                        p.image(
                            self.ws.preview(i, p.ctx()),
                            Rect::from_center_size(pos - vec2(0., 10.), vec2(82., 23.)),
                            UV,
                            color,
                        );
                    } else if !brushes {
                        self.ws.draw(
                            &p,
                            actions[n].icon,
                            Rect::from_center_size(
                                pos - vec2(0., 10.),
                                Vec2::splat(23. + hot * 2.),
                            ),
                            color,
                        );
                    }
                    p.text(
                        pos + vec2(0., 14.),
                        Align2::CENTER_CENTER,
                        label,
                        semi(13.),
                        color,
                    );
                    if r.clicked() {
                        self.ws.wheel = None;
                        if let Some(i) = brush {
                            self.select_preset(i)
                        } else if !brushes {
                            self.run(actions[n].id, ctx);
                        }
                    }
                }
                let hub = Rect::from_center_size(center, Vec2::splat(68.));
                p.circle_filled(center, 34., if brushes { c.bar } else { c.soft });
                let r = ui.interact(hub, ui.scope_id().with("hub"), Sense::click());
                r.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        if brushes {
                            "Open floating brush sidebar"
                        } else {
                            "Dismiss QuickMenu"
                        },
                    )
                });
                self.ws.draw(
                    &p,
                    if brushes { 18 } else { 21 },
                    Rect::from_center_size(
                        if brushes {
                            center - vec2(0., 7.)
                        } else {
                            center
                        },
                        Vec2::splat(24.),
                    ),
                    c.accent,
                );
                if brushes {
                    p.text(
                        center + vec2(0., 12.),
                        Align2::CENTER_CENTER,
                        "Sidebar",
                        semi(11.5),
                        c.text,
                    );
                }
                if r.clicked() {
                    self.ws.wheel = None;
                    if brushes {
                        self.ws.prefs.shelf_mini = false;
                        self.ws.sidebar = true;
                    }
                }
                if brushes
                    && pages > 1
                    && ui
                        .put(
                            Rect::from_center_size(center + vec2(0., 53.), vec2(80., 29.)),
                            Button::new(format!("{} / {}  →", self.ws.page + 1, pages)),
                        )
                        .clicked()
                {
                    self.ws.page = (self.ws.page + 1) % pages;
                }
            });
        if visible {
            self.guard(ctx, out.response.rect, true);
        }
    }
}

impl App {
    pub fn layer_rows(&mut self, ui: &mut Ui) {
        let c = self.ws.colors;
        let key = (self.doc.revision_number(), self.doc.selected_frame());
        if self.ws.layer_rev != Some(key) {
            self.ws.layer_tiles.clear();
            self.ws.layer_preview = None;
            self.ws.layer_rev = Some(key);
        }
        // Keep full-resolution layer compositing off the UI thread. Dropping a
        // stale receiver stops its worker between layers when the document changes.
        if self.pointer.is_empty()
            && self.pending_paint.is_none()
            && self.ws.layer_preview.is_none()
            && self.ws.layer_tiles.len() < self.doc.layers.len()
        {
            let mut doc = Document::new(self.doc.width, self.doc.height);
            let layers: Vec<_> = self
                .doc
                .editing_layers()
                .filter(|l| !self.ws.layer_tiles.contains_key(&l.id))
                .cloned()
                .collect();
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = ui.ctx().clone();
            if std::thread::Builder::new()
                .name("Layer thumbnails".into())
                .spawn(move || {
                    let (w, h) = (doc.width, doc.height);
                    let scale = (96. / w as f32).min(64. / h as f32);
                    let tw = (w as f32 * scale).round().max(1.) as u32;
                    let th = (h as f32 * scale).round().max(1.) as u32;
                    for mut layer in layers {
                        let id = layer.id;
                        layer.shared = false;
                        layer.style.clip = false;
                        layer.visible = true;
                        doc.layers = vec![layer];
                        let data = doc.render(0, true);
                        let mut pix = vec![0; 96 * 64 * 4];
                        for y in 0..th {
                            for x in 0..tw {
                                // Average covered color separately from alpha, including
                                // subpixel strokes missed by single-point sampling.
                                let (mut sum, mut count) = ([0u64; 4], 0u64);
                                for sy in y * h / th..((y + 1) * h / th).max(y * h / th + 1) {
                                    for sx in x * w / tw..((x + 1) * w / tw).max(x * w / tw + 1) {
                                        let at = ((sy * w + sx) * 4) as usize;
                                        let a = data[at + 3] as u64;
                                        for j in 0..3 {
                                            sum[j] += data[at + j] as u64 * a;
                                        }
                                        sum[3] += a;
                                        count += 1;
                                    }
                                }
                                let dst =
                                    4 * (((y + (64 - th) / 2) * 96 + x + (96 - tw) / 2) as usize);
                                if sum[3] > 0 {
                                    for j in 0..3 {
                                        pix[dst + j] = (sum[j] / sum[3]) as u8;
                                    }
                                    pix[dst + 3] = (sum[3] / count) as u8;
                                }
                            }
                        }
                        if tx
                            .send((id, egui::ColorImage::from_rgba_unmultiplied([96, 64], &pix)))
                            .is_err()
                        {
                            break;
                        }
                        ctx.request_repaint();
                    }
                })
                .is_ok()
            {
                self.ws.layer_preview = Some(rx);
            }
        }
        if let Some(rx) = &self.ws.layer_preview {
            while let Ok((id, pixels)) = rx.try_recv() {
                self.ws.layer_tiles.insert(
                    id,
                    ui.ctx().load_texture("Layer", pixels, Default::default()),
                );
            }
        }
        self.stack_controls(ui, c);
    }
    pub fn frame_strip(&mut self, ui: &mut Ui, selected: usize, count: usize) {
        let c = self.ws.colors;
        if ui.ctx().content_rect().height() < 390. {
            ui.horizontal(|ui| {
                for id in ["play", "prev", "next", "create", "duplicate"] {
                    self.slim_button(ui, id, 44.);
                }
                ui.label(format!("{} / {}", self.shown_frame + 1, count));
                if self.ws.icon(ui, 21, "", "Close timeline", false) {
                    self.ws.timeline = false;
                }
            });
            return;
        }
        if ui.available_width() < 820. {
            ui.horizontal(|ui| {
                for id in [
                    "play",
                    "prev",
                    "next",
                    "create",
                    "duplicate",
                    "remove",
                    "onion",
                ] {
                    self.slim_button(ui, id, 44.);
                }
            });
        } else {
            ui.horizontal(|ui| {
                if self.ws.icon(
                    ui,
                    if self.play { 23 } else { 22 },
                    "",
                    &self.ws.hint("play"),
                    self.play,
                ) {
                    self.toggle_play();
                }
                ui.label(
                    egui::RichText::new(format!("{}  /  {}", self.shown_frame + 1, count))
                        .font(semi(14.)),
                );
                let mut fps = self.doc.authored_fps();
                egui::ComboBox::from_id_salt("authored_fps")
                    .width(94.)
                    .selected_text(format!("{fps} FPS"))
                    .show_ui(ui, |ui| {
                        for rate in AUTHORED_RATES {
                            ui.selectable_value(&mut fps, rate, format!("{rate} FPS"));
                        }
                    });
                if fps != self.doc.authored_fps() {
                    self.timeline_action(|doc| doc.set_authored_fps(fps));
                }
                if self
                    .ws
                    .icon(ui, 28, "Onion skin", &self.ws.hint("onion"), self.onion)
                {
                    self.onion = !self.onion;
                }
                if ui
                    .button(format!("{}× Hold", self.doc.hold(selected)))
                    .on_hover_text("Hold, onion skin and playback range")
                    .clicked()
                {
                    self.start_tool("times")
                }
                ui.separator();
                if self
                    .ws
                    .icon(ui, 26, "Frame", &self.ws.hint("create"), false)
                {
                    self.timeline_action(|doc| doc.add_frame(false));
                }
                if self.ws.icon(ui, 27, "", &self.ws.hint("duplicate"), false) {
                    self.timeline_action(|doc| doc.add_frame(true));
                }
                if ui
                    .add_enabled_ui(selected > 0, |ui| {
                        self.ws.icon(ui, 24, "", &self.ws.hint("left"), false)
                    })
                    .inner
                {
                    self.timeline_action(|doc| doc.move_frame(selected - 1));
                }
                if ui
                    .add_enabled_ui(selected + 1 < count, |ui| {
                        self.ws.icon(ui, 25, "", &self.ws.hint("right"), false)
                    })
                    .inner
                {
                    self.timeline_action(|doc| doc.move_frame(selected + 1));
                }
                if ui
                    .add_enabled_ui(count > 1, |ui| {
                        self.ws.icon(ui, 29, "", &self.ws.hint("remove"), false)
                    })
                    .inner
                {
                    self.timeline_action(Document::delete_frame);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.ws.icon(
                        ui,
                        13,
                        "Motion loop",
                        &self.ws.hint("timing"),
                        self.ws.panel == Some(Timing),
                    ) {
                        self.switch(Timing);
                    }
                });
            });
        }
        let mut choose = None;
        egui::ScrollArea::horizontal()
            .max_height(80.)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (index, thumb) in self.thumbnails.iter().enumerate() {
                        let on = index == self.shown_frame;
                        let r = ui.add_sized([102., 74.], Button::new("").frame(false));
                        r.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Button,
                                true,
                                on,
                                format!("Frame {}", index + 1),
                            )
                        });
                        let a = Rect::from_min_size(r.rect.min + vec2(3., 3.), vec2(96., 51.));
                        let p = ui.painter();
                        p.rect_filled(a, 7., c.surround);
                        if let Some(t) = thumb {
                            let size = t.size_vec2();
                            let fit = (a.width() / size.x).min(a.height() / size.y);
                            egui::Image::new((t.id(), size * fit))
                                .corner_radius(5)
                                .paint_at(ui, Rect::from_center_size(a.center(), size * fit));
                        }
                        if on || r.hovered() || r.has_focus() {
                            p.rect_stroke(
                                a.expand(2.),
                                8.,
                                Stroke::new(if on { 2. } else { 1. }, c.accent),
                                egui::StrokeKind::Outside,
                            );
                        }
                        p.text(
                            r.rect.center_bottom() - vec2(0., 8.),
                            Align2::CENTER_CENTER,
                            index + 1,
                            semi(13.),
                            if on { c.accent } else { c.text },
                        );
                        if r.clicked() {
                            choose = Some(index);
                        }
                    }
                })
            });
        if let Some(i) = choose {
            self.choose_frame(i)
        }
    }
}

impl Workspace {
    #[cfg(test)]
    pub fn demo_visible(&self) -> [bool; 3] {
        [Library, Brush, Color].map(|p| self.shown(p))
    }
}
