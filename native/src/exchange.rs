use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering as AtomicOrder};
fn msg(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}
fn bounded_read(p: &Path, limit: usize) -> ResultT<Vec<u8>> {
    use std::io::Read;
    let f = fs::File::open(p).map_err(msg)?;
    let meta = f.metadata().map_err(msg)?;
    if !meta.is_file() || meta.len() > limit as u64 {
        return Err(format!("Choose a local file under {} MiB", limit >> 20));
    }
    let mut out = vec![];
    f.take(limit as u64 + 1)
        .read_to_end(&mut out)
        .map_err(msg)?;
    if out.len() > limit {
        return Err("File exceeds import budget".into());
    }
    Ok(out)
}
#[derive(Default)]
struct TransferProgress {
    stop: AtomicBool,
    pct: AtomicUsize,
}
impl TransferProgress {
    fn check(&self) -> ResultT<()> {
        if self.stop.load(AtomicOrder::Relaxed) {
            Err("Canceled · no changes made".into())
        } else {
            Ok(())
        }
    }
    fn step(&self, i: usize, n: usize) -> ResultT<()> {
        self.pct.store(i * 100 / n.max(1), AtomicOrder::Relaxed);
        self.check()
    }
}

type Keys = std::collections::BTreeSet<String>;
#[derive(Default)]
struct PreviewCache {
    tx: Option<std::sync::mpsc::SyncSender<(usize, BrushFile)>>,
    rx: Option<std::sync::mpsc::Receiver<(usize, egui::TextureHandle)>>,
    waiting: std::collections::BTreeSet<usize>,
    images: BTreeMap<usize, egui::TextureHandle>,
    blank: Option<egui::TextureHandle>,
}
impl Workspace {
    fn preview(&self, i: usize, ctx: &Context) -> egui::TextureId {
        use std::sync::mpsc::sync_channel;
        let mut c = self.previews.borrow_mut();
        if c.tx.is_none() {
            let (tx, rx) = sync_channel::<(usize, BrushFile)>(24);
            let (back, ready) = sync_channel(24);
            let ctx = ctx.clone();
            if std::thread::Builder::new()
                .name("brush samples".into())
                .spawn(move || {
                    while let Ok((id, b)) = rx.recv() {
                        let image = ctx.load_texture(&b.id, b.proof(), Default::default());
                        if back.send((id, image)).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    }
                })
                .is_ok()
            {
                c.tx = Some(tx);
                c.rx = Some(ready)
            }
        }
        while let Some((k, t)) = c.rx.as_ref().and_then(|r| r.try_recv().ok()) {
            c.waiting.remove(&k);
            if c.images.len() >= 128 {
                let victim = *c.images.keys().max_by_key(|j| j.abs_diff(i)).unwrap();
                c.images.remove(&victim);
            }
            c.images.insert(k, t);
        }
        if let Some(t) = c.images.get(&i) {
            return t.id();
        }
        if !c.waiting.contains(&i)
            && c.tx
                .as_ref()
                .is_some_and(|t| t.try_send((i, self.book.list[i].clone())).is_ok())
        {
            c.waiting.insert(i);
        }
        c.blank
            .get_or_insert_with(|| {
                ctx.load_texture(
                    "Pending brush",
                    egui::ColorImage::from_rgba_unmultiplied([1, 1], &[0; 4]),
                    Default::default(),
                )
            })
            .id()
    }
}
struct Prepared(PathBuf);
impl Drop for Prepared {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
impl Prepared {
    fn stage(path: &Path, s: &Shelf, job: &TransferProgress) -> ResultT<Self> {
        use std::io::Write;
        job.check()?;
        if s.custom.len() > 4096
            || s.custom
                .iter()
                .map(|b| b.recipe.bytes() + b.source.as_ref().map_or(0, |v| v.raw.len()))
                .sum::<usize>()
                > 96 << 20
        {
            return Err("Library budget reached · 4096 presets or 96 MiB of recipe data".into());
        }
        fs::create_dir_all(path.parent().ok_or("No library folder")?).map_err(msg)?;
        let tmp = path.with_extension(format!("{}.partial", fresh_id()));
        let mut f = fs::File::create_new(&tmp).map_err(msg)?;
        let prepared = Self(tmp);
        let result = (|| {
            let mut writer = std::io::BufWriter::new(&mut f);
            serde_json::to_writer(&mut writer, s).map_err(msg)?;
            writer.flush().map_err(msg)?;
            drop(writer);
            if f.metadata().map_err(msg)?.len() > 384 << 20 {
                return Err("Library exceeds 384 MiB".into());
            }
            job.check()?;
            f.sync_all().map_err(msg)
        })();
        drop(f);
        result?;
        Ok(prepared)
    }
    fn commit(self, path: &Path) -> ResultT<()> {
        fs::rename(&self.0, path).map_err(msg)
    }
}
#[derive(Clone, Copy, PartialEq, Default)]
enum Conflict {
    #[default]
    Skip,
    Replace,
    Both,
}
fn source_key(b: &BrushFile) -> Option<&str> {
    b.source
        .as_ref()
        .filter(|s| !s.variant)
        .map(|s| s.key.as_str())
}
fn merge_brushes(s: &mut Shelf, rows: Vec<BatchBrush>, rule: Conflict) -> ResultT<Vec<String>> {
    let mut keys = BTreeMap::new();
    for (i, b) in s.custom.iter().enumerate() {
        if let Some(k) = source_key(b) {
            keys.entry(k.to_owned()).or_insert(i);
        }
    }
    let mut ids: Keys = s.order.iter().cloned().collect();
    let mut added = vec![];
    let mut applied = vec![];
    for mut b in rows.into_iter().filter_map(|r| r.brush) {
        let key = source_key(&b).ok_or("Missing source metadata")?.to_owned();
        if let Some(&i) = keys.get(&key) {
            match rule {
                Conflict::Skip => continue,
                Conflict::Replace => {
                    b.id = s.custom[i].id.clone();
                    if !applied.contains(&b.id) {
                        applied.push(b.id.clone())
                    }
                    s.custom[i] = b;
                    continue;
                }
                Conflict::Both => {
                    b.id = fresh_id();
                }
            }
        }
        if !ids.insert(b.id.clone()) {
            return Err("Preset ID collision".into());
        }
        keys.entry(key).or_insert(s.custom.len());
        applied.push(b.id.clone());
        added.push(b.id.clone());
        s.custom.push(b);
    }
    if applied.is_empty() {
        return Err("No new brushes · duplicates skipped".into());
    }
    s.order.splice(0..0, added);
    Ok(applied)
}
struct LibraryChange {
    base: Shelf,
    shelf: Shelf,
    tmp: Prepared,
    selected: Vec<String>,
    removed: Keys,
    summary: String,
}
#[derive(Default)]
struct Organizer {
    selected: Keys,
    filter: String,
    category: String,
    name: String,
    confirm: bool,
}
enum ExchangeView {
    Review(Vec<BatchBrush>),
    Manage(Organizer),
    Imported(Vec<String>, String),
    Layers(psd::Opened, bool, String, Option<PathBuf>),
    Fallback(PathBuf, bool, String),
    Export(usize, u32, bool),
    Placed(Document),
    Notice(String),
    Commit(Box<LibraryChange>),
}
#[derive(Default)]
struct Transfer {
    task: Option<(
        Arc<TransferProgress>,
        std::thread::JoinHandle<ResultT<ExchangeView>>,
    )>,
    panel: Option<ExchangeView>,
    rule: Conflict,
    ready: Option<(psd::Opened, String)>,
}
impl Transfer {
    fn start(
        &mut self,
        f: impl FnOnce(&TransferProgress) -> ResultT<ExchangeView> + Send + 'static,
    ) {
        if self.task.is_some() {
            return;
        }
        let job = Arc::new(TransferProgress::default());
        let worker = job.clone();
        self.panel = None;
        match std::thread::Builder::new()
            .stack_size(8 << 20)
            .name("interchange".into())
            .spawn(move || f(&worker))
        {
            Ok(h) => self.task = Some((job, h)),
            Err(e) => self.panel = Some(ExchangeView::Notice(msg(e))),
        }
    }
    fn stage(
        &mut self,
        b: &Book,
        work: impl FnOnce(&mut Shelf) -> ResultT<(Vec<String>, Keys, String)> + Send + 'static,
    ) {
        if b.read_only {
            self.panel = Some(ExchangeView::Notice("Library is read only".into()));
            return;
        }
        let base = b.shelf.clone();
        let path = b.path.clone();
        self.start(move |job| {
            let mut shelf = base.clone();
            let (selected, removed, summary) = work(&mut shelf)?;
            job.step(1, 3)?;
            let tmp = Prepared::stage(&path, &shelf, job)?;
            job.step(3, 3)?;
            Ok(ExchangeView::Commit(Box::new(LibraryChange {
                base,
                shelf,
                tmp,
                selected,
                removed,
                summary,
            })))
        })
    }
    fn import(&mut self, b: &Book, rows: Vec<BatchBrush>) {
        let rule = self.rule;
        self.stage(b, move |s| {
            let ids = merge_brushes(s, rows, rule)?;
            let summary = format!("{} brushes imported", ids.len());
            Ok((ids, Keys::new(), summary))
        })
    }
    fn files(&mut self, paths: Vec<PathBuf>) {
        self.rule = Conflict::Skip;
        if !paths.is_empty() {
            self.start(move |job| {
                if paths
                    .iter()
                    .any(|p| !matches!(ext(p).as_str(), "brush" | "brushset"))
                {
                    return Err(
                        "Choose .brush or .brushset files · .brushlibrary is unverified".into(),
                    );
                }
                read_brush_batch(&paths, job).map(ExchangeView::Review)
            })
        }
    }
}
impl App {
    fn install_library(&mut self, change: LibraryChange) -> ResultT<ExchangeView> {
        let LibraryChange {
            base,
            shelf,
            tmp,
            selected,
            removed,
            summary,
        } = change;
        let b = &mut self.ws.book;
        if b.read_only || base != b.shelf {
            return Err("Library changed during import · please retry".into());
        }
        tmp.commit(&b.path)?;
        let active = b.list[self.ws.index].id.clone();
        b.list.truncate(b.builtins);
        b.list.extend(shelf.custom.iter().cloned());
        b.shelf = shelf;
        b.remove = None;
        b.changed = true;
        b.category = "All".into();
        let p = &mut self.ws.prefs;
        p.favorites.retain(|k| !removed.contains(k));
        p.recent.retain(|k| !removed.contains(k));
        p.settings.retain(|k, _| !removed.contains(k));
        for set in &mut p.sets {
            set.ids.retain(|k| !removed.contains(k))
        }
        self.ws.previous = 1;
        self.ws.index = b.find(&active).unwrap_or(0);
        self.ws.filter = 0;
        self.ws.search.clear();
        if removed.contains(&active) {
            self.select_preset(0)
        }
        self.status = summary.clone();
        Ok(if selected.is_empty() {
            ExchangeView::Notice(summary)
        } else {
            ExchangeView::Imported(selected, summary)
        })
    }
    fn organize(&mut self) {
        let mut m = Organizer::default();
        let b = &self.ws.book.list[self.ws.index];
        if self.ws.index >= self.ws.book.builtins {
            m.selected.insert(b.id.clone());
            m.name = b.name.clone();
            m.category = b.category.clone();
        }
        self.ws.transfer.panel = Some(ExchangeView::Manage(m))
    }
    fn exchange_action(&mut self, id: &str) {
        if self.ws.transfer.task.is_some() {
            self.status = "A file operation is in progress".into();
            return;
        }
        match id {
            "brushfiles" => match desktop::brush_files() {
                Ok(files) => self.ws.transfer.files(files),
                Err(e) => self.status = e,
            },
            "psdimport" => match desktop::choose(Picker::Psd, &self.desk.locations.images, "") {
                Ok(Some(path)) => self.read_psd(path, true, false),
                Err(e) => self.status = e,
                _ => {}
            },
            _ => {
                self.finish_pending();
                self.ws.transfer.panel = Some(ExchangeView::Export(
                    self.shown_frame + 1,
                    self.frame + 1,
                    true,
                ))
            }
        }
    }
    fn read_psd(&mut self, path: PathBuf, place: bool, merged: bool) {
        self.ws.transfer.start(move |job| {
            let data = bounded_read(&path, 256 << 20)?;
            let name = short_label(&path.file_stem().unwrap_or_default().to_string_lossy(), 38);
            match psd::read(&data, merged, job) {
                Ok(opened) => Ok(ExchangeView::Layers(
                    opened,
                    place,
                    name,
                    (!merged).then_some(path),
                )),
                Err(e) if !merged && data.starts_with(b"8BPS\x00\x01") => {
                    Ok(ExchangeView::Fallback(path, place, e))
                }
                Err(e) => Err(e),
            }
        })
    }
    fn place_psd(&mut self, mut input: Document) -> ResultT<()> {
        self.finish_pending();
        if self.kit.automatic || self.pending_paint.is_some() || !self.pointer.is_empty() {
            return Err("Finish the current stroke or edit and retry".into());
        }
        if input.width != self.doc.width || input.height != self.doc.height {
            return Err("Place layers into a matching canvas, or open as new".into());
        }
        input.change_profile(self.doc.working_space, true, 0)?;
        let mut d = self.doc.snapshot();
        let mut id = 0;
        for mut layer in input.layers {
            id = d.add_layer(LayerKind::Raster)?;
            layer.id = id;
            layer.name = layer.name.trim().to_owned();
            d.rename(id, &layer.name)?;
            d.visibility(id, layer.visible)?;
            d.set_style(id, layer.style.clone())?;
            *d.tool_layer(id)? = layer;
        }
        self.doc.install(d)?;
        self.dirty = true;
        self.select(id);
        self.status = "PSD layers added".into();
        Ok(())
    }
    fn output_psd(&mut self, frame: usize, pose: u32, wiggle: bool) -> ResultT<()> {
        let Some(path) = desktop::choose(
            Picker::Output("psd"),
            &self.desk.locations.images,
            "Artwork.psd",
        )?
        else {
            return Ok(());
        };
        if ext(&path) != "psd" {
            return Err("Use a .psd filename".into());
        }
        self.finish_pending();
        if self.kit.automatic || self.pending_paint.is_some() {
            return Err("Finish the current edit before exporting".into());
        }
        let d = self.doc.snapshot();
        let dpi = self.notes.data.dpi.unwrap_or(72.);
        let sample = prowiggly_engine::FrameSample {
            authored: frame - 1,
            motion: pose - 1,
            wiggle,
            rest: false,
        };
        self.ws.transfer.start(move |job| {
            psd::publish(&path, &d, dpi, sample, job)?;
            Ok(ExchangeView::Notice(format!(
                "Saved layered copy · {}",
                path.display()
            )))
        });
        Ok(())
    }
}

impl App {
    fn exchange_ui(&mut self, ctx: &Context, canvas: Rect) {
        use ExchangeView::*;
        let c = self.ws.colors;
        let drop = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect::<Vec<_>>()
        });
        let t = &mut self.ws.transfer;
        if t.task.is_none() {
            if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
                ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Tooltip,
                    egui::Id::unique("drop hint"),
                ))
                .text(
                    canvas.center_top() + vec2(0., 32.),
                    egui::Align2::CENTER_CENTER,
                    "Drop .brush or .brushset to review",
                    semi(18.),
                    c.accent,
                );
            }
            if !drop.is_empty() {
                t.files(drop)
            }
        }
        if t.task.as_ref().is_some_and(|(_, h)| h.is_finished()) {
            let (j, h) = t.task.take().unwrap();
            let mut result = h
                .join()
                .unwrap_or_else(|_| Err("Interchange failed · original retained".into()));
            if !matches!(&result, Ok(Notice(_))) && j.check().is_err() {
                result = Err("Canceled · no changes made".into())
            }
            if let Ok(Placed(d)) = result {
                result = if d.working_space == self.doc.working_space {
                    self.place_psd(d)
                        .map(|_| Notice("Layers added to the active frame".into()))
                } else {
                    Err("Working profile changed · import again".into())
                }
            }
            if let Ok(Commit(change)) = result {
                result = self.install_library(*change);
            }
            self.ws.transfer.panel = Some(result.unwrap_or_else(Notice));
        }
        if let Some((j, _)) = &self.ws.transfer.task {
            let window = egui::Window::new("Processing files")
                .default_width(320.)
                .collapsible(false)
                .resizable(false)
                .constrain_to(canvas)
                .show(ctx, |ui| {
                    ui.add(
                        egui::ProgressBar::new(j.pct.load(AtomicOrder::Relaxed) as f32 / 100.)
                            .show_percentage(),
                    );
                    if ui.button("Cancel").clicked() {
                        j.stop.store(true, AtomicOrder::Relaxed)
                    }
                });
            if let Some(w) = window {
                self.guard(ctx, w.response.rect, false)
            }
            ctx.request_repaint_after(Duration::from_millis(40));
            return;
        }
        let Some(mut page) = self.ws.transfer.panel.take() else {
            return;
        };
        let (title, height) = match &page {
            Review(rows) => ("Import Brushes", 230. + rows.len() as f32 * 36.),
            Manage(_) => (
                "Organize brushes",
                285. + (self.ws.book.shelf.custom.len().min(8) as f32) * 59.,
            ),
            Imported(ids, _) => ("Brushes ready", 162. + ids.len() as f32 * 59.),
            Export(..) => ("Export layered PSD", 260.),
            Layers(..) => ("Photoshop layers", 300.),
            _ => ("File exchange", 150.),
        };
        let mut open = true;
        let mut keep = true;
        let mut command = "";
        let manager = matches!(page, Manage(_));
        let saved = self
            .ws
            .prefs
            .organizer
            .filter(|v| manager && v.iter().all(|x| x.is_finite()));
        let width = saved
            .map_or(if manager { 534. } else { 472. }, |v| v[2].max(300.))
            .min((canvas.width() - 42.).max(220.));
        let height = saved
            .map_or(height, |v| v[3].max(340.))
            .min((canvas.height() - 54.).max(120.));
        let origin = saved.map_or(canvas.center() - vec2(width, height) * 0.5, |v| {
            pos2(v[0], v[1])
        });
        let mut body = Vec2::ZERO;
        let area=egui::Window::new(title).open(&mut open).default_size(vec2(width,height))
 .default_pos(origin).constrain_to(canvas)
 .min_size(vec2(width.min(if manager{418.}else{292.}),height.min(if manager{340.}else{140.}))).resizable(true).collapsible(true)
 .show(ctx,|ui|{
 ui.spacing_mut().item_spacing=vec2(8.,7.);
 ui.spacing_mut().interact_size.y=28.;
 if let Manage(m)=&mut page{body=ui.available_size();command=self.organizer(ui,m);return}
 egui::ScrollArea::vertical().auto_shrink([false,true]).show(ui,|ui|{
 match &mut page{
 Review(rows)=>{
 let mut keys:Keys=self.ws.book.shelf.custom.iter().filter_map(source_key).map(str::to_owned).collect();
 let mut count=0;let mut dup=0;
 for b in rows.iter().filter_map(|r|r.brush.as_ref()){count+=1;if !keys.insert(source_key(b).unwrap().into()){dup+=1}}
 ui.colored_label(c.accent,format!("{count} usable   ·   {} unsupported   ·   {dup} duplicates",rows.len()-count));
 ui.weak("Static presets   /   Select a brush name for mapping details.");
 let substitutes=rows.iter().filter(|r|r.brush.as_ref().and_then(|b|b.source.as_ref()).is_some_and(|s|s.reset_textures)).count();
 if substitutes>0 {
     ui.label(if rows.len()==1 {
         "The original tip is missing. Using backup textures from this file will change the brush’s appearance.".to_owned()
     } else {
         format!("Backup textures will be used for {substitutes} of these brushes. Their appearance will differ.")
     });
 }
 if dup>0{ui.horizontal_wrapped(|ui|{ui.label("Duplicates");for (rule,name)in [(Conflict::Skip,"Skip"),(Conflict::Both,"Keep both"),(Conflict::Replace,"Replace")]{ui.selectable_value(&mut self.ws.transfer.rule,rule,name);}});}
 ui.horizontal_wrapped(|ui|{
 let n=if self.ws.transfer.rule==Conflict::Skip{count-dup}else{count};
 let title=if substitutes>0 && rows.len()==1{"Import approximation".to_owned()}else{format!("Import {n}")};
 if ui.add_enabled(n>0,Button::new(title).fill(c.selection)).clicked(){command="import"}
 if ui.button("Cancel").clicked(){keep=false}
 });
 ui.separator();
 for (i,row) in rows.iter().enumerate(){
 let source=row.brush.as_ref().and_then(|p|p.source.as_ref());
 let label=match source{None=>"Unsupported",Some(s)if s.reset_textures=>"Approximation",Some(s)if s.partial=>"Partial",_=>"Mapped"};
 ui.push_id(i,|ui|{
 ui.horizontal_wrapped(|ui|{
 ui.add_sized([103.,26.],egui::Label::new(egui::RichText::new(label).color(if source.is_some(){c.accent}else{c.text})));
 egui::CollapsingHeader::new(short_label(&row.label,27)).show(ui,|ui|{if let Some(s)=source{ui.strong(&s.set);}ui.label(&row.why);});
 if let Some(s)=source{ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.weak(short_label(&s.set,16));});}
 });
 });
 }
 }
 Imported(ids,summary)=>{
 ui.colored_label(c.accent,summary.as_str());
 ui.weak("Choose a brush to paint or open its settings.");
 if ui.button("Organize brushes").clicked(){command="organize"}
 let lookup:std::collections::HashMap<_,_>=self.ws.book.list.iter().enumerate().map(|(i,b)|(b.id.clone(),i)).collect();
 for key in ids.iter(){
 if !ui.is_rect_visible(Rect::from_min_size(ui.next_widget_position(),vec2(ui.available_width(),ROW))){ui.allocate_space(vec2(ui.available_width(),ROW));continue;}
 if let Some(&i)=lookup.get(key){
 ui.horizontal_wrapped(|ui|{
 if self.ws.brush_row(ui,i,(ui.available_width()-94.).max(158.),false).clicked(){self.select_preset(i);keep=false}
 if ui.button("Studio").clicked(){self.select_preset(i);self.open_editor();keep=false}
 });
 }}
 }
 Layers(o,place,name,original)=>{
 let d=&o.doc;
 ui.strong(name.as_str());ui.label(format!("{} × {} px   ·   {:.1} dpi   ·   {}",d.width,d.height,o.dpi,d.working_space.label()));
 ui.colored_label(c.accent,format!("{} raster layers",d.layers.len()));
 for w in &o.warnings{ui.label(w);}
 ui.weak("PWG uses linear blending. Compare with the embedded composite if appearance is critical.");
 if *place{
 let ok=d.width==self.doc.width&&d.height==self.doc.height;
 if !ok{ui.label("Placement needs a matching canvas.");}
 if ui.add_enabled(ok,Button::new("Add layers in current color space")).clicked(){command="place"}
 }
 if ui.button("Open as new artwork").clicked(){command="open"}
 if original.is_some()&&ui.button("Use flattened composite instead").clicked(){command="composite"}
 ui.separator();for l in d.layers.iter().rev(){ui.label(format!("{}   {}    ·    {:.0}%",if l.visible{"●"}else{"○"},l.name,100.*l.style.opacity));}
 }
 Fallback(_,_,e)=>{ui.label(e.as_str());if ui.button("Try flattened composite").clicked(){command="fallback"}}
 Export(f,p,wiggle)=>{
 ui.strong("One frame   ·   RGB 8-bit   ·   New file");
 ui.label("Paths, text and motion become pixels within their layers. Shared backgrounds are included. Keep the PWG for editing and animation.");if self.doc.layers.iter().any(|l|l.style.solo){ui.label("Isolation is active. Other layers will be hidden.");}
 ui.add(egui::Slider::new(f,1..=self.doc.authored_count()).text("Authored frame"));
 ui.add(egui::Slider::new(p,1..=self.doc.frames).text("Motion pose"));
 ui.checkbox(wiggle,"Include wiggle");
 ui.weak("Blend appearance may vary between editors. Guides and annotations stay in PWG.");
 if ui.button("Save PSD copy…").clicked(){command="save"}
 }
 Notice(e)=>{ui.label(e.as_str());if ui.button("Close").clicked(){keep=false}}
 _=>{}
 }
 });
 });
        if let Some(w) = area {
            let r = w.response.rect;
            self.guard(ctx, r, false);
            if manager
                && body.is_finite()
                && body.y > 0.
                && ctx.input(|i| i.pointer.primary_released())
                && ctx
                    .pointer_interact_pos()
                    .is_some_and(|p| r.expand(12.).contains(p))
            {
                self.ws.prefs.organizer = Some([r.left(), r.top(), body.x, body.y]);
            }
        }
        if !open || !keep {
            return;
        }
        match (command, page) {
            ("import", Review(rows)) => self.ws.transfer.import(&self.ws.book, rows),
            ("organize", _) => self.organize(),
            ("pick", _) => self.exchange_action("brushfiles"),
            ("composite", Layers(_, place, _, Some(path))) => self.read_psd(path, place, true),
            ("open", Layers(o, _, name, _)) => {
                self.ws.transfer.ready = Some((o, name));
                self.request_change(Intent::Psd)
            }
            ("place", Layers(mut o, ..)) => {
                let space = self.doc.working_space;
                self.ws.transfer.start(move |j| {
                    j.check()?;
                    o.doc.change_profile(space, true, 0)?;
                    j.check()?;
                    Ok(Placed(o.doc))
                })
            }
            ("fallback", Fallback(p, place, _)) => self.read_psd(p, place, true),
            ("save", Export(f, p, w)) => {
                if let Err(e) = self.output_psd(f, p, w) {
                    self.ws.transfer.panel = Some(Notice(e))
                }
            }
            ("move" | "rename" | "delete" | "copy", Manage(m)) => {
                self.ws.transfer.stage(&self.ws.book, move |s| {
                    let mut removed = Keys::new();
                    let mut ids: Vec<_> = m.selected.into_iter().collect();
                    if command == "delete" {
                        removed.extend(ids.drain(..));
                        s.custom.retain(|b| !removed.contains(&b.id));
                        s.order.retain(|k| !removed.contains(k));
                        s.sizes.retain(|k, _| !removed.contains(k));
                    } else if command == "copy" {
                        let mut copy = s
                            .custom
                            .iter()
                            .find(|b| b.id == ids[0])
                            .ok_or("Select a preset")?
                            .clone();
                        copy.id = fresh_id();
                        copy.name = format!("{} copy", short_label(&copy.name, 32));
                        if let Some(v) = &mut copy.source {
                            Arc::make_mut(v).variant = true
                        }
                        ids = vec![copy.id.clone()];
                        s.order.insert(0, copy.id.clone());
                        s.custom.push(copy);
                    } else {
                        for b in &mut s.custom {
                            if ids.binary_search(&b.id).is_ok() {
                                if command == "rename" {
                                    b.name = m.name.clone()
                                } else {
                                    b.category = m.category.clone()
                                }
                                if !b.valid() {
                                    return Err("Invalid brush name or category".into());
                                }
                            }
                        }
                    }
                    Ok((ids, removed, "Library updated".into()))
                })
            }
            (_, v) => self.ws.transfer.panel = Some(v),
        }
    }
    fn organizer(&mut self, ui: &mut Ui, m: &mut Organizer) -> &'static str {
        let mut op = "";
        let c = self.ws.colors;
        ui.horizontal(|ui| {
            if ui.button("Import Brushes…").clicked() {
                op = "pick"
            }
            field(
                ui,
                &mut m.filter,
                "Brush, category or set",
                (ui.available_width() - 12.).max(124.),
                false,
            );
        });
        let q = m.filter.to_lowercase();
        let ids: Vec<_> = self
            .ws
            .book
            .list
            .iter()
            .enumerate()
            .skip(self.ws.book.builtins)
            .filter(|(_, b)| {
                q.is_empty()
                    || format!(
                        "{} {} {}",
                        b.name,
                        b.category,
                        b.source.as_ref().map_or("", |s| &s.set)
                    )
                    .to_lowercase()
                    .contains(&q)
            })
            .map(|(i, _)| i)
            .collect();
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(c.accent, format!("{} selected", m.selected.len()));
            if ui.button("Select results").clicked() {
                m.selected
                    .extend(ids.iter().map(|i| self.ws.book.list[*i].id.clone()));
                m.confirm = false;
                if let Some(b) = m.selected.first().and_then(|k| self.ws.book.find(k)) {
                    m.name = self.ws.book.list[b].name.clone()
                }
            }
            if ui.button("Clear").clicked() {
                m.selected.clear();
                m.confirm = false
            }
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height((ui.available_height() - if m.confirm { 164. } else { 106. }).max(52.))
            .show_rows(ui, ROW, ids.len(), |ui, r| {
                for j in r {
                    let i = ids[j];
                    let b = &self.ws.book.list[i];
                    let mut on = m.selected.contains(&b.id);
                    ui.horizontal(|ui| {
                        let changed = ui.checkbox(&mut on, "").changed();
                        let row =
                            self.ws
                                .brush_row(ui, i, (ui.available_width() - 126.).max(156.), on);
                        if row.clicked() {
                            on = !on
                        }
                        if changed || row.clicked() {
                            m.confirm = false;
                            if on {
                                m.selected.insert(b.id.clone());
                            } else {
                                m.selected.remove(&b.id);
                            }
                            if let Some(idx) =
                                m.selected.first().and_then(|id| self.ws.book.find(id))
                            {
                                let b = &self.ws.book.list[idx];
                                m.name = b.name.clone();
                                m.category = b.category.clone();
                            }
                        }
                        ui.weak(short_label(&b.category, 15));
                    });
                }
            });
        ui.separator();
        if m.selected.is_empty() {
            ui.weak("Select custom brushes to organize them.");
            return op;
        }
        if m.selected.len() == 1 {
            ui.horizontal_wrapped(|ui| {
                field(ui, &mut m.name, "Brush name", 176., false);
                if ui
                    .add_enabled(legal_name(&m.name), Button::new("Rename"))
                    .clicked()
                {
                    op = "rename"
                }
                if ui.button("Duplicate").clicked() {
                    op = "copy"
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            field(ui, &mut m.category, "Category", 176., false);
            if ui
                .add_enabled(legal_name(&m.category), Button::new("Move to category"))
                .clicked()
            {
                op = "move"
            }
            if ui.button("Delete…").clicked() {
                m.confirm = true
            }
        });
        if m.confirm {
            ui.horizontal_wrapped(|ui| {
                ui.label("Remove presets and loadout links? Strokes stay editable.");
                if ui.button("Delete").clicked() {
                    op = "delete"
                }
                if ui.button("Cancel").clicked() {
                    m.confirm = false
                }
            });
        }
        op
    }

}
