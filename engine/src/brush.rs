//! Versioned brush recipes. Coordinates are document pixels; time is milliseconds.
//! Textures are embedded masks, never filesystem paths. Stroke snapshots share recipes.
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub id: u64,
}
impl Pattern {
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, String> {
        let mut out = Self {
            width,
            height,
            pixels,
            id: 0,
        };
        out.id = out.digest();
        if !out.valid() {
            return Err("Use a nonempty mask up to 1024 × 1024".into());
        }
        Ok(out)
    }
    fn digest(&self) -> u64 {
        self.pixels
            .iter()
            .fold(((self.width as u64) << 32) | self.height as u64, |h, p| {
                (h ^ *p as u64).wrapping_mul(1099511628211)
            })
    }
    pub fn valid(&self) -> bool {
        (1..=1024).contains(&self.width)
            && (1..=1024).contains(&self.height)
            && self.pixels.len() == (self.width * self.height) as usize
            && self.pixels.iter().any(|v| *v != 0)
            && self.digest() == self.id
    }
    fn value(&self, x: f32, y: f32) -> f32 {
        let (w, h) = (self.width, self.height);
        let (x, y) = (x.rem_euclid(w as f32), y.rem_euclid(h as f32));
        let (i, j) = ((x as u32).min(w - 1), (y as u32).min(h - 1));
        let row = |k: u32| {
            let a = self.pixels[(k * w + i) as usize] as f32;
            let b = self.pixels[(k * w + (i + 1) % w) as usize] as f32;
            a + (b - a) * x.fract()
        };
        (row(j) * (1. - y.fract()) + row((j + 1) % h) * y.fract()) / 255.
    }
}
pub const LINEAR_CURVE: [f32; 5] = [0., 0.25, 0.5, 0.75, 1.];
pub fn response(curve: [f32; 5], v: f32) -> f32 {
    let t = v.clamp(0., 1.) * 4.;
    let i = (t as usize).min(3);
    curve[i] + (curve[i + 1] - curve[i]) * (t - i as f32)
}
pub fn input_pressure(
    force: Option<f32>,
    fallback: f32,
    tilt: Option<[f32; 2]>,
    global: [f32; 5],
    tilt_gain: f32,
) -> f32 {
    let p = force
        .filter(|p| p.is_finite())
        .map_or(fallback, |f| response(global, f));
    let angle = tilt.map_or(0., |[x, y]| x.hypot(y).min(90.) / 90.);
    (p + angle * tilt_gain).clamp(0., 1.)
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Recipe {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<Arc<tools::Mask>>,
    pub version: u8,
    pub tip: Option<Arc<Pattern>>,
    pub grain: Option<Arc<Pattern>>,
    pub aspect: f32,
    pub square: bool,
    pub angle: f32,
    pub orient: bool,
    pub scatter: f32,
    pub count: u8,
    pub jitter: f32,
    pub scale: f32,
    pub grain_angle: f32,
    pub depth: f32,
    pub contrast: f32,
    pub moving: bool,
    pub smoothing: f32,
    pub stabilize: f32,
    pub streamline: f32,
    pub pressure: [f32; 5],
    pub velocity: [f32; 5],
    pub size_pressure: f32,
    pub alpha_pressure: f32,
    pub size_speed: f32,
    pub alpha_speed: f32,
    pub tilt: f32,
    pub start: f32,
    pub end: f32,
    pub flow: f32,
    pub buildup: f32,
    pub hardness: f32,
    pub edge: f32,
    pub hue: f32,
    pub saturation: f32,
    pub brightness: f32,
    pub opacity_jitter: f32,
}
impl Default for Recipe {
    fn default() -> Self {
        Self {
            version: 1,
            clip: None,
            tip: None,
            grain: None,
            aspect: 1.,
            square: false,
            angle: 0.,
            orient: false,
            scatter: 0.,
            count: 1,
            jitter: 0.,
            scale: 2.,
            grain_angle: 0.,
            depth: 0.,
            contrast: 1.,
            moving: false,
            smoothing: 0.,
            stabilize: 0.,
            streamline: 0.,
            pressure: LINEAR_CURVE,
            velocity: LINEAR_CURVE,
            size_pressure: 0.8,
            alpha_pressure: 0.15,
            size_speed: 0.,
            alpha_speed: 0.,
            tilt: 0.,
            start: 0.,
            end: 0.,
            flow: 1.,
            buildup: 1.,
            hardness: 1.,
            edge: 0.,
            hue: 0.,
            saturation: 0.,
            brightness: 0.,
            opacity_jitter: 0.,
        }
    }
}
impl Recipe {
    pub fn valid(&self) -> bool {
        self.renderable() && self.tip.iter().chain(self.grain.iter()).all(|p| p.valid())
    }
    fn renderable(&self) -> bool {
        self.version == 1
            && self.clip.as_ref().is_none_or(|m| m.valid())
            && (1..=8).contains(&self.count)
            && (0.05..=1.).contains(&self.aspect)
            && self.angle.abs() <= 360.
            && self.grain_angle.abs() <= 360.
            && (0.25..=64.).contains(&self.scale)
            && (0.1..=5.).contains(&self.contrast)
            && (0.01..=1.).contains(&self.flow)
            && [self.tilt, self.size_speed, self.alpha_speed]
                .iter()
                .all(|v| v.abs() <= 1.)
            && [
                self.scatter,
                self.jitter,
                self.depth,
                self.smoothing,
                self.stabilize,
                self.streamline,
                self.start,
                self.end,
                self.buildup,
                self.hardness,
                self.edge,
                self.hue,
                self.saturation,
                self.brightness,
                self.opacity_jitter,
                self.size_pressure,
                self.alpha_pressure,
            ]
            .iter()
            .chain(self.pressure.iter())
            .chain(self.velocity.iter())
            .all(|v| (0.0..=1.).contains(v))
            && self.tip.iter().chain(self.grain.iter()).all(|p| {
                (1..=1024).contains(&p.width)
                    && (1..=1024).contains(&p.height)
                    && p.pixels.len() == (p.width * p.height) as usize
            })
    }
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.clip.as_ref().map_or(0, |m| m.data.len())
            + self
                .tip
                .iter()
                .chain(self.grain.iter())
                .map(|p| p.pixels.len())
                .sum::<usize>()
    }
}
#[derive(Clone, Debug)]
pub struct Stamp {
    recipe: Arc<Recipe>,
    base: [f32; 2],
    rotation: (f32, f32),
    grain_rotation: (f32, f32),
    opacity: f32,
    paper: Paper,
    contact: f32,
    settled: bool,
}

fn path(samples: &[Sample], r: &Recipe) -> Vec<Sample> {
    let mut out = samples.to_vec();
    let mut prev = samples[0];
    for i in 1..samples.len() - 1 {
        let (a, b, c) = (samples[i - 1], samples[i], samples[i + 1]);
        let dt = b.time.saturating_sub(a.time) as f32;
        let ease = (1. - r.stabilize * 0.88) * (1. - r.streamline * 0.95 / (1. + dt / 24.));
        let smooth = |x: f32, y: f32, z: f32, last: f32| {
            last + (y + r.smoothing * 0.25 * (x + z - 2. * y) - last) * ease
        };
        out[i].x = smooth(a.x, b.x, c.x, prev.x);
        out[i].y = smooth(a.y, b.y, c.y, prev.y);
        prev = out[i]
    }
    out
}
pub(super) fn fits(samples: &[Sample], brush: Brush, recipe: &Recipe) -> bool {
    let length: f32 = path(samples, recipe)
        .windows(2)
        .map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y))
        .sum();
    ((length / brush.spacing).ceil() as usize) < MAX_DABS / recipe.count as usize
}
fn tint(rgb: [f32; 3], r: &Recipe, k: u32) -> [f32; 3] {
    let [a, b, c] = rgb;
    let max = a.max(b).max(c);
    let d = max - a.min(b).min(c);
    let h = if d == 0. {
        0.
    } else if max == a {
        (b - c) / d
    } else if max == b {
        2. + (c - a) / d
    } else {
        4. + (a - b) / d
    };
    let hue = h + r.hue * 3. * noise(k ^ 43);
    let sat = (d / max.max(0.001) + r.saturation * noise(k ^ 47)).clamp(0., 1.);
    let val = (max + r.brightness * noise(k ^ 51)).clamp(0., 1.);
    [5., 3., 1.].map(|i| {
        let t = (i + hue).rem_euclid(6.);
        linear(val * (1. - sat * t.min(4. - t).clamp(0., 1.)))
    })
}
// Legacy round brushes need stamp coverage only when the canvas has tooth.
pub(super) fn surface_tip(b: Brush) -> Arc<Recipe> {
    static TIPS: [std::sync::OnceLock<Arc<Recipe>>; 2] = [const { std::sync::OnceLock::new() }; 2];
    TIPS[b.dry as usize]
        .get_or_init(|| {
            Arc::new(Recipe {
                depth: if b.dry { 0.78 } else { 0. },
                alpha_pressure: 0.45,
                ..Default::default()
            })
        })
        .clone()
}
pub fn stamps(samples: &[Sample], b: Brush, r: Arc<Recipe>, seed: u32, erase: bool) -> Vec<Dab> {
    build_marks(samples, b, r, seed, erase, false, Paper::None)
}
pub(super) fn build_marks(
    samples: &[Sample],
    b: Brush,
    r: Arc<Recipe>,
    seed: u32,
    erase: bool,
    preview: bool,
    paper: Paper,
) -> Vec<Dab> {
    if !valid_trace(samples) || !b.valid() || !r.renderable() {
        return vec![];
    }
    let path = path(samples, &r);
    let mut distance = vec![0.];
    for p in path.windows(2) {
        distance.push(distance.last().unwrap() + (p[1].x - p[0].x).hypot(p[1].y - p[0].y))
    }
    let length = *distance.last().unwrap();
    let n = (length / b.spacing).ceil() as usize;
    if n >= MAX_DABS / r.count as usize {
        return vec![];
    }
    let mut marks = Vec::with_capacity((n + 1) * r.count as usize);
    let mut j = 0;
    for i in 0..=n {
        let at = (i as f32 * b.spacing).min(length);
        while j + 2 < path.len() && distance[j + 1] < at {
            j += 1;
        }
        let a = path[j];
        let z = path[(j + 1).min(path.len() - 1)];
        let (dx, dy) = (z.x - a.x, z.y - a.y);
        let span = dx.hypot(dy);
        let t = ((at - distance[j]) / span.max(0.0001)).clamp(0., 1.);
        let force = response(r.pressure, a.pressure + (z.pressure - a.pressure) * t);
        let speed = response(
            r.velocity,
            span / (z.time.saturating_sub(a.time).max(1) as f32 * 2.),
        );
        let u = if length > 0. { at / length } else { 0.5 };
        let taper = |v: f32, s: f32| if s == 0. { 1. } else { (v / s).clamp(0.03, 1.) };
        // A growing path has no final length. Bound the two live taper zones
        // so an appended point cannot reshape the entire stroke on every frame.
        // Commit, replay and export still use the full proportional taper.
        let (start, end) = if preview && length > 512. {
            (at / 512., (length - at) / 512.)
        } else {
            (u, 1. - u)
        };
        let settled =
            at < distance[distance.len().saturating_sub(2)] && (r.end == 0. || end >= r.end);
        let size = b.radius
            * (1. - r.size_pressure * (1. - force))
            * (1. + speed * r.size_speed)
            * taper(start, r.start)
            * taper(end, r.end);
        let alpha = (1. - r.alpha_pressure * (1. - force)) * (1. + speed * r.alpha_speed);
        for _ in 0..r.count {
            let k = hash(seed ^ marks.len() as u32);
            let x = a.x + dx * t + noise(k) * r.scatter * b.radius * 2.;
            let y = a.y + dy * t + noise(k ^ 11) * r.scatter * b.radius * 2.;
            let angle = r.angle.to_radians()
                + noise(k ^ 21) * r.jitter * std::f32::consts::PI
                + if r.orient { dy.atan2(dx) } else { 0. };
            let [red, green, blue] = tint(b.color, &r, k);
            marks.push(Dab {
                x,
                y,
                seed: k,
                erase,
                dry: false,
                radius: (size * (1. - r.jitter * (noise(k ^ 5) + 1.) * 0.45)).clamp(0.18, 180.),
                color: [
                    red,
                    green,
                    blue,
                    (alpha * (1. - r.opacity_jitter * (noise(k ^ 13) + 1.) * 0.5)).clamp(0., 1.),
                ],
                stamp: Some(Stamp {
                    recipe: r.clone(),
                    base: [x, y],
                    rotation: angle.sin_cos(),
                    grain_rotation: r.grain_angle.to_radians().sin_cos(),
                    opacity: b.opacity,
                    paper: if erase { Paper::None } else { paper },
                    // Low loads and dry tips ride the peaks. Firmer, slower
                    // strokes seat more pigment without steering the cursor.
                    contact: 0.36 + 0.51 * force
                        - 0.10 * speed
                        - 0.10 * r.depth
                        - 0.10 * (1. - r.flow)
                        - if b.dry { 0.06 } else { 0. },
                    settled,
                }),
            })
        }
    }
    marks
}
impl Stamp {
    pub(crate) fn alpha(&self, d: &Dab, x: f32, y: f32) -> f32 {
        let r = &self.recipe;
        let (s, c) = self.rotation;
        let (u, v) = (
            (c * x + s * y) / d.radius,
            (c * y - s * x) / (d.radius * r.aspect),
        );
        let dist = if r.square {
            u.abs().max(v.abs())
        } else {
            (u * u + v * v).sqrt()
        };
        let aa = 0.5 / d.radius;
        if dist >= 1. + aa {
            return 0.;
        }
        let mut a = ((1. + aa - dist) / (1. - r.hardness + 2. * aa)).clamp(0., 1.);
        if let Some(t) = &r.tip {
            if u.abs() >= 1. || v.abs() >= 1. {
                return 0.;
            }
            a *= t.value(
                (u + 1.) * 0.5 * (t.width - 1) as f32,
                (v + 1.) * 0.5 * (t.height - 1) as f32,
            );
        }
        if r.depth > 0. {
            let [ox, oy] = if r.moving { [0.; 2] } else { self.base };
            let (sn, cs) = self.grain_rotation;
            let gx = ((x + ox) * cs + (y + oy) * sn) / r.scale;
            let gy = ((y + oy) * cs - (x + ox) * sn) / r.scale;
            let grain = if let Some(g) = &r.grain {
                g.value(gx, gy)
            } else {
                let h = (gx.floor() as i32 as u32).wrapping_mul(0x9e3779b9)
                    ^ (gy.floor() as i32 as u32).wrapping_mul(0x85ebca6b);
                0.5 + 0.5 * noise(h)
            };
            a *= 1. - r.depth * (1. - ((grain - 0.5) * r.contrast + 0.5).clamp(0., 1.));
        }
        a * d.color[3] * r.flow * (1. - r.edge * (1. - dist.clamp(0., 1.).powi(4)))
    }
}
// Accumulate in an isolated sparse stroke. Flow controls one impression;
// opacity is applied once when the whole stroke is transferred to the layer.
pub(super) fn transfer(
    tiles: &mut TileMap,
    marks: &[Dab],
    width: u32,
    height: u32,
    budget: usize,
    atop: bool,
) -> Result<(), String> {
    let mut scratch = Coverage::default();
    accumulate(&mut scratch, tiles, marks, width, height, budget, atop)?;
    blend_coverage(tiles, &scratch, marks, budget, atop, None)
}

type Key = (u32, u32);
type InkTile = (Vec<u8>, Vec<u32>);
type Coverage = BTreeMap<Key, Arc<InkTile>>;
type OutputTiles = BTreeMap<
    Key,
    (
        std::sync::Weak<InkTile>,
        Option<std::sync::Weak<Vec<u8>>>,
        Arc<Vec<u8>>,
    ),
>;
fn accumulate(
    scratch: &mut Coverage,
    tiles: &TileMap,
    marks: &[Dab],
    width: u32,
    height: u32,
    budget: usize,
    atop: bool,
) -> Result<(), String> {
    for d in marks {
        let st = d.stamp.as_ref().ok_or("Mixed stroke recipes")?;
        let relief = st.paper.relief();
        let bound = d.radius * if st.recipe.square { 1.415 } else { 1. } + 1.;
        let (x0, y0) = (
            (d.x - bound).floor().max(0.) as u32,
            (d.y - bound).floor().max(0.) as u32,
        );
        let (x1, y1) = (
            ((d.x + bound).ceil() as u32).min(width),
            ((d.y + bound).ceil() as u32).min(height),
        );
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        for ty in y0 / TILE..=(y1 - 1) / TILE {
            for tx in x0 / TILE..=(x1 - 1) / TILE {
                let key = (tx, ty);
                if (atop || d.erase) && !tiles.contains_key(&key) {
                    continue;
                }
                if scratch.len() >= budget && !scratch.contains_key(&key) {
                    return Err("Raster tile budget reached".into());
                }
                let (data, touched) = Arc::make_mut(
                    scratch
                        .entry(key)
                        .or_insert_with(|| Arc::new((vec![0; TILE_BYTES], Vec::new()))),
                );
                for y in y0.max(ty * TILE)..y1.min((ty + 1) * TILE) {
                    for x in x0.max(tx * TILE)..x1.min((tx + 1) * TILE) {
                        let a = st.alpha(d, x as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y);
                        if a <= 0. {
                            continue;
                        }
                        let i = (((y % TILE) * TILE + x % TILE) * 4) as usize;
                        // At the rim there is less contact, breaking up the
                        // silhouette. A new stroke can glaze over these gaps.
                        let (a, limit) = if let Some(map) = relief {
                            let reach = st.contact - (1. - a) * 0.18;
                            let t = ((reach - map[i / 4]) * 2.5 + 0.5).clamp(0., 1.);
                            let limit = 0.035 + 0.965 * t * t * (3. - 2. * t);
                            (a * limit, limit)
                        } else {
                            (a, 1.)
                        };
                        let p = &mut data[i..i + 4];
                        let prev = p[3] as f32 / 255.;
                        let union = a + (1. - a) * prev;
                        // Overlapping impressions in one pass must not flood
                        // the valleys or remove pigment already laid down.
                        let cover = (prev.max(a) + (union - prev.max(a)) * st.recipe.buildup)
                            .min(limit.max(prev));
                        for j in 0..3 {
                            p[j] = quant(
                                (d.color[j] * a + (1. - a) * p[j] as f32 / 255.) * cover / union,
                            )
                        }
                        p[3] = quant(cover);
                        if prev == 0. && p[3] != 0 {
                            touched.push(i as u32);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
fn blend_coverage(
    tiles: &mut TileMap,
    scratch: &Coverage,
    marks: &[Dab],
    budget: usize,
    atop: bool,
    mut outputs: Option<&mut OutputTiles>,
) -> Result<(), String> {
    let st = marks[0].stamp.as_ref().unwrap();
    for (&key, ink) in scratch {
        let (src, touched) = ink.as_ref();
        if touched.is_empty() {
            continue;
        }
        if !tiles.contains_key(&key) && tiles.len() >= budget {
            return Err("Raster tile budget reached".into());
        }
        let base = tiles.get(&key);
        if (atop || marks[0].erase) && base.is_none() {
            continue;
        }
        if let Some((prev, under, result)) = outputs.as_ref().and_then(|o| o.get(&key))
            && prev.as_ptr() == Arc::as_ptr(ink)
            && under.as_ref().map(|v| v.as_ptr()) == base.map(Arc::as_ptr)
        {
            tiles.insert(key, result.clone());
            continue;
        }
        let under = outputs.as_ref().and_then(|_| base.map(Arc::downgrade));
        let dst = Arc::make_mut(
            tiles
                .entry(key)
                .or_insert_with(|| Arc::new(vec![0; TILE_BYTES])),
        );
        for &offset in touched {
            let i = offset as usize;
            let opacity = st.opacity
                * st.recipe.clip.as_ref().map_or(1., |m| {
                    m.at(
                        key.0 * TILE + offset / 4 % TILE,
                        key.1 * TILE + offset / 4 / TILE,
                    )
                });
            let s = &src[i..i + 4];
            let p = &mut dst[i..i + 4];
            let mut rgba: [u8; 4] = std::array::from_fn(|i| (s[i] as f32 * opacity).round() as u8);
            if atop {
                for j in 0..3 {
                    rgba[j] = ((rgba[j] as u32 * p[3] as u32 + 127) / 255) as u8
                }
                let a = p[3];
                over(p, &rgba, false);
                p[3] = a;
                for v in &mut p[..3] {
                    *v = (*v).min(a)
                }
            } else {
                over(p, &rgba, marks[0].erase)
            }
        }
        if let Some(cache) = outputs.as_mut() {
            cache.insert(key, (Arc::downgrade(ink), under, tiles[&key].clone()));
        }
    }
    Ok(())
}

impl Document {
    /// Join consecutive chunks from the same held pointer only. An intervening
    /// edit, undo or redo invalidates the continuation token.
    pub fn join_ink_chunk(&mut self, previous: u64) {
        if self.undo.len() >= 2
            && self.undo.back().is_some_and(|r| r.content_id == previous)
            && self.content_id == previous.wrapping_add(1)
        {
            self.undo.pop_back();
            let mut original = self.undo.pop_back().unwrap();
            original.displaced = self.displaced(&original);
            self.undo.push_back(original);
        }
    }
    pub fn paint_recipe(
        &mut self,
        id: u64,
        samples: Vec<Sample>,
        brush: Brush,
        recipe: Arc<Recipe>,
        seed: u32,
        erase: bool,
        variation: Option<BrushVariation>,
        boil: f32,
    ) -> Result<u64, String> {
        let i = self.index(id)?;
        let l = &self.layers[i];
        if self.scene(id).is_some() && self.mask_target != Some(id) {
            return Err("Use the Vector tools or a paint layer for textured marks".into());
        }
        if l.text.is_some() {
            return Err("Edit the text, rasterize it, or paint on another layer".into());
        }
        if l.style.locked {
            return Err("Layer locked".into());
        }
        if !recipe.valid()
            || !brush.valid()
            || !valid_trace(&samples)
            || !(0.0..=64.).contains(&boil)
        {
            return Err("Invalid brush input".into());
        }
        if !fits(&samples, brush, &recipe) {
            return Err("Too many stamps in one stroke. Increase spacing or reduce count.".into());
        }
        if self.mask_target == Some(id) && l.style.masked {
            return self.paint_mask(i, &stamps(&samples, brush, recipe, seed, erase));
        }
        if l.style.alpha && erase {
            return Err("Turn off alpha lock to erase".into());
        }
        if (variation.is_some() || boil > 0.) && (erase || l.shared) {
            return Err("Erasures and shared backgrounds stay static".into());
        }
        if let Some(v) = variation {
            v.validate(self.frames)?;
            if boil > 0. {
                return Err("Choose either wiggle or Line Boil".into());
            }
        }
        let paper = if erase { Paper::None } else { self.paper() };
        let slot = self.edit_slot(i);
        let target = &self.slot_layers(slot)[i];
        let atop = target.style.alpha;
        if variation.is_some()
            || boil > 0.
            || target.kind == LayerKind::Procedural
            || !target.strokes.is_empty()
            || target.image.is_some()
        {
            return self.retain_stroke(
                i,
                Stroke {
                    paper,
                    recipe: Some(recipe),
                    atop,
                    id: self.next_id,
                    samples,
                    brush,
                    seed,
                    amount: boil,
                    version: 1,
                    variation,
                    erase,
                },
            );
        }
        let mut layers = self.slot_layers(slot).to_vec();
        let ceiling = MAX_TILES
            - self
                .stored_layers()
                .map(|l| l.tiles.len() + l.mask.len())
                .sum::<usize>()
            + target.tiles.len();
        let marks = build_marks(&samples, brush, recipe, seed, erase, false, paper);
        stamp_mode(
            &mut layers[i].tiles,
            &marks,
            self.width,
            self.height,
            ceiling,
            atop,
        )?;
        let id = self.take_id()?;
        self.commit(slot, layers);
        Ok(id)
    }
    pub fn recipe_preview(
        &self,
        samples: &[Sample],
        brush: Brush,
        recipe: Arc<Recipe>,
        seed: u32,
        erase: bool,
        variation: Option<BrushVariation>,
        sample: FrameSample,
    ) -> Vec<Dab> {
        let paper = if self.mask_target.is_some() || erase {
            Paper::None
        } else {
            self.paper()
        };
        let mut d = build_marks(
            samples,
            brush,
            recipe,
            seed,
            erase,
            variation.is_some(),
            paper,
        );
        if let Some(v) = variation.filter(|_| sample.wiggle && !sample.rest) {
            v.apply(
                &mut d,
                brush.spacing,
                seed,
                v.pose(sample.motion, self.frames, seed),
            );
        }
        d
    }
    // Resolve only layers with custom stamps; untouched GPU tiles keep their Arc identity.
    pub fn prepare_brush_layers(
        &self,
        cache: &mut PoseCache,
        f: FrameSample,
        live: Option<(u64, &[Dab])>,
    ) -> Result<Option<Self>, String> {
        // Keep the final preview around for the first replay of each pose.
        if live.is_some() {
            cache.replays = 3
        } else if cache.replays > 0 {
            cache.replays -= 1
        } else {
            cache.live.clear()
        }
        let needs = |l: &Layer| l.strokes.iter().any(|s| s.recipe.is_some());
        if !self.authored_layers(f.authored).any(needs)
            && !live.is_some_and(|(_, d)| d.first().is_some_and(|m| m.stamp.is_some()))
        {
            return Ok(None);
        }
        let mut stage = Document::new(self.width, self.height);
        stage.frames = self.frames;
        stage.fps = self.fps;
        stage.boil_poses = self.boil_poses;
        stage.boil_repeats = self.boil_repeats;
        stage.layers = self.authored_layers(f.authored).cloned().collect();
        for l in &mut stage.layers {
            let overlay = live.filter(|(id, _)| *id == l.id);
            if !l.visible || (!needs(l) && overlay.is_none()) {
                continue;
            }
            if let Some(image) = l.image.take() {
                l.tiles = image.tiles(self.width, self.height);
            }
            if !l.strokes.is_empty() {
                cache.resolve(l, f, self.timing(), [self.width, self.height])?;
            }
            if let Some((_, d)) = overlay {
                let mask = self.mask_target == Some(l.id) && l.style.masked;
                if !l.style.locked || mask {
                    let tiles = if mask { &mut l.mask } else { &mut l.tiles };
                    cache.overlay(tiles, d, [self.width, self.height], !mask && l.style.alpha)?;
                }
                l.amount = 0.;
            }
        }
        Ok(Some(stage))
    }
}

impl BrushVariation {
    pub fn pose_index(&self, clock: u32, frames: u32, seed: u32) -> u32 {
        self.pose(clock, frames, seed)
    }
}
impl Document {
    /// Dedicated single-layer preview canvas, using the same transfer as a committed mark.
    pub fn stamp_preview(&mut self, dabs: &[Dab]) {
        stamp_tiles(
            &mut self.layers[0].tiles,
            dabs,
            self.width,
            self.height,
            MAX_TILES,
        )
        .expect("single preview layer fits");
    }
}

// Cache a resolved prefix, never the in-progress mark. Weak keys allow undo history
// to release its paths while preventing an allocator address reuse from hitting.
#[derive(Default)]
pub struct PoseCache {
    held: VecDeque<HeldLayer>,
    live: VecDeque<LiveInk>,
    replays: u8,
}

// Keep independent coverage for the three held poses. Weak tile identities
// prevent a changed, erased or undone base from reusing stale composite pixels.
struct LiveInk {
    size: [u32; 2],
    atop: bool,
    prefix: Vec<Dab>,
    coverage: Coverage,
    outputs: OutputTiles,
}
fn equal_stamp(a: &Dab, b: &Dab) -> bool {
    let (Some(x), Some(y)) = (&a.stamp, &b.stamp) else {
        return false;
    };
    Arc::ptr_eq(&x.recipe, &y.recipe)
        && a.x == b.x
        && a.y == b.y
        && a.radius == b.radius
        && a.color == b.color
        && a.seed == b.seed
        && a.erase == b.erase
        && x.base == y.base
        && x.rotation == y.rotation
        && x.opacity == y.opacity
        && x.paper == y.paper
        && (x.paper.plain() || x.contact == y.contact)
}
impl PoseCache {
    fn overlay(
        &mut self,
        tiles: &mut TileMap,
        marks: &[Dab],
        size: [u32; 2],
        atop: bool,
    ) -> Result<(), String> {
        let [w, h] = size;
        if marks.len() < 32 || marks[0].stamp.is_none() || marks[0].erase || atop {
            return stamp_mode(tiles, marks, w, h, MAX_TILES, atop);
        }
        let stable = marks.partition_point(|d| d.stamp.as_ref().is_some_and(|s| s.settled));
        if stable == 0 {
            return stamp_mode(tiles, marks, w, h, MAX_TILES, atop);
        }
        let hit = self.live.iter().rposition(|entry| {
            entry.size == size
                && entry.atop == atop
                && entry.prefix.len() <= stable
                && entry
                    .prefix
                    .iter()
                    .zip(marks)
                    .all(|(a, b)| equal_stamp(a, b))
        });
        let mut entry = hit
            .and_then(|i| self.live.remove(i))
            .unwrap_or_else(|| LiveInk {
                size,
                atop,
                prefix: vec![],
                coverage: Coverage::new(),
                outputs: OutputTiles::new(),
            });
        let extra = &marks[entry.prefix.len()..stable];
        accumulate(&mut entry.coverage, tiles, extra, w, h, MAX_TILES, atop)?;
        entry.prefix.extend_from_slice(extra);
        // Only tiles touching the tentative end are copied. Its coverage
        // never becomes part of the next frame's settled prefix.
        let mut frame = entry.coverage.clone();
        accumulate(&mut frame, tiles, &marks[stable..], w, h, MAX_TILES, atop)?;
        blend_coverage(
            tiles,
            &frame,
            marks,
            MAX_TILES,
            atop,
            Some(&mut entry.outputs),
        )?;
        self.live.push_back(entry);
        while self.live.len() > 3
            || self
                .live
                .iter()
                .map(|e| e.coverage.len() + e.outputs.len())
                .sum::<usize>()
                > 384
        {
            self.live.pop_front();
        }
        Ok(())
    }
}
struct HeldLayer {
    layer: u64,
    size: [u32; 2],
    base: Vec<((u32, u32), std::sync::Weak<Vec<u8>>)>,
    paths: Vec<(std::sync::Weak<Stroke>, Option<u32>)>,
    tiles: TileMap,
}
impl PoseCache {
    fn resolve(
        &mut self,
        l: &mut Layer,
        f: FrameSample,
        time: AnimationTiming,
        size: [u32; 2],
    ) -> Result<(), String> {
        let pose = |s: &Stroke| {
            if f.rest {
                None
            } else if let Some(v) = s.variation {
                f.wiggle.then(|| v.pose(f.motion, time.frames, s.seed))
            } else if s.amount > 0. {
                Some(time.pose(f.motion))
            } else {
                None
            }
        };
        let hit = self.held.iter().rposition(|c| {
            c.layer == l.id
                && c.size == size
                && c.base.len() == l.tiles.len()
                && c.paths.len() <= l.strokes.len()
                && c.base
                    .iter()
                    .zip(&l.tiles)
                    .all(|((key, ptr), (k, t))| key == k && ptr.as_ptr() == Arc::as_ptr(t))
                && c.paths
                    .iter()
                    .zip(&l.strokes)
                    .all(|((ptr, p), s)| ptr.as_ptr() == Arc::as_ptr(s) && *p == pose(s))
        });
        let mut entry = if let Some(i) = hit {
            self.held.remove(i).unwrap()
        } else {
            HeldLayer {
                layer: l.id,
                size,
                base: l
                    .tiles
                    .iter()
                    .map(|(k, v)| (*k, Arc::downgrade(v)))
                    .collect(),
                paths: vec![],
                tiles: l.tiles.clone(),
            }
        };
        for s in l.strokes.iter().skip(entry.paths.len()) {
            let p = pose(s);
            let dabs = s.dabs_for_pose(p.unwrap_or(0), p.is_none());
            if !self.live.is_empty()
                && s.variation.is_some()
                && dabs.len() >= 32
                && self.live.iter().any(|c| {
                    c.prefix
                        .first()
                        .is_some_and(|first| equal_stamp(first, &dabs[0]))
                })
            {
                self.overlay(&mut entry.tiles, &dabs, size, s.atop)?;
            } else {
                stamp_mode(&mut entry.tiles, &dabs, size[0], size[1], MAX_TILES, s.atop)?;
            }
            entry.paths.push((Arc::downgrade(s), p));
        }
        l.tiles = entry.tiles.clone();
        l.strokes.clear();
        if entry.tiles.len() <= 256 {
            self.held.push_back(entry);
            while self.held.len() > 16
                || self.held.iter().map(|e| e.tiles.len()).sum::<usize>() > 384
            {
                self.held.pop_front();
            }
        }
        Ok(())
    }
}
