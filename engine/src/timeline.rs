use serde::{Deserialize, Serialize};

use crate::{ART_BYTES, Document, Layer, LayerKind, MAX_LAYERS, MAX_TILES};
use std::sync::Arc;

pub const MAX_AUTHORED_FRAMES: usize = 24;
pub const AUTHORED_RATES: [u32; 9] = [1, 2, 3, 4, 6, 8, 12, 16, 24];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Timeline {
    pub fps: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holds: Vec<u8>,
    pub cels: Vec<Vec<Layer>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameSample {
    pub authored: usize,
    pub motion: u32,
    pub wiggle: bool,
    pub rest: bool,
}

impl FrameSample {
    pub fn legacy(motion: u32, rest: bool) -> Self {
        Self {
            authored: 0,
            motion,
            wiggle: true,
            rest,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ExportPlan {
    pub fps: u32,
    pub frames: u32,
    authored_fps: u32,
    authored_count: u32,
    holds: [u8; MAX_AUTHORED_FRAMES],
    motion_fps: u32,
    motion_count: u32,
    wiggle: bool,
}

impl ExportPlan {
    pub fn sample(self, frame: u32) -> FrameSample {
        let frame = (frame % self.frames) as u64;
        let tick = |rate, count| {
            ((frame * u64::from(rate) / u64::from(self.fps)) % u64::from(count)) as u32
        };
        FrameSample {
            authored: held(&self.holds, tick(self.authored_fps, self.authored_count)),
            motion: tick(self.motion_fps, self.motion_count),
            wiggle: self.wiggle,
            rest: false,
        }
    }
}

fn lcm(a: u64, b: u64) -> u64 {
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y);
    }
    a / x * b
}

impl Document {
    pub fn authored_count(&self) -> usize {
        self.timeline.as_ref().map_or(1, |t| t.cels.len())
    }

    pub fn authored_fps(&self) -> u32 {
        self.timeline.as_ref().map_or(4, |t| t.fps)
    }

    pub fn selected_frame(&self) -> usize {
        self.editing_frame
    }

    pub fn select_frame(&mut self, index: usize) {
        self.editing_frame = index.min(self.authored_count() - 1);
    }

    pub fn authored_layers(&self, frame: usize) -> impl Iterator<Item = &Layer> {
        let cel = self.timeline.as_ref().and_then(|t| t.cels.get(frame));
        self.layers.iter().enumerate().map(move |(index, layer)| {
            if layer.shared {
                layer
            } else {
                cel.map_or(layer, |layers| &layers[index])
            }
        })
    }

    pub fn editing_layers(&self) -> impl Iterator<Item = &Layer> {
        self.authored_layers(self.editing_frame)
    }

    pub(crate) fn stored_layers(&self) -> impl Iterator<Item = &Layer> {
        self.layers
            .iter()
            .chain(self.timeline.iter().flat_map(|t| t.cels.iter().flatten()))
    }

    pub(crate) fn start_timeline(&mut self) -> &mut Timeline {
        self.timeline.get_or_insert_with(|| {
            let mut first = self.layers.clone();
            for (base, cel) in self.layers.iter_mut().zip(&mut first) {
                let placeholder = if base.shared { cel } else { base };
                placeholder.tiles.clear();
                placeholder.image = None;
                placeholder.text = None;
                placeholder.vector = None;
                placeholder.mask.clear();
                placeholder.strokes.clear();
                placeholder.amount = 0.;
            }
            Timeline {
                fps: 4,
                holds: vec![],
                cels: vec![first],
            }
        })
    }

    pub fn set_authored_fps(&mut self, fps: u32) -> Result<(), String> {
        if !AUTHORED_RATES.contains(&fps) {
            return Err("Unsupported timeline FPS".into());
        }
        if fps != self.authored_fps() {
            let before = self.revision();
            self.start_timeline().fps = fps;
            self.remember(before);
        }
        Ok(())
    }

    pub fn add_frame(&mut self, duplicate: bool) -> Result<(), String> {
        if self.authored_count() == MAX_AUTHORED_FRAMES {
            return Err("Timeline frame limit reached".into());
        }
        let active = self.editing_frame;
        let mut cel: Vec<_> = self.authored_layers(active).cloned().collect();
        for layer in &mut cel {
            if layer.shared || !duplicate {
                layer.tiles.clear();
                layer.image = None;
                layer.text = None;
                if let Some(v) = &mut layer.vector {
                    *v = Arc::default();
                }
                layer.mask.clear();
                layer.strokes.clear();
                layer.amount = 0.;
            }
        }
        self.check_art_budget(cel.iter())?;
        let mut next_id = self.next_id;
        for stroke in cel.iter_mut().flat_map(|l| &mut l.strokes) {
            Arc::make_mut(stroke).id = next_id;
            next_id = next_id.checked_add(1).ok_or("ID overflow")?;
        }
        let before = self.revision();
        let t = self.start_timeline();
        if !t.holds.is_empty() {
            t.holds
                .insert(active + 1, if duplicate { t.holds[active] } else { 1 })
        }
        t.cels.insert(active + 1, cel);
        self.next_id = next_id;
        self.editing_frame = active + 1;
        self.remember(before);
        Ok(())
    }

    pub fn delete_frame(&mut self) -> Result<(), String> {
        if self.authored_count() == 1 {
            return Err("Keep at least one authored frame".into());
        }
        let before = self.revision();
        let t = self.timeline.as_mut().unwrap();
        if !t.holds.is_empty() {
            t.holds.remove(self.editing_frame);
        }
        let cels = &mut t.cels;
        cels.remove(self.editing_frame);
        self.editing_frame = self.editing_frame.min(cels.len() - 1);
        self.remember(before);
        Ok(())
    }

    pub fn move_frame(&mut self, to: usize) -> Result<(), String> {
        if to >= self.authored_count() {
            return Err("Unknown timeline frame".into());
        }
        if to != self.editing_frame {
            let before = self.revision();
            let t = self.timeline.as_mut().unwrap();
            if !t.holds.is_empty() {
                let v = t.holds.remove(self.editing_frame);
                t.holds.insert(to, v);
            }
            let cels = &mut t.cels;
            let cel = cels.remove(self.editing_frame);
            cels.insert(to, cel);
            self.editing_frame = to;
            self.remember(before);
        }
        Ok(())
    }

    pub fn add_background(&mut self) -> Result<u64, String> {
        if self.layers.len() >= MAX_LAYERS {
            return Err("Layer limit reached".into());
        }
        let before = self.revision();
        let id = self.take_id()?;
        let mut layer = Layer::new(id, "Shared background", LayerKind::Raster);
        layer.shared = true;
        let timeline = self.start_timeline();
        for cel in &mut timeline.cels {
            cel.insert(0, layer.clone());
        }
        self.layers.insert(0, layer);
        self.remember(before);
        Ok(id)
    }

    pub(crate) fn check_art_budget<'a>(
        &'a self,
        extra: impl Iterator<Item = &'a Layer>,
    ) -> Result<(), String> {
        let mut tiles = 0;
        let mut bytes = 0;
        let mut seen = std::collections::HashSet::new();
        for layer in self.stored_layers().chain(extra) {
            tiles += layer.tiles.len() + layer.mask.len();
            bytes += layer.storage(&mut seen);
        }
        if tiles > MAX_TILES || bytes > ART_BYTES {
            return Err("Artwork exceeds the sparse tile or path memory budget".into());
        }
        Ok(())
    }

    pub fn export_plan(&self, wiggle: bool) -> Result<ExportPlan, String> {
        let authored_count = self.duration(0, self.authored_count() - 1);
        let authored_fps = if authored_count == 1 {
            self.fps
        } else {
            self.authored_fps()
        };
        let has_motion = self.stored_layers().any(|layer| {
            layer.visible
                && (layer.moving(wiggle)
                    || layer.amount != 0.
                    || layer.strokes.iter().any(|s| {
                        if s.variation.is_some() {
                            wiggle
                        } else {
                            s.amount != 0.
                        }
                    }))
        });
        let fps = if has_motion || authored_count == 1 {
            lcm(u64::from(authored_fps), u64::from(self.fps))
        } else {
            u64::from(authored_fps)
        };
        let motion = u64::from(self.frames) * fps / u64::from(self.fps);
        let authored = u64::from(authored_count) * fps / u64::from(authored_fps);
        let frames = if authored_count == 1 {
            motion
        } else if has_motion {
            lcm(authored, motion)
        } else {
            authored
        };
        if fps > 120
            || frames > 1200
            || frames * u64::from(self.width) * u64::from(self.height) > (1 << 29)
        {
            return Err("Combined export loop exceeds the sample budget. Adjust timeline FPS or motion duration.".into());
        }
        Ok(ExportPlan {
            fps: fps as u32,
            frames: frames as u32,
            authored_fps,
            authored_count,
            holds: std::array::from_fn(|i| self.hold(i)),
            motion_fps: self.fps,
            motion_count: self.frames,
            wiggle,
        })
    }
}

fn held(holds: &[u8], mut tick: u32) -> usize {
    for (i, n) in holds.iter().enumerate() {
        if tick < *n as u32 {
            return i;
        }
        tick -= *n as u32;
    }
    0
}
impl Document {
    pub fn hold(&self, i: usize) -> u8 {
        self.timeline
            .as_ref()
            .and_then(|t| t.holds.get(i).copied())
            .unwrap_or(1)
    }
    pub fn duration(&self, a: usize, b: usize) -> u32 {
        (a..=b).map(|i| self.hold(i) as u32).sum()
    }
    pub fn frame_at(&self, a: usize, b: usize, tick: u32) -> usize {
        let mut t = tick % self.duration(a, b).max(1);
        for i in a..=b {
            if t < self.hold(i) as u32 {
                return i;
            }
            t -= self.hold(i) as u32;
        }
        a
    }
    pub fn set_hold(&mut self, n: u8) -> Result<(), String> {
        if !(1..=60).contains(&n) {
            return Err("Use 1–60 ticks".into());
        }
        let old = self.revision();
        let i = self.editing_frame;
        let t = self.start_timeline();
        t.holds.resize(t.cels.len(), 1);
        t.holds[i] = n;
        self.remember(old);
        Ok(())
    }
}
