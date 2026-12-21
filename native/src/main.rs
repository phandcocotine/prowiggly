#![cfg_attr(
    all(windows, not(debug_assertions), not(test)),
    windows_subsystem = "windows"
)]
mod desktop;
#[cfg(target_os = "ios")]
mod ipad;
#[cfg(target_os = "ios")]
mod ipad_host;
macro_rules! eprintln {
    ($($arg:tt)*) => {{
        std::eprintln!($($arg)*);
        crate::desktop::log(&format!($($arg)*));
    }}
}
mod annotations;
mod background;
mod color;
mod files;
#[cfg_attr(target_os = "ios", path = "ipad_text.rs")]
mod lettering;
mod media;
mod present;
#[cfg(test)]
mod regression;
mod svg;
mod timelapse;
mod view;
mod workspace;
use background::{Action, Background};

use eframe::egui::{self, Color32, Event, Pos2, Rect, Sense, Vec2};
use prowiggly_engine::{
    AUTHORED_RATES, Brush, BrushPlayback, BrushVariation, Document, FrameSample, LayerKind, Sample,
};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

type Renderer = prowiggly_gpu::Gpu;
struct App {
    fingers: workspace::Fingers,
    color: color::View,
    ws: workspace::Workspace,
    kit: workspace::Kit,
    notes: annotations::Overlay,
    doc: Document,
    layer: u64,
    target: Option<u64>,
    ink: Brush,
    animated_brush: bool,
    variation: BrushVariation,
    edited_variation: BrushVariation,
    erase: bool,
    eraser_size: [f32; 2],
    brush_before_erase: Option<(Brush, bool)>,
    boil: f32,
    lapse: timelapse::Recorder,
    desk: workspace::Desk,
    saved: Option<(String, u64, annotations::Sheet)>,
    saving: std::collections::BTreeMap<u64, (String, u64, annotations::Sheet)>,
    amount: f32,
    rest: bool,
    play: bool,
    clock: Instant,
    play_from: usize,
    motion_clock: Instant,
    live_wiggle: bool,
    export_wiggle: bool,
    onion: bool,
    shown_frame: usize,
    thumbnail_job: Option<std::sync::mpsc::Receiver<(u64, usize, egui::ColorImage)>>,
    thumb_revision: u64,
    thumbnails: Vec<Option<egui::TextureHandle>>,
    ghost: Option<(usize, egui::TextureHandle)>,
    frame: u32,
    pointer: Vec<Sample>,
    ink_length: f32,
    ink_chunk: Option<u64>,
    stroke_start: Instant,
    seed: u32,
    texture: Option<egui::TextureHandle>,
    dirty: bool,
    pan: Vec2,
    zoom: f32,
    gpu: Option<Renderer>,
    presenter: Option<(present::Presenter, wgpu::Device)>,
    canvas_bind: Option<wgpu::BindGroup>,
    io: Background,
    metrics: Option<std::io::BufWriter<std::fs::File>>,
    input_time: Option<Instant>,
    commit_ms: Option<f64>,
    last_canvas_frame: Option<Instant>,
    pending_paint: Option<PendingPaint>,

    backend: String,
    status: String,
    path: String,
}
struct PendingPaint {
    result: std::sync::mpsc::Receiver<(Result<Document, String>, f64)>,
    layer: u64,
    marks: Vec<prowiggly_engine::Dab>,
}
impl App {
    fn new(
        path: String,
        backend: String,
        state: Option<&eframe::egui_wgpu::RenderState>,
        fallback: Option<String>,
        metrics: Option<std::io::BufWriter<std::fs::File>>,
    ) -> Self {
        let (gpu, presenter, status) = match state {
            Some(state) => match Renderer::from_device(
                &state.adapter,
                state.device.clone(),
                state.queue.clone(),
            ) {
                Ok(gpu) => {
                    eprintln!(
                        "Canvas adapter {:?}, window format {:?}",
                        gpu.info, state.target_format
                    );
                    (
                        Some(gpu),
                        Some((present::Presenter::new(state), state.device.clone())),
                        format!("{backend} direct hardware viewport"),
                    )
                }
                Err(e) => (None, None, format!("CPU reference: {e}")),
            },
            None => (
                None,
                None,
                fallback.unwrap_or_else(|| "CPU reference selected".into()),
            ),
        };
        Self {
            color: Default::default(),
            ws: Default::default(),
            kit: Default::default(),
            notes: Default::default(),
            doc: {
                let mut d = Document::new(768, 512);
                {
                    d.layers.truncate(1);
                    d.layers[0].name = "Layer 1".into();
                }
                d
            },
            layer: 1,
            target: None,
            ink: Brush::default(),
            animated_brush: false,
            variation: BrushVariation::default(),
            edited_variation: BrushVariation::default(),
            erase: false,
            eraser_size: [14., 1.],
            brush_before_erase: None,
            boil: 0.,
            lapse: Default::default(),
            desk: Default::default(),
            saved: None,
            saving: Default::default(),
            amount: 5.,
            rest: false,
            play: false,
            clock: Instant::now(),
            play_from: 0,
            motion_clock: Instant::now(),
            live_wiggle: true,
            export_wiggle: true,
            onion: false,
            shown_frame: 0,
            thumbnail_job: None,
            thumb_revision: u64::MAX,
            thumbnails: Vec::new(),
            ghost: None,
            frame: 0,
            fingers: Default::default(),
            pointer: vec![],
            ink_length: 0.,
            ink_chunk: None,
            stroke_start: Instant::now(),
            seed: 41,
            texture: None,
            dirty: true,
            pan: Vec2::ZERO,
            zoom: 1.,
            gpu,
            presenter,
            canvas_bind: None,
            io: Background::new(),
            metrics,
            input_time: None,
            commit_ms: None,
            last_canvas_frame: None,
            pending_paint: None,
            backend,
            status,
            path,
        }
    }
    fn drawing_layer(&self) -> Option<&prowiggly_engine::Layer> {
        self.doc.editing_layers().find(|l| l.id == self.layer)
    }
    fn selected_stroke(&self) -> Option<&prowiggly_engine::Stroke> {
        let id = self.target?;
        self.drawing_layer()?
            .strokes
            .iter()
            .find(|s| s.id == id)
            .map(AsRef::as_ref)
    }
    fn select_stroke(&mut self, target: Option<u64>) {
        self.target = target;
        if let Some(stroke) = self.selected_stroke() {
            let (amount, variation) = (stroke.amount, stroke.variation);
            if let Some(variation) = variation {
                self.edited_variation = variation;
            } else {
                self.amount = amount;
            }
        } else {
            self.amount = self.drawing_layer().map_or(0., |l| l.amount);
        }
    }
    fn apply(&mut self, result: Result<(), String>, ok: &str) {
        self.status = result.err().unwrap_or_else(|| ok.into());
        self.dirty = true;
    }
    fn select(&mut self, id: u64) {
        if self.layer != id {
            if self.kit.editing() {
                self.finish_pending();
            }
            self.kit.clear_vector_selection();
            self.doc.mask_target = None
        }
        self.layer = if self.doc.editing_layers().any(|l| l.id == id) {
            id
        } else {
            self.doc.layers[0].id
        };
        let target = self
            .drawing_layer()
            .and_then(|l| l.strokes.iter().rev().find(|s| !s.erase).map(|s| s.id));
        if self.drawing_layer().is_some_and(|l| l.shared) {
            self.animated_brush = false;
            self.boil = 0.;
        }
        self.select_stroke(target);
    }
    fn set_animated_brush(&mut self, enabled: bool) {
        if enabled {
            self.leave_eraser();
        }
        if enabled && self.drawing_layer().is_some_and(|l| l.shared) {
            self.status = "Shared backgrounds stay static".into();
            return;
        }
        self.animated_brush = enabled;
        if enabled {
            self.boil = 0.;
        }
    }
    fn extend_ink(&mut self, sample: Sample) {
        let prior = *self.pointer.last().unwrap();
        let delta = (prior.x - sample.x).hypot(prior.y - sample.y);
        if self.animated_brush && !self.erase && self.doc.mask_target.is_none() {
            // Continue very long gestures before hitting the bounded stamp buffer.
            let limit = 30000. * self.ink.spacing / self.active_recipe().count as f32;
            if self.pointer.len() > 1
                && (self.pointer.len() >= prowiggly_engine::MAX_BRUSH_SAMPLES - 2
                    || self.ink_length + delta > limit)
            {
                let before = self.doc.content_id();
                self.finish();
                if self.doc.content_id() != before {
                    self.ink_chunk = Some(self.doc.content_id());
                }
                self.pointer.push(prior);
                self.ink_length = 0.;
            }
        }
        self.ink_length += delta;
        self.pointer.push(sample);
    }
    fn finish(&mut self) {
        let chunk = self.ink_chunk.take();
        self.finish_ink();
        if let Some(previous) = chunk {
            self.doc.join_ink_chunk(previous);
        }
    }
    fn finish_ink(&mut self) {
        if self.pointer.is_empty() {
            return;
        }
        let started = Instant::now();
        let samples = std::mem::take(&mut self.pointer);
        let layer = self.layer;
        let brush = self.ink;
        let seed = self.seed;
        let amount = if self.erase { 0. } else { self.boil };
        let erase = self.erase;
        self.seed = self.seed.wrapping_add(1);
        let recipe = self.selected_recipe();
        if self.assisted_commit(&samples, recipe.clone(), seed) {
            return;
        }
        let raster = !self.animated_brush
            && amount == 0.
            && self
                .drawing_layer()
                .is_some_and(|l| l.kind == LayerKind::Raster && l.strokes.is_empty());
        if raster {
            let marks = prowiggly_engine::stamps(&samples, brush, recipe.clone(), seed, erase);
            let pixels: f32 = marks
                .iter()
                .map(|mark| 4. * mark.radius * mark.radius)
                .sum();
            if pixels > 180_000. {
                let mut document = self.doc.clone();
                let (send, result) = std::sync::mpsc::channel();
                match std::thread::Builder::new()
                    .name("raster commit".into())
                    .spawn(move || {
                        let begun = Instant::now();
                        let commit = document
                            .paint_recipe(layer, samples, brush, recipe, seed, erase, None, 0.)
                            .map(|_| document);
                        let _ = send.send((commit, begun.elapsed().as_secs_f64() * 1000.));
                    }) {
                    Ok(_) => {
                        self.pending_paint = Some(PendingPaint {
                            result,
                            layer,
                            marks,
                        });
                        self.status.clear();
                    }
                    Err(error) => {
                        self.status = format!("Raster commit worker unavailable: {error}")
                    }
                }
                self.dirty = true;
                return;
            }
        }
        let motion = self.animated_brush && !erase && self.doc.mask_target != Some(layer);
        let result = self.doc.paint_recipe(
            layer,
            samples,
            brush,
            recipe,
            seed,
            erase,
            motion.then_some(self.variation),
            if motion { 0. } else { amount },
        );
        self.commit_ms = Some(started.elapsed().as_secs_f64() * 1000.);
        if let Ok(id) = result {
            if !raster && !erase {
                self.select_stroke(Some(id));
            }
            self.dirty = true;
        } else {
            self.apply(result.map(|_| ()), "Painted");
        }
    }
    fn poll_paint(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.pending_paint else {
            return;
        };
        match pending.result.try_recv() {
            Ok((result, ms)) => {
                self.pending_paint = None;
                self.commit_ms = Some(ms);
                match result {
                    Ok(doc) => {
                        self.doc = doc;
                        self.status.clear();
                    }
                    Err(error) => self.status = error,
                }
                self.dirty = true;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.pending_paint = None;
                self.dirty = true;
                self.status = "Raster commit worker ended without publishing".into();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(8))
            }
        }
    }
    fn edit_motion(&mut self) {
        let result = self.doc.motion(self.layer, self.target, self.amount);
        self.apply(result, "Motion updated");
    }
    fn edit_wiggle(&mut self, id: u64) {
        self.play = false;
        self.shown_frame = self.doc.selected_frame();
        let result = self
            .doc
            .edit_animated(self.layer, id, self.edited_variation);
        self.apply(result, "Stroke wiggle updated");
    }
    fn refresh_selection(&mut self) {
        if self.selected_stroke().is_some() {
            self.select_stroke(self.target);
        } else {
            self.select(self.layer);
        }
    }
    fn submit(&mut self, action: Action) {
        self.status = match self.io.submit_recorded(
            action,
            &self.doc,
            Path::new(&self.path),
            &self.notes.data,
            (action == Action::Save)
                .then(|| self.lapse.checkpoint(&self.doc, self.ws.prefs.record_lapse)),
        ) {
            Ok(id) => {
                if action == Action::Save {
                    self.saving.insert(
                        id,
                        (
                            self.path.clone(),
                            self.doc.content_id(),
                            self.notes.data.clone(),
                        ),
                    );
                }
                format!("Queued operation {id}")
            }
            Err(error) => error,
        };
    }

    fn try_open(&mut self) -> bool {
        if self.io.pending() != 0 {
            self.status = "Wait for queued operations before reopening".into();
            return false;
        }
        match files::open_recorded(Path::new(&self.path)) {
            Ok((doc, sheet, recovered, reel)) => {
                #[cfg(target_os = "ios")]
                desktop::log(&format!(
                    "Reopened artwork · {} recording frames",
                    reel.len()
                ));
                self.lapse = timelapse::Recorder::open(&doc, reel);
                self.kit.assist = sheet.guides.clone().unwrap_or_default();
                self.notes = annotations::Overlay::from_sheet(sheet);
                self.ws.quad = None;
                self.canvas_bind = None;
                self.ghost = None;
                self.thumbnails.clear();
                self.thumbnail_job = None;
                self.ws.layer_rev = None;
                self.doc = doc;
                self.desk.unsaved = recovered;
                self.saved = (!recovered).then(|| {
                    (
                        self.path.clone(),
                        self.doc.content_id(),
                        self.notes.data.clone(),
                    )
                });
                let paint = self
                    .doc
                    .editing_layers()
                    .find(|l| !l.shared && l.visible)
                    .map(|l| l.id)
                    .unwrap_or(self.doc.layers[0].id);
                self.select(paint);
                self.frame = 0;
                self.play = false;
                self.shown_frame = 0;
                self.clock = Instant::now();
                self.motion_clock = self.clock;
                self.thumb_revision = u64::MAX;
                self.status = if recovered {
                    "Recovered previous verified checkpoint"
                } else {
                    "Checkpoint reopened"
                }
                .into();
                self.dirty = true;
            }
            Err(e) => {
                self.status = e;
                return false;
            }
        }
        true
    }
    fn export(&mut self, sequence: bool) {
        self.submit(if sequence {
            Action::Sequence {
                wiggle: self.export_wiggle,
            }
        } else {
            Action::Png {
                sample: FrameSample {
                    authored: self.shown_frame,
                    motion: self.frame,
                    wiggle: self.export_wiggle,
                    rest: false,
                },
            }
        });
    }
    fn choose_frame(&mut self, index: usize) {
        self.finish_pending();
        self.play = false;
        self.doc.select_frame(index);
        self.shown_frame = self.doc.selected_frame();
        self.refresh_selection();
        self.dirty = true;
    }
    fn toggle_play(&mut self) {
        if self.play {
            self.choose_frame(self.shown_frame);
        } else {
            self.play = true;
            self.play_from = self.doc.selected_frame();
            self.clock = Instant::now();
        }
    }
    fn timing(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            let mut fps = self.doc.fps;
            egui::ComboBox::from_id_salt("fps")
                .selected_text(format!("Motion {fps} Hz"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut fps, 12, "12 Hz");
                    ui.selectable_value(&mut fps, 24, "24 Hz");
                });
            let timing = self.doc.timing();
            let mut duration = self.doc.duration_ms();
            let mut repeats = timing.repeats;
            let mut poses = timing.poses;
            ui.add(
                egui::DragValue::new(&mut duration)
                    .speed(250)
                    .range(250..=10000)
                    .suffix(" ms loop"),
            );
            ui.add(
                egui::DragValue::new(&mut repeats)
                    .range(1..=64)
                    .suffix(" repeats"),
            );
            ui.add(
                egui::DragValue::new(&mut poses)
                    .range(2..=16)
                    .suffix(" poses"),
            );
            if (fps, duration, repeats, poses)
                != (
                    self.doc.fps,
                    self.doc.duration_ms(),
                    timing.repeats,
                    timing.poses,
                )
            {
                match self.doc.set_timing(fps, duration, repeats, poses) {
                    Ok(()) => {
                        self.frame = 0;
                        self.motion_clock = Instant::now();
                        self.dirty = true;
                        self.status = "Timing updated".into();
                    }
                    Err(error) => self.status = error,
                }
            }
        });
    }
    fn wiggle_controls(ui: &mut egui::Ui, variation: &mut BrushVariation, frames: u32) {
        ui.add(egui::Slider::new(&mut variation.position, 0. ..=16.).text("Wiggle px"));
        let max = (frames / 3).clamp(1, 64);
        ui.add(egui::Slider::new(&mut variation.cycles, 1..=max).text("Cycles / loop"));
        ui.add(egui::Slider::new(&mut variation.phase_degrees, 0..=359).text("Phase °"));
        egui::ComboBox::from_id_salt("playback")
            .selected_text(match variation.playback {
                BrushPlayback::Sequential => "Sequential",
                BrushPlayback::Randomized => "Seeded random",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut variation.playback,
                    BrushPlayback::Sequential,
                    "Sequential",
                );
                ui.selectable_value(
                    &mut variation.playback,
                    BrushPlayback::Randomized,
                    "Seeded random",
                );
            });
    }
    fn layers(&mut self, ui: &mut egui::Ui) {
        self.layer_rows(ui);
        if self.drawing_layer().is_some_and(|l| l.style.locked) {
            ui.weak("Layer locked");
            return;
        }
        if self.drawing_layer().is_some_and(|l| l.shared) {
            ui.weak("Static across all frames");
            return;
        }
        ui.separator();
        egui::CollapsingHeader::new("Motion & stroke edits")
            .id_salt(self.layer)
            .show(ui, |ui| {
                let bounce = self
                    .drawing_layer()
                    .is_some_and(|l| l.kind == LayerKind::Raster);
                let ids: Vec<_> = self
                    .drawing_layer()
                    .into_iter()
                    .flat_map(|l| {
                        l.strokes.iter().filter(|s| !s.erase).map(|s| {
                            (
                                s.id,
                                format!(
                                    "{} · {}",
                                    if s.variation.is_some() {
                                        "Wiggle"
                                    } else if s.amount > 0. {
                                        "Line Boil"
                                    } else {
                                        "Paint"
                                    },
                                    s.id
                                ),
                            )
                        })
                    })
                    .collect();
                if !ids.is_empty() {
                    let mut selected = self.target;
                    egui::ComboBox::from_id_salt("stroke")
                        .selected_text(
                            ids.iter()
                                .find(|(id, _)| Some(*id) == self.target)
                                .map_or("Layer", |(_, label)| label.as_str()),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut selected, None, "Layer");
                            for (id, label) in ids {
                                ui.selectable_value(&mut selected, Some(id), label);
                            }
                        });
                    if selected != self.target {
                        self.select_stroke(selected);
                    }
                    if let Some(id) = self.target
                        && ui.button("Delete selected stroke").clicked()
                    {
                        let result = self.doc.delete(self.layer, id);
                        self.apply(result, "Stroke deleted");
                        self.select_stroke(None);
                    }
                }
                if let Some((id, current)) = self
                    .selected_stroke()
                    .and_then(|stroke| stroke.variation.map(|settings| (stroke.id, settings)))
                {
                    ui.push_id("selected_wiggle", |ui| {
                        Self::wiggle_controls(ui, &mut self.edited_variation, self.doc.frames);
                    });
                    if current != self.edited_variation {
                        self.edit_wiggle(id);
                    }
                } else if bounce || self.target.is_some() {
                    let label = if self.target.is_some() {
                        "Line Boil px"
                    } else {
                        "Layer Bounce px"
                    };
                    ui.add(egui::Slider::new(&mut self.amount, 0. ..=24.).text(label));
                    if ui
                        .add_enabled(
                            bounce || self.target.is_some(),
                            egui::Button::new("Apply motion"),
                        )
                        .clicked()
                    {
                        self.edit_motion();
                    }
                }
            });
    }
    fn reset_gpu(&mut self) {
        if let Some(gpu) = &mut self.gpu {
            gpu.clear_resources();
        }
        self.canvas_bind = None;
        self.dirty = true;
        self.status = "GPU cache rebuilt from committed artwork".into();
    }
    fn timeline_action(&mut self, action: impl FnOnce(&mut Document) -> Result<(), String>) {
        self.play = false;
        let result = action(&mut self.doc);
        self.shown_frame = self.doc.selected_frame();
        self.refresh_selection();
        self.apply(result, "Timeline updated");
    }
    fn frame_texture(
        &self,
        ctx: &egui::Context,
        frame: usize,
        shared: bool,
        size: u32,
    ) -> egui::TextureHandle {
        ctx.load_texture(
            "Authored frame",
            Self::frame_image(&self.doc, frame, shared, size),
            egui::TextureOptions::LINEAR,
        )
    }
    fn frame_image(doc: &Document, frame: usize, shared: bool, size: u32) -> egui::ColorImage {
        let pixels = doc.render_thumbnail(frame, shared);
        let scale = size as f32 / doc.width.max(doc.height) as f32;
        let w = (doc.width as f32 * scale).round().max(1.) as u32;
        let h = (doc.height as f32 * scale).round().max(1.) as u32;
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let at = ((y * doc.height / h * doc.width + x * doc.width / w) * 4) as usize;
                rgba.extend_from_slice(&pixels[at..at + 4]);
            }
        }
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba)
    }
    fn timeline(&mut self, ui: &mut egui::Ui) {
        let selected = self.doc.selected_frame();
        let count = self.doc.authored_count();
        if self.thumb_revision != self.doc.revision_number() {
            self.thumb_revision = self.doc.revision_number();
            self.thumbnails = vec![None; count];
            self.ghost = None;
        }
        if let Some(rx) = self.thumbnail_job.take() {
            match rx.try_recv() {
                Ok((rev, index, image)) if rev == self.thumb_revision && index < count => {
                    self.thumbnails[index] = Some(ui.ctx().load_texture(
                        "Authored frame",
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => self.thumbnail_job = Some(rx),
                _ => {}
            }
        }
        if self.pointer.is_empty()
            && self.thumbnail_job.is_none()
            && let Some(index) = self.thumbnails.iter().position(Option::is_none)
        {
            let doc = self.doc.snapshot();
            let rev = self.thumb_revision;
            let (tx, rx) = std::sync::mpsc::channel();
            if std::thread::Builder::new()
                .name("Frame preview".into())
                .spawn(move || {
                    let _ = tx.send((rev, index, Self::frame_image(&doc, index, true, 96)));
                })
                .is_ok()
            {
                self.thumbnail_job = Some(rx)
            }
        }
        if self.thumbnail_job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
        self.frame_strip(ui, selected, count);
    }
    fn sample_color(&mut self, view: view::View, pos: Pos2) {
        if !view.contains(pos) {
            return;
        }
        let [x, y] = view.point(pos);
        let pixels = self.doc.render_sample(
            FrameSample {
                authored: self.shown_frame,
                motion: self.frame,
                wiggle: self.live_wiggle,
                rest: self.rest,
            },
            None,
        );
        let offset = (x as usize + y as usize * self.doc.width as usize) * 4;
        if pixels[offset + 3] > 0 {
            self.ink.color = [0, 1, 2].map(|k| pixels[offset + k] as f32 / 255.);
        } else {
            self.status = "Transparent pixel".into();
        }
    }
    fn canvas(&mut self, ui: &mut egui::Ui) {
        let start = Instant::now();
        let (rect, response) = ui.allocate_exact_size(
            ui.available_size().max(Vec2::splat(1.)),
            Sense::click_and_drag(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0., self.ws.colors.surround);
        let blocked = self.ws.blocked || egui::Popup::is_any_open(ui.ctx());
        let fingers = self.touch_canvas(ui, rect, blocked);
        let space = fingers || self.navigation(ui, rect, &response, blocked);
        let size = Vec2::new(self.doc.width as f32, self.doc.height as f32);
        let fit = (rect.width() / size.x).min(rect.height() / size.y) * 0.955;
        let factor = ui.ctx().zoom_factor();
        if let Some((prev, prior)) = self.ws.ctrl.base.replace((factor, fit))
            && factor != prev
        {
            self.zoom = (self.zoom * prior * prev / fit / factor).clamp(0.25, 5.);
            self.pan *= prev / factor;
        }
        let scale = fit * self.zoom;
        let view = view::View {
            rect,
            size,
            origin: rect.center() + self.pan,
            scale,
            degrees: self.ws.rot,
            flip: self.ws.flip,
        };
        let erase = self.erase;
        let input = self.brush_input(ui);
        let map = |pos: Pos2, t: u32| {
            let [x, y] = view.point(pos);
            Sample {
                x,
                y,
                pressure: input.pressure(pos, if erase { 1. } else { 0.85 }),
                time: t,
            }
        };
        let consumes = fingers || self.tool_events(ui, view, blocked || space, &input);
        let events = ui.input(|i| i.events.clone());
        for event in events {
            if consumes {
                continue;
            }
            if self.notes.active {
                self.notes.event(
                    view,
                    &event,
                    blocked || space,
                    ui.input(|i| i.modifiers.shift),
                );
                continue;
            }
            match event {
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } if self.pending_paint.is_none() && !blocked && !space && view.contains(pos) => {
                    if self.ws.pick || self.ws.ctrl.pick {
                        self.sample_color(view, pos);
                        self.ws.pick = false;
                        continue;
                    }
                    if self.drawing_layer().is_some_and(|l| {
                        l.style.locked
                            || self.erase && l.style.alpha && self.doc.mask_target != Some(l.id)
                    }) {
                        self.status = "Unlock the layer or its alpha first".into();
                        continue;
                    }
                    if !self.drawing_layer().is_some_and(|l| l.visible) {
                        self.status = "Show this layer before painting".into();
                        continue;
                    }
                    if self.play {
                        self.choose_frame(self.shown_frame);
                    }
                    self.input_time.get_or_insert_with(Instant::now);
                    self.stroke_start = Instant::now();
                    self.ink_length = 0.;
                    self.ink_chunk = None;
                    self.pointer = vec![self.guide_sample(map(pos, 0))];
                    self.arm_hold();
                    self.dirty = true;
                }
                Event::PointerMoved(pos)
                    if !self.pointer.is_empty()
                        && self.pointer.len() < prowiggly_engine::MAX_BRUSH_SAMPLES - 1 =>
                {
                    self.input_time.get_or_insert_with(Instant::now);
                    let sample =
                        self.guide_sample(map(pos, self.stroke_start.elapsed().as_millis() as u32));
                    self.arm_hold();
                    self.extend_ink(sample);
                    self.dirty = true;
                }
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } if !self.pointer.is_empty() => {
                    self.input_time.get_or_insert_with(Instant::now);
                    self.extend_ink(
                        self.guide_sample(map(pos, self.stroke_start.elapsed().as_millis() as u32)),
                    );
                    self.finish();
                }
                Event::PointerGone if !self.pointer.is_empty() => self.finish(),
                _ => {}
            }
        }
        self.check_hold(ui.ctx());
        if self.pending_paint.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(8));
        }
        if self.dirty {
            let sample = FrameSample {
                authored: self.shown_frame,
                motion: self.frame,
                wiggle: self.live_wiggle,
                rest: self.rest,
            };
            let recipe = self.selected_recipe();
            let mut marks = self.doc.recipe_preview(
                &self.pointer,
                self.ink,
                recipe.clone(),
                self.seed,
                self.erase,
                (self.animated_brush && self.doc.mask_target != Some(self.layer))
                    .then_some(self.variation),
                sample,
            );
            self.append_symmetry(&mut marks, recipe, sample);
            let display = self.kit.display().unwrap_or(&self.doc);
            let live = self
                .pending_paint
                .as_ref()
                .map(|p| (p.layer, p.marks.as_slice()))
                .or_else(|| (!marks.is_empty()).then_some((self.layer, marks.as_slice())));
            if let (Some(gpu), Some((presenter, device))) = (&mut self.gpu, &mut self.presenter) {
                match gpu.render_sample(display, sample, live) {
                    Ok(view) => self.canvas_bind = Some(presenter.bind(device, &view, &self.color)),
                    Err(error) => self.status = format!("Canvas render failed: {error}"),
                }
            } else {
                let rgba = self
                    .color
                    .cpu(display.render_sample(sample, live), display.working_space);
                let color = egui::ColorImage::from_rgba_unmultiplied(
                    [self.doc.width as usize, self.doc.height as usize],
                    &rgba,
                );
                if let Some(tex) = &mut self.texture {
                    tex.set(color, egui::TextureOptions::LINEAR);
                } else {
                    self.texture = Some(ui.ctx().load_texture(
                        "CPU artwork",
                        color,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
            let elapsed = start.elapsed().as_secs_f64() * 1000.;
            let event = self
                .input_time
                .take()
                .map(|t| t.elapsed().as_secs_f64() * 1000.);
            let commit = self.commit_ms.take();
            let interval = self
                .last_canvas_frame
                .replace(start)
                .map(|previous| (start - previous).as_secs_f64() * 1000.0);
            if let Some(log) = &mut self.metrics {
                use std::io::Write;
                let stats = self.gpu.as_ref().map(|g| g.last_stats).unwrap_or_default();
                let val = |x: Option<f64>| x.map(|v| format!("{v:.4}")).unwrap_or_default();
                let _ = writeln!(
                    log,
                    "{elapsed:.4},{},{},{:.4},{},{},{},{},{},{}",
                    val(event),
                    val(commit),
                    stats.cpu_submit_ms,
                    stats.uploaded_tile_bytes,
                    stats.uploaded_vertex_bytes,
                    stats.readback_bytes,
                    stats.gpu_bytes_estimate,
                    val(interval),
                    self.io.pending()
                );
            }
            self.dirty = false;
        }
        if let (Some((presenter, device)), Some(bind)) = (&self.presenter, &self.canvas_bind) {
            if self.ws.quad.as_ref().is_none_or(|(v, _)| *v != view) {
                self.ws.quad = Some((view, present::quad(device, rect, view.corners())))
            }
            presenter.paint(&painter, rect, bind, &self.ws.quad.as_ref().unwrap().1);
        } else if let Some(tex) = &self.texture {
            painter.add(egui::Shape::convex_polygon(
                view.corners().to_vec(),
                Color32::from_rgb(239, 236, 227),
                egui::Stroke::NONE,
            ));
            view.image(&painter, tex.id(), Color32::WHITE);
        }
        if self.thumb_revision != self.doc.revision_number() {
            self.ghost = None;
            self.thumb_revision = self.doc.revision_number();
            self.thumbnails = vec![None; self.doc.authored_count()];
        }
        if self.onion
            && !self.play
            && let Some(previous) = self.shown_frame.checked_sub(1)
        {
            if self
                .ghost
                .as_ref()
                .is_none_or(|(index, _)| *index != previous)
            {
                self.ghost = Some((previous, self.frame_texture(ui.ctx(), previous, false, 384)));
            }
            let (_, texture) = self.ghost.as_ref().unwrap();
            view.image(
                &painter,
                texture.id(),
                Color32::from_rgba_unmultiplied(116, 195, 255, 76),
            );
        }
        let cursor = ui.ctx().pointer_hover_pos().filter(|p| {
            self.kit.show_brush()
                && view.contains(*p)
                && !blocked
                && !space
                && !self.notes.active
                && !self.ws.pick
                && !self.ws.ctrl.pick
                && self.ws.prefs.opt.footprint
        });
        if self.ws.footprint || cursor.is_some() {
            let p = if self.ws.footprint {
                view.origin
            } else {
                cursor.unwrap()
            };
            let r = self.ink.radius * scale;
            painter.circle_stroke(p, r, egui::Stroke::new(3., Color32::BLACK));
            painter.circle_stroke(p, r, egui::Stroke::new(1.5, Color32::WHITE));
        }
        self.brush_adjustment_hud(ui, &painter, view);
        self.paint_overlays(ui.ctx(), &painter, view);
        self.notes.paint(&painter, view);
    }
}
impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        #[cfg(target_os = "ios")]
        ipad_host::safe_area(ctx, input, true);
        self.keys_input(ctx, input);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.paint_workspace(ui)
    }
}
impl App {
    fn paint_workspace(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.poll_paint(&ctx);
        for complete in self.io.poll() {
            if self.metrics.is_some() {
                eprintln!(
                    "I/O {:?} revision {} completed in {:.2} ms: {:?}",
                    complete.action,
                    complete.id,
                    complete.elapsed.as_secs_f64() * 1000.0,
                    complete.result
                );
            }
            self.completed(complete.id, complete.result);
        }
        #[cfg(target_os = "ios")]
        self.ipad_tick(&ctx);
        self.desktop_tick(&ctx);
        if self.io.pending() > 0 {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        let authored = if self.play {
            self.playback_frame()
        } else {
            self.doc.selected_frame()
        };
        if authored != self.shown_frame {
            self.shown_frame = authored;
            self.dirty = true;
        }
        let active_motion = !self.rest
            && (self
                .doc
                .authored_layers(authored)
                .filter(|layer| layer.visible)
                .any(|layer| {
                    layer.moving(self.live_wiggle)
                        || layer.amount != 0.
                        || layer.strokes.iter().any(|stroke| {
                            stroke.variation.map_or(stroke.amount != 0., |settings| {
                                self.live_wiggle && settings.position != 0.
                            })
                        })
                })
                || (self.animated_brush && self.live_wiggle && !self.pointer.is_empty()));
        {
            let motion = (self.motion_clock.elapsed().as_secs_f64() * self.doc.fps as f64) as u64
                % u64::from(self.doc.frames);
            if self.frame != motion as u32 {
                self.frame = motion as u32;
                self.dirty |= active_motion;
            }
        }
        if self.play || active_motion {
            ctx.request_repaint_after(Duration::from_millis(12));
        }
        self.workspace(ui);
        self.record_edits(&ctx);
    }
}
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn pw_start() {
    main();
}
fn main() {
    desktop::startup();
    if let Err(e) = launch() {
        desktop::critical(&format!("Could not start ProWiggly.\n{e}"));
        std::process::exit(1);
    }
}
fn launch() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "ios")]
    let mut args = std::iter::empty::<String>();
    #[cfg(target_os = "ios")]
    {
        ipad_host::install_log();
        let metal = ipad_host::metal_available();
        desktop::log(&format!("Metal adapter available: {metal}"));
        if !metal
            || std::env::var_os("PROWIGGLY_CPU").is_some()
            || (cfg!(target_abi = "sim") && std::env::var_os("PROWIGGLY_METAL").is_none())
        {
            return ipad_host::run();
        }
        desktop::log("Starting iPad workspace with Metal");
    }
    #[cfg(not(target_os = "ios"))]
    let mut args = std::env::args().skip(1);
    let mut backend = if cfg!(target_os = "ios") {
        "metal"
    } else {
        "dx12"
    }
    .to_owned();
    let mut open = false;
    let mut metrics_path = None;
    #[cfg(target_os = "ios")]
    let mut location = ipad::documents().join("Untitled.pwg");
    #[cfg(not(target_os = "ios"))]
    let mut location = std::env::current_exe()?.with_file_name("artwork.pwg");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--backend" => backend = args.next().ok_or("Missing backend")?,
            "--document" => location = PathBuf::from(args.next().ok_or("Missing document path")?),
            "--open" => open = true,
            "--metrics" => {
                metrics_path = Some(PathBuf::from(args.next().ok_or("Missing metrics path")?))
            }
            "--verify" => {
                let path = PathBuf::from(args.next().ok_or("Missing checkpoint")?);
                let (doc, recovered) = files::reopen(&path)?;
                let output = args
                    .next()
                    .map(PathBuf::from)
                    .ok_or("Missing PNG output path")?;
                files::png(&output, doc.width, doc.height, &doc.render(0, false))?;
                println!(
                    "Opened {} layers, {} authored frames, {} motion samples, recovery={recovered}",
                    doc.layers.len(),
                    doc.authored_count(),
                    doc.frames
                );
                return Ok(());
            }
            arg if arg.to_lowercase().ends_with(".pwg") => {
                location = PathBuf::from(arg);
                open = true;
            }
            arg => return Err(format!("Unrecognized argument: {arg}").into()),
        }
    }
    if !matches!(backend.as_str(), "vulkan" | "dx12" | "cpu") && !cfg!(target_os = "ios") {
        return Err("Choose vulkan, dx12, or cpu".into());
    }
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(desktop::icon())
            .with_app_id("ProWiggly.Workspace")
            .with_inner_size([1350., 852.])
            .with_min_inner_size([930., 600.]),
        ..Default::default()
    };
    #[cfg(target_os = "ios")]
    {
        options.viewport = egui::ViewportBuilder::default();
        options.renderer = eframe::Renderer::Wgpu;
        options.wgpu_options.surface = eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY;
    }
    let backend_bits = match backend.as_str() {
        #[cfg(target_os = "ios")]
        "metal" => Some(wgpu::Backends::METAL),
        "dx12" => Some(wgpu::Backends::DX12),
        "vulkan" => Some(wgpu::Backends::VULKAN),
        _ => None,
    };
    #[cfg(not(target_os = "ios"))]
    let mut fallback = None;
    #[cfg(target_os = "ios")]
    let fallback = None;
    #[cfg(not(target_os = "ios"))]
    {
        options.renderer = eframe::Renderer::Glow;
    }
    if let Some(bits) = backend_bits {
        match pollster::block_on(present::setup(bits)) {
            Ok(setup) => {
                options.renderer = eframe::Renderer::Wgpu;
                options.wgpu_options.wgpu_setup = eframe::egui_wgpu::WgpuSetup::Existing(setup);
                options.wgpu_options.surface = eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY;
            }
            Err(error) => {
                eprintln!("GPU setup failed: {error}");
                #[cfg(target_os = "ios")]
                return ipad_host::run();
                #[cfg(not(target_os = "ios"))]
                {
                    fallback = Some(format!("GPU unavailable: {error}. CPU reference active."));
                }
            }
        }
    }
    let metrics = if let Some(path) = metrics_path {
        use std::io::Write;
        let mut log = std::io::BufWriter::new(std::fs::File::create(path)?);
        writeln!(
            log,
            "canvas_cpu_ms,received_pointer_to_submit_ms,commit_ms,gpu_cpu_submit_ms,tile_bytes,vertex_bytes,readback_bytes,gpu_estimated_bytes,redraw_interval_ms,background_pending"
        )?;
        Some(log)
    } else {
        None
    };
    eframe::run_native(
        "ProWiggly",
        options,
        Box::new(move |cc| {
            let mut app = App::new(
                location.to_string_lossy().into_owned(),
                backend,
                cc.wgpu_render_state.as_ref(),
                fallback,
                metrics,
            );
            app.initialize_fonts(&cc.egui_ctx);
            {
                app.restore_paint_preferences();
            }
            if open && !app.try_open() {
                desktop::critical(&app.status);
            }
            app.start_desktop();
            Ok(Box::new(app))
        }),
    )?;
    Ok(())
}
