use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
};
mod brush;
pub use brush::*;
mod paper;
pub mod profiles;
mod studio;
pub use paper::Paper;
mod timeline;
pub mod tools;
pub mod vector;
pub use studio::*;
const STUDIO_MAGIC: &[u8; 4] = b"PWG8";
use timeline::Timeline;
pub use timeline::{AUTHORED_RATES, ExportPlan, FrameSample, MAX_AUTHORED_FRAMES};

pub const TILE: u32 = 256;
pub const TILE_BYTES: usize = (TILE * TILE * 4) as usize;
const MAX_TILES: usize = 512;
pub type TileMap = BTreeMap<(u32, u32), Arc<Vec<u8>>>;
const MAX_DABS: usize = 32_768;
pub const MAX_BRUSH_SAMPLES: usize = 32768;
const HISTORY_BYTES: usize = 64 << 20;
const LEGACY_MAGIC: &[u8; 4] = b"PWG1";
const TIMING_MAGIC: &[u8; 4] = b"PWG2";
const LEGACY_BRUSH_MAGIC: &[u8; 4] = b"PWG3";
const ANIMATED_BRUSH_MAGIC: &[u8; 4] = b"PWG4";
// PWG6 is the shell's annotation envelope. PWG7 denotes ordered mixed artwork.
const MIXED_MAGIC: &[u8; 4] = b"PWG7";
const TIMELINE_MAGIC: &[u8; 4] = b"PWG5";
const MAX_RAW: usize = 272 << 20;
pub const MAX_FILE: usize = MAX_RAW + (1 << 20); // Allow for incompressible blocks.

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Sample {
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
    pub time: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Brush {
    pub radius: f32,
    pub spacing: f32,
    pub opacity: f32,
    pub color: [f32; 3],
    pub dry: bool,
}
impl Default for Brush {
    fn default() -> Self {
        Self {
            radius: 9.,
            spacing: 3.,
            opacity: 0.86,
            color: [0.14, 0.20, 0.23],
            dry: false,
        }
    }
}
impl Brush {
    fn valid(self) -> bool {
        (0.5..=128.).contains(&self.radius)
            && (0.5..=128.).contains(&self.spacing)
            && (0. ..=1.).contains(&self.opacity)
            && self.color.iter().all(|v| (0. ..=1.).contains(v))
    }
}
#[derive(Clone, Debug)]
pub struct Dab {
    pub stamp: Option<Stamp>,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub color: [f32; 4],
    pub seed: u32,
    pub dry: bool,
    pub erase: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum LayerKind {
    Raster,
    Procedural,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimationTiming {
    pub fps: u32,
    pub frames: u32,
    pub repeats: u32,
    pub poses: u32,
}

impl AnimationTiming {
    fn checked(fps: u32, duration_ms: u32, repeats: u32, poses: u32) -> Result<Self, String> {
        if !(1..=120).contains(&fps)
            || !(250..=10_000).contains(&duration_ms)
            || !(1..=64).contains(&repeats)
            || !(2..=16).contains(&poses)
        {
            return Err(
                "Timing requires 1–120 FPS, 250–10000 ms, 1–64 repeats and 2–16 poses".into(),
            );
        }
        let frame_millis = fps * duration_ms;
        if !frame_millis.is_multiple_of(1000) {
            return Err("Loop duration must land on an exact authored frame boundary".into());
        }
        let frames = frame_millis / 1000;
        let steps = repeats * poses;
        if frames < steps {
            return Err(format!(
                "{frames} frames cannot display all {steps} held poses. Increase FPS or duration, or reduce repeats or poses."
            ));
        }
        Ok(Self {
            fps,
            frames,
            repeats,
            poses,
        })
    }

    pub fn pose(self, frame: u32) -> u32 {
        let frames = self.frames.max(1) as u128;
        let poses = self.poses.max(1) as u128;
        let frame = u128::from(frame) % frames;
        ((frame * u128::from(self.repeats) * poses / frames) % poses) as u32
    }

    fn legacy_compatible(self) -> bool {
        matches!(self.fps, 12 | 24)
            && self.frames == self.fps
            && self.poses == 3
            && self.repeats == self.fps / 3
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum BrushPlayback {
    #[default]
    Sequential,
    Randomized,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BrushVariation {
    pub position: f32,
    pub cycles: u32,
    pub phase_degrees: u32,
    pub playback: BrushPlayback,
}

impl Default for BrushVariation {
    fn default() -> Self {
        Self {
            position: 3.,
            cycles: 1,
            phase_degrees: 0,
            playback: BrushPlayback::Sequential,
        }
    }
}

impl BrushVariation {
    fn validate(self, frames: u32) -> Result<(), String> {
        if !(0. ..=16.).contains(&self.position)
            || !(1..=64).contains(&self.cycles)
            || self.phase_degrees >= 360
        {
            return Err("Animated brush settings are out of bounds".into());
        }
        if frames < self.cycles * 3 {
            return Err(format!(
                "Animated brush needs {} frames for {} cycles per loop",
                self.cycles * 3,
                self.cycles
            ));
        }
        Ok(())
    }

    fn pose(self, frame: u32, frames: u32, seed: u32) -> u32 {
        let frames = u64::from(frames.max(1));
        let frame = u64::from(frame) % frames;
        let cycles = u64::from(self.cycles.max(1));
        let steps = cycles * 3;
        let step = ((frame * steps * 360 + u64::from(self.phase_degrees) * 3 * frames)
            / (frames * 360))
            % steps;
        let slot = (step % 3) as u32;
        if self.playback == BrushPlayback::Sequential {
            return slot;
        }

        // Keep a seeded first pose and shuffle the other two each cycle.
        // Adjacent cycles always begin with a different pose than they ended on.
        let first = hash(seed ^ 0x85ebca6b) % 3;
        let cycle = (step / 3) as u32;
        let swap = hash(seed ^ cycle.wrapping_mul(0x9e3779b9)) & 1 != 0;
        let order = if swap { [0, 2, 1] } else { [0, 1, 2] };
        (first + order[slot as usize]) % 3
    }

    // A pose can be evaluated locally for a stroke on a future authored frame.
    // The authored frame selection belongs to the caller.
    fn apply(self, marks: &mut [Dab], spacing: f32, seed: u32, pose: u32) {
        let centered_pose = pose as f32 - 1.;
        let pose_seed = seed ^ (pose + 1).wrapping_mul(0x9e3779b9);
        let x_shift = self.position * (0.7 * centered_pose + 0.3 * noise(pose_seed));
        let y_shift = self.position * 0.65 * noise(pose_seed ^ 0x85ebca6b);
        for (index, mark) in marks.iter_mut().enumerate() {
            // Smooth offsets keep adjacent stamps together instead of spreading the mark.
            let distance = index as f32 * spacing / 64.;
            let segment = distance.floor() as u32;
            let t = distance.fract();
            let t = t * t * (3. - 2. * t);
            let a = noise(pose_seed ^ segment);
            let b = noise(pose_seed ^ segment.wrapping_add(1));
            mark.x += x_shift;
            mark.y += y_shift + self.position * 0.35 * (a + (b - a) * t);
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stroke {
    // Retain the surface used at pen-down, independent of later paper changes.
    #[serde(default, skip_serializing_if = "Paper::plain")]
    pub paper: Paper,
    #[serde(skip)]
    pub recipe: Option<Arc<Recipe>>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub atop: bool,
    pub id: u64,
    pub samples: Vec<Sample>,
    pub brush: Brush,
    pub seed: u32,
    pub amount: f32,
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variation: Option<BrushVariation>,
    // An erase is replayed in layer coordinates after the earlier poses are sampled.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub erase: bool,
}
impl Stroke {
    pub fn dabs(&self, frame: u32, frames: u32, rest: bool) -> Vec<Dab> {
        let pose = self.variation.map_or_else(
            || (frame % frames.max(1)) % 3,
            |variation| variation.pose(frame, frames, self.seed),
        );
        self.dabs_for_pose(pose, rest)
    }
    pub fn dabs_at(&self, frame: u32, timing: AnimationTiming, rest: bool) -> Vec<Dab> {
        let pose = self.variation.map_or_else(
            || timing.pose(frame),
            |variation| variation.pose(frame, timing.frames, self.seed),
        );
        self.dabs_for_pose(pose, rest)
    }
    pub fn dabs_sampled(&self, sample: FrameSample, timing: AnimationTiming) -> Vec<Dab> {
        self.dabs_at(
            sample.motion,
            timing,
            sample.rest || (!sample.wiggle && self.variation.is_some()),
        )
    }
    pub fn dabs_for_pose(&self, pose: u32, rest: bool) -> Vec<Dab> {
        let mut marks = match &self.recipe {
            Some(r) => brush::build_marks(
                &self.samples,
                self.brush,
                r.clone(),
                self.seed,
                self.erase,
                false,
                self.paper,
            ),
            None => dabs(&self.samples, self.brush, self.seed, self.erase),
        };
        if rest {
            return marks;
        }
        if let Some(variation) = self.variation {
            variation.apply(&mut marks, self.brush.spacing, self.seed, pose % 3);
            return marks;
        }
        if self.amount == 0. {
            return marks;
        }
        for i in 0..marks.len() {
            let a = &marks[i.saturating_sub(1)];
            let b = &marks[(i + 1).min(marks.len() - 1)];
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let length = dx.hypot(dy);
            if length == 0. {
                continue;
            }
            let p = i as f32 * self.brush.spacing / 28.;
            let k = p.floor() as u32;
            let t = p.fract();
            let t = t * t * (3. - 2. * t);
            let salt = self.seed ^ pose.wrapping_mul(0x9e3779b9);
            let mix = noise(salt ^ k).mul_add(1. - t, noise(salt ^ k.wrapping_add(1)) * t);
            marks[i].x -= dy / length * mix * self.amount;
            marks[i].y += dx / length * mix * self.amount;
        }
        marks
    }
}
fn tiles_as_list<S: serde::Serializer>(map: &TileMap, serializer: S) -> Result<S::Ok, S::Error> {
    map.iter().collect::<Vec<_>>().serialize(serializer)
}
fn tiles_from_list<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<TileMap, D::Error> {
    let list = Vec::<((u32, u32), Arc<Vec<u8>>)>::deserialize(deserializer)?;
    let n = list.len();
    let map: BTreeMap<_, _> = list.into_iter().collect();
    if map.len() != n {
        return Err(serde::de::Error::custom("Duplicate tile coordinates"));
    }
    Ok(map)
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vector: Option<Arc<vector::Scene>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<tools::TypeLayer>,
    #[serde(default)]
    pub label: u8,
    #[serde(default, skip_serializing_if = "Style::plain")]
    pub style: Style,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<Picture>,
    #[serde(
        default,
        skip_serializing_if = "TileMap::is_empty",
        serialize_with = "tiles_as_list",
        deserialize_with = "tiles_from_list"
    )]
    pub mask: TileMap,
    pub id: u64,
    pub name: String,
    pub kind: LayerKind,
    pub visible: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared: bool,
    #[serde(serialize_with = "tiles_as_list", deserialize_with = "tiles_from_list")]
    pub tiles: TileMap,
    pub strokes: Vec<Arc<Stroke>>,
    pub amount: f32,
    pub version: u32,
}
impl Layer {
    pub fn offset(&self, frame: u32, frames: u32, rest: bool) -> [i32; 2] {
        self.offset_px(frame, frames, rest)
            .map(|value| value.round() as i32)
    }
    pub fn offset_px(&self, frame: u32, frames: u32, rest: bool) -> [f32; 2] {
        if rest || self.kind != LayerKind::Raster || self.amount == 0. {
            return [0., 0.];
        }
        let phase = std::f32::consts::TAU * (frame % frames.max(1)) as f32 / frames.max(1) as f32;
        [0., (phase.cos() - 1.) * 0.5 * self.amount]
    }
    fn new(id: u64, name: &str, kind: LayerKind) -> Self {
        Self {
            id,
            name: name.into(),
            text: None,
            vector: None,
            label: 0,
            style: Style::default(),
            image: None,
            mask: Default::default(),
            kind,
            visible: true,
            shared: false,
            tiles: BTreeMap::new(),
            strokes: vec![],
            amount: 0.,
            version: 1,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    #[serde(default)]
    pub working_space: WorkingSpace,
    #[serde(skip)]
    pub mask_target: Option<u64>,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub frames: u32,
    pub layers: Vec<Layer>,
    next_id: u64,
    #[serde(default)]
    boil_repeats: u32,
    #[serde(default)]
    boil_poses: u32,
    #[serde(default, rename = "brush_repeats", skip_serializing)]
    legacy_brush_repeats: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timeline: Option<Timeline>,
    #[serde(skip)]
    editing_frame: usize,
    #[serde(skip)]
    revision_number: u64,
    // Restored with undo, unlike the monotonic renderer invalidation counter.
    #[serde(skip)]
    content_id: u64,
    #[serde(skip)]
    undo: VecDeque<Revision>,
    #[serde(skip)]
    redo: Vec<Revision>,
}

#[derive(Clone, Debug)]
struct Revision {
    space: WorkingSpace,
    size: [u32; 2],
    content_id: u64,
    displaced: usize,
    layers: Vec<Layer>,
    timing: AnimationTiming,
    timeline: Option<Timeline>,
    editing_frame: usize,
}
impl Revision {
    fn stored_layers(&self) -> impl Iterator<Item = &Layer> {
        self.layers
            .iter()
            .chain(self.timeline.iter().flat_map(|t| t.cels.iter().flatten()))
    }
}
impl Document {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            working_space: Default::default(),
            mask_target: None,
            width: width.clamp(1, 4096),
            height: height.clamp(1, 4096),
            fps: 12,
            frames: 12,
            layers: vec![
                Layer::new(1, "Paint", LayerKind::Raster),
                Layer::new(2, "Moving paint", LayerKind::Raster),
                Layer::new(3, "Line boil", LayerKind::Procedural),
            ],
            next_id: 4,
            boil_repeats: 4,
            boil_poses: 3,
            legacy_brush_repeats: None,
            timeline: None,
            editing_frame: 0,
            revision_number: 0,
            content_id: 0,
            undo: VecDeque::new(),
            redo: vec![],
        }
    }
    pub fn timing(&self) -> AnimationTiming {
        AnimationTiming {
            fps: self.fps,
            frames: self.frames,
            repeats: self.boil_repeats,
            poses: self.boil_poses,
        }
    }
    pub fn duration_ms(&self) -> u32 {
        ((u64::from(self.frames) * 1000) / u64::from(self.fps.max(1))).min(u64::from(u32::MAX))
            as u32
    }
    pub fn set_timing(
        &mut self,
        fps: u32,
        duration_ms: u32,
        repeats: u32,
        poses: u32,
    ) -> Result<(), String> {
        let timing = AnimationTiming::checked(fps, duration_ms, repeats, poses)?;
        self.validate_vectors(timing.frames)?;
        for stroke in self.stored_layers().flat_map(|l| &l.strokes) {
            if let Some(variation) = stroke.variation {
                variation
                    .validate(timing.frames)
                    .map_err(|err| format!("Stroke {}: {err}", stroke.id))?;
            }
        }
        let previous = self.timing();
        if timing != previous {
            self.remember(self.revision());
            self.replace_timing(timing);
        }
        Ok(())
    }
    fn uses_animated_brush(&self) -> bool {
        self.stored_layers()
            .flat_map(|l| &l.strokes)
            .any(|s| s.variation.is_some())
    }
    pub fn snapshot(&self) -> Self {
        Self {
            working_space: self.working_space,
            mask_target: None,
            width: self.width,
            height: self.height,
            fps: self.fps,
            frames: self.frames,
            layers: self.layers.clone(),
            next_id: self.next_id,
            boil_repeats: self.boil_repeats,
            boil_poses: self.boil_poses,
            legacy_brush_repeats: None,
            timeline: self.timeline.clone(),
            editing_frame: self.editing_frame,
            revision_number: self.revision_number,
            content_id: self.content_id,
            undo: VecDeque::new(),
            redo: Vec::new(),
        }
    }
    fn index(&self, id: u64) -> Result<usize, String> {
        self.layers
            .iter()
            .position(|l| l.id == id)
            .ok_or_else(|| "Unknown layer".into())
    }
    pub fn content_id(&self) -> u64 {
        self.content_id
    }
    pub fn revision_number(&self) -> u64 {
        self.revision_number
    }
    fn revision(&self) -> Revision {
        Revision {
            space: self.working_space,
            size: [self.width, self.height],
            displaced: 0,
            content_id: self.content_id,
            layers: self.layers.clone(),
            timing: self.timing(),
            timeline: self.timeline.clone(),
            editing_frame: self.editing_frame,
        }
    }
    fn edit_slot(&self, layer: usize) -> Option<usize> {
        (self.timeline.is_some() && !self.layers[layer].shared).then_some(self.editing_frame)
    }
    fn slot_layers(&self, slot: Option<usize>) -> &[Layer] {
        match slot {
            Some(frame) => &self.timeline.as_ref().unwrap().cels[frame],
            None => &self.layers,
        }
    }
    fn commit(&mut self, slot: Option<usize>, layers: Vec<Layer>) {
        let previous = self.revision();
        match slot {
            Some(frame) => self.timeline.as_mut().unwrap().cels[frame] = layers,
            None => self.layers = layers,
        }
        self.remember(previous);
    }
    fn remember(&mut self, mut previous: Revision) {
        // Appends share every older path. Account for replaced or deleted payloads only.
        previous.displaced = self.displaced(&previous);
        self.revision_number = self.revision_number.wrapping_add(1);
        self.content_id = self.revision_number;
        self.undo.push_back(previous);
        self.redo.clear();
        while !self.undo.is_empty()
            && (self.undo.len() > 32 || self.history_bytes() > HISTORY_BYTES)
        {
            self.undo.pop_front();
        }
    }
    fn replace_timing(&mut self, timing: AnimationTiming) {
        self.fps = timing.fps;
        self.frames = timing.frames;
        self.boil_repeats = timing.repeats;
        self.boil_poses = timing.poses;
    }
    fn restore(&mut self, state: Revision) -> Revision {
        let previous = Revision {
            space: self.working_space,
            size: [self.width, self.height],
            displaced: 0,
            content_id: self.content_id,
            layers: std::mem::replace(&mut self.layers, state.layers),
            timing: self.timing(),
            timeline: std::mem::replace(&mut self.timeline, state.timeline),
            editing_frame: std::mem::replace(&mut self.editing_frame, state.editing_frame),
        };
        [self.width, self.height] = state.size;
        self.content_id = state.content_id;
        self.working_space = state.space;
        self.replace_timing(state.timing);
        if self
            .mask_target
            .is_some_and(|id| !self.layers.iter().any(|l| l.id == id && l.style.masked))
        {
            self.mask_target = None;
        }
        self.revision_number = self.revision_number.wrapping_add(1);
        previous
    }
    fn displaced(&self, prior: &Revision) -> usize {
        let mut next = self.stored_layers();
        let dropped = 0;
        for old in prior.stored_layers() {
            let replacement = next.next();
            if old.strokes.is_empty() {
                continue;
            }
            if let Some(new) = replacement
                && new.strokes.len() >= old.strokes.len()
                && old
                    .strokes
                    .iter()
                    .zip(&new.strokes)
                    .all(|(a, b)| Arc::ptr_eq(a, b))
            {
                continue;
            }
            let kept: std::collections::HashSet<_> = self
                .stored_layers()
                .flat_map(|l| l.strokes.iter().map(Arc::as_ptr))
                .collect();
            return prior
                .stored_layers()
                .flat_map(|l| &l.strokes)
                .filter(|s| !kept.contains(&Arc::as_ptr(s)))
                .map(|s| s.storage())
                .sum();
        }
        dropped
    }
    pub fn history_bytes(&self) -> usize {
        // Immutable paths are shared. Charge only the pointer tables and superseded allocations.
        let live: BTreeSet<_> = self
            .stored_layers()
            .flat_map(|l| {
                l.tiles
                    .values()
                    .chain(l.mask.values())
                    .chain(l.image.iter().flat_map(|im| [&im.rgba, &im.icc]))
                    .map(Arc::as_ptr)
            })
            .collect();
        let mut seen = live;
        let mut vecs: BTreeSet<_> = self
            .stored_layers()
            .filter_map(|l| l.vector.as_ref().map(Arc::as_ptr))
            .collect();
        let mut size = 0;
        for l in self.undo.iter().flat_map(Revision::stored_layers) {
            if let Some(v) = &l.vector
                && vecs.insert(Arc::as_ptr(v))
            {
                size += v.bytes();
            }
            size +=
                std::mem::size_of::<Layer>() + l.strokes.len() * std::mem::size_of::<Arc<Stroke>>();
            for buf in l
                .tiles
                .values()
                .chain(l.mask.values())
                .chain(l.image.iter().flat_map(|im| [&im.rgba, &im.icc]))
            {
                if seen.insert(Arc::as_ptr(buf)) {
                    size += buf.len()
                }
            }
        }
        size + self.undo.iter().map(|r| r.displaced).sum::<usize>()
    }
    pub fn has_history(&self, redo: bool) -> bool {
        if redo {
            !self.redo.is_empty()
        } else {
            !self.undo.is_empty()
        }
    }
    pub fn undo(&mut self) -> bool {
        let Some(state) = self.undo.pop_back() else {
            return false;
        };
        let previous = self.restore(state);
        self.redo.push(previous);
        true
    }
    pub fn redo(&mut self) -> bool {
        let Some(state) = self.redo.pop() else {
            return false;
        };
        let previous = self.restore(state);
        let mut previous = previous;
        previous.displaced = self.displaced(&previous);
        self.undo.push_back(previous);
        true
    }
    pub fn add_layer(&mut self, kind: LayerKind) -> Result<u64, String> {
        if self.layers.len() >= MAX_LAYERS {
            return Err("Layer limit reached".into());
        }
        let id = self.take_id()?;
        let previous = self.revision();
        let layer = Layer::new(id, &format!("Layer {id}"), kind);
        if let Some(timeline) = &mut self.timeline {
            for cel in &mut timeline.cels {
                cel.push(layer.clone());
            }
        }
        self.layers.push(layer);
        self.remember(previous);
        Ok(id)
    }
    fn take_id(&mut self) -> Result<u64, String> {
        let id = self.next_id;
        self.next_id = id.checked_add(1).ok_or("ID overflow")?;
        Ok(id)
    }
    pub fn visibility(&mut self, layer: u64, visible: bool) -> Result<(), String> {
        let i = self.index(layer)?;
        let previous = self.revision();
        self.layers[i].visible = visible;
        if let Some(timeline) = &mut self.timeline {
            for cel in &mut timeline.cels {
                cel[i].visible = visible;
            }
        }
        self.remember(previous);
        Ok(())
    }
    pub fn paint(
        &mut self,
        layer: u64,
        samples: Vec<Sample>,
        brush: Brush,
        seed: u32,
        amount: f32,
        erase: bool,
    ) -> Result<u64, String> {
        let i = self.index(layer)?;
        if self.layers[i].style.locked {
            return Err("Layer locked".into());
        }
        if !valid_trace(&samples) || !brush.valid() || !(0. ..=64.).contains(&amount) {
            return Err("Stroke exceeds supported parameter bounds".into());
        }
        if self.scene(layer).is_some() && self.mask_target != Some(layer) {
            return Err("Choose a paint layer".into());
        }
        let id = self.next_id;
        // Preserve the sparse tile fast path until chronological replay is needed.
        let slot = self.edit_slot(i);
        let target = &self.slot_layers(slot)[i];
        // The original paint API ignores the Line Boil amount on legacy raster layers.
        let amount = if target.kind == LayerKind::Procedural {
            amount
        } else {
            0.
        };
        if self.mask_target == Some(layer) && target.style.masked {
            return self.paint_mask(i, &dabs(&samples, brush, seed, erase));
        }
        if !erase && !self.paper().plain() {
            return self.paint_recipe(
                layer,
                samples,
                brush,
                brush::surface_tip(brush),
                seed,
                false,
                None,
                amount,
            );
        }
        if erase && target.style.alpha {
            return Err("Turn off alpha lock to erase".into());
        }
        if target.kind == LayerKind::Procedural
            || !target.strokes.is_empty()
            || target.image.is_some()
        {
            return self.retain_stroke(
                i,
                Stroke {
                    paper: Paper::None,
                    recipe: None,
                    atop: target.style.alpha,
                    id,
                    samples,
                    brush,
                    seed,
                    amount: if erase { 0. } else { amount },
                    version: 1,
                    variation: None,
                    erase,
                },
            );
        }
        let mut layers = self.slot_layers(slot).to_vec();
        let ceiling = MAX_TILES
            - (self
                .stored_layers()
                .map(|l| l.tiles.len() + l.mask.len())
                .sum::<usize>()
                - layers[i].tiles.len());
        stamp_mode(
            &mut layers[i].tiles,
            &dabs(&samples, brush, seed, erase),
            self.width,
            self.height,
            ceiling,
            target.style.alpha,
        )?;
        self.take_id()?;
        self.commit(slot, layers);
        Ok(id)
    }
    pub fn paint_boil(
        &mut self,
        layer: u64,
        samples: Vec<Sample>,
        brush: Brush,
        seed: u32,
        amount: f32,
    ) -> Result<u64, String> {
        let i = self.index(layer)?;
        if self.layers[i].shared
            || !valid_trace(&samples)
            || !brush.valid()
            || !(0. ..=64.).contains(&amount)
        {
            return Err("Line Boil needs a painting layer and valid stroke".into());
        }
        if !self.paper().plain() && self.mask_target != Some(layer) {
            return self.paint_recipe(
                layer,
                samples,
                brush,
                brush::surface_tip(brush),
                seed,
                false,
                None,
                amount,
            );
        }
        self.retain_stroke(
            i,
            Stroke {
                paper: Paper::None,
                recipe: None,
                atop: self.layers[i].style.alpha,
                id: self.next_id,
                samples,
                brush,
                seed,
                amount,
                version: 1,
                variation: None,
                erase: false,
            },
        )
    }
    pub fn paint_animated(
        &mut self,
        layer: u64,
        samples: Vec<Sample>,
        brush: Brush,
        seed: u32,
        variation: BrushVariation,
    ) -> Result<u64, String> {
        let i = self.index(layer)?;
        if self.layers[i].shared {
            return Err("Shared backgrounds are static".into());
        }
        if !valid_trace(&samples) || !brush.valid() {
            return Err("Animated brush exceeds supported parameter bounds".into());
        }
        variation.validate(self.frames)?;
        if !self.paper().plain() && self.mask_target != Some(layer) {
            return self.paint_recipe(
                layer,
                samples,
                brush,
                brush::surface_tip(brush),
                seed,
                false,
                Some(variation),
                0.,
            );
        }
        self.retain_stroke(
            i,
            Stroke {
                paper: Paper::None,
                recipe: None,
                atop: self.layers[i].style.alpha,
                id: self.next_id,
                samples,
                brush,
                seed,
                amount: 0.,
                version: 1,
                variation: Some(variation),
                erase: false,
            },
        )
    }
    pub fn edit_animated(
        &mut self,
        layer: u64,
        stroke: u64,
        variation: BrushVariation,
    ) -> Result<(), String> {
        variation.validate(self.frames)?;
        let i = self.index(layer)?;
        if self.layers[i].style.locked {
            return Err("Layer locked".into());
        }
        let slot = self.edit_slot(i);
        let layers = self.slot_layers(slot);
        let index = layers[i]
            .strokes
            .iter()
            .position(|s| s.id == stroke)
            .ok_or("Unknown stroke")?;
        let current = layers[i].strokes[index]
            .variation
            .ok_or("Choose an animated brush stroke")?;
        if current != variation {
            let mut layers = layers.to_vec();
            Arc::make_mut(&mut layers[i].strokes[index]).variation = Some(variation);
            self.commit(slot, layers);
        }
        Ok(())
    }
    fn retain_stroke(&mut self, layer: usize, stroke: Stroke) -> Result<u64, String> {
        if self.layers[layer].style.locked {
            return Err("Layer locked".into());
        }
        if self.mask_target == Some(self.layers[layer].id) && self.layers[layer].style.masked {
            return self.paint_mask(
                layer,
                &dabs(&stroke.samples, stroke.brush, stroke.seed, stroke.erase),
            );
        }
        if self.scene(self.layers[layer].id).is_some() {
            return Err("Choose a paint layer".into());
        }
        self.check_bytes(&stroke)?;
        let slot = self.edit_slot(layer);
        let mut layers = self.slot_layers(slot).to_vec();
        let id = stroke.id;
        layers[layer].strokes.push(Arc::new(stroke));
        self.take_id()?;
        self.commit(slot, layers);
        Ok(id)
    }
    pub fn motion(&mut self, layer: u64, stroke: Option<u64>, amount: f32) -> Result<(), String> {
        let i = self.index(layer)?;
        if self.layers[i].style.locked {
            return Err("Layer locked".into());
        }
        if !(0. ..=64.).contains(&amount) {
            return Err("Motion amount out of bounds".into());
        }
        if self.layers[i].shared {
            return Err("Shared backgrounds are static".into());
        }
        let slot = self.edit_slot(i);
        let mut layers = self.slot_layers(slot).to_vec();
        if layers[i].vector.is_some() {
            return Err("Set wiggle on vector objects".into());
        }
        match stroke {
            Some(id) => {
                let target = layers[i]
                    .strokes
                    .iter_mut()
                    .find(|s| s.id == id)
                    .ok_or("Unknown stroke")?;
                if target.erase {
                    return Err("Erase masks stay fixed in layer coordinates".into());
                }
                if target.variation.is_some() {
                    return Err("Animated brush strokes have their own variation".into());
                }
                Arc::make_mut(target).amount = amount;
            }
            None if layers[i].kind == LayerKind::Raster => layers[i].amount = amount,
            None => return Err("Choose a retained stroke".into()),
        }
        self.commit(slot, layers);
        Ok(())
    }
    pub fn delete(&mut self, layer: u64, id: u64) -> Result<(), String> {
        let i = self.index(layer)?;
        if self.layers[i].style.locked {
            return Err("Layer locked".into());
        }
        let slot = self.edit_slot(i);
        let mut layers = self.slot_layers(slot).to_vec();
        let index = layers[i]
            .strokes
            .iter()
            .position(|s| s.id == id)
            .ok_or("Unknown stroke")?;
        layers[i].strokes.remove(index);
        self.commit(slot, layers);
        Ok(())
    }
    pub fn render(&self, frame: u32, rest: bool) -> Vec<u8> {
        self.render_live(frame, rest, None)
    }
    /// Reference-only comparison. The interactive GPU renderer uses integer raster shifts.
    pub fn render_fractional(&self, frame: u32, rest: bool) -> Vec<u8> {
        self.render_inner(FrameSample::legacy(frame, rest), None, true, true)
    }
    pub fn render_live(&self, frame: u32, rest: bool, live: Option<(u64, &[Dab])>) -> Vec<u8> {
        self.render_sample(FrameSample::legacy(frame, rest), live)
    }
    pub fn render_sample(&self, sample: FrameSample, live: Option<(u64, &[Dab])>) -> Vec<u8> {
        self.render_inner(sample, live, false, true)
    }
    pub fn render_thumbnail(&self, frame: usize, shared: bool) -> Vec<u8> {
        self.render_inner(
            FrameSample {
                authored: frame,
                ..FrameSample::legacy(0, true)
            },
            None,
            false,
            shared,
        )
    }
    pub fn preview_dabs(
        &self,
        samples: &[Sample],
        brush: Brush,
        seed: u32,
        erase: bool,
        variation: Option<BrushVariation>,
        sample: FrameSample,
    ) -> Vec<Dab> {
        if !erase && !self.paper().plain() && self.mask_target.is_none() {
            return self.recipe_preview(
                samples,
                brush,
                brush::surface_tip(brush),
                seed,
                false,
                variation,
                sample,
            );
        }
        let mut marks = dabs(samples, brush, seed, erase);
        if let Some(variation) = variation.filter(|_| sample.wiggle && !sample.rest) {
            variation.apply(
                &mut marks,
                brush.spacing,
                seed,
                variation.pose(sample.motion, self.frames, seed),
            );
        }
        marks
    }
    fn render_inner(
        &self,
        sample: FrameSample,
        live: Option<(u64, &[Dab])>,
        fractional: bool,
        shared: bool,
    ) -> Vec<u8> {
        if let Some(stage) = self.resolve_vectors(sample) {
            return stage.render_inner(sample, live, fractional, shared);
        }
        if !fractional && self.needs_studio(sample.authored) {
            return self.composite(sample, live, shared, true);
        }
        let mut out = vec![0; (self.width * self.height * 4) as usize];
        let timing = self.timing();
        for layer in self
            .authored_layers(sample.authored)
            .filter(|l| l.visible && (shared || !l.shared))
        {
            let overlay = live.filter(|(id, _)| *id == layer.id).map(|(_, d)| d);
            let mut scratch;
            let source = if !layer.strokes.is_empty() || overlay.is_some() {
                scratch = layer.tiles.clone();
                for stroke in &layer.strokes {
                    let _ = stamp_tiles(
                        &mut scratch,
                        &stroke.dabs_sampled(sample, timing),
                        self.width,
                        self.height,
                        MAX_TILES,
                    );
                }
                if let Some(d) = overlay {
                    let _ = stamp_tiles(&mut scratch, d, self.width, self.height, MAX_TILES);
                }
                &scratch
            } else {
                &layer.tiles
            };
            let vertical =
                layer.offset_px(sample.motion, self.frames, sample.rest || overlay.is_some())[1];
            if fractional && vertical.fract() != 0. {
                over_fractional_vertical(&mut out, self.width, self.height, source, vertical);
                continue;
            }
            let dy = vertical.round() as i32;
            for (&(tx, ty), tile) in source {
                let x0 = (tx * TILE) as i32;
                let y0 = (ty * TILE) as i32 + dy;
                let sw = TILE.min(self.width - tx * TILE) as i32;
                let sh = TILE.min(self.height - ty * TILE) as i32;
                for y in 0.max(-y0)..sh.min(self.height as i32 - y0) {
                    for x in 0.max(-x0)..sw.min(self.width as i32 - x0) {
                        let at = ((y as u32 * TILE + x as u32) * 4) as usize;
                        let to = (((y + y0) as u32 * self.width + (x + x0) as u32) * 4) as usize;
                        over(&mut out[to..to + 4], &tile[at..at + 4], false);
                    }
                }
            }
        }
        for p in out.as_chunks_mut::<4>().0 {
            if p[3] > 0 {
                for c in 0..3 {
                    p[c] = quant(srgb(p[c] as f32 / p[3] as f32));
                }
            }
        }
        out
    }
    fn uses_mixed_order(&self) -> bool {
        self.stored_layers().any(|l| {
            (l.kind == LayerKind::Raster && !l.strokes.is_empty())
                || l.strokes.iter().any(|s| s.erase)
        })
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let hybrid = self.working_space != WorkingSpace::LinearSrgb
            || self.stored_layers().any(|l| l.vector.is_some());
        let tools = hybrid
            || self.stored_layers().any(|l| {
                l.text.is_some()
                    || l.label != 0
                    || l.strokes
                        .iter()
                        .any(|s| s.recipe.as_ref().is_some_and(|r| r.clip.is_some()))
            })
            || self.timeline.as_ref().is_some_and(|t| !t.holds.is_empty());
        let advanced = tools
            || self
                .stored_layers()
                .any(|l| l.strokes.iter().any(|s| s.recipe.is_some()));
        let packed = advanced
            || self.studio_file()
            || self.stored_layers().map(|l| l.tiles.len()).sum::<usize>() > 48;
        let raw = if packed {
            self.pack(advanced)?
        } else {
            serde_json::to_vec(self).map_err(|e| e.to_string())?
        };
        if raw.len() > MAX_RAW {
            return Err("Checkpoint too large".into());
        }
        let mut out = if hybrid {
            b"PWGB"
        } else if tools {
            b"PWGA"
        } else if advanced {
            b"PWG9"
        } else if packed {
            STUDIO_MAGIC
        } else if self.uses_mixed_order() {
            MIXED_MAGIC
        } else if self.timeline.is_some() {
            TIMELINE_MAGIC
        } else if self.uses_animated_brush() {
            ANIMATED_BRUSH_MAGIC
        } else if self.timing().legacy_compatible() {
            LEGACY_MAGIC
        } else {
            TIMING_MAGIC
        }
        .to_vec();
        out.extend(miniz_oxide::deflate::compress_to_vec_zlib(&raw, 3));
        if out.len() > MAX_FILE {
            return Err("Compressed checkpoint too large".into());
        }
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::decode_with_raw_limit(bytes, MAX_RAW)
    }
    pub fn decode_with_raw_limit(bytes: &[u8], max_raw: usize) -> Result<Self, String> {
        let legacy = bytes.starts_with(LEGACY_MAGIC);
        let legacy_brush = bytes.starts_with(LEGACY_BRUSH_MAGIC);
        let animated = bytes.starts_with(ANIMATED_BRUSH_MAGIC);
        let timeline = bytes.starts_with(TIMELINE_MAGIC);
        let advanced =
            bytes.starts_with(b"PWG9") || bytes.starts_with(b"PWGA") || bytes.starts_with(b"PWGB");
        let studio = advanced || bytes.starts_with(STUDIO_MAGIC);
        let mixed = studio || bytes.starts_with(MIXED_MAGIC);
        if bytes.len() > MAX_FILE
            || (!legacy
                && !legacy_brush
                && !animated
                && !timeline
                && !mixed
                && !bytes.starts_with(TIMING_MAGIC))
        {
            return Err("Invalid or unsupported checkpoint version".into());
        }
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(
            &bytes[4..],
            max_raw.min(MAX_RAW),
        )
        .map_err(|_| "Invalid or oversized checkpoint payload")?;
        let mut doc: Self = if studio {
            Self::unpack(&raw, advanced)?
        } else {
            serde_json::from_slice(&raw).map_err(|e| e.to_string())?
        };
        if !studio && (doc.studio_file() || mixed != doc.uses_mixed_order()) {
            return Err("Invalid mixed artwork checkpoint version".into());
        }
        if !mixed && timeline != doc.timeline.is_some() {
            return Err("Invalid authored timeline checkpoint version".into());
        }
        let legacy_repeats = doc.legacy_brush_repeats.take();
        if legacy_brush {
            let cycles = legacy_repeats.unwrap_or(1);
            if legacy_repeats.is_some() && (!(1..=64).contains(&cycles) || doc.frames < cycles * 3)
            {
                return Err("Invalid animated brush timing".into());
            }
            for variation in doc
                .layers
                .iter_mut()
                .flat_map(|l| &mut l.strokes)
                .filter_map(|s| Arc::make_mut(s).variation.as_mut())
            {
                variation.cycles = cycles;
                variation.phase_degrees = 0;
                variation.playback = BrushPlayback::Sequential;
            }
        } else if legacy_repeats.is_some()
            || (!animated && !timeline && !mixed && doc.uses_animated_brush())
        {
            return Err("Invalid animated brush checkpoint version".into());
        }
        if legacy {
            if !matches!(doc.fps, 12 | 24) || doc.frames != doc.fps {
                return Err("Invalid Phase 1 timing".into());
            }
            doc.boil_repeats = doc.fps / 3;
            doc.boil_poses = 3;
        }
        doc.validate()?;
        Ok(doc)
    }
    fn validate(&self) -> Result<(), String> {
        let timing = AnimationTiming::checked(
            self.fps,
            self.duration_ms(),
            self.boil_repeats,
            self.boil_poses,
        )?;
        let mut ids = BTreeSet::new();
        if !(1..=4096).contains(&self.width)
            || !(1..=4096).contains(&self.height)
            || self.frames != timing.frames
            || !(1..=MAX_LAYERS).contains(&self.layers.len())
        {
            return Err("Invalid document shape or budget".into());
        }
        if let Some(timeline) = &self.timeline {
            if (!timeline.holds.is_empty()
                && (timeline.holds.len() != timeline.cels.len()
                    || timeline.holds.iter().any(|v| !(1..=60).contains(v))))
                || !(1..=MAX_AUTHORED_FRAMES).contains(&timeline.cels.len())
                || !AUTHORED_RATES.contains(&timeline.fps)
                || self.layers.iter().any(|layer| {
                    !layer.shared
                        && (!layer.tiles.is_empty()
                            || !layer.strokes.is_empty()
                            || layer.amount != 0.)
                })
                || timeline.cels.iter().any(|cel| {
                    cel.len() != self.layers.len()
                        || cel.iter().zip(&self.layers).any(|(layer, base)| {
                            layer.id != base.id
                                || layer.kind != base.kind
                                || layer.visible != base.visible
                                || layer.shared != base.shared
                                || layer.name != base.name
                                || (layer.shared && !layer.tiles.is_empty())
                        })
                })
            {
                return Err("Invalid authored frame layers".into());
            }
        } else if self.layers.iter().any(|l| l.shared) {
            return Err("Shared backgrounds require a timeline".into());
        }
        self.validate_vectors(self.frames)?;
        self.validate_studio()?;
        if self
            .stored_layers()
            .any(|l| l.text.as_ref().is_some_and(|t| !t.valid()) || l.label > 7)
        {
            return Err("Invalid text or label".into());
        }
        self.check_art_budget(std::iter::empty())?;
        for l in &self.layers {
            if l.id == 0 || l.id >= self.next_id || !ids.insert(l.id) {
                return Err("Invalid layer ID".into());
            }
        }
        for l in self.stored_layers() {
            if l.name.len() > 128
                || l.version != 1
                || !(0. ..=64.).contains(&l.amount)
                || (l.shared && !l.strokes.is_empty())
                || (l.kind == LayerKind::Procedural && (!l.tiles.is_empty() || l.amount != 0.))
                || (l.shared && (l.kind != LayerKind::Raster || l.amount != 0.))
            {
                return Err("Invalid layer".into());
            }
            for (&(x, y), data) in &l.tiles {
                if x >= self.width.div_ceil(TILE)
                    || y >= self.height.div_ceil(TILE)
                    || data.len() != TILE_BYTES
                    || data
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|p| p[..3].iter().any(|v| *v > p[3]))
                {
                    return Err("Invalid raster tile".into());
                }
            }
            for s in &l.strokes {
                if s.id == 0
                    || s.id >= self.next_id
                    || !ids.insert(s.id)
                    || s.recipe.as_ref().is_some_and(|r| !r.valid())
                    || s.version != 1
                    || !s.brush.valid()
                    || !valid_trace(&s.samples)
                    || s.recipe
                        .as_ref()
                        .is_some_and(|r| !brush::fits(&s.samples, s.brush, r))
                    || !(0. ..=64.).contains(&s.amount)
                    || (s.variation.is_some() && s.amount != 0.)
                    || (s.erase && (s.variation.is_some() || s.amount != 0.))
                {
                    return Err("Invalid retained stroke".into());
                }
                if let Some(variation) = s.variation {
                    variation.validate(self.frames)?;
                }
            }
        }
        Ok(())
    }
}

fn over_fractional_vertical(out: &mut [u8], width: u32, height: u32, source: &TileMap, shift: f32) {
    let ceiling = shift.ceil() as i32;
    let bottom_weight = ((ceiling as f32 - shift) * 256.).round() as u16;
    let top_weight = 256 - bottom_weight;
    for &(tx, ty) in source.keys() {
        let tile_top = (ty * TILE) as i32;
        let x0 = tx * TILE;
        let visible_width = TILE.min(width - x0);
        // The row above can sample the tile's first row. A resident preceding tile
        // already handles that destination, so blend each layer exactly once.
        let preceding_tile_present = ty > 0 && source.contains_key(&(tx, ty - 1));
        let first = if preceding_tile_present {
            tile_top
        } else {
            tile_top - 1
        };
        let start = first.max(-ceiling);
        let end = (tile_top + TILE as i32)
            .min(height as i32)
            .min(height as i32 - ceiling);
        let row = |y: i32| {
            let y = u32::try_from(y).ok().filter(|y| *y < height)?;
            let tile = source.get(&(tx, y / TILE))?;
            let i = ((y % TILE) * TILE * 4) as usize;
            Some(&tile[i..i + visible_width as usize * 4])
        };
        for y in start..end {
            let top = row(y);
            let bottom = row(y + 1);
            let target = ((y + ceiling) as u32 * width + x0) as usize * 4;
            for i in (0..visible_width as usize * 4).step_by(4) {
                let pixel = std::array::from_fn::<_, 4, _>(|channel| {
                    let at = i + channel;
                    let a = top.map_or(0, |bytes| u16::from(bytes[at]));
                    let b = bottom.map_or(0, |bytes| u16::from(bytes[at]));
                    ((a * top_weight + b * bottom_weight + 128) / 256) as u8
                });
                over(&mut out[target + i..target + i + 4], &pixel, false);
            }
        }
    }
}

fn valid_trace(samples: &[Sample]) -> bool {
    !samples.is_empty()
        && samples.len() <= MAX_BRUSH_SAMPLES
        && samples.iter().all(|s| {
            (-4096. ..=8192.).contains(&s.x)
                && (-4096. ..=8192.).contains(&s.y)
                && (0. ..=1.).contains(&s.pressure)
        })
        && samples.windows(2).all(|p| p[0].time <= p[1].time)
}
pub fn linear(x: f32) -> f32 {
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}
pub fn srgb(x: f32) -> f32 {
    if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1. / 2.4) - 0.055
    }
}
fn quant(f: f32) -> u8 {
    (f * 255.).round().clamp(0., 255.) as u8
}
fn hash(mut v: u32) -> u32 {
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb352d);
    v ^= v >> 15;
    v = v.wrapping_mul(0x846ca68b);
    v ^ (v >> 16)
}
fn noise(v: u32) -> f32 {
    (hash(v) >> 8) as f32 / 8_388_608. - 1.
}
pub fn dabs(samples: &[Sample], brush: Brush, seed: u32, erase: bool) -> Vec<Dab> {
    if !valid_trace(samples) || !brush.valid() {
        return vec![];
    }
    let [r, g, b] = brush.color.map(linear);
    let mut result = vec![];
    let mut push = |x: f32, y: f32, p: f32| -> bool {
        if result.len() >= MAX_DABS {
            return false;
        }
        result.push(Dab {
            stamp: None,
            x,
            y,
            radius: brush.radius * (0.20 + 0.80 * p),
            color: [r, g, b, brush.opacity * (0.55 + 0.45 * p)],
            seed: hash(seed ^ result.len() as u32),
            dry: brush.dry,
            erase,
        });
        true
    };
    let first = samples[0];
    push(first.x, first.y, first.pressure);
    let mut remaining = brush.spacing;
    for pair in samples.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let len = dx.hypot(dy);
        let mut at = remaining;
        while at <= len {
            let t = at / len;
            if !push(
                a.x + dx * t,
                a.y + dy * t,
                a.pressure + (b.pressure - a.pressure) * t,
            ) {
                return result;
            }
            at += brush.spacing;
        }
        remaining = at - len;
    }
    let last = samples[samples.len() - 1];
    if remaining < brush.spacing - 0.002 {
        push(last.x, last.y, last.pressure);
    }
    result
}
fn over(dst: &mut [u8], src: &[u8], erase: bool) {
    let inverse = 255 - u16::from(src[3]);
    for c in 0..4 {
        let under = (u16::from(dst[c]) * inverse + 127) / 255;
        dst[c] = (under + if erase { 0 } else { u16::from(src[c]) }).min(255) as u8;
    }
}
fn stamp_tiles(
    tiles: &mut TileMap,
    dabs: &[Dab],
    width: u32,
    height: u32,
    budget: usize,
) -> Result<(), String> {
    stamp_mode(tiles, dabs, width, height, budget, false)
}
fn stamp_mode(
    tiles: &mut TileMap,
    dabs: &[Dab],
    width: u32,
    height: u32,
    budget: usize,
    atop: bool,
) -> Result<(), String> {
    if dabs.first().is_some_and(|m| m.stamp.is_some()) {
        return brush::transfer(tiles, dabs, width, height, budget, atop);
    }
    let ink = |p: &mut [u8], src: &[u8], erase: bool| {
        if !atop {
            over(p, src, erase)
        } else if !erase {
            for c in 0..3 {
                p[c] = ((p[c] as u32 * (255 - src[3] as u32) + src[c] as u32 * p[3] as u32 + 127)
                    / 255)
                    .min(p[3] as u32) as u8;
            }
        }
    };
    for dab in dabs {
        let x0 = (dab.x - dab.radius - 1.).floor().max(0.) as u32;
        let y0 = (dab.y - dab.radius - 1.).floor().max(0.) as u32;
        let x1 = ((dab.x + dab.radius + 1.).ceil() as u32).min(width);
        let y1 = ((dab.y + dab.radius + 1.).ceil() as u32).min(height);
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        let premultiplied = |a: f32| {
            [
                quant(a * dab.color[0]),
                quant(a * dab.color[1]),
                quant(a * dab.color[2]),
                quant(a),
            ]
        };
        let solid = premultiplied(dab.color[3]);
        // Leave a small rounding margin on each side of the one-pixel fringe.
        // The fringe still uses the same hypot and quantization as the reference.
        let inner = (dab.radius - 0.51).max(0.);
        let outer = dab.radius + 0.51;
        let inner_squared = inner * inner;
        let outer_squared = outer * outer;
        for ty in y0 / TILE..=(y1 - 1) / TILE {
            for tx in x0 / TILE..=(x1 - 1) / TILE {
                let key = (tx, ty);
                let origin_x = tx * TILE;
                let origin_y = ty * TILE;
                if !tiles.contains_key(&key) {
                    if dab.erase || atop {
                        continue;
                    }
                    if tiles.len() == budget {
                        return Err("Raster tile budget reached".into());
                    }
                }
                let pixels = Arc::make_mut(
                    tiles
                        .entry(key)
                        .or_insert_with(|| Arc::new(vec![0; TILE_BYTES])),
                );
                for y in y0.max(origin_y)..y1.min(origin_y + TILE) {
                    let dy = y as f32 + 0.5 - dab.y;
                    let dy_squared = dy * dy;
                    let grain_row = if dab.dry {
                        ((dy + 256.).floor() as u32).wrapping_mul(0x5f356495) ^ dab.seed
                    } else {
                        0
                    };
                    for x in x0.max(origin_x)..x1.min(origin_x + TILE) {
                        let dx = x as f32 + 0.5 - dab.x;
                        let distance_squared = dx * dx + dy_squared;
                        if distance_squared > outer_squared {
                            continue;
                        }
                        let i = (((y - origin_y) * TILE + (x - origin_x)) * 4) as usize;
                        if !dab.dry && distance_squared < inner_squared {
                            ink(&mut pixels[i..i + 4], &solid, dab.erase);
                            continue;
                        }
                        let mut a = if distance_squared < inner_squared {
                            dab.color[3]
                        } else {
                            (dab.radius + 0.5 - dx.hypot(dy)).clamp(0., 1.) * dab.color[3]
                        };
                        if dab.dry {
                            let u = (dx + 256.).floor() as u32;
                            let grain = noise(u.wrapping_mul(0x1f123bb5) ^ grain_row);
                            a *= ((grain + 0.55) * 1.25).clamp(0., 1.);
                        }
                        ink(&mut pixels[i..i + 4], &premultiplied(a), dab.erase);
                    }
                }
            }
        }
    }
    Ok(())
}
