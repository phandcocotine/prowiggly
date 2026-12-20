//! Pixel operations are staged on a snapshot. Surfaces use premultiplied linear sRGB.
use super::*;
pub type Pt = [f32; 2];
pub type Pixel = [u8; 4];
pub type ResultT<T> = Result<T, String>;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TypeLayer {
    pub body: String,
    pub family: String,
    pub size: f32,
    pub pos: Pt,
    pub angle: f32,
    pub scale: f32,
    pub tracking: f32,
    pub leading: f32,
    pub bold: bool,
    pub italic: bool,
    pub align: usize,
    pub color: [u8; 3],
}
impl Default for TypeLayer {
    fn default() -> Self {
        Self {
            body: "Sun chase".into(),
            family: "Segoe UI".into(),
            size: 52.,
            pos: [40., 40.],
            angle: 0.,
            scale: 1.,
            tracking: 0.,
            leading: 1.2,
            bold: false,
            italic: false,
            align: 0,
            color: [25, 38, 54],
        }
    }
}
impl TypeLayer {
    pub fn valid(&self) -> bool {
        self.body.len() <= 8192
            && self.family.len() <= 200
            && self.align <= 2
            && (4.0..=600.).contains(&self.size)
            && (0.01..=20.).contains(&self.scale)
            && self.angle.is_finite()
            && self.pos.iter().all(|x| x.is_finite())
            && self.tracking.abs() <= 100.
            && (0.2..=8.).contains(&self.leading)
    }
}
pub fn dist(a: Pt, b: Pt) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
pub fn bounds(points: &[Pt]) -> [Pt; 2] {
    let mut lo = [f32::MAX; 2];
    let mut hi = [f32::MIN; 2];
    for p in points {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i])
        }
    }
    [lo, hi]
}
pub fn polygon(path: &[Pt], p: Pt) -> bool {
    let mut odd = false;
    let mut b = *path.last().unwrap();
    for &a in path {
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            odd = !odd
        }
        b = a;
    }
    odd
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Mask {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}
impl Mask {
    pub fn valid(&self) -> bool {
        (1..=4096).contains(&self.w)
            && (1..=4096).contains(&self.h)
            && self.data.len() == (self.w * self.h) as usize
    }
    pub fn new(w: u32, h: u32, v: u8) -> Self {
        Self {
            w,
            h,
            data: vec![v; (w * h) as usize],
        }
    }
    pub fn at(&self, x: u32, y: u32) -> f32 {
        if x < self.w && y < self.h {
            self.data[(y * self.w + x) as usize] as f32 / 255.
        } else {
            0.
        }
    }
    pub fn region(&self) -> Option<[Pt; 2]> {
        let mut x0 = self.w;
        let mut y0 = self.h;
        let (mut x1, mut y1) = (0, 0);
        for (i, &v) in self.data.iter().enumerate() {
            if v > 0 {
                let (x, y) = (i as u32 % self.w, i as u32 / self.w);
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1)
            }
        }
        (x0 < x1).then_some([[x0 as f32, y0 as f32], [x1 as f32, y1 as f32]])
    }
    pub fn shape(w: u32, h: u32, points: &[Pt]) -> Self {
        let mut m = Self::new(w, h, 0);
        if points.len() < 3 {
            return m;
        }
        let [lo, hi] = bounds(points);
        // Scanline intersections, two subrows per pixel.
        for y in (lo[1] as u32)..(hi[1].ceil() as u32).min(h) {
            for dy in [0.25, 0.75] {
                let fy = y as f32 + dy;
                let mut xs = Vec::new();
                let mut b = *points.last().unwrap();
                for &a in points {
                    if (a[1] > fy) != (b[1] > fy) {
                        xs.push(a[0] + (fy - a[1]) * (b[0] - a[0]) / (b[1] - a[1]))
                    }
                    b = a
                }
                xs.sort_by(f32::total_cmp);
                for pair in xs.chunks_exact(2) {
                    for x in pair[0] as u32..(pair[1].ceil() as u32).min(w) {
                        let v = &mut m.data[(y * w + x) as usize];
                        *v = v.saturating_add(
                            ((pair[1].min(x as f32 + 1.) - pair[0].max(x as f32)) * 128.).round()
                                as u8,
                        );
                    }
                }
            }
        }
        m
    }
    pub fn invert(&mut self) {
        for v in &mut self.data {
            *v = 255 - *v
        }
    }
    pub fn combine(&mut self, b: &Self, mode: usize) {
        for (a, &z) in self.data.iter_mut().zip(&b.data) {
            *a = match mode {
                1 => (*a).max(z),
                2 => ((*a as u16 * (255 - z as u16) + 127) / 255) as u8,
                3 => (*a).min(z),
                _ => z,
            }
        }
    }
    pub fn morph(&mut self, n: i32) {
        if n == 0 {
            return;
        }
        let grow = n > 0;
        let r = n.unsigned_abs().min(128) as usize;
        for vertical in [false, true] {
            let (len, rows, step, base) = if vertical {
                (self.h, self.w, self.w, 1)
            } else {
                (self.w, self.h, 1, self.w)
            };
            let mut out = vec![0; self.data.len()];
            for j in 0..rows {
                let mut q = VecDeque::<(usize, u8)>::new();
                for i in 0..len as usize + r {
                    if i < len as usize {
                        let v = self.data[(j * base) as usize + i * step as usize];
                        while q
                            .back()
                            .is_some_and(|p| if grow { p.1 <= v } else { p.1 >= v })
                        {
                            q.pop_back();
                        }
                        q.push_back((i, v))
                    }
                    if i < r {
                        continue;
                    }
                    while q.front().is_some_and(|p| p.0 + 2 * r < i) {
                        q.pop_front();
                    }
                    out[(j * base) as usize + (i - r) * step as usize] =
                        if !grow && (i < 2 * r || i >= len as usize) {
                            0
                        } else {
                            q[0].1
                        };
                }
            }
            self.data = out
        }
    }
    pub fn feather(&mut self, r: usize) {
        if r == 0 {
            return;
        }
        let r = r.min(128);
        for _ in 0..2 {
            for (len, step, rows, base) in
                [(self.w, 1, self.h, self.w), (self.h, self.w, self.w, 1)]
            {
                let mut sums = vec![0u32; len as usize + 1];
                for j in 0..rows {
                    let index = |i: usize| (j * base) as usize + i * step as usize;
                    for i in 0..len as usize {
                        sums[i + 1] = sums[i] + self.data[index(i)] as u32
                    }
                    for i in 0..len as usize {
                        let l = i.saturating_sub(r);
                        let h = (i + r + 1).min(len as usize);
                        self.data[index(i)] = ((sums[h] - sums[l]) / (h - l) as u32) as u8
                    }
                }
            }
        }
    }
}
pub fn color(c: [u8; 3], a: f32) -> Pixel {
    let rgb = c.map(|v| quant(linear(v as f32 / 255.) * a));
    [rgb[0], rgb[1], rgb[2], quant(a)]
}
fn straight(c: Pixel) -> [f32; 3] {
    std::array::from_fn(|k| c[k] as f32 / c[3].max(1) as f32)
}
fn mul(p: Pixel, a: f32) -> Pixel {
    p.map(|v| (v as f32 * a).round() as u8)
}
pub fn mix(a: Pixel, b: Pixel, t: f32) -> Pixel {
    std::array::from_fn(|k| (a[k] as f32 * (1. - t) + b[k] as f32 * t).round() as u8)
}
#[derive(Clone)]
pub struct Surface {
    pub w: u32,
    pub h: u32,
    pub px: Vec<Pixel>,
}
impl Surface {
    pub fn blank(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            px: vec![[0; 4]; (w * h) as usize],
        }
    }
    fn tiles(w: u32, h: u32, tiles: &TileMap) -> Self {
        let mut s = Self::blank(w, h);
        for (&(tx, ty), data) in tiles {
            for y in 0..TILE.min(h - ty * TILE) {
                for x in 0..TILE.min(w - tx * TILE) {
                    let i = ((y * TILE + x) * 4) as usize;
                    s.px[((ty * TILE + y) * w + tx * TILE + x) as usize] =
                        data[i..i + 4].try_into().unwrap();
                }
            }
        }
        s
    }
    fn replace_tiles(&self, tiles: &mut TileMap) {
        let mut next = self.pack();
        for (k, tile) in &mut next {
            if let Some(prior) = tiles.get(k)
                && prior == tile
            {
                *tile = prior.clone()
            }
        }
        *tiles = next;
    }
    pub fn pack(&self) -> TileMap {
        studio::to_tiles(self.px.as_flattened(), self.w)
    }
    pub fn get(&self, x: i32, y: i32) -> Pixel {
        if x >= 0 && y >= 0 && x < self.w as i32 && y < self.h as i32 {
            self.px[y as usize * self.w as usize + x as usize]
        } else {
            [0; 4]
        }
    }
    pub fn sample(&self, x: f32, y: f32, mode: usize) -> Pixel {
        if mode == 0 {
            return self.get(x.round() as i32, y.round() as i32);
        }
        if !x.is_finite() || !y.is_finite() || x.abs() > 10000. || y.abs() > 10000. {
            return [0; 4];
        }
        let (a, b) = (x.floor() as i32, y.floor() as i32);
        let (u, v) = (x - a as f32, y - b as f32);
        if mode == 1 {
            return mix(
                mix(self.get(a, b), self.get(a + 1, b), u),
                mix(self.get(a, b + 1), self.get(a + 1, b + 1), u),
                v,
            );
        }
        let kernel = |x: f32| {
            let t = x.abs();
            if t < 1. {
                1. + t * t * (1.5 * t - 2.5)
            } else if t < 2. {
                2. + t * (-4. + t * (2.5 - 0.5 * t))
            } else {
                0.
            }
        };
        let mut p = [0f32; 4];
        for j in -1..=2 {
            for i in -1..=2 {
                let w = kernel(i as f32 - u) * kernel(j as f32 - v);
                let q = self.get(a + i, b + j);
                for k in 0..4 {
                    p[k] += q[k] as f32 * w
                }
            }
        }
        let alpha = p[3].round() as u8;
        p.map(|v| (v.round() as u8).min(alpha))
    }
    pub fn selected(&self, m: &Mask) -> Self {
        let mut out = self.clone();
        for (p, &v) in out.px.iter_mut().zip(&m.data) {
            *p = mul(*p, v as f32 / 255.)
        }
        out
    }
    pub fn flood(
        &self,
        p: Pt,
        tolerance: u8,
        connected: bool,
        gap: i32,
        grow: i32,
        aa: bool,
    ) -> Mask {
        let (w, h) = (self.w, self.h);
        let mut mask = Mask::new(w, h, 0);
        if p[0] < 0. || p[1] < 0. || p[0] >= w as f32 || p[1] >= h as f32 {
            return mask;
        }
        let seed = p[1] as usize * w as usize + p[0] as usize;
        let sample = self.px[seed];
        for (dst, c) in mask.data.iter_mut().zip(&self.px) {
            let d = c
                .iter()
                .zip(sample)
                .map(|(&a, b)| a.abs_diff(b))
                .max()
                .unwrap();
            *dst = if d <= tolerance { 255 } else { 0 }
        }
        if connected {
            mask.morph(-gap);
            let mut found = Mask::new(w, h, 0);
            let mut todo = VecDeque::new();
            let nearest = if mask.data[seed] > 0 {
                Some(seed)
            } else {
                (-gap..=gap)
                    .flat_map(|y| (-gap..=gap).map(move |x| (x, y)))
                    .filter_map(|(dx, dy)| {
                        let (x, y) = (p[0] as i32 + dx, p[1] as i32 + dy);
                        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                            return None;
                        }
                        let i = (y * w as i32 + x) as usize;
                        (mask.data[i] != 0).then_some((dx * dx + dy * dy, i))
                    })
                    .min()
                    .map(|p| p.1)
            };
            let w = w as usize;
            if let Some(i) = nearest {
                todo.push_back(i);
                mask.data[i] = 0;
            }
            while let Some(i) = todo.pop_front() {
                found.data[i] = 255;
                let len = mask.data.len();
                let mut add = |n: usize| {
                    if mask.data[n] != 0 {
                        mask.data[n] = 0;
                        todo.push_back(n)
                    }
                };
                if i % w != 0 {
                    add(i - 1)
                }
                if i % w + 1 < w {
                    add(i + 1)
                }
                if i >= w {
                    add(i - w)
                }
                if i + w < len {
                    add(i + w)
                }
            }
            mask = found;
            mask.morph(gap);
        }
        if aa {
            let old = mask.data.clone();
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) as usize;
                    if old[i] > 0 {
                        continue;
                    }
                    let touches = (x > 0 && old[i - 1] > 0)
                        || (x + 1 < w && old[i + 1] > 0)
                        || (y > 0 && old[i - w as usize] > 0)
                        || (y + 1 < h && old[i + w as usize] > 0);
                    if touches {
                        let delta = self.px[i]
                            .iter()
                            .zip(sample)
                            .map(|(&a, b)| a.abs_diff(b))
                            .max()
                            .unwrap();
                        mask.data[i] = 255 - delta
                    }
                }
            }
        }
        mask.morph(grow);
        mask
    }
    pub fn fill(&mut self, m: &Mask, p: Pixel) {
        for (dst, &k) in self.px.iter_mut().zip(&m.data) {
            if k > 0 {
                over(dst, &mul(p, k as f32 / 255.), false)
            }
        }
    }
    pub fn gradient(&mut self, a: Pt, b: Pt, radial: bool, stops: &[(f32, Pixel)]) {
        let d = dist(a, b).max(0.01);
        let w = self.w as usize;
        for (i, p) in self.px.iter_mut().enumerate() {
            let pt = [(i % w) as f32 + 0.5, (i / w) as f32 + 0.5];
            let t = if radial {
                dist(pt, a) / d
            } else {
                ((pt[0] - a[0]) * (b[0] - a[0]) + (pt[1] - a[1]) * (b[1] - a[1])) / (d * d)
            };
            let j = stops.partition_point(|s| s.0 < t).clamp(1, stops.len() - 1);
            let (x, u) = stops[j - 1];
            let (y, v) = stops[j];
            over(
                p,
                &mix(u, v, ((t - x) / (y - x).max(0.0001)).clamp(0., 1.)),
                false,
            )
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Warp {
    pub rect: [Pt; 2],
    pub offset: Pt,
    pub scale: Pt,
    pub degrees: f32,
    pub mesh: usize,
    pub nodes: Vec<Pt>,
    pub filter: usize,
}
impl Warp {
    pub fn new(rect: [Pt; 2]) -> Self {
        Self {
            rect,
            offset: [0.; 2],
            scale: [1.; 2],
            degrees: 0.,
            mesh: 0,
            nodes: vec![],
            filter: 1,
        }
    }
    pub fn grid(&mut self, n: usize) {
        self.mesh = n;
        self.nodes.clear();
        if n == 0 {
            return;
        }
        let [lo, hi] = self.rect;
        for y in 0..=n {
            for x in 0..=n {
                self.nodes.push(std::array::from_fn(|k| {
                    lo[k] + (hi[k] - lo[k]) * [x, y][k] as f32 / n as f32
                }))
            }
        }
    }
    pub fn map(&self, p: Pt, back: bool) -> Pt {
        let [a, b] = self.rect;
        let (cx, cy) = ((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5);
        let (s, c) = self.degrees.to_radians().sin_cos();
        let [dx, dy] = self.offset;
        let [u, v] = self.scale;
        if back {
            let (x, y) = (p[0] - cx - dx, p[1] - cy - dy);
            [cx + (x * c + y * s) / u, cy + (y * c - x * s) / v]
        } else {
            let (x, y) = ((p[0] - cx) * u, (p[1] - cy) * v);
            [cx + dx + x * c - y * s, cy + dy + x * s + y * c]
        }
    }
    pub fn apply(&self, src: &Surface, mask: Option<&Mask>, w: u32, h: u32) -> Surface {
        if self.mesh == 0
            && self.scale == [1., 1.]
            && self.degrees == 0.
            && self.offset == [0., 0.]
            && (w, h) == (src.w, src.h)
        {
            return src.clone();
        }
        let [lo, hi] = self.rect;
        // With a pinned mesh this is a deformation inside a fixed region. Apply
        // the feather once as destination coverage, never as two partial erases.
        let n = self.mesh;
        let pinned = n > 1
            && self.scale == [1., 1.]
            && self.offset == [0.; 2]
            && self.degrees == 0.
            && self.nodes.iter().enumerate().all(|(i, p)| {
                let ij = [i % (n + 1), i / (n + 1)];
                ij.iter().all(|&j| j > 0 && j < n)
                    || dist(
                        *p,
                        std::array::from_fn(|k| lo[k] + (hi[k] - lo[k]) * ij[k] as f32 / n as f32),
                    ) < 0.001
            });
        let mut out = if pinned {
            src.clone()
        } else {
            Surface::blank(w, h)
        };
        let selected = mask.filter(|_| !pinned).map(|m| src.selected(m));
        let ink = selected.as_ref().unwrap_or(src);
        if let Some(m) = mask.filter(|_| !pinned) {
            for ((p, a), &k) in out.px.iter_mut().zip(&src.px).zip(&m.data) {
                *p = mul(*a, 1. - k as f32 / 255.)
            }
        }
        let mut put = |x: u32, y: u32, p: Pt| {
            let dst = &mut out.px[(y * w + x) as usize];
            let c = ink.sample(p[0] - 0.5, p[1] - 0.5, self.filter);
            if pinned {
                *dst = mix(*dst, c, mask.map_or(1., |m| m.at(x, y)))
            } else {
                over(dst, &c, false)
            }
        };
        if self.mesh == 0 {
            for y in 0..h {
                for x in 0..w {
                    put(x, y, self.map([x as f32 + 0.5, y as f32 + 0.5], true))
                }
            }
            return out;
        }
        let n = self.mesh;
        let side = n + 1;
        let mut visited = vec![false; (w * h) as usize];
        for j in 0..n {
            for i in 0..n {
                let ix = j * side + i;
                let [a, b, c, d] =
                    [ix, ix + 1, ix + side, ix + side + 1].map(|k| self.map(self.nodes[k], false));
                let [l, r] = bounds(&[a, b, c, d]);
                // Inverse projective map of each deformed grid cell.
                let sub = |p: Pt, q: Pt| [p[0] - q[0], p[1] - q[1]];
                let det = |p: Pt, q: Pt| p[0] * q[1] - p[1] * q[0];
                let (bd, cd) = (sub(b, d), sub(c, d));
                let diag = sub(sub(a, b), sub(c, d));
                let z = det(bd, cd);
                if z.abs() < 1e-5 {
                    continue;
                }
                let (g, k) = (det(diag, cd) / z, det(bd, diag) / z);
                for y in l[1] as u32..h.min(r[1].ceil() as u32) {
                    for x in l[0] as u32..w.min(r[0].ceil() as u32) {
                        let q = [x as f32 + 0.5, y as f32 + 0.5];
                        let s = sub(q, a);
                        let e = std::array::from_fn(|t| b[t] - a[t] + g * (b[t] - q[t]));
                        let f = std::array::from_fn(|t| c[t] - a[t] + k * (c[t] - q[t]));
                        let z = det(e, f);
                        let (mut u, mut v) = (det(s, f) / z, det(e, s) / z);
                        // A single quad uses perspective. Neighbouring mesh cells
                        // need identical linear parameterization on common edges.
                        if n > 1 {
                            let du = sub(b, a);
                            let dv = sub(c, a);
                            for _ in 0..4 {
                                let residual = std::array::from_fn(|k| {
                                    s[k] - du[k] * u - dv[k] * v - diag[k] * u * v
                                });
                                let x = std::array::from_fn(|k| du[k] + diag[k] * v);
                                let y = std::array::from_fn(|k| dv[k] + diag[k] * u);
                                let jac = det(x, y);
                                u += det(residual, y) / jac;
                                v += det(x, residual) / jac;
                            }
                        }
                        let id = (y * w + x) as usize;
                        if !visited[id] && (0.0..=1.).contains(&u) && (0.0..=1.).contains(&v) {
                            visited[id] = true;
                            put(
                                x,
                                y,
                                [
                                    lo[0] + (hi[0] - lo[0]) * (i as f32 + u) / n as f32,
                                    lo[1] + (hi[1] - lo[1]) * (j as f32 + v) / n as f32,
                                ],
                            )
                        }
                    }
                }
            }
        }
        out
    }
}
impl Document {
    pub fn history_span(&self) -> [usize; 2] {
        [self.undo.len(), self.redo.len()]
    }
    pub fn tool_layer(&mut self, id: u64) -> ResultT<&mut Layer> {
        let i = self.index(id)?;
        let slot = self.edit_slot(i);
        if self.layers[i].style.locked {
            return Err("Unlock this layer first".into());
        }
        Ok(match slot {
            Some(f) => &mut self.timeline.as_mut().unwrap().cels[f][i],
            None => &mut self.layers[i],
        })
    }
    pub fn pixels(&self, id: u64, pose: u32) -> ResultT<Surface> {
        let f = self.editing_frame;
        let mut d = self.snapshot();
        if id != 0 {
            let mut l = self
                .authored_layers(f)
                .find(|l| l.id == id)
                .ok_or("Choose a source layer")?
                .clone();
            l.visible = true;
            l.style = Default::default();
            l.mask.clear();
            d.timeline = None;
            d.layers = vec![l];
        }
        let bytes = d.composite(
            FrameSample {
                authored: f,
                motion: pose,
                wiggle: true,
                rest: false,
            },
            None,
            true,
            false,
        );
        Ok(Surface {
            w: self.width,
            h: self.height,
            px: bytes
                .chunks_exact(4)
                .map(|p| p.try_into().unwrap())
                .collect(),
        })
    }
    pub fn rasterize(&mut self, id: u64, pose: u32) -> ResultT<()> {
        let px = self.pixels(id, pose)?;
        let l = self.tool_layer(id)?;
        l.tiles = px.pack();
        l.text = None;
        l.vector = None;
        l.image = None;
        l.strokes.clear();
        l.amount = 0.;
        l.kind = LayerKind::Raster;
        Ok(())
    }
    pub fn write_type(&mut self, id: u64, text: TypeLayer, pixels: &Surface) -> ResultT<()> {
        if !text.valid() {
            return Err("Check font size, text length or scale".into());
        }
        let l = self.tool_layer(id)?;
        if l.vector.is_some()
            || l.text.is_none()
                && (!l.tiles.is_empty() || l.image.is_some() || !l.strokes.is_empty())
        {
            return Err("Choose a text layer".into());
        }
        l.text = Some(text);
        l.tiles = pixels.pack();
        Ok(())
    }
    pub fn edit_pixels(
        &mut self,
        id: u64,
        mask: Option<&Mask>,
        change: impl FnOnce(&mut Surface),
    ) -> ResultT<()> {
        let (w, h) = (self.width, self.height);
        let l = self.tool_layer(id)?;
        if l.vector.is_some()
            || !l.strokes.is_empty()
            || l.image.is_some()
            || l.text.is_some()
            || l.amount != 0.
        {
            return Err(
                "This edit needs pixels. Add a paint layer or explicitly rasterize this frame."
                    .into(),
            );
        }
        let mut out = Surface::tiles(w, h, &l.tiles);
        let original = (mask.is_some() || l.style.alpha).then(|| out.clone());
        change(&mut out);
        if let Some(orig) = original {
            for (i, p) in out.px.iter_mut().enumerate() {
                let a = orig.px[i];
                if l.style.alpha {
                    if p[3] == 0 {
                        *p = a
                    } else {
                        let rgb = straight(*p);
                        for k in 0..3 {
                            p[k] = (rgb[k] * a[3] as f32).round() as u8
                        }
                        p[3] = a[3]
                    }
                }
                if let Some(m) = mask {
                    *p = mix(a, *p, m.data[i] as f32 / 255.)
                }
            }
        }
        out.replace_tiles(&mut l.tiles);
        Ok(())
    }
    pub fn warp_layer(&mut self, id: u64, warp: &Warp, m: Option<&Mask>) -> ResultT<()> {
        let size = [self.width, self.height];
        let l = self.tool_layer(id)?;
        if l.style.alpha {
            return Err("Unlock alpha to move pixels".into());
        }
        Self::remap(l, warp, m, size, size)
    }
    fn remap(
        l: &mut Layer,
        t: &Warp,
        m: Option<&Mask>,
        [w, h]: [u32; 2],
        [nw, nh]: [u32; 2],
    ) -> ResultT<()> {
        let factor = t.scale[0].abs();
        let uniform = (factor - t.scale[1].abs()).abs() < 0.0001;
        if let Some(v) = &mut l.vector {
            if t.mesh > 0 || m.is_some() {
                return Err("Use Vector Move or explicitly rasterize for distortion".into());
            }
            Arc::make_mut(v).transform(|p| t.map(p, false), (t.scale[0] * t.scale[1]).abs().sqrt());
        }
        if l.text.is_some() || l.image.is_some() {
            return Err(
                "Use Text or image placement, or explicitly rasterize the layer first.".into(),
            );
        }
        if (!l.strokes.is_empty() || l.amount != 0.) && (m.is_some() || t.mesh > 0 || !uniform) {
            return Err("Motion supports whole-layer move, rotate, flip and uniform scale. Other edits need explicit rasterization.".into());
        }
        if l.amount != 0. && t.degrees != 0. {
            return Err("Remove Bounce before rotating this layer".into());
        }
        for s in &mut l.strokes {
            let s = Arc::make_mut(s);
            if s.recipe.as_ref().is_some_and(|r| r.clip.is_some()) {
                return Err(
                    "Selection-clipped paths require explicit rasterization before transforming."
                        .into(),
                );
            }
            for sample in &mut s.samples {
                [sample.x, sample.y] = t.map([sample.x, sample.y], false)
            }
            s.brush.radius *= factor;
            s.brush.spacing *= factor;
            s.amount *= factor;
            if let Some(v) = &mut s.variation {
                v.position *= factor
            }
            if let Some(r) = &mut s.recipe {
                if t.degrees != 0. && !r.orient {
                    let r = Arc::make_mut(r);
                    r.angle = (r.angle + t.degrees) % 360.;
                }
            }
        }
        l.amount *= factor;
        for tiles in [&mut l.tiles, &mut l.mask] {
            if !tiles.is_empty() {
                t.apply(&Surface::tiles(w, h, tiles), m, nw, nh)
                    .replace_tiles(tiles)
            }
        }
        Ok(())
    }
    pub fn canvas_edit(
        &mut self,
        w: u32,
        h: u32,
        shift: Pt,
        resample: bool,
        filter: usize,
    ) -> ResultT<()> {
        if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
            return Err("Canvas limit is 4096 px per side".into());
        }
        let size = [self.width, self.height];
        let mut t = Warp::new([[0.; 2], size.map(|x| x as f32)]);
        t.filter = filter;
        t.offset = shift;
        if resample {
            t.scale = [w as f32 / self.width as f32, h as f32 / self.height as f32];
            t.offset = [
                (w as f32 - self.width as f32) * 0.5,
                (h as f32 - self.height as f32) * 0.5,
            ]
        }
        let mut count = 0;
        for l in self.layers.iter_mut().chain(
            self.timeline
                .iter_mut()
                .flat_map(|t| t.cels.iter_mut().flatten()),
        ) {
            let mut text = l.text.take();
            let mut image = l.image.take();
            if resample
                && (text.is_some() || image.is_some())
                && (t.scale[0] - t.scale[1]).abs() > 0.0001
            {
                return Err(
                    "Use proportional resampling for placed images or editable text".into(),
                );
            }
            Self::remap(l, &t, None, size, [w, h])?;
            if let Some(s) = &mut text {
                s.pos = t.map(s.pos, false);
                s.scale *= t.scale[0]
            }
            if let Some(s) = &mut image {
                [s.x, s.y] = t.map([s.x, s.y], false);
                s.scale *= t.scale[0]
            }
            l.text = text;
            l.image = image;
            count += l.tiles.len() + l.mask.len();
            if count > MAX_TILES {
                return Err("Resize exceeds tile budget".into());
            }
        }
        self.width = w;
        self.height = h;
        Ok(())
    }
}

pub const FX: [&str; 10] = [
    "Hue & saturation",
    "Brightness & contrast",
    "Color balance",
    "Curves",
    "Levels",
    "Exposure",
    "Gaussian blur",
    "Motion blur",
    "Sharpen",
    "Noise",
];
#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub kind: usize,
    pub v: [f32; 5],
}
impl Effect {
    pub fn new(kind: usize) -> Self {
        Self {
            kind,
            v: match kind {
                3 => LINEAR_CURVE,
                4 => [0., 1., 1., 0., 0.],
                6 | 7 => [4., 0., 0., 0., 0.],
                8 | 9 => [0.3, 0., 0., 0., 0.],
                _ => [0.; 5],
            },
        }
    }
}
impl Surface {
    pub fn effect(&mut self, fx: &Effect) {
        let [a, b, c, _, _] = fx.v;
        let w = self.w as i32;
        let h = self.h as i32;
        if (6..=8).contains(&fx.kind) {
            let n = if fx.kind == 8 { 2 } else { a.round() as i32 };
            if n <= 0 {
                return;
            }
            let orig = self.clone();
            let (s, co) = b.to_radians().sin_cos();
            let weights: Vec<_> = (-n..=n)
                .map(|j| {
                    if fx.kind == 7 {
                        1.
                    } else {
                        (-2. * (j * j) as f32 / (n * n) as f32).exp()
                    }
                })
                .collect();
            let sum: f32 = weights.iter().sum();
            for pass in 0..if fx.kind == 7 { 1 } else { 2 } {
                let old = self.clone();
                for y in 0..h {
                    for x in 0..w {
                        let mut acc = [0.; 4];
                        for j in -n..=n {
                            let (dx, dy) = if fx.kind == 7 {
                                (
                                    (co * j as f32).round() as i32,
                                    (s * j as f32).round() as i32,
                                )
                            } else if pass == 0 {
                                (j, 0)
                            } else {
                                (0, j)
                            };
                            let q = old.get((x + dx).clamp(0, w - 1), (y + dy).clamp(0, h - 1));
                            for k in 0..4 {
                                acc[k] += q[k] as f32 * weights[(j + n) as usize]
                            }
                        }
                        self.px[(y * w + x) as usize] = acc.map(|v| (v / sum).round() as u8)
                    }
                }
            }
            if fx.kind == 8 {
                for (p, o) in self.px.iter_mut().zip(orig.px) {
                    for k in 0..3 {
                        p[k] = (o[k] as f32 + a * (o[k] as f32 - p[k] as f32))
                            .round()
                            .clamp(0., o[3] as f32) as u8
                    }
                    p[3] = o[3]
                }
            }
            return;
        }
        for (i, p) in self.px.iter_mut().enumerate() {
            if p[3] == 0 {
                continue;
            }
            let v = straight(*p);
            let rgb = match fx.kind {
                0 => {
                    let [x, y, z] = v.map(srgb);
                    let hi = x.max(y).max(z);
                    let d = hi - x.min(y).min(z);
                    let hue = if d == 0. {
                        0.
                    } else if hi == x {
                        (y - z) / d
                    } else if hi == y {
                        2. + (z - x) / d
                    } else {
                        4. + (x - y) / d
                    };
                    let sat = (d / hi.max(0.0001) + b).clamp(0., 1.);
                    [5., 3., 1.].map(|q| {
                        let f = (q + hue + a / 60.).rem_euclid(6.);
                        linear((hi + c).clamp(0., 1.) * (1. - sat * f.min(4. - f).clamp(0., 1.)))
                    })
                }
                1 => v.map(|x| (x - 0.5) * (1. + b) + 0.5 + a),
                2 => std::array::from_fn(|k| v[k] + fx.v[k]),
                3 => v.map(|x| response(fx.v, x)),
                4 => v.map(|x| ((x - a) / (c - a).max(0.001)).clamp(0., 1.).powf(1. / b)),
                5 => v.map(|x| x * a.exp2()),
                _ => v.map(|x| x + a * noise(i as u32 ^ 57891)),
            };
            for k in 0..3 {
                p[k] = (rgb[k].clamp(0., 1.) * p[3] as f32).round() as u8
            }
        }
    }
    pub fn smear(
        &mut self,
        source: Option<&Surface>,
        marks: &[Dab],
        strength: f32,
        soft: bool,
        mask: Option<&Mask>,
    ) {
        for ab in marks.windows(2) {
            let (d, p) = (&ab[1], &ab[0]);
            let Some(st) = &d.stamp else { continue };
            let r = 1. + d.radius * 1.42;
            let mut writes = vec![];
            for y in (d.y - r) as u32..((d.y + r) as u32).min(self.h) {
                for x in (d.x - r) as u32..((d.x + r) as u32).min(self.w) {
                    let alpha = st.alpha(d, x as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y)
                        * strength
                        * mask.map_or(1., |m| m.at(x, y));
                    if alpha <= 0. {
                        continue;
                    }
                    let sample = source.unwrap_or(self);
                    let (u, v) = (x as f32 + p.x - d.x, y as f32 + p.y - d.y);
                    let q = if soft {
                        let t = d.radius * 0.21;
                        mix(
                            mix(sample.sample(u - t, v, 1), sample.sample(u + t, v, 1), 0.5),
                            mix(sample.sample(u, v - t, 1), sample.sample(u, v + t, 1), 0.5),
                            0.5,
                        )
                    } else {
                        sample.sample(u, v, 1)
                    };
                    let i = (y * self.w + x) as usize;
                    writes.push((i, mix(self.px[i], q, alpha)));
                }
            }
            for (i, v) in writes {
                self.px[i] = v
            }
        }
    }
    pub fn deform(
        &mut self,
        original: &Surface,
        path: &[Pt],
        kind: usize,
        r: f32,
        strength: f32,
        m: Option<&Mask>,
    ) {
        for line in path.windows(2) {
            let p = line[1];
            let mut writes = vec![];
            for y in (p[1] - r) as u32..((p[1] + r).ceil() as u32).min(self.h) {
                for x in (p[0] - r) as u32..((p[0] + r).ceil() as u32).min(self.w) {
                    let (u, v) = (x as f32 - p[0], y as f32 - p[1]);
                    let f = (1. - u.hypot(v) / r).max(0.).powi(2) * strength;
                    if f == 0. {
                        continue;
                    }
                    let i = (y * self.w + x) as usize;
                    let (s, c) = (if kind == 3 { -f } else { f }).sin_cos();
                    let (dx, dy) = match kind {
                        0 => ((line[0][0] - p[0]) * f, (line[0][1] - p[1]) * f),
                        1 => (u * f, v * f),
                        2 => (-u * f, -v * f),
                        _ => (u * (c - 1.) - v * s, v * (c - 1.) + u * s),
                    };
                    let q = if kind == 5 {
                        mix(self.px[i], original.px[i], f)
                    } else {
                        self.sample(x as f32 + dx, y as f32 + dy, 1)
                    };
                    writes.push((i, mix(self.px[i], q, m.map_or(1., |m| m.at(x, y)))));
                }
            }
            for (i, q) in writes {
                self.px[i] = q
            }
        }
    }
}
pub const SHAPES: [&str; 7] = [
    "Line",
    "Rectangle",
    "Rounded rectangle",
    "Ellipse",
    "Triangle",
    "Polygon",
    "Star",
];
pub fn shape_path(kind: usize, a: Pt, b: Pt, r: f32, sides: usize) -> Vec<Pt> {
    use std::f32::consts::TAU;
    if kind == 0 {
        return vec![a, b];
    }
    let [[l, t], [u, v]] = bounds(&[a, b]);
    let (cx, cy, rx, ry) = ((l + u) * 0.5, (t + v) * 0.5, (u - l) * 0.5, (v - t) * 0.5);
    let mut pts = vec![];
    if kind <= 2 {
        let r = if kind == 1 { 0. } else { r.min(rx).min(ry) };
        for (i, [x, y]) in [
            [u - r, t + r],
            [u - r, v - r],
            [l + r, v - r],
            [l + r, t + r],
        ]
        .into_iter()
        .enumerate()
        {
            for j in 0..=if r == 0. { 0 } else { 12 } {
                let f = (i as f32 - 1. + j as f32 / 12.) * TAU / 4.;
                pts.push([x + r * f.cos(), y + r * f.sin()])
            }
        }
    } else {
        let n = match kind {
            3 => 160,
            4 => 3,
            6 => 2 * sides,
            _ => sides,
        };
        for i in 0..n {
            let f = i as f32 * TAU / n as f32;
            let z = if kind == 6 && i % 2 == 1 { 0.45 } else { 1. };
            pts.push([cx + rx * f.sin() * z, cy - ry * f.cos() * z])
        }
    }
    pts.push(pts[0]);
    pts
}
pub fn recognize(pts: &[Pt]) -> Option<(usize, Pt, Pt, usize)> {
    if pts.len() < 5 {
        return None;
    }
    let [a, b] = bounds(pts);
    let diag = dist(a, b);
    if diag < 12. {
        return None;
    }
    let start = pts[0];
    let end = *pts.last()?;
    let far = |a: Pt, b: Pt, p: Pt| {
        ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])).abs() / dist(a, b).max(0.01)
    };
    if dist(start, end) > diag * 0.65 && pts.iter().all(|&p| far(start, end, p) < diag * 0.065) {
        return Some((0, start, end, 0));
    }
    if dist(start, end) > diag * 0.22 {
        return None;
    }
    let rx = (b[0] - a[0]) * 0.5;
    let ry = (b[1] - a[1]) * 0.5;
    if pts.len() >= 12
        && pts
            .iter()
            .all(|p| ((((p[0] - a[0]) / rx - 1.).hypot((p[1] - a[1]) / ry - 1.)) - 1.).abs() < 0.15)
    {
        return Some((3, a, b, 0));
    }
    let mut knots = vec![
        0,
        pts.iter()
            .enumerate()
            .max_by(|(_, p), (_, q)| dist(**p, start).total_cmp(&dist(**q, start)))?
            .0,
        pts.len() - 1,
    ];
    while knots.len() < 11 {
        let mut best = (diag * 0.048, 0);
        for w in knots.windows(2) {
            for i in w[0] + 1..w[1] {
                let d = far(pts[w[0]], pts[w[1]], pts[i]);
                if d > best.0 {
                    best = (d, i)
                }
            }
        }
        if best.1 == 0 {
            break;
        }
        knots.push(best.1);
        knots.sort()
    }
    let n = knots.len() - 1;
    match n {
        3 => Some((4, a, b, 3)),
        4 => Some((1, a, b, 4)),
        5..=8 => Some((5, a, b, n)),
        _ => None,
    }
}
pub fn symmetry(pt: Pt, center: Pt, mode: usize, n: usize) -> Vec<Pt> {
    let [x, y] = pt;
    let [a, b] = center;
    match mode {
        1 => vec![pt, [x, 2. * b - y]],
        2 => vec![pt, [2. * a - x, y]],
        3 => vec![
            pt,
            [x, 2. * b - y],
            [2. * a - x, y],
            [2. * a - x, 2. * b - y],
        ],
        4 => (0..n)
            .map(|i| {
                let (s, c) = (std::f32::consts::TAU * i as f32 / n as f32).sin_cos();
                [a + (x - a) * c - (y - b) * s, b + (x - a) * s + (y - b) * c]
            })
            .collect(),
        _ => vec![pt],
    }
}
pub fn guide(a: Pt, p: Pt, vps: &[Pt]) -> Pt {
    vps.iter()
        .map(|q| {
            let (x, y) = (q[0] - a[0], q[1] - a[1]);
            let k = ((p[0] - a[0]) * x + (p[1] - a[1]) * y) / (x * x + y * y).max(0.0001);
            [a[0] + x * k, a[1] + y * k]
        })
        .min_by(|l, r| dist(*l, p).total_cmp(&dist(*r, p)))
        .unwrap_or(p)
}
