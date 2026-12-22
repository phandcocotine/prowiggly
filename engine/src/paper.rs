use super::*;

// A paper is a conventional shared raster layer, so existing readers, renderers
// and exporters see the same pixels. Only pristine generated pixels are replaced.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paper {
    None,
    Fine,
    Cotton,
    Kraft,
    Linen,
}
impl Paper {
    pub const ALL: [Self; 5] = [
        Self::None,
        Self::Fine,
        Self::Cotton,
        Self::Kraft,
        Self::Linen,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "No texture",
            Self::Fine => "Fine paper",
            Self::Cotton => "Watercolor",
            Self::Kraft => "Kraft paper",
            Self::Linen => "Linen canvas",
        }
    }

    // Periodic value noise. All cells divide TILE, including the long fibers.
    pub fn pixel(self, x: u32, y: u32) -> [u8; 4] {
        fn noise(x: u32, y: u32, w: u32, h: u32) -> i32 {
            let sample = |i: u32, j: u32| {
                let mut n = ((i % (TILE / w)) + 4099 * (j % (TILE / h)) + w * 191 + h * 313)
                    .wrapping_mul(0x9e3779b9);
                n = (n ^ (n >> 16)).wrapping_mul(0x85ebca6b);
                (n >> 24) as i32 - 128
            };
            let (i, j) = (x / w, y / h);
            let (a, b) = ((x % w) as i32, (y % h) as i32);
            let (w, h) = (w as i32, h as i32);
            let row = |k| (sample(i, k) * (w - a) + sample(i + 1, k) * a) / w;
            (row(j) * (h - b) + row(j + 1) * b) / h
        }
        let grain = noise(x, y, 1, 1);
        let fiber = noise(x, y, 8, 2);
        let (base, delta) = match self {
            Self::None => return [0; 4],
            Self::Fine => ([237, 234, 224], grain / 10 + fiber / 14),
            Self::Cotton => (
                [228, 224, 211],
                grain / 10 + noise(x, y, 4, 4) / 4 + noise(x, y, 16, 16) / 9,
            ),
            Self::Kraft => (
                [141, 91, 47],
                grain / 12 + fiber / 7 + noise(x, y, 16, 1) / 12,
            ),
            Self::Linen => {
                let rib = [0, 12, 4, -24];
                (
                    [214, 203, 179],
                    rib[x as usize % 4] + rib[y as usize % 4] + grain / 13 + fiber / 16,
                )
            }
        };
        let [r, g, b] = base.map(|v| (v + delta).clamp(0, 255) as u8);
        [r, g, b, 255]
    }
    fn tile(self) -> Arc<Vec<u8>> {
        Arc::new(
            (0..TILE * TILE)
                .flat_map(|i| self.pixel(i % TILE, i / TILE))
                .collect(),
        )
    }
    fn title(self) -> String {
        format!("Paper · {}", self.name())
    }
}
impl Document {
    fn paper_layer(&self) -> Option<(usize, Paper)> {
        self.layers.iter().enumerate().find_map(|(i, l)| {
            if !l.shared || !l.name.starts_with("Paper · ") {
                return None;
            }
            Paper::ALL
                .into_iter()
                .skip(1)
                .find(|p| l.name == p.title())
                .map(|p| (i, p))
        })
    }
    pub fn paper(&self) -> Paper {
        self.paper_layer().map_or(Paper::None, |(_, p)| p)
    }
    pub fn set_paper(&mut self, paper: Paper) -> Result<(), String> {
        let current = self.paper_layer();
        if self.paper() == paper && current.is_none_or(|(i, _)| self.layers[i].visible) {
            return Ok(());
        }
        let mut stage = self.snapshot();
        let index = if let Some((i, old)) = current {
            let layer = &self.layers[i];
            let expected = old.tile();
            if !layer.style.locked
                || !layer.mask.is_empty()
                || layer.image.is_some()
                || layer.text.is_some()
                || layer.vector.is_some()
                || !layer.strokes.is_empty()
                || layer.tiles.len()
                    != (self.width.div_ceil(TILE) * self.height.div_ceil(TILE)) as usize
                || layer.tiles.values().any(|t| **t != *expected)
            {
                return Err(
                    "Edited paper. Rename the layer to keep it before choosing new paper.".into(),
                );
            }
            if paper == Paper::None {
                stage.layers.remove(i);
                for cel in &mut stage.start_timeline().cels {
                    cel.remove(i);
                }
                let old_id = layer.id;
                self.install(stage)?;
                if self.mask_target == Some(old_id) {
                    self.mask_target = None;
                }
                return Ok(());
            }
            i
        } else {
            let i = stage.layers.iter().take_while(|l| l.shared).count();
            if stage.layers.len() >= MAX_LAYERS {
                return Err("Layer limit reached".into());
            }
            let mut l = Layer::new(stage.take_id()?, &paper.title(), LayerKind::Raster);
            l.shared = true;
            l.style.locked = true;
            if i > 0 {
                l.style.blend = Blend::Multiply;
            }
            for cel in &mut stage.start_timeline().cels {
                cel.insert(i, l.clone());
            }
            stage.layers.insert(i, l);
            i
        };
        let l = &mut stage.layers[index];
        l.name = paper.title();
        l.visible = true;
        l.tiles.clear();
        let placeholder = l.clone();
        let tile = paper.tile();
        for y in 0..stage.height.div_ceil(TILE) {
            for x in 0..stage.width.div_ceil(TILE) {
                l.tiles.insert((x, y), tile.clone());
            }
        }
        for cel in &mut stage.start_timeline().cels {
            cel[index] = placeholder.clone();
        }
        self.install(stage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paper_round_trip_frames_and_undo() {
        let mut d = Document::new(300, 100);
        d.add_frame(true).unwrap();
        let original = d.render(0, true);
        let mut previous = original.clone();
        for p in Paper::ALL.into_iter().skip(1) {
            d.set_paper(p).unwrap();
            let image = d.render(0, true);
            assert_ne!(image, previous);
            assert_eq!(d.authored_count(), 2);
            d.select_frame(0);
            assert_eq!(image, d.render(0, true));
            let opened = Document::decode(&d.encode().unwrap()).unwrap();
            assert_eq!(opened.paper(), p);
            assert_eq!(opened.render(0, true), image);
            assert!(d.undo());
            assert_eq!(d.render(0, true), previous);
            assert!(d.redo());
            previous = image;
        }
        d.set_paper(Paper::None).unwrap();
        assert_eq!(d.render(0, true), original);
    }
    #[test]
    fn paper_respects_existing_art() {
        let mut d = Document::new(64, 64);
        d.add_background().unwrap();
        let id = d.layers[0].id;
        d.set_paper(Paper::Cotton).unwrap();
        assert_eq!(d.layers[0].id, id);
        assert_eq!(d.layers[1].style.blend, Blend::Multiply);
        let paper = d.layers[1].id;
        d.style_many(&[paper], |s| s.locked = false).unwrap();
        assert!(d.set_paper(Paper::None).is_err());
        assert_eq!(d.layers[1].id, paper);
    }
}
