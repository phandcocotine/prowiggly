//! All paint arithmetic uses linear working primaries. UI and recipe byte values
//! use a common sRGB-shaped transfer curve. Real ICC TRCs apply at file boundaries.
use super::*;
use moxcms::{ColorProfile, DataColorSpace, Layout, RenderingIntent, TransformOptions};
pub const SPACES: [WorkingSpace; 3] = [
    WorkingSpace::LinearSrgb,
    WorkingSpace::DisplayP3,
    WorkingSpace::AdobeRgb,
];
impl WorkingSpace {
    pub fn label(self) -> &'static str {
        match self {
            Self::LinearSrgb => "sRGB",
            Self::DisplayP3 => "Display P3",
            Self::AdobeRgb => "Adobe RGB (1998)",
        }
    }
    pub fn icc(self) -> ColorProfile {
        match self {
            Self::LinearSrgb => ColorProfile::new_srgb(),
            Self::DisplayP3 => ColorProfile::new_display_p3(),
            Self::AdobeRgb => ColorProfile::new_adobe_rgb(),
        }
    }
    pub fn storage(self) -> ColorProfile {
        let mut icc = self.icc();
        if self == Self::AdobeRgb {
            let curve = ColorProfile::new_srgb().red_trc;
            icc.red_trc = curve.clone();
            icc.green_trc = curve.clone();
            icc.blue_trc = curve;
        }
        icc
    }
}
pub fn options(intent: usize) -> TransformOptions {
    TransformOptions {
        rendering_intent: [
            RenderingIntent::RelativeColorimetric,
            RenderingIntent::Perceptual,
            RenderingIntent::AbsoluteColorimetric,
            RenderingIntent::Saturation,
        ][intent.min(3)],
        ..Default::default()
    }
}
pub fn transform(
    buf: &[u8],
    src: &ColorProfile,
    dst: &ColorProfile,
    intent: usize,
) -> Result<Vec<u8>, String> {
    if buf.len() % 4 != 0 {
        return Err("Expected four channels".into());
    }
    let t = src
        .create_transform_8bit(Layout::Rgba, dst, Layout::Rgba, options(intent))
        .map_err(|e| e.to_string())?;
    let mut out = vec![0; buf.len()];
    t.transform(buf, &mut out).map_err(|e| e.to_string())?;
    if src.color_space == DataColorSpace::Rgb && dst.color_space == DataColorSpace::Rgb {
        for (a, b) in out.chunks_exact_mut(4).zip(buf.chunks_exact(4)) {
            a[3] = b[3]
        }
    }
    Ok(out)
}
pub fn proof(
    data: &[u8],
    space: WorkingSpace,
    printer: Option<&ColorProfile>,
    monitor: &ColorProfile,
    intent: usize,
    warn: bool,
) -> Result<Vec<u8>, String> {
    let work = space.storage();
    let target = printer.unwrap_or(monitor);
    let rgb = transform(data, &work, target, intent)?;
    let mut result = if printer.is_some() {
        transform(&rgb, target, monitor, intent)?
    } else {
        rgb.clone()
    };
    if warn {
        let back = transform(&rgb, target, &work, intent)?;
        for ((o, a), b) in result
            .chunks_exact_mut(4)
            .zip(data.chunks_exact(4))
            .zip(back.chunks_exact(4))
        {
            if (0..3).any(|i| a[i].abs_diff(b[i]) > 9) {
                o[..3].copy_from_slice(&[255, 0, 179]);
            }
        }
    }
    for (o, a) in result.chunks_exact_mut(4).zip(data.chunks_exact(4)) {
        o[3] = a[3];
    }
    Ok(result)
}
impl Document {
    pub fn change_profile(
        &mut self,
        target: WorkingSpace,
        convert: bool,
        intent: usize,
    ) -> Result<(), String> {
        let old = self.working_space;
        if old == target {
            return Ok(());
        }
        let mut d = self.snapshot();
        d.working_space = target;
        if convert || old == WorkingSpace::AdobeRgb || target == WorkingSpace::AdobeRgb {
            let trans = old
                .storage()
                .create_transform_8bit(
                    Layout::Rgba,
                    &target.storage(),
                    Layout::Rgba,
                    options(intent),
                )
                .map_err(|e| e.to_string())?;
            let map = |px: &mut [u8]| -> Result<(), String> {
                if !convert {
                    for p in px.chunks_exact_mut(4) {
                        for c in &mut p[..3] {
                            let v = *c as f32 / 255.;
                            *c = quant(if old == WorkingSpace::AdobeRgb {
                                linear(v).powf(1. / 2.19921875)
                            } else {
                                srgb(v.powf(2.19921875))
                            });
                        }
                    }
                } else {
                    let mut buf = vec![0; px.len()];
                    trans.transform(px, &mut buf).map_err(|e| e.to_string())?;
                    for (a, b) in px.chunks_exact_mut(4).zip(buf.chunks_exact(4)) {
                        a[..3].copy_from_slice(&b[..3]);
                    }
                }
                Ok(())
            };
            let rgb = |c: &mut [u8; 3]| -> Result<(), String> {
                let mut p = [c[0], c[1], c[2], 255];
                map(&mut p)?;
                c.copy_from_slice(&p[..3]);
                Ok(())
            };
            for l in d.layers.iter_mut().chain(
                d.timeline
                    .iter_mut()
                    .flat_map(|t| t.cels.iter_mut().flatten()),
            ) {
                for tile in l.tiles.values_mut() {
                    let buf = Arc::make_mut(tile);
                    for p in buf.chunks_exact_mut(4) {
                        let a = p[3].max(1) as f32;
                        for c in &mut p[..3] {
                            *c = quant(srgb(*c as f32 / a))
                        }
                    }
                    map(buf)?;
                    for p in buf.chunks_exact_mut(4) {
                        let a = p[3] as f32;
                        for c in &mut p[..3] {
                            *c = (linear(*c as f32 / 255.) * a).round() as u8
                        }
                    }
                }
                if let Some(im) = &mut l.image {
                    map(Arc::make_mut(&mut im.rgba).as_mut_slice())?;
                }
                if let Some(t) = &mut l.text {
                    rgb(&mut t.color)?;
                }
                for stroke in &mut l.strokes {
                    let c = &mut Arc::make_mut(stroke).brush.color;
                    let mut a = c.map(quant);
                    rgb(&mut a)?;
                    *c = a.map(|v| v as f32 / 255.)
                }
                if let Some(v) = &mut l.vector {
                    for item in &mut Arc::make_mut(v).items {
                        for c in item.fill.iter_mut().chain(item.stroke.iter_mut()).chain(
                            item.gradient
                                .iter_mut()
                                .flat_map(|g| g.stops.iter_mut().map(|s| &mut s.1)),
                        ) {
                            map(c)?;
                        }
                    }
                }
            }
        }
        self.install(d)
    }
}
