use super::*;

fn phone_layout()->bool{
    #[cfg(target_os="ios")]
    { crate::ipad_host::phone() }
    #[cfg(not(target_os="ios"))]
    { false }
}
use annotations::{Kind, Unit};
use egui::{Align2, Button, Context, FontId, Key, Stroke, Ui, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Panel {
    File,
    Library,
    Color,
    Layers,
    Brush,
    View,
    Settings,
    Timing,
    Loadouts,
    Measure,
    Keys,
}
use Panel::*;
include!("craft.rs");
include!("toolbar.rs");
include!("actions.rs");
include!("touch.rs");
include!("stack_ui.rs");
include!("publish_ui.rs");
include!("timelapse_ui.rs");
include!("preferences.rs");
include!("paper_ui.rs");
include!("documents.rs");
#[cfg(target_os="ios")]
include!("ipad_ui.rs");
include!("brush_book.rs");
include!("exchange.rs");
include!("procreate.rs");
include!("psd.rs");
include!("brush_studio.rs");
include!("painting.rs");
include!("direct.rs");
include!("vector_ui.rs");
include!("shelf.rs");
include!("tool_ui.rs");
impl Panel {
    fn title(self) -> &'static str {
        match self {
            File => "Document",
            Library => "Brush Library",
            Color => "Color",
            Layers => "Layers",
            Brush => "Brush settings",
            View => "Canvas",
            Settings => "Workspace",
            Timing => "Motion loop",
            Loadouts => "Brush Loadouts",
            Measure => "Measurements",
            Keys => "Keyboard shortcuts",
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub(super) struct Loadout {
    pub name: String,
    pub ids: Vec<String>,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Prefs {
    version: u8,
    pub opt: Options,
    pub record_lapse: bool,
    theme: usize,
    accent: Option<[u8; 3]>,
    surround: Option<[u8; 3]>,
    surface: Option<[u8; 3]>,
    left: bool,
    compact: bool,
    icons: bool,
    top: bool,
    reduce: bool,
    palette: Vec<[u8; 3]>,
    favorites: Vec<String>,
    recent: Vec<String>,
    settings: BTreeMap<String, [f32; 2]>,
    pub sets: Vec<Loadout>,
    pub active: usize,
    // Legacy preference. Brush loadouts now always open radially.
    radial: bool,
    pin: bool,
    sidebar: Option<[f32; 2]>,
    panels: [Placement; 3],
    shelf_mini: bool,
    tools: ToolShelf,
    vector_panel: VectorPanel,
    organizer: Option<[f32; 4]>,
    timeline_open: bool,
    last_color: Option<[u8; 3]>,
    eraser: Option<[f32; 2]>,
    eraser_softness: f32,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            version: 2,
            record_lapse: true,
            opt: Default::default(),
            theme: 1,
            accent: None,
            surround: None,
            surface: None,
            left: false,
            compact: false,
            icons: false,
            top: false,
            reduce: false,
            palette: vec![
                [28, 32, 47],
                [73, 87, 129],
                [42, 114, 163],
                [32, 166, 155],
                [151, 205, 187],
                [235, 232, 212],
                [255, 202, 99],
                [250, 119, 63],
                [206, 66, 74],
                [131, 70, 129],
                [88, 63, 173],
                [255, 255, 255],
            ],
            favorites: vec![],
            recent: vec![],
            settings: BTreeMap::new(),
            sets: vec![
                Loadout {
                    name: "Sketching".into(),
                    ids: ["pencil", "ink", "gouache", "liner"]
                        .map(String::from)
                        .to_vec(),
                },
                Loadout {
                    name: "Wiggly animation".into(),
                    ids: ["wig-ink", "wig-dry", "wig-fine"]
                        .map(String::from)
                        .to_vec(),
                },
            ],
            active: 0,
            radial: true,
            pin: false,
            sidebar: None,
            panels: Default::default(),
            shelf_mini: false,
            tools: ToolShelf::default(),
            vector_panel: Default::default(),
            organizer: None,
            timeline_open: false,
            last_color: None,
            eraser: None,
            eraser_softness: 0.,
        }
    }
}
impl Prefs {
    fn path() -> PathBuf {
        std::env::var_os("PROWIGGLY_PREFS")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let old = std::env::current_exe()
                    .unwrap_or_default()
                    .with_file_name("workspace-v1.json");
                // Keep existing portable preferences in place. New installs survive upgrades.
                if old.is_file() {
                    return old;
                }
                let root = desktop::home();
                let _ = std::fs::create_dir_all(&root);
                root.join("workspace-v1.json")
            })
    }
    pub fn read(path: &Path) -> Result<Self, String> {
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(Self::default());
        }
        if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > 1 << 20 {
            return Err("Settings too large".into());
        }
        let mut p: Self = serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        if p.version == 1 {
            p.version = 2;
        }
        p.radial = true;
        p.tools.clean();
        for map in std::iter::once(&mut p.opt.keys).chain(p.opt.maps.values_mut()) {
            for (id, key) in [("toolwheel", "T"), ("timeline", "F6")] {
                if !map.overrides.contains_key(id)
                    && map.overrides.values().flatten().any(|v| v == key)
                {
                    map.overrides.insert(id.into(), vec![]);
                }
            }
        }
        if p.version != 2
            || !p.valid_options()
            || p.theme > 3
            || p.active >= p.sets.len()
            || p.settings
                .values()
                .any(|[s, a]| !(1.0..=64.).contains(s) || !(0.05..=1.).contains(a))
        {
            return Err("Unsupported workspace settings".into());
        }
        Ok(p)
    }
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        if bytes.len() > 1 << 20 {
            return Err("Workspace settings too large".into());
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&tmp, bytes)
            .and_then(|_| std::fs::rename(&tmp, path))
            .map_err(|e| e.to_string())
    }
}
#[derive(Clone, Copy)]
pub struct Preset(
    pub &'static str,
    pub &'static str,
    pub f32,
    pub f32,
    pub bool,
    pub bool,
    pub f32,
);
pub const PRESETS: [Preset; 9] = [
    Preset("ink", "Studio ink", 9., 0.86, false, false, 3.),
    Preset("pencil", "Dry pencil", 2., 0.68, true, false, 1.),
    Preset("gouache", "Dry wash", 22., 0.57, true, false, 5.),
    Preset("liner", "Fine liner", 1.5, 1., false, false, 0.6),
    Preset("round", "Round wash", 32., 0.46, false, false, 7.),
    Preset("chalk", "Dry chalk", 12., 0.79, true, false, 3.),
    Preset("wig-ink", "Wiggle ink", 8., 0.9, false, true, 2.),
    Preset("wig-dry", "Wiggle chalk", 15., 0.74, true, true, 3.),
    Preset("wig-fine", "Wiggle line", 2., 1., false, true, 0.75),
];
#[cfg(test)]
pub fn preset(id: &str) -> Option<usize> {
    PRESETS.iter().position(|p| p.0 == id)
}
#[derive(Clone, Copy, Default)]
pub struct Colors {
    pub bar: Color32,
    pub surround: Color32,
    pub text: Color32,
    pub accent: Color32,
    pub selection: Color32,
    pub soft: Color32,
    panel: Color32,
    toolbar: Color32,
    icons: Color32,
    edge: Color32,
    alpha: f32,
}
pub fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}
fn ratio(a: Color32, b: Color32) -> f32 {
    let lum = |c: Color32| {
        let x = c
            .to_array()
            .map(|v| prowiggly_engine::linear(v as f32 / 255.));
        0.05 + 0.2126 * x[0] + 0.7152 * x[1] + 0.0722 * x[2]
    };
    let k = lum(a) / lum(b);
    k.max(1. / k)
}
impl Colors {
    fn new(p: &Prefs, light: bool) -> Self {
        let (bar, sur, accent) = match if p.theme == 3 {
            if light { 0 } else { 1 }
        } else {
            p.theme
        } {
            0 => ([250, 249, 246], [217, 217, 214], [158, 63, 24]),
            2 => ([25, 29, 46], [14, 16, 28], [177, 173, 255]),
            _ => ([38, 39, 44], [25, 26, 30], [255, 185, 131]),
        };
        let o = &p.opt;
        let bar = if o.contrast {
            Color32::BLACK
        } else {
            rgb(p.surface.unwrap_or(bar))
        };
        let fallback = if ratio(bar, Color32::WHITE) >= ratio(bar, Color32::BLACK) {
            Color32::WHITE
        } else {
            Color32::BLACK
        };
        let [panel, toolbar, text, icons, border, selection] =
            o.extra.map(|v| if o.contrast { None } else { v.map(rgb) });
        let text = text.filter(|v| ratio(*v, bar) >= 4.5).unwrap_or(fallback);
        let accent = if o.contrast {
            Color32::YELLOW
        } else {
            rgb(p.accent.unwrap_or(accent))
        };
        let accent = if ratio(accent, bar) < 4.5 {
            text
        } else {
            accent
        };
        let safe = |v: Color32| {
            if ratio(text, v) >= 4.5 && ratio(accent, v) >= 3. {
                v
            } else {
                bar
            }
        };
        let panel = safe(panel.unwrap_or(bar));
        let toolbar = safe(toolbar.unwrap_or(bar));
        let icons = icons
            .filter(|v| [bar, panel, toolbar].iter().all(|b| ratio(*v, *b) >= 3.))
            .unwrap_or(text);
        Self {
            bar,
            text,
            accent,
            panel,
            toolbar,
            icons,
            alpha: if o.opaque || o.contrast {
                1.
            } else {
                o.opacity as f32 / 100.
            },
            edge: border.unwrap_or_else(|| {
                if o.contrast {
                    text
                } else {
                    text.gamma_multiply(0.135)
                }
            }),
            surround: rgb(p.surround.unwrap_or(sur)),
            selection: safe(selection.unwrap_or_else(|| bar.lerp_to_gamma(accent, 0.21))),
            soft: safe(bar.lerp_to_gamma(text, if o.contrast { 0.16 } else { 0.075 })),
        }
    }
    fn style(self, s: &mut egui::Style, p: &Prefs) {
        s.animation_time = if p.reduce || p.opt.no_fx {
            0.
        } else {
            FEEDBACK
        };
        s.text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(BODY));
        s.text_styles.insert(egui::TextStyle::Button, semi(13.5));
        s.text_styles.insert(egui::TextStyle::Heading, semi(TITLE));
        s.text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(12.));
        s.spacing.window_margin = egui::Margin::same(12);
        s.spacing.interact_size = vec2(
            34.,
            if p.opt.large {
                44.
            } else if p.compact {
                26.
            } else {
                32.
            },
        );
        s.spacing.item_spacing = vec2(GAP, GAP);
        s.spacing.button_padding = vec2(10., 5.);
        s.spacing.slider_width = 135.;
        let v = &mut s.visuals;
        v.override_text_color = Some(self.text);
        v.panel_fill = self.bar;
        v.window_fill = self.panel.gamma_multiply(self.alpha);
        v.menu_corner_radius = 12.into();
        v.disabled_alpha = 0.70;
        v.extreme_bg_color = self.soft;
        v.window_corner_radius = 16.into();
        v.window_stroke = Stroke::NONE;
        v.window_shadow = egui::epaint::Shadow {
            offset: [0, 5],
            blur: 17,
            spread: 0,
            color: Color32::from_black_alpha(54),
        };
        v.selection.bg_fill = self.selection;
        v.selection.stroke = Stroke::new(1.8, self.accent);
        for (i, w) in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ]
        .into_iter()
        .enumerate()
        {
            w.corner_radius = 8.into();
            w.expansion = 0.;
            w.bg_stroke = Stroke::NONE;
            w.bg_fill = if i >= 2 { self.selection } else { self.soft };
            w.weak_bg_fill = if i == 4 { self.soft } else { w.bg_fill };
            w.fg_stroke = Stroke::new(1.5, if i >= 2 { self.accent } else { self.text });
            if i == 2 || i == 3 {
                w.bg_stroke = Stroke::new(1., self.accent.gamma_multiply(0.45))
            }
        }
    }
}
pub struct Workspace {
    replay: Replay,
    stack: StackUi,
    publish: Publication,
    pub ctrl: Controls,
    pub prefs: Prefs,
    storage: PathBuf,
    stored: Option<Prefs>,
    changed: Option<Instant>,
    pub colors: Colors,
    pub panel: Option<Panel>,
    pub focus: bool,
    pub timeline: bool,
    pub pick: bool,
    pub rot: f32,
    pub flip: bool,
    pub atlas: Option<egui::TextureHandle>,
    pub index: usize,
    previous: usize,
    transfer: Transfer,
    book: Book,
    eraser_recipe: Arc<Recipe>,
    editor: Option<BrushEditor>,
    search: String,
    loadout_search: Option<String>,
    filter: usize,
    pub sidebar: bool,
    pub wheel: Option<(Pos2, bool)>,
    page: usize,
    pub blocked: bool,
    pub footprint: bool,
    pub name: String,
    pub quad: Option<(view::View, wgpu::Buffer)>,
    pub notice: String,
    pub until: Instant,
    previews: std::cell::RefCell<PreviewCache>,
    pub pin_reset: bool,
    raise: Option<Panel>,
    last_wheel: Option<(Pos2, bool)>,
    disc: Option<egui::TextureHandle>,

    hue: f32,
    sat: f32,
    hex: String,
    pub layer_tiles: BTreeMap<u64, egui::TextureHandle>,
    pub layer_rev: Option<(u64, usize)>,
    layer_preview: Option<std::sync::mpsc::Receiver<(u64, egui::ColorImage)>>,
}
impl Default for Workspace {
    fn default() -> Self {
        let stored = Prefs::read(&Prefs::path()).ok();
        let prefs = stored.clone().unwrap_or_default();
        let eraser_recipe = round_eraser(prefs.eraser_softness);
        Self {
            replay: Default::default(),
            ctrl: Controls {
                canvas: true,
                previous: [1.; 3],
                ..Default::default()
            },
            storage: Prefs::path(),
            stack: Default::default(),
            publish: Default::default(),
            sidebar: false,
            prefs,
            stored,
            changed: None,
            colors: Colors::default(),
            panel: None,
            focus: false,
            timeline: false,
            pick: false,
            rot: 0.,
            flip: false,
            atlas: None,
            index: 0,
            transfer: Default::default(),
            book: Default::default(),
            eraser_recipe,
            editor: None,
            previous: 1,
            search: String::new(),
            loadout_search: None,
            filter: 0,
            wheel: None,
            page: 0,
            blocked: false,
            footprint: false,
            name: String::new(),
            quad: None,
            notice: String::new(),
            until: Instant::now(),
            previews: Default::default(),
            pin_reset: false,
            raise: None,
            last_wheel: None,
            disc: None,

            hue: 0.,
            sat: 0.,
            hex: String::new(),
            layer_tiles: BTreeMap::new(),
            layer_rev: None,
            layer_preview: None,
        }
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        self.persist(true);
    }
}
impl Workspace {
    #[cfg(test)]
    pub fn demo_prefs(&mut self, path: PathBuf) {
        self.storage = path;
        self.sidebar = false;
        self.prefs = Prefs::default();
        self.stored = Some(Prefs::default());
    }
    fn persist(&mut self, force: bool) {
        if self.stored.as_ref().is_some_and(|v| *v != self.prefs)
            && (force
                || self.changed.get_or_insert_with(Instant::now).elapsed()
                    > Duration::from_millis(400))
        {
            match self.prefs.write(&self.storage) {
                Ok(()) => self.stored = Some(self.prefs.clone()),
                Err(e) => {
                    eprintln!("Settings: {e}");
                    self.stored = None;
                }
            }
            self.changed = None;
        }
    }
    fn setup(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.persist(false);
        if self.changed.is_some() {
            ctx.request_repaint_after(Duration::from_millis(450));
        }
        if self.atlas.is_none() {
            let mut decoder = png::Decoder::new(std::io::Cursor::new(include_bytes!("art.png")))
                .read_info()
                .unwrap();
            let mut pixels = vec![0; decoder.output_buffer_size().unwrap()];
            let info = decoder.next_frame(&mut pixels).unwrap();
            self.atlas = Some(ctx.load_texture(
                "Tools",
                egui::ColorImage::from_rgba_unmultiplied(
                    [info.width as usize, info.height as usize],
                    &pixels,
                ),
                Default::default(),
            ));
        }
        if self.book.changed {
            self.refresh_brush_images(&ctx);
        }
        self.transition(&ctx, ctx.system_theme() == Some(egui::Theme::Light));
        self.colors.style(ui.style_mut(), &self.prefs);
        self.footprint = false;
        self.blocked = egui::Popup::is_any_open(&ctx);
    }
    fn draw(&self, p: &egui::Painter, index: usize, r: Rect, tint: Color32) {
        let x = (index % 40) as f32 * 96.;
        let tip = index >= 40;
        let uv = Rect::from_min_max(
            pos2(x / 3840., if tip { 96. / 272. } else { 0. }),
            pos2(
                (x + if tip { 72. } else { 96. }) / 3840.,
                if tip { 1. } else { 96. / 272. },
            ),
        );
        p.image(self.atlas.as_ref().unwrap().id(), r, uv, tint);
    }
    pub fn icon(&self, ui: &mut Ui, index: usize, label: &str, tip: &str, on: bool) -> bool {
        let h = if self.prefs.compact { 34. } else { 40. };
        let width = h + if label.is_empty() {
            0.
        } else {
            (if index == 0 { 22. } else { 12. }) + label.chars().count() as f32 * 7.
        };
        let r = ui
            .add_sized([width, h], Button::new("").frame(false))
            .on_hover_text(tip);
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, r.enabled(), on, tip));
        let c = self.colors;
        let p = ui.painter();
        let a = r.rect;
        self.feedback(ui, &r, on && !matches!(index, 19 | 37));
        let center = if label.is_empty() {
            a.center()
        } else {
            pos2(a.left() + 19., a.center().y)
        };
        let col = if on || index == 0 || index == 7 {
            c.accent
        } else {
            c.icons
        };
        self.draw(
            p,
            index,
            Rect::from_center_size(center, Vec2::splat(if index == 0 { 34. } else { GLYPH })),
            col,
        );
        if !label.is_empty() {
            p.text(
                center + vec2(if index == 0 { 25. } else { 18. }, 0.),
                Align2::LEFT_CENTER,
                label,
                semi(14.),
                if on { c.accent } else { c.text },
            );
        }
        if on && !matches!(index, 19 | 37) {
            p.rect_filled(
                Rect::from_center_size(a.center_bottom() - vec2(0., 2.), vec2(14., 2.)),
                1.,
                c.accent,
            );
        }
        r.clicked()
    }
}

impl App {
    pub fn switch(&mut self, p: Panel) {
        if p == Keys || p == Settings {
            self.ws.show_sheet(if p == Keys {
                SheetUi::Guide
            } else {
                SheetUi::Settings
            });
            return;
        }
        self.ws.wheel = None;
        if let Some(i) = p.slot() {
            self.ws.panel = None;
            if phone_layout(){
                let was_open=self.ws.prefs.panels[i].open && !self.ws.prefs.panels[i].mini;
                for panel in &mut self.ws.prefs.panels{panel.open=false}
                if was_open{return}
            }
            self.ws.prefs.panels[i].open = true;
            self.ws.prefs.panels[i].mini = false;
            self.ws.raise = Some(p);
        } else {
            self.ws.panel = if self.ws.panel == Some(p) {
                None
            } else {
                Some(p)
            };
        }
    }
    pub fn history(&mut self, redo: bool) {
        if self.notes.active {
            self.notes.history(redo);
            return;
        }
        self.finish_pending();
        let prior = self.doc.content_id();
        self.play = false;
        if redo {
            self.doc.redo();
        } else {
            self.doc.undo();
        }
        self.shown_frame = self.doc.selected_frame();
        self.restore_interaction(prior);
        if let Some(dpi) = self.kit.history_dpi.get(&self.doc.content_id()) {
            self.notes.data.dpi = *dpi;
            self.notes.dpi_entry = dpi.unwrap_or_default()
        }
        if self
            .kit
            .mask
            .as_ref()
            .is_some_and(|m| (m.w, m.h) != (self.doc.width, self.doc.height))
        {
            self.kit.set_mask(None)
        }
        self.refresh_selection();
        self.dirty = true;
    }
    pub fn select_preset(&mut self, i: usize) {
        if self.kit.pointer_tool() && !matches!(self.kit.p.tool, "smudge" | "shapes") {
            self.stop_tool();
        }
        let b = self.ws.book.list[i].clone();
        let (id, name, size, alpha, dry, wig, spacing) = (
            b.id.as_str(),
            b.name.as_str(),
            b.radius,
            b.opacity,
            false,
            b.wiggle,
            b.spacing,
        );
        self.variation = b.motion;
        self.leave_eraser();
        self.boil = 0.;
        let shared = self.drawing_layer().is_some_and(|l| l.shared);
        if self.ws.index != i {
            self.ws.previous = self.ws.index;
            self.ws.index = i;
        }
        let p = &mut self.ws.prefs;
        p.recent.retain(|v| v != id);
        p.recent.insert(0, id.into());
        p.recent.truncate(24);
        let [radius, opacity] = p.settings.get(id).copied().unwrap_or([size, alpha]);
        self.ink = super::Brush {
            dry,
            radius,
            opacity,
            spacing,
            color: self.ink.color,
        };
        self.animated_brush = wig && !shared;
        self.erase = false;
        self.ws.pick = false;
        self.ws.panel = None;
        self.ws.wheel = None;
        if !p.pin {
            self.ws.sidebar = false;
        }
        self.status = if wig && !self.animated_brush {
            "Shared background · static paint".into()
        } else if wig && self.variation.cycles * 3 > self.doc.frames {
            format!(
                "Wiggle requires {} frames. Reduce cycles or extend the loop.",
                self.variation.cycles * 3
            )
        } else {
            name.into()
        };
    }
    fn set_eraser_softness(&mut self, softness: f32) {
        self.ws.prefs.eraser_softness = softness.clamp(0., 1.);
        self.ws.eraser_recipe = round_eraser(self.ws.prefs.eraser_softness);
    }
    fn sync_eraser(&mut self) {
        self.ink.spacing = (self.ink.radius * 0.16).clamp(0.5, 6.);
        self.eraser_size = [self.ink.radius, self.ink.opacity];
        self.ws.prefs.eraser = Some(self.eraser_size);
    }
    pub fn eraser(&mut self) {
        if self.kit.pointer_tool() {
            self.stop_tool()
        }
        if self.erase {
            return;
        }
        self.brush_before_erase = Some((self.ink, self.animated_brush));
        self.ink.radius = self.eraser_size[0];
        self.ink.opacity = self.eraser_size[1];
        self.sync_eraser();
        self.ink.dry = false;
        self.erase = true;
        self.animated_brush = false;
        self.ws.pick = false;
    }
    pub fn leave_eraser(&mut self) {
        if let Some((mut b, wig)) = self.brush_before_erase.take() {
            self.eraser_size = [self.ink.radius, self.ink.opacity];
            b.color = self.ink.color;
            self.ink = b;
            self.animated_brush = wig && !self.drawing_layer().is_some_and(|l| l.shared);
        }
        self.erase = false;
    }

    fn paint_bar(&mut self, ui: &mut Ui) {
        let wide = ui.ctx().content_rect().width() >= 1016.;
        ui.spacing_mut().item_spacing.x = 4.;
        let c = self.ws.colors;
        let i = self.ws.index;
        let label = short_label(&self.ws.book.list[i].name, 13);
        let name = if self.erase { "Eraser" } else { label.as_str() };
        let r = ui
            .add_sized([115., 52.], Button::new("").frame(false))
            .on_hover_text(&self.ws.hint("library"));
        r.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                r.enabled(),
                format!("Brush Library · {name}"),
            )
        });
        let a = r.rect;
        if r.hovered() || r.has_focus() || self.ws.shown(Library) {
            ui.painter().rect_filled(a, 9., c.selection);
        }
        ui.painter().image(
            self.ws.preview(i, ui.ctx()),
            Rect::from_center_size(a.center() - vec2(7., 10.), vec2(81., 22.)),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            c.text,
        );
        ui.painter().text(
            a.center() + vec2(-6., 11.),
            Align2::CENTER_CENTER,
            name,
            FontId::proportional(13.),
            c.text,
        );
        self.ws.draw(
            ui.painter(),
            32,
            Rect::from_center_size(a.right_center() - vec2(10., 0.), Vec2::splat(14.)),
            c.text,
        );
        if r.clicked() {
            self.switch(Library)
        }
        if self.ws.icon(
            ui,
            18,
            "Loadouts",
            &self.ws.hint("load"),
            self.ws.panel == Some(Loadouts)
                || self.ws.sidebar
                || self.ws.wheel.is_some_and(|(_, b)| b),
        ) {
            self.run("load", ui.ctx())
        }
        if self.ws.icon(
            ui,
            13,
            "",
            &if self.erase {
                format!(
                    "Eraser size, strength and softness · {}",
                    self.ws.hint("brushes")
                )
            } else {
                self.ws.hint("brushes")
            },
            self.ws.shown(Brush),
        ) {
            self.switch(Brush)
        }
        if wide {
            ui.separator();
        }
        for (n, label, idx) in [
            (0, "Dry pencil", 1),
            (1, "Studio ink", 0),
            (2, "Dry wash", 2),
            (3, "Wiggle ink", 6),
            (4, &*self.ws.hint("erase"), 9),
        ] {
            let on = if n == 4 {
                self.erase
            } else {
                !self.erase
                    && if n == 3 {
                        self.animated_brush
                    } else {
                        i == idx && !self.animated_brush
                    }
            };
            if self.ws.prefs.icons {
                if self.ws.icon(ui, [4, 15, 16, 7, 17][n], "", label, on) {
                    if n == 4 {
                        self.eraser()
                    } else {
                        self.select_preset(idx)
                    }
                }
            } else {
                let r = ui
                    .add_sized(
                        [
                            if wide { 48. } else { 37. },
                            if self.ws.prefs.compact { 50. } else { 62. },
                        ],
                        Button::new("").frame(false),
                    )
                    .on_hover_text(label);
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
                let a = r.rect;
                let p = ui.painter_at(a);
                let active = self.ws.feedback(ui, &r, on);
                let hover = motion(ui.ctx(), r.id.with("lift"), r.hovered(), FEEDBACK);
                if on {
                    p.rect_stroke(
                        a.shrink(0.5),
                        10.,
                        Stroke::new(1., c.accent.gamma_multiply(0.55)),
                        egui::StrokeKind::Inside,
                    );
                }
                self.ws.draw(
                    &p,
                    40 + n,
                    Rect::from_center_size(
                        a.center()
                            + vec2(
                                0.,
                                18. - 9. * active - 3. * hover
                                    + if r.is_pointer_button_down_on() {
                                        3.
                                    } else {
                                        0.
                                    },
                            ),
                        vec2(34., 83.),
                    ),
                    Color32::WHITE,
                );
                if n == 3 {
                    p.circle_filled(a.right_top() + vec2(-9., 10.), 9., c.bar);
                    self.ws.draw(
                        &p,
                        7,
                        Rect::from_center_size(a.right_top() + vec2(-9., 10.), Vec2::splat(15.)),
                        c.accent,
                    );
                }
                if r.clicked() {
                    if n == 4 {
                        self.eraser()
                    } else {
                        self.select_preset(idx)
                    }
                }
            }
        }
        if wide {
            ui.separator();
        }
        let w = if wide { 150. } else { 115. };
        let prior = (self.ink.radius, self.ink.opacity);
        let mut diameter = self.ink.radius * 2.;
        let mut opacity = (self.ink.opacity * 100.).round();
        for (label, value, range, unit) in [
            ("Size", &mut diameter, 2.0..=128.0, " px"),
            (
                if self.erase { "Strength" } else { "Opacity" },
                &mut opacity,
                5.0..=100.0,
                "%",
            ),
        ] {
            if label != "Size" || !wide {
                ui.add_space(8.);
            }
            ui.allocate_ui_with_layout(
                vec2(w, 48.),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    if precision(ui, c, label, value, range, unit, 1.) && label == "Size" {
                        self.ws.footprint = true
                    }
                    ui.interact(
                        ui.min_rect(),
                        ui.scope_id().with("brush help"),
                        Sense::hover(),
                    )
                    .on_hover_text(if label == "Size" {
                        "On canvas · Ctrl + wheel or Ctrl + right drag. Use [ and ] for steps."
                    } else {
                        "On canvas · Ctrl + Shift + wheel adjusts opacity."
                    });
                },
            );
        }
        if diameter != prior.0 * 2. {
            self.ink.radius = diameter / 2.;
        }
        if opacity != (prior.1 * 100.).round() {
            self.ink.opacity = opacity / 100.;
        }
        if prior != (self.ink.radius, self.ink.opacity) {
            self.remember()
        }
        if self
            .ws
            .icon(ui, 14, "", &self.ws.hint("sample"), self.ws.pick)
        {
            self.ws.pick = !self.ws.pick;
        }
        let r = ui
            .add_sized(
                [42., 42.],
                Button::new("").frame(false).sense(Sense::click_and_drag()),
            )
            .on_hover_text("Color · drag onto canvas to fill");
        if r.drag_started() {
            self.kit.drop = true;
        }
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Brush color"));
        let pt = r.rect.center();
        ui.painter()
            .circle_filled(pt, 15., rgb(self.ink.color.map(|v| (v * 255.) as u8)));
        ui.painter().circle_stroke(
            pt,
            18.,
            Stroke::new(if r.has_focus() { 2. } else { 1. }, c.text),
        );
        if r.clicked() {
            self.switch(Color)
        }
    }
    pub(super) fn restore_paint_preferences(&mut self) {
        let index = self
            .ws
            .prefs
            .recent
            .iter()
            .find_map(|id| self.ws.book.find(id))
            .unwrap_or(0);
        let previous = self
            .ws
            .prefs
            .recent
            .iter()
            .filter_map(|id| self.ws.book.find(id))
            .find(|i| *i != index);
        self.select_preset(index);
        if let Some(i) = previous {
            self.ws.previous = i;
        }
        self.ws.timeline = self.ws.prefs.timeline_open;
        self.set_eraser_softness(self.ws.prefs.eraser_softness);
        if let Some(color) = self.ws.prefs.last_color {
            self.ink.color = color.map(|v| v as f32 / 255.);
        }
        if let Some([r, o]) = self.ws.prefs.eraser
            && (1.0..=64.).contains(&r)
            && (0.05..=1.).contains(&o)
        {
            self.eraser_size = [r, o];
        }
    }
    fn remember(&mut self) {
        if self.erase {
            self.sync_eraser();
            return;
        }
        self.ws.prefs.settings.insert(
            self.ws.book.list[self.ws.index].id.clone(),
            [self.ink.radius, self.ink.opacity],
        );
    }
    fn guard(&mut self, ctx: &Context, rect: Rect, dismiss: bool) {
        let press = ctx.input(|i| i.pointer.primary_pressed());
        if ctx
            .pointer_interact_pos()
            .is_some_and(|p| rect.expand(4.).contains(p))
        {
            self.ws.blocked = true;
        } else if ctx.input(|i| {
            i.events.iter().any(
                |e| matches!(e,Event::PointerButton{pos,pressed:true,..} if rect.contains(*pos)),
            )
        }) {
            self.ws.blocked = true;
        } else if press && dismiss && !self.ws.blocked {
            self.ws.blocked = true;
            self.ws.panel = None;
            self.ws.wheel = None;
        }
    }
    pub fn fit(&mut self) {
        self.pan = Vec2::ZERO;
        self.zoom = 1.;
        self.ws.rot = 0.;
        self.ws.flip = false;
    }
    pub fn initialize_fonts(&mut self, ctx: &Context) {
        let mut defs = egui::FontDefinitions::default();
        if let Ok(font) = std::fs::read("C:/Windows/Fonts/segoeui.ttf") {
            defs.font_data
                .insert("ui".into(), egui::FontData::from_owned(font).into());
            defs.families
                .get_mut(&egui::FontFamily::Proportional)
                .unwrap()
                .insert(0, "ui".into());
        }
        let mut family = defs.families[&egui::FontFamily::Proportional].clone();
        if let Ok(font) = std::fs::read("C:/Windows/Fonts/seguisb.ttf") {
            defs.font_data
                .insert("semi".into(), egui::FontData::from_owned(font).into());
            family.insert(0, "semi".into());
        }
        defs.families
            .insert(egui::FontFamily::Name("Semibold".into()), family);
        ctx.set_fonts(defs);
    }
    pub fn workspace(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.ws.prefs.timeline_open = self.ws.timeline;
        self.ws.prefs.eraser = Some(self.eraser_size);
        self.ws.prefs.last_color = Some(self.ink.color.map(|v| (v * 255.).round() as u8));
        self.ws.setup(ui);
        self.poll_publish(&ctx);
        let c = self.ws.colors;
        ctx.global_style_mut(|s| c.style(s, &self.ws.prefs));
        let editable = self.pending_paint.is_none() && self.pointer.is_empty();
        self.held_tools(&ctx);
        let modal = self.ws.ctrl.sheet.is_some();
        let editable = editable && !modal;
        if modal {
            self.ws.blocked = true;
        }
        let scale = self.ws.prefs.opt.scale as f32 / 100.;
        if (ctx.zoom_factor() - scale).abs() > 0.001 {
            ctx.set_zoom_factor(scale);
        }
        if let Some(old) = self.ws.ctrl.last_color.replace(self.ink.color)
            && old != self.ink.color
        {
            if !self.ws.ctrl.color_changing {
                self.ws.ctrl.previous = old;
            }
            self.ws.ctrl.color_changing = ctx.input(|i| i.pointer.primary_down());
            let color = old.map(|v| (v * 255.).round() as u8);
            let colors = &mut self.ws.prefs.opt.colors;
            colors.retain(|v| v != &color);
            colors.insert(0, color);
            colors.truncate(12);
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.ws.ctrl.color_changing = false;
        }
        let screen = ui.max_rect();
        let mut canvas = screen;
        ui.painter().rect_filled(screen, 0., c.surround);
        let child = |r: Rect| {
            egui::UiBuilder::new()
                .max_rect(r)
                .layout(egui::Layout::left_to_right(egui::Align::Center))
        };
        if !self.ws.focus {
            let narrow = screen.width() < 930. || self.ws.prefs.opt.large || phone_layout();
            let side = self.ws.prefs.opt.side && !phone_layout();
            let h = if self.ws.prefs.opt.large {
                58.
            } else if self.ws.prefs.compact {
                46.
            } else {
                52.
            };
            let caption = self.ws.prefs.opt.labels;
            let h = h + if caption { 17. } else { 0. };
            let w = if self.ws.prefs.compact {
                884.
            } else if screen.width() < 1000. {
                888.
            } else {
                968.
            };
            let top = Rect::from_center_size(
                screen.center_top() + vec2(0., h / 2. + 10.),
                vec2(
                    if narrow {
                        (screen.width() - 16.).min(988.)
                    } else {
                        w
                    },
                    h,
                ),
            );
            ui.painter().add(surface(c, false).paint(top));
            let mut bar = ui.new_child(child(top.shrink2(vec2(if phone_layout(){5.}else{12.}, 3.))));
            if !editable {
                bar.style_mut().visuals.disabled_alpha = 1.;
                bar.disable();
            }
            if narrow || caption {
                self.slim_bar(&mut bar, true)
            } else {
                self.top(&mut bar)
            }
            canvas.min.y += h + 14.;
            let t = motion(
                &ctx,
                egui::Id::unique("timeline reveal"),
                self.ws.timeline,
                SHIFT,
            );
            if t > 0. {
                let strip_height = if screen.height() < 390. { 72. } else { 140. };
                let r = Rect::from_min_size(
                    screen.left_bottom() - vec2(0., strip_height * t),
                    vec2(screen.width(), strip_height),
                );
                ui.painter().rect_filled(r, 0., c.bar);
                let mut line =
                    ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(24., 8.))));
                line.set_opacity(t);
                if !editable || !self.ws.timeline {
                    line.disable()
                }
                self.timeline(&mut line);
                canvas.max.y -= strip_height * t;
            }
            if side && !self.notes.active {
                let width = if caption { 96. } else { 66. };
                let x = if self.ws.prefs.left {
                    canvas.max.x -= width + 14.;
                    canvas.max.x + 7.
                } else {
                    canvas.min.x += width + 14.;
                    canvas.min.x - width - 7.
                };
                let r = Rect::from_min_size(
                    pos2(x, canvas.top() + 4.),
                    vec2(width, canvas.height() - 12.),
                );
                ui.painter().add(surface(c, false).paint(r));
                let mut col = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(6.)));
                if !editable {
                    col.disable()
                }
                egui::ScrollArea::vertical()
                    .id_salt("tool side")
                    .show(&mut col, |ui| {
                        for id in [
                            "library", "brush", "erase", "brushes", "smaller", "bigger", "less",
                            "more", "sample", "color", "load", "quick",
                        ] {
                            self.slim_button(ui, id, width - 14.);
                        }
                    });
            } else {
                let h = if narrow || caption {
                    if caption { 74. } else { 62. }
                } else if self.ws.prefs.compact {
                    68.
                } else {
                    80.
                };
                let w = if self.notes.active {
                    if self.notes.temporary() || !self.notes.visible {
                        906.
                    } else {
                        848.
                    }
                } else if screen.width() >= 1016. {
                    986.
                } else {
                    852.
                };
                let w = w
                    - if self.ws.prefs.compact { 18. } else { 0. }
                    - if self.ws.prefs.icons && !self.notes.active {
                        if screen.width() >= 1016. {
                            if self.ws.prefs.compact { 70. } else { 40. }
                        } else if self.ws.prefs.compact {
                            15.
                        } else {
                            -15.
                        }
                    } else {
                        0.
                    };
                let phone_controls=phone_layout() && screen.height()>screen.width() && !self.notes.active;
                let controls=if phone_controls{44.}else{0.};
                let h=h+controls;
                let y = if self.ws.prefs.top {
                    canvas.min.y += h + 16.;
                    canvas.min.y - h / 2. - 4.
                } else {
                    canvas.max.y -= h + 16.;
                    canvas.max.y + h / 2. + 4.
                };
                let tray = Rect::from_center_size(
                    pos2(screen.center().x, y),
                    vec2(
                        if narrow || caption {
                            (screen.width() - 16.).min(995.)
                        } else {
                            w
                        },
                        h,
                    ),
                );
                ui.painter().add(surface(c, false).paint(tray));
                let mut tools=tray.shrink2(vec2(if phone_layout(){5.}else{13.},4.));
                if phone_controls{
                    #[cfg(target_os="ios")]
                    self.phone_brush_controls(ui,Rect::from_min_size(tools.min,vec2(tools.width(),controls)),editable);
                    tools.min.y+=controls;
                }
                let mut tray_builder = child(tools);
                if self.ws.prefs.left {
                    tray_builder =
                        tray_builder.layout(egui::Layout::right_to_left(egui::Align::Center));
                }
                let mut lower = ui.new_child(tray_builder);
                if !editable {
                    lower.style_mut().visuals.disabled_alpha = 1.;
                    lower.disable()
                }
                if narrow || caption {
                    self.slim_bar(&mut lower, false)
                } else if !self.annotation_bar(&mut lower) {
                    self.paint_bar(&mut lower);
                }
            }
            self.contexts(
                &ctx,
                if screen.height() < 520. {
                    screen
                } else {
                    canvas
                },
                editable,
            );
            if !self.notes.active && !modal {
                self.palette_windows(&ctx);
            }
        }
        if self.ws.focus {
            let r = Rect::from_min_size(screen.min + vec2(12., 12.), Vec2::splat(44.));
            self.ws.blocked |= ctx.pointer_interact_pos().is_some_and(|p| r.contains(p));
            let mut u = ui.new_child(child(r));
            u.painter().rect_filled(r, 10., c.bar);
            if self.ws.icon(&mut u, 12, "", &self.ws.hint("focus"), true) {
                self.ws.focus = false;
            }
            canvas.min.x += 60.;
        }
        if !self.notes.active && !self.ws.focus && !modal {
            let inspector_open = self.ws.prefs.panels.iter().any(|p| p.open && !p.mini);
            if !phone_layout() || !inspector_open {
                self.tool_panel(&ctx, canvas);
                self.color_panel5(&ctx, canvas);
            }
        }
        self.dirty |= self.color.refresh(self.doc.working_space);
        self.commit_boundary(&ctx);
        if !modal {
            self.exchange_ui(&ctx, canvas);
        }
        self.preview_job(&ctx);
        if self.ws.panel == Some(File) && !modal {
            self.document_menu(&ctx, screen);
        }
        let mut center = ui.new_child(egui::UiBuilder::new().max_rect(canvas));
        center.set_clip_rect(canvas);
        self.ws.blocked |= self.ws.ctrl.sheet.is_some() || self.ws.ctrl.suppress;
        self.canvas(&mut center);
        self.dialogs(&ctx);
        if self.status != self.ws.notice {
            self.ws.notice = self.status.clone();
            self.ws.until = Instant::now() + Duration::from_secs(2);
            ctx.request_repaint_after(Duration::from_secs(2));
        }
        let show = Instant::now() < self.ws.until && !self.ws.notice.is_empty() && !self.ws.focus;
        let toast = motion(&ctx, egui::Id::unique("toast"), show, OPEN);
        if toast > 0. {
            let p = ui.painter();
            let galley = p.layout(
                self.ws.notice.clone(),
                FontId::proportional(14.),
                c.text,
                510_f32.min((screen.width()-50.).max(100.)),
            );
            let r = Rect::from_center_size(
                canvas.center_top() + vec2(0., 20. + 10. * toast),
                galley.size() + vec2(26., 15.),
            );
            let mut painter = p.clone();
            painter.set_opacity(toast);
            painter.add(surface(c, false).paint(r));
            painter.galley(r.min + vec2(13., 7.5), galley, c.text);
        }
    }
}
impl App {
    pub fn annotate(&mut self) {
        self.notes.cancel();
        self.notes.active = !self.notes.active;
        if self.notes.active {
            self.notes.visible = true;
        }
        self.ws.panel = None;
        self.ws.wheel = None;
    }
    fn cancel_note(&mut self) {
        self.notes.cancel();
    }
    fn annotation_bar(&mut self, ui: &mut Ui) -> bool {
        if !self.notes.active {
            return false;
        }
        let n = &mut self.notes;
        ui.spacing_mut().item_spacing.x = 4.;
        for (k, id) in [
            (Kind::Pen, "pen"),
            (Kind::Line, "line"),
            (Kind::Arrow, "arrow"),
            (Kind::Distance, "distance"),
            (Kind::Angle, "angle"),
        ] {
            let hint = self.ws.hint(id);
            let active = n.kind == k && !n.eraser;
            let r = ui
                .add_sized(
                    [if k == Kind::Distance { 106. } else { 48. }, 42.],
                    Button::new("").frame(false),
                )
                .on_hover_text(hint);
            r.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, true, active, k.label())
            });
            self.ws.feedback(ui, &r, active);
            let p = ui.painter();
            let pt = if k == Kind::Distance {
                r.rect.left_center() + vec2(20., 0.)
            } else {
                r.rect.center()
            };
            let col = if active {
                self.ws.colors.accent
            } else {
                self.ws.colors.text
            };
            let stroke = Stroke::new(1.8, col);
            let a = pt + vec2(-9., 7.);
            let b = pt + vec2(9., -7.);
            if k == Kind::Pen {
                self.ws
                    .draw(p, 4, Rect::from_center_size(pt, Vec2::splat(21.)), col)
            } else {
                p.line_segment([a, b], stroke);
                match k {
                    Kind::Arrow => {
                        p.line_segment([b, b + vec2(-10., 0.)], stroke);
                        p.line_segment([b, b + vec2(-2., 10.)], stroke);
                    }
                    Kind::Angle => {
                        p.line_segment([a, a + vec2(20., 0.)], stroke);
                        p.add(egui::Shape::line(
                            (0..10)
                                .map(|i| a + Vec2::angled(-0.073 * i as f32) * 10.)
                                .collect(),
                            stroke,
                        ));
                    }
                    Kind::Distance => {
                        for q in [a, b] {
                            p.line_segment([q - vec2(3., 4.), q + vec2(3., 4.)], stroke);
                        }
                        p.text(
                            pt + vec2(18., 0.),
                            Align2::LEFT_CENTER,
                            "Measure",
                            semi(14.),
                            col,
                        );
                    }
                    _ => {}
                }
            }
            if active {
                p.rect_filled(
                    Rect::from_center_size(r.rect.center_bottom() - vec2(0., 2.), vec2(16., 2.)),
                    1.,
                    col,
                );
            }
            if r.clicked() {
                n.tool(k, false)
            }
        }
        if self.ws.icon(ui, 17, "", &self.ws.hint("rub"), n.eraser) {
            n.tool(Kind::Pen, true)
        }
        ui.separator();
        ui.color_edit_button_srgb(&mut n.color)
            .on_hover_text("Guide and annotation color");
        ui.add(
            egui::DragValue::new(&mut n.thickness)
                .speed(0.1)
                .range(0.5..=20.)
                .suffix(" pt"),
        )
        .on_hover_text("Annotation width");
        if self.ws.icon(ui, 29, "", &self.ws.hint("delnote"), false) {
            n.clear(false)
        }
        if ui.button("Clear all").clicked() {
            n.clear(true)
        }
        if ui
            .selectable_label(n.guides, "Guides")
            .on_hover_text("Toggle measurement visibility")
            .clicked()
        {
            n.guides = !n.guides;
            n.cancel()
        }
        if ui.button("Scale & DPI").clicked() {
            self.ws.panel = if self.ws.panel == Some(Measure) {
                None
            } else {
                Some(Measure)
            }
        }
        if !n.visible && ui.button("Reveal").clicked() {
            n.visible = true
        }
        if n.temporary() && ui.button("Keep").clicked() {
            n.keep()
        }
        if ui.button("Done").clicked() {
            self.annotate()
        }
        true
    }
    fn measure_panel(&mut self, ui: &mut Ui) {
        let n = &mut self.notes;
        let c = self.ws.colors;
        ui.heading("Guide options");
        if toggle(ui, c, &mut n.guides, "Show measurement guides") {
            n.cancel();
        }
        toggle(ui, c, &mut n.snap, "Snap to page edges");
        toggle(ui, c, &mut n.temp, "Temporary measurements");
        if n.temporary() && ui.button("Keep measurement").clicked() {
            n.keep();
        }
        ui.small("Distance · click twice or drag. Angle · click the first point, vertex, then last point. Shift constrains to 45°. Drag a handle to adjust.");
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("DPI");
            ui.add(
                egui::DragValue::new(&mut n.dpi_entry)
                    .range(0.0..=100000.)
                    .speed(1.),
            );
            if ui.button("Set").clicked() {
                n.data.dpi = Some(n.dpi_entry);
                if n.data.resolution().is_none() {
                    n.data.dpi = None;
                    n.data.unit = Unit::Pixels;
                }
            }
            if ui.button("Unset").clicked() {
                n.data.dpi = None;
                n.dpi_entry = 0.;
                n.data.unit = Unit::Pixels;
            }
        });
        if let Some(dpi) = n.data.resolution() {
            ui.label(format!("Document · {dpi} dpi"));
            ui.horizontal(|ui| {
                for u in [
                    Unit::Pixels,
                    Unit::Inches,
                    Unit::Centimeters,
                    Unit::Millimeters,
                ] {
                    ui.selectable_value(&mut n.data.unit, u, u.label());
                }
            });
        } else {
            ui.label("Pixels only. Set document DPI for physical units.");
        }
        ui.separator();
        ui.strong("Annotations");
        for (i, m) in n.data.marks.iter().enumerate().rev() {
            let text = if m.kind.guide() {
                n.data.label(m)
            } else {
                format!("{} {}", m.kind.label(), i + 1)
            };
            if ui.selectable_label(n.selected == Some(i), text).clicked() {
                n.selected = Some(i);
                n.kind = m.kind;
                n.eraser = false;
                n.guides = true;
                n.visible = true;
            }
        }
        if n.selected.is_some() {
            ui.horizontal(|ui| {
                if ui.button("Apply color & width").clicked() {
                    n.restyle()
                }
                if ui.button("Delete").clicked() {
                    n.clear(false)
                }
            });
        }
    }
}
impl Prefs {
    pub fn active_set(&self) -> &Loadout {
        &self.sets[self.active]
    }
    pub fn change(&mut self, op: &str, title: &str) -> bool {
        let name = title.trim();
        if op != "delete"
            && (name.is_empty()
                || name.chars().count() > 48
                || self.sets.iter().any(|s| s.name.eq_ignore_ascii_case(name)))
        {
            return false;
        }
        match op {
            "rename" => self.sets[self.active].name = name.into(),
            "new" | "duplicate" => {
                let ids = if op == "duplicate" {
                    self.active_set().ids.clone()
                } else {
                    Vec::new()
                };
                self.active = self.sets.len();
                self.sets.push(Loadout {
                    name: name.into(),
                    ids,
                });
            }
            "delete" if self.sets.len() > 1 => {
                self.sets.remove(self.active);
                self.active = self.active.min(self.sets.len() - 1);
            }
            _ => return false,
        }
        true
    }
    pub fn add_brush(&mut self, id: &str) {
        let ids = &mut self.sets[self.active].ids;
        if !ids.iter().any(|x| x == id) {
            ids.push(id.into());
        }
    }
}
impl App {
    fn set_selector(&mut self, ui: &mut Ui) {
        let p = &mut self.ws.prefs;
        let old = p.active;
        egui::ComboBox::from_id_salt("collection")
            .width(172.)
            .selected_text(&p.active_set().name)
            .show_ui(ui, |ui| {
                for (i, s) in p.sets.iter().enumerate() {
                    ui.selectable_value(&mut p.active, i, &s.name);
                }
            });
        if old != p.active {
            self.ws.page = 0;
            self.ws.name.clear();
        }
    }
    fn loadout_picker(&mut self, ui: &mut Ui) {
        let mut query = self.ws.loadout_search.take().unwrap_or_default();
        let mut done = false;
        ui.horizontal(|ui| {
            let set = self.ws.prefs.active_set();
            ui.strong(format!(
                "{}  ·  {}",
                short_label(&set.name, 20),
                set.ids.len()
            ));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                done = ui.button("Done").clicked();
            });
        });
        field(
            ui,
            &mut query,
            "Search brushes, sets or categories",
            ui.available_width(),
            false,
        );
        let q = query.trim().to_lowercase();
        // Follow library order so a newly imported brush appears at the top.
        let indices: std::collections::HashMap<_, _> = self
            .ws
            .book
            .list
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                q.is_empty()
                    || b.name.to_lowercase().contains(&q)
                    || b.category.to_lowercase().contains(&q)
                    || b.source
                        .as_ref()
                        .is_some_and(|s| s.set.to_lowercase().contains(&q))
            })
            .map(|(i, b)| (b.id.as_str(), i))
            .collect();
        let matches: Vec<_> = self
            .ws
            .book
            .shelf
            .order
            .iter()
            .filter_map(|id| indices.get(id.as_str()).copied())
            .collect();
        if matches.is_empty() {
            ui.weak("No matching brushes");
        }
        egui::ScrollArea::vertical()
            .id_salt("loadout choices")
            .auto_shrink([false, true])
            .show_rows(ui, ROW, matches.len(), |ui, rows| {
                for n in rows {
                    let i = matches[n];
                    let id = self.ws.book.list[i].id.clone();
                    let added = self.ws.prefs.active_set().ids.contains(&id);
                    let toggle = ui
                        .push_id(&id, |ui| {
                            ui.horizontal(|ui| {
                                let row = self
                                    .ws
                                    .brush_row(ui, i, ui.available_width() - 56., added)
                                    .on_hover_text(&self.ws.book.list[i].name);
                                let button = self.ws.icon(
                                    ui,
                                    if added { 37 } else { 26 },
                                    "",
                                    if added {
                                        "Remove from loadout"
                                    } else {
                                        "Add to loadout"
                                    },
                                    added,
                                );
                                row.clicked() || button
                            })
                            .inner
                        })
                        .inner;
                    if toggle {
                        let p = &mut self.ws.prefs;
                        if added {
                            p.sets[p.active].ids.retain(|key| key != &id);
                        } else {
                            p.add_brush(&id);
                        }
                        self.ws.page = 0;
                    }
                }
            });
        if !done {
            self.ws.loadout_search = Some(query);
        }
    }
    fn loadouts(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (k, label) in [
                ("setimport", "Import loadout"),
                ("setexport", "Export loadout"),
            ] {
                if ui.button(label).clicked() {
                    self.run(k, ui.ctx())
                }
            }
        });
        self.set_selector(ui);
        ui.horizontal(|ui| {
            if self.ws.icon(
                ui,
                26,
                "Add brushes",
                "Choose brushes for this loadout",
                false,
            ) {
                self.ws.loadout_search = Some(String::new());
            }
            if ui.button(&self.ws.hint("load")).clicked() {
                self.invoke_loadout(ui.ctx());
            }
        });
        ui.separator();
        let ids = self.ws.prefs.active_set().ids.clone();
        if ids.is_empty() {
            ui.label("Choose Add brushes to fill this loadout.");
        }
        for (n, id) in ids.iter().enumerate() {
            let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.), Sense::hover());
            let y = travel(
                ui.ctx(),
                ui.scope_id().with(("order", id.as_str())),
                n as f32,
            );
            let offset = (y - n as f32) * 60.;
            let mut row = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(id)
                    .max_rect(a.translate(vec2(0., offset)))
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            row.spacing_mut().item_spacing.x = 1.;
            if let Some(i) = self.ws.book.find(id) {
                if self
                    .ws
                    .brush_row(&mut row, i, 204., self.ws.index == i)
                    .clicked()
                {
                    self.select_preset(i);
                }
            } else {
                row.add_sized([204., 36.], egui::Label::new("Missing brush").truncate())
                    .on_hover_text(id);
            }
            let len = self.ws.prefs.active_set().ids.len();
            let up = row
                .add_enabled_ui(n > 0, |ui| self.ws.icon(ui, 33, "", "Move up", false))
                .inner;
            let down = row
                .add_enabled_ui(n + 1 < len, |ui| {
                    self.ws.icon(ui, 32, "", "Move down", false)
                })
                .inner;
            let remove = self.ws.icon(&mut row, 21, "", "Remove from loadout", false);
            let list = &mut self.ws.prefs.sets[self.ws.prefs.active].ids;
            if up && n > 0 {
                list.swap(n, n - 1);
            }
            if down && n + 1 < len {
                list.swap(n, n + 1);
            }
            if remove {
                list.remove(n);
                break;
            }
        }
        ui.separator();
        ui.collapsing("Create or edit loadouts", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.ws.name)
                    .char_limit(48)
                    .desired_width(284.)
                    .hint_text("New name or copy name")
                    .margin(8.),
            );
            ui.horizontal_wrapped(|ui| {
                for (op, label) in [
                    ("new", "Create"),
                    ("rename", "Rename"),
                    ("duplicate", "Duplicate"),
                    ("delete", "Delete"),
                ] {
                    if ui
                        .add_enabled(
                            op != "delete" || self.ws.prefs.sets.len() > 1,
                            Button::new(label),
                        )
                        .clicked()
                    {
                        if self.ws.prefs.change(op, &self.ws.name) {
                            self.ws.name.clear();
                            self.ws.page = 0;
                        } else {
                            self.status = "Enter a new, unique loadout name".into();
                        }
                    }
                }
            });
        });
    }
    pub fn invoke_loadout(&mut self, ctx: &Context) {
        self.ws.sidebar = false;
        self.wheel(ctx, true);
    }
    pub fn wheel(&mut self, ctx: &Context, brushes: bool) {
        self.ws.panel = None;
        self.ws.wheel = if self.ws.wheel.is_some_and(|(_, b)| b == brushes) {
            None
        } else {
            let full = ctx.content_rect();
            let rect = full.shrink(172f32.min(full.width().min(full.height()) * 0.49));
            Some((
                ctx.pointer_hover_pos()
                    .unwrap_or(rect.center())
                    .clamp(rect.min, rect.max),
                brushes,
            ))
        };
        self.ws.page = 0;
    }
}
impl App {}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persistent_panels_and_restore() {
        let mut app = App::new("test.pwg".into(), "cpu".into(), None, None, None);
        app.ws.stored = None;
        app.ws.prefs = Prefs::default();
        for p in [Library, Color, Brush] {
            app.switch(p);
        }
        app.ws.prefs.panels[2].pos = Some([800., 90.]);
        app.select_preset(6);
        app.timeline_action(|d| d.add_frame(false));
        app.choose_frame(0);
        app.history(false);
        app.history(true);
        assert_eq!(app.ws.demo_visible(), [true; 3]);
        app.ws.prefs.panels[2].mini = true;
        let bytes = serde_json::to_vec(&app.ws.prefs).unwrap();
        app.ws.prefs = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(app.ws.demo_visible(), [true, true, false]);
        app.switch(Color);
        assert_eq!(app.ws.prefs.panels[2].pos, Some([800., 90.]));
        assert!(app.ws.shown(Color));
        let old: Prefs = serde_json::from_str(r#"{"version":1,"theme":2}"#).unwrap();
        assert!(!old.panels[0].open);
        let bounds = Rect::from_min_max(pos2(10., 60.), pos2(950., 520.));
        let size = vec2(348., 400.);
        let p = clamp_panel(bounds, pos2(1900., -20.), size);
        assert!(bounds.contains(p) && bounds.contains(p + size));
    }
    #[test]
    fn color_round_trip() {
        assert_eq!(hex_value("#90c3FE"), Some([144, 195, 254]));
        for s in ["#1234", "ggffff", "⚙⚙", "ffgg33"] {
            assert_eq!(hex_value(s), None);
        }
        for rgb in Prefs::default().palette {
            let (h, s, v) = egui::ecolor::hsv_from_rgb(rgb.map(|x| x as f32 / 255.));
            assert_eq!(hsv(h, s, v), rgb);
            let (a, b) = disc_hs(Vec2::angled(-h * std::f32::consts::TAU) * s);
            assert_eq!(hsv(a, b, v), rgb);
        }
    }
    #[test]
    fn theme_and_annotations_preserve_ink() {
        let mut a = App::new("test.pwg".into(), "cpu".into(), None, None, None);
        a.ws.stored = None;
        a.select_preset(6);
        a.ink.color = [0.7, 0.3, 0.1];
        a.ink.radius = 32.;
        a.ink.opacity = 0.44;
        a.remember();
        let paint = (a.ink, a.layer, a.variation, a.animated_brush, a.erase);
        let pixels = a.doc.render(0, false);
        a.annotate();
        a.notes.thickness = 9.;
        a.notes.color = [18, 122, 255];
        a.notes.visible = false;
        a.annotate();
        for theme in 0..4 {
            a.ws.prefs.theme = theme;
            for surface in [
                None,
                Some([255, 255, 255]),
                Some([10, 20, 30]),
                Some([128, 128, 128]),
            ] {
                a.ws.prefs.surface = surface;
                let c = Colors::new(&a.ws.prefs, false);
                assert!(ratio(c.text, c.bar) >= 4.5 && ratio(c.accent, c.bar) >= 4.5);
            }
        }
        assert_eq!(
            paint,
            (a.ink, a.layer, a.variation, a.animated_brush, a.erase)
        );
        a.select_preset(1);
        a.select_preset(6);
        assert_eq!(a.ink, paint.0);
        assert_eq!(pixels, a.doc.render(0, false));
    }
}
#[cfg(test)]
mod interaction_tests {
    include!("interaction_tests.rs");
}
