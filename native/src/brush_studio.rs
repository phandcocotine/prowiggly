const BRUSH_SECTIONS: [&str; 11] = [
    "Stroke path",
    "Stabilization",
    "Taper",
    "Shape",
    "Grain",
    "Rendering",
    "Dynamics",
    "Pressure curves",
    "Color dynamics",
    "Properties",
    "Wiggle",
];
struct PadPoint {
    sample: Sample,
    force: Option<f32>,
    tilt: Option<[f32; 2]>,
}
impl PadPoint {
    fn resolve(&self, curve: [f32; 5], tilt: f32, erase: bool) -> Sample {
        Sample {
            pressure: input_pressure(
                self.force,
                if erase { 1. } else { 0.85 },
                self.tilt,
                curve,
                tilt,
            ),
            ..self.sample
        }
    }
}
struct BrushEditor {
    draft: BrushFile,
    original: BrushFile,
    initial: BrushFile,
    global: [f32; 5],
    initial_global: [f32; 5],
    section: usize,
    compare: bool,
    discard: bool,
    exit: bool,
    error: String,
    traces: Vec<Vec<PadPoint>>,
    last_global: [f32; 5],
    start: Instant,
    texture: Option<egui::TextureHandle>,
    last: Option<BrushFile>,
    tick: u32,
    color: [u8; 3],
    preview_color: [u8; 3],
    eraser: bool,
    preview_erase: bool,
    pen_down: bool,
}
impl BrushEditor {
    fn new(original: BrushFile, initial: BrushFile, global: [f32; 5]) -> Self {
        let mut e = Self {
            draft: initial.clone(),
            initial,
            original,
            global,
            initial_global: global,
            section: 3,
            compare: false,
            discard: false,
            exit: false,
            error: String::new(),
            traces: vec![],
            last_global: global,
            start: Instant::now(),
            texture: None,
            last: None,
            tick: 0,
            color: [38, 65, 99],
            preview_color: [0; 3],
            eraser: false,
            preview_erase: false,
            pen_down: false,
        };
        e.demo();
        e
    }
    fn demo(&mut self) {
        self.traces.clear();
        for row in 0..3 {
            let line = (0..136)
                .map(|i| {
                    let t = i as f32 / 135.;
                    let a = t * std::f32::consts::PI;
                    let (x, y) = match row {
                        0 => (58. + 480. * t, 108. + 47. * (t * 7.4 + 0.5).cos()),
                        1 => (
                            78. + 452. * t - 46. * (a * 5.).sin(),
                            248. + 67. * (a * 5.).cos() - 25. * t,
                        ),
                        _ => (85. + 430. * t, 391. - 52. * t + 29. * (a * 3.).sin()),
                    };
                    Sample {
                        x,
                        y,
                        pressure: (0.06 + 0.94 * a.sin()).clamp(0., 1.),
                        time: i * 5,
                    }
                })
                .map(|sample| PadPoint {
                    force: Some(sample.pressure),
                    tilt: None,
                    sample,
                })
                .collect();
            self.traces.push(line);
        }
        self.last = None;
    }
    fn dirty(&self) -> bool {
        self.draft != self.initial || self.global != self.initial_global
    }
    fn image(&mut self, grain: bool) -> Result<(), String> {
        #[cfg(target_os="ios")]
        crate::ipad::purpose(if grain{"grain"}else{"tip"});
        let Some(path) = desktop::choose(Picker::Image, Path::new(""), "")? else {
            return Ok(());
        };
        self.load_texture(grain, &path)
    }
    fn load_texture(&mut self, grain: bool, path: &Path) -> Result<(), String> {
        let pic = media::load(path)?;
        let w = pic.w;
        let h = pic.h;
        let rgba =
            image::RgbaImage::from_raw(w, h, (*pic.rgba).clone()).ok_or("Invalid texture")?;
        let factor = (256. / w.max(h) as f32).min(1.);
        let mini = image::imageops::resize(
            &rgba,
            (w as f32 * factor).round().max(1.) as u32,
            (h as f32 * factor).round().max(1.) as u32,
            image::imageops::FilterType::Triangle,
        );
        let alpha = mini.pixels().any(|p| p[3] < 255);
        let px = mini
            .pixels()
            .map(|p| {
                if alpha && !grain {
                    p[3]
                } else {
                    let lum = (54 * p[0] as u32 + 183 * p[1] as u32 + 19 * p[2] as u32) / 256;
                    ((if grain { lum } else { 255 - lum }) * p[3] as u32 / 255) as u8
                }
            })
            .collect();
        let mask = Arc::new(Pattern::new(mini.width(), mini.height(), px)?);
        let r = Arc::make_mut(&mut self.draft.recipe);
        if grain {
            r.grain = Some(mask);
            r.depth = r.depth.max(0.65)
        } else {
            r.tip = Some(mask)
        }
        Ok(())
    }
    fn pad(&mut self, ui: &mut Ui, c: Colors, clock: u32, frames: u32) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Drawing pad").font(semi(16.)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Clear").clicked() {
                    self.traces.clear();
                    self.last = None
                }
                if ui.button("Undo").clicked() {
                    self.traces.pop();
                    self.last = None
                }
                if ui.button("Sample").clicked() {
                    self.demo()
                }
            });
        });
        let available = ui.available_size();
        let size = vec2(available.x, (available.y - 58.).clamp(176., 470.));
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter();
        let ratio = (rect.width() / 600.).min(rect.height() / 480.);
        let area = Rect::from_center_size(rect.center(), vec2(600., 480.) * ratio);
        let response = ui.interact(
            area,
            ui.scope_id().with("brush pad"),
            Sense::click_and_drag(),
        );
        let spec = if self.compare {
            &self.original
        } else {
            &self.draft
        };
        let global = if self.compare {
            self.initial_global
        } else {
            self.global
        };
        let input = SensorFrame::read(ui, global, spec.recipe.tilt);
        if (response.is_pointer_button_down_on() || response.clicked())
            && let Some(pos) = response.interact_pointer_pos()
        {
            if !self.pen_down || self.traces.is_empty() {
                if self.traces.len() >= 48 {
                    self.traces.remove(0);
                }
                self.traces.push(vec![]);
                self.start = Instant::now();
            }
            let v = (area.clamp(pos) - area.min) / ratio;
            let line = self.traces.last_mut().unwrap();
            if line.len() < 4096
                && line
                    .last()
                    .is_none_or(|s| (s.sample.x - v.x).hypot(s.sample.y - v.y) > 0.35)
            {
                let (force, tilt) = input.raw(pos);
                line.push(PadPoint {
                    force,
                    tilt,
                    sample: Sample {
                        x: v.x,
                        y: v.y,
                        pressure: 0.,
                        time: self.start.elapsed().as_millis() as u32,
                    },
                });
                self.last = None;
            }
        }
        self.pen_down = response.is_pointer_button_down_on();
        let wig = spec.wiggle && !self.eraser && spec.motion.cycles * 3 <= frames;
        let tick = if wig {
            spec.motion.pose_index(clock, frames, 7)
        } else {
            0
        };
        if wig {
            ui.ctx().request_repaint_after(Duration::from_millis(30))
        }
        if self.last.as_ref() != Some(spec)
            || self.last_global != global
            || self.tick != tick
            || self.color != self.preview_color
            || self.eraser != self.preview_erase
        {
            let mut doc = Document::new(600, 480);
            doc.layers.truncate(1);
            doc.frames = frames;
            let ink = spec.ink(self.color.map(|v| v as f32 / 255.));
            if self.eraser {
                let [r, g, b] = ink
                    .color
                    .map(|v| (prowiggly_engine::linear(v) * 255.).round() as u8);
                let block = Arc::new([r, g, b, 255].repeat(256 * 256));
                for y in 0..2 {
                    for x in 0..3 {
                        doc.layers[0].tiles.insert((x, y), block.clone());
                    }
                }
            }
            for (i, line) in self.traces.iter().enumerate() {
                let seed = i as u32 + 7;
                let samples: Vec<_> = line
                    .iter()
                    .map(|p| p.resolve(global, spec.recipe.tilt, self.eraser))
                    .collect();
                let marks = doc.recipe_preview(
                    &samples,
                    ink,
                    spec.recipe.clone(),
                    seed,
                    self.eraser,
                    wig.then_some(spec.motion),
                    FrameSample::legacy(clock, false),
                );
                doc.stamp_preview(&marks);
            }
            let image = egui::ColorImage::from_rgba_unmultiplied([600, 480], &doc.render(0, true));
            if let Some(tex) = &mut self.texture {
                tex.set(image, Default::default())
            } else {
                self.texture = Some(
                    ui.ctx()
                        .load_texture("Brush pad", image, Default::default()),
                )
            }
            self.last_global = global;
            self.last = Some(spec.clone());
            self.tick = tick;
            self.preview_color = self.color;
            self.preview_erase = self.eraser;
        }
        p.rect_filled(area, 10., Color32::from_rgb(246, 243, 235));
        if let Some(tex) = &self.texture {
            p.image(tex.id(), area, UV, Color32::WHITE);
        }
        if let Some(pos) = response.hover_pos().filter(|pos| area.contains(*pos)) {
            p.circle_stroke(
                pos,
                spec.radius * ratio,
                Stroke::new(1., Color32::from_black_alpha(160)),
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.color_edit_button_srgb(&mut self.color);
            ui.selectable_value(&mut self.compare, false, "Edited");
            ui.selectable_value(&mut self.compare, true, "Original");
            ui.toggle_value(&mut self.eraser, "Erase");
            if wig {
                ui.colored_label(c.accent, "Live wiggle");
            }
        });
    }
}
fn curve_edit(ui: &mut Ui, c: Colors, label: &str, curve: &mut [f32; 5]) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).font(semi(14.)));
        if ui.small_button("Linear").clicked() {
            *curve = LINEAR_CURVE
        }
    });
    let (rect, r) =
        ui.allocate_exact_size(vec2(ui.available_width(), 94.), Sense::click_and_drag());
    let a = rect.shrink(8.);
    let p = ui.painter();
    p.rect_filled(rect, 8., c.surround);
    if r.is_pointer_button_down_on()
        && let Some(pos) = r.interact_pointer_pos()
    {
        let i = ((pos.x - a.left()) / a.width() * 4.).round().clamp(0., 4.) as usize;
        curve[i] = ((a.bottom() - pos.y) / a.height()).clamp(0., 1.);
    }
    let points: Vec<_> = curve
        .iter()
        .enumerate()
        .map(|(i, y)| {
            pos2(
                a.left() + a.width() * i as f32 / 4.,
                a.bottom() - a.height() * y,
            )
        })
        .collect();
    for v in &points {
        p.vline(
            v.x,
            a.y_range(),
            Stroke::new(1., c.text.gamma_multiply(0.13)),
        );
    }
    p.add(egui::Shape::line(points.clone(), Stroke::new(2., c.accent)));
    for v in points {
        p.circle_filled(v, 4., c.accent);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        for y in curve {
            ui.add(
                egui::DragValue::new(y)
                    .speed(0.005)
                    .range(0.0..=1.)
                    .fixed_decimals(2),
            );
        }
    });
}
const DETAILS: [&str; 11] = [
    "Spacing is the distance between impressions in canvas pixels.",
    "Smooth sharp corners or damp hand movement. The ends remain anchored.",
    "Reduce the radius over a fraction of the stroke at either end.",
    "Use dark artwork on white, or an image with transparency. Imported tips are embedded in the brush.",
    "Stationary grain follows the paper. Moving grain follows each impression. White reveals paint.",
    "Flow applies per impression. Buildup lets overlapping impressions accumulate. Edge wash darkens the rim without fluid simulation.",
    "Map pressure and speed to size and paint coverage. Tilt adjusts effective pressure on supported pens.",
    "Drag the response points or enter values. Global pressure applies to pen input across all brushes.",
    "Seeded variation changes each impression while preserving its color across poses.",
    "Set the starting size and opacity. Brush opacity limits coverage for the entire stroke.",
    "Three held positions. Shared backgrounds, mask edits and erasures stay static. Line Boil is independent.",
];
fn edit_section(e: &mut BrushEditor, ui: &mut Ui, c: Colors, frames: u32) {
    let n = e.section;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(BRUSH_SECTIONS[n]).font(semi(17.)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button("Reset")
                .on_hover_text("Restore this section from the original")
                .clicked()
            {
                reset_section(e, n);
            }
        });
    });
    ui.add_space(3.);
    ui.weak(DETAILS[n]);
    ui.add_space(10.);
    if n == 3 || n == 4 {
        let grain = n == 4;
        ui.horizontal(|ui| {
            if ui
                .button(if grain {
                    "Import grain…"
                } else {
                    "Import tip…"
                })
                .clicked()
            {
                e.error = e.image(grain).err().unwrap_or_default();
            }
            let r = Arc::make_mut(&mut e.draft.recipe);
            let target = if grain { &mut r.grain } else { &mut r.tip };
            if let Some(t) = target.as_ref() {
                ui.weak(format!("{} × {}", t.width, t.height));
                if ui.button("Remove").clicked() {
                    *target = None;
                }
            }
        });
    }
    let b = &mut e.draft;
    let r = Arc::make_mut(&mut b.recipe);
    macro_rules! f {
        ($title:expr,$field:expr,$lo:expr,$hi:expr,$suffix:expr,$step:expr) => {{
            precision(ui, c, $title, &mut $field, $lo..=$hi, $suffix, $step);
        }};
    }
    macro_rules! pct {
        ($title:expr,$field:expr) => {{
            let mut x = $field * 100.;
            if precision(ui, c, $title, &mut x, 0.0..=100.0, "%", 1.) {
                $field = x / 100.;
            }
        }};
    }
    match n {
        0 => {
            f!("Spacing", b.spacing, 0.5, 128., " px", 0.1);
            pct!("Scatter", r.scatter);
            pct!("Jitter", r.jitter);
        }
        1 => {
            pct!("Smoothing", r.smoothing);
            pct!("Stabilization", r.stabilize);
            pct!("Streamline", r.streamline);
        }
        2 => {
            pct!("Start taper", r.start);
            pct!("End taper", r.end);
        }
        3 => {
            toggle(ui, c, &mut r.square, "Square profile");
            toggle(ui, c, &mut r.orient, "Follow stroke direction");
            f!("Aspect ratio", r.aspect, 0.05, 1., "", 0.01);
            f!("Rotation", r.angle, -180., 180., "°", 1.);
            let mut count = r.count as f32;
            f!("Impressions", count, 1., 8., "", 1.);
            r.count = count as u8;
            pct!("Size & angle jitter", r.jitter);
        }
        4 => {
            toggle(ui, c, &mut r.moving, "Moving grain");
            pct!("Depth", r.depth);
            f!("Scale", r.scale, 0.25, 64., " px", 0.25);
            f!("Rotation", r.grain_angle, -180., 180., "°", 1.);
            f!("Contrast", r.contrast, 0.1, 5., "", 0.05);
        }
        5 => {
            let mut flow = r.flow * 100.;
            if precision(ui, c, "Flow", &mut flow, 1.0..=100.0, "%", 0.1) {
                r.flow = flow / 100.;
            }
            pct!("Buildup", r.buildup);
            pct!("Hardness", r.hardness);
            pct!("Edge wash", r.edge);
        }
        6 => {
            pct!("Pressure · size", r.size_pressure);
            pct!("Pressure · opacity", r.alpha_pressure);
            f!("Velocity · size", r.size_speed, -1., 1., "", 0.01);
            f!("Velocity · opacity", r.alpha_speed, -1., 1., "", 0.01);
            f!("Tilt · pressure", r.tilt, -1., 1., "", 0.01);
        }
        7 => {
            curve_edit(ui, c, "Brush pressure", &mut r.pressure);
            curve_edit(ui, c, "Brush velocity", &mut r.velocity);
            curve_edit(ui, c, "Global pen pressure", &mut e.global);
        }
        8 => {
            pct!("Hue", r.hue);
            pct!("Saturation", r.saturation);
            pct!("Brightness", r.brightness);
            pct!("Opacity jitter", r.opacity_jitter);
        }
        9 => {
            let mut d = b.radius * 2.;
            f!("Size", d, 2., 128., " px", 1.);
            b.radius = d / 2.;
            let mut opacity = b.opacity * 100.;
            if precision(ui, c, "Opacity", &mut opacity, 5.0..=100.0, "%", 0.1) {
                b.opacity = opacity / 100.;
            }
            ui.weak("Type a category above to create it when you save.");
        }
        _ => {
            toggle(ui, c, &mut b.wiggle, "Wiggle new strokes");
            if b.wiggle {
                f!("Intensity", b.motion.position, 0., 16., " px", 0.1);
                let mut cycles = b.motion.cycles as f32;
                f!("Cycles per loop", cycles, 1., 64., "", 1.);
                b.motion.cycles = cycles as u32;
                let mut phase = b.motion.phase_degrees as f32;
                f!("Phase", phase, 0., 359., "°", 1.);
                b.motion.phase_degrees = phase as u32;
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut b.motion.playback,
                        BrushPlayback::Sequential,
                        "Sequential",
                    );
                    ui.selectable_value(
                        &mut b.motion.playback,
                        BrushPlayback::Randomized,
                        "Seeded random",
                    );
                });
                if b.motion.cycles * 3 > frames {
                    ui.colored_label(
                        c.accent,
                        format!(
                            "Needs {} samples. Increase motion timing or lower the speed.",
                            b.motion.cycles * 3
                        ),
                    );
                }
            }
        }
    }
}

fn reset_section(e: &mut BrushEditor, n: usize) {
    let src = &e.original;
    let b = &mut e.draft;
    let r = Arc::make_mut(&mut b.recipe);
    macro_rules! copy {($($f:ident),+)=>{{$(r.$f=src.recipe.$f.clone();)+}}}
    match n {
        0 => {
            b.spacing = src.spacing;
            copy!(scatter, jitter)
        }
        1 => copy!(smoothing, stabilize, streamline),
        2 => copy!(start, end),
        3 => copy!(tip, square, orient, aspect, angle, count, jitter),
        4 => copy!(grain, moving, depth, scale, grain_angle, contrast),
        5 => copy!(flow, buildup, hardness, edge),
        6 => copy!(size_pressure, alpha_pressure, size_speed, alpha_speed, tilt),
        7 => {
            copy!(pressure, velocity);
            e.global = e.initial_global
        }
        8 => copy!(hue, saturation, brightness, opacity_jitter),
        9 => {
            b.radius = src.radius;
            b.opacity = src.opacity;
            b.name = src.name.clone();
            b.category = src.category.clone();
        }
        _ => {
            b.motion = src.motion;
            b.wiggle = src.wiggle;
        }
    }
}
impl App {
    fn open_editor(&mut self) {
        if self.ws.editor.is_none() {
            let original = self.ws.book.list[self.ws.index].clone();
            let mut initial = original.clone();
            if !self.erase {
                initial.radius = self.ink.radius;
                initial.opacity = self.ink.opacity;
                if !self.drawing_layer().is_some_and(|l| l.shared) {
                    initial.wiggle = self.animated_brush;
                    initial.motion = self.variation;
                }
            }
            let mut e = BrushEditor::new(original, initial, self.ws.book.shelf.global);
            e.eraser = self.erase;
            self.ws.editor = Some(e)
        }
        self.ws.show_sheet(SheetUi::Studio);
    }
    fn leave_editor(&mut self, exit: bool) {
        if let Some(e) = self.ws.editor.as_mut()
            && e.dirty()
        {
            e.discard = true;
            e.exit = exit;
        } else {
            self.ws.editor = None;
            self.ws.close_sheet();
            if exit {
                self.request_change(Intent::Exit)
            }
        }
    }
    fn brush_editor(&mut self, ui: &mut Ui) {
        let Some(mut e) = self.ws.editor.take() else {
            return;
        };
        let c = self.ws.colors;
        let factory = self.ws.index < self.ws.book.builtins
            || self.ws.book.list[self.ws.index]
                .source
                .as_ref()
                .is_some_and(|s| !s.variant);
        let w = ui.available_width() - 4.;
        let h = ui.available_height();
        let mut save = None;
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            ui.weak("Name");
            field(
                ui,
                &mut e.draft.name,
                "Brush name",
                (w * 0.23).max(120.),
                false,
            );
            ui.weak("Category");
            field(
                ui,
                &mut e.draft.category,
                "New category",
                (w * 0.17).max(110.),
                false,
            );
            if factory {
                ui.weak("Factory original");
            }
            if e.dirty() {
                ui.colored_label(c.accent, "Edited");
            }
        });
        ui.separator();
        let body = (h - 110.).max(170.);
        let compact = w < 720.;
        let nav = if compact {
            0.
        } else {
            (w * 0.17).clamp(135., 190.)
        };
        if compact {
            egui::ComboBox::from_id_salt("brush section")
                .selected_text(BRUSH_SECTIONS[e.section])
                .show_ui(ui, |ui| {
                    for (i, n) in BRUSH_SECTIONS.iter().enumerate() {
                        ui.selectable_value(&mut e.section, i, *n);
                    }
                });
        }
        let body = if compact { body - 40. } else { body };
        let settings = if compact {
            (w * 0.49).max(190.)
        } else {
            (w * 0.31).max(250.)
        };
        let frames = self.doc.frames;
        let clock =
            (self.motion_clock.elapsed().as_secs_f64() * self.doc.fps as f64) as u32 % frames;
        ui.horizontal_top(|ui| {
            if !compact {
                ui.allocate_ui_with_layout(
                    vec2(nav, body),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("brush nav")
                            .max_height(body)
                            .show(ui, |ui| {
                                ui.set_width(nav - 6.);
                                for (i, n) in BRUSH_SECTIONS.iter().enumerate() {
                                    let (rect, click) = ui
                                        .allocate_exact_size(vec2(nav - 10., 35.), Sense::click());
                                    click.widget_info(|| {
                                        egui::WidgetInfo::selected(
                                            egui::Role::Button,
                                            true,
                                            e.section == i,
                                            *n,
                                        )
                                    });
                                    self.ws.feedback(ui, &click, e.section == i);
                                    ui.painter().text(
                                        rect.left_center() + vec2(11., 0.),
                                        Align2::LEFT_CENTER,
                                        *n,
                                        semi(14.),
                                        if e.section == i { c.accent } else { c.text },
                                    );
                                    if click.clicked() {
                                        e.section = i;
                                    }
                                }
                            });
                    },
                );
                ui.separator();
            }
            ui.allocate_ui_with_layout(
                vec2(settings, body),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("brush controls", e.section))
                        .max_height(body)
                        .show(ui, |ui| {
                            ui.set_width(settings - 10.);
                            edit_section(&mut e, ui, c, frames);
                        });
                },
            );
            ui.separator();
            ui.allocate_ui_with_layout(
                vec2(ui.available_width().max(125.), body),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    e.pad(ui, c, clock, frames);
                },
            );
        });
        ui.separator();
        if !e.error.is_empty() {
            ui.colored_label(c.accent, &e.error);
        }
        ui.horizontal_wrapped(|ui| {
            if e.discard {
                ui.label("Discard unsaved brush edits?");
                if ui.button("Discard").clicked() {
                    close = true
                }
                if ui.button("Keep editing").clicked() {
                    e.discard = false;
                    e.exit = false;
                }
            } else {
                if ui.button("Reset all").clicked() {
                    e.draft = e.original.clone();
                    e.global = e.initial_global;
                }
                if ui.button("Duplicate").clicked() {
                    e.draft.name = format!("{} copy", short_label(&e.draft.name, 34));
                    save = Some(true)
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary(ui, c, if factory { "Save as copy" } else { "Save" }, true) {
                    save = Some(factory)
                }
                if !factory && ui.button("Save As").clicked() {
                    save = Some(true)
                }
                if !e.discard && ui.button("Cancel").clicked() {
                    if e.dirty() {
                        e.discard = true
                    } else {
                        close = true
                    }
                }
            });
        });
        if let Some(copy) = save {
            if copy && e.draft.name == e.original.name {
                e.draft.name = format!("{} copy", short_label(&e.draft.name, 34))
            }
            let prev = self.ws.book.shelf.global;
            self.ws.book.shelf.global = e.global;
            match self.ws.book.upsert(e.draft.clone(), copy) {
                Ok(i) => {
                    self.ws.prefs.settings.remove(&self.ws.book.list[i].id);
                    self.ws.refresh_brush_images(ui.ctx());
                    self.select_preset(i);
                    self.ws.book.category = "All".into();
                    self.ws.filter = 0;
                    self.ws.search.clear();
                    close = true;
                }
                Err(msg) => {
                    self.ws.book.shelf.global = prev;
                    e.error = msg;
                }
            }
        }
        if close {
            self.ws.close_sheet();
            if e.exit {
                self.request_change(Intent::Exit)
            }
        } else {
            self.ws.editor = Some(e)
        }
    }
}
