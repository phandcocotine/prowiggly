//! A bounded, local painting history. Never serialize drafts into shareable PWG files.
use eframe::egui;
use image::{
    ImageDecoder, RgbImage,
    imageops::{self, FilterType},
};
use prowiggly_engine::{Document, WorkingSpace, profiles};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

const EDGE: u32 = 1280;
const MAX_FRAMES: usize = 1200;
const BUDGET: usize = 48 * 1024 * 1024;
type Shot = Arc<Vec<u8>>;
fn capture(d: &Document) -> Result<Shot, String> {
    let mut rgba = d.render_thumbnail(d.selected_frame(), true);
    if d.working_space != WorkingSpace::LinearSrgb {
        rgba = profiles::transform(
            &rgba,
            &d.working_space.storage(),
            &WorkingSpace::LinearSrgb.icc(),
            0,
        )?;
    }
    // Flatten before resizing so transparent edges stay clean.
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            *c = (255 - ((255 - *c as u32) * a + 127) / 255) as u8;
        }
        p[3] = 255;
    }
    let mut img =
        image::RgbaImage::from_raw(d.width, d.height, rgba).ok_or("Invalid capture size")?;
    if d.width.max(d.height) > EDGE {
        let scale = EDGE as f64 / d.width.max(d.height) as f64;
        let dim = |a: u32| ((a as f64 * scale).round() as u32).max(1);
        img = imageops::resize(&img, dim(d.width), dim(d.height), FilterType::Triangle);
    }
    let rgb = image::DynamicImage::ImageRgba8(img).into_rgb8();
    let mut data = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 89)
        .encode_image(&rgb)
        .map_err(|e| e.to_string())?;
    Ok(Arc::new(data))
}

fn cache(path: &Path) -> Result<PathBuf, String> {
    let name = std::path::absolute(path).map_err(|e| e.to_string())?;
    #[cfg(target_os="ios")]
    let name=name.strip_prefix(crate::ipad::root()).unwrap_or(&name);
    let id = Sha256::digest(name.to_string_lossy().as_bytes());
    Ok(crate::desktop::home()
        .join("Timelapses")
        .join(format!("{id:x}.pwt")))
}
pub fn remove(path: &Path) -> Result<(), String> {
    match fs::remove_file(cache(path)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[derive(Clone, Default)]
pub struct Reel {
    shots: Vec<Shot>,
    bytes: usize,
}
impl Reel {
    pub fn len(&self) -> usize {
        self.shots.len()
    }
    fn add(&mut self, shot: Shot) {
        if self.shots.last() == Some(&shot) {
            return;
        }
        if self.len() >= MAX_FRAMES || self.bytes + shot.len() > BUDGET {
            // Keep the beginning, progressively sample older edits more sparsely.
            self.shots = self.shots.iter().step_by(2).cloned().collect();
            self.bytes = self.shots.iter().map(|f| f.len()).sum();
            while self.bytes + shot.len() > BUDGET && self.len() > 1 {
                self.bytes -= self.shots.remove(1).len()
            }
        }
        self.bytes += shot.len();
        self.shots.push(shot);
    }
    pub fn decode(&self, i: usize) -> Result<RgbImage, String> {
        let data = self.shots.get(i).ok_or("Missing time-lapse frame")?;
        let decoder = image::codecs::jpeg::JpegDecoder::new(Cursor::new(data.as_slice()))
            .map_err(|e| e.to_string())?;
        let (w, h) = decoder.dimensions();
        if w > EDGE || h > EDGE || w == 0 || h == 0 {
            return Err("Invalid time-lapse frame size".into());
        }
        Ok(image::DynamicImage::from_decoder(decoder)
            .map_err(|e| e.to_string())?
            .into_rgb8())
    }
    pub fn load(path: &Path, art: &[u8]) -> Self {
        let read = || -> Option<Self> {
            let f = fs::File::open(cache(path).ok()?).ok()?;
            if f.metadata().ok()?.len() > (BUDGET + MAX_FRAMES * 4 + 68) as u64 {
                return None;
            }
            let mut b = vec![];
            f.take((BUDGET + MAX_FRAMES * 4 + 69) as u64)
                .read_to_end(&mut b)
                .ok()?;
            if b.len() < 68
                || &b[..4] != b"PWT1"
                || b[4..36] != Sha256::digest(art)[..]
                || b[b.len() - 32..] != Sha256::digest(&b[..b.len() - 32])[..]
            {
                return None;
            }
            let mut src = &b[36..b.len() - 32];
            let mut reel = Self::default();
            while !src.is_empty() {
                let size = u32::from_le_bytes(src.get(..4)?.try_into().ok()?) as usize;
                if size == 0 || reel.bytes + size > BUDGET || reel.len() >= MAX_FRAMES {
                    return None;
                }
                reel.bytes += size;
                reel.shots.push(Arc::new(src.get(4..4 + size)?.to_vec()));
                src = &src[4 + size..];
            }
            Some(reel)
        };
        read().unwrap_or_default()
    }
    fn store(&self, path: &Path, hash: [u8; 32]) -> Result<(), String> {
        if self.shots.is_empty() {
            return remove(path);
        }
        let dst = cache(path)?;
        fs::create_dir_all(dst.parent().unwrap()).map_err(|e| e.to_string())?;
        let stage = dst.with_extension(format!("{}.tmp", std::process::id()));
        let write = || -> std::io::Result<()> {
            let mut out = fs::File::create(&stage)?;
            let mut sum = Sha256::new();
            let mut part = |data: &[u8]| -> std::io::Result<()> {
                sum.update(data);
                out.write_all(data)
            };
            part(b"PWT1")?;
            part(&hash)?;
            for jpg in &self.shots {
                part(&(jpg.len() as u32).to_le_bytes())?;
                part(jpg)?;
            }
            out.write_all(&sum.finalize())?;
            out.sync_all()?;
            drop(out);
            fs::rename(&stage, &dst)
        };
        write().map_err(|e| {
            let _ = fs::remove_file(stage);
            e.to_string()
        })
    }
}

#[derive(Clone)]
pub struct Checkpoint {
    reel: Reel,
    include_last: bool,
}
impl Checkpoint {
    pub fn save(mut self, d: &Document, path: &Path, hash: [u8; 32]) -> Result<(), String> {
        if self.include_last {
            self.reel.add(capture(d)?)
        }
        self.reel.store(path, hash)
    }
}

#[derive(Default)]
pub struct Recorder {
    pub reel: Reel,
    last: u64,
    pending: Option<mpsc::Receiver<Result<Shot, String>>>,
    started: Option<Instant>,
    pub error: Option<String>,
}
impl Recorder {
    pub fn open(d: &Document, reel: Reel) -> Self {
        Self {
            reel,
            last: d.revision_number(),
            ..Self::default()
        }
    }
    pub fn checkpoint(&self, d: &Document, on: bool) -> Checkpoint {
        Checkpoint {
            reel: self.reel.clone(),
            include_last: on && self.busy(d),
        }
    }
    pub fn busy(&self, d: &Document) -> bool {
        self.pending.is_some() || self.last != d.revision_number()
    }
    pub fn tick(&mut self, ctx: &egui::Context, d: &Document, on: bool, idle: bool) {
        // A previous capture may still be encoding while the artist pauses.
        // Never schedule the paused revision when that earlier worker finishes.
        if !on {
            self.last = d.revision_number();
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok(data)) => self.reel.add(data),
                Ok(Err(e)) => self.error = Some(e),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("Recording interrupted".into())
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(40));
                    return;
                }
            }
            self.pending = None;
        }
        if !on || !idle || self.last == d.revision_number() {
            return;
        }
        if self
            .started
            .is_some_and(|t| t.elapsed() < Duration::from_millis(100))
        {
            ctx.request_repaint_after(Duration::from_millis(32));
            return;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        let snap = d.snapshot();
        self.last = d.revision_number();
        self.started = Some(Instant::now());
        let wake = ctx.clone();
        match std::thread::Builder::new()
            .name("time-lapse".into())
            .spawn(move || {
                let _ = tx.send(capture(&snap));
                wake.request_repaint();
            }) {
            Ok(_) => self.pending = Some(rx),
            Err(e) => self.error = Some(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{files, media};
    use std::sync::atomic::Ordering;

    fn colour(rgb: [u8; 3]) -> Document {
        let mut d = Document::new(128, 96);
        let [r, g, b] = rgb;
        let n = prowiggly_engine::TILE;
        d.layers[0]
            .tiles
            .insert((0, 0), Arc::new([r, g, b, 255].repeat((n * n) as usize)));
        d
    }
    #[test]
    fn capture_skips_idle_paused_and_duplicate_changes() {
        let ctx = egui::Context::default();
        let mut d = colour([255, 0, 0]);
        let mut r = Recorder::default();
        r.tick(&ctx, &d, true, true);
        assert!(r.pending.is_none());
        d.visibility(1, false).unwrap();
        r.tick(&ctx, &d, false, true);
        r.tick(&ctx, &d, true, true);
        assert!(r.pending.is_none());
        assert!(d.undo());
        r.tick(&ctx, &d, true, false);
        assert!(r.pending.is_none());
        r.tick(&ctx, &d, true, true);
        assert!(r.pending.is_some());
        for _ in 0..200 {
            r.tick(&ctx, &d, true, true);
            if !r.busy(&d) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(r.reel.len(), 1);
        r.reel.add(capture(&d).unwrap());
        assert_eq!(r.reel.len(), 1);
        let px = r.reel.decode(0).unwrap()[(64, 48)].0;
        assert!(px[0] > 245 && px[1] < 10 && px[2] < 10);
        for n in 0..MAX_FRAMES {
            r.reel.add(Arc::new(n.to_le_bytes().to_vec()))
        }
        assert!(r.reel.len() < MAX_FRAMES);
        assert_eq!(r.reel.decode(0).unwrap()[(64, 48)].0, px);
    }

    #[test]
    fn last_edit_survives_save_and_stale_or_corrupt_cache_is_ignored() {
        let path = std::env::temp_dir().join(format!("pw-reel-{}.pwg", std::process::id()));
        let mut d = colour([255, 0, 0]);
        let mut r = Recorder::default();
        r.reel.add(capture(&d).unwrap());
        d.visibility(1, false).unwrap();
        let save = |on| {
            files::save_recorded(
                &path,
                &d,
                &Default::default(),
                0,
                || Ok(()),
                Some(r.checkpoint(&d, on)),
            )
            .unwrap()
        };
        save(false);
        let bytes = fs::read(&path).unwrap();
        assert_eq!(files::open_recorded(&path).unwrap().3.len(), 1);
        save(true);
        assert_eq!(
            bytes,
            fs::read(&path).unwrap(),
            "PWG should not include history"
        );
        let reel = files::open_recorded(&path).unwrap().3;
        assert_eq!(reel.len(), 2);
        assert!(reel.decode(1).unwrap()[(0, 0)].0.iter().all(|v| *v > 250));
        assert_eq!(Reel::load(&path, b"other artwork").len(), 0);
        fs::write(cache(&path).unwrap(), b"PWT1broken").unwrap();
        assert_eq!(files::open_recorded(&path).unwrap().3.len(), 0);
        remove(&path).unwrap();
        let _ = fs::remove_file(path.with_extension("pwg.previous"));
        let _ = fs::remove_file(path.with_extension("pwg.lock"));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn video_roundtrip_order_hold_and_cancel() {
        let path = std::env::temp_dir().join(format!("pw-reel-{}.mp4", std::process::id()));
        let mut r = Reel::default();
        for rgb in [[255, 0, 0], [0, 0, 255]] {
            r.add(capture(&colour(rgb)).unwrap());
        }
        let status = media::Progress::default();
        status.cancel.store(true, Ordering::Relaxed);
        assert!(media::publish_lapse(&r, 8, &path, &status).is_err() && !path.exists());
        status.cancel.store(false, Ordering::Relaxed);
        media::publish_lapse(&r, 8, &path, &status).unwrap();
        assert!(media::publish_lapse(&r, 8, &path, &status).is_err());
        let decoded = std::process::Command::new("ffmpeg")
            .args(["-loglevel", "error", "-i"])
            .arg(&path)
            .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
            .output()
            .unwrap();
        assert!(decoded.status.success());
        let stride = 128 * 96 * 3;
        assert_eq!(decoded.stdout.len(), stride * 27);
        for (i, f) in decoded.stdout.chunks_exact(stride).enumerate() {
            assert!(
                if i < 3 {
                    f[0] > 230 && f[2] < 20
                } else {
                    f[2] > 230 && f[0] < 20
                },
                "frame {i}: {:?}",
                &f[..3]
            )
        }
        fs::remove_file(path).unwrap();
    }
}
