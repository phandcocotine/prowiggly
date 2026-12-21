use crate::desktop::{self, Picker};
use std::fs;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct CanvasPrefs {
    space: prowiggly_engine::WorkingSpace,
    w: u32,
    h: u32,
    dpi: u32,
    paper: usize,
    rgb: [u8; 3],
}
impl Default for CanvasPrefs {
    fn default() -> Self {
        Self {
            space: Default::default(),
            w: 1920,
            h: 1080,
            dpi: 300,
            paper: 0,
            rgb: [245, 225, 189],
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Locations {
    canvas: CanvasPrefs,
    recent: Vec<PathBuf>,
    artwork: PathBuf,
    images: PathBuf,
    output: PathBuf,
}
impl Locations {
    fn load(root: &Path) -> Self {
        let file = root.join("documents.json");
        let mut data: Self = file
            .metadata()
            .ok()
            .filter(|m| m.len() < 256 * 1024)
            .and_then(|_| fs::read(file).ok())
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        data.canvas.w = data.canvas.w.clamp(1, 4096);
        data.canvas.h = data.canvas.h.clamp(1, 4096);
        data.canvas.dpi = data.canvas.dpi.clamp(1, 65535);
        data.canvas.paper = data.canvas.paper.min(3);
        data.recent.truncate(32);
        #[cfg(target_os="ios")]
        {
            // iOS can relocate the sandbox on upgrade. Keep local document names stable.
            let dir=crate::ipad::documents();
            for path in &mut data.recent {
                if let Some(name)=path.file_name(){*path=dir.join(name)}
            }
            data.artwork=dir.clone();
            data.output=dir;
        }
        data
    }
    fn store(&self, root: &Path) {
        let p = root.join(format!("documents-{}.tmp", std::process::id()));
        if let Err(e) = fs::write(&p, serde_json::to_vec(self).unwrap())
            .and_then(|_| fs::rename(p, root.join("documents.json")))
        {
            desktop::log(&format!("Preferences: {e}"))
        }
    }
}
#[derive(Debug, PartialEq)]
enum Intent {
    Exit,
    Close,
    New,
    Open(PathBuf),
    Psd,
}
struct Recovery {
    path: PathBuf,
    _owner: fs::File,
    job: Option<u64>,
    last: Option<(u64, annotations::Sheet)>,
    due: Instant,
}
impl Recovery {
    fn claim(path: PathBuf) -> std::io::Result<Self> {
        let owner = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .read(true)
            .open(path.with_extension("owner"))?;
        owner.try_lock().map_err(std::io::Error::from)?;
        Ok(Self {
            path,
            _owner: owner,
            job: None,
            last: None,
            due: Instant::now() + Duration::from_secs(4),
        })
    }
    fn start(root: &Path) -> std::io::Result<Self> {
        fs::create_dir_all(root)?;
        let mut candidates = fs::read_dir(root)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_stem()
                    .and_then(|v| v.to_str())
                    .is_some_and(|s| s.starts_with("recovery-"))
                    && p.extension().is_some_and(|v| v == "pwg")
            })
            .collect::<Vec<_>>();
        candidates.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
        for path in candidates.into_iter().rev() {
            if let Ok(found) = Self::claim(path) {
                return Ok(found);
            }
        }
        Self::claim(root.join(format!(
                "recovery-{}-{}.pwg",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            )))
    }
    fn clear(&mut self) {
        if self.job.is_some() {
            return;
        }
        if let Err(e) = crate::timelapse::remove(&self.path) {
            desktop::log(&e)
        }
        for file in [
            &self.path,
            &self.path.with_extension("pwg.previous"),
            &self.path.with_extension("pwg.lock"),
        ] {
            if let Err(e) = fs::remove_file(file)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                desktop::log(&format!("Recovery cleanup: {e}"))
            }
        }
        self.last = None;
        self.due = Instant::now() + Duration::from_secs(4);
    }
}
impl Drop for Recovery {
    fn drop(&mut self) {
        if self._owner.unlock().is_ok() {
            let _ = fs::remove_file(self.path.with_extension("owner"));
        }
    }
}
#[derive(Default)]
pub(super) struct Desk {
    #[cfg(target_os="ios")]
    ipad_after:Option<Intent>,
    gallery: Gallery,
    root: PathBuf,
    locations: Locations,
    recovery: Option<Recovery>,
    prompt: bool,
    pending: Option<Intent>,
    waiting: Option<Intent>,
    exit: bool,
    pub(super) unsaved: bool,
    name: String,
    draft: CanvasPrefs,
    destination: Option<PathBuf>,
}
impl Desk {
    fn remember(&mut self, path: PathBuf) {
        if self.root.as_os_str().is_empty() {
            return;
        }
        self.locations.artwork = path.parent().unwrap_or(Path::new("")).to_owned();
        self.locations.recent.retain(|p| p != &path);
        self.locations.recent.insert(0, path);
        self.locations.recent.truncate(32);
        self.locations.store(&self.root)
    }
}
impl App {
    pub(super) fn start_desktop(&mut self) {
        self.desk.root = desktop::home();
        self.desk.locations = Locations::load(&self.desk.root);

        if self.saved.is_some() {
            self.desk.remember(self.path.clone().into())
        }
        match Recovery::start(&self.desk.root.join("Recovery")) {
            Ok(r) => {
                self.desk.prompt = r.path.exists();
                self.desk.recovery = Some(r);
                if self.desk.prompt {
                    desktop::log("Previous session snapshot available");
                    self.ws.show_sheet(SheetUi::Recover)
                }
            }
            Err(e) => self.file_error(format!("Recovery unavailable. {e}")),
        }
    }
    fn file_error(&mut self, msg: String) {
        desktop::log(&msg);
        self.status = msg.clone();
        self.ws.show_sheet(SheetUi::Failure);
        self.ws.ctrl.notice = msg;
    }
    fn modified(&self) -> bool {
        match &self.saved {
            Some((_, id, sheet)) => *id != self.doc.content_id() || sheet != &self.notes.data,
            None => {
                self.desk.unsaved
                    || self.doc.content_id() != 0
                    || self.notes.data != annotations::Sheet::default()
            }
        }
    }
    fn artwork_name(&self) -> String {
        self.notes.data.name.clone().unwrap_or_else(|| {
            let name = Path::new(&self.path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled");
            if name == "artwork" && self.saved.is_none() {
                "Untitled".into()
            } else {
                name.to_owned()
            }
        })
    }
    fn choose_art(&mut self, save: bool) -> Result<Option<PathBuf>, String> {
        let current = Path::new(&self.path);
        let name = if self.saved.is_some() {
            current
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        } else {
            format!("{}.pwg", self.artwork_name())
        };
        let dir = if save && self.saved.is_some() {
            current.parent().unwrap_or(&self.desk.locations.artwork)
        } else {
            &self.desk.locations.artwork
        };
        desktop::choose(
            if save { Picker::Save } else { Picker::Open },
            dir,
            if save { &name } else { "" },
        )
    }
    fn save_art(&mut self, as_new: bool, after: Option<Intent>) {
        self.finish_pending();
        if self.kit.automatic {
            self.status = "Finishing pixel edit. Save again when it is complete.".into();
            return;
        }
        if !self.saving.is_empty() {
            self.desk.waiting = after;
            self.status = "Saving…".into();
            return;
        }
        #[cfg(target_os="ios")]
        if as_new || self.saved.is_none(){
            self.desk.ipad_after=after;
            crate::ipad::name_artwork(&self.artwork_name());
            return;
        }
        let choice = if as_new || self.saved.is_none() {
            self.choose_art(true)
        } else {
            Ok(Some(self.path.clone().into()))
        };
        self.submit_save(choice, after);
    }
    fn submit_save(&mut self, choice: Result<Option<PathBuf>, String>, after: Option<Intent>) {
        self.desk.waiting = None;
        let path = match choice {
            Ok(Some(p)) => p,
            Ok(None) => {
                self.status = "Save canceled".into();
                return;
            }
            Err(e) => {
                self.file_error(e);
                return;
            }
        };
        if path.starts_with(self.desk.root.join("Recovery")) {
            self.file_error("Choose a location outside the recovery folder.".into());
            return;
        }
        match self.io.submit_recorded(
            Action::Save,
            &self.doc,
            &path,
            &self.notes.data,
            Some(self.lapse.checkpoint(&self.doc, self.ws.prefs.record_lapse)),
        ) {
            Ok(id) => {
                self.saving.insert(
                    id,
                    (
                        path.to_string_lossy().to_string(),
                        self.doc.content_id(),
                        self.notes.data.clone(),
                    ),
                );
                self.desk.waiting = after;
                self.status = "Saving…".into();
            }
            Err(e) => self.file_error(e),
        }
    }
    pub(super) fn completed(&mut self, id: u64, result: Result<String, String>) {
        if let Some(r) = &mut self.desk.recovery
            && r.job == Some(id)
        {
            r.job = None;
            if let Err(e) = result {
                r.last = None;
                self.status = format!("Recovery snapshot failed · {e}");
                desktop::log(&self.status)
            }
            return;
        }
        if let Some(stamp) = self.saving.remove(&id) {
            match result {
                Ok(note) => {
                    self.path = stamp.0.clone();
                    self.saved = Some(stamp);
                    self.desk.unsaved = false;
                    self.desk.remember(self.path.clone().into());
                    self.status = if self.modified() {
                        "Earlier revision saved · newer edits remain"
                    } else {
                        if cfg!(target_os="ios"){"Saved in Files · ProWiggly"}else{"Artwork saved"}
                    }
                    .into();
                    if note.contains("time-lapse") {
                        self.status = note
                    }
                }
                Err(e) => {
                    self.desk.waiting = None;
                    self.file_error(format!("Save failed. {e}"))
                }
            }
        } else {
            self.status = result.unwrap_or_else(|e| e);
        }
    }

    fn request_change(&mut self, what: Intent) {
        self.finish_pending();
        if self.desk.prompt {
            self.ws.show_sheet(SheetUi::Recover);
            return;
        }
        if self.pending_paint.is_some()
            || self.kit.automatic
            || !self.pointer.is_empty()
            || self.io.pending() > 0
            || matches!(what, Intent::Exit)
                && (self.ws.publish.job.is_some() || self.ws.transfer.task.is_some())
        {
            self.desk.waiting = Some(what);
            self.status = "Waiting for the current operation…".into();
            return;
        }
        self.ws.panel = None;
        if self.modified() {
            desktop::log("Awaiting unsaved artwork decision");
            self.desk.pending = Some(what);
            self.ws.show_sheet(SheetUi::Confirm);
        } else {
            self.perform(what)
        }
    }
    fn reset_canvas(&mut self) {
        let clip = self.kit.clipboard.take();
        self.kit = Default::default();
        self.kit.clipboard = clip;
        self.kit.assist = self.notes.data.guides.clone().unwrap_or_default();
        self.ws.stack = Default::default();
        self.ws.quad = None;
        self.ws.layer_rev = None;
        self.canvas_bind = None;
        self.ghost = None;
        self.thumbnails.clear();
        self.thumbnail_job = None;
        self.thumb_revision = u64::MAX;
        self.frame = 0;
        self.shown_frame = 0;
        self.play = false;
        self.clock = Instant::now();
        self.motion_clock = self.clock;
        self.dirty = true;
        let paint = self
            .doc
            .editing_layers()
            .find(|l| !l.shared && l.visible && !l.style.locked)
            .map(|l| l.id)
            .unwrap_or(self.doc.layers[0].id);
        self.select(paint);
        self.fit();
    }
    fn clear_snapshot(&mut self) {
        if let Some(r) = &mut self.desk.recovery {
            r.clear()
        }
    }
    fn perform(&mut self, what: Intent) {
        self.ws.close_sheet();
        self.ws.panel = None;
        match what {
            Intent::Exit => {
                self.clear_snapshot();
                self.desk.exit = true;
            }
            Intent::Close => {
                self.clear_snapshot();
                self.lapse = Default::default();
                self.doc = Document::new(768, 512);
                self.doc.layers.truncate(1);
                self.doc.layers[0].name = "Layer 1".into();
                self.notes = Default::default();
                self.path = "Untitled.pwg".into();
                self.desk.unsaved = false;
                self.saved = None;
                self.reset_canvas();
                self.status.clear();
            }
            Intent::New => {
                self.desk.name = "Untitled".into();
                self.desk.draft = self.desk.locations.canvas.clone();
                self.desk.destination = None;
                self.ws.show_sheet(SheetUi::New)
            }
            Intent::Psd => {
                if let Some((image, name)) = self.ws.transfer.ready.take() {
                    self.clear_snapshot();
                    self.notes = annotations::Overlay::from_sheet(annotations::Sheet {
                        name: Some(name.clone()),
                        dpi: Some(image.dpi),
                        ..Default::default()
                    });
                    self.doc = image.doc;
                    self.lapse = timelapse::Recorder::open(&self.doc, Default::default());
                    self.path = format!("{name}.pwg");
                    self.saved = None;
                    self.desk.unsaved = true;
                    self.reset_canvas();
                    self.status = "Imported PSD · save a new PWG to keep edits".into();
                }
            }
            Intent::Open(path) => {
                let old = std::mem::replace(&mut self.path, path.to_string_lossy().into_owned());
                if self.try_open() {
                    self.clear_snapshot();
                    self.desk.unsaved = self.saved.is_none();
                    self.desk.remember(path);
                    self.reset_canvas();
                } else {
                    self.path = old;
                    self.file_error(self.status.clone());
                }
            }
        }
    }
    fn resolve_confirmation(&mut self, answer: Option<bool>) {
        self.ws.close_sheet();
        let Some(what) = self.desk.pending.take() else {
            return;
        };
        match answer {
            Some(true) => self.save_art(false, Some(what)),
            Some(false) => self.perform(what),
            None => self.status.clear(),
        }
    }
    fn recover_art(&mut self, restore: bool) {
        let Some(r) = self.desk.recovery.as_mut() else {
            return;
        };
        if restore {
            match files::open_recorded(&r.path) {
                Ok((doc, sheet, _, reel)) => {
                    self.lapse = timelapse::Recorder::open(&doc, reel);
                    self.doc = doc;
                    self.kit.assist = sheet.guides.clone().unwrap_or_default();
                    self.notes = annotations::Overlay::from_sheet(sheet);
                    self.saved = None;
                    self.path = "Recovered artwork.pwg".into();
                    self.desk.unsaved = true;
                    r.last = Some((self.doc.content_id(), self.notes.data.clone()));
                    self.reset_canvas();
                    self.status = "Restored as an unsaved copy".into();
                    desktop::log(&self.status);
                }
                Err(e) => {
                    self.ws.ctrl.notice = format!("Could not recover artwork. {e}");
                    return;
                }
            }
        } else {
            r.clear()
        }
        self.desk.prompt = false;
        self.ws.close_sheet();
    }
    pub(super) fn desktop_tick(&mut self, ctx: &Context) {
        if !self.desk.exit && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.ws.ctrl.sheet == Some(SheetUi::Studio) {
                self.leave_editor(true)
            } else if self.desk.prompt {
                self.desk.exit = true
            } else {
                if !self.pointer.is_empty() {
                    self.finish();
                }
                self.request_change(Intent::Exit);
            }
            ctx.request_repaint();
            return;
        }
        if self.io.pending() == 0
            && self.pending_paint.is_none()
            && !self.kit.automatic
            && self.pointer.is_empty()
            && let Some(what) = self.desk.waiting.take()
        {
            self.request_change(what)
        }
        if self.desk.exit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.desk.prompt
            || self.desk.waiting.is_some()
            || matches!(self.ws.ctrl.sheet, Some(SheetUi::New | SheetUi::Confirm))
        {
            return;
        }
        let modified = self.modified();
        if let Some(r) = &mut self.desk.recovery
            && r.job.is_none()
        {
            if !modified {
                if r.last.is_some() {
                    r.clear()
                }
            } else if r
                .last
                .as_ref()
                .is_none_or(|(id, s)| *id != self.doc.content_id() || s != &self.notes.data)
            {
                if Instant::now() >= r.due && self.io.pending() == 0 {
                    match self.io.submit_recorded(
                        Action::Save,
                        &self.doc,
                        &r.path,
                        &self.notes.data,
                        Some(self.lapse.checkpoint(&self.doc, self.ws.prefs.record_lapse)),
                    ) {
                        Ok(id) => {
                            r.job = Some(id);
                            r.last = Some((self.doc.content_id(), self.notes.data.clone()))
                        }
                        Err(e) => {
                            self.status = format!("Recovery failed · {e}");
                            desktop::log(&self.status);
                        }
                    }
                    r.due = Instant::now() + Duration::from_secs(30);
                }
                ctx.request_repaint_after(
                    r.due
                        .saturating_duration_since(Instant::now())
                        .max(Duration::from_millis(30)),
                );
            }
        }
    }
}

fn checker(p: &egui::Painter, rect: Rect, size: f32) {
    let p = p.with_clip_rect(rect);
    p.rect_filled(
        rect,
        0.,
        Color32::from_gray(if size < 6. { 115 } else { 187 }),
    );
    for y in 0..(rect.height() / size).ceil() as i32 {
        for x in 0..(rect.width() / size).ceil() as i32 {
            if (x + y) % 2 == 0 {
                p.rect_filled(
                    Rect::from_min_size(
                        rect.min + vec2(x as f32 * size, y as f32 * size),
                        Vec2::splat(size),
                    ),
                    0.,
                    Color32::from_gray(if size < 6. { 137 } else { 225 }),
                );
            }
        }
    }
}
fn primary(ui: &mut Ui, c: Colors, text: &str, enabled: bool) -> bool {
    ui.add_enabled(
        enabled,
        Button::new(egui::RichText::new(text).font(semi(14.)).color(
            if ratio(c.bar, c.accent) > 4. {
                c.bar
            } else {
                c.text
            },
        ))
        .fill(c.accent)
        .min_size(vec2(102., 36.)),
    )
    .clicked()
}
impl CanvasPrefs {
    fn color(&self) -> Option<[u8; 3]> {
        match self.paper {
            0 => Some([255; 3]),
            1 => Some([0; 3]),
            2 => None,
            _ => Some(self.rgb),
        }
    }
    fn create(&self) -> Document {
        use prowiggly_engine::TILE;
        let mut d = Document::new(self.w, self.h);
        d.layers.truncate(1);
        d.working_space = self.space;
        d.layers[0].name = "Layer 1".into();
        if let Some(rgb) = self.color() {
            d.add_background().expect("New canvas has room for paper");
            let [r, g, b] =
                rgb.map(|v| (prowiggly_engine::linear(v as f32 / 255.) * 255.).round() as u8);
            let tile = std::sync::Arc::new([r, g, b, 255].repeat((TILE * TILE) as usize));
            for y in 0..d.height.div_ceil(TILE) {
                for x in 0..d.width.div_ceil(TILE) {
                    d.layers[0].tiles.insert((x, y), tile.clone());
                }
            }
        }
        d.snapshot()
    }
}
impl App {
    fn dismiss_document(&mut self, s: SheetUi) {
        if s == SheetUi::Studio {
            self.leave_editor(false);
            return;
        }
        if s == SheetUi::Confirm {
            self.resolve_confirmation(None)
        } else {
            self.ws.close_sheet()
        }
    }
    fn create_drawing(&mut self) {
        let name = self.desk.name.trim().to_string();
        let doc = self.desk.draft.create();
        self.desk.locations.canvas = self.desk.draft.clone();
        if !self.desk.root.as_os_str().is_empty() {
            self.desk.locations.store(&self.desk.root)
        }
        self.clear_snapshot();
        self.notes = annotations::Overlay::from_sheet(annotations::Sheet {
            name: Some(name.clone()),
            dpi: Some(self.desk.draft.dpi as f32),
            ..Default::default()
        });
        self.doc = doc;
        self.lapse = timelapse::Recorder::open(&self.doc, Default::default());
        self.path = format!("{name}.pwg");
        self.saved = None;
        self.desk.unsaved = true;
        self.ws.close_sheet();
        self.reset_canvas();
        self.status.clear();
        if let Some(path) = self.desk.destination.take() {
            self.submit_save(Ok(Some(path)), None)
        }
    }
    fn gallery(&mut self, ui: &mut Ui, first: bool) {
        if first {
            self.desk.gallery = Gallery::default();
        }
        let compact = phone_layout();
        ui.horizontal(|ui| {
            let search = if compact { (ui.available_width() - 133.).max(95.) } else { 210. };
            ui.add(
                egui::TextEdit::singleline(&mut self.desk.gallery.query)
                    .hint_text(if compact { "Search" } else { "Search recent artwork" })
                    .desired_width(search),
            );
            self.action_button(ui, "new");
            self.action_button(ui, "open");
        });
        ui.separator();
        let g = &mut self.desk.gallery;
        let query = g.query.trim().to_lowercase();
        let paths: Vec<_> = self
            .desk
            .locations
            .recent
            .iter()
            .filter(|p| p.to_string_lossy().to_lowercase().contains(&query))
            .cloned()
            .collect();
        if let Some((path, rx)) = g.pending.take() {
            match rx.try_recv() {
                Ok(image) => {
                    g.images.insert(
                        path,
                        image.map(|im| {
                            ui.ctx().load_texture(
                                "Recent artwork",
                                im,
                                egui::TextureOptions::LINEAR,
                            )
                        }),
                    );
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => g.pending = Some((path, rx)),
                _ => {
                    g.images.insert(path, None);
                }
            }
        }
        // Only one read in flight. Keep full documents and recovery state out of the gallery.
        if g.pending.is_none()
            && let Some(path) = paths.iter().find(|p| !g.images.contains_key(*p))
        {
            let (tx, rx) = std::sync::mpsc::channel();
            let file = path.clone();
            if std::thread::Builder::new()
                .name("Gallery preview".into())
                .spawn(move || {
                    let img = files::open_sheet(&file)
                        .ok()
                        .map(|(doc, _, _)| Self::frame_image(&doc, 0, true, 108));
                    let _ = tx.send(img);
                })
                .is_ok()
            {
                g.pending = Some((path.clone(), rx))
            }
        }
        if g.pending.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(48));
        }
        let mut open = None;
        let mut remove = None;
        egui::ScrollArea::vertical()
            .max_height(ui.available_height())
            .show(ui, |ui| {
                if paths.is_empty() {
                    ui.weak("No recent artwork matches this view.");
                }
                for path in paths {
                    ui.horizontal(|ui| {
                        let (rect, r) = ui.allocate_exact_size(vec2(78., 58.), Sense::click());
                        checker(ui.painter(), rect, 6.);
                        let image = g.images.get(&path);
                        if let Some(Some(tex)) = image {
                            let size = tex.size_vec2();
                            let scale = (rect.width() / size.x).min(rect.height() / size.y);
                            ui.painter().image(
                                tex.id(),
                                Rect::from_center_size(rect.center(), size * scale),
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                Color32::WHITE,
                            );
                        }
                        let title = path.file_stem().unwrap_or_default().to_string_lossy();
                        let width = (ui.available_width() - 76.).max(90.);
                        ui.allocate_ui_with_layout(
                            vec2(width, 58.),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                if ui
                                    .add_sized([width, 30.], Button::new(title.as_ref()).truncate())
                                    .clicked()
                                    || r.clicked()
                                {
                                    open = Some(path.clone());
                                }
                                let label = if matches!(image, Some(None)) {
                                    "Preview unavailable".into()
                                } else if phone_layout() {
                                    "On My iPhone".into()
                                } else {
                                    path.display().to_string()
                                };
                                ui.add(egui::Label::new(label).truncate())
                                    .on_hover_text(path.display().to_string());
                            },
                        );
                        if ui
                            .small_button("Forget")
                            .on_hover_text("Remove from recent artwork only")
                            .clicked()
                        {
                            remove = Some(path);
                        }
                    });
                    ui.separator();
                }
            });
        if let Some(path) = remove {
            self.desk.locations.recent.retain(|p| p != &path);
            self.desk.locations.store(&self.desk.root);
        }
        if let Some(path) = open {
            self.ws.close_sheet();
            self.request_change(Intent::Open(path));
        }
    }
    fn document_dialog(&mut self, ui: &mut Ui, s: SheetUi, first: bool) {
        let c = self.ws.colors;
        match s {
            SheetUi::New => {
                egui::ScrollArea::vertical()
                    .max_height(ui.available_height())
                    .show(ui, |ui| self.new_artwork(ui, first));
            }
            SheetUi::Recent => self.gallery(ui, first),
            SheetUi::Confirm => {
                ui.add_space(7.);
                ui.add(
                    egui::Label::new(egui::RichText::new(self.artwork_name()).font(semi(16.)))
                        .truncate(),
                );
                ui.weak("If you don’t save, changes to this artwork will be lost.");
                ui.add_space(21.);
                ui.horizontal(|ui| {
                    if ui
                        .add_sized([108., 36.], Button::new("Don’t Save").frame(false))
                        .clicked()
                    {
                        self.resolve_confirmation(Some(false))
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary(ui, c, "Save", true) {
                            self.resolve_confirmation(Some(true))
                        }
                        if ui.add_sized([92., 36.], Button::new("Cancel")).clicked() {
                            self.resolve_confirmation(None)
                        }
                    });
                });
            }
            SheetUi::Recover => {
                ui.add_space(9.);
                ui.label("ProWiggly closed unexpectedly. You can restore the last recovery snapshot as an unsaved copy.");
                ui.weak("The original file will stay unchanged.");
                ui.add_space(15.);
                ui.horizontal(|ui| {
                    if ui.button("Discard snapshot").clicked() {
                        self.recover_art(false)
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary(ui, c, "Restore copy", true) {
                            self.recover_art(true)
                        }
                    });
                });
            }
            SheetUi::Failure => {
                if ui.button("Close").clicked() {
                    self.ws.close_sheet()
                }
            }
            _ => (),
        }
    }
    fn new_artwork(&mut self, ui: &mut Ui, first: bool) {
        let c = self.ws.colors;
        let d = &mut self.desk;
        let draft = &mut d.draft;
        let width = ui.available_width() - 6.;
        ui.set_width(width);
        ui.add_space(6.);
        ui.spacing_mut().item_spacing.y = 8.;
        let mut controls = |ui: &mut Ui, draft: &mut CanvasPrefs| {
            let total = ui.available_width();
            ui.label(egui::RichText::new("Artwork name").font(semi(14.)));
            field(ui, &mut d.name, "Untitled", total, first);
            ui.add_space(3.);
            let presets = [
                ("Full HD", 1920, 1080),
                ("Square", 2048, 2048),
                ("Portrait", 1536, 2048),
                ("Landscape", 2048, 1536),
                ("A4 at 300 dpi", 2480, 3508),
                ("Sketch", 768, 512),
            ];
            ui.horizontal(|ui| {
                let preset = presets
                    .iter()
                    .find(|(_, w, h)| (*w, *h) == (draft.w, draft.h))
                    .map_or("Custom", |v| v.0);
                egui::ComboBox::from_id_salt("presets")
                    .width(total - 48.)
                    .selected_text(preset)
                    .show_ui(ui, |ui| {
                        for (name, w, h) in presets {
                            if ui
                                .selectable_label(name == preset, format!("{name}    {w} × {h}"))
                                .clicked()
                            {
                                draft.w = w;
                                draft.h = h;
                                if name.starts_with("A4") {
                                    draft.dpi = 300;
                                }
                            }
                        }
                    });
                let swap = ui
                    .add_sized([36., 32.], Button::new(""))
                    .on_hover_text("Swap width and height");
                swap.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, "Swap width and height")
                });
                let p = ui.painter();
                for dir in [-1., 1.] {
                    let mid = swap.rect.center();
                    p.add(egui::Shape::line(
                        [vec2(-8., -3.), vec2(8., -3.), vec2(4., -7.)]
                            .map(|v| mid + v * dir)
                            .to_vec(),
                        Stroke::new(1.6, c.text),
                    ));
                }
                if swap.clicked() {
                    std::mem::swap(&mut draft.w, &mut draft.h);
                }
            });
            ui.columns(3, |cols| {
                for (col, (label, value, max, unit)) in cols.iter_mut().zip([
                    ("Width", &mut draft.w, 4096, " px"),
                    ("Height", &mut draft.h, 4096, " px"),
                    ("Resolution", &mut draft.dpi, 65535, " dpi"),
                ]) {
                    col.weak(label);
                    col.add_sized(
                        [col.available_width(), 34.],
                        egui::DragValue::new(value).range(1..=max).suffix(unit),
                    );
                }
            });
            ui.add_space(2.);
            ui.horizontal(|ui| {
                ui.label("Color profile");
                color::space_picker(ui, "new space", &mut draft.space);
            });
            ui.label(egui::RichText::new("Background").font(semi(14.)));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                for (i, t) in ["White", "Black", "Transparent", "Custom"]
                    .iter()
                    .enumerate()
                {
                    ui.selectable_value(&mut draft.paper, i, *t);
                }
                if draft.paper == 3 {
                    ui.color_edit_button_srgb(&mut draft.rgb);
                }
            });
        };
        if width >= 568. {
            ui.horizontal_top(|ui| {
                let side = width * 0.39;
                ui.allocate_ui_with_layout(
                    vec2(width - side - 24., 1.),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| controls(ui, draft),
                );
                ui.add_space(10.);
                let (r, _) = ui.allocate_exact_size(vec2(side, 306.), Sense::hover());
                let p = ui.painter();
                p.rect_filled(r, 12., c.surround);
                let size = vec2(draft.w as f32, draft.h as f32);
                let scale = ((r.width() - 40.) / size.x).min((r.height() - 90.) / size.y);
                let paper = Rect::from_center_size(
                    r.center() - vec2(0., 24.),
                    (size * scale).max(Vec2::splat(1.)),
                );
                if let Some(bg) = draft.color() {
                    p.rect_filled(paper, 1., rgb(bg));
                } else {
                    checker(p, paper, 8.)
                }
                p.rect_stroke(
                    paper,
                    1.,
                    Stroke::new(1., Color32::from_white_alpha(50)),
                    egui::StrokeKind::Inside,
                );
                p.text(
                    r.center_bottom() - vec2(0., 46.),
                    Align2::CENTER_CENTER,
                    format!("{} × {} px", draft.w, draft.h),
                    semi(15.),
                    c.text,
                );
                p.text(
                    r.center_bottom() - vec2(0., 24.),
                    Align2::CENTER_CENTER,
                    format!(
                        "{:.2} × {:.2} in",
                        draft.w as f32 / draft.dpi as f32,
                        draft.h as f32 / draft.dpi as f32
                    ),
                    FontId::proportional(13.),
                    muted(c),
                );
            });
        } else {
            controls(ui, draft);
            let (rect, _) = ui.allocate_exact_size(vec2(width, 92.), Sense::hover());
            let size = vec2(draft.w as f32, draft.h as f32);
            let thumb =
                Rect::from_center_size(rect.center(), size * (width / size.x).min(82. / size.y));
            if let Some(bg) = draft.color() {
                ui.painter().rect_filled(thumb, 1., rgb(bg));
            } else {
                checker(ui.painter(), thumb, 7.)
            }
        }
        ui.add_space(4.);
        ui.separator();
        let name = d.name.trim();
        let valid = !name.is_empty()
            && name.chars().count() <= 90
            && !name.contains(['/', ':', '\\', '*', '?', '"', '<', '>', '|'])
            && !name.ends_with('.');
        ui.horizontal(|ui| {
            if ui
                .selectable_label(d.destination.is_none(), "Start unsaved")
                .clicked()
            {
                d.destination = None;
            }
            if ui
                .selectable_label(d.destination.is_some(), if cfg!(target_os="ios"){"Save in Files"}else{"Save to…"})
                .clicked()
            {
                match desktop::choose(
                    Picker::Save,
                    &d.locations.artwork,
                    &format!("{}.pwg", if valid { name } else { "Untitled" }),
                ) {
                    Ok(Some(p)) => {
                        d.destination = Some(p);
                        self.ws.ctrl.notice.clear()
                    }
                    Ok(None) => (),
                    Err(e) => self.ws.ctrl.notice = e,
                }
            }
            if let Some(path) = &d.destination {
                ui.add(egui::Label::new(path.display().to_string()).truncate())
                    .on_hover_text(path.display().to_string());
            }
        });
        ui.horizontal(|ui| {
            if !valid {
                ui.colored_label(c.accent, "Enter a valid artwork name.");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary(ui, c, "Create artwork", valid) {
                    self.create_drawing()
                }
                if ui.add_sized([86., 36.], Button::new("Cancel")).clicked() {
                    self.ws.close_sheet()
                }
            });
        });
    }
}

#[derive(Default)]
struct Gallery {
    query: String,
    images: BTreeMap<PathBuf, Option<egui::TextureHandle>>,
    pending: Option<(PathBuf, std::sync::mpsc::Receiver<Option<egui::ColorImage>>)>,
}
