// The document menu is a transient surface. Persistent inspectors keep their positions.
const FILE_GROUPS: &[&[(&str, &str)]] = &[
    &[
        ("new", "New artwork…"),
        ("open", "Open…"),
        ("recent", "Gallery · recent"),
        ("closedoc", "Close artwork"),
    ],
    &[
        ("save", "Save"), ("as", "Save as…"),
        #[cfg(target_os="ios")]
        ("photos", "Save to Photos"),
        #[cfg(not(target_os="ios"))]
        ("pictures", "Save to Pictures"),
        ("paper", "Canvas texture…"),
    ],
    &[
        ("import", "Import image…"),
        ("brushfiles", "Import brushes…"),
        ("psdimport", "Import PSD…"),
        ("svgopen", "Import SVG…"),
    ],
    &[
        ("timelapse", "Time-lapse…"),
        ("export", "Export artwork…"),
        ("png", "Export PNG…"),
        ("sequence", "PNG sequence…"),
        ("psdout", "Layered PSD…"),
        ("svgout", "Static SVG…"),
    ],
    &[
        ("colorspace", "Color management…"),
        ("exportwiggle", "Include wiggle in export"),
        ("live", "Live wiggle preview"),
    ],
    &[
        ("command", "Command palette"),
        ("keys", "Keyboard shortcuts"),
        ("settings", "Settings…"),
    ],
];
impl App {
    fn document_menu(&mut self, ctx: &Context, screen: Rect) -> Rect {
        let anchor = self.ws.ctrl.file_anchor.unwrap_or(Rect::from_min_size(
            screen.min + vec2(12., 12.),
            vec2(36., 40.),
        ));
        let c = self.ws.colors;
        let width = if self.ws.prefs.opt.large {
            308.0_f32
        } else {
            268.0_f32
        }
        .min((screen.width() - 20.).max(120.));
        let height = if self.ws.prefs.opt.large {
            40.
        } else if self.ws.prefs.compact {
            23.
        } else {
            26.
        };
        let x = anchor.left().clamp(
            screen.left() + 6.,
            (screen.right() - width - 18.).max(screen.left() + 6.),
        );
        let y = anchor.bottom() + 8.;
        let max_h = (screen.bottom() - y - 20.).max(40.);
        let mut chosen = None;
        let pending = self.io.pending() > 0 || self.ws.publish.job.is_some();
        let rows=FILE_GROUPS.iter().map(|group|group.len()).sum::<usize>()+usize::from(pending);
        let list_h=(rows as f32*height+9.*(FILE_GROUPS.len()-1) as f32).min(max_h);
        let area = egui::Area::new(egui::Id::unique("Document commands"))
            .default_size(vec2(width+12.,list_h+12.))
            .fixed_pos(pos2(x, y))
            .movable(false)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let mut frame = egui::Frame::default()
                    .fill(c.panel)
                    .inner_margin(5)
                    .corner_radius(10)
                    .stroke(Stroke::new(1., c.text.gamma_multiply(0.12)));
                frame.shadow = egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 0,
                    color: Color32::from_black_alpha(48),
                };
                frame.show(ui, |ui| {
                    ui.set_width(width);
                    ui.set_height(list_h);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    egui::ScrollArea::vertical()
                        .max_height(max_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            for (group, rows) in FILE_GROUPS.iter().enumerate() {
                                if group > 0 {
                                    let (r, _) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), 9.),
                                        Sense::hover(),
                                    );
                                    ui.painter().hline(
                                        r.left() + 6. ..=r.right() - 6.,
                                        r.center().y,
                                        Stroke::new(1., c.text.gamma_multiply(0.14)),
                                    );
                                }
                                for &(id, label) in rows.iter().chain(
                                    pending
                                        .then_some(&("cancelio", "Cancel background task"))
                                        .filter(|_| group == 1),
                                ) {
                                    let a = cmd(id);
                                    let reason = self.reason(a);
                                    let enabled = reason.is_none();
                                    let keys = self.ws.prefs.opt.keys.keys(a);
                                    let shortcut = keys
                                        .first()
                                        .map_or(String::new(), |s| s.replace("Comma", ","));
                                    let (r, res) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), height),
                                        if enabled {
                                            Sense::click()
                                        } else {
                                            Sense::hover()
                                        },
                                    );
                                    res.widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::Role::Button,
                                            enabled,
                                            label,
                                        )
                                    });
                                    if enabled && (res.hovered() || res.has_focus()) {
                                        ui.painter().rect_filled(
                                            r,
                                            5.,
                                            c.accent.gamma_multiply(
                                                if res.is_pointer_button_down_on() {
                                                    0.28
                                                } else {
                                                    0.16
                                                },
                                            ),
                                        );
                                    }
                                    let checked = match id {
                                        "live" => self.live_wiggle,
                                        "exportwiggle" => self.export_wiggle,
                                        _ => false,
                                    };
                                    let fg = if enabled {
                                        c.text
                                    } else {
                                        muted(c).gamma_multiply(0.64)
                                    };
                                    let shortcut = ui.painter().layout_no_wrap(
                                        shortcut,
                                        FontId::proportional(12.),
                                        muted(c),
                                    );
                                    let end = r.right() - 10.;
                                    let max = (end - shortcut.size().x - r.left() - 34.).max(24.);
                                    ui.painter()
                                        .with_clip_rect(Rect::from_min_size(
                                            r.min + vec2(20., 0.),
                                            vec2(max, r.height()),
                                        ))
                                        .text(
                                            r.left_center() + vec2(20., 0.),
                                            Align2::LEFT_CENTER,
                                            label,
                                            FontId::proportional(13.5),
                                            fg,
                                        );
                                    if checked {
                                        let o = r.left_center() + vec2(10., 0.);
                                        ui.painter().line_segment(
                                            [o - vec2(4., 0.), o + vec2(-1., 3.)],
                                            Stroke::new(1.6, c.accent),
                                        );
                                        ui.painter().line_segment(
                                            [o + vec2(-1., 3.), o + vec2(4., -3.)],
                                            Stroke::new(1.6, c.accent),
                                        );
                                    }
                                    ui.painter().galley(
                                        pos2(
                                            end - shortcut.size().x,
                                            r.center().y - shortcut.size().y * 0.5,
                                        ),
                                        shortcut,
                                        muted(c),
                                    );
                                    if enabled && res.clicked() {
                                        chosen = Some(id);
                                    }
                                    if let Some(why) = reason {
                                        res.on_hover_text(why);
                                    }
                                }
                            }
                        });
                });
            });
        if let Some(id) = chosen {
            self.ws.panel = None;
            self.ws.ctrl.suppress = true;
            self.run(id, ctx);
        } else if ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !anchor.contains(p) && !area.response.rect.contains(p))
        }) {
            self.ws.panel = None;
        }
        // A dismissing press must not start a stroke behind the menu.
        self.ws.blocked = true;
        area.response.rect
    }
    fn cancel_scrub(&mut self) {
        if let Some((_, r, o, _)) = self.ws.ctrl.scrub.take() {
            self.ink.radius = r;
            self.ink.opacity = o;
            self.ws.ctrl.adjusted = None;
            self.remember();
        }
    }
    fn brush_gesture(&mut self, ui: &Ui, hover: bool) -> bool {
        let ctx = ui.ctx();
        if !ctx.input(|i| i.focused)
            || self.notes.active
            || self.kit.pointer_tool()
            || !self.pointer.is_empty()
            || self.ws.ctrl.sheet.is_some()
        {
            self.cancel_scrub();
            return false;
        }
        let (pos, press, down, ctrl, shift) = ctx.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.secondary_pressed(),
                i.pointer.secondary_down(),
                i.modifiers.ctrl,
                i.modifiers.shift,
            )
        });
        if hover
            && ctrl
            && press
            && let Some(p) = pos
        {
            self.ws.ctrl.scrub = Some((p, self.ink.radius, self.ink.opacity, shift));
        }
        if let Some((origin, r, o, alpha)) = self.ws.ctrl.scrub {
            if let Some(p) = pos {
                let dx = p.x - origin.x;
                if alpha {
                    self.ink.opacity = (o + dx / 240.).clamp(0.05, 1.);
                } else {
                    self.ink.radius = ((r + dx * 0.25) * 2.).round().clamp(2., 128.) * 0.5;
                }
                self.ws.ctrl.adjusted = Some(Instant::now());
            }
            if !down {
                self.ws.ctrl.scrub = None;
                self.remember();
            }
            return true;
        }
        if !hover {
            return false;
        }
        let wheel = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| {
                    if let Event::MouseWheel {
                        unit,
                        delta,
                        modifiers,
                        ..
                    } = e
                        && modifiers.ctrl
                    {
                        let v = if delta.y != 0. { delta.y } else { delta.x };
                        let ticks = match unit {
                            egui::MouseWheelUnit::Point => v / 32.,
                            egui::MouseWheelUnit::Line => v / 3.,
                            egui::MouseWheelUnit::Page => v.signum(),
                        };
                        Some((ticks, modifiers.shift))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        });
        if wheel.is_empty() {
            return false;
        }
        for (amount, opacity) in wheel {
            if opacity {
                self.ink.opacity = (self.ink.opacity + amount * 0.05).clamp(0.05, 1.)
            } else {
                self.ink.radius =
                    (self.ink.radius + amount * (self.ink.radius * 0.12).max(0.5)).clamp(1., 64.)
            }
        }
        self.ws.ctrl.adjusted = Some(Instant::now());
        self.remember();
        true
    }
    pub(super) fn brush_adjustment_hud(&self, ui: &Ui, painter: &egui::Painter, view: view::View) {
        let Some(at) = self.ws.ctrl.adjusted else {
            return;
        };
        if self.ws.ctrl.scrub.is_none() && at.elapsed() > Duration::from_millis(650) {
            return;
        }
        if let Some(pos) = self
            .ws
            .ctrl
            .scrub
            .map(|s| s.0)
            .or_else(|| ui.ctx().pointer_hover_pos())
            .filter(|p| view.rect.contains(*p))
        {
            let c = self.ws.colors;
            if self.ws.ctrl.scrub.is_some() {
                let radius = self.ink.radius * view.scale;
                painter.circle_stroke(pos, radius, Stroke::new(3., Color32::BLACK));
                painter.circle_stroke(pos, radius, Stroke::new(1.4, Color32::WHITE));
            }
            let label = format!(
                "{:.0} px   ·   {:.0}%",
                self.ink.radius * 2.,
                self.ink.opacity * 100.
            );
            let text = painter.layout_no_wrap(label, semi(13.), c.text);
            let size = text.size() + vec2(20., 12.);
            let r = Rect::from_min_size(clamp_panel(view.rect, pos + vec2(18., 20.), size), size);
            painter.rect_filled(r, 7., c.panel);
            painter.galley(r.min + vec2(10., 6.), text, c.text);
            ui.ctx()
                .request_repaint_after(Duration::from_millis(660).saturating_sub(at.elapsed()));
        }
    }
}
