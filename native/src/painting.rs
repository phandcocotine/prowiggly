use prowiggly_engine::tools::{self as art, Effect, Mask, Pt, ResultT, Surface, TypeLayer, Warp};
const TOOL_LIST: [(&str, &str); 12] = [
    ("selectarea", "Selection"),
    ("warp", "Transform"),
    ("bucket", "Fill"),
    ("gradient", "Gradient"),
    ("shapes", "Shapes"),
    ("smudge", "Smudge"),
    ("liquify", "Liquify"),
    ("adjust", "Adjust"),
    ("letter", "Text"),
    ("assistpaint", "Assist"),
    ("canvasedit", "Canvas"),
    ("times", "Frames"),
];
const EXTRA: [(&str, &str); 15] = [
    ("toolbox", "Tool Shelf"),
    ("selectall", "Select all"),
    ("deselect", "Deselect"),
    ("inverse", "Invert selection"),
    ("copyarea", "Copy pixels"),
    ("copyvisible", "Copy merged"),
    ("cutarea", "Cut pixels"),
    ("pastearea", "Paste pixels"),
    ("duparea", "Duplicate selection"),
    ("reference", "Reference image"),
    ("artapply", "Apply preview"),
    ("artreset", "Reset preview"),
    ("rasterize", "Rasterize current layer"),
    ("quickshape", "QuickShape hold"),
    ("setref", "Set fill reference"),
];
fn tool_id(id: &str) -> bool {
    id == "toolwheel" || TOOL_LIST.iter().chain(&EXTRA).any(|p| p.0 == id)
}
#[derive(Debug, Clone, PartialEq)]
struct Params {
    tool: &'static str,
    mode: usize,
    source: usize,
    reference: u64,
    tol: u8,
    gap: i32,
    expand: i32,
    aa: bool,
    connected: bool,
    multi: bool,
    first: usize,
    last: usize,
    warp: Warp,
    lock: bool,
    snap: bool,
    shape: usize,
    fill: bool,
    line: bool,
    width: f32,
    radius: f32,
    sides: usize,
    fill_color: [u8; 3],
    stops: Vec<(f32, [u8; 3], f32)>,
    strength: f32,
    fx: Effect,
    text: TypeLayer,
    existing: bool,
    size: [u32; 2],
    anchor: usize,
    dpi: f32,
    new_layer: bool,
    pose: u32,
}
impl Default for Params {
    fn default() -> Self {
        Self {
            tool: "",
            mode: 0,
            source: 0,
            reference: 0,
            tol: 18,
            gap: 0,
            expand: 0,
            aa: true,
            connected: true,
            multi: false,
            first: 0,
            last: 0,
            warp: Warp::new([[0.; 2], [1.; 2]]),
            lock: true,
            snap: true,
            shape: 1,
            fill: false,
            line: true,
            width: 10.,
            radius: 24.,
            sides: 5,
            fill_color: [255, 180, 90],
            stops: vec![(0., [26, 36, 78], 1.), (1., [251, 154, 86], 1.)],
            strength: 0.6,
            fx: Effect::new(0),
            text: Default::default(),
            existing: false,
            size: [0; 2],
            anchor: 4,
            dpi: 300.,
            new_layer: false,
            pose: 0,
        }
    }
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Assist {
    density: usize,
    grid: bool,
    step: u32,
    snap: bool,
    sym: usize,
    rays: usize,
    show: bool,
    persp: usize,
    vanish: Vec<Pt>,
    constrain: bool,
    quick: bool,
}
impl Assist {
    fn map(&self, p: Pt, start: Option<Pt>) -> Pt {
        if self.constrain
            && self.persp > 0
            && let Some(a) = start
        {
            return art::guide(a, p, &self.vanish[..self.persp]);
        }
        if self.snap {
            let step = self.step.max(4) as f32;
            return p.map(|x| (x / step).round() * step);
        }
        p
    }
}
struct RefImage {
    image: prowiggly_engine::Picture,
    tex: egui::TextureHandle,
    zoom: f32,
    pan: Vec2,
    palette: Vec<[u8; 3]>,
}
type Outcome = ResultT<(Document, u64)>;
#[derive(Default)]
pub(super) struct Kit {
    vec_edit: VecEdit,
    open: bool,
    p: Params,
    pub(super) assist: Assist,
    direct: Direct,
    shelf: ShelfState,
    mask: Option<Arc<Mask>>,
    mask_tex: Option<egui::TextureHandle>,
    overlay: bool,
    hide: bool,
    combine: usize,
    feather: usize,
    morph: i32,
    clipboard: Option<Surface>,
    reference: Option<RefImage>,
    fonts: Vec<String>,
    font_query: String,
    path: Vec<Sample>,
    paths: Vec<Vec<Sample>>,
    drag: Option<usize>,
    start: Pt,
    preview: Option<(Document, u64)>,
    error: String,
    requested: bool,
    generation: u64,
    job: Option<(u64, std::sync::mpsc::Receiver<Outcome>)>,
    automatic: bool,
    origin: Option<(u64, usize, u64)>,
    confirm: bool,
    drop: bool,
    hold: Option<Instant>,
    held: bool,
    range: Option<(usize, usize)>,
    next: bool,
    ghost: Option<(usize, u64, egui::TextureHandle)>,
    search: String,
    recipe: Option<(Arc<Recipe>, Arc<Recipe>)>,
    history_dpi: BTreeMap<u64, Option<f32>>,
}
impl Kit {
    fn reset(&mut self) {
        self.vec_edit.cancel();
        self.direct.clear();
        self.held = false;
        self.generation += 1;
        self.preview = None;
        self.requested = false;
        self.automatic = false;
        self.error.clear();
        self.confirm = false;
        self.path.clear();
        self.paths.clear();
        self.drag = None;
        self.origin = None;
    }
    fn set_mask(&mut self, m: Option<Mask>) {
        self.mask = m.map(Arc::new);
        self.direct.feather_base = self.mask.clone();
        if self.direct.tint == 0 {
            self.direct.tint = 32;
        }
        self.mask_tex = None;
        self.direct.edges.clear();
        self.recipe = None;
        self.hide = false
    }
    fn area(&self, d: &Document) -> [Pt; 2] {
        self.mask
            .as_ref()
            .and_then(|m| m.region())
            .unwrap_or([[0.; 2], [d.width as f32, d.height as f32]])
    }
    fn request(&mut self) {
        self.generation += 1;
        self.requested = true;
        self.error.clear()
    }
    fn pointer_tool(&self) -> bool {
        matches!(
            self.p.tool,
            "vector"
                | "bucket"
                | "gradient"
                | "selectarea"
                | "warp"
                | "shapes"
                | "smudge"
                | "liquify"
                | "letter"
                | "canvasedit"
                | "adjust"
        )
    }
}
fn dot(x: Pt, t: u32) -> Sample {
    Sample {
        x: x[0],
        y: x[1],
        pressure: 1.,
        time: t,
    }
}
fn pt(s: &Sample) -> Pt {
    [s.x, s.y]
}
fn rgba(ink: super::Brush) -> [u8; 3] {
    ink.color.map(|c| (255. * c).round() as u8)
}
struct Task {
    p: Params,
    ids: Vec<u64>,
    mask: Option<Arc<Mask>>,
    paths: Vec<Vec<Sample>>,
    ink: super::Brush,
    recipe: Arc<Recipe>,
    wig: Option<BrushVariation>,
    seed: u32,
    restore: Option<(Document, u64)>,
}
impl Task {
    fn apply(self, mut d: Document, mut id: u64) -> Outcome {
        let p = &self.p;
        let f = d.selected_frame();
        let (w, h) = (d.width, d.height);
        let m = self.mask.as_deref();
        let path = self.paths.last().map(Vec::as_slice).unwrap_or_default();
        let (a, b) = (
            path.first().map(pt).unwrap_or_default(),
            path.last().map(pt).unwrap_or_default(),
        );
        let ink = art::color(rgba(self.ink), self.ink.opacity);
        if p.tool == "canvasedit" {
            let [mut nw, mut nh] = p.size;
            let mut shift = [
                (nw as f32 - w as f32) * (p.anchor % 3) as f32 / 2.,
                (nh as f32 - h as f32) * (p.anchor / 3) as f32 / 2.,
            ]
            .map(f32::round);
            if p.mode == 2 {
                let [lo, hi] = m
                    .and_then(Mask::region)
                    .ok_or("Select a crop region first")?;
                nw = (hi[0] - lo[0]) as u32;
                nh = (hi[1] - lo[1]) as u32;
                shift = lo.map(|v| -v);
            }
            d.canvas_edit(nw, nh, shift, p.mode == 1, p.warp.filter)?;
            return Ok((d, id));
        }
        if p.tool == "letter" {
            let s = lettering::render(&p.text, w, h)?;
            if !p.existing {
                id = d.add_layer(LayerKind::Raster)?;
                d.rename(id, "Text")?
            }
            d.write_type(id, p.text.clone(), &s)?;
            return Ok((d, id));
        }
        let range = if p.multi { p.first..=p.last } else { f..=f };
        let src = match p.source {
            1 => 0,
            2 => p.reference,
            _ => id,
        };
        if p.source == 2 && src == 0 && p.tool == "bucket" {
            return Err("Choose a reference layer first".into());
        }
        if p.new_layer && matches!(p.tool, "bucket" | "gradient" | "shapes") {
            id = d.add_layer(LayerKind::Raster)?;
        }
        let mut shared = Vec::new();
        for frame in range {
            d.select_frame(frame);
            let targets = if p.tool == "warp" {
                self.ids.clone()
            } else {
                vec![id]
            };
            for lid in targets {
                if d.editing_layers()
                    .find(|l| l.id == lid)
                    .is_some_and(|l| l.shared)
                {
                    if shared.contains(&lid) {
                        continue;
                    }
                    shared.push(lid)
                }
                match p.tool {
                    "warp" => d.warp_layer(lid, &p.warp, m)?,
                    "bucket" => {
                        let area = d.pixels(src, p.pose)?.flood(
                            a,
                            p.tol,
                            p.connected,
                            p.gap,
                            p.expand,
                            p.aa,
                        );
                        d.edit_pixels(lid, m, |s| s.fill(&area, ink))?
                    }
                    "gradient" => {
                        let mut stops: Vec<_> = p
                            .stops
                            .iter()
                            .map(|&(v, c, o)| (v, art::color(c, o)))
                            .collect();
                        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
                        d.edit_pixels(lid, m, |s| s.gradient(a, b, p.mode == 1, &stops))?
                    }
                    "adjust" => d.edit_pixels(lid, m, |s| s.effect(&p.fx))?,
                    "shapes" => {
                        let points = art::shape_path(p.shape, a, b, p.radius, p.sides);
                        if p.fill && p.shape != 0 {
                            let area = Mask::shape(w, h, &points);
                            d.edit_pixels(lid, m, |s| {
                                s.fill(&area, art::color(p.fill_color, self.ink.opacity))
                            })?
                        }
                        if p.line || p.shape == 0 {
                            let mut brush = self.ink;
                            brush.radius = p.width / 2.;
                            brush.spacing = (self.ink.spacing * brush.radius / self.ink.radius)
                                .clamp(0.5, 128.);
                            let trace = points
                                .into_iter()
                                .enumerate()
                                .map(|(i, p)| dot(p, i as u32 * 10))
                                .collect();
                            d.paint_recipe(
                                lid,
                                trace,
                                brush,
                                self.recipe.clone(),
                                self.seed,
                                false,
                                self.wig,
                                0.,
                            )?;
                        }
                    }
                    "smudge" => {
                        let merged = if p.source == 1 {
                            Some(d.pixels(0, p.pose)?)
                        } else {
                            None
                        };
                        d.edit_pixels(lid, None, |s| {
                            for path in &self.paths {
                                let mut brush = self.ink;
                                brush.spacing = brush.spacing.max(brush.radius * 0.18);
                                let marks = prowiggly_engine::stamps(
                                    path,
                                    brush,
                                    self.recipe.clone(),
                                    self.seed,
                                    false,
                                );
                                s.smear(
                                    merged.as_ref(),
                                    &marks,
                                    p.strength * self.ink.opacity,
                                    p.mode == 1,
                                    m,
                                )
                            }
                        })?
                    }
                    "liquify" => d.edit_pixels(lid, None, |s| {
                        let original = self
                            .restore
                            .as_ref()
                            .and_then(|(d, id)| d.pixels(*id, p.pose).ok())
                            .unwrap_or_else(|| s.clone());
                        for path in &self.paths {
                            let kind = path[0].time as usize;
                            let points = path.iter().map(pt).collect::<Vec<_>>();
                            s.deform(&original, &points, kind, p.radius, p.strength, m)
                        }
                    })?,
                    _ => return Err("Choose an edit".into()),
                }
            }
        }
        d.select_frame(f);
        Ok((d, id))
    }
}

impl App {
    pub(super) fn selected_recipe(&mut self) -> Arc<Recipe> {
        let base = self.active_recipe();
        let Some(m) = &self.kit.mask else { return base };
        if let Some((old, clipped)) = &self.kit.recipe
            && Arc::ptr_eq(old, &base)
        {
            return clipped.clone();
        }
        let mut r = (*base).clone();
        r.clip = Some(m.clone());
        let r = Arc::new(r);
        self.kit.recipe = Some((base, r.clone()));
        r
    }
    fn identity(&self) -> (u64, usize, u64) {
        (
            self.doc.revision_number(),
            self.doc.selected_frame(),
            self.layer,
        )
    }
    fn stop_tool(&mut self) {
        self.finish_pending();
        self.kit.reset();
        self.kit.p.tool = "";
        self.kit.open = false;
        self.dirty = true;
    }
    fn start_tool(&mut self, key: &'static str) {
        self.stop_tool();
        self.play = false;
        self.ws.pick = false;
        self.leave_eraser();
        let area = self.kit.area(&self.doc);
        let f = self.doc.selected_frame();
        let text = self.drawing_layer().and_then(|l| l.text.clone());
        let k = &mut self.kit;
        k.open = true;
        let p = &mut k.p;
        p.tool = key;
        p.mode = 0;
        p.shape = 1;
        p.multi = false;
        p.first = f;
        p.last = f;
        p.new_layer = false;
        p.lock = key == "warp";
        p.pose = self.frame;
        p.warp = Warp::new(area);
        p.size = [self.doc.width, self.doc.height];
        p.dpi = self.notes.data.dpi.unwrap_or(300.);
        p.width = self.ink.radius * 2.;
        p.radius = if key == "liquify" { 60. } else { 22. };
        p.fx = Effect::new(0);
        k.direct.identity = Some((self.doc.revision_number(), f, self.layer));
        if key == "letter" {
            if k.fonts.is_empty() {
                k.fonts = lettering::fonts()
            }
            p.existing = text.is_some();
            p.text = text.unwrap_or_else(|| TypeLayer {
                color: rgba(self.ink),
                pos: [self.doc.width as f32 * 0.15, self.doc.height as f32 * 0.38],
                ..Default::default()
            });
            if !p.existing {
                p.text.body.clear();
            }
            if !k.fonts.contains(&p.text.family) {
                k.error = "Missing font. Saved pixels remain intact until you choose a replacement."
                    .into()
            }
        }
        if key == "assistpaint" && k.assist.vanish.is_empty() {
            let (w, h) = (self.doc.width as f32, self.doc.height as f32);
            k.assist.vanish = vec![[w / 2., h * 0.4], [w, h * 0.4], [w * 0.45, h]];
            k.assist.density = 6;
            k.assist.rays = 6;
            k.assist.step = 48;
            k.assist.show = true;
        }
    }
    fn commit_edit(&mut self, mut d: Document, id: u64) -> ResultT<()> {
        let k = &mut self.kit;
        let resize = k.p.tool == "canvasedit";
        let before = self.doc.content_id();
        d.select_frame(self.doc.selected_frame());
        let live = matches!(
            k.p.tool,
            "warp" | "adjust" | "gradient" | "shapes" | "liquify"
        );
        if live && k.direct.source.is_none() {
            k.direct.source = Some(Source {
                doc: self.doc.snapshot(),
                layer: self.layer,
                mask: k.mask.clone(),
                seed: self.seed.wrapping_sub(1),
            });
        }
        self.doc.install(d)?;
        if resize {
            k.history_dpi.insert(before, self.notes.data.dpi);
            self.notes.data.dpi = Some(k.p.dpi);
            self.notes.dpi_entry = k.p.dpi;
            k.history_dpi.insert(self.doc.content_id(), Some(k.p.dpi));
            k.set_mask(None);
            self.zoom = 1.;
            self.pan = Vec2::ZERO
        }
        if k.p.tool == "warp" {
            if let Some(src) = k.direct.source.as_ref().and_then(|s| s.mask.clone()) {
                let m = moved_mask(&src, &k.p.warp);
                k.direct.mask_log.insert(before, k.mask.clone());
                k.set_mask(Some(m));
                k.direct
                    .mask_log
                    .insert(self.doc.content_id(), k.mask.clone());
                while k.direct.mask_log.len() > 8 {
                    k.direct.mask_log.pop_first();
                }
            }
        }
        if k.p.tool == "letter" {
            k.p.existing = true;
        }
        if !matches!(k.p.tool, "shapes" | "gradient") {
            k.path.clear();
        }
        k.paths.clear();
        k.drag = None;
        k.direct.changed = false;
        k.direct.begin = None;
        k.origin = None;
        k.preview = None;
        k.automatic = false;
        k.requested = false;
        k.error.clear();
        self.select(id);
        self.refresh_selection();
        self.dirty = true;
        self.kit.direct.identity = Some(self.identity());
        if resize {
            self.stop_tool();
        }
        Ok(())
    }
    fn preview_job(&mut self, ctx: &Context) {
        if self.kit.origin.is_some_and(|i| i != self.identity()) {
            self.kit.reset();
            self.dirty = true;
            self.kit.error = "Artwork or editing scope changed. Preview cleared.".into()
        }
        if let Some((generation, recv)) = &self.kit.job {
            ctx.request_repaint_after(Duration::from_millis(12));
            let result = if self.kit.direct.blocking {
                Some(
                    recv.recv()
                        .unwrap_or_else(|_| Err("Preview worker stopped".into())),
                )
            } else {
                match recv.try_recv() {
                    Ok(v) => Some(v),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        Some(Err("Preview worker stopped".into()))
                    }
                    _ => None,
                }
            };
            if let Some(result) = result {
                let current = *generation == self.kit.generation;
                self.kit.job = None;
                // Superseded stages may never replace a newer preview.
                if current {
                    self.dirty = true;
                    match result {
                        Ok((d, id)) if self.kit.automatic => {
                            self.seed = self.seed.wrapping_add(1);
                            if let Err(e) = self.commit_edit(d, id) {
                                self.kit.automatic = false;
                                self.kit.error = e
                            }
                        }
                        Ok(v) => self.kit.preview = Some(v),
                        Err(e) => {
                            self.kit.preview = None;
                            self.status = e.clone();
                            self.kit.direct.changed = false;
                            self.kit.error = e;
                            self.kit.automatic = false
                        }
                    }
                }
            }
        }
        if self.kit.requested && self.kit.job.is_none() {
            self.kit.requested = false;
            self.kit.origin = Some(self.identity());
            let recipe = self.selected_recipe();
            let k = &self.kit;
            let mut paths = k.paths.clone();
            if !k.path.is_empty() {
                paths.push(k.path.clone())
            }
            if paths.is_empty()
                && matches!(
                    k.p.tool,
                    "gradient" | "bucket" | "shapes" | "smudge" | "liquify"
                )
            {
                self.kit.automatic = false;
                return;
            }
            let source = k.direct.source.as_ref();
            let restore = source
                .filter(|_| {
                    k.p.tool == "liquify"
                        && paths
                            .first()
                            .and_then(|p| p.first())
                            .is_some_and(|s| s.time == 5)
                })
                .map(|s| (s.doc.snapshot(), s.layer));
            let source = source.filter(|_| k.p.tool != "liquify");
            let task = Task {
                restore,
                p: k.p.clone(),
                ids: self.selected_layers(),
                mask: source.map_or_else(|| k.mask.clone(), |s| s.mask.clone()),
                paths,
                ink: self.ink,
                recipe,
                wig: self.animated_brush.then_some(self.variation),
                seed: source.map_or(self.seed, |s| s.seed),
            };
            let (tx, rx) = std::sync::mpsc::channel();
            let stage = source.map_or(&self.doc, |s| &s.doc).snapshot();
            let layer = source.map_or(self.layer, |s| s.layer);
            self.kit.job = Some((k.generation, rx));
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let t = Instant::now();
                let report =
                    task.p.tool == "warp" && std::env::var("PW_CAPTURE").as_deref() == Ok("tools");
                let result = task.apply(stage, layer);
                if report {
                    desktop::log(&format!(
                        "CPU mesh staging {:.2} ms",
                        t.elapsed().as_secs_f64() * 1000.
                    ))
                }
                let _ = tx.send(result);
                ctx.request_repaint()
            });
        }
    }
    fn art_command(&mut self, id: &'static str, ctx: &Context) {
        if let Err(e) = self.try_art(id, ctx) {
            self.kit.error = e.clone();
            self.status = e;
        }
    }
    fn try_art(&mut self, id: &'static str, ctx: &Context) -> ResultT<()> {
        let (w, h) = (self.doc.width, self.doc.height);
        if id != "artapply" && id != "toolbox" && id != "toolwheel" {
            self.finish_pending();
        }
        if TOOL_LIST.iter().any(|p| p.0 == id) {
            self.start_tool(id);
            return Ok(());
        }
        match id {
            "toolbox" => {
                self.ws.prefs.tools.expanded = !self.ws.prefs.tools.expanded;
                self.shelf_reset();
            }
            "toolwheel" => {
                self.open_wheel(ctx);
            }
            "artapply" => {
                if self.kit.p.tool == "canvasedit" {
                    self.kit.request();
                    self.kit.automatic = true
                } else if self.kit.requested || self.kit.job.is_some() {
                    self.kit.automatic = true
                } else if let Some((d, id)) = self.kit.preview.take() {
                    if Some(self.identity()) != self.kit.origin {
                        return Err("Artwork changed. Rebuild the preview.".into());
                    }
                    self.seed = self.seed.wrapping_add(1);
                    self.commit_edit(d, id)?;
                } else {
                    if self.kit.p.tool == "selectarea"
                        && self.kit.p.mode == 3
                        && self.kit.path.len() > 2
                    {
                        self.end_selection()?;
                    } else {
                        self.stop_tool();
                    }
                }
            }
            "artreset" => {
                let key = self.kit.p.tool;
                if let Some(s) = self.kit.direct.source.take() {
                    let orig = s.doc.snapshot();
                    let id = s.layer;
                    self.doc.install(orig)?;
                    self.kit.mask = s.mask;
                    self.kit.direct.feather_base = self.kit.mask.clone();
                    self.kit.recipe = None;
                    self.kit.mask_tex = None;
                    self.select(id);
                }
                self.start_tool(key)
            }
            "quickshape" => {
                self.kit.assist.quick = !self.kit.assist.quick;
                self.persist_guides();
            }
            "setref" => {
                self.kit.p.reference = self.layer;
                self.kit.p.source = 2;
                self.status = "Fill reference set".into()
            }
            "reference" => {
                #[cfg(target_os="ios")]
                crate::ipad::purpose("reference");
                if let Some(path) = desktop::choose(Picker::Image, Path::new(""), "")? {
                    let pic = media::load(&path)?;
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [pic.w as usize, pic.h as usize],
                        &pic.rgba,
                    );
                    let tex = ctx.load_texture("Reference", image, Default::default());
                    let palette = extract(&pic.rgba);
                    self.kit.reference = Some(RefImage {
                        image: pic,
                        tex,
                        zoom: 1.,
                        pan: Vec2::ZERO,
                        palette,
                    });
                }
            }
            "selectall" | "deselect" | "inverse" => {
                let mut m = self
                    .kit
                    .mask
                    .as_deref()
                    .cloned()
                    .unwrap_or_else(|| Mask::new(w, h, 0));
                if id == "inverse" {
                    m.invert()
                } else {
                    m.data.fill(255)
                }
                self.kit.reset();
                self.kit.set_mask((id != "deselect").then_some(m));
                if self.kit.p.tool == "warp" {
                    self.start_tool("warp");
                }
                self.dirty = true;
            }
            "rasterize" => {
                if !self.kit.confirm {
                    self.kit.confirm = true;
                    self.kit.open = true;
                    return Ok(());
                }
                let mut d = self.doc.snapshot();
                d.rasterize(self.layer, self.frame)?;
                self.doc.install(d)?;
                self.kit.reset();
                self.refresh_selection();
                self.dirty = true;
            }
            "copyarea" | "copyvisible" | "cutarea" | "duparea" | "pastearea" => {
                let mut d = self.doc.snapshot();
                let m = self.kit.mask.as_deref();
                if id != "pastearea" {
                    let s =
                        d.pixels(if id == "copyvisible" { 0 } else { self.layer }, self.frame)?;
                    self.kit.clipboard = Some(if let Some(m) = m { s.selected(m) } else { s });
                    self.status = "Copied current pose to the artwork clipboard".into();
                }
                let mut lid = self.layer;
                if id == "cutarea" {
                    if self.drawing_layer().is_some_and(|l| l.style.alpha) {
                        return Err("Release alpha lock to cut".into());
                    }
                    d.edit_pixels(lid, m, |s| s.px.fill([0; 4]))?
                } else if matches!(id, "duparea" | "pastearea") {
                    let src = self
                        .kit
                        .clipboard
                        .as_ref()
                        .ok_or("Copy some pixels first")?;
                    lid = d.add_layer(LayerKind::Raster)?;
                    d.edit_pixels(lid, None, |s| {
                        for y in 0..h.min(src.h) {
                            for x in 0..w.min(src.w) {
                                s.px[(y * w + x) as usize] = src.get(x as i32, y as i32)
                            }
                        }
                    })?;
                } else {
                    return Ok(());
                }
                self.doc.install(d)?;
                self.select(lid);
                self.kit.reset();
                self.dirty = true;
            }
            _ => (),
        }
        Ok(())
    }
}
fn extract(pixels: &[u8]) -> Vec<[u8; 3]> {
    let mut bins = BTreeMap::new();
    for p in pixels
        .chunks_exact(4)
        .step_by((pixels.len() / 100000).max(1))
    {
        if p[3] < 100 {
            continue;
        }
        let a = bins
            .entry([p[0] / 48, p[1] / 48, p[2] / 48])
            .or_insert((0u32, [0u32; 3]));
        a.0 += 1;
        for i in 0..3 {
            a.1[i] += p[i] as u32
        }
    }
    let mut v: Vec<_> = bins.values().copied().collect();
    v.sort_by_key(|v| std::cmp::Reverse(v.0));
    v.into_iter()
        .take(8)
        .map(|(n, c)| c.map(|v| (v / n) as u8))
        .collect()
}

impl Kit {
    pub(super) fn display(&self) -> Option<&Document> {
        if let Some(d) = &self.vec_edit.draft {
            return Some(d);
        }
        if self.direct.compare {
            return self.direct.source.as_ref().map(|s| &s.doc);
        }
        self.preview.as_ref().map(|p| &p.0)
    }
    fn shape_end(&self, mut b: Pt) -> Pt {
        if self.p.lock
            && self.p.shape != 0
            && let Some(a) = self.path.first().map(pt)
        {
            let r = (b[0] - a[0]).abs().max((b[1] - a[1]).abs());
            for k in 0..2 {
                b[k] = a[k] + r * (b[k] - a[k]).signum()
            }
        }
        b
    }
}
impl App {
    pub(super) fn playback_frame(&self) -> usize {
        let (a, b) = self
            .kit
            .range
            .filter(|&(a, b)| a <= b && b < self.doc.authored_count())
            .unwrap_or((0, self.doc.authored_count() - 1));
        let offset = if self.play_from > a && self.play_from <= b {
            self.doc.duration(a, self.play_from - 1)
        } else {
            0
        };
        self.doc.frame_at(
            a,
            b,
            offset + (self.clock.elapsed().as_secs_f64() * self.doc.authored_fps() as f64) as u32,
        )
    }
    pub(super) fn guide_sample(&self, mut s: Sample) -> Sample {
        [s.x, s.y] = self.kit.assist.map(pt(&s), self.pointer.first().map(pt));
        s
    }
    pub(super) fn arm_hold(&mut self) {
        self.kit.hold = Some(Instant::now())
    }
    pub(super) fn check_hold(&mut self, ctx: &Context) {
        if !self.kit.assist.quick || self.pointer.len() < 5 || self.erase {
            return;
        }
        let Some(t) = self.kit.hold else { return };
        if t.elapsed() < Duration::from_millis(650) {
            ctx.request_repaint_after(Duration::from_millis(32));
            return;
        }
        self.kit.hold = None;
        if let Some((shape, a, b, n)) =
            art::recognize(&self.pointer.iter().map(pt).collect::<Vec<_>>())
        {
            self.pointer.clear();
            self.start_tool("shapes");
            let k = &mut self.kit;
            k.p.shape = shape;
            k.p.sides = n.max(3);
            k.p.fill = false;
            k.p.line = true;
            k.p.lock = false;
            k.held = true;
            k.path = vec![dot(a, 0), dot(b, 10)];
            k.request();
            k.direct.changed = true;
            self.status = "QuickShape · drag handles to refine".into();
        }
    }
    fn mirrors(&self, samples: &[Sample]) -> Vec<Vec<Sample>> {
        let g = &self.kit.assist;
        let center = [self.doc.width as f32 / 2., self.doc.height as f32 / 2.];
        if g.sym == 0 {
            return vec![];
        }
        let mut paths = vec![Vec::new(); art::symmetry(center, center, g.sym, g.rays).len() - 1];
        for s in samples {
            for (line, [x, y]) in paths.iter_mut().zip(
                art::symmetry(pt(s), center, g.sym, g.rays)
                    .into_iter()
                    .skip(1),
            ) {
                line.push(Sample { x, y, ..*s })
            }
        }
        paths
    }
    pub(super) fn append_symmetry(
        &self,
        marks: &mut Vec<prowiggly_engine::Dab>,
        r: Arc<Recipe>,
        sample: FrameSample,
    ) {
        for line in self.mirrors(&self.pointer) {
            marks.extend(
                self.doc.recipe_preview(
                    &line,
                    self.ink,
                    r.clone(),
                    self.seed,
                    self.erase,
                    (self.animated_brush && !self.erase && self.doc.mask_target.is_none())
                        .then_some(self.variation),
                    sample,
                ),
            )
        }
    }
    pub(super) fn assisted_commit(
        &mut self,
        samples: &[Sample],
        r: Arc<Recipe>,
        seed: u32,
    ) -> bool {
        if self.kit.assist.sym == 0 {
            return false;
        }
        let mut d = self.doc.snapshot();
        d.mask_target = self.doc.mask_target;
        let wig = (self.animated_brush && !self.erase && d.mask_target.is_none())
            .then_some(self.variation);
        for line in std::iter::once(samples.to_vec()).chain(self.mirrors(samples)) {
            if let Err(e) = d.paint_recipe(
                self.layer,
                line,
                self.ink,
                r.clone(),
                seed,
                self.erase,
                wig,
                if wig.is_some() || self.erase {
                    0.
                } else {
                    self.boil
                },
            ) {
                self.status = e;
                self.dirty = true;
                return true;
            }
        }
        if let Err(e) = self.doc.install(d) {
            self.status = e
        }
        self.dirty = true;
        self.refresh_selection();
        true
    }
    fn end_selection(&mut self) -> ResultT<()> {
        let k = &mut self.kit;
        let (w, h) = (self.doc.width, self.doc.height);
        let a = pt(&k.path[0]);
        let b = pt(k.path.last().unwrap());
        let mut m = if k.p.mode == 4 {
            let src = match k.p.source {
                0 => self.layer,
                1 => 0,
                _ => k.p.reference,
            };
            if k.p.source == 2 && src == 0 {
                return Err("Set a reference layer first".into());
            }
            self.doc
                .pixels(src, k.p.pose)?
                .flood(a, k.p.tol, k.p.connected, k.p.gap, 0, k.p.aa)
        } else {
            let path = match k.p.mode {
                1 | 2 => art::shape_path(if k.p.mode == 1 { 1 } else { 3 }, a, b, 0., 4),
                _ => k.path.iter().map(pt).collect(),
            };
            Mask::shape(w, h, &path)
        };
        let base = if k.direct.modifier.unwrap_or(k.combine) == 0 {
            Some(Arc::new(m.clone()))
        } else {
            None
        };
        m.feather(k.feather);
        let combine = k.direct.modifier.take().unwrap_or(k.combine);
        if let Some(old) = &k.mask
            && combine != 0
        {
            let mut r = (**old).clone();
            r.combine(&m, combine);
            m = r
        }
        if m.region().is_some() || combine != 0 {
            k.set_mask(Some(m));
            if base.is_some() {
                k.direct.feather_base = base;
            }
        }
        k.drag = None;
        k.path.clear();
        Ok(())
    }
    pub(super) fn tool_events(
        &mut self,
        ui: &Ui,
        view: view::View,
        blocked: bool,
        input: &SensorFrame,
    ) -> bool {
        let ctx = ui.ctx();
        if self.kit.drop {
            let pos = ctx.pointer_interact_pos();
            if let Some(pos) = pos {
                ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Tooltip,
                    egui::Id::unique("drop"),
                ))
                .circle_filled(pos, 12., rgb(rgba(self.ink)));
            }
            if !ctx.input(|i| i.pointer.primary_down()) {
                self.kit.drop = false;
                if let Some(pos) = pos.filter(|&p| view.contains(p) && !blocked) {
                    self.start_tool("bucket");
                    self.kit.path = vec![dot(view.point(pos), 0)];
                    self.kit.automatic = true;
                    self.kit.request()
                }
            }
            return true;
        }
        if self.kit.shelf.wheel.is_some() {
            return true;
        }
        if self.kit.direct.suppress {
            self.kit.direct.suppress = ctx.input(|i| i.pointer.primary_down());
            return true;
        }
        if self.guide_input(ui, view, blocked) {
            return true;
        }
        if self.notes.active || self.ws.pick || self.ws.ctrl.pick || !self.kit.pointer_tool() {
            return false;
        }
        if self.kit.p.tool == "vector" {
            self.vector_events(ui, view, blocked, input);
            return true;
        }
        if self.kit.held {
            self.kit.held = ctx.input(|i| i.pointer.primary_down());
            return true;
        }
        if self.kit.automatic {
            if ctx.input(|i| i.pointer.primary_pressed()) {
                self.finish_pending();
            } else {
                return true;
            }
        }
        let tool = self.kit.p.tool;
        if matches!(tool, "canvasedit" | "adjust") {
            return true;
        }
        for ev in ui.input(|i| i.events.clone()) {
            let (pos, kind) = match ev {
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    ..
                } => (pos, if pressed { 0 } else { 2 }),
                Event::PointerMoved(p) => (p, 1),
                _ => continue,
            };
            let mut q = view.point(pos);
            let mods = if let Event::PointerButton { modifiers, .. } = ev {
                modifiers
            } else {
                ctx.input(|i| i.modifiers)
            };
            if kind == 0 {
                if blocked || !view.rect.contains(pos) || self.pending_paint.is_some() {
                    continue;
                }
                if !view.contains(pos)
                    && !matches!(tool, "warp" | "letter")
                    && !(matches!(tool, "gradient" | "shapes") && self.kit.path.len() == 2)
                {
                    continue;
                }
                // A new press can follow a completed gesture before its worker returns.
                if self.kit.editing() {
                    self.finish_pending();
                }
                if tool == "letter" {
                    if let Some(id) = ctx.memory(|m| m.focused()) {
                        ctx.memory_mut(|m| m.surrender_focus(id));
                    }
                    self.start_type_drag(
                        q,
                        view.scale,
                        ctx.input(|i| {
                            i.pointer
                                .button_double_clicked(egui::PointerButton::Primary)
                        }),
                    );
                    continue;
                }
            }
            let k = &mut self.kit;
            if kind == 0 {
                k.error.clear();
                k.start = q;
                k.drag = Some(0);
                if tool == "selectarea" && k.path.is_empty() {
                    k.direct.modifier = match (mods.shift, mods.ctrl) {
                        (true, true) => Some(3),
                        (true, false) => Some(1),
                        (false, true) => Some(2),
                        _ => None,
                    };
                }
                if tool != "selectarea" {
                    k.begin_interaction();
                }
                if tool == "warp" {
                    let w = &k.p.warp;
                    let hit = if w.mesh == 0 {
                        box_handles(corners(w.rect).map(|a| w.map(a, false)), view.scale)
                            .iter()
                            .position(|&a| art::dist(a, q) * view.scale < 13.)
                    } else {
                        w.nodes
                            .iter()
                            .position(|&n| art::dist(w.map(n, false), q) * view.scale < 13.)
                    };
                    k.drag = Some(hit.map_or(0, |i| i + 1));
                } else if tool == "selectarea" && k.p.mode == 3 {
                    k.drag = None;
                    let finish =
                        k.path.len() > 2 && art::dist(pt(&k.path[0]), q) * view.scale < 14.;
                    if !finish {
                        k.path.push(dot(q, 0))
                    } else if let Err(e) = self.end_selection() {
                        self.status = e;
                    }
                    continue;
                } else if matches!(tool, "shapes" | "gradient")
                    && k.path.len() == 2
                    && [0, 1]
                        .iter()
                        .any(|&i| art::dist(pt(&k.path[i]), q) * view.scale < 14.)
                {
                    k.drag = Some(
                        if art::dist(pt(&k.path[0]), q) < art::dist(pt(&k.path[1]), q) {
                            1
                        } else {
                            2
                        },
                    );
                } else if matches!(tool, "shapes" | "gradient")
                    && k.path.len() == 2
                    && art::dist(
                        [
                            (k.path[0].x + k.path[1].x) * 0.5,
                            (k.path[0].y + k.path[1].y) * 0.5,
                        ],
                        q,
                    ) * view.scale
                        < 18.
                {
                    k.drag = Some(3)
                } else {
                    if matches!(tool, "gradient" | "shapes") {
                        if !view.contains(pos) {
                            k.drag = None;
                            continue;
                        }
                        k.direct.source = None;
                        k.direct.identity = None;
                    }
                    k.path = vec![dot(
                        q,
                        if tool == "liquify" {
                            k.p.mode as u32
                        } else {
                            0
                        },
                    )];
                    k.path[0].pressure = input.pressure(pos, 0.85);
                    if tool == "bucket" {
                        k.automatic = true;
                        k.request();
                        k.drag = None;
                        return true;
                    }
                }
                continue;
            }
            let Some(drag) = k.drag else { continue };
            if kind == 2 {
                k.drag = None;
                if k.direct.changed && tool != "selectarea" {
                    k.automatic = true;
                }
            }
            if kind == 2 && q == k.start && matches!(tool, "letter" | "warp") && !k.direct.changed {
                if tool == "letter" && drag == 0 {
                    k.direct.focus_text = true;
                }
                k.direct.begin = None;
                continue;
            }
            match tool {
                "warp" => {
                    k.warp_drag(drag, q, view, mods.shift);
                    k.changed();
                }
                "letter" => {
                    k.type_drag(drag, q, view, mods.shift);
                    if !k.p.text.body.trim().is_empty() {
                        k.changed();
                    }
                }
                "selectarea" if k.p.mode == 3 => (),
                "selectarea" => {
                    if k.path.len() < 8192 {
                        k.path.push(dot(q, 0))
                    }
                    if kind == 2
                        && let Err(e) = self.end_selection()
                    {
                        self.status = e
                    }
                }
                "shapes" | "gradient" => {
                    if drag == 3 {
                        for s in &mut k.path {
                            s.x += q[0] - k.start[0];
                            s.y += q[1] - k.start[1]
                        }
                        k.start = q
                    } else if drag == 1 {
                        k.path[0] = dot(q, 0)
                    } else {
                        if tool == "shapes" {
                            q = k.shape_end(q)
                        }
                        k.path.truncate(1);
                        k.path.push(dot(q, 1));
                    }
                    k.changed()
                }
                "liquify" | "smudge" => {
                    if k.path.len() < 4096
                        && k.path.last().is_some_and(|p| art::dist(pt(p), q) > 1.)
                    {
                        let mut s = dot(q, k.path.len() as u32 * 8);
                        s.pressure = input.pressure(pos, 0.85);
                        k.path.push(s);
                        k.request()
                    }
                    if kind == 2 {
                        if k.path.len() > 1 {
                            k.paths.push(std::mem::take(&mut k.path));
                            k.automatic = true;
                            k.request()
                        } else {
                            k.path.clear()
                        }
                    }
                }
                _ => (),
            }
        }
        if self.kit.drag.is_none()
            && self.kit.direct.changed
            && !self.kit.held
            && ctx.input(|i| i.pointer.primary_released())
            && !ctx.text_edit_focused()
        {
            self.kit.automatic = true;
        }
        true
    }
}

impl Kit {
    pub(super) fn show_brush(&self) -> bool {
        !self.pointer_tool() || self.p.tool == "smudge"
    }
}
