//! Snapshot-only media I/O. No annotation data or presentation textures enter this module.
#[cfg(any(test,not(any(windows,target_os="ios"))))]
use std::process::Command;
#[cfg(not(any(windows,target_os="ios")))]
use std::process::Stdio;
#[cfg(windows)]
#[path = "video.rs"]
mod video;
use image::{ImageDecoder, ImageEncoder};
use moxcms::{ColorProfile, DataColorSpace, Layout};
use prowiggly_engine::{Document, FrameSample, Picture, linear, srgb};
use std::{
    fs::{self, File},
    io::{Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};
type Result<T> = std::result::Result<T, String>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
use prowiggly_engine::{WorkingSpace, profiles};
fn profile(o: &Options) -> Result<Vec<u8>> {
    o.space.icc().encode().map_err(err)
}
pub fn load(path: &Path) -> Result<Picture> {
    load_into(path, WorkingSpace::LinearSrgb)
}
pub fn load_into(path: &Path, space: WorkingSpace) -> Result<Picture> {
    if !path.is_file() || fs::metadata(path).map_err(err)?.len() > 128 << 20 {
        return Err("Choose an image under 128 MiB".into());
    }
    let r = image::ImageReader::open(path)
        .map_err(err)?
        .with_guessed_format()
        .map_err(err)?;
    use image::ImageFormat::*;
    if !matches!(r.format(), Some(Png | Jpeg | WebP | Bmp | Tiff)) {
        return Err("Use PNG, JPEG, WebP, BMP or TIFF".into());
    }
    let mut decoder = r.into_decoder().map_err(err)?;
    let (w, h) = decoder.dimensions();
    if w as u64 * h as u64 > 16_777_216 {
        return Err("Import supports images up to 16 megapixels".into());
    }
    let orientation = decoder.orientation().map_err(err)?;
    let icc = decoder.icc_profile().map_err(err)?.unwrap_or_default();
    if icc.len() > 4 << 20 {
        return Err("Unsupported ICC profile size".into());
    }
    let mut image = image::DynamicImage::from_decoder(decoder).map_err(err)?;
    image.apply_orientation(orientation);
    let (w, h) = (image.width(), image.height());
    let mut rgba = image.into_rgba8().into_raw();
    if !icc.is_empty() || space != WorkingSpace::LinearSrgb {
        let p = if icc.is_empty() {
            ColorProfile::new_srgb()
        } else {
            ColorProfile::new_from_slice(&icc).map_err(|e| format!("Invalid color profile: {e}"))?
        };
        if p.color_space != DataColorSpace::Rgb {
            return Err("Convert non-RGB ICC content to sRGB before importing.".into());
        }
        let t = p
            .create_transform_8bit(
                Layout::Rgba,
                &space.storage(),
                Layout::Rgba,
                Default::default(),
            )
            .map_err(|e| format!("Unsupported RGB transform: {e}"))?;
        let mut out = vec![0; rgba.len()];
        t.transform(&rgba, &mut out).map_err(err)?;
        for (dst, src) in out.chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
            dst[3] = src[3]
        }
        rgba = out;
    }
    Ok(Picture {
        w,
        h,
        rgba: Arc::new(rgba),
        icc: Arc::new(icc),
        x: 0.,
        y: 0.,
        scale: 1.,
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Png,
    Jpeg,
    Webp,
    Animated,
    Gif,
    Apng,
    Mp4,
    Sequence,
    Tiff,
}
use Kind::*;
pub const FORMATS: [Kind; 9] = [Png, Jpeg, Webp, Animated, Gif, Apng, Mp4, Sequence, Tiff];
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Png => "PNG",
            Jpeg => "JPEG",
            Webp => "WebP",
            Animated => "Animated WebP",
            Gif => "GIF",
            Apng => "APNG",
            Mp4 => "MP4",
            Sequence => "PNG sequence",
            Tiff => "TIFF",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            Png => "png",
            Jpeg => "jpg",
            Webp | Animated => "webp",
            Gif => "gif",
            Apng => "apng",
            Mp4 => "mp4",
            Sequence => "frames",
            Tiff => "tiff",
        }
    }
    pub fn motion(self) -> bool {
        matches!(self, Animated | Gif | Apng | Mp4 | Sequence)
    }
    pub fn alpha(self) -> bool {
        !matches!(self, Jpeg | Mp4)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub space: WorkingSpace,
    pub intent: usize,
    pub kind: Kind,
    pub width: u32,
    pub quality: u8,
    pub alpha: bool,
    pub bg: [u8; 3],
    pub fps: u32,
    pub cycles: u32,
    pub looping: bool,
    pub first: usize,
    pub last: usize,
    pub pose: u32,
    pub wiggle: bool,
    pub dpi: u16,
}
pub fn moving(doc: &Document, first: usize, last: usize, wig: bool) -> bool {
    (first..=last).any(|f| {
        let mut base = false;
        doc.authored_layers(f).any(|l| {
            let visible = doc.effective(l.id);
            if !l.style.clip {
                base = visible
                    && (l.vector.is_some()
                        || !l.tiles.is_empty()
                        || !l.strokes.is_empty()
                        || l.image.is_some())
            }
            visible && base && l.moving(wig)
        })
    })
}
impl Options {
    /// Inspect resolved artwork independently of the live preview clock. Stop at the
    /// first visible pose difference or first translucent drawing.
    pub fn inspect(d: &Document, dpi: Option<f32>, cancelled: impl Fn() -> bool) -> Option<Self> {
        let count = d.authored_count();
        let render = |authored, motion| {
            d.render_sample(
                FrameSample {
                    authored,
                    ..FrameSample::legacy(motion, false)
                },
                None,
            )
        };
        let base = render(0, 0);
        let translucent = |p: &[u8]| p.chunks_exact(4).any(|px| px[3] < 255);
        let mut alpha = translucent(&base);
        let mut kind = Kind::Png;
        if count > 1 {
            for frame in 1..count {
                if alpha {
                    break;
                }
                if cancelled() {
                    return None;
                }
                alpha = translucent(&render(frame, 0));
            }
            kind = if !alpha && count as u32 > d.authored_fps() * 2 {
                Mp4
            } else {
                Gif
            };
        } else if moving(d, 0, 0, true) {
            for i in 1..d.frames {
                if cancelled() {
                    return None;
                }
                let other = render(0, i);
                if base != other {
                    kind = Gif;
                    alpha |= translucent(&other);
                    break;
                }
            }
        }
        Some(Self {
            kind,
            alpha,
            ..Self::still(d, dpi)
        })
    }
    /// Current-frame PNG requires no inspection of other frames or motion poses.
    pub fn still(d: &Document, dpi: Option<f32>) -> Self {
        Self {
            space: d.working_space,
            intent: 0,
            kind: Kind::Png,
            width: d.width,
            quality: 90,
            alpha: true,
            bg: [255; 3],
            fps: 0,
            cycles: 1,
            looping: true,
            first: 0,
            last: d.authored_count() - 1,
            pose: 0,
            wiggle: true,
            dpi: dpi.unwrap_or(96.).clamp(1., 65535.) as u16,
        }
    }
    pub fn new(d: &Document, dpi: Option<f32>) -> Self {
        Self::inspect(d, dpi, || false).unwrap()
    }
    pub fn height(&self, d: &Document) -> u32 {
        ((d.height * self.width + d.width / 2) / d.width).max(1)
    }
    pub fn plan(&self, d: &Document) -> Result<Plan> {
        let w = self.width;
        let h = self.height(d);
        if w == 0
            || w > 8192
            || h > 8192
            || w * h > 16_777_216
            || self.last >= d.authored_count()
            || self.first > self.last
            || self.pose >= d.frames
        {
            return Err("Check frame range and dimensions (16 MP maximum).".into());
        }
        if self.kind == Mp4 && (w % 2 != 0 || h % 2 != 0) {
            return Err("Choose even pixel dimensions for MP4.".into());
        }
        let n = d.duration(self.first, self.last);
        let motion = moving(d, self.first, self.last, self.wiggle);
        let mut fps = if n == 1 { d.fps } else { d.authored_fps() };
        if motion {
            fps = lcm(fps, d.fps)
        }
        let mut frames = if n == 1 {
            if motion { d.frames * self.cycles } else { 1 }
        } else {
            n * fps / d.authored_fps()
        };
        if n > 1 && motion {
            frames = lcm(frames, d.frames * fps / d.fps)
        }
        if self.fps > 0 && self.kind.motion() {
            if self.fps % fps != 0 {
                return Err(format!(
                    "Use a multiple of {fps} fps to preserve authored timing and motion samples."
                ));
            }
            frames *= self.fps / fps;
            fps = self.fps;
        }
        if !self.kind.motion() {
            frames = 1;
            fps = 1
        }
        if fps > 120
            || frames == 0
            || frames > 1200
            || frames as u64 * w as u64 * h as u64 > 1 << 29
        {
            return Err(
                "Output exceeds sample budget. Reduce size, frame range or repeats.".into(),
            );
        }
        if self.kind == Gif && fps > 50 {
            return Err("Choose APNG for timing faster than 50 fps.".into());
        }
        Ok(Plan {
            frames,
            fps,
            w,
            h,
            n,
            motion,
        })
    }
}
fn lcm(a: u32, b: u32) -> u32 {
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y)
    }
    a / x * b
}
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub frames: u32,
    pub fps: u32,
    pub w: u32,
    pub h: u32,
    n: u32,
    motion: bool,
}
impl Plan {
    pub fn sample(self, d: &Document, o: &Options, i: u32) -> FrameSample {
        FrameSample {
            authored: d.frame_at(o.first, o.last, (i * d.authored_fps() / self.fps) % self.n),
            motion: if o.kind.motion() && self.motion {
                i * d.fps / self.fps % d.frames
            } else {
                o.pose
            },
            rest: false,
            wiggle: o.wiggle,
        }
    }
    pub fn pixels(self, d: &Document, o: &Options, i: u32) -> Vec<u8> {
        if self.w > d.width
            && self.w <= 4096
            && self.h <= 4096
            && d.authored_layers(self.sample(d, o, i).authored)
                .any(|l| l.vector.is_some())
        {
            let mut stage = d.snapshot();
            if stage.canvas_edit(self.w, self.h, [0.; 2], true, 2).is_ok() {
                return self.pixels(&stage, o, i);
            }
        }
        let mut p = d.render_sample(self.sample(d, o, i), None);
        if self.w != d.width || self.h != d.height || !o.alpha || !o.kind.alpha() {
            let bg = o.bg.map(|v| linear(v as f32 / 255.));
            let mut buf = image::ImageBuffer::<image::Rgba<f32>, Vec<f32>>::from_fn(
                d.width,
                d.height,
                |x, y| {
                    let i = ((y * d.width + x) * 4) as usize;
                    let a = p[i + 3] as f32 / 255.;
                    image::Rgba([
                        linear(p[i] as f32 / 255.) * a,
                        linear(p[i + 1] as f32 / 255.) * a,
                        linear(p[i + 2] as f32 / 255.) * a,
                        a,
                    ])
                },
            );
            if (d.width, d.height) != (self.w, self.h) {
                buf = image::imageops::resize(
                    &buf,
                    self.w,
                    self.h,
                    image::imageops::FilterType::Triangle,
                )
            }
            p.resize((self.w * self.h * 4) as usize, 0);
            for (dst, p) in p.chunks_exact_mut(4).zip(buf.pixels()) {
                for c in 0..3 {
                    let value = if o.alpha && o.kind.alpha() {
                        if p[3] > 0. { p[c] / p[3] } else { 0. }
                    } else {
                        p[c] + bg[c] * (1. - p[3])
                    };
                    dst[c] = (srgb(value.clamp(0., 1.)) * 255.).round() as u8
                }
                dst[3] = if o.alpha && o.kind.alpha() {
                    (p[3] * 255.).round() as u8
                } else {
                    255
                };
            }
        }
        p
    }
}
#[derive(Default)]
pub struct Progress {
    pub cancel: AtomicBool,
    pub current: AtomicU32,
}
impl Progress {
    fn check(&self) -> Result<()> {
        if self.cancel.load(Ordering::Relaxed) {
            Err("Export canceled".into())
        } else {
            Ok(())
        }
    }
}
// MoveFileW omits MOVEFILE_REPLACE_EXISTING, even if another process
// creates the destination after the UI's initial check.
#[cfg(windows)]
fn finish_stage(from: &Path, to: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileW(old: *const u16, new: *const u16) -> i32;
    }
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let (src, dst) = (wide(from), wide(to));
    // SAFETY: both UTF-16 buffers are terminated and live through this synchronous call.
    if unsafe { MoveFileW(src.as_ptr(), dst.as_ptr()) } == 0 {
        return Err(err(std::io::Error::last_os_error()));
    }
    Ok(())
}
#[cfg(target_os="ios")]
fn finish_stage(from:&Path,to:&Path)->Result<()>{
    use std::ffi::{c_char,CString};
    // Atomic, exclusive publish on APFS, including PNG sequence directories.
    unsafe extern "C"{fn renamex_np(old:*const c_char,new:*const c_char,flags:u32)->i32;}
    let old=CString::new(from.as_os_str().as_encoded_bytes()).map_err(err)?;
    let new=CString::new(to.as_os_str().as_encoded_bytes()).map_err(err)?;
    if unsafe{renamex_np(old.as_ptr(),new.as_ptr(),4)}==0 {Ok(())}else{Err(std::io::Error::last_os_error().to_string())}
}
#[cfg(not(any(windows,target_os="ios")))]
fn finish_stage(from: &Path, to: &Path) -> Result<()> {
    fs::rename(from, to).map_err(err)
}
struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        if self.0.is_dir() {
            let _ = fs::remove_dir_all(&self.0);
        } else {
            let _ = fs::remove_file(&self.0);
        }
    }
}
pub fn publish(d: &Document, o: &Options, path: &Path, state: &Progress) -> Result<String> {
    let plan = o.plan(d)?;
    if path.exists() || path.extension().and_then(|v| v.to_str()) != Some(o.kind.ext()) {
        return Err(format!("Choose an unused .{} destination.", o.kind.ext()));
    }
    let stage = if o.kind == Mp4 {
        path.with_extension(format!("{}.partial.mp4", std::process::id()))
    } else {
        path.with_extension(format!("{}.{}.partial", std::process::id(), o.kind.ext()))
    };
    if o.kind == Sequence {
        fs::create_dir(&stage).map_err(err)?
    } else {
        File::create_new(&stage).map_err(err)?;
    }
    let tmp = Stage(stage);
    let write = |i: u32| -> Result<Vec<u8>> {
        state.check()?;
        state.current.store(i, Ordering::Relaxed);
        let rgba = plan.pixels(d, o, i);
        let space = if matches!(o.kind, Gif | Mp4) {
            WorkingSpace::LinearSrgb
        } else {
            o.space
        };
        if d.working_space == space && space != WorkingSpace::AdobeRgb {
            Ok(rgba)
        } else {
            profiles::transform(&rgba, &d.working_space.storage(), &space.icc(), o.intent)
        }
    };
    let Plan {
        w, h, fps, frames, ..
    } = plan;
    match o.kind {
        Png | Apng => {
            let mut png = png_writer(&tmp.0, o, plan)?;
            for i in 0..frames {
                png.write_image_data(&write(i)?).map_err(err)?
            }
            png.finish().map_err(err)?
        }
        Sequence => {
            for i in 0..frames {
                let mut png = png_writer(&tmp.0.join(format!("frame-{i:04}.png")), o, plan)?;
                png.write_image_data(&write(i)?).map_err(err)?;
                png.finish().map_err(err)?
            }
            fs::write(
                tmp.0.join("timing.txt"),
                format!("{frames} frames\n{fps} FPS\n"),
            )
            .map_err(err)?
        }
        Jpeg => {
            use image::codecs::jpeg::*;
            let mut enc =
                JpegEncoder::new_with_quality(File::create(&tmp.0).map_err(err)?, o.quality);
            enc.set_pixel_density(PixelDensity::dpi(o.dpi));
            enc.set_icc_profile(profile(o)?).map_err(err)?;
            let pixels: Vec<_> = write(0)?
                .chunks_exact(4)
                .flat_map(|v| v[..3].iter().copied())
                .collect();
            enc.encode(&pixels, w, h, image::ExtendedColorType::Rgb8)
                .map_err(err)?
        }
        Tiff => {
            use tiff::{
                encoder::{TiffEncoder, colortype::RGBA8},
                tags::{ResolutionUnit, Tag},
            };
            let mut enc = TiffEncoder::new(File::create(&tmp.0).map_err(err)?).map_err(err)?;
            let mut img = enc.new_image::<RGBA8>(w, h).map_err(err)?;
            img.resolution(
                ResolutionUnit::Inch,
                tiff::encoder::Rational {
                    n: o.dpi as u32,
                    d: 1,
                },
            );
            img.encoder()
                .write_tag(Tag::IccProfile, profile(o)?.as_slice())
                .map_err(err)?;
            img.encoder()
                .write_tag(Tag::ExtraSamples, &[2u16][..])
                .map_err(err)?;
            img.write_data(&write(0)?).map_err(err)?
        }
        Webp => {
            let mut enc =
                image::codecs::webp::WebPEncoder::new_lossless(File::create(&tmp.0).map_err(err)?);
            enc.set_icc_profile(profile(o)?).map_err(err)?;
            enc.write_image(&write(0)?, w, h, image::ExtendedColorType::Rgba8)
                .map_err(err)?
        }
        Animated => animated_webp(&tmp.0, o, plan, write)?,
        Gif => {
            let mut f = File::create(&tmp.0).map_err(err)?;
            let mut enc = gif::Encoder::new(&mut f, w as u16, h as u16, &[]).map_err(err)?;
            if o.looping {
                enc.set_repeat(gif::Repeat::Infinite).map_err(err)?
            }
            for i in 0..frames {
                let mut pixels = write(i)?;
                for p in pixels.chunks_exact_mut(4) {
                    if p[3] < 128 { p.fill(0) } else { p[3] = 255 }
                }
                let mut frame = gif::Frame::from_rgba_speed(
                    w as u16,
                    h as u16,
                    &mut pixels,
                    1 + ((100 - o.quality) / 4) as i32,
                );
                frame.dispose = gif::DisposalMethod::Background;
                frame.delay = delay(i, 100, fps) as u16;
                enc.write_frame(&frame).map_err(err)?
            }
            enc.into_inner().map_err(err)?;
        }
        Mp4 => mp4(&tmp.0, o.quality, plan, write)?,
    }
    state.check()?;
    if path.exists() {
        return Err("Destination appeared during export".into());
    }
    finish_stage(&tmp.0, path)?;
    state.current.store(frames, Ordering::Relaxed);
    Ok(format!("Exported {} · {}", o.kind.label(), path.display()))
}
pub fn lapse_frames(len: usize, speed: u32) -> u32 {
    // Each edit holds a whole number of frames. End with a one second hold.
    (len as u32).saturating_sub(1) * (24 / speed) + 24
}

pub fn publish_lapse(
    reel: &crate::timelapse::Reel,
    speed: u32,
    path: &Path,
    state: &Progress,
) -> Result<String> {
    use image::imageops;
    state.check()?;
    if reel.len() == 0 || !matches!(speed, 4 | 8 | 12 | 24) {
        return Err("Invalid time-lapse".into());
    }
    if path.exists()
        || !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("mp4"))
    {
        return Err("Choose a new .mp4 filename".into());
    }
    let last = reel.decode(reel.len() - 1)?;
    let w = (last.width().max(128) + 1) & !1;
    let h = (last.height().max(96) + 1) & !1;
    let frames = lapse_frames(reel.len(), speed);
    let plan = Plan {
        frames,
        fps: 24,
        w,
        h,
        n: 1,
        motion: false,
    };
    let stage = path.with_extension(format!("{}.partial.mp4", std::process::id()));
    File::create_new(&stage).map_err(err)?;
    let tmp = Stage(stage);
    let mut cached = None;
    let mut pixels = Vec::new();
    mp4(&tmp.0, 90, plan, |i| {
        state.check()?;
        state.current.store(i, Ordering::Relaxed);
        let index = ((i * speed / 24) as usize).min(reel.len() - 1);
        if cached != Some(index) {
            let img = reel.decode(index)?;
            let scale = (w as f64 / img.width() as f64).min(h as f64 / img.height() as f64);
            let width = ((img.width() as f64 * scale).round() as u32).clamp(1, w);
            let height = ((img.height() as f64 * scale).round() as u32).clamp(1, h);
            let scaled = imageops::resize(&img, width, height, imageops::FilterType::Triangle);
            let mut mat = image::RgbImage::from_pixel(w, h, image::Rgb([255; 3]));
            imageops::replace(
                &mut mat,
                &scaled,
                ((w - width) / 2).into(),
                ((h - height) / 2).into(),
            );
            pixels = image::DynamicImage::ImageRgb8(mat).into_rgba8().into_raw();
            cached = Some(index)
        }
        Ok(pixels.clone())
    })?;
    state.check()?;
    finish_stage(&tmp.0, path)?;
    state.current.store(frames, Ordering::Relaxed);
    Ok(format!("Time-lapse exported · {}", path.display()))
}

fn png_writer(path: &Path, o: &Options, p: Plan) -> Result<png::Writer<File>> {
    let mut info = png::Info::with_size(p.w, p.h);
    info.color_type = png::ColorType::Rgba;
    info.icc_profile = Some(profile(o)?.into());
    let mut enc = png::Encoder::with_info(File::create(path).map_err(err)?, info).map_err(err)?;
    let ppm = (o.dpi as f32 / 0.0254).round() as u32;
    enc.set_pixel_dims(Some(png::PixelDimensions {
        xppu: ppm,
        yppu: ppm,
        unit: png::Unit::Meter,
    }));
    enc.set_compression(if o.quality > 90 {
        png::Compression::High
    } else if o.quality > 45 {
        png::Compression::Balanced
    } else {
        png::Compression::Fast
    });
    if o.kind == Apng {
        enc.set_animated(p.frames, if o.looping { 0 } else { 1 })
            .map_err(err)?;
        enc.set_frame_delay(1, p.fps as u16).map_err(err)?
    }
    enc.write_header().map_err(err)
}
fn delay(i: u32, units: u32, fps: u32) -> u32 {
    ((i + 1) * units + fps / 2) / fps - (i * units + fps / 2) / fps
}

fn chunk(w: &mut File, id: &[u8; 4], bytes: &[u8]) -> Result<()> {
    w.write_all(id).map_err(err)?;
    w.write_all(&(bytes.len() as u32).to_le_bytes())
        .map_err(err)?;
    w.write_all(bytes).map_err(err)?;
    if bytes.len() % 2 != 0 {
        w.write_all(&[0]).map_err(err)?
    }
    Ok(())
}
fn u24(v: u32) -> [u8; 3] {
    [v as u8, (v >> 8) as u8, (v >> 16) as u8]
}
fn animated_webp(
    path: &Path,
    o: &Options,
    p: Plan,
    frame: impl Fn(u32) -> Result<Vec<u8>>,
) -> Result<()> {
    // WebP extended RIFF container, complete lossless VP8L frames, no blending with prior frames.
    let mut f = File::create(path).map_err(err)?;
    f.write_all(b"RIFF\0\0\0\0WEBP").map_err(err)?;
    let mut header = vec![0x32, 0, 0, 0];
    header.extend(u24(p.w - 1));
    header.extend(u24(p.h - 1));
    chunk(&mut f, b"VP8X", &header)?;
    chunk(&mut f, b"ICCP", &profile(o)?)?;
    chunk(
        &mut f,
        b"ANIM",
        &[0, 0, 0, 0, if o.looping { 0 } else { 1 }, 0],
    )?;
    for i in 0..p.frames {
        let mut b = vec![0u8; 6];
        b.extend(u24(p.w - 1));
        b.extend(u24(p.h - 1));
        b.extend(u24(delay(i, 1000, p.fps)));
        b.push(2);
        let mut single = vec![];
        image::codecs::webp::WebPEncoder::new_lossless(&mut single)
            .write_image(&frame(i)?, p.w, p.h, image::ExtendedColorType::Rgba8)
            .map_err(err)?;
        if single.get(12..16) != Some(b"VP8L") {
            return Err("Unsupported WebP encoder layout".into());
        }
        b.extend(&single[12..]);
        chunk(&mut f, b"ANMF", &b)?;
    }
    let len = f.stream_position().map_err(err)? - 8;
    f.seek(SeekFrom::Start(4)).map_err(err)?;
    f.write_all(&u32::try_from(len).map_err(err)?.to_le_bytes())
        .map_err(err)
}
#[cfg(windows)]
use video::mp4;
#[cfg(target_os="ios")]
fn mp4(path:&Path,quality:u8,p:Plan,mut frame:impl FnMut(u32)->Result<Vec<u8>>)->Result<()>{
    use std::ffi::{CString,c_char,c_void};
    unsafe extern "C"{
        fn pw_movie(path:*const c_char,w:u32,h:u32,fps:u32,q:u8)->*mut c_void;
        fn pw_append(movie:*mut c_void,index:u32,rgba:*const u8)->bool;
        fn pw_finish(movie:*mut c_void,cancel:bool)->bool;
    }
    let name=CString::new(path.as_os_str().as_encoded_bytes()).map_err(err)?;
    let movie=unsafe{pw_movie(name.as_ptr(),p.w,p.h,p.fps,quality)};
    if movie.is_null(){return Err("Unable to start iPad video export".into())}
    let result=(||->Result<()>{
        for i in 0..p.frames{
            let bytes=frame(i)?;
            if bytes.len()!=(p.w*p.h*4) as usize || !unsafe{pw_append(movie,i,bytes.as_ptr())}{
                return Err("iPad video encoding failed".into())
            }
        }
        Ok(())
    })();
    let done=unsafe{pw_finish(movie,result.is_err())};
    result?;
    if !done{return Err("Could not finish the iPad movie".into())}
    Ok(())
}
#[cfg(not(any(windows,target_os="ios")))]
fn mp4(
    path: &Path,
    quality: u8,
    p: Plan,
    mut frame: impl FnMut(u32) -> Result<Vec<u8>>,
) -> Result<()> {
    let mut cmd = Command::new("ffmpeg");

    let mut child = cmd
        .args([
            "-nostdin",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{}x{}", p.w, p.h),
            "-r",
            &p.fps.to_string(),
            "-i",
            "pipe:0",
            "-vf",
            "scale=out_color_matrix=bt709",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-color_primaries",
            "bt709",
            "-colorspace",
            "bt709",
            "-color_trc",
            "iec61966-2-1",
            "-crf",
            &(38 - 26 * quality as u32 / 100).to_string(),
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
        ])
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|_| "Local FFmpeg with H.264 is required for MP4")?;
    let mut stdin = child.stdin.take().unwrap();
    let result = (0..p.frames).try_for_each(|i| stdin.write_all(&frame(i)?).map_err(err));
    drop(stdin);
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(err)?;
    result?;
    if status.success() {
        Ok(())
    } else {
        Err("FFmpeg could not encode H.264".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prowiggly_engine::{Brush, BrushVariation, Sample};
    fn demo() -> Document {
        let mut d = Document::new(128, 96);
        let path = |y| {
            vec![
                Sample {
                    x: 20.,
                    y,
                    pressure: 1.,
                    time: 0,
                },
                Sample {
                    x: 104.,
                    y,
                    pressure: 1.,
                    time: 100,
                },
            ]
        };
        let b = Brush {
            radius: 8.,
            color: [1., 0.25, 0.12],
            opacity: 1.,
            ..Default::default()
        };
        d.paint(1, path(45.), b, 1, 0., false).unwrap();
        d.paint_animated(
            1,
            path(25.),
            Brush {
                color: [0.1, 0.4, 1.],
                ..b
            },
            35,
            BrushVariation {
                position: 7.,
                ..Default::default()
            },
        )
        .unwrap();
        d
    }
    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("batch2-{}-{name}", std::process::id()))
    }
    #[test]
    fn all_codecs() {
        use image::AnimationDecoder;
        let d = demo();
        let mut o = Options::new(&d, Some(300.));
        assert_eq!(o.kind, Gif);
        let root = temp("media");
        fs::create_dir(&root).unwrap();
        for k in FORMATS {
            o.kind = k;
            let path = root.join(format!("{:?}.{}", k, k.ext()));
            let p = o.plan(&d).unwrap();
            publish(&d, &o, &path, &Progress::default()).unwrap();
            assert!(publish(&d, &o, &path, &Progress::default()).is_err());
            let mut file = path.clone();
            if k == Sequence {
                file = file.join("frame-0000.png");
                assert_eq!(fs::read_dir(&path).unwrap().count(), 13)
            }
            let open = || std::io::BufReader::new(File::open(&file).unwrap());
            match k {
                Mp4 => {
                    let raw = Command::new("ffmpeg")
                        .args(["-loglevel", "error", "-i"])
                        .arg(&path)
                        .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
                        .output()
                        .unwrap();
                    assert!(raw.status.success());
                    assert_eq!(raw.stdout.len(), 128 * 96 * 3 * 12);
                    for (i, rgb) in raw.stdout.chunks_exact(128 * 96 * 3).enumerate() {
                        let expected = p.pixels(&d, &o, i as u32);
                        let error: usize = expected
                            .chunks_exact(4)
                            .zip(rgb.chunks_exact(3))
                            .map(|(a, b)| {
                                (0..3).map(|j| a[j].abs_diff(b[j]) as usize).sum::<usize>()
                            })
                            .sum();
                        assert!(
                            error < rgb.len() * 10,
                            "Frame {i} mean error {}",
                            error / rgb.len()
                        );
                    }
                }
                Gif | Apng | Animated => {
                    let frames = match k {
                        Gif => image::codecs::gif::GifDecoder::new(open())
                            .unwrap()
                            .into_frames(),
                        Apng => image::codecs::png::PngDecoder::new(open())
                            .unwrap()
                            .apng()
                            .unwrap()
                            .into_frames(),
                        _ => image::codecs::webp::WebPDecoder::new(open())
                            .unwrap()
                            .into_frames(),
                    }
                    .collect_frames()
                    .unwrap();
                    assert_eq!(frames.len(), 12, "{k:?}");
                    let mut total = 0.;
                    for (i, frame) in frames.iter().enumerate() {
                        let (n, de) = frame.delay().numer_denom_ms();
                        total += n as f64 / de as f64;
                        assert_eq!(frame.buffer().get_pixel(0, 0)[3], 0);
                        if k != Gif {
                            assert!(
                                frame.buffer().as_raw() == &p.pixels(&d, &o, i as u32),
                                "decoded {k:?} sample {i}"
                            )
                        }
                    }
                    assert!((total - 1000.).abs() < 1., "{k:?} duration {total}");
                }
                _ => {
                    let pic = load(&file).unwrap();
                    assert_eq!((pic.w, pic.h), (128, 96));
                    assert!(!pic.icc.is_empty(), "{k:?} missing profile");
                    if k != Jpeg {
                        assert_eq!(pic.rgba[3], 0);
                        let idx = (45 * 128 + 64) * 4;
                        assert_eq!(pic.rgba[idx], 255)
                    }
                }
            }
            // Exercise an independent decoder for interchangeable still formats.
            if matches!(k, Png | Jpeg | Webp | Sequence | Tiff) {
                let decoded = Command::new("ffmpeg")
                    .args(["-loglevel", "error", "-i"])
                    .arg(&file)
                    .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
                    .output()
                    .unwrap();
                assert!(decoded.status.success(), "{k:?}");
                assert_eq!(decoded.stdout.len(), 128 * 96 * 4);
                if k != Jpeg {
                    assert!(
                        decoded.stdout == p.pixels(&d, &o, 0),
                        "{k:?} decoded pixel mismatch"
                    );
                }
            }
            eprintln!("{k:?} decoded {} samples", p.frames);
        }
        #[cfg(windows)]
        {
            let a = root.join("staged");
            let b = root.join("existing");
            fs::write(&a, b"ready").unwrap();
            fs::write(&b, b"keep").unwrap();
            assert!(finish_stage(&a, &b).is_err());
            assert_eq!(fs::read(&b).unwrap(), b"keep");
        }
        let cancel = Progress::default();
        cancel.cancel.store(true, Ordering::Relaxed);
        let dest = root.join("abort.tiff");
        assert!(publish(&d, &o, &dest, &cancel).is_err());
        assert!(!dest.exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn timing_and_recommendations() {
        let mut d = demo();
        d.visibility(1, false).unwrap();
        assert_eq!(Options::new(&d, None).kind, Png);
        d.visibility(1, true).unwrap();
        assert_eq!(Options::new(&d, None).kind, Gif);
        let mut occluded = d.snapshot();
        let id = occluded
            .place(
                Picture {
                    w: 128,
                    h: 96,
                    rgba: Arc::new(vec![255; 128 * 96 * 4]),
                    icc: Default::default(),
                    x: 0.,
                    y: 0.,
                    scale: 1.,
                },
                "Cover",
            )
            .unwrap();
        assert_eq!(Options::new(&occluded, None).kind, Png);
        occluded.visibility(id, false).unwrap();
        assert_eq!(Options::new(&occluded, None).kind, Gif);
        d.add_frame(true).unwrap();
        d.add_frame(false).unwrap();
        let mut o = Options::new(&d, None);
        let p = o.plan(&d).unwrap();
        assert_eq!((p.fps, p.frames), (12, 36));
        for i in 0..36 {
            assert_eq!(p.sample(&d, &o, i).authored, (i as usize / 3) % 3);
        }
        o.wiggle = false;
        assert_eq!(o.plan(&d).unwrap().frames, 3);
        o.fps = 3;
        assert!(o.plan(&d).is_err());
        o.fps = 24;
        o.first = 1;
        let p = o.plan(&d).unwrap();
        assert_eq!(p.frames, 12);
        assert_eq!(p.sample(&d, &o, 6).authored, 2)
    }
    #[test]
    fn profile_orientation_and_placement() {
        use image::codecs::jpeg::JpegEncoder;
        let path = temp("orientation.jpg");
        let mut jpg = JpegEncoder::new_with_quality(File::create(&path).unwrap(), 98);
        jpg.set_exif_metadata(vec![
            73, 73, 42, 0, 8, 0, 0, 0, 1, 0, 18, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
        ])
        .unwrap();
        jpg.encode(&[128; 8 * 4 * 3], 8, 4, image::ExtendedColorType::Rgb8)
            .unwrap();
        drop(jpg);
        let oriented = load(&path).unwrap();
        assert_eq!((oriented.w, oriented.h), (4, 8));
        fs::remove_file(path).unwrap();
        let path = temp("p3.png");
        let icc = ColorProfile::new_display_p3().encode().unwrap();
        let mut png = image::codecs::png::PngEncoder::new(File::create(&path).unwrap());
        png.set_icc_profile(icc.clone()).unwrap();
        png.write_image(&[200, 100, 50, 127], 1, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
        let pic = load(&path).unwrap();
        assert_eq!(*pic.icc, icc);
        eprintln!("Display P3 200/100/50/127 -> {:?}", pic.rgba);
        for (v, w) in pic.rgba.iter().zip([215u8, 93, 31, 127]) {
            assert!(v.abs_diff(w) <= 3)
        }
        let mut d = demo();
        let id = d.place(pic, "Photo").unwrap();
        d.position(id, 8., 5., 4.).unwrap();
        let buf = d.render(0, false);
        assert_eq!(buf[(5 * 128 + 8) * 4 + 3], 127);
        let re = Document::decode(&d.encode().unwrap()).unwrap();
        assert_eq!(re.render(0, false), buf);
        d.undo();
        assert_ne!(d.render(0, false)[(5 * 128 + 8) * 4 + 3], 127);
        fs::remove_file(&path).unwrap();
        let bmp = temp("matte.bmp");
        image::save_buffer(&bmp, &[20, 50, 70], 1, 1, image::ExtendedColorType::Rgb8).unwrap();
        assert_eq!(&load(&bmp).unwrap().rgba[..], &[20, 50, 70, 255]);
        fs::remove_file(bmp).unwrap()
    }
}
