use prowiggly_engine::{LINEAR_CURVE, Pattern, Recipe, input_pressure};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct BrushFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<Arc<BrushSource>>,
    schema: u8,
    id: String,
    name: String,
    category: String,
    radius: f32,
    opacity: f32,
    spacing: f32,
    recipe: Arc<Recipe>,
    wiggle: bool,
    motion: BrushVariation,
}
impl BrushFile {
    fn valid(&self) -> bool {
        self.schema == 1
            && self.source.as_ref().is_none_or(|s| {
                s.raw.len() <= 262144
                    && s.notes.len() < 4096
                    && s.set.len() < 256
                    && s.key.len() == 64
            })
            && valid_id(&self.id)
            && legal_name(&self.name)
            && legal_name(&self.category)
            && (1.0..=64.).contains(&self.radius)
            && (0.05..=1.).contains(&self.opacity)
            && (0.5..=128.).contains(&self.spacing)
            && self.recipe.clip.is_none()
            && self.recipe.valid()
            && (1..=64).contains(&self.motion.cycles)
            && self.motion.phase_degrees < 360
            && (0.0..=16.).contains(&self.motion.position)
    }
    fn ink(&self, color: [f32; 3]) -> super::Brush {
        super::Brush {
            radius: self.radius,
            spacing: self.spacing,
            opacity: self.opacity,
            color,
            dry: false,
        }
    }
    fn proof(&self) -> egui::ColorImage {
        let mut d = Document::new(212, 56);
        d.layers.truncate(1);
        let mut b = self.ink([1.; 3]);
        b.radius = b.radius.clamp(2.3, 14.);
        b.spacing = (self.spacing * b.radius / self.radius).max(0.6);
        let _ = d.paint_recipe(
            1,
            proof_path(212., 56.),
            b,
            self.recipe.clone(),
            72,
            false,
            None,
            0.,
        );
        egui::ColorImage::from_rgba_unmultiplied([212, 56], &d.render(0, true))
    }
}
fn proof_path(w: f32, h: f32) -> Vec<Sample> {
    (0..98)
        .map(|i| {
            let t = i as f32 / 97.;
            Sample {
                x: w * (0.07 + 0.86 * t),
                y: h * (0.5 + 0.23 * (t * 7. + 0.4).cos()),
                pressure: 0.13 + 0.87 * (t * std::f32::consts::PI).sin(),
                time: i * 5,
            }
        })
        .collect()
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|v| v.is_ascii_alphanumeric() || v == b'-' || v == b'_')
}
fn fresh_id() -> String {
    format!(
        "user-{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    )
}
fn factory() -> Vec<BrushFile> {
    let mut brushes = Vec::new();
    let mut add =
        |id: &str, name: &str, category: &str, radius, opacity, spacing, wiggle, recipe| {
            brushes.push(BrushFile {
                source: None,
                schema: 1,
                id: id.into(),
                name: name.into(),
                category: category.into(),
                radius,
                opacity,
                spacing,
                recipe: Arc::new(recipe),
                wiggle,
                motion: Default::default(),
            })
        };
    for Preset(id, name, size, opacity, dry, wiggle, spacing) in PRESETS {
        let mut r = Recipe::default();
        let category = match id {
            "pencil" => {
                r.depth = 0.87;
                r.scale = 1.;
                r.contrast = 1.6;
                r.flow = 0.82;
                r.jitter = 0.18;
                r.alpha_pressure = 0.8;
                r.tilt = 0.35;
                "Graphite"
            }
            "gouache" => {
                r.aspect = 0.62;
                r.square = true;
                r.angle = -26.;
                r.depth = 0.68;
                r.scale = 1.6;
                r.hardness = 0.83;
                r.buildup = 0.24;
                "Painting"
            }
            "round" => {
                r.hardness = 0.54;
                r.flow = 0.72;
                r.edge = 0.58;
                r.buildup = 0.3;
                r.depth = 0.24;
                "Washes"
            }
            "chalk" | "wig-dry" => {
                r.scale = 1.5;
                r.depth = 0.95;
                r.contrast = 2.2;
                r.aspect = 0.72;
                r.scatter = 0.07;
                r.hardness = 0.77;
                r.jitter = 0.16;
                "Charcoal"
            }
            "liner" | "wig-fine" => {
                r.size_pressure = 0.17;
                r.alpha_pressure = 0.;
                r.smoothing = 0.4;
                "Ink"
            }
            _ => {
                r.start = 0.08;
                r.end = 0.16;
                r.smoothing = 0.28;
                r.size_pressure = 0.92;
                "Ink"
            }
        };
        if dry {
            r.buildup = 0.22;
        }
        add(id, name, category, size, opacity, spacing, wiggle, r);
    }
    add(
        "reed",
        "Reed pen",
        "Ink",
        14.,
        1.,
        1.4,
        false,
        Recipe {
            aspect: 0.22,
            angle: -42.,
            square: true,
            streamline: 0.55,
            end: 0.1,
            ..Default::default()
        },
    );
    add(
        "glaze",
        "Flat gouache",
        "Painting",
        26.,
        0.94,
        3.,
        false,
        Recipe {
            square: true,
            aspect: 0.54,
            orient: true,
            depth: 0.36,
            scale: 1.,
            brightness: 0.036,
            angle: 12.,
            buildup: 0.18,
            ..Default::default()
        },
    );
    add(
        "felt",
        "Chisel felt",
        "Markers",
        17.,
        0.54,
        1.,
        false,
        Recipe {
            square: true,
            aspect: 0.36,
            angle: -38.,
            size_pressure: 0.16,
            alpha_pressure: 0.08,
            buildup: 0.,
            hardness: 0.94,
            ..Default::default()
        },
    );
    add(
        "haze",
        "Soft air",
        "Airbrush",
        44.,
        0.85,
        5.,
        false,
        Recipe {
            hardness: 0.,
            flow: 0.076,
            alpha_pressure: 0.86,
            size_pressure: 0.38,
            ..Default::default()
        },
    );
    add(
        "spores",
        "Fireflies",
        "Effects",
        6.,
        0.94,
        11.,
        false,
        Recipe {
            scatter: 1.,
            jitter: 0.86,
            count: 4,
            hue: 0.18,
            brightness: 0.33,
            opacity_jitter: 0.48,
            ..Default::default()
        },
    );
    add(
        "bloom",
        "Salt bloom",
        "Washes",
        31.,
        0.65,
        9.,
        false,
        Recipe {
            depth: 0.69,
            scale: 2.,
            edge: 0.84,
            hardness: 0.77,
            buildup: 0.14,
            jitter: 0.11,
            scatter: 0.035,
            alpha_pressure: 0.45,
            ..Default::default()
        },
    );
    add(
        "cinder",
        "Willow stick",
        "Charcoal",
        14.,
        0.83,
        2.5,
        false,
        Recipe {
            depth: 0.96,
            scale: 1.2,
            contrast: 2.4,
            hardness: 0.64,
            aspect: 0.55,
            angle: 48.,
            alpha_pressure: 0.9,
            tilt: 0.42,
            ..Default::default()
        },
    );
    brushes
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Shelf {
    schema: u8,
    custom: Vec<BrushFile>,
    order: Vec<String>,
    sizes: BTreeMap<String, Vec<f32>>,
    global: [f32; 5],
}
impl Default for Shelf {
    fn default() -> Self {
        Self {
            schema: 1,
            custom: vec![],
            order: vec![],
            sizes: Default::default(),
            global: LINEAR_CURVE,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Exchange {
    schema: u8,
    loadout: Option<Loadout>,
    brushes: Vec<BrushFile>,
}
struct Book {
    path: PathBuf,
    read_only: bool,
    list: Vec<BrushFile>,
    builtins: usize,
    shelf: Shelf,
    category: String,
    error: String,
    remove: Option<String>,
    changed: bool,
}
fn read_local<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    use std::io::Read;
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Choose a local file".into());
    }
    let mut data = vec![];
    file.take((16 << 20) + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > 16 << 20 {
        return Err("Brush file exceeds 16 MiB".into());
    }
    serde_json::from_slice(&data).map_err(|e| e.to_string())
}
fn write_local(path: &Path, value: &impl Serialize) -> Result<(), String> {
    use std::io::Write;
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    if bytes.len() > 16 << 20 {
        return Err("Brush file exceeds 16 MiB".into());
    }
    let tmp = path.with_extension(format!("{}.partial", fresh_id()));
    let mut out = fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    let result = out.write_all(&bytes).and_then(|_| out.sync_all());
    drop(out);
    result.and_then(|_| fs::rename(&tmp, path)).map_err(|e| {
        let _ = fs::remove_file(tmp);
        e.to_string()
    })
}
impl Default for Book {
    fn default() -> Self {
        Self::load(desktop::home().join("brushes.json"))
    }
}
impl Book {
    fn load(path: PathBuf) -> Self {
        let mut list = factory();
        let builtins = list.len();
        let mut error = String::new();
        let mut shelf = Shelf::default();
        if path.exists() {
            match bounded_read(&path, 384 << 20)
                .and_then(|v| serde_json::from_slice::<Shelf>(&v).map_err(msg))
            {
                Ok(s)
                    if s.schema == 1
                        && s.custom.len() <= 4096
                        && s.order.len() <= builtins + 4096
                        && s.order
                            .iter()
                            .collect::<std::collections::BTreeSet<_>>()
                            .len()
                            == s.order.len()
                        && s.custom
                            .iter()
                            .all(|p| p.valid() && p.id.starts_with("user-"))
                        && s.custom
                            .iter()
                            .map(|b| &b.id)
                            .collect::<std::collections::BTreeSet<_>>()
                            .len()
                            == s.custom.len()
                        && s.global.iter().all(|x| (0.0..=1.).contains(x))
                        && s.sizes
                            .values()
                            .all(|v| v.len() <= 8 && v.iter().all(|x| (1.0..=64.).contains(x))) =>
                {
                    shelf = s
                }
                _ => error = "Invalid local library. Original file retained.".into(),
            }
        }
        list.extend(shelf.custom.iter().cloned());
        let mut missing: Keys = list.iter().map(|p| p.id.clone()).collect();
        shelf.order.retain(|id| missing.remove(id));
        shelf.order.extend(
            list.iter()
                .filter(|b| missing.contains(&b.id))
                .map(|b| b.id.clone()),
        );
        Self {
            path,
            read_only: !error.is_empty(),
            list,
            builtins,
            shelf,
            category: "All".into(),
            error,
            remove: None,
            changed: true,
        }
    }
}
impl Book {
    fn find(&self, id: &str) -> Option<usize> {
        self.list.iter().position(|p| p.id == id)
    }
    fn save(&mut self) -> Result<(), String> {
        if self.read_only {
            return Err("Invalid local library. Original file retained.".into());
        }
        fs::create_dir_all(self.path.parent().unwrap()).map_err(|e| e.to_string())?;
        let mut shelf = self.shelf.clone();
        shelf.custom = self.list[self.builtins..].to_vec();
        Prepared::stage(&self.path, &shelf, &Default::default())?.commit(&self.path)?;
        self.shelf = shelf;
        Ok(())
    }
    fn store(&mut self) {
        if let Err(e) = self.save() {
            self.error = e
        }
    }
    fn upsert(&mut self, mut b: BrushFile, copy: bool) -> Result<usize, String> {
        if copy {
            b.id = fresh_id();
            if let Some(s) = &mut b.source {
                Arc::make_mut(s).variant = true;
            }
        }
        if !b.valid() {
            return Err("Check name, category and brush values".into());
        }
        let old = self.list.clone();
        let order = self.shelf.order.clone();
        let index = if let Some(i) = self.find(&b.id) {
            if i < self.builtins {
                return Err("Use Save As for a factory brush".into());
            }
            self.list[i] = b;
            i
        } else {
            if self.list.len() >= self.builtins + 4096 {
                return Err("Library full".into());
            }
            self.shelf.order.insert(0, b.id.clone());
            self.list.push(b);
            self.list.len() - 1
        };
        if let Err(e) = self.save() {
            self.list = old;
            self.shelf.order = order;
            return Err(e);
        }
        self.changed = true;
        Ok(index)
    }
    fn package(&self, id: usize, set: Option<Loadout>) -> Exchange {
        let brushes = if let Some(s) = &set {
            self.list
                .iter()
                .skip(self.builtins)
                .filter(|b| s.ids.contains(&b.id))
                .cloned()
                .collect()
        } else {
            vec![self.list[id].clone()]
        };
        Exchange {
            schema: 1,
            brushes,
            loadout: set,
        }
    }
    fn accept(&mut self, mut data: Exchange) -> Result<(Option<usize>, Option<Loadout>), String> {
        if data.schema != 1
            || data.brushes.len() > 160
            || data
                .brushes
                .iter()
                .map(|b| &b.id)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != data.brushes.len()
            || !data.brushes.iter().all(BrushFile::valid)
            || data.loadout.is_none() && data.brushes.len() != 1
            || data.loadout.as_ref().is_some_and(|l| {
                !legal_name(&l.name) || l.ids.len() > 160 || !l.ids.iter().all(|id| valid_id(id))
            })
        {
            return Err("Unsupported or invalid brush file".into());
        }
        let mut selected = None;
        let mut to_add = vec![];
        for mut b in data.brushes {
            if let Some(i) = self.find(&b.id) {
                if self.list[i] == b {
                    selected = Some(i);
                    continue;
                }
                let old = b.id.clone();
                b.id = fresh_id();
                if let Some(set) = &mut data.loadout {
                    for id in &mut set.ids {
                        if *id == old {
                            *id = b.id.clone()
                        }
                    }
                }
            }
            if !b.id.starts_with("user-") || to_add.iter().any(|x: &BrushFile| x.id == b.id) {
                return Err("Invalid or duplicate brush identifier".into());
            }
            selected = Some(self.list.len() + to_add.len());
            to_add.push(b)
        }
        let n = self.list.len();
        if n + to_add.len() > self.builtins + 4096 {
            return Err("Library full".into());
        }
        let order = self.shelf.order.len();
        for b in to_add {
            self.shelf.order.push(b.id.clone());
            self.list.push(b)
        }
        if let Err(e) = self.save() {
            self.list.truncate(n);
            self.shelf.order.truncate(order);
            return Err(e);
        }
        self.changed = true;
        Ok((selected, data.loadout))
    }
}

fn short_label(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    } else {
        s.into()
    }
}
pub(super) struct SensorFrame {
    points: Vec<(Pos2, Option<f32>, Option<[f32; 2]>)>,
    curve: [f32; 5],
    tilt: f32,
}
impl SensorFrame {
    pub(super) fn pressure(&self, pos: Pos2, base: f32) -> f32 {
        let (force, tilt) = self.raw(pos);
        input_pressure(force, base, tilt, self.curve, self.tilt)
    }
    fn raw(&self, pos: Pos2) -> (Option<f32>, Option<[f32; 2]>) {
        let (_, force, tilt) = self
            .points
            .iter()
            .min_by(|a, b| a.0.distance_sq(pos).total_cmp(&b.0.distance_sq(pos)))
            .filter(|p| p.0.distance_sq(pos) < 16.)
            .copied()
            .unwrap_or((pos, None, None));
        (force, tilt)
    }
    fn read(ui: &Ui, curve: [f32; 5], tilt: f32) -> Self {
        let points = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| {
                    let Event::Touch { id, pos, force, .. } = e else {
                        return None;
                    };
                    let mut force = *force;
                    let mut tilt = None;
                    #[cfg(windows)]
                    {
                        use windows_sys::Win32::UI::{Input::Pointer::*, WindowsAndMessaging::*};
                        let mut info = POINTER_PEN_INFO::default();
                        // Query only the current platform pointer, falling back to egui's reported force.
                        if unsafe { GetPointerPenInfo(id.0 as u32, &mut info) } != 0 {
                            if info.penMask & PEN_MASK_PRESSURE != 0 {
                                force = Some(info.pressure as f32 / 1024.)
                            }
                            if info.penMask & (PEN_MASK_TILT_X | PEN_MASK_TILT_Y) != 0 {
                                tilt = Some([info.tiltX as f32, info.tiltY as f32]);
                            }
                        }
                    }
                    #[cfg(target_os="ios")]
                    if let Some((p,t))=crate::ipad::pen_sample(id.0){
                        force=Some(p);tilt=Some(t);
                    }
                    Some((*pos, force, tilt))
                })
                .collect()
        });
        Self {
            points,
            curve,
            tilt,
        }
    }
}
impl Workspace {
    fn refresh_brush_images(&mut self, _: &Context) {
        self.previews = Default::default();
        self.book.changed = false;
    }
}
impl App {
    pub(super) fn active_recipe(&self) -> Arc<Recipe> {
        if self.erase {
            return self.ws.eraser_recipe.clone();
        }
        self.ws.book.list[self.ws.index].recipe.clone()
    }
    pub(super) fn brush_input(&self, ui: &Ui) -> SensorFrame {
        SensorFrame::read(ui, self.ws.book.shelf.global, self.active_recipe().tilt)
    }
    fn bookmark(&mut self) {
        let b = &mut self.ws.book;
        let id = b.list[self.ws.index].id.clone();
        let sizes = b.shelf.sizes.entry(id).or_default();
        if let Some(n) = sizes.iter().position(|v| *v == self.ink.radius) {
            sizes.remove(n);
        } else {
            sizes.insert(0, self.ink.radius);
            sizes.truncate(8);
        }
        b.store()
    }
    fn size_stops(&mut self, ui: &mut Ui) {
        let b = &self.ws.book;
        if let Some(sizes) = b.shelf.sizes.get(&b.list[self.ws.index].id).cloned() {
            ui.horizontal_wrapped(|ui| {
                for v in sizes {
                    if ui
                        .selectable_label(v == self.ink.radius, format!("{} px", v * 2.))
                        .clicked()
                    {
                        self.ink.radius = v;
                        self.remember();
                    }
                }
            });
        }
    }
    fn book_action(&mut self, key: &str, ctx: &Context) {
        let idx = self.ws.index;
        let b = self.ws.book.list[idx].clone();
        let result = (|| -> Result<(), String> {
            match key {
                "brushcopy" => {
                    let mut copy = b.clone();
                    copy.name = format!("{} copy", short_label(&b.name, 34));
                    let n = self.ws.book.upsert(copy, true)?;
                    self.select_preset(n);
                    self.ws.book.category = "All".into();
                    self.ws.filter = 0;
                    self.ws.search.clear();
                }
                "brushremove" => {
                    if idx < self.ws.book.builtins {
                        return Err("Duplicate a factory brush before editing".into());
                    }
                    self.ws.book.remove = Some(b.id.clone());
                    self.ws.prefs.panels[Library.slot().unwrap()].open = true;
                }
                "brushexport" | "setexport" => {
                    let set = key == "setexport";
                    let name = if set {
                        &self.ws.prefs.active_set().name
                    } else {
                        &b.name
                    };
                    let file = format!("{}.{}", name, if set { "pwset" } else { "pwbrush" });
                    if let Some(path) =
                        desktop::choose(Picker::Brush(set, true), Path::new(""), &file)?
                    {
                        let pack = self
                            .ws
                            .book
                            .package(idx, set.then(|| self.ws.prefs.active_set().clone()));
                        write_local(&path, &pack)?;
                        self.status = "Exported brush data".into();
                    }
                }
                "brushimport" | "setimport" => {
                    let set = key == "setimport";
                    if let Some(path) =
                        desktop::choose(Picker::Brush(set, false), Path::new(""), "")?
                    {
                        let data: Exchange = read_local(&path)?;
                        if data.loadout.is_some() != set {
                            return Err("Choose the matching brush or loadout format".into());
                        }
                        let (index, loadout) = self.ws.book.accept(data)?;
                        if let Some(mut l) = loadout {
                            let base = short_label(&l.name, 30);
                            let mut i = 2;
                            while self.ws.prefs.sets.iter().any(|s| s.name == l.name) {
                                l.name = format!("{base} {i}");
                                i += 1;
                            }
                            self.ws.prefs.active = self.ws.prefs.sets.len();
                            self.ws.prefs.sets.push(l);
                            self.ws.page = 0;
                        } else if let Some(n) = index {
                            self.select_preset(n);
                            self.ws.filter = 0;
                            self.ws.search.clear();
                            self.ws.book.category = "All".into();
                        }
                        self.status = "Imported brush data".into();
                    }
                }
                _ => return Err("Unknown preset action".into()),
            }
            Ok(())
        })();
        if self.ws.book.changed {
            self.ws.refresh_brush_images(ctx)
        }
        if !self.ws.book.read_only {
            self.ws.book.error.clear();
        }
        if let Err(e) = result {
            self.status = e.clone();
            self.ws.book.error = e;
        }
    }
    fn brush_library(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Import Brushes…").clicked() {
                self.run("brushfiles", ui.ctx())
            }
            if ui.button("Organize").clicked() {
                self.organize()
            }
        });
        if let Some(source) = &self.ws.book.list[self.ws.index].source {
            ui.collapsing(
                format!(
                    "{} · {}",
                    short_label(&source.set, 20),
                    if source.reset_textures {
                        "Approximation"
                    } else if source.partial {
                        "Partial"
                    } else {
                        "Mapped"
                    }
                ),
                |ui| {
                    ui.label(&source.notes);
                },
            );
        }
        let c = self.ws.colors;
        let w = ui.available_width();
        ui.horizontal(|ui| {
            field(ui, &mut self.ws.search, "Search brushes", w - 102., false);
            ui.menu_button("Manage", |ui| {
                for k in ["brushcopy", "brushimport", "brushexport", "brushremove"] {
                    if ui
                        .add_enabled(
                            k != "brushremove" || self.ws.index >= self.ws.book.builtins,
                            Button::new(self.ws.hint(k)),
                        )
                        .clicked()
                    {
                        self.book_action(k, ui.ctx());
                        ui.close()
                    }
                }
                for (label, up) in [("Move up", true), ("Move down", false)] {
                    if ui.button(label).clicked() {
                        let book = &mut self.ws.book;
                        let order = &mut book.shelf.order;
                        if let Some(j) =
                            order.iter().position(|s| s == &book.list[self.ws.index].id)
                        {
                            let to = if up {
                                j.saturating_sub(1)
                            } else {
                                (j + 1).min(order.len() - 1)
                            };
                            order.swap(j, to);
                            book.store()
                        }
                        ui.close()
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            let categories = self
                .ws
                .book
                .list
                .iter()
                .map(|b| b.category.clone())
                .collect::<std::collections::BTreeSet<_>>();
            egui::ComboBox::from_id_salt("brush collection")
                .selected_text(short_label(&self.ws.book.category, 14))
                .width(135.)
                .show_ui(ui, |ui| {
                    for name in std::iter::once("All".to_owned()).chain(categories) {
                        ui.selectable_value(&mut self.ws.book.category, name.clone(), name);
                    }
                });
            for (n, label) in [(1, "Recent"), (2, "Favorites")] {
                if ui.selectable_label(self.ws.filter == n, label).clicked() {
                    self.ws.filter = if self.ws.filter == n { 0 } else { n };
                }
            }
        });
        ui.horizontal(|ui| {
            if primary(ui, c, "Brush Studio", true) {
                self.open_editor()
            }
            if ui
                .selectable_label(self.erase, "Eraser")
                .on_hover_text("Erase with this brush tip")
                .clicked()
            {
                if self.erase {
                    self.leave_eraser()
                } else {
                    self.eraser()
                }
            }
            if ui.button("Loadouts").clicked() {
                self.switch(Loadouts)
            }
        });
        if !self.ws.book.error.is_empty() {
            ui.colored_label(c.accent, &self.ws.book.error);
        }
        if let Some(id) = self.ws.book.remove.clone() {
            if let Some(i) = self.ws.book.find(&id) {
                ui.label(format!(
                    "Delete {}? Existing strokes are preserved.",
                    self.ws.book.list[i].name
                ));
                ui.horizontal(|ui| {
                    if ui.button("Delete").clicked() {
                        let b = &mut self.ws.book;
                        let old = b.list.remove(i);
                        let order = b.shelf.order.clone();
                        b.shelf.order.retain(|key| key != &id);
                        if let Err(e) = b.save() {
                            b.list.insert(i, old);
                            b.shelf.order = order;
                            b.error = e;
                        } else {
                            self.ws.prefs.favorites.retain(|p| p != &id);
                            self.ws.prefs.recent.retain(|p| p != &id);
                            self.ws.prefs.settings.remove(&id);
                            for set in &mut self.ws.prefs.sets {
                                set.ids.retain(|p| p != &id)
                            }
                            self.ws.index = 0;
                            self.ws.previous = 1;
                            self.select_preset(0);
                            self.ws.refresh_brush_images(ui.ctx());
                        }
                        self.ws.book.remove = None;
                    }
                    if ui.button("Cancel").clicked() {
                        self.ws.book.remove = None
                    }
                });
            }
        }
        ui.separator();
        let ids = if self.ws.filter == 1 {
            self.ws.prefs.recent.clone()
        } else {
            self.ws.book.shelf.order.clone()
        };
        let query = self.ws.search.to_lowercase();
        let mut n = 0;
        ui.spacing_mut().item_spacing.y = 2.;
        let indices: std::collections::HashMap<_, _> = self
            .ws
            .book
            .list
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id.clone(), i))
            .collect();
        for id in ids {
            let Some(&i) = indices.get(&id) else {
                continue;
            };
            let p = &self.ws.book.list[i];
            let fav = self.ws.prefs.favorites.contains(&id);
            if self.ws.filter == 2 && !fav
                || self.ws.book.category != "All" && p.category != self.ws.book.category
                || !format!(
                    "{} {} {}",
                    p.name,
                    p.category,
                    p.source.as_ref().map_or("", |s| &s.set)
                )
                .to_lowercase()
                .contains(&query)
            {
                continue;
            }
            n += 1;
            if !ui.is_rect_visible(Rect::from_min_size(ui.next_widget_position(), vec2(w, ROW))) {
                ui.allocate_space(vec2(w, ROW));
                continue;
            }
            ui.push_id(&id, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    let row = self.ws.brush_row(ui, i, w - 86., i == self.ws.index);
                    if row.clicked() {
                        let erase = self.erase;
                        self.select_preset(i);
                        if erase {
                            self.eraser()
                        }
                    }
                    if row.double_clicked() {
                        self.open_editor()
                    }
                    if self.ws.icon(ui, 19, "", "Favorite", fav) {
                        if fav {
                            self.ws.prefs.favorites.retain(|s| s != &id)
                        } else {
                            self.ws.prefs.favorites.push(id.clone())
                        }
                    }
                    let added = self.ws.prefs.active_set().ids.contains(&id);
                    if self.ws.icon(
                        ui,
                        if added { 37 } else { 26 },
                        "",
                        if added {
                            "Remove from loadout"
                        } else {
                            "Add to loadout"
                        },
                        added,
                    ) {
                        if added {
                            self.ws.prefs.sets[self.ws.prefs.active]
                                .ids
                                .retain(|s| s != &id)
                        } else {
                            self.ws.prefs.add_brush(&id)
                        }
                    }
                })
            });
        }
        if n == 0 {
            ui.weak("No brushes match this category and search.");
        }
    }
}

// Take the strongest coverage along a pass so overlapping impressions
// keep a soft edge. Apply strength only once per gesture.
fn round_eraser(softness: f32) -> Arc<Recipe> {
    Arc::new(Recipe {
        size_pressure: 0.,
        alpha_pressure: 0.,
        buildup: 0.,
        hardness: 1. - softness.clamp(0., 1.),
        ..Recipe::default()
    })
}
