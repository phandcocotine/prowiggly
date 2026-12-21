use prowiggly_engine::Document;
#[cfg(test)]
use prowiggly_engine::{Brush, Sample};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
const LIMIT: u64 = (prowiggly_engine::MAX_FILE + META_LIMIT + 12) as u64;

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}
pub(crate) fn read_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > LIMIT {
        return Err("Checkpoint file too large".into());
    }
    let mut bytes = vec![];
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("Checkpoint file too large".into());
    }
    Ok(bytes)
}
use crate::annotations::Sheet;
const META_LIMIT: usize = 8 << 20;
// PWG6 wraps the versioned engine payload. No renderer receives Sheet.
fn encode(doc: &Document, sheet: &Sheet) -> Result<Vec<u8>, String> {
    let art = doc.encode()?;
    if *sheet == Sheet::default() {
        return Ok(art);
    }
    sheet.validate()?;
    let json = serde_json::to_vec(sheet).map_err(|e| e.to_string())?;
    if json.len() > META_LIMIT || json.len() + art.len() + 12 > LIMIT as usize {
        return Err("Checkpoint or annotations exceed the size limit".into());
    }
    let mut out = Vec::with_capacity(json.len() + art.len() + 12);
    out.extend(b"PWG6");
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(checksum(&json).to_le_bytes());
    out.extend(json);
    out.extend(art);
    Ok(out)
}
fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(2166136261u32, |h, &b| {
        (h ^ u32::from(b)).wrapping_mul(16777619)
    })
}
pub(crate) fn decode(bytes: &[u8]) -> Result<(Document, Sheet), String> {
    if !bytes.starts_with(b"PWG6") {
        if bytes.starts_with(b"PWG")
            && !matches!(
                bytes.get(3),
                Some(b'1'..=b'5' | b'7' | b'8' | b'9' | b'A' | b'B')
            )
        {
            return Err("Unsupported document version. Keep original.".into());
        }
        return Document::decode(bytes).map(|d| (d, Sheet::default()));
    }
    if bytes.len() < 12 {
        return Err("Truncated annotation header".into());
    }
    let len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    if len > META_LIMIT || len + 12 >= bytes.len() {
        return Err("Invalid annotation length".into());
    }
    let json = &bytes[12..12 + len];
    if checksum(json).to_le_bytes() != bytes[8..12] {
        return Err("Annotation checksum mismatch".into());
    }
    let sheet: Sheet =
        serde_json::from_slice(json).map_err(|e| format!("Unsupported annotation data: {e}"))?;
    sheet.validate()?;
    Ok((Document::decode(&bytes[12 + len..])?, sheet))
}
pub fn reopen(path: &Path) -> Result<(Document, bool), String> {
    open_sheet(path).map(|(d, _, r)| (d, r))
}
pub fn open_sheet(path: &Path) -> Result<(Document, Sheet, bool), String> {
    open_inner(path, false).map(|(d, s, r, _)| (d, s, r))
}
pub fn open_recorded(
    path: &Path,
) -> Result<(Document, Sheet, bool, crate::timelapse::Reel), String> {
    open_inner(path, true)
}
fn open_inner(
    path: &Path,
    history: bool,
) -> Result<(Document, Sheet, bool, crate::timelapse::Reel), String> {
    match read_bytes(path).and_then(|v| decode(&v).map(|(d, s)| (d, s, v))) {
        Ok((doc, sheet, bytes)) => Ok((
            doc,
            sheet,
            false,
            if history {
                crate::timelapse::Reel::load(path, &bytes)
            } else {
                Default::default()
            },
        )),
        Err(primary) if primary.starts_with("Unsupported") => Err(primary),
        Err(primary) => read_bytes(&sidecar(path, ".previous"))
            .and_then(|v| decode(&v))
            .map(|(d, s)| (d, s, true, Default::default()))
            .map_err(|backup| format!("Open failed: {primary}. Previous checkpoint: {backup}")),
    }
}
struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn staging_path(path: &Path) -> PathBuf {
    static STAGE_ID: AtomicU64 = AtomicU64::new(0);
    let serial = STAGE_ID.fetch_add(1, Ordering::Relaxed);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |t| t.as_nanos());
    sidecar(
        path,
        &format!(".pending-{}-{stamp}-{serial}", std::process::id()),
    )
}
fn stage(path: &Path, bytes: &[u8], fail: bool) -> Result<Stage, String> {
    let temp = staging_path(path);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let stage = Stage(temp);
    let written = if fail {
        file.write_all(&bytes[..bytes.len() / 2])
    } else {
        file.write_all(bytes).and_then(|_| file.sync_all())
    };
    drop(file);
    written.map_err(|e| e.to_string())?;
    if fail {
        return Err("Injected short write (simulated storage exhaustion)".into());
    }
    let verify = read_bytes(&stage.0)?;
    if verify != bytes {
        return Err("Checkpoint read-back mismatch".into());
    }
    decode(&verify)?;
    Ok(stage)
}
#[cfg(test)]
pub fn save(path: &Path, doc: &Document) -> Result<(), String> {
    save_guarded(path, doc, || Ok(()))
}
#[cfg(test)]
pub fn save_guarded(
    path: &Path,
    doc: &Document,
    check: impl Fn() -> Result<(), String>,
) -> Result<(), String> {
    save_with(path, doc, 0, check)
}
#[cfg(test)]
fn save_with(
    path: &Path,
    doc: &Document,
    fail: u8,
    check: impl Fn() -> Result<(), String>,
) -> Result<(), String> {
    save_sheet(path, doc, &Sheet::default(), fail, check)
}
#[cfg(test)]
pub fn save_sheet(
    path: &Path,
    doc: &Document,
    sheet: &Sheet,
    fail: u8,
    check: impl Fn() -> Result<(), String>,
) -> Result<(), String> {
    save_recorded(path, doc, sheet, fail, check, None).map(|_| ())
}
pub fn save_recorded(
    path: &Path,
    doc: &Document,
    sheet: &Sheet,
    fail: u8,
    check: impl Fn() -> Result<(), String>,
    reel: Option<crate::timelapse::Checkpoint>,
) -> Result<String, String> {
    use sha2::Digest;
    check()?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(sidecar(path, ".lock"))
        .map_err(|e| e.to_string())?;
    lock.try_lock()
        .map_err(|_| "Checkpoint already has a writer")?;
    let bytes = encode(doc, sheet)?;
    check()?;
    let pending = stage(path, &bytes, fail == 1)?;
    let recording = reel.map(|r| (r, sha2::Sha256::digest(&bytes).into()));
    drop(bytes);
    if fail == 2 {
        std::mem::forget(pending);
        return Err("Injected stop before publish".into());
    }
    let backup = sidecar(path, ".previous");
    let old = if path.exists() {
        match read_bytes(path).and_then(|bytes| decode(&bytes).map(|_| bytes)) {
            Ok(current) => Some(stage(&backup, &current, false)?),
            Err(error) if error.starts_with("Unsupported") || !backup.exists() => {
                return Err(format!(
                    "Existing checkpoint could not be verified: {error}. Use another path."
                ));
            }
            Err(_) => {
                read_bytes(&backup)
                    .and_then(|bytes| decode(&bytes))
                    .map_err(|error| {
                        format!("Neither checkpoint could be verified: {error}. Use another path.")
                    })?;
                None
            }
        }
    } else {
        None
    };
    // Cancellation wins until publication begins. Keep primary and backup replacement ordered.
    check()?;
    if let Some(old) = old {
        fs::rename(&old.0, backup).map_err(|e| e.to_string())?;
    }
    fs::rename(&pending.0, path).map_err(|e| e.to_string())?;
    // A local recording error must never invalidate an already published artwork.
    if let Some((reel, digest)) = recording
        && let Err(e) = reel.save(doc, path, digest)
    {
        let note = format!("Checkpoint saved · time-lapse unavailable: {e}");
        crate::desktop::log(&note);
        return Ok(note);
    }
    Ok("Checkpoint saved".into())
}

pub fn png(path: &Path, width: u32, height: u32, image: &[u8]) -> Result<(), String> {
    let file = fs::File::create(path).map_err(|e| e.to_string())?;
    encode_png(file, width, height, image)
}
fn encode_png(writer: impl Write, width: u32, height: u32, image: &[u8]) -> Result<(), String> {
    let mut encoder = png::Encoder::new(writer, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(image)?;
            writer.finish()
        })
        .map_err(|e| e.to_string())
}
fn standard_rgb(doc: &Document, image: Vec<u8>) -> Result<Vec<u8>, String> {
    use prowiggly_engine::{WorkingSpace::LinearSrgb, profiles};
    if doc.working_space == LinearSrgb {
        return Ok(image);
    }
    profiles::transform(&image, &doc.working_space.storage(), &LinearSrgb.icc(), 0)
}
pub fn publish_png(
    path: &Path,
    doc: &Document,
    sample: prowiggly_engine::FrameSample,
    check: impl Fn() -> Result<(), String>,
) -> Result<(), String> {
    let image = standard_rgb(doc, doc.render_sample(sample, None))?;
    let temp = staging_path(path);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let pending = Stage(temp);
    let written = encode_png(&mut file, doc.width, doc.height, &image)
        .and_then(|()| file.sync_all().map_err(|e| e.to_string()));
    drop(file);
    written?;
    check()?;
    fs::rename(&pending.0, path).map_err(|e| e.to_string())
}
struct StagedDirectory(PathBuf);
impl Drop for StagedDirectory {
    fn drop(&mut self) {
        // The unique path was created by this job. Do not remove the published destination.
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub fn publish_sequence(
    path: &Path,
    doc: &Document,
    wiggle: bool,
    check: impl Fn() -> Result<(), String>,
) -> Result<u32, String> {
    if path.exists() {
        return Err("PNG sequence destination already exists".into());
    }
    let plan = doc.export_plan(wiggle)?;
    let temp = staging_path(path);
    fs::create_dir(&temp).map_err(|e| e.to_string())?;
    let pending = StagedDirectory(temp);
    write_sequence(&pending.0, doc, plan.frames, plan.fps, |frame| {
        check()?;
        let image = standard_rgb(doc, doc.render_sample(plan.sample(frame), None))?;
        check()?;
        Ok(image)
    })?;
    check()?;
    if path.exists() {
        return Err("PNG sequence destination already exists".into());
    }
    fs::rename(&pending.0, path).map_err(|e| e.to_string())?;
    Ok(plan.frames)
}

#[cfg(test)]
pub fn sequence(
    path: &Path,
    doc: &Document,
    frame: impl FnMut(u32) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    fs::create_dir(path).map_err(|e| e.to_string())?;
    write_sequence(path, doc, doc.frames, doc.fps, frame)
}
fn write_sequence(
    path: &Path,
    doc: &Document,
    frames: u32,
    fps: u32,
    mut frame: impl FnMut(u32) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    for f in 0..frames {
        png(
            &path.join(format!("frame-{f:03}.png")),
            doc.width,
            doc.height,
            &frame(f)?,
        )?;
    }
    fs::write(
        path.join("timing.txt"),
        format!(
            "{frames} frames\n{fps} FPS\nDuration: {:.3} ms\n",
            f64::from(frames) * 1000. / f64::from(fps)
        ),
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn unique_root(tag: &str) -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("prowiggly-{tag}-{}-{now}", std::process::id()))
    }
    #[test]
    fn failed_saves_and_backup_preserve_content() {
        let root = unique_root("test");
        fs::create_dir_all(&root).unwrap();
        let path = root.join("scene.pwg");
        let original = Document::new(64, 64);
        let mut updated = original.clone();
        updated
            .paint(
                1,
                vec![Sample {
                    x: 25.,
                    y: 25.,
                    pressure: 1.,
                    time: 0,
                }],
                Brush::default(),
                8,
                0.,
                false,
            )
            .unwrap();
        save(&path, &original).unwrap();
        assert!(save_with(&path, &updated, 1, || Ok(())).is_err());
        assert_eq!(
            reopen(&path).unwrap().0.render(0, false),
            original.render(0, false)
        );
        assert!(save_with(&path, &updated, 2, || Ok(())).is_err());
        assert_eq!(
            reopen(&path).unwrap().0.render(0, false),
            original.render(0, false)
        );

        save(&path, &updated).unwrap();
        assert_eq!(
            reopen(&path).unwrap().0.render(0, false),
            updated.render(0, false)
        );
        fs::write(&path, b"PWG1 truncated").unwrap();
        let (doc, recovered) = reopen(&path).unwrap();
        assert!(recovered);
        assert_eq!(doc.render(0, false), original.render(0, false));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn export_has_exact_frames() {
        let root = unique_root("sequence");
        let doc = Document::new(8, 8);
        let mut seen = vec![];
        sequence(&root, &doc, |frame| {
            seen.push(frame);
            Ok(doc.render(frame, false))
        })
        .unwrap();
        assert_eq!(seen, (0..12).collect::<Vec<_>>());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 13);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn timeline_sequence_can_exclude_wiggle_without_changing_the_document() {
        let root = unique_root("timeline");
        fs::create_dir(&root).unwrap();
        let mut doc = Document::new(64, 64);
        doc.paint_animated(
            3,
            vec![Sample {
                x: 30.,
                y: 30.,
                pressure: 1.,
                time: 0,
            }],
            Brush::default(),
            6,
            prowiggly_engine::BrushVariation {
                position: 10.,
                ..Default::default()
            },
        )
        .unwrap();
        doc.add_frame(false).unwrap();
        let original = doc.encode().unwrap();
        let with = root.join("with-wiggle");
        let without = root.join("without-wiggle");
        assert_eq!(publish_sequence(&with, &doc, true, || Ok(())).unwrap(), 12);
        assert_eq!(
            publish_sequence(&without, &doc, false, || Ok(())).unwrap(),
            2
        );
        assert_ne!(
            fs::read(with.join("frame-000.png")).unwrap(),
            fs::read(without.join("frame-000.png")).unwrap()
        );
        assert_eq!(original, doc.encode().unwrap());
        fs::remove_dir_all(root).unwrap();
    }
}
