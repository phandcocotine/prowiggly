use super::{DabVertex, LayerDraw, TILE};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    low: [i32; 2],
    high: [i32; 2],
}

impl Rect {
    pub fn canvas(size: [u32; 2]) -> Self {
        Self {
            low: [0, 0],
            high: size.map(|n| n as i32),
        }
    }

    fn tile(x: u32, y: u32, size: [u32; 2], shift: [i32; 2]) -> Self {
        let low = [(x * TILE) as i32, (y * TILE) as i32];
        let high = [
            (low[0] + TILE as i32).min(size[0] as i32),
            (low[1] + TILE as i32).min(size[1] as i32),
        ];
        Self { low, high }.shift(shift)
    }

    fn dab(dab: &DabVertex) -> Self {
        let [x, y, r] = dab.center_radius;
        let extent = r + 0.5;
        Self {
            low: [(x - extent).floor() as i32, (y - extent).floor() as i32],
            high: [(x + extent).ceil() as i32, (y + extent).ceil() as i32],
        }
    }

    fn include(&mut self, other: Self) {
        if other.empty() {
            return;
        }
        if self.empty() {
            *self = other;
            return;
        }
        self.low = [self.low[0].min(other.low[0]), self.low[1].min(other.low[1])];
        self.high = [
            self.high[0].max(other.high[0]),
            self.high[1].max(other.high[1]),
        ];
    }

    pub fn empty(self) -> bool {
        self.low[0] >= self.high[0] || self.low[1] >= self.high[1]
    }

    pub fn area(self) -> u64 {
        if self.empty() {
            0
        } else {
            (self.high[0] - self.low[0]) as u64 * (self.high[1] - self.low[1]) as u64
        }
    }

    pub fn shift(self, by: [i32; 2]) -> Self {
        Self {
            low: [self.low[0] + by[0], self.low[1] + by[1]],
            high: [self.high[0] + by[0], self.high[1] + by[1]],
        }
    }

    pub fn clip(self, size: [u32; 2]) -> Self {
        Self {
            low: [self.low[0].max(0), self.low[1].max(0)],
            high: [
                self.high[0].min(size[0] as i32),
                self.high[1].min(size[1] as i32),
            ],
        }
    }

    pub fn apply_scissor(self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_scissor_rect(
            self.low[0] as u32,
            self.low[1] as u32,
            (self.high[0] - self.low[0]) as u32,
            (self.high[1] - self.low[1]) as u32,
        );
    }
}

pub struct Scene {
    layers: Vec<SourceLayer>,
}

struct SourceLayer {
    id: u64,
    raster: BTreeMap<(u32, u32), Arc<Vec<u8>>>,
    dabs: Vec<DabVertex>,
    erase: Vec<bool>,
    shift: [i32; 2],
}

impl Scene {
    pub fn capture(layers: Vec<LayerDraw<'_>>) -> Self {
        Self {
            layers: layers
                .into_iter()
                .map(|layer| SourceLayer {
                    id: layer.id,
                    raster: layer.raster.clone(),
                    dabs: layer.dabs,
                    erase: layer.erase,
                    shift: layer.shift,
                })
                .collect(),
        }
    }

    pub fn damage(&self, current: &[LayerDraw<'_>], size: [u32; 2]) -> Rect {
        if current.len() != self.layers.len()
            || current
                .iter()
                .zip(&self.layers)
                .any(|(now, old)| now.id != old.id)
        {
            return Rect::canvas(size);
        }
        let mut result = Rect::default();
        for (now, old) in current.iter().zip(&self.layers) {
            for (&(x, y), tile) in &old.raster {
                let identical = now
                    .raster
                    .get(&(x, y))
                    .is_some_and(|v| Arc::ptr_eq(v, tile));
                if !identical || old.shift != now.shift {
                    result.include(Rect::tile(x, y, size, old.shift));
                }
            }
            for (&(x, y), tile) in now.raster {
                let identical = old
                    .raster
                    .get(&(x, y))
                    .is_some_and(|v| Arc::ptr_eq(v, tile));
                if !identical || old.shift != now.shift {
                    result.include(Rect::tile(x, y, size, now.shift));
                }
            }
            if old.dabs != now.dabs || old.erase != now.erase || old.shift != now.shift {
                for dab in &old.dabs {
                    result.include(Rect::dab(dab).clip(size).shift(old.shift));
                }
                for dab in &now.dabs {
                    result.include(Rect::dab(dab).clip(size).shift(now.shift));
                }
            }
        }
        result.clip(size)
    }
}
