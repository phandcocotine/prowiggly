// Phase 1's current-record subset. No NS objects are instantiated and no archive
// member is extracted. Keep the original keyed metadata alongside the recipe.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
struct BrushSource {
    set: String,
    key: String,
    notes: String,
    raw: Vec<u8>,
    variant: bool,
    partial: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    reset_textures: bool,
}
struct BatchBrush {
    label: String,
    brush: Option<BrushFile>,
    why: String,
}
type Members = BTreeMap<String, Vec<u8>>;
fn archive(bytes: &[u8], job: &TransferProgress) -> ResultT<Members> {
    use std::io::{Cursor, Read};
    // Require classic single-disk ZIP. Count before the index is allocated.
    let x = bytes.len().checked_sub(22).ok_or("Incomplete ZIP")?;
    let e = &bytes[x..];
    let count = u16::from_le_bytes([e[10], e[11]]) as usize;
    if &e[..8] != b"PK\x05\x06\0\0\0\0"
        || e[8..10] != e[10..12]
        || !(1..=8192).contains(&count)
        || !bytes.starts_with(b"PK\x03\x04")
    {
        return Err("Expected a single-volume brush ZIP without comments".into());
    }
    let start = u32::from_le_bytes(e[16..20].try_into().unwrap()) as usize;
    let size = u32::from_le_bytes(e[12..16].try_into().unwrap()) as usize;
    if start + size != x || size > 8 << 20 || size < 46 * count || e[20..] != [0, 0] {
        return Err("Invalid classic ZIP directory".into());
    }
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(msg)?;
    if z.len() != count || z.has_overlapping_files().map_err(msg)? {
        return Err("Duplicate or overlapping ZIP members".into());
    }
    let mut out = Members::new();
    let mut names = std::collections::BTreeSet::new();
    let mut total = 0u64;
    for i in 0..count {
        job.check()?;
        let file = z.by_index(i).map_err(msg)?;
        let name = file.name().map_err(msg)?.into_owned();
        let path = name.trim_end_matches('/');
        if file.encrypted()
            || file.is_symlink()
            || file.enclosed_name().is_none()
            || name.len() > 512
            || path.split('/').any(|s| matches!(s, "." | ".." | ""))
            || name
                .chars()
                .any(|c| c.is_control() || c == ':' || c == '\\')
            || !names.insert(name.to_lowercase())
        {
            return Err("Unsafe path, link or duplicate brush member".into());
        }
        if file.is_dir() {
            if file.size() != 0 {
                return Err("Invalid directory member".into());
            }
            continue;
        }
        if !matches!(
            file.compression(),
            zip::CompressionMethod::Stored | zip::CompressionMethod::Deflated
        ) {
            return Err("Unsupported compression".into());
        }
        let leaf = path.rsplit('/').next().unwrap();
        // Empty DEFLATE streams have nonzero compressed lengths. Check the
        // decoded marker after path validation, allowing no payload.
        if leaf == ".empty" {
            if file.size() != 0
                || file.crc32() != 0
                || file.compressed_size() > 1024
                || file.take(1).read(&mut [0]).map_err(msg)? != 0
            {
                return Err("Invalid brush folder marker".into());
            }
            continue;
        }
        let preview = matches!(
            leaf,
            "Thumbnail.png" | "SignaturePicture.png" | "AuthorPicture.png"
        );
        let png = preview || matches!(leaf, "Shape.png" | "Grain.png");
        if !png && !matches!(leaf, "Brush.archive" | "brushset.plist") {
            return Err(format!("Unexpected brush member · {leaf}"));
        }
        let len = file.size();
        if len == 0
            || len > if png { 24 << 20 } else { 256 << 10 }
            || len > file.compressed_size().saturating_mul(1024)
            || total + len > 192 << 20
        {
            return Err("Brush archive exceeds expansion limits".into());
        }
        total += len;
        let mut raw = Vec::new();
        file.take(len + 1).read_to_end(&mut raw).map_err(msg)?;
        if raw.len() != len as usize
            || png && !raw.starts_with(b"\x89PNG\r\n\x1a\n")
            || leaf == "Brush.archive" && !raw.starts_with(b"bplist00")
            || leaf == "brushset.plist"
                && !raw.starts_with(b"bplist00")
                && !raw.starts_with(b"<?xml")
                && !raw.starts_with(b"<plist")
        {
            return Err(format!("Invalid {leaf}"));
        }
        // Keep backup textures as an explicit fallback, never as active records.
        if !preview && (png || !path.contains("Reset/")) {
            out.insert(name, raw);
        }
    }
    Ok(out)
}
fn brush_plist(data: &[u8]) -> ResultT<plist::Value> {
    use plist::stream::{Event as E, Reader};
    if !(data.starts_with(b"bplist00") || data.starts_with(b"<?xml") || data.starts_with(b"<plist"))
    {
        return Err("Expected XML or binary plist".into());
    }
    if data.starts_with(b"bplist00") {
        let end = data.len().checked_sub(32).ok_or("Missing plist trailer")?;
        let n = u64::from_be_bytes(data[end + 8..end + 16].try_into().unwrap());
        if !(1..=16384).contains(&n) {
            return Err("Invalid plist object count".into());
        }
    }
    let mut depth = 0usize;
    let mut budget = 0;
    let mut events = vec![];
    for event in Reader::new(std::io::Cursor::new(data)) {
        let ev = event.map_err(msg)?;
        match &ev {
            E::StartArray(n) | E::StartDictionary(n) => {
                if n.unwrap_or(0) > 16384 {
                    return Err("Oversized plist".into());
                }
                depth += 1;
            }
            E::EndCollection => depth = depth.checked_sub(1).ok_or("Unbalanced plist")?,
            E::String(s) => budget += s.len(),
            E::Data(s) => budget += s.len(),
            E::Real(v) if !v.is_finite() => return Err("Nonfinite brush value".into()),
            _ => (),
        }
        if depth > 36 || budget > 2 << 20 || events.len() > 32768 {
            return Err("Excessive plist complexity".into());
        }
        events.push(Ok(ev));
    }
    plist::Value::from_events(events.into_iter()).map_err(msg)
}
fn brush_mask(bytes: &[u8], invert: bool, budget: &mut u64) -> ResultT<(Arc<Pattern>, String)> {
    use image::imageops::{FilterType, resize};
    let (w, h) =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png)
            .into_dimensions()
            .map_err(msg)?;
    if w == 0 || h == 0 || w.max(h) > 4096 {
        return Err("Texture outside 1–4096 px".into());
    }
    *budget = budget
        .checked_sub(w as u64 * h as u64)
        .ok_or("Texture pixel budget reached")?;
    let src = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(msg)?
        .to_luma_alpha8();
    let mask = image::GrayImage::from_fn(w, h, |x, y| {
        let [l, a] = src.get_pixel(x, y).0;
        image::Luma([(((if invert { 255 - l } else { l }) as u32 * a as u32 + 127) / 255) as u8])
    });
    let factor = 1024. / w.max(h) as f32;
    let mask = if factor < 1. {
        resize(
            &mask,
            (w as f32 * factor).round().max(1.) as u32,
            (h as f32 * factor).round().max(1.) as u32,
            FilterType::Triangle,
        )
    } else {
        mask
    };
    let (u, v) = mask.dimensions();
    Ok((
        Arc::new(Pattern::new(u, v, mask.into_raw())?),
        if (u, v) == (w, h) {
            format!("{u}×{v}")
        } else {
            format!("{w}×{h} → {u}×{v}")
        },
    ))
}
fn map_brush(files: &Members, prefix: &str, set: &str, budget: &mut u64) -> ResultT<BatchBrush> {
    use plist::Value as V;
    use sha2::{Digest, Sha256};
    let get = |s: &str| files.get(&format!("{prefix}{s}"));
    let raw = get("Brush.archive").ok_or("Missing current brush record")?;
    let v = brush_plist(raw)?;
    let env = v.as_dictionary().ok_or("Not a keyed archive")?;
    if env.get("$archiver").and_then(V::as_string) != Some("NSKeyedArchiver")
        || env.get("$version").and_then(V::as_signed_integer) != Some(100000)
    {
        return Err("Unknown keyed archive version".into());
    }
    let objects = env
        .get("$objects")
        .and_then(V::as_array)
        .ok_or("Missing brush table")?;
    if objects.first().and_then(V::as_string) != Some("$null") {
        return Err("Invalid object table".into());
    }
    fn resolve<'a>(a: &'a [V], mut v: &'a V) -> ResultT<&'a V> {
        for _ in 0..32 {
            if let Some(uid) = v.as_uid() {
                v = a.get(uid.get() as usize).ok_or("Broken reference")?
            } else {
                return Ok(v);
            }
        }
        Err("Cyclic brush reference".into())
    }
    let root = resolve(
        objects,
        env.get("$top")
            .and_then(V::as_dictionary)
            .and_then(|d| d.get("root"))
            .ok_or("Missing brush root")?,
    )?
    .as_dictionary()
    .ok_or("Invalid brush root")?;
    if resolve(objects, root.get("$class").ok_or("Missing brush class")?)?
        .as_dictionary()
        .and_then(|d| d.get("$classname"))
        .and_then(V::as_string)
        != Some("SilicaBrush")
    {
        return Err("Unknown brush class".into());
    }
    for (_, v) in root {
        resolve(objects, v)?;
    }
    let label = resolve(objects, root.get("name").ok_or("Missing name")?)?
        .as_string()
        .filter(|v| !v.is_empty() && v.len() <= 256 && !v.chars().any(char::is_control))
        .ok_or("Invalid name")?
        .to_owned();
    let num = |k: &str, f: f32| -> ResultT<f32> {
        let Some(v) = root.get(k) else { return Ok(f) };
        let t = resolve(objects, v)?;
        let x = t
            .as_real()
            .or_else(|| t.as_signed_integer().map(|x| x as f64))
            .or_else(|| t.as_boolean().map(|b| if b { 1. } else { 0. }))
            .ok_or_else(|| format!("Invalid {k}"))? as f32;
        if !x.is_finite() {
            return Err(format!("Invalid {k}"));
        }
        Ok(x)
    };
    let unit = |k: &str, default: f32| num(k, default).map(|v| v.clamp(0., 1.));
    let reject = |reason: &str| {
        Ok(BatchBrush {
            label: label.clone(),
            brush: None,
            why: reason.into(),
        })
    };
    let version = num("version", -1.)?;
    if !matches!(version, 2. | 4.) || num("plotSpacingVersion", 1.)? != 1. {
        return reject("Unverified brush or spacing version");
    }
    if files
        .keys()
        .any(|k| k.starts_with(&format!("{prefix}Sub01/")))
    {
        return reject("Dual brush · secondary engine unavailable");
    }
    if num("dynamicsMix", 0.)? > 0. || num("paintDilution", 0.)? > 0. {
        return reject("Wet mixing cannot be reproduced");
    }
    let bundled = |field: &str| -> ResultT<bool> {
        let Some(value) = root.get(field) else {
            return Ok(false);
        };
        Ok(resolve(objects, value)?
            .as_string()
            .is_some_and(|s| !s.is_empty() && s != "$null"))
    };
    let reset_textures = get("Shape.png").is_none()
        && bundled("bundledShapePath")?
        && get("Reset/Shape.png").is_some();
    let Some(shape) = get(if reset_textures {
        "Reset/Shape.png"
    } else {
        "Shape.png"
    }) else {
        return reject("Bundled or missing tip · no embedded shape");
    };
    let (tip, dims) = brush_mask(shape, num("shapeInverted", 0.)? != 0., budget)?;
    let mut notes = format!("Shape {dims} · luminance × alpha");
    if reset_textures {
        notes.insert_str(0, "Approximation · the current tip is missing. Using the file’s backup tip with the current settings.\n");
    }
    if version == 4. {
        notes += " · version 4, shared settings only";
    }
    let mut hash = Sha256::new();
    hash.update(raw);
    hash.update(shape);
    let mut recipe = Recipe {
        tip: Some(tip),
        ..Default::default()
    };
    let backup_grain = reset_textures
        && get("Grain.png").is_none()
        && bundled("bundledGrainPath")?
        && get("Reset/Grain.png").is_some();
    if let Some(g) = get(if backup_grain {
        "Reset/Grain.png"
    } else {
        "Grain.png"
    }) {
        if backup_grain {
            notes += " · backup grain substituted";
        }
        hash.update(g);
        let (grain, dims) = brush_mask(
            g,
            num("textureInverted", num("grainInverted", 0.)?)? != 0.,
            budget,
        )?;
        notes += &format!(" · grain {dims}");
        recipe.grain = Some(grain);
        recipe.depth = unit("grainDepth", 1.)?;
        recipe.moving = num("textureMovement", 0.)? > 0.5;
        recipe.scale = (unit("textureScale", 0.25)? * 4.).max(0.25);
        recipe.contrast = num("textureContrast", 1.)?.clamp(0.1, 5.);
        recipe.grain_angle = num("textureRotation", 0.)?.to_degrees().clamp(-360., 360.);
        notes += &format!(
            " · depth {:.0}% · scale {:.2}× · {}",
            recipe.depth * 100.,
            recipe.scale,
            if recipe.moving { "moving" } else { "fixed" }
        );
    } else {
        notes += " · no embedded grain, using plain coverage";
    }
    let rot = num("shapeRotation", 0.)?;
    recipe.orient = rot.abs() > 0.5;
    recipe.angle = if rot < -0.5 { 180. } else { 0. };
    recipe.aspect = unit("shapeRoundness", 1.)?.max(0.05);
    // PW offsets each axis by up to two nominal radii even at low
    // pressure. Keep the sweep connected, as in the fixture previews.
    recipe.scatter = (num("plotJitter", 0.)? / 16.).clamp(0., 1.);
    recipe.square = true;
    recipe.jitter = (num("shapeScatter", 0.)?.abs() / std::f32::consts::PI).min(1.);
    recipe.size_pressure = unit("dynamicsPressureSize", 0.)?;
    recipe.alpha_pressure = unit("dynamicsPressureOpacity", 0.)?;
    recipe.tilt = num("dynamicsTiltSize", 0.)?.clamp(-1., 1.);
    recipe.smoothing = unit("stabilization", 0.)?;
    recipe.streamline = unit("plotStreamLine", 0.)?;
    recipe.start = unit("pencilTaperStartLength", 0.)?;
    recipe.end = unit("pencilTaperEndLength", 0.)?;
    recipe.edge = unit("wetEdgesAmount", 0.)?;
    recipe.flow = unit("dynamicsGlazedFlow", 1.)?.max(0.05);
    if recipe.flow <= 0.05 {
        recipe.flow = 1.;
        notes += " · inactive glaze flow replaced by full flow";
    }
    recipe.hue = unit("dynamicsJitterHue", 0.)?;
    recipe.saturation = unit("dynamicsJitterSaturation", 0.)?;
    recipe.brightness = unit("dynamicsJitterLightness", 0.)?;
    let radius = if dims == "1×1" {
        notes += " · single-pixel tip at minimum size";
        1.
    } else {
        (unit("maxSize", 0.2)? * 128.).clamp(1., 64.)
    };
    let spacing = (num("plotSpacing", 0.1)?.clamp(0.025, 2.) * radius * 2.).clamp(0.5, 128.);
    let opacity = unit("paintOpacity", 1.)?
        .min(unit("maxOpacity", 1.)?)
        .max(0.05);
    let key = format!("{:x}", hash.finalize());
    notes += &format!(
        "\nEstimated spacing {spacing:.2} px · radius {radius:.1} px · flow {:.0}% · pressure size {:.0}% · opacity {:.0}% · scatter {:.0}% · taper {:.0}/{:.0}%.",
        100. * recipe.flow,
        100. * recipe.size_pressure,
        100. * opacity,
        100. * recipe.scatter,
        100. * recipe.start,
        100. * recipe.end
    );
    let partial = reset_textures
        || version == 4.
        || dims.contains('→')
        || root.contains_key("bundledGrainPath")
        || root
            .keys()
            .any(|k| k.starts_with("dynamics") || k.starts_with("rendering"))
        || recipe.grain.is_some()
        || recipe.jitter != 0.;
    notes += "\nLinear pressure curve. Grain movement, rotation and dynamics use local approximations. Native glaze, curve data, stamp counts, texture filtering, size minima and wet simulation are omitted. Appearance unverified.";
    let mut encoder = flate2::read::ZlibEncoder::new(&raw[..], flate2::Compression::fast());
    let mut compressed = vec![];
    std::io::Read::read_to_end(&mut encoder, &mut compressed).map_err(msg)?;
    let b = BrushFile {
        schema: 1,
        id: format!("user-{}", &key[..40]),
        category: short_label(set, 38),
        name: short_label(&label, 38),
        radius,
        spacing,
        opacity,
        recipe: Arc::new(recipe),
        wiggle: false,
        motion: Default::default(),
        source: Some(Arc::new(BrushSource {
            key,
            set: set.into(),
            notes: notes.clone(),
            partial,
            reset_textures,
            variant: false,
            raw: compressed,
        })),
    };
    if !b.valid() {
        return Err("Invalid mapped brush".into());
    }
    Ok(BatchBrush {
        label,
        brush: Some(b),
        why: notes,
    })
}
fn read_brush_batch(paths: &[PathBuf], job: &TransferProgress) -> ResultT<Vec<BatchBrush>> {
    if paths.len() > 256 {
        return Err("Choose at most 256 files".into());
    }
    let mut result = vec![];
    let mut bytes = 256 << 20;
    let mut expansion = 512usize << 20;
    let mut pixels = 96_000_000u64;
    for (i, path) in paths.iter().enumerate() {
        job.step(i, paths.len())?;
        let input = bounded_read(path, bytes.min(96 << 20))?;
        bytes -= input.len();
        let files = archive(&input, job)?;
        expansion = expansion
            .checked_sub(files.values().map(Vec::len).sum())
            .ok_or("Batch expansion limit reached")?;
        let (category, order) = if ext(path) == "brushset" {
            let m = brush_plist(files.get("brushset.plist").ok_or("Missing manifest")?)?;
            let m = m.as_dictionary().ok_or("Invalid manifest")?;
            let set = m
                .get("name")
                .and_then(plist::Value::as_string)
                .filter(|s| {
                    !s.trim().is_empty() && s.len() < 256 && !s.chars().any(char::is_control)
                })
                .ok_or("Invalid set name")?
                .to_owned();
            let mut order = vec![];
            for member in m
                .get("brushes")
                .and_then(plist::Value::as_array)
                .ok_or("Invalid brush order")?
            {
                let name = member
                    .as_string()
                    .filter(|s| valid_id(s))
                    .ok_or("Invalid member ID")?;
                let prefix = format!("{name}/");
                if order.contains(&prefix) {
                    return Err("Duplicate manifest member".into());
                }
                order.push(prefix);
            }
            (set, order)
        } else if ext(path) == "brush" && !files.contains_key("brushset.plist") {
            ("Imported".into(), vec![String::new()])
        } else {
            return Err("Select .brush or .brushset files".into());
        };
        if order.is_empty() || result.len() + order.len() > 1024 {
            return Err("Expected 1–1024 brushes per batch".into());
        }
        for (j, prefix) in order.iter().enumerate() {
            job.step(i * order.len() + j, paths.len() * order.len())?;
            let item = map_brush(&files, prefix, &category, &mut pixels)?;
            result.push(item);
        }
    }
    job.check()?;
    Ok(result)
}
