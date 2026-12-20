use super::*;
pub(crate) const MAX_LAYERS: usize = 64;
// Reserve room for compressed checkpoints, the active drawing and bounded undo.
pub(crate) const ART_BYTES: usize = 64 << 20;
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum WorkingSpace {
    #[default]
    LinearSrgb,
    DisplayP3,
    AdobeRgb,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Blend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    SoftLight,
    HardLight,
    ColorDodge,
    ColorBurn,
    Add,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}
pub const MODES: [(Blend, &str); 17] = {
    use Blend::*;
    [
        (Normal, "Normal"),
        (Multiply, "Multiply"),
        (Screen, "Screen"),
        (Overlay, "Overlay"),
        (Darken, "Darken"),
        (Lighten, "Lighten"),
        (SoftLight, "Soft Light"),
        (HardLight, "Hard Light"),
        (ColorDodge, "Color Dodge"),
        (ColorBurn, "Color Burn"),
        (Add, "Linear Dodge / Add"),
        (Difference, "Difference"),
        (Exclusion, "Exclusion"),
        (Hue, "Hue"),
        (Saturation, "Saturation"),
        (Color, "Color"),
        (Luminosity, "Luminosity"),
    ]
};
type Rgb = [f32; 3];
fn lum(a: Rgb) -> f32 {
    0.3 * a[0] + 0.59 * a[1] + 0.11 * a[2]
}
fn range(a: Rgb) -> (f32, f32) {
    (a[0].min(a[1]).min(a[2]), a[0].max(a[1]).max(a[2]))
}
fn sat(a: Rgb) -> f32 {
    let (l, h) = range(a);
    h - l
}
fn set_sat(a: Rgb, s: f32) -> Rgb {
    let (l, h) = range(a);
    if h == l {
        [0.; 3]
    } else {
        a.map(|v| (v - l) * s / (h - l))
    }
}
fn set_lum(a: Rgb, l: f32) -> Rgb {
    let d = l - lum(a);
    let mut c = a.map(|v| v + d);
    let (n, x) = range(c);
    if n < 0. {
        c = c.map(|v| l + (v - l) * l / (l - n))
    }
    if x > 1. {
        c = c.map(|v| l + (v - l) * (1. - l) / (x - l))
    }
    c
}
// W3C Compositing and Blending, sections 10.1 and 10.2, evaluated in straight linear sRGB.
pub fn blend(b: Rgb, s: Rgb, mode: Blend) -> Rgb {
    use Blend::*;
    let hard = |a: f32, v: f32| {
        if v <= 0.5 {
            2. * a * v
        } else {
            1. - 2. * (1. - a) * (1. - v)
        }
    };
    match mode {
        Hue => set_lum(set_sat(s, sat(b)), lum(b)),
        Saturation => set_lum(set_sat(b, sat(s)), lum(b)),
        Color => set_lum(s, lum(b)),
        Luminosity => set_lum(b, lum(s)),
        _ => std::array::from_fn(|i| {
            let (a, v) = (b[i], s[i]);
            match mode {
                Normal => v,
                Multiply => a * v,
                Screen => a + v - a * v,
                Overlay => hard(v, a),
                Darken => a.min(v),
                Lighten => a.max(v),
                SoftLight => {
                    if v <= 0.5 {
                        a - (1. - 2. * v) * a * (1. - a)
                    } else {
                        let d = if a <= 0.25 {
                            ((16. * a - 12.) * a + 4.) * a
                        } else {
                            a.sqrt()
                        };
                        a + (2. * v - 1.) * (d - a)
                    }
                }
                HardLight => hard(a, v),
                ColorDodge => {
                    if a == 0. {
                        0.
                    } else if v >= 1. {
                        1.
                    } else {
                        (a / (1. - v)).min(1.)
                    }
                }
                ColorBurn => {
                    if a >= 1. {
                        1.
                    } else if v == 0. {
                        0.
                    } else {
                        1. - ((1. - a) / v).min(1.)
                    }
                }
                Add => (a + v).min(1.),
                Difference => (a - v).abs(),
                Exclusion => a + v - 2. * a * v,
                _ => unreachable!(),
            }
        }),
    }
}
pub fn composite_pixel(dst: &mut [u8], src: &[u8], coverage: f32, mode: Blend) {
    if src[3] == 0 || coverage <= 0. {
        return;
    }
    if mode == Blend::Normal && coverage == 1. {
        over(dst, src, false);
        return;
    }
    let ab = dst[3] as f32 / 255.;
    let a = src[3] as f32 * coverage / 255.;
    let s = std::array::from_fn(|i| src[i] as f32 / src[3] as f32);
    let b = std::array::from_fn(|i| dst[i] as f32 / dst[3].max(1) as f32);
    let mix = blend(b, s, mode);
    dst[3] = quant(a + ab * (1. - a));
    for i in 0..3 {
        dst[i] = quant((1. - a) * b[i] * ab + a * ((1. - ab) * s[i] + ab * mix[i])).min(dst[3])
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Style {
    pub opacity: f32,
    pub blend: Blend,
    pub locked: bool,
    pub solo: bool,
    pub alpha: bool,
    pub clip: bool,
    pub masked: bool,
    pub group: String,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            opacity: 1.,
            blend: Blend::Normal,
            locked: false,
            solo: false,
            alpha: false,
            clip: false,
            masked: false,
            group: String::new(),
        }
    }
}
impl Style {
    pub(super) fn plain(&self) -> bool {
        *self == Self::default()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub rgba: Arc<Vec<u8>>,
    pub icc: Arc<Vec<u8>>,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}
impl Picture {
    fn valid(&self) -> bool {
        self.w > 0
            && self.h > 0
            && (self.w as u64 * self.h as u64) <= 16_777_216
            && self.rgba.len() == (self.w * self.h * 4) as usize
            && self.icc.len() <= 4 << 20
            && (0.001..=32.).contains(&self.scale)
            && self.x.abs() <= 65536.
            && self.y.abs() <= 65536.
    }
    pub(crate) fn tiles(&self, w: u32, h: u32) -> TileMap {
        let mut out = TileMap::new();
        let lut: [f32; 256] = std::array::from_fn(|i| linear(i as f32 / 255.));
        let limit = |v: f32, end: u32| (v.ceil() as u32).min(end);
        for y in limit(self.y - 0.5, h)..limit(self.y - 0.5 + self.h as f32 * self.scale, h) {
            for x in limit(self.x - 0.5, w)..limit(self.x - 0.5 + self.w as f32 * self.scale, w) {
                let sx =
                    ((x as f32 + 0.5 - self.x) / self.scale - 0.5).clamp(0., (self.w - 1) as f32);
                let sy =
                    ((y as f32 + 0.5 - self.y) / self.scale - 0.5).clamp(0., (self.h - 1) as f32);
                let mut pixel = [0.; 4];
                for (j, yw) in [1. - sy.fract(), sy.fract()].into_iter().enumerate() {
                    for (i, xw) in [1. - sx.fract(), sx.fract()].into_iter().enumerate() {
                        let idx = (((sy as u32 + j as u32).min(self.h - 1) * self.w
                            + (sx as u32 + i as u32).min(self.w - 1))
                            * 4) as usize;
                        let a = xw * yw * self.rgba[idx + 3] as f32 / 255.;
                        pixel[3] += a;
                        for c in 0..3 {
                            pixel[c] += a * lut[self.rgba[idx + c] as usize]
                        }
                    }
                }
                write_pixel(&mut out, x, y, &pixel.map(quant))
            }
        }
        out
    }
}
fn write_pixel(out: &mut TileMap, x: u32, y: u32, p: &[u8]) {
    if p[3] == 0 {
        return;
    }
    let tile = out
        .entry((x / TILE, y / TILE))
        .or_insert_with(|| Arc::new(vec![0; TILE_BYTES]));
    let i = ((y % TILE * TILE + x % TILE) * 4) as usize;
    Arc::make_mut(tile)[i..i + 4].copy_from_slice(p)
}
pub(crate) fn to_tiles(data: &[u8], w: u32) -> TileMap {
    let mut tiles = TileMap::new();
    for (i, p) in data.chunks_exact(4).enumerate() {
        write_pixel(&mut tiles, i as u32 % w, i as u32 / w, p)
    }
    tiles
}
impl Stroke {
    pub(crate) fn storage(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.samples.len() * std::mem::size_of::<Sample>()
            + self.recipe.as_ref().map_or(0, |r| r.bytes())
    }
}
impl Layer {
    pub(crate) fn storage(&self, seen: &mut std::collections::HashSet<*const Recipe>) -> usize {
        self.strokes
            .iter()
            .map(|s| {
                s.storage()
                    - s.recipe
                        .as_ref()
                        .filter(|r| !seen.insert(Arc::as_ptr(r)))
                        .map_or(0, |r| r.bytes())
            })
            .sum::<usize>()
            + self
                .image
                .as_ref()
                .map_or(0, |p| p.rgba.len() + p.icc.len())
            + self.vector.as_ref().map_or(0, |v| v.bytes())
    }
    pub fn moving(&self, wiggle: bool) -> bool {
        wiggle && self.vector.as_ref().is_some_and(|v| v.animated())
            || self.amount > 0.
            || self
                .strokes
                .iter()
                .any(|s| s.amount > 0. || wiggle && s.variation.is_some_and(|v| v.position > 0.))
    }
    fn studio(&self) -> bool {
        !self.style.plain()
            || self.image.is_some()
            || !self.mask.is_empty()
            || self.strokes.iter().any(|s| s.atop)
    }
}
impl Document {
    pub(crate) fn check_bytes(&self, extra: &Stroke) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        if let Some(r) = &extra.recipe {
            seen.insert(Arc::as_ptr(r));
        }
        if self
            .stored_layers()
            .map(|l| l.storage(&mut seen))
            .sum::<usize>()
            + extra.storage()
            > ART_BYTES
        {
            Err("Document path and image memory exhausted".into())
        } else {
            Ok(())
        }
    }
    pub(super) fn studio_file(&self) -> bool {
        self.layers.len() > 8
            || self.stored_layers().any(Layer::studio)
            || self.stored_layers().map(|l| l.strokes.len()).sum::<usize>() > 256
            || self
                .stored_layers()
                .flat_map(|l| &l.strokes)
                .map(|s| s.samples.len())
                .sum::<usize>()
                > 100_000
    }
    pub(super) fn validate_studio(&self) -> Result<(), String> {
        self.clip_check()?;
        for l in self.stored_layers() {
            let owner = self
                .layers
                .iter()
                .find(|a| a.id == l.id)
                .ok_or("Missing layer")?;
            if l.style != owner.style
                || !(0.0..=1.).contains(&l.style.opacity)
                || l.style.group.len() > 80
                || !l.style.masked && !l.mask.is_empty()
                || l.image
                    .as_ref()
                    .is_some_and(|p| !p.valid() || l.shared || !l.tiles.is_empty())
                || l.mask.iter().any(|(&(x, y), v)| {
                    x >= self.width.div_ceil(TILE)
                        || y >= self.height.div_ceil(TILE)
                        || v.len() != TILE_BYTES
                })
            {
                return Err("Invalid layer properties".into());
            }
        }
        Ok(())
    }
    pub fn needs_studio(&self, frame: usize) -> bool {
        self.authored_layers(frame).any(|l| {
            l.style.solo
                || l.style.masked
                || l.style.clip
                || l.style.alpha
                || l.style.opacity != 1.
                || l.style.blend != Blend::Normal
                || l.image.is_some()
                || l.strokes.iter().any(|s| s.atop)
        })
    }
    pub fn effective(&self, id: u64) -> bool {
        self.layers.iter().any(|l| {
            l.id == id
                && l.visible
                && l.style.opacity > 0.
                && (l.style.solo || !self.layers.iter().any(|x| x.style.solo))
        })
    }
    pub fn oversized_batch(&self, f: usize, capacity: usize) -> bool {
        let mut bound = 0usize;
        for l in self.authored_layers(f).filter(|l| l.visible) {
            for s in &l.strokes {
                // L1 path length bounds the number of spaced dabs without creating any vertices.
                let mut length = 0.;
                for pair in s.samples.windows(2) {
                    length += (pair[0].x - pair[1].x).abs() + (pair[0].y - pair[1].y).abs()
                }
                bound += ((length / s.brush.spacing).ceil() as usize + 3).min(MAX_DABS);
                if bound > capacity {
                    return true;
                }
            }
        }
        false
    }
    pub(super) fn paint_mask(&mut self, i: usize, d: &[Dab]) -> Result<u64, String> {
        let slot = self.edit_slot(i);
        let mut layers = self.slot_layers(slot).to_vec();
        let ceiling = MAX_TILES
            - self
                .stored_layers()
                .map(|l| l.mask.len() + l.tiles.len())
                .sum::<usize>()
            + layers[i].mask.len();
        stamp_tiles(&mut layers[i].mask, d, self.width, self.height, ceiling)?;
        let id = self.take_id()?;
        self.commit(slot, layers);
        Ok(id)
    }
    // All new compositing features share one linear, premultiplied tile path.
    // Mask alpha stores hidden coverage. Revealing it never touches paint data.
    pub fn composite(
        &self,
        f: FrameSample,
        live: Option<(u64, &[Dab])>,
        shared: bool,
        straight: bool,
    ) -> Vec<u8> {
        let (w, h) = (self.width, self.height);
        if let Some(d) = self.resolve_vectors(f) {
            return d.composite(f, live, shared, straight);
        }
        let mut out = vec![0; (w * h * 4) as usize];
        let mut clip = vec![0u8; (w * h) as usize];
        for l in self.authored_layers(f.authored) {
            if !l.style.clip {
                clip.fill(0)
            }
            if !self.effective(l.id) || !shared && l.shared {
                continue;
            }
            let mut tiles = l
                .image
                .as_ref()
                .map_or_else(|| l.tiles.clone(), |im| im.tiles(w, h));
            let mut mask = l.mask.clone();
            let active = live.filter(|(id, _)| *id == l.id);
            for stroke in &l.strokes {
                stamp_mode(
                    &mut tiles,
                    &stroke.dabs_sampled(f, self.timing()),
                    w,
                    h,
                    MAX_TILES,
                    stroke.atop,
                )
                .expect("single layer fits the canvas")
            }
            if let Some((id, dabs)) = active {
                if self.mask_target == Some(id) && l.style.masked {
                    stamp_tiles(&mut mask, dabs, w, h, MAX_TILES).unwrap()
                } else if !l.style.locked {
                    stamp_mode(&mut tiles, dabs, w, h, MAX_TILES, l.style.alpha).unwrap()
                }
            }
            let dy = l.offset(f.motion, self.frames, f.rest || active.is_some())[1];
            for (&(tx, ty), tile) in &tiles {
                let m = mask.get(&(tx, ty));
                for y in 0..TILE.min(h - ty * TILE) {
                    let yy = (ty * TILE + y) as i32 + dy;
                    if yy < 0 || yy >= h as i32 {
                        continue;
                    }
                    for x in 0..TILE.min(w - tx * TILE) {
                        let i = ((y * TILE + x) * 4) as usize;
                        let dst = (yy as u32 * w + tx * TILE + x) as usize;
                        let mut k =
                            l.style.opacity * (1. - m.map_or(0., |v| v[i + 3] as f32 / 255.));
                        if l.style.clip {
                            k *= clip[dst] as f32 / 255.
                        } else {
                            clip[dst] = (tile[i + 3] as f32 * k).round() as u8
                        }
                        composite_pixel(
                            &mut out[dst * 4..dst * 4 + 4],
                            &tile[i..i + 4],
                            k,
                            l.style.blend,
                        )
                    }
                }
            }
        }
        if straight {
            for p in out.chunks_exact_mut(4) {
                if p[3] != 0 {
                    for i in 0..3 {
                        p[i] = quant(srgb(p[i] as f32 / p[3] as f32))
                    }
                }
            }
        }
        out
    }
    /// Reuse only immutable tiles with identical ordered inputs. Moving layers
    /// and unresolved strokes retain the reference compositor.
    pub fn cached_presentation(
        &self,
        cache: &mut PresentationCache,
        f: FrameSample,
        live: Option<(u64, &[Dab])>,
    ) -> Self {
        let layers: Vec<_> = self
            .authored_layers(f.authored)
            .map(|l| (l, self.effective(l.id)))
            .collect();
        if live.is_some()
            || layers.iter().any(|(l, on)| {
                *on && (l.image.is_some()
                    || l.vector.is_some()
                    || !l.strokes.is_empty()
                    || l.offset(f.motion, self.frames, f.rest)[1] != 0)
            })
        {
            return self.presentation(f, live);
        }
        let mut result = Self::new(self.width, self.height);
        result.layers.truncate(1);
        let keys: BTreeSet<_> = layers
            .iter()
            .filter(|(_, on)| *on)
            .flat_map(|(l, _)| l.tiles.keys().copied())
            .collect();
        let mut next = BTreeMap::new();
        for key in keys {
            let inputs: Vec<_> = layers
                .iter()
                .map(|(l, on)| {
                    let source = on.then(|| l.tiles.get(&key)).flatten();
                    StackInput {
                        paint: source.map(Arc::downgrade),
                        mask: source.and_then(|_| l.mask.get(&key)).map(Arc::downgrade),
                        clip: l.style.clip,
                        blend: l.style.blend,
                        opacity: l.style.opacity,
                    }
                })
                .collect();
            let pixels = if let Some((_, tile)) =
                cache.tiles.get(&key).filter(|(prev, _)| prev == &inputs)
            {
                tile.clone()
            } else {
                let mut dst = vec![0; TILE_BYTES];
                let mut clip = vec![0; TILE_BYTES / 4];
                for input in &inputs {
                    if !input.clip {
                        clip.fill(0)
                    }
                    let Some(src) = input.paint.as_ref().and_then(|t| t.upgrade()) else {
                        continue;
                    };
                    let mask = input.mask.as_ref().and_then(|t| t.upgrade());
                    for (j, p) in src.chunks_exact(4).enumerate() {
                        if p[3] == 0 {
                            continue;
                        }
                        let i = j * 4;
                        let mut k = input.opacity
                            * (1. - mask.as_ref().map_or(0., |m| m[i + 3] as f32 / 255.));
                        if input.clip {
                            k *= clip[j] as f32 / 255.
                        } else {
                            clip[j] = (p[3] as f32 * k).round() as u8
                        }
                        composite_pixel(&mut dst[i..i + 4], p, k, input.blend);
                    }
                }
                Arc::new(dst)
            };
            result.layers[0].tiles.insert(key, pixels.clone());
            next.insert(key, (inputs, pixels));
        }
        cache.tiles = next;
        result
    }
    pub fn presentation(&self, f: FrameSample, live: Option<(u64, &[Dab])>) -> Self {
        let mut d = Self::new(self.width, self.height);
        d.layers.truncate(1);
        d.layers[0].tiles = to_tiles(&self.composite(f, live, true, false), self.width);
        d
    }
}

impl Document {
    fn stacks(&mut self, mut edit: impl FnMut(&mut Vec<Layer>)) {
        edit(&mut self.layers);
        if let Some(t) = &mut self.timeline {
            for cel in &mut t.cels {
                edit(cel)
            }
        }
    }
    pub fn install(&mut self, mut stage: Self) -> Result<(), String> {
        stage.validate()?;
        let previous = self.revision();
        stage.undo = std::mem::take(&mut self.undo);
        stage.mask_target = self.mask_target;
        // A series of gestures can resolve from the same immutable tool source.
        // Allocate a fresh identity even when the source predates a save or undo.
        stage.revision_number = stage.revision_number.max(self.revision_number);
        stage.remember(previous);
        *self = stage;
        Ok(())
    }
    pub fn set_style(&mut self, id: u64, s: Style) -> Result<(), String> {
        self.style_many(&[id], |v| *v = s.clone())
    }
    pub fn style_many(&mut self, ids: &[u64], edit: impl Fn(&mut Style)) -> Result<(), String> {
        let mut stage = self.snapshot();
        for &id in ids {
            let i = stage.index(id)?;
            let mut s = stage.layers[i].style.clone();
            edit(&mut s);
            if s.clip && (i == 0 || stage.layers[i - 1].shared != stage.layers[i].shared) {
                return Err("Choose a base in the same frame domain".into());
            }
            if !(0.0..=1.).contains(&s.opacity) || s.group.len() > 80 {
                return Err("Invalid layer property".into());
            }
            stage.stacks(|v| {
                v[i].style = s.clone();
                if !s.masked {
                    v[i].mask.clear();
                }
            })
        }
        if self
            .layers
            .iter()
            .zip(&stage.layers)
            .all(|(a, b)| a.style == b.style)
        {
            return Ok(());
        }
        let prev = self.revision();
        self.layers = stage.layers;
        self.timeline = stage.timeline;
        self.remember(prev);
        Ok(())
    }
    pub fn rename(&mut self, id: u64, name: &str) -> Result<(), String> {
        let i = self.index(id)?;
        let name = name.trim();
        if name.is_empty() || name.len() > 128 || self.layers[i].style.locked {
            return Err("Unlock layer and enter a valid name".into());
        }
        let prev = self.revision();
        if self.layers[i].name == name {
            return Ok(());
        }
        self.stacks(|v| v[i].name = name.into());
        self.remember(prev);
        Ok(())
    }
    pub fn reorder(&mut self, id: u64, to: usize) -> Result<(), String> {
        let i = self.index(id)?;
        if to >= self.layers.len()
            || self.layers[i].style.locked
            || self.layers[i].shared != self.layers[to].shared
        {
            return Err("Unlock layer and keep shared backgrounds together".into());
        }
        if i == to {
            return Ok(());
        }
        let mut stage = self.snapshot();
        stage.stacks(|v| {
            let layer = v.remove(i);
            v.insert(to, layer);
        });
        stage.clip_check()?;
        self.install(stage)
    }
    fn clip_check(&self) -> Result<(), String> {
        for (i, l) in self.layers.iter().enumerate() {
            if l.style.clip && (i == 0 || self.layers[i - 1].shared != l.shared) {
                return Err("Release clipping before moving or deleting this base".into());
            }
        }
        Ok(())
    }
    pub fn remove_layers(&mut self, ids: &[u64]) -> Result<(), String> {
        if ids.iter().any(|id| self.index(*id).is_err())
            || self
                .layers
                .iter()
                .any(|l| ids.contains(&l.id) && l.style.locked)
        {
            return Err("Unlock selected layers first".into());
        }
        let mut stage = self.snapshot();
        stage.stacks(|v| v.retain(|l| !ids.contains(&l.id)));
        if !stage.layers.iter().any(|l| !l.shared) {
            return Err("Keep one paint layer".into());
        }
        stage.clip_check()?;
        self.install(stage)
    }
    pub fn duplicate_layer(&mut self, id: u64) -> Result<u64, String> {
        let i = self.index(id)?;
        let mut stage = self.snapshot();
        let new = stage.take_id()?;
        let mut next = stage.next_id;
        stage.stacks(|v| {
            let mut l = v[i].clone();
            l.id = new;
            l.name = format!("{} copy", l.name.chars().take(28).collect::<String>());
            l.style.locked = false;
            for s in &mut l.strokes {
                Arc::make_mut(s).id = next;
                next = next.saturating_add(1)
            }
            v.insert(i + 1, l);
        });
        stage.next_id = next;
        self.install(stage)?;
        Ok(new)
    }
    pub fn place(&mut self, mut picture: Picture, name: &str) -> Result<u64, String> {
        picture.scale = (self.width as f32 / picture.w as f32)
            .min(self.height as f32 / picture.h as f32)
            .min(1.);
        picture.x = (self.width as f32 - picture.w as f32 * picture.scale) / 2.;
        picture.y = (self.height as f32 - picture.h as f32 * picture.scale) / 2.;
        if !picture.valid() {
            return Err("Unsupported image size".into());
        }
        let mut stage = self.snapshot();
        let id = stage.add_layer(LayerKind::Raster)?;
        stage.rename(id, name)?;
        let i = stage.index(id)?;
        if let Some(t) = &mut stage.timeline {
            t.cels[stage.editing_frame][i].image = Some(picture)
        } else {
            stage.layers[i].image = Some(picture)
        }
        self.install(stage)?;
        Ok(id)
    }
    pub fn position(&mut self, id: u64, x: f32, y: f32, scale: f32) -> Result<(), String> {
        let i = self.index(id)?;
        let slot = self.edit_slot(i);
        let mut v = self.slot_layers(slot).to_vec();
        if v[i].style.locked {
            return Err("Layer locked".into());
        }
        let p = v[i].image.as_mut().ok_or("Select an imported picture")?;
        p.x = x;
        p.y = y;
        p.scale = scale;
        if !p.valid() {
            return Err("Invalid placement".into());
        }
        self.commit(slot, v);
        Ok(())
    }
    pub fn merge_down(&mut self, id: u64, convert: bool) -> Result<u64, String> {
        let i = self.index(id)?;
        if i == 0 {
            return Err("No lower layer".into());
        }
        let low = &self.layers[i - 1];
        let high = &self.layers[i];
        let result = low.id;
        if self
            .stored_layers()
            .any(|l| (l.id == id || l.id == result) && l.vector.is_some())
        {
            return Err("Rasterize vector layers explicitly before merging".into());
        }
        if low.shared != high.shared
            || [low, high].iter().any(|l| {
                l.style.locked
                    || !l.visible
                    || l.style.clip
                    || l.style.solo
                    || l.style.blend != Blend::Normal
            })
        {
            return Err("Merge visible, unlocked Normal layers in the same frame domain. Release clips and solo first.".into());
        }
        let mut stage = self.snapshot();
        let (w, h) = (self.width, self.height);
        let mut failed = false;
        stage.stacks(|v| {
            let top = v.remove(i);
            let bottom = &mut v[i - 1];
            let plain = |l: &Layer| !l.style.masked && l.style.opacity == 1. && l.amount == 0.;
            let append = plain(bottom)
                && plain(&top)
                && top.tiles.is_empty()
                && top.image.is_none()
                && top.strokes.iter().all(|s| !s.erase && !s.atop);
            bottom.kind = LayerKind::Raster;
            if append && !convert && bottom.text.is_none() && top.text.is_none() {
                bottom.strokes.extend(top.strokes);
                return;
            }
            if !convert
                && (bottom.text.is_some()
                    || top.text.is_some()
                    || bottom.moving(true)
                    || top.moving(true)
                    || !top.strokes.is_empty()
                    || !bottom.strokes.is_empty()
                    || bottom.image.is_some()
                    || top.image.is_some()
                    || bottom.style.masked
                    || top.style.masked)
            {
                failed = true;
                return;
            }
            let mut pair = Document::new(w, h);
            pair.layers = vec![bottom.clone(), top];
            pair.frames = self.frames;
            pair.fps = self.fps;
            pair.boil_repeats = self.boil_repeats;
            pair.boil_poses = self.boil_poses;
            bottom.tiles = to_tiles(
                &pair.composite(FrameSample::legacy(0, false), None, true, false),
                w,
            );
            bottom.image = None;
            bottom.text = None;
            bottom.strokes.clear();
            bottom.mask.clear();
            bottom.style.masked = false;
            bottom.style.opacity = 1.;
            bottom.amount = 0.;
        });
        if failed {
            return Err("Conversion required: motion, placement and masks would become pixels at pose zero in every drawing.".into());
        }
        // Normalize placeholder metadata across the authored stack after conversion.
        if convert {
            let s = stage.editing_layers().nth(i - 1).unwrap().style.clone();
            stage.stacks(|v| v[i - 1].style = s.clone());
        }
        self.install(stage)?;
        Ok(result)
    }
}

// PWG8 stores bulk data as little-endian blocks after the JSON layer directory.
// The order follows the serialized layer stack, sorted tile keys and stroke order.
// Empty fields mark buffer positions. This avoids decimal expansion of pixel bytes
// and keeps a long path's exact floating point samples intact.
impl Document {
    fn stored_mut(&mut self) -> impl Iterator<Item = &mut Layer> {
        self.layers.iter_mut().chain(
            self.timeline
                .iter_mut()
                .flat_map(|t| t.cels.iter_mut().flatten()),
        )
    }
    pub(super) fn pack(&self, advanced: bool) -> Result<Vec<u8>, String> {
        let mut head = self.snapshot();
        for l in head.stored_mut() {
            for v in l.tiles.values_mut().chain(l.mask.values_mut()) {
                *v = Default::default();
            }
            if let Some(p) = &mut l.image {
                p.rgba = Default::default();
                p.icc = Default::default();
            }
            for s in &mut l.strokes {
                Arc::make_mut(s).samples = vec![];
            }
        }
        let mut out = vec![0; 4];
        if advanced {
            let mut ids = BTreeMap::new();
            let mut recipes = vec![];
            let slots: Vec<_> = head
                .stored_layers()
                .flat_map(|l| &l.strokes)
                .map(|s| {
                    s.recipe.as_ref().map(|r| {
                        *ids.entry(Arc::as_ptr(r)).or_insert_with(|| {
                            recipes.push(r);
                            recipes.len() - 1
                        })
                    })
                })
                .collect();
            serde_json::to_writer(&mut out, &(&head, recipes, slots)).map_err(|e| e.to_string())?;
        } else {
            serde_json::to_writer(&mut out, &head).map_err(|e| e.to_string())?;
        }
        let n = out.len() as u32;
        out[..4].copy_from_slice(&n.to_le_bytes());
        drop(head);
        for l in self.stored_layers() {
            for v in l.tiles.values().chain(l.mask.values()) {
                out.extend_from_slice(v);
            }
            if let Some(p) = &l.image {
                for v in [&p.rgba, &p.icc] {
                    out.extend((v.len() as u32).to_le_bytes());
                    out.extend_from_slice(v);
                }
            }
            for s in &l.strokes {
                out.extend((s.samples.len() as u32).to_le_bytes());
                for p in &s.samples {
                    out.extend(p.x.to_le_bytes());
                    out.extend(p.y.to_le_bytes());
                    out.extend(p.pressure.to_le_bytes());
                    out.extend(p.time.to_le_bytes());
                }
            }
        }
        Ok(out)
    }
    pub(super) fn unpack(raw: &[u8], advanced: bool) -> Result<Self, String> {
        fn take<'a>(r: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
            let (a, b) = r.split_at_checked(n).ok_or("Incomplete artwork block")?;
            *r = b;
            Ok(a)
        }
        fn word(r: &mut &[u8]) -> Result<u32, String> {
            Ok(u32::from_le_bytes(take(r, 4)?.try_into().unwrap()))
        }
        let mut r = raw;
        let header = (word(&mut r)? as usize)
            .checked_sub(4)
            .ok_or("Invalid layer directory")?;
        let directory = take(&mut r, header)?;
        let mut d: Self = if advanced {
            let (mut doc, recipes, slots): (Self, Vec<Arc<Recipe>>, Vec<Option<usize>>) =
                serde_json::from_slice(directory).map_err(|e| e.to_string())?;
            if slots.len() != doc.stored_layers().map(|l| l.strokes.len()).sum::<usize>()
                || recipes.iter().any(|r| !r.valid())
            {
                return Err("Invalid recipe directory".into());
            }
            for (s, slot) in doc.stored_mut().flat_map(|l| &mut l.strokes).zip(slots) {
                if let Some(i) = slot {
                    Arc::make_mut(s).recipe =
                        Some(recipes.get(i).ok_or("Missing stroke recipe")?.clone());
                }
            }
            doc
        } else {
            serde_json::from_slice(directory).map_err(|e| e.to_string())?
        };
        for l in d.stored_mut() {
            for v in l.tiles.values_mut().chain(l.mask.values_mut()) {
                *v = Arc::new(take(&mut r, TILE_BYTES)?.to_vec());
            }
            if let Some(p) = &mut l.image {
                for v in [&mut p.rgba, &mut p.icc] {
                    let n = word(&mut r)? as usize;
                    *v = Arc::new(take(&mut r, n)?.to_vec());
                }
            }
            for s in &mut l.strokes {
                let n = word(&mut r)?;
                if !(1..=MAX_BRUSH_SAMPLES as u32).contains(&n) {
                    return Err("Invalid sample block".into());
                }
                let stroke = Arc::make_mut(s);
                stroke.samples = Vec::with_capacity(n as usize);
                for _ in 0..n {
                    stroke.samples.push(Sample {
                        x: f32::from_bits(word(&mut r)?),
                        y: f32::from_bits(word(&mut r)?),
                        pressure: f32::from_bits(word(&mut r)?),
                        time: word(&mut r)?,
                    });
                }
            }
        }
        if !r.is_empty() {
            return Err("Unexpected artwork data".into());
        }
        Ok(d)
    }
}

// Keep one presentation (at most the 4096² canvas). Weak inputs prevent
// allocator address reuse without pinning discarded documents in memory.
#[derive(Default)]
pub struct PresentationCache {
    tiles: BTreeMap<(u32, u32), (Vec<StackInput>, Arc<Vec<u8>>)>,
}
struct StackInput {
    paint: Option<std::sync::Weak<Vec<u8>>>,
    mask: Option<std::sync::Weak<Vec<u8>>>,
    clip: bool,
    blend: Blend,
    opacity: f32,
}
impl PartialEq for StackInput {
    fn eq(&self, b: &Self) -> bool {
        let ptr = |v: &Option<std::sync::Weak<Vec<u8>>>| v.as_ref().map(|w| w.as_ptr());
        self.clip == b.clip
            && self.blend == b.blend
            && self.opacity == b.opacity
            && ptr(&self.paint) == ptr(&b.paint)
            && ptr(&self.mask) == ptr(&b.mask)
    }
}
