struct Replay {
    index: usize,
    playing: Option<Instant>,
    speed: u32,
    preview: Option<(usize, egui::TextureHandle)>,
    confirm: bool,
}
impl Default for Replay {
    fn default() -> Self {
        Self {
            index: 0,
            playing: None,
            speed: 8,
            preview: None,
            confirm: false,
        }
    }
}

impl App {
    pub(super) fn record_edits(&mut self, ctx: &Context) {
        self.lapse.tick(
            ctx,
            &self.doc,
            self.ws.prefs.record_lapse,
            self.pointer.is_empty() && self.pending_paint.is_none() && !self.kit.automatic,
        );
    }
    fn timelapse_ui(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| self.replay_controls(ui));
    }
    fn replay_controls(&mut self, ui: &mut Ui) {
        let c = self.ws.colors;
        let replay = &mut self.ws.replay;
        let p = &mut self.ws.publish;
        let reel = &self.lapse.reel;
        let len = reel.len();
        let busy = self.lapse.busy(&self.doc);
        toggle(
            ui,
            c,
            &mut self.ws.prefs.record_lapse,
            "Record new edits automatically",
        );
        ui.weak("Local to this PC. Earlier edits can show work you later hide or erase. Pause before drawing anything private.");
        if let Some(error) = &self.lapse.error {
            ui.colored_label(c.accent, error);
        }
        ui.add_space(8.);
        if len == 0 {
            ui.add_space(34.);
            ui.vertical_centered(|ui| {
                ui.strong(if busy {
                    "Finishing capture…"
                } else if self.ws.prefs.record_lapse {
                    "Start painting to record your process"
                } else {
                    "Recording paused"
                });
                ui.weak("Only artwork is recorded. Idle time and the interface are skipped.");
            });
            return;
        }
        if let Some(last) = replay.playing {
            let hold = if replay.index + 1 == len {
                1.
            } else {
                1. / replay.speed as f32
            };
            let wait = Duration::from_secs_f32(hold);
            if last.elapsed() >= wait {
                if replay.index + 1 == len {
                    replay.playing = None
                } else {
                    replay.index += 1;
                    replay.playing = Some(Instant::now())
                }
            }
            ui.ctx()
                .request_repaint_after(wait.saturating_sub(last.elapsed()));
        }
        replay.index = replay.index.min(len - 1);
        if replay
            .preview
            .as_ref()
            .is_none_or(|(i, _)| *i != replay.index)
        {
            match reel.decode(replay.index) {
                Ok(img) => {
                    let source = egui::ColorImage::from_rgb(
                        [img.width() as usize, img.height() as usize],
                        img.as_raw(),
                    );
                    replay.preview = Some((
                        replay.index,
                        ui.ctx().load_texture(
                            "Time-lapse preview",
                            source,
                            egui::TextureOptions::LINEAR,
                        ),
                    ));
                }
                Err(e) => {
                    ui.colored_label(c.accent, e);
                    replay.preview = None
                }
            }
        }
        if let Some((_, tex)) = &replay.preview {
            let (area, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 210.), Sense::hover());
            let dim = tex.size_vec2();
            let size = dim * (area.width() / dim.x).min(area.height() / dim.y);
            ui.painter()
                .rect_filled(area, 5., Color32::from_black_alpha(46));
            ui.painter().image(
                tex.id(),
                Rect::from_center_size(area.center(), size),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if replay.playing.is_some() {
                    "Pause"
                } else {
                    "Play"
                })
                .clicked()
            {
                if replay.playing.take().is_none() {
                    if replay.index + 1 == len {
                        replay.index = 0
                    }
                    replay.playing = Some(Instant::now());
                }
                ui.ctx().request_repaint();
            }
            ui.spacing_mut().slider_width = (ui.available_width() - 100.).max(70.);
            if ui
                .add(egui::Slider::new(&mut replay.index, 0..=len - 1).show_value(false))
                .on_hover_text("Scrub through edits")
                .changed()
            {
                replay.playing = None
            }
            ui.label(format!("{} / {len}", replay.index + 1));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Edits / sec");
            for n in [4, 8, 12, 24] {
                ui.selectable_value(&mut replay.speed, n, n.to_string());
            }
            ui.weak(format!(
                "{:.1} s",
                media::lapse_frames(len, replay.speed) as f32 / 24.
            ));
        });
        ui.separator();
        if let Some(job) = &p.job {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "Rendering {} / {}",
                    job.state.current.load(Ordering::Relaxed),
                    job.total
                ));
                if ui.button("Cancel export").clicked() {
                    job.state.cancel.store(true, Ordering::Relaxed)
                }
            });
        } else if replay.confirm {
            ui.label("Delete this artwork’s local recording? This cannot be undone.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Keep recording").clicked() {
                    replay.confirm = false
                }
                if ui
                    .add_enabled(self.io.pending() == 0, Button::new("Delete recording"))
                    .clicked()
                {
                    let delete = || -> Result<(), String> {
                        if let Some((file, _, _)) = &self.saved {
                            timelapse::remove(Path::new(file))?;
                        }
                        if let Some(r) = &self.desk.recovery {
                            timelapse::remove(&r.path)?;
                        }
                        Ok(())
                    };
                    match delete() {
                        Ok(()) => {
                            self.lapse = timelapse::Recorder::open(&self.doc, Default::default());
                            *replay = Default::default();
                            p.last.clear();
                        }
                        Err(e) => p.last = e,
                    }
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                let photos = cfg!(target_os="ios") && ui.add_enabled(!busy, Button::new("Save to Photos")).clicked();
                if photos || ui
                    .add_enabled(!busy, Button::new("Export MP4…").fill(c.selection))
                    .clicked()
                {
                    replay.playing = None;
                    let name = Path::new(&self.path)
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy();
                    let target = if photos { Ok(Some(PathBuf::new())) } else { desktop::choose(
                        Picker::Output("mp4"),
                        &self.desk.locations.output,
                        &format!("{name}-timelapse.mp4"),
                    ) };
                    match target {
                        Ok(Some(file)) => {
                            if !photos {
                                self.desk.locations.output = file.parent().unwrap_or(Path::new("")).into();
                                self.desk.locations.store(&self.desk.root);
                            }
                            let speed = replay.speed;
                            let reel = reel.clone();
                            let state = Arc::new(media::Progress::default());
                            let progress = state.clone();
                            let (tx, rx) = std::sync::mpsc::channel();
                            match std::thread::Builder::new()
                                .name("time-lapse export".into())
                                .spawn(move || {
                                    #[cfg(target_os="ios")]
                                    if photos {
                                        let _ = tx.send(crate::ipad::photos("mp4", |path| {
                                            media::publish_lapse(&reel, speed, path, &progress).map(|_| ())
                                        }));
                                        return;
                                    }
                                    let _ = tx
                                        .send(media::publish_lapse(&reel, speed, &file, &progress));
                                }) {
                                Ok(_) => {
                                    p.last.clear();
                                    p.job = Some(ExportTask {
                                        state,
                                        result: rx,
                                        total: media::lapse_frames(len, speed),
                                    })
                                }
                                Err(e) => p.last = e.to_string(),
                            }
                        }
                        Ok(None) => (),
                        Err(e) => p.last = e,
                    }
                }
                if ui.button("Clear recording…").clicked() {
                    replay.confirm = true;
                    replay.playing = None
                }
            });
        }
        if !p.last.is_empty() {
            ui.colored_label(c.accent, &p.last);
        }
    }
}
