use crate::media::{self, Kind as Format};
use std::sync::{Arc, atomic::Ordering};
enum ExportTarget {
    File(PathBuf),
    #[cfg(target_os = "ios")]
    Photos,
}
impl ExportTarget {
    fn gallery(_name: &str, _ext: &str) -> Result<Self, String> {
        #[cfg(target_os = "ios")]
        {
            Ok(Self::Photos)
        }
        #[cfg(not(target_os = "ios"))]
        {
            desktop::picture_path(_name, _ext).map(Self::File)
        }
    }
    fn write(
        self,
        _ext: &str,
        encode: impl FnOnce(&Path) -> Result<String, String>,
    ) -> Result<String, String> {
        match self {
            Self::File(path) => encode(&path),
            #[cfg(target_os = "ios")]
            Self::Photos => crate::ipad::photos(_ext, |path| encode(path).map(|_| ())),
        }
    }
}
const GALLERY_ACTION: &str = if cfg!(target_os = "ios") {
    "Save to Photos"
} else {
    "Save to Pictures"
};
struct ExportTask {
    state: Arc<media::Progress>,
    result: std::sync::mpsc::Receiver<Result<String, String>>,
    total: u32,
}
#[derive(Default)]
struct Publication {
    job: Option<ExportTask>,
    opt: Option<media::Options>,
    inspection: Option<(
        Arc<std::sync::atomic::AtomicBool>,
        std::sync::mpsc::Receiver<media::Options>,
    )>,
    range: Option<(usize, usize)>,
    dest: String,
    preview: Option<(media::Options, u32, egui::TextureHandle)>,
    proof: Option<std::sync::mpsc::Receiver<(media::Options, u32, egui::ColorImage)>>,
    index: u32,
    playing: bool,
    start: Option<Instant>,
    recommend: Option<Format>,
    last: String,
}
impl Publication {
    fn start(
        &mut self,
        doc: &Document,
        options: media::Options,
        target: ExportTarget,
        ctx: &Context,
    ) -> Result<(), String> {
        if self.job.is_some() {
            return Err("Another export is in progress".into());
        }
        let total = options.plan(doc)?.frames;
        let snap = doc.snapshot();
        let state = Arc::new(media::Progress::default());
        let progress = state.clone();
        let (tx, result) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("artwork export".into())
            .spawn(move || {
                let _ = tx.send(target.write(options.kind.ext(), |path| {
                    media::publish(&snap, &options, path, &progress)
                }));
            })
            .map_err(|e| e.to_string())?;
        self.job = Some(ExportTask {
            state,
            result,
            total,
        });
        self.last.clear();
        self.playing = false;
        ctx.request_repaint();
        Ok(())
    }
}
impl App {
    #[cfg(target_os = "ios")]
    fn quick_picture(&mut self, ctx: &Context) {
        if self.ws.publish.job.is_some() {
            self.status = "Another export is in progress".into();
            return;
        }
        self.finish_pending();
        let doc = self.doc.snapshot();
        let sample = prowiggly_engine::FrameSample {
            authored: self.shown_frame,
            motion: self.frame,
            wiggle: self.export_wiggle,
            rest: false,
        };
        let (tx, result) = std::sync::mpsc::channel();
        match std::thread::Builder::new()
            .name("Save to Photos".into())
            .spawn(move || {
                let _ = tx.send(crate::ipad::photos("png", |path| {
                    crate::files::publish_png(path, &doc, sample, || Ok(()))
                }));
            }) {
            Ok(_) => {
                self.ws.publish.job = Some(ExportTask {
                    state: Default::default(),
                    result,
                    total: 1,
                });
                self.status = "Saving to Photos…".into();
                ctx.request_repaint();
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    #[cfg(not(target_os = "ios"))]
    fn quick_picture(&mut self, ctx: &Context) {
        self.finish_pending();
        let mut opt = media::Options::still(&self.doc, self.notes.data.resolution());
        opt.first = self.shown_frame.min(self.doc.authored_count() - 1);
        opt.last = opt.first;
        opt.pose = self.frame.min(self.doc.frames - 1);
        opt.wiggle = self.export_wiggle;
        self.status = match ExportTarget::gallery(&self.artwork_name(), "png")
            .and_then(|file| self.ws.publish.start(&self.doc, opt, file, ctx))
        {
            Ok(()) => "Saving to Pictures…".into(),
            Err(e) => e,
        };
    }
    pub(super) fn open_publish(&mut self) {
        self.ws.show_sheet(SheetUi::Publish);
        let p = &mut self.ws.publish;
        if let Some((stop, _)) = p.inspection.take() {
            stop.store(true, Ordering::Relaxed);
        }
        p.opt = None;
        p.range = None;
        p.preview = None;
        p.proof = None;
        p.last.clear();
        let d = self.doc.snapshot();
        let dpi = self.notes.data.resolution();
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel = stop.clone();
        match std::thread::Builder::new()
            .name("Inspect artwork".into())
            .spawn(move || {
                if let Some(options) =
                    media::Options::inspect(&d, dpi, || cancel.load(Ordering::Relaxed))
                {
                    let _ = tx.send(options);
                }
            }) {
            Ok(_) => p.inspection = Some((stop, rx)),
            Err(e) => p.last = e.to_string(),
        }
    }
    fn prepare_output(&mut self, mut o: media::Options) {
        let p = &mut self.ws.publish;
        p.recommend = Some(o.kind);
        o.wiggle = self.export_wiggle;
        o.pose = self.frame.min(self.doc.frames - 1);
        p.dest = Path::new(&self.path)
            .with_extension(o.kind.ext())
            .to_string_lossy()
            .into_owned();
        p.opt = Some(o);
        p.preview = None;
        p.proof = None;
        p.index = 0;
        p.playing = false;
        p.last.clear();
    }
    fn poll_publish(&mut self, ctx: &Context) {
        let p = &mut self.ws.publish;
        if !matches!(self.ws.ctrl.sheet, Some(SheetUi::Publish)) {
            if let Some((stop, _)) = p.inspection.take() {
                stop.store(true, Ordering::Relaxed);
            }
        } else if let Some((_, rx)) = &p.inspection {
            match rx.try_recv() {
                Ok(o) => {
                    p.inspection = None;
                    self.prepare_output(o);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(20))
                }
                Err(_) => {
                    p.inspection = None;
                    p.last = "Could not inspect artwork".into();
                }
            }
        }
        let p = &mut self.ws.publish;
        if let Some(job) = &p.job {
            match job.result.try_recv() {
                Ok(r) => {
                    p.last = r.unwrap_or_else(|e| e);
                    self.status = p.last.clone();
                    p.job = None
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    p.job = None;
                    p.last = "Background encoder stopped".into();
                    self.status = p.last.clone()
                }
                Err(_) => {
                    ctx.request_repaint_after(Duration::from_millis(80));
                }
            }
        }
    }
    fn publish_ui(&mut self, ui: &mut Ui) {
        if ui
            .add_enabled(
                self.ws.publish.job.is_none(),
                Button::new("Export layered PSD…"),
            )
            .clicked()
        {
            self.ws.close_sheet();
            self.run("psdout", ui.ctx());
            return;
        }
        let c = self.ws.colors;
        let title = self.artwork_name();
        let d = &self.doc;
        let p = &mut self.ws.publish;
        let Some(mut o) = p.opt.clone() else {
            if p.inspection.is_some() {
                ui.spinner();
                ui.label("Checking visible motion and transparency…");
            } else {
                ui.label(&p.last);
            }
            return;
        };
        let wide = ui.available_width() > 704.;
        let available = ui.available_height() - 3.;
        let content = |ui: &mut Ui| {
            let w = ui.available_width() - 12.;
            ui.set_width(w);
            let preview = |ui: &mut Ui, p: &mut Publication, o: &media::Options| {
                let Ok(plan) = o.plan(d) else {
                    ui.weak("Adjust export settings to preview.");
                    return;
                };
                let size = vec2(ui.available_width(), if wide { 300. } else { 148. });
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter().rect_filled(rect, 12., c.surround);
                let mut i = p.index.min(plan.frames - 1);
                if p.playing && plan.frames > 1 {
                    i = ((p
                        .start
                        .get_or_insert_with(Instant::now)
                        .elapsed()
                        .as_secs_f64()
                        * plan.fps as f64) as u32)
                        % plan.frames;
                    ui.ctx().request_repaint_after(Duration::from_millis(
                        (1000 / plan.fps).max(16) as u64,
                    ));
                }
                if let Some(rx) = p.proof.take() {
                    match rx.try_recv() {
                        Ok((opt, index, img)) if opt == *o && (p.playing || index == i) => {
                            let tex =
                                ui.ctx()
                                    .load_texture("Artwork proof", img, Default::default());
                            p.preview = Some((opt, index, tex));
                        }
                        Err(std::sync::mpsc::TryRecvError::Empty) => p.proof = Some(rx),
                        _ => {}
                    }
                }
                if p.proof.is_none()
                    && p.preview
                        .as_ref()
                        .is_none_or(|(before, idx, _)| before != o || *idx != i)
                {
                    let mut small = o.clone();
                    small.width = small.width.min(d.width).min(640);
                    if small.kind == Format::Mp4 {
                        small.kind = Format::Apng;
                        small.alpha = false;
                    }
                    if let Ok(dp) = small.plan(d) {
                        let snapshot = d.snapshot();
                        let full = o.clone();
                        let (tx, rx) = std::sync::mpsc::channel();
                        match std::thread::Builder::new()
                            .name("Export preview".into())
                            .spawn(move || {
                                let px = dp.pixels(&snapshot, &small, i);
                                let image = egui::ColorImage::from_rgba_unmultiplied(
                                    [dp.w as usize, dp.h as usize],
                                    &px,
                                );
                                let _ = tx.send((full, i, image));
                            }) {
                            Ok(_) => p.proof = Some(rx),
                            Err(e) => p.last = e.to_string(),
                        }
                    }
                }
                if p.proof.is_some() {
                    ui.ctx().request_repaint_after(Duration::from_millis(24));
                }
                if let Some((_, _, t)) = &p
                    .preview
                    .as_ref()
                    .filter(|(opt, index, _)| opt == o && (p.playing || *index == i))
                {
                    let area = rect.shrink(12.);
                    let target = t.size_vec2()
                        * (area.width() / t.size_vec2().x).min(area.height() / t.size_vec2().y);
                    let r = Rect::from_center_size(area.center(), target);
                    if o.alpha && o.kind.alpha() {
                        let paint = ui.painter().with_clip_rect(r);
                        for y in 0..(r.height() / 12.).ceil() as usize {
                            for x in 0..(r.width() / 12.).ceil() as usize {
                                paint.rect_filled(
                                    Rect::from_min_size(
                                        r.min + vec2(12. * x as f32, 12. * y as f32),
                                        Vec2::splat(12.),
                                    ),
                                    0.,
                                    Color32::from_gray(if (x + y) % 2 == 0 { 153 } else { 183 }),
                                );
                            }
                        }
                    }
                    ui.painter().image(t.id(), r, UV, Color32::WHITE);
                }
                p.index = i;
                ui.horizontal_wrapped(|ui| {
                    if plan.frames > 1
                        && ui
                            .button(if p.playing { "Pause" } else { "Play" })
                            .clicked()
                    {
                        p.playing = !p.playing;
                        p.start = None;
                    }
                    ui.label(format!("{} × {} px", plan.w, plan.h));
                    if o.kind.motion() {
                        ui.weak(format!(
                            "{} samples · {} fps · {:.3} s",
                            plan.frames,
                            plan.fps,
                            plan.frames as f64 / plan.fps as f64
                        ));
                    }
                });
                if plan.frames > 1 {
                    let mut j = i as f32 + 1.;
                    if precision(
                        ui,
                        c,
                        "Preview sample",
                        &mut j,
                        1.0..=plan.frames as f32,
                        "",
                        1.,
                    ) {
                        p.index = j as u32 - 1;
                        p.playing = false
                    }
                }
                ui.weak(format!(
                    "{}   ·   {:.2} × {:.2} in at {} dpi",
                    o.space.label(),
                    plan.w as f32 / o.dpi as f32,
                    plan.h as f32 / o.dpi as f32,
                    o.dpi
                ));
                ui.add_space(4.);
                ui.label("Keep the PWG for editable layers. Guides and measurements are excluded.");
            };
            let controls = |ui: &mut Ui, p: &mut Publication, o: &mut media::Options| {
                let old = o.kind;
                let rec = p.recommend.unwrap_or(Format::Png);
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("output format")
                        .width(158.)
                        .selected_text(o.kind.label())
                        .show_ui(ui, |ui| {
                            for f in media::FORMATS {
                                ui.selectable_value(&mut o.kind, f, f.label());
                            }
                        });
                    if ui
                        .selectable_label(rec == o.kind, format!("Suggested  ·  {}", rec.label()))
                        .clicked()
                    {
                        o.kind = rec;
                    }
                });
                if old.motion() != o.kind.motion() {
                    if o.kind.motion() {
                        (o.first, o.last) = p.range.take().unwrap_or((0, d.authored_count() - 1));
                    } else {
                        p.range = Some((o.first, o.last));
                        o.first = d.selected_frame();
                        o.last = o.first;
                    }
                }
                if matches!(o.kind, Format::Gif | Format::Mp4) {
                    o.space = prowiggly_engine::WorkingSpace::LinearSrgb;
                } else {
                    ui.horizontal(|ui| {
                        ui.label("Embed profile");
                        color::space_picker(ui, "export space", &mut o.space);
                    });
                    if o.space != d.working_space {
                        color::intent_picker(ui, &mut o.intent);
                    }
                }
                if old != o.kind {
                    p.dest = Path::new(&p.dest)
                        .with_extension(o.kind.ext())
                        .to_string_lossy()
                        .into_owned();
                    p.index = 0;
                    p.playing = false;
                }
                ui.colored_label(c.accent,match o.kind{
 Format::Gif=>"256 colors · binary alpha · rounded delays. APNG and animated WebP preserve full color.",
 Format::Mp4=>"H.264 video · opaque, lossy 4:2:0 · Windows Media Foundation.",
 Format::Jpeg=>"One still · opaque, lossy RGB.",
 Format::Apng=>"Lossless animation with continuous alpha.",
 Format::Animated=>"Lossless animation · millisecond timing.",
 Format::Sequence=>"Timed PNG frames in a new folder.",
 _=>"One still · motion is frozen at the chosen sample."});
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label("Width");
                    ui.add(
                        egui::DragValue::new(&mut o.width)
                            .range(1..=8192)
                            .suffix(" px"),
                    );
                    if ui.small_button("1×").clicked() {
                        o.width = d.width
                    }
                    if matches!(
                        o.kind,
                        Format::Png | Format::Apng | Format::Jpeg | Format::Sequence | Format::Tiff
                    ) {
                        ui.label("DPI");
                        ui.add(egui::DragValue::new(&mut o.dpi).range(1..=65535));
                    }
                });
                if !matches!(o.kind, Format::Webp | Format::Animated | Format::Tiff) {
                    let mut q = o.quality as f32;
                    precision(
                        ui,
                        c,
                        if matches!(o.kind, Format::Png | Format::Apng | Format::Sequence) {
                            "Compression effort"
                        } else {
                            "Quality"
                        },
                        &mut q,
                        1.0..=100.0,
                        "%",
                        1.,
                    );
                    o.quality = q as u8;
                }
                if o.kind.alpha() {
                    toggle(ui, c, &mut o.alpha, "Keep transparency");
                }
                if !o.kind.alpha() || !o.alpha {
                    ui.horizontal(|ui| {
                        ui.label("Matte color");
                        ui.color_edit_button_srgb(&mut o.bg);
                    });
                }
                toggle(ui, c, &mut o.wiggle, "Include wiggle");
                if o.kind.motion() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Frame rate");
                        egui::ComboBox::from_id_salt("export_fps")
                            .width(100.)
                            .selected_text(if o.fps == 0 {
                                "Source".into()
                            } else {
                                format!("{} fps", o.fps)
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut o.fps, 0, "Source");
                                for f in [4, 6, 8, 12, 16, 24, 30, 48, 60, 96, 120] {
                                    ui.selectable_value(&mut o.fps, f, format!("{f} fps"));
                                }
                            });
                        if d.authored_count() > 1 {
                            ui.label("Range");
                            ui.add(
                                egui::DragValue::new(&mut o.first)
                                    .range(0..=o.last)
                                    .custom_formatter(|v, _| format!("{}", v as usize + 1))
                                    .custom_parser(|s| Some(s.parse::<f64>().ok()? - 1.)),
                            );
                            ui.label("–");
                            ui.add(
                                egui::DragValue::new(&mut o.last)
                                    .range(o.first..=d.authored_count() - 1)
                                    .custom_formatter(|v, _| format!("{}", v as usize + 1))
                                    .custom_parser(|s| Some(s.parse::<f64>().ok()? - 1.)),
                            );
                        }
                    });
                    if o.first == o.last && media::moving(d, o.first, o.last, o.wiggle) {
                        ui.horizontal(|ui| {
                            ui.label("Motion cycles");
                            ui.add(egui::DragValue::new(&mut o.cycles).range(1..=60));
                            ui.weak(format!(
                                "{:.2} seconds",
                                d.frames as f32 * o.cycles as f32 / d.fps as f32
                            ));
                        });
                    }
                    if matches!(o.kind, Format::Gif | Format::Apng | Format::Animated) {
                        toggle(ui, c, &mut o.looping, "Loop continuously");
                    }
                } else {
                    ui.horizontal_wrapped(|ui| {
                        let mut frame = o.first + 1;
                        ui.label("Drawing");
                        ui.add(egui::DragValue::new(&mut frame).range(1..=d.authored_count()));
                        o.first = frame - 1;
                        o.last = o.first;
                        let mut pose = o.pose + 1;
                        ui.label("Motion sample");
                        ui.add(egui::DragValue::new(&mut pose).range(1..=d.frames));
                        o.pose = pose - 1;
                    });
                }
            };
            if wide {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(w * 0.49, 1.),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| preview(ui, p, &o),
                    );
                    ui.add_space(10.);
                    ui.allocate_ui_with_layout(
                        vec2(w * 0.47, 1.),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| controls(ui, p, &mut o),
                    );
                });
            } else {
                preview(ui, p, &o);
                controls(ui, p, &mut o);
            }
            ui.separator();
            if let Some(job) = &p.job {
                let n = job.state.current.load(Ordering::Relaxed);
                ui.horizontal(|ui| {
                    ui.label(format!("Rendering {n} / {}", job.total));
                    if ui.button("Cancel export").clicked() {
                        job.state.cancel.store(true, Ordering::Relaxed)
                    }
                });
            } else {
                let plan = o.plan(d);
                if let Err(e) = &plan {
                    ui.colored_label(c.accent, e);
                }
                ui.horizontal_wrapped(|ui| {
                    let supports_gallery = !cfg!(target_os = "ios")
                        || matches!(
                            o.kind,
                            Format::Png | Format::Jpeg | Format::Gif | Format::Mp4
                        );
                    let pictures = supports_gallery
                        && ui
                            .add_enabled(
                                plan.is_ok(),
                                Button::new(GALLERY_ACTION).min_size(vec2(128., 36.)),
                            )
                            .on_hover_text(GALLERY_ACTION)
                            .clicked();
                    #[cfg(not(target_os = "ios"))]
                    field(
                        ui,
                        &mut p.dest,
                        "New local destination",
                        (w - 394.).max(120.),
                        false,
                    );
                    #[cfg(not(target_os = "ios"))]
                    if ui.button("Browse…").clicked() {
                        let name = Path::new(&p.dest)
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy();
                        match desktop::choose(
                            Picker::Output(o.kind.ext()),
                            &self.desk.locations.output,
                            &name,
                        ) {
                            Ok(Some(file)) => {
                                self.desk.locations.output =
                                    file.parent().unwrap_or(Path::new("")).into();
                                self.desk.locations.store(&self.desk.root);
                                p.dest = file.display().to_string();
                            }
                            Ok(None) => (),
                            Err(e) => p.last = e,
                        }
                    }
                    if pictures
                        || ui
                            .add_enabled(
                                plan.is_ok(),
                                Button::new(
                                    egui::RichText::new(if cfg!(target_os = "ios") {
                                        "Save to Files".to_string()
                                    } else {
                                        format!("Export {}", o.kind.label())
                                    })
                                    .font(semi(14.))
                                    .color(c.bar),
                                )
                                .fill(c.accent)
                                .min_size(vec2(125., 36.)),
                            )
                            .clicked()
                    {
                        let target = if pictures {
                            ExportTarget::gallery(&title, o.kind.ext())
                        } else {
                            #[cfg(target_os = "ios")]
                            let path = crate::ipad::destination(&self.path, o.kind.ext());
                            #[cfg(not(target_os = "ios"))]
                            let path = PathBuf::from(&p.dest);
                            Ok(ExportTarget::File(path))
                        };
                        if let Err(e) =
                            target.and_then(|file| p.start(d, o.clone(), file, ui.ctx()))
                        {
                            p.last = e;
                        }
                    }
                });
            }
            if !p.last.is_empty() {
                ui.colored_label(c.accent, &p.last);
            }
        };
        egui::ScrollArea::vertical()
            .id_salt("delivery")
            .max_height(available)
            .auto_shrink([false, false])
            .show(ui, content);
        p.opt = Some(o);
    }
}
