use super::*;
use egui::{FontId, Stroke, vec2};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
pub type Point = [f32; 2];
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Kind {
    Pen,
    Line,
    Arrow,
    Distance,
    Angle,
}
impl Kind {
    pub fn guide(self) -> bool {
        matches!(self, Self::Distance | Self::Angle)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Pen => "Pen",
            Self::Line => "Line",
            Self::Arrow => "Arrow",
            Self::Distance => "Measure",
            Self::Angle => "Angle",
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub kind: Kind,
    pub points: Vec<Point>,
    pub color: [u8; 3],
    pub width: f32,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Pixels,
    Inches,
    Centimeters,
    Millimeters,
}
impl Unit {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pixels => "px",
            Self::Inches => "in",
            Self::Centimeters => "cm",
            Self::Millimeters => "mm",
        }
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guides: Option<crate::workspace::Assist>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub marks: Vec<Arc<Mark>>,
    pub dpi: Option<f32>,
    pub unit: Unit,
}
impl Sheet {
    pub fn validate(&self) -> Result<(), String> {
        if self.guides.as_ref().is_some_and(|g| !g.valid())
            || self.name.as_ref().is_some_and(|s| s.len() > 384)
            || self.marks.len() > 8192
            || self.marks.iter().any(|m| {
                let n = m.points.len();
                !(0.5..=40.).contains(&m.width)
                    || m.points
                        .iter()
                        .flatten()
                        .any(|v| !v.is_finite() || v.abs() > 16384.)
                    || match m.kind {
                        Kind::Angle => n != 3,
                        Kind::Pen => n == 0 || n > 16384,
                        _ => n != 2,
                    }
            })
        {
            return Err("Invalid annotation geometry".into());
        }
        Ok(())
    }
    pub fn resolution(&self) -> Option<f32> {
        self.dpi
            .filter(|v| v.is_finite() && (0.01..=100000.).contains(v))
    }
    pub fn units(&self) -> (Unit, f32) {
        if let Some(dpi) = self.resolution() {
            match self.unit {
                Unit::Inches => (self.unit, 1. / dpi),
                Unit::Centimeters => (self.unit, 2.54 / dpi),
                Unit::Millimeters => (self.unit, 25.4 / dpi),
                _ => (Unit::Pixels, 1.),
            }
        } else {
            (Unit::Pixels, 1.)
        }
    }
    pub fn dimensions(&self, a: Point, b: Point) -> [f32; 3] {
        let delta = (Pos2::from(b) - Pos2::from(a)) * self.units().1;
        [delta.x, delta.y, delta.length()]
    }
    pub fn label(&self, m: &Mark) -> String {
        let p = &m.points;
        if m.kind == Kind::Angle {
            return angle(p[0], p[1], p[2]).map_or("Set both arms".into(), |v| format!("{v:.1}°"));
        }
        let (unit, _) = self.units();
        let [x, y, d] = self.dimensions(p[0], p[1]);
        format!("{d:.2} {}   Δx {x:.2}   Δy {y:.2}", unit.label())
    }
}
pub fn angle(a: Point, v: Point, b: Point) -> Option<f32> {
    let u = Pos2::from(a) - Pos2::from(v);
    let w = Pos2::from(b) - Pos2::from(v);
    if u.length_sq() < 1e-8 || w.length_sq() < 1e-8 {
        return None;
    }
    Some((u.x * w.y - u.y * w.x).abs().atan2(u.dot(w)).to_degrees())
}
#[derive(Clone)]
struct Draft {
    mark: Mark,
    editing: Option<(usize, usize)>,
    stage: usize,
    down: bool,
}
pub struct Overlay {
    pub data: Sheet,
    pub active: bool,
    pub visible: bool,
    pub guides: bool,
    pub kind: Kind,
    pub eraser: bool,
    pub color: [u8; 3],
    pub thickness: f32,
    pub temp: bool,
    pub snap: bool,
    pub selected: Option<usize>,
    pub dpi_entry: f32,
    draft: Option<Draft>,
    scratch: Option<Mark>,
    undo: Vec<Vec<Arc<Mark>>>,
    redo: Vec<Vec<Arc<Mark>>>,
}
impl Default for Overlay {
    fn default() -> Self {
        Self {
            data: Sheet::default(),
            active: false,
            visible: true,
            guides: true,
            kind: Kind::Pen,
            eraser: false,
            color: [15, 200, 230],
            thickness: 2.5,
            temp: false,
            snap: false,
            selected: None,
            dpi_entry: 0.,
            draft: None,
            scratch: None,
            undo: vec![],
            redo: vec![],
        }
    }
}
impl Overlay {
    pub fn from_sheet(mut data: Sheet) -> Self {
        if data.resolution().is_none() {
            data.unit = Unit::Pixels;
            data.dpi = None;
        }
        Self {
            dpi_entry: data.dpi.unwrap_or_default(),
            data,
            ..Default::default()
        }
    }
    pub fn cancel(&mut self) {
        self.draft = None;
        self.scratch = None
    }
    pub fn tool(&mut self, k: Kind, erase: bool) {
        self.cancel();
        self.kind = k;
        self.eraser = erase;
        self.visible = true;
        if k.guide() {
            self.guides = true
        }
    }
    pub fn has_history(&self, redo: bool) -> bool {
        if redo {
            !self.redo.is_empty()
        } else {
            !self.undo.is_empty()
        }
    }
    pub fn history(&mut self, redo: bool) {
        self.cancel();
        self.selected = None;
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(v) = from.pop() {
            to.push(std::mem::replace(&mut self.data.marks, v));
        }
    }
    fn checkpoint(&mut self) {
        if self.undo.len() >= 64 {
            self.undo.remove(0);
        }
        self.undo.push(self.data.marks.clone());
        self.redo.clear()
    }
    pub fn clear(&mut self, all: bool) {
        self.cancel();
        if self.data.marks.is_empty() {
            return;
        }
        if !all && self.selected.is_none() {
            return;
        }
        self.checkpoint();
        if all {
            self.data.marks.clear()
        } else if let Some(i) = self.selected {
            self.data.marks.remove(i);
        }
        self.selected = None;
    }
    pub fn restyle(&mut self) {
        if let Some(i) = self.selected {
            self.checkpoint();
            let m = Arc::make_mut(&mut self.data.marks[i]);
            m.width = self.thickness;
            m.color = self.color;
        }
    }
    fn commit(&mut self, d: Draft) {
        if let Some((i, _)) = d.editing {
            self.checkpoint();
            self.data.marks[i] = Arc::new(d.mark);
            self.selected = Some(i)
        } else if d.mark.kind.guide() && self.temp {
            self.scratch = Some(d.mark)
        } else if self.data.marks.len() < 8192 {
            self.checkpoint();
            self.selected = Some(self.data.marks.len());
            self.data.marks.push(Arc::new(d.mark))
        }
    }
    pub fn keep(&mut self) {
        if let Some(mark) = self.scratch.take() {
            self.temp = false;
            self.commit(Draft {
                mark,
                editing: None,
                stage: 0,
                down: false,
            });
        }
    }
    pub fn temporary(&self) -> bool {
        self.scratch.is_some()
    }
    fn hit(&self, v: view::View, pos: Pos2) -> Option<usize> {
        self.data.marks.iter().rposition(|m| {
            if !self.guides && m.kind.guide() {
                return false;
            }
            let r = 8. + m.width * 0.5;
            m.points.iter().any(|p| v.screen(*p).distance(pos) < r)
                || m.points.windows(2).any(|ab| {
                    let a = v.screen(ab[0]);
                    let d = v.screen(ab[1]) - a;
                    (a + d * ((pos - a).dot(d) / d.length_sq().max(0.001)).clamp(0., 1.))
                        .distance(pos)
                        < r
                })
        })
    }
    pub fn event(&mut self, v: view::View, e: &Event, blocked: bool, shift: bool) {
        if !self.active || !self.visible || (!self.guides && self.kind.guide() && !self.eraser) {
            return;
        }
        let (pos, press, release) = match *e {
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                ..
            } => (pos, pressed, !pressed),
            Event::PointerMoved(pos) => (pos, false, false),
            Event::PointerGone => {
                if self.draft.as_ref().is_some_and(|d| d.down) {
                    self.draft = None;
                }
                return;
            }
            _ => return,
        };
        if blocked && !self.draft.as_ref().is_some_and(|d| d.down) {
            return;
        }
        let mut p = Vec2::from(v.point(pos)).clamp(Vec2::ZERO, v.size);
        if self.snap && self.kind.guide() {
            for (x, max) in [(&mut p.x, v.size.x), (&mut p.y, v.size.y)] {
                if *x * v.scale < 8. {
                    *x = 0.
                } else if (max - *x) * v.scale < 8. {
                    *x = max
                }
            }
        }
        if press && self.draft.is_none() {
            if !v.rect.contains(pos) {
                return;
            }
            self.scratch = None;
            if self.eraser {
                self.selected = self.hit(v, pos);
                self.clear(false);
                return;
            }
            for (i, m) in self.data.marks.iter().enumerate().rev() {
                if m.kind != self.kind || m.kind == Kind::Pen || (!self.guides && m.kind.guide()) {
                    continue;
                }
                if let Some(k) = m
                    .points
                    .iter()
                    .position(|a| v.screen(*a).distance(pos) <= 10.)
                {
                    self.draft = Some(Draft {
                        mark: (**m).clone(),
                        editing: Some((i, k)),
                        stage: k,
                        down: true,
                    });
                    self.selected = Some(i);
                    return;
                }
            }
            if !v.contains(pos) {
                return;
            }
            let count = match self.kind {
                Kind::Pen => 1,
                Kind::Angle => 3,
                _ => 2,
            };
            self.draft = Some(Draft {
                mark: Mark {
                    points: vec![p.into(); count],
                    kind: self.kind,
                    color: self.color,
                    width: self.thickness,
                },
                editing: None,
                stage: 1,
                down: true,
            });
            return;
        }
        let Some(d) = self.draft.as_mut() else { return };
        if press {
            d.down = true;
        }
        let points = &mut d.mark.points;
        if d.mark.kind == Kind::Pen {
            if points.len() < 16384 && (Vec2::from(*points.last().unwrap()) - p).length() > 0.25 {
                points.push(p.into())
            }
        } else {
            let prev = Vec2::from(points[if d.stage == 0 { 1 } else { d.stage - 1 }]);
            if shift {
                let a = std::f32::consts::FRAC_PI_4;
                let u = Vec2::angled(((p - prev).angle() / a).round() * a);
                let mut length = (p - prev).dot(u);
                for (s, t, b) in [(prev.x, u.x, v.size.x), (prev.y, u.y, v.size.y)] {
                    if t.abs() > 1e-5 {
                        length = length.min((if t > 0. { b } else { 0. } - s) / t)
                    }
                }
                p = prev + u * length;
            }
            points[d.stage] = p.into();
            if d.mark.kind == Kind::Angle && d.stage == 1 && d.editing.is_none() {
                points[2] = points[1]
            }
        }
        if release && d.down {
            d.down = false;
            if d.editing.is_none() && d.mark.kind.guide() {
                if v.screen(points[d.stage])
                    .distance(v.screen(points[d.stage - 1]))
                    < 1.
                {
                    return;
                }
                if d.mark.kind == Kind::Angle && d.stage == 1 {
                    d.stage = 2;
                    return;
                }
            }
            let d = self.draft.take().unwrap();
            self.commit(d);
        }
    }
    pub fn paint(&self, p: &egui::Painter, v: view::View) {
        if !self.visible {
            return;
        }
        let paint = |m: &Mark, selected: bool, temp: bool| {
            if m.kind.guide() && !self.guides {
                return;
            }
            let points: Vec<_> = m.points.iter().map(|a| v.screen(*a)).collect();
            let c = workspace::rgb(m.color);
            let stroke = Stroke::new(m.width, c);
            if points.len() == 1 {
                p.circle_filled(points[0], m.width * 0.5, c);
                return;
            }
            if m.kind.guide() {
                p.add(egui::Shape::line(
                    points.clone(),
                    Stroke::new(m.width + 2., Color32::from_black_alpha(140)),
                ));
            }
            p.add(egui::Shape::line(points.clone(), stroke));
            if m.kind == Kind::Arrow {
                let b = points[1];
                let d = (b - points[0]).normalized();
                let a = b - d * 15.;
                let n = d.rot90() * 7.;
                p.add(egui::Shape::line(vec![a + n, b, a - n], stroke));
            }
            if m.kind.guide() || self.active && selected && m.kind != Kind::Pen {
                for pt in &points {
                    p.circle(*pt, 5., c, Stroke::new(1.6, Color32::from_rgb(22, 28, 34)));
                }
            }
            if !m.kind.guide() {
                return;
            }
            let center = if m.kind == Kind::Angle {
                let u = points[0] - points[1];
                let w = points[2] - points[1];
                let start = u.angle();
                let diff = (u.x * w.y - u.y * w.x).atan2(u.dot(w));
                let r = 36f32.min(u.length() * 0.48).min(w.length() * 0.48);
                let arc = (0..=36)
                    .map(|i| points[1] + Vec2::angled(start + diff * i as f32 / 36.) * r)
                    .collect();
                p.add(egui::Shape::line(arc, Stroke::new(2., c)));
                points[1] + Vec2::angled(start + diff * 0.5) * (r + 24.)
            } else {
                let d = (points[1] - points[0]).normalized();
                let normal = vec2(-d.y, d.x);
                points[0].lerp(points[1], 0.5)
                    + normal * (24. + d.y.abs() * 50.) * if normal.y > 0. { -1. } else { 1. }
            };
            if !v.rect.contains(center) && !points.iter().any(|pt| v.rect.contains(*pt)) {
                return;
            }
            let label = format!(
                "{}{}",
                if temp { "Preview  " } else { "" },
                self.data.label(m)
            );
            let text = p.layout_no_wrap(label, FontId::proportional(14.), Color32::WHITE);
            let half = text.size() * 0.5 + vec2(9., 5.);
            let bounds = v.rect.shrink2(half + Vec2::splat(2.));
            if !bounds.is_positive() {
                return;
            }
            let pos = center.clamp(bounds.min, bounds.max);
            let r = Rect::from_center_size(pos, half * 2.);
            p.rect_filled(r, 7., Color32::from_rgba_unmultiplied(26, 29, 37, 232));
            p.galley(pos - text.size() * 0.5, text, Color32::WHITE);
        };
        for (i, m) in self.data.marks.iter().enumerate() {
            if !self
                .draft
                .as_ref()
                .is_some_and(|d| d.editing.is_some_and(|(j, _)| j == i))
            {
                paint(m, self.selected == Some(i), false);
            }
        }
        if let Some(m) = &self.scratch {
            paint(m, true, true)
        }
        if let Some(d) = &self.draft {
            paint(&d.mark, true, self.temp && d.editing.is_none())
        }
    }
}
