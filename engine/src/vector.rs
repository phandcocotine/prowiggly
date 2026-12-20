//! Editable vector scenes. Geometry is authoritative. Pose tiles are disposable.
use super::*;
use tiny_skia as sk;
use tools::{Pt, ResultT, dist};
pub type Ink = [u8; 4];
pub fn plus(a: Pt, b: Pt) -> Pt {
    [a[0] + b[0], a[1] + b[1]]
}
pub fn minus(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn mul(a: Pt, t: f32) -> Pt {
    a.map(|v| v * t)
}
pub fn mix(a: Pt, b: Pt, t: f32) -> Pt {
    plus(a, mul(minus(b, a), t))
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Node {
    pub p: Pt,
    pub incoming: Pt,
    pub out: Pt,
    pub linked: bool,
    pub pressure: f32,
}
impl Node {
    pub fn at(p: Pt) -> Self {
        Self {
            p,
            incoming: p,
            out: p,
            linked: false,
            pressure: 1.,
        }
    }
    pub fn map(&mut self, f: impl Fn(Pt) -> Pt) {
        self.p = f(self.p);
        self.incoming = f(self.incoming);
        self.out = f(self.out);
    }
    pub fn handle(&mut self, out: bool, q: Pt) {
        let (a, b) = if out {
            (&mut self.out, &mut self.incoming)
        } else {
            (&mut self.incoming, &mut self.out)
        };
        *a = q;
        if self.linked {
            let len = dist(self.p, *b);
            let v = minus(self.p, q);
            *b = plus(
                self.p,
                mul(
                    v,
                    if len < 0.001 {
                        1.
                    } else {
                        len / dist(self.p, q).max(0.001)
                    },
                ),
            );
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Contour {
    pub nodes: Vec<Node>,
    pub closed: bool,
}
impl Contour {
    pub fn poly(points: &[Pt], closed: bool) -> Self {
        Self {
            nodes: points.iter().copied().map(Node::at).collect(),
            closed,
        }
    }
    pub fn ellipse(a: Pt, b: Pt) -> Self {
        let [x, y] = mix(a, b, 0.5);
        let [w, h] = mul(minus(b, a), 0.5);
        let mut c = Self::poly(&[[x + w, y], [x, y + h], [x - w, y], [x, y - h]], true);
        for (n, v) in c
            .nodes
            .iter_mut()
            .zip([[0., h], [-w, 0.], [0., -h], [w, 0.]])
        {
            n.linked = true;
            n.handle(true, plus(n.p, mul(v, 0.55228475)));
        }
        c
    }
    pub fn smooth(&mut self, i: usize, strength: f32) {
        let n = self.nodes.len();
        let p = self.nodes[i].p;
        let a = if i == 0 && !self.closed {
            p
        } else {
            self.nodes[(i + n - 1) % n].p
        };
        let b = if i + 1 == n && !self.closed {
            p
        } else {
            self.nodes[(i + 1) % n].p
        };
        let v = mul(minus(b, a), strength / 6.);
        let t = &mut self.nodes[i];
        t.incoming = minus(p, v);
        t.out = plus(p, v);
        t.linked = true;
    }
    pub fn insert(&mut self, i: usize, t: f32) -> usize {
        let j = (i + 1) % self.nodes.len();
        let a = self.nodes[i].clone();
        let b = self.nodes[j].clone();
        let r = mix(a.p, a.out, t);
        let s = mix(a.out, b.incoming, t);
        let u = mix(b.incoming, b.p, t);
        let l = mix(r, s, t);
        let h = mix(s, u, t);
        let node = Node {
            p: mix(l, h, t),
            incoming: l,
            out: h,
            pressure: a.pressure * (1. - t) + b.pressure * t,
            linked: true,
        };
        self.nodes[i].out = r;
        self.nodes[j].incoming = u;
        self.nodes.insert(i + 1, node);
        i + 1
    }
    pub fn flatten(&self, tol: f32) -> Vec<(Pt, f32)> {
        fn part(
            a: Pt,
            b: Pt,
            c: Pt,
            d: Pt,
            p: f32,
            q: f32,
            out: &mut Vec<(Pt, f32)>,
            tol: f32,
            depth: u8,
        ) {
            if out.len() >= 65536 {
                return;
            }
            if depth == 0
                || dist(b, mix(a, d, 1. / 3.)).max(dist(c, mix(a, d, 2. / 3.))) < tol
                || a == b && c == d
            {
                out.push((d, q));
                return;
            }
            let (r, s, u) = (mix(a, b, 0.5), mix(b, c, 0.5), mix(c, d, 0.5));
            let (e, f) = (mix(r, s, 0.5), mix(s, u, 0.5));
            let m = mix(e, f, 0.5);
            part(a, r, e, m, p, (p + q) * 0.5, out, tol, depth - 1);
            part(m, f, u, d, (p + q) * 0.5, q, out, tol, depth - 1)
        }
        let mut out = vec![];
        let n = self.nodes.len();
        if n == 0 {
            return out;
        }
        out.push((self.nodes[0].p, self.nodes[0].pressure));
        for i in 0..n - 1 + self.closed as usize {
            let a = &self.nodes[i];
            let b = &self.nodes[(i + 1) % n];
            part(
                a.p, a.out, b.incoming, b.p, a.pressure, b.pressure, &mut out, tol, 10,
            )
        }
        out
    }
    pub fn trim(&mut self, i: usize) -> Option<Self> {
        if self.closed {
            self.nodes.rotate_left(i);
            self.nodes.push(self.nodes[0].clone());
            self.closed = false;
            None
        } else if i > 0 && i + 1 < self.nodes.len() {
            let rest = self.nodes.split_off(i);
            self.nodes.push(rest[0].clone());
            Some(Self {
                nodes: rest,
                closed: false,
            })
        } else {
            None
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Gradient {
    pub radial: bool,
    pub a: Pt,
    pub b: Pt,
    pub stops: Vec<(f32, Ink)>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub paths: Vec<Contour>,
    pub clip: Vec<Contour>,
    pub evenodd: bool,
    pub group: u32,
    pub fill: Option<Ink>,
    pub gradient: Option<Gradient>,
    pub stroke: Option<Ink>,
    pub width: f32,
    pub cap: usize,
    pub join: usize,
    pub dash: Vec<f32>,
    pub offset: f32,
    pub opacity: f32,
    pub blend: Blend,
    pub variable: bool,
    pub taper: [f32; 2],
    pub wig: Option<BrushVariation>,
    pub seed: u32,
}
impl Default for Item {
    fn default() -> Self {
        Self {
            paths: vec![],
            clip: vec![],
            evenodd: false,
            group: 0,
            fill: None,
            gradient: None,
            stroke: Some([27, 43, 77, 255]),
            width: 5.,
            cap: 1,
            join: 1,
            dash: vec![],
            offset: 0.,
            opacity: 1.,
            blend: Blend::Normal,
            variable: false,
            taper: [0.; 2],
            wig: None,
            seed: 1,
        }
    }
}
impl Item {
    pub fn map(&mut self, f: impl Fn(Pt) -> Pt + Copy, scale: f32) {
        for c in self.paths.iter_mut().chain(&mut self.clip) {
            for n in &mut c.nodes {
                n.map(f)
            }
        }
        if let Some(g) = &mut self.gradient {
            g.a = f(g.a);
            g.b = f(g.b);
        }
        self.width *= scale;
        for d in &mut self.dash {
            *d *= scale;
        }
        self.offset *= scale;
    }
    pub fn bounds(&self) -> [Pt; 2] {
        tools::bounds(
            &self
                .paths
                .iter()
                .flat_map(|c| c.nodes.iter().flat_map(|n| [n.p, n.out, n.incoming]))
                .collect::<Vec<_>>(),
        )
    }
    pub fn pose(&self, f: FrameSample, frames: u32) -> Pt {
        if let Some(v) = self.wig.filter(|_| f.wiggle && !f.rest) {
            let index = v.pose(f.motion, frames, self.seed);
            let seed = self.seed ^ (index + 1).wrapping_mul(0x9e3779b9);
            return [
                v.position * (0.7 * (index as f32 - 1.) + 0.3 * noise(seed)),
                v.position * noise(seed ^ 0x85ebca6b),
            ];
        }
        [0.; 2]
    }
    pub fn outline(&self, tol: f32) -> Vec<Contour> {
        let mut out = vec![];
        for path in &self.paths {
            let mut points = path.flatten(tol);
            if !path.closed && points.len() == 2 && self.taper != [0., 0.] {
                let (a, p) = points[0];
                let (b, q) = points[1];
                points = (0..=16)
                    .map(|i| {
                        let t = i as f32 / 16.;
                        (mix(a, b, t), p + (q - p) * t)
                    })
                    .collect();
            }
            let len = points.len();
            if len < 2 {
                continue;
            }
            let mut cumulative = vec![0.];
            for w in points.windows(2) {
                cumulative.push(cumulative.last().unwrap() + dist(w[0].0, w[1].0));
            }
            let total = cumulative[len - 1].max(0.01);
            let mut left = vec![];
            let mut right = vec![];
            for (i, &(p, pressure)) in points.iter().enumerate() {
                let a = points[i.saturating_sub(1)].0;
                let b = points[(i + 1).min(len - 1)].0;
                let tangent = minus(b, a);
                let t = cumulative[i] / total;
                let factor = if path.closed {
                    1.
                } else {
                    (if self.taper[0] == 0. {
                        1.
                    } else {
                        t / self.taper[0]
                    })
                    .min(if self.taper[1] == 0. {
                        1.
                    } else {
                        (1. - t) / self.taper[1]
                    })
                    .min(1.)
                };
                let radius = self.width * 0.5 * pressure * factor;
                let norm = mul([-tangent[1], tangent[0]], radius / dist(a, b).max(0.001));
                left.push(plus(p, norm));
                right.push(minus(p, norm));
            }
            left.extend(right.into_iter().rev());
            out.push(Contour::poly(&left, true));
        }
        out
    }
    pub fn hit(&self, p: Pt, tol: f32) -> bool {
        let mut inside = false;
        for path in &self.paths {
            let flat = path.flatten(0.45);
            for pair in flat.windows(2) {
                let a = pair[0].0;
                let b = pair[1].0;
                let v = minus(b, a);
                let t = minus(p, a);
                let closest = mix(
                    a,
                    b,
                    ((t[0] * v[0] + t[1] * v[1]) / (v[0] * v[0] + v[1] * v[1]).max(0.00001))
                        .clamp(0., 1.),
                );
                if dist(closest, p) <= tol + self.width / 2. {
                    return true;
                }
                if (a[1] > p[1]) != (b[1] > p[1])
                    && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
                {
                    inside = !inside;
                }
            }
        }
        inside && (self.fill.is_some() || self.gradient.is_some())
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    pub items: Vec<Item>,
}
impl Scene {
    pub fn animated(&self) -> bool {
        self.items
            .iter()
            .any(|it| it.wig.is_some_and(|v| v.position > 0.))
    }
    pub fn transform(&mut self, f: impl Fn(Pt) -> Pt + Copy, s: f32) {
        for it in &mut self.items {
            it.map(f, s)
        }
    }
    pub fn bytes(&self) -> usize {
        self.items
            .iter()
            .map(|it| {
                512 + it
                    .paths
                    .iter()
                    .chain(&it.clip)
                    .map(|c| 32 + c.nodes.len() * std::mem::size_of::<Node>())
                    .sum::<usize>()
            })
            .sum()
    }
    pub fn valid(&self, frames: u32) -> ResultT<()> {
        let point = |p: Pt| p.into_iter().all(|x| x.abs() < 1e6);
        if self.items.len() > 4096 || self.bytes() > 16 << 20 {
            return Err("Vector scene exceeds editing budget".into());
        }
        for it in &self.items {
            if it.paths.is_empty()
                || it.paths.iter().chain(&it.clip).any(|c| {
                    c.nodes.is_empty()
                        || c.nodes.len() > 16384
                        || c.nodes.iter().any(|n| {
                            !point(n.p)
                                || !point(n.out)
                                || !point(n.incoming)
                                || !(0.0..=2.).contains(&n.pressure)
                        })
                })
                || it.cap > 2
                || it.join > 2
                || !(0.0..=2048.).contains(&it.width)
                || !(0.0..=1.).contains(&it.opacity)
                || it.dash.len() > 64
                || it.dash.len() % 2 != 0
                || it.dash.iter().any(|d| !(0.01..=65536.).contains(d))
                || !it.offset.is_finite()
                || it.taper.iter().any(|a| !(0.0..=1.).contains(a))
                || it.gradient.as_ref().is_some_and(|g| {
                    !point(g.a)
                        || !point(g.b)
                        || !(2..=128).contains(&g.stops.len())
                        || g.stops.iter().any(|(x, _)| !(0.0..=1.).contains(x))
                })
            {
                return Err("Invalid vector path or style".into());
            }
            if let Some(v) = it.wig {
                v.validate(frames)?
            }
        }
        Ok(())
    }
}

fn path(cs: &[Contour]) -> Option<sk::Path> {
    let mut b = sk::PathBuilder::new();
    for c in cs {
        let Some(n) = c.nodes.first() else { continue };
        b.move_to(n.p[0], n.p[1]);
        let count = c.nodes.len();
        for i in 0..count - 1 + c.closed as usize {
            let a = &c.nodes[i];
            let n = &c.nodes[(i + 1) % count];
            if a.p == a.out && n.incoming == n.p {
                b.line_to(n.p[0], n.p[1]);
            } else {
                b.cubic_to(
                    a.out[0],
                    a.out[1],
                    n.incoming[0],
                    n.incoming[1],
                    n.p[0],
                    n.p[1],
                );
            }
        }
        if c.closed {
            b.close();
        }
    }
    b.finish()
}
fn linear_color([r, g, b, a]: Ink) -> sk::Color {
    sk::Color::from_rgba(
        linear(r as f32 / 255.),
        linear(g as f32 / 255.),
        linear(b as f32 / 255.),
        a as f32 / 255.,
    )
    .unwrap()
}
impl Scene {
    pub fn render(&self, w: u32, h: u32, f: FrameSample, frames: u32) -> TileMap {
        self.render_range(w, h, f, frames, 0..self.items.len(), TileMap::new())
    }
    fn render_range(
        &self,
        w: u32,
        h: u32,
        f: FrameSample,
        frames: u32,
        range: std::ops::Range<usize>,
        mut out: TileMap,
    ) -> TileMap {
        for it in &self.items[range] {
            let Some(p) = path(&it.paths) else { continue };
            let shift = it.pose(f, frames);
            let [a, b] = it.bounds();
            let pad = if it.stroke.is_some() {
                it.width * if it.join == 0 { 2. } else { 1. }
            } else {
                0.
            } + 2.;
            let x = (a[0] + shift[0] - pad).floor().max(0.) as u32;
            let y = (a[1] + shift[1] - pad).floor().max(0.) as u32;
            let width = ((b[0] + shift[0] + pad).ceil() as u32)
                .min(w)
                .saturating_sub(x);
            let height = ((b[1] + shift[1] + pad).ceil() as u32)
                .min(h)
                .saturating_sub(y);
            let Some(mut pix) = sk::Pixmap::new(width, height) else {
                continue;
            };
            let tr = sk::Transform::from_translate(shift[0] - x as f32, shift[1] - y as f32);
            let mut paint = sk::Paint::default();
            paint.anti_alias = true;
            let mask = path(&it.clip).and_then(|clip| {
                let mut mask = sk::Mask::new(width, height)?;
                mask.fill_path(&clip, sk::FillRule::Winding, true, tr);
                Some(mask)
            });
            if let Some(fill) = it.fill {
                paint.set_color(linear_color(fill));
                if let Some(g) = &it.gradient {
                    let a = sk::Point::from_xy(g.a[0], g.a[1]);
                    let b = sk::Point::from_xy(g.b[0], g.b[1]);
                    let stops = g
                        .stops
                        .iter()
                        .map(|(t, c)| sk::GradientStop::new(*t, linear_color(*c)))
                        .collect();
                    let shader = if g.radial {
                        sk::RadialGradient::new(
                            a,
                            0.,
                            a,
                            dist(g.a, g.b),
                            stops,
                            sk::SpreadMode::Pad,
                            Default::default(),
                        )
                    } else {
                        sk::LinearGradient::new(
                            a,
                            b,
                            stops,
                            sk::SpreadMode::Pad,
                            Default::default(),
                        )
                    };
                    if let Some(s) = shader {
                        paint.shader = s
                    }
                }
                pix.fill_path(
                    &p,
                    &paint,
                    if it.evenodd {
                        sk::FillRule::EvenOdd
                    } else {
                        sk::FillRule::Winding
                    },
                    tr,
                    mask.as_ref(),
                );
            }
            if let Some(stroke) = it.stroke.filter(|_| it.width > 0.) {
                paint.set_color(linear_color(stroke));
                if it.variable {
                    if let Some(outline) = path(&it.outline(0.18)) {
                        pix.fill_path(&outline, &paint, sk::FillRule::Winding, tr, mask.as_ref());
                    }
                } else {
                    let st = sk::Stroke {
                        width: it.width,
                        line_cap: [sk::LineCap::Butt, sk::LineCap::Round, sk::LineCap::Square]
                            [it.cap],
                        line_join: [
                            sk::LineJoin::Miter,
                            sk::LineJoin::Round,
                            sk::LineJoin::Bevel,
                        ][it.join],
                        dash: sk::StrokeDash::new(it.dash.clone(), it.offset),
                        ..Default::default()
                    };
                    pix.stroke_path(&p, &paint, &st, tr, mask.as_ref());
                }
            }
            for (j, row) in pix.data().chunks_exact(width as usize * 4).enumerate() {
                let yy = y + j as u32;
                // Work in tile spans so an opaque fill needs one lookup per row, not per pixel.
                let mut xx = x;
                while xx < x + width {
                    let end = ((xx / TILE + 1) * TILE).min(x + width);
                    let span = &row[((xx - x) * 4) as usize..((end - x) * 4) as usize];
                    let k = ((yy % TILE * TILE + xx % TILE) * 4) as usize;
                    let key = (xx / TILE, yy / TILE);
                    xx = end;
                    if span.chunks_exact(4).all(|px| px[3] == 0) {
                        continue;
                    }
                    let tile = out
                        .entry(key)
                        .or_insert_with(|| Arc::new(vec![0; TILE_BYTES]));
                    let dst = &mut Arc::make_mut(tile)[k..k + span.len()];
                    if it.blend == Blend::Normal
                        && it.opacity == 1.
                        && span.chunks_exact(4).all(|px| px[3] == 255)
                    {
                        dst.copy_from_slice(span);
                    } else {
                        for (d, src) in dst.chunks_exact_mut(4).zip(span.chunks_exact(4)) {
                            composite_pixel(d, src, it.opacity, it.blend);
                        }
                    }
                }
            }
        }
        out
    }
}
struct Entry {
    scene: std::sync::Weak<Scene>,
    size: [u32; 2],
    poses: Vec<Pt>,
    base: TileMap,
    tiles: TileMap,
}
thread_local! {static CACHE:std::cell::RefCell<VecDeque<Entry>>=Default::default();}
impl Document {
    pub fn add_vector(&mut self, name: &str) -> ResultT<u64> {
        let mut stage = self.snapshot();
        let id = stage.add_layer(LayerKind::Raster)?;
        stage.rename(id, name)?;
        for layer in stage
            .layers
            .iter_mut()
            .chain(
                stage
                    .timeline
                    .iter_mut()
                    .flat_map(|t| t.cels.iter_mut().flatten()),
            )
            .filter(|l| l.id == id)
        {
            layer.vector = Some(Arc::default());
        }
        self.install(stage)?;
        Ok(id)
    }
    pub fn scene(&self, id: u64) -> Option<&Scene> {
        self.editing_layers()
            .find(|l| l.id == id)?
            .vector
            .as_deref()
    }
    pub fn set_scene(&mut self, id: u64, scene: Scene) -> ResultT<()> {
        scene.valid(self.frames)?;
        let l = self.tool_layer(id)?;
        if l.vector.is_none() {
            return Err("Choose a vector layer".into());
        }
        l.vector = Some(Arc::new(scene));
        Ok(())
    }
    pub(crate) fn validate_vectors(&self, frames: u32) -> ResultT<()> {
        for l in self.stored_layers() {
            if let Some(v) = &l.vector {
                if !l.tiles.is_empty()
                    || !l.strokes.is_empty()
                    || l.text.is_some()
                    || l.image.is_some()
                    || l.amount != 0.
                    || l.shared
                    || l.kind != LayerKind::Raster
                {
                    return Err("Keep vector content in a separate vector layer".into());
                }
                v.valid(frames)?;
            }
        }
        Ok(())
    }
    pub fn resolve_vectors(&self, sample: FrameSample) -> Option<Self> {
        if !self
            .authored_layers(sample.authored)
            .any(|l| l.vector.is_some())
        {
            return None;
        }
        let mut stage = self.snapshot();
        if sample.authored >= self.authored_count() {
            stage.timeline = None;
        }
        let size = [self.width, self.height];
        let frame = sample.authored.min(self.authored_count() - 1);
        let layers = stage
            .timeline
            .as_mut()
            .map_or(&mut stage.layers, |t| &mut t.cels[frame]);
        for l in layers {
            let Some(v) = l.vector.take() else { continue };
            if !l.visible || v.items.is_empty() {
                continue;
            }
            let poses: Vec<_> = v
                .items
                .iter()
                .filter(|it| it.wig.is_some())
                .map(|it| it.pose(sample, self.frames))
                .collect();
            l.tiles = CACHE.with_borrow_mut(|cache| {
                cache.retain(|e| e.scene.strong_count() > 0);
                if let Some(e) = cache.iter().find(|e| {
                    e.scene.as_ptr() == Arc::as_ptr(&v) && e.size == size && e.poses == poses
                }) {
                    return e.tiles.clone();
                }
                // Paint static paths below the first animated object once.
                // Replaying the suffix over shared tiles retains exact blend order.
                let first = v.items.iter().position(|it| it.wig.is_some()).unwrap_or(0);
                let base = cache
                    .iter()
                    .find(|e| e.scene.as_ptr() == Arc::as_ptr(&v) && e.size == size)
                    .map(|e| e.base.clone())
                    .unwrap_or_else(|| {
                        v.render_range(
                            self.width,
                            self.height,
                            sample,
                            self.frames,
                            0..first,
                            TileMap::new(),
                        )
                    });
                let mut tiles = v.render_range(
                    self.width,
                    self.height,
                    sample,
                    self.frames,
                    first..v.items.len(),
                    base.clone(),
                );
                // Reuse identical tiles between held poses, including the GPU residency key.
                if let Some(last) = cache
                    .iter()
                    .rev()
                    .find(|e| e.scene.as_ptr() == Arc::as_ptr(&v) && e.size == size)
                {
                    for (key, pixels) in &mut tiles {
                        if let Some(old) = last.tiles.get(key)
                            && old == pixels
                        {
                            *pixels = old.clone();
                        }
                    }
                }
                let cost = |entries: &VecDeque<Entry>| {
                    entries
                        .iter()
                        .flat_map(|e| e.tiles.values().chain(e.base.values()))
                        .chain(tiles.values())
                        .chain(base.values())
                        .map(Arc::as_ptr)
                        .collect::<BTreeSet<_>>()
                        .len()
                };
                if cost(&VecDeque::new()) <= 256 {
                    while cache.len() >= 12 || cost(cache) > 256 {
                        cache.pop_front();
                    }
                    cache.push_back(Entry {
                        scene: Arc::downgrade(&v),
                        size,
                        poses,
                        base,
                        tiles: tiles.clone(),
                    });
                }
                tiles
            });
        }
        Some(stage)
    }
}

// Planar boundary extraction for pairs of simple closed contours.
// Split at crossings and collinear endpoints. Retain an edge only where
// the Boolean predicate changes side. Ambiguous topology fails atomically.
pub fn boolean(a: &Contour, b: &Contour, op: usize) -> ResultT<Vec<Contour>> {
    if !a.closed || !b.closed || op > 3 {
        return Err("Choose two closed paths".into());
    }
    let flat = |c: &Contour| c.flatten(0.15).into_iter().map(|x| x.0).collect::<Vec<_>>();
    let (a, b) = (flat(a), flat(b));
    if a.len() + b.len() > 1800 {
        return Err("Simplify these contours before combining".into());
    }
    let inside = |p: Pt, c: &[Pt]| {
        c.windows(2).fold(false, |r, e| {
            let [x, y] = e[0];
            let [u, v] = e[1];
            r ^ ((y > p[1]) != (v > p[1]) && p[0] < x + (p[1] - y) * (u - x) / (v - y))
        })
    };
    let keep = |p| {
        let (u, v) = (inside(p, &a), inside(p, &b));
        [u || v, u && !v, u && v, u ^ v][op]
    };
    let cross = |u: Pt, v: Pt| u[0] * v[1] - u[1] * v[0];
    let mut edges: Vec<(Pt, Pt)> = vec![];
    for (shape, other) in [(&a, &b), (&b, &a)] {
        for e in shape.windows(2) {
            let (p, q) = (e[0], e[1]);
            let r = minus(q, p);
            let len = dist(p, q);
            if len < 0.001 {
                continue;
            }
            let mut cuts = vec![0., 1.];
            for t in other.windows(2) {
                let s = minus(t[1], t[0]);
                let det = cross(r, s);
                let v = minus(t[0], p);
                if det.abs() > 1e-6 {
                    let (x, y) = (cross(v, s) / det, cross(v, r) / det);
                    if (0.0..=1.).contains(&x) && (-1e-5..=1.00001).contains(&y) {
                        cuts.push(x)
                    }
                } else if cross(v, r).abs() < 0.0001 * len {
                    for z in t {
                        let v = minus(*z, p);
                        cuts.push(((v[0] * r[0] + v[1] * r[1]) / (len * len)).clamp(0., 1.))
                    }
                }
            }
            cuts.sort_by(f32::total_cmp);
            for segment in cuts.windows(2) {
                let (p, q) = (mix(p, q, segment[0]), mix(p, q, segment[1]));
                if dist(p, q) < 0.001 {
                    continue;
                }
                let mid = mix(p, q, 0.5);
                let n = mul([-r[1], r[0]], 0.003 / len);
                let (left, right) = (keep(plus(mid, n)), keep(minus(mid, n)));
                if left == right {
                    continue;
                }
                let edge = if left { (p, q) } else { (q, p) };
                if !edges
                    .iter()
                    .any(|&(x, y)| dist(x, edge.0) < 0.001 && dist(y, edge.1) < 0.001)
                {
                    edges.push(edge);
                }
                if edges.len() > 4096 {
                    return Err("Too many intersections".into());
                }
            }
        }
    }
    let mut result = vec![];
    while let Some((p, mut q)) = edges.pop() {
        let mut ring = vec![p];
        while dist(p, q) > 0.002 {
            ring.push(q);
            let Some(i) = edges.iter().position(|(x, _)| dist(*x, q) < 0.002) else {
                return Err("Unstable intersection. Move a node and retry.".into());
            };
            q = edges.swap_remove(i).1;
        }
        if ring.len() >= 3 {
            result.push(Contour::poly(&ring, true));
        }
    }
    if result.is_empty() {
        return Err("Empty result. Both originals kept.".into());
    }
    Ok(result)
}
impl Document {
    pub fn isolate_for_svg(&mut self, frame: usize, id: u64) {
        self.layers = self
            .authored_layers(frame)
            .filter(|l| l.id == id)
            .cloned()
            .collect();
        self.timeline = None;
        self.editing_frame = 0;
    }
}
