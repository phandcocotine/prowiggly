// PSD v1. Keep file coordinates and straight channels separate from PWG's
// premultiplied linear tiles. Never deserialize application-specific payloads.
mod psd {
    use super::*;
    use prowiggly_engine::{Blend, FrameSample, TILE, WorkingSpace, profiles};
    use std::io::{Read, Write};
    type Bytes = Vec<u8>;
    #[derive(Clone, Copy)]
    struct Input<'a>(&'a [u8]);
    impl<'a> Input<'a> {
        fn take(&mut self, n: usize) -> ResultT<&'a [u8]> {
            let (a, b) = self.0.split_at_checked(n).ok_or("Truncated PSD block")?;
            self.0 = b;
            Ok(a)
        }
        fn u8(&mut self) -> ResultT<u8> {
            Ok(self.take(1)?[0])
        }
        fn u16(&mut self) -> ResultT<u16> {
            Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()))
        }
        fn u32(&mut self) -> ResultT<u32> {
            Ok(u32::from_be_bytes(self.take(4)?.try_into().unwrap()))
        }
        fn block(&mut self) -> ResultT<Input<'a>> {
            let n = self.u32()?;
            Ok(Input(self.take(n as usize)?))
        }
        fn rect(&mut self) -> ResultT<Bounds> {
            let y = self.u32()? as i32;
            let x = self.u32()? as i32;
            let b = self.u32()? as i32;
            let r = self.u32()? as i32;
            let w = r.saturating_sub(x);
            let h = b.saturating_sub(y);
            if !(0..=8192).contains(&w)
                || !(0..=8192).contains(&h)
                || w as u64 * h as u64 > 16777216
                || x.unsigned_abs() > 65536
                || y.unsigned_abs() > 65536
            {
                return Err("Layer bounds exceed PSD limits".into());
            }
            Ok(Bounds {
                x,
                y,
                w: w as usize,
                h: h as usize,
            })
        }
    }
    #[derive(Clone, Copy, Default)]
    struct Bounds {
        x: i32,
        y: i32,
        w: usize,
        h: usize,
    }
    impl Bounds {
        fn index(self, x: i32, y: i32) -> Option<usize> {
            let (x, y) = ((x - self.x) as usize, (y - self.y) as usize);
            (x < self.w && y < self.h).then(|| y * self.w + x)
        }
    }
    const BLENDS: [(&[u8; 4], Blend); 17] = {
        use Blend::*;
        [
            (b"norm", Normal),
            (b"mul ", Multiply),
            (b"scrn", Screen),
            (b"over", Overlay),
            (b"dark", Darken),
            (b"lite", Lighten),
            (b"sLit", SoftLight),
            (b"hLit", HardLight),
            (b"div ", ColorDodge),
            (b"idiv", ColorBurn),
            (b"lddg", Add),
            (b"diff", Difference),
            (b"smud", Exclusion),
            (b"hue ", Hue),
            (b"sat ", Saturation),
            (b"colr", Color),
            (b"lum ", Luminosity),
        ]
    };
    fn packbits(mut src: Input, n: usize, dst: &mut Bytes) -> ResultT<()> {
        let end = dst.len() + n;
        while !src.0.is_empty() {
            let a = src.u8()? as usize;
            if a == 128 {
                continue;
            }
            let count = if a < 128 { a + 1 } else { 257 - a };
            if dst.len() + count > end {
                return Err("PSD row overrun".into());
            }
            if a < 128 {
                dst.extend(src.take(count)?)
            } else {
                dst.resize(dst.len() + count, src.u8()?)
            }
        }
        if dst.len() != end {
            return Err("Short PSD row".into());
        }
        Ok(())
    }
    fn channel(
        mut r: Input,
        b: Bounds,
        depth: usize,
        count: usize,
        job: &TransferProgress,
    ) -> ResultT<Bytes> {
        let compression = r.u16()?;
        let rows = b.h * count;
        let row = b.w * depth / 8;
        let n = row * rows;
        if n == 0 {
            return Ok(vec![]);
        }
        if n > 128 << 20 {
            return Err("Channel exceeds decoded budget".into());
        }
        let mut out = Vec::with_capacity(n);
        match compression {
            0 => out.extend(r.take(n)?),
            1 => {
                let mut lens = Input(r.take(rows * 2)?);
                for j in 0..rows {
                    if j % 64 == 0 {
                        job.check()?
                    }
                    let len = lens.u16()?;
                    packbits(Input(r.take(len as usize)?), row, &mut out)?;
                }
            }
            2 | 3 => {
                flate2::read::ZlibDecoder::new(r.0)
                    .take(n as u64 + 1)
                    .read_to_end(&mut out)
                    .map_err(msg)?;
                if out.len() != n {
                    return Err("Bad ZIP channel size".into());
                }
                if compression == 3 {
                    for line in out.chunks_exact_mut(row) {
                        if depth == 8 {
                            for i in 1..row {
                                line[i] = line[i].wrapping_add(line[i - 1]);
                            }
                        } else {
                            let mut prev = 0u16;
                            for x in line.chunks_exact_mut(2) {
                                prev = prev.wrapping_add(u16::from_be_bytes([x[0], x[1]]));
                                x.copy_from_slice(&prev.to_be_bytes());
                            }
                        }
                    }
                }
            }
            _ => return Err("Unsupported PSD compression".into()),
        }
        if depth == 16 {
            for i in 0..out.len() / 2 {
                let x = u16::from_be_bytes([out[2 * i], out[2 * i + 1]]);
                out[i] = ((x as u32 + 128) / 257) as u8;
            }
            out.truncate(n / 2);
        }
        Ok(out)
    }
    #[derive(Default)]
    struct Record {
        name: String,
        b: Bounds,
        opacity: u8,
        clip: bool,
        hidden: bool,
        blend: Blend,
        mask: Option<(Bounds, u8, u8)>,
        group: u32,
        chan: Vec<(i16, usize)>,
        data: BTreeMap<i16, Bytes>,
    }
    fn record(r: &mut Input, warn: &mut Vec<String>) -> ResultT<Record> {
        let mut v = Record {
            b: r.rect()?,
            ..Default::default()
        };
        let count = r.u16()?;
        if count > 16 {
            return Err("Too many PSD channels".into());
        }
        for _ in 0..count {
            let id = r.u16()? as i16;
            let len = r.u32()? as usize;
            if v.chan.iter().any(|&(k, _)| k == id) {
                return Err("Duplicate channel".into());
            }
            v.chan.push((id, len));
        }
        if r.take(4)? != b"8BIM" {
            return Err("Invalid PSD layer signature".into());
        }
        let key = r.take(4)?;
        if let Some((_, blend)) = BLENDS.iter().find(|(b, _)| key == *b) {
            v.blend = *blend
        } else if key != b"pass" {
            warn.push(format!(
                "Unknown blend {} → Normal",
                String::from_utf8_lossy(key)
            ))
        }
        v.opacity = r.u8()?;
        v.clip = r.u8()? != 0;
        v.hidden = r.u8()? & 2 != 0;
        r.u8()?;
        let mut extra = r.block()?;
        let mut mask = extra.block()?;
        if !mask.0.is_empty() {
            let mut area = mask.rect()?;
            let bg = mask.u8()?;
            let flags = mask.u8()?;
            if flags & 1 != 0 {
                area.x += v.b.x;
                area.y += v.b.y;
            }
            if flags & 16 != 0 {
                warn.push("Mask density or feathering may differ".into());
            }
            v.mask = Some((area, bg, flags));
        }
        extra.block()?;
        let n = extra.u8()? as usize;
        v.name = String::from_utf8_lossy(extra.take(n)?).into_owned();
        extra.take((3 - n % 4) % 4)?;
        let mut keys = 0;
        v.name = v.name.chars().take(40).collect();
        while extra.0.len() >= 12 {
            keys += 1;
            if warn.len() > 512 || keys > 512 || extra.take(4)? != b"8BIM" {
                return Err("Invalid layer metadata".into());
            }
            let tag = extra.take(4)?;
            let mut value = extra.block()?;
            extra.take(value.0.len() % 2)?;
            match tag {
                b"luni" => {
                    let n = value.u32()? as usize;
                    if n > 8192 {
                        return Err("Oversized layer name".into());
                    }
                    v.name = String::from_utf16_lossy(
                        &value
                            .take(n * 2)?
                            .chunks_exact(2)
                            .map(|c| u16::from_be_bytes([c[0], c[1]]))
                            .collect::<Vec<_>>(),
                    )
                    .trim_end_matches('\0')
                    .chars()
                    .take(41)
                    .collect();
                }
                b"lsct" | b"lsdk" => v.group = value.u32()?,
                b"mixr" | b"selc" | b"phfl" | b"blwh" | b"clrL" | b"nvrt" | b"thrs" | b"post"
                | b"TySh" | b"tySh" | b"SoLd" | b"SoLE" | b"PlLd" | b"vmsk" | b"vsms" | b"lrFX"
                | b"lfx2" | b"levl" | b"curv" | b"brit" | b"vibA" | b"blnc" | b"hue2" | b"expA"
                | b"grdm" | b"SoCo" | b"GdFl" | b"PtFl" | b"CgEd" | b"clbl" | b"iOpa" => {
                    warn.push(format!(
                        "{} · {} uses cached pixels only",
                        v.name,
                        String::from_utf8_lossy(tag)
                    ))
                }
                _ => (),
            }
        }
        if v.name.chars().count() > 32 {
            warn.push("Long layer names shortened to 32 characters".into());
        }
        v.name = v
            .name
            .chars()
            .filter(|c| !c.is_control())
            .take(32)
            .collect();
        if v.name.trim().is_empty() {
            v.name = "Layer".into()
        }
        Ok(v)
    }
    pub(super) struct Opened {
        pub doc: Document,
        pub dpi: f32,
        pub warnings: Vec<String>,
    }
    pub(super) fn read(bytes: &[u8], merged: bool, job: &TransferProgress) -> ResultT<Opened> {
        use moxcms::{ColorProfile, DataColorSpace};
        if bytes.len() > 256 << 20 {
            return Err("PSD exceeds 256 MiB".into());
        }
        let mut r = Input(bytes);
        if r.take(4)? != b"8BPS" || r.u16()? != 1 {
            return Err("Select a PSD version 1 file. PSB is unsupported.".into());
        }
        r.take(6)?;
        let channels = r.u16()? as usize;
        let (h, w) = (r.u32()?, r.u32()?);
        let depth = r.u16()? as usize;
        let mode = r.u16()?;
        let colors = match mode {
            1 => 1,
            3 => 3,
            4 => 4,
            _ => return Err("Use RGB, grayscale or ICC-tagged CMYK PSD".into()),
        };
        if !(colors..=16).contains(&channels)
            || !matches!(depth, 8 | 16)
            || !(1..=4096).contains(&w)
            || !(1..=4096).contains(&h)
        {
            return Err("PSD needs 8/16 bits and at most 4096 px per side".into());
        }
        r.block()?;
        let mut resources = r.block()?;
        let mut dpi = 72.;
        let mut icc = None;
        let mut warnings = vec![];
        let mut count = 0;
        job.check()?;
        while !resources.0.is_empty() {
            count += 1;
            if count > 8192 || resources.take(4)? != b"8BIM" {
                return Err("Bad PSD resource".into());
            }
            let id = resources.u16()?;
            let n = resources.u8()? as usize;
            resources.take(n + 1 - n % 2)?;
            let mut data = resources.block()?;
            resources.take(data.0.len() % 2)?;
            if id == 1005 {
                dpi = (data.u32()? as f32 / 65536.).clamp(1., 65535.);
            }
            if id == 1039 {
                if data.0.len() > 8 << 20 {
                    return Err("ICC too large".into());
                }
                icc = Some(ColorProfile::new_from_slice(data.0).map_err(msg)?);
            }
        }
        let mut d = Document::new(w, h);
        d.layers.truncate(1);
        let mut convert = None;
        if let Some(profile) = icc {
            if colors == 3 && profile.color_space == DataColorSpace::Rgb {
                // Keep recognized definitions. Other embedded spaces convert via their actual TRCs.
                let rgb = profiles::SPACES
                    .into_iter()
                    .find(|s| profile.encode().ok() == s.icc().encode().ok());
                if let Some(space) = rgb {
                    d.working_space = space
                } else {
                    warnings.push("Embedded RGB converted to sRGB".into());
                }
                convert = Some(profile);
            } else if colors == 4 && profile.color_space == DataColorSpace::Cmyk {
                convert = Some(profile);
                warnings.push("CMYK converted to 8-bit sRGB".into());
            } else {
                return Err("Profile does not match a supported RGB or CMYK conversion. Convert to RGB before import.".into());
            }
        } else if colors == 4 {
            return Err("CMYK needs an embedded output profile".into());
        } else {
            warnings.push("Untagged channels interpreted as sRGB".into());
        }
        if depth == 16 {
            warnings.push("16-bit channels reduced to 8 bits before conversion".into());
        }
        if colors == 1 {
            warnings.push("Grayscale replicated into RGB".into());
        }
        let mut lm = r.block()?;
        let mut records = vec![];
        let mut negative = false;
        if merged {
            // A damaged layer directory must not prevent use of an intact composite.
            negative = lm.0.get(4).is_some_and(|v| v & 128 != 0);
        } else if !lm.0.is_empty() {
            let mut info = lm.block()?;
            if (info.0.is_empty() || info.0 == [0, 0]) && depth == 16 {
                if !lm.0.is_empty() {
                    lm.block()?;
                }
                while lm.0.len() >= 12 {
                    lm.take(4)?;
                    let tag = lm.take(4)?;
                    let block = lm.block()?;
                    if tag == b"Lr16" {
                        info = block;
                        break;
                    }
                    lm.take((4 - block.0.len() % 4) % 4)?;
                }
            }
            if !info.0.is_empty() {
                let n = info.u16()? as i16;
                negative = n < 0;
                let n = n.unsigned_abs() as usize;
                if n > 192 {
                    return Err("Too many layer records".into());
                }
                for _ in 0..n {
                    records.push(record(&mut info, &mut warnings)?);
                }
                let mut budget = 192usize << 20;
                for (index, l) in records.iter_mut().enumerate() {
                    job.step(index, 2 * n)?;
                    for &(id, len) in &l.chan {
                        let bytes = info.take(len)?;
                        if l.group != 0 || id >= colors as i16 || id < -2 {
                            continue;
                        }
                        let bounds = if id == -2 {
                            l.mask.ok_or("Missing mask bounds")?.0
                        } else {
                            l.b
                        };
                        budget = budget
                            .checked_sub(bounds.w * bounds.h * depth / 8)
                            .ok_or("PSD exceeds 192 MiB channel budget")?;
                        l.data
                            .insert(id, channel(Input(bytes), bounds, depth, 1, job)?);
                    }
                }
            }
        }
        let composite = records.is_empty();
        if composite {
            if channels > colors && !negative {
                warnings.push("Extra channels ignored without a merged transparency flag".into());
            }

            if !merged && depth == 16 && !lm.0.is_empty() {
                return Err("No usable 16-bit layer records. Try the merged image.".into());
            }
            let b = Bounds {
                w: w as usize,
                h: h as usize,
                ..Default::default()
            };
            let data = channel(r, b, depth, channels, job)?;
            let mut rec = Record {
                name: "Composite".into(),
                opacity: 255,
                b,
                ..Default::default()
            };
            for (j, plane) in data
                .chunks_exact(b.w * b.h)
                .take(colors + usize::from(negative))
                .enumerate()
            {
                rec.data
                    .insert(if j == colors { -1 } else { j as i16 }, plane.to_vec());
            }
            records.push(rec);
            warnings.push("Merged image only · layers are flattened".into());
        }
        let layer_count = records.iter().filter(|l| l.group == 0).count();
        if layer_count * w as usize * h as usize > 128 << 20 {
            return Err("Layer stack exceeds processing budget. Try the merged image.".into());
        }
        let n = records.len();
        let mut stack = vec![];
        let mut group = String::new();
        let mut hidden = false;
        let mut opacity = 1f32;
        let mut groups = vec![];
        let mut tile_count = 0;
        for (i, mut l) in records.into_iter().rev().enumerate() {
            job.step(i + n, 2 * n)?;
            if matches!(l.group, 1 | 2) {
                if !groups.is_empty()
                    || l.opacity != 255
                    || l.blend != Blend::Normal
                    || l.mask.is_some()
                {
                    warnings.push("Group simplified · opacity applied per child, isolation and group masks unavailable".into());
                }
                groups.push((group, hidden, opacity));
                opacity *= l.opacity as f32 / 255.;
                group = l.name.chars().take(20).collect();
                hidden |= l.hidden;
                continue;
            }
            if l.group == 3 {
                (group, hidden, opacity) = groups.pop().ok_or("Unbalanced group")?;
                continue;
            }
            if stack.len() >= 64 {
                return Err("Over 64 layers. Use the merged image.".into());
            }
            job.check()?;
            let mut surface = Surface::blank(w, h);
            let b = l.b;
            let len = b.w * b.h;
            if len > 0 {
                if (0..colors).any(|k| !l.data.contains_key(&(k as i16))) {
                    return Err(format!(
                        "{} has no usable raster. Try the merged image.",
                        l.name
                    ));
                }
                let mut pixels = vec![255; len * 4];
                for (k, c) in pixels.chunks_exact_mut(4).enumerate() {
                    for j in 0..colors {
                        let x = l.data[&(j as i16)][k];
                        c[j] = if colors == 4 { 255 - x } else { x }
                    }
                    if colors == 1 {
                        c[1] = c[0];
                        c[2] = c[0];
                    }
                }
                if let Some(p) = &convert {
                    pixels = profiles::transform(&pixels, p, &d.working_space.storage(), 0)?;
                }
                if b.x < 0 || b.y < 0 || b.x + b.w as i32 > w as i32 || b.y + b.h as i32 > h as i32
                {
                    warnings.push(format!("{} cropped to canvas", l.name));
                }
                for y in b.y.max(0)..(b.y + b.h as i32).min(h as i32) {
                    for x in b.x.max(0)..(b.x + b.w as i32).min(w as i32) {
                        let k = b.index(x, y).unwrap();
                        let a = l.data.get(&-1).map_or(255, |m| m[k]);
                        let mut c = [pixels[4 * k], pixels[4 * k + 1], pixels[4 * k + 2]];
                        if composite && negative && a > 0 {
                            for q in &mut c {
                                *q = ((*q as f32 - (255 - a) as f32) * 255. / a as f32)
                                    .round()
                                    .clamp(0., 255.) as u8;
                            }
                        }
                        surface.px[(y as u32 * w + x as u32) as usize] =
                            art::color(c, a as f32 / 255.);
                    }
                }
            } else if !l.hidden {
                warnings.push(format!("{} has empty raster bounds", l.name))
            }
            let tiles = surface.pack();
            let mut mask = prowiggly_engine::TileMap::default();
            let mut masked = false;
            if let Some((rect, bg, flags)) = l.mask {
                let plane = l.data.remove(&-2).ok_or("Missing mask pixels")?;
                for (j, c) in surface.px.iter_mut().enumerate() {
                    let value = rect
                        .index((j % w as usize) as i32, (j / w as usize) as i32)
                        .map_or(bg, |k| plane[k]);
                    let a = if flags & 4 != 0 { value } else { 255 - value };
                    *c = [a; 4];
                }
                if flags & 2 == 0 {
                    mask = surface.pack();
                    masked = true;
                } else {
                    warnings.push(format!("{} · disabled mask omitted", l.name));
                }
            }
            tile_count += tiles.len() + mask.len();
            if tile_count > 512 {
                return Err("PSD exceeds 512 tile budget".into());
            }
            stack.push((
                l.name,
                !hidden && !l.hidden,
                (l.opacity as f32 * opacity).round() as u8,
                l.blend,
                l.clip,
                group.clone(),
                tiles,
                mask,
                masked,
            ));
        }
        if !groups.is_empty() || stack.is_empty() {
            return Err("Unbalanced or empty PSD groups".into());
        }
        for (i, (name, visible, opacity, blend, clip, group, tiles, mask, masked)) in
            stack.into_iter().rev().enumerate()
        {
            let id = if i == 0 {
                1
            } else {
                d.add_layer(LayerKind::Raster)?
            };
            let l = d.tool_layer(id)?;
            l.name = name;
            l.visible = visible;
            l.tiles = tiles;
            l.mask = mask;
            l.style.masked = masked;
            l.style.opacity = opacity as f32 / 255.;
            l.style.blend = blend;
            l.style.group = group;
            l.style.clip = i > 0 && clip;
        }
        let mut clean = Document::new(w, h);
        clean.install(d)?;
        warnings.sort();
        warnings.dedup();
        Ok(Opened {
            doc: clean.snapshot(),
            dpi,
            warnings,
        })
    }
    fn u16b(v: &mut Bytes, n: usize) {
        v.extend((n as u16).to_be_bytes())
    }
    fn u32b(v: &mut Bytes, n: usize) {
        v.extend((n as u32).to_be_bytes())
    }
    fn block(v: &mut Bytes, data: &[u8]) {
        u32b(v, data.len());
        v.extend(data)
    }
    fn rect(v: &mut Bytes, b: Bounds) {
        for n in [b.y, b.x, b.y + b.h as i32, b.x + b.w as i32] {
            v.extend(n.to_be_bytes());
        }
    }
    fn tag(v: &mut Bytes, k: &[u8; 4], data: &[u8]) {
        v.extend(b"8BIM");
        v.extend(k);
        block(v, data);
        if data.len() % 2 != 0 {
            v.push(0)
        }
    }
    fn resource(v: &mut Bytes, id: usize, data: &[u8]) {
        v.extend(b"8BIM");
        u16b(v, id);
        u16b(v, 0);
        block(v, data);
        if data.len() % 2 != 0 {
            v.push(0)
        }
    }
    fn emit(
        v: &mut Bytes,
        pixels: &mut Bytes,
        name: &str,
        group: usize,
        layer: Option<&prowiggly_engine::Layer>,
        size: Bounds,
        rgba: &[u8],
    ) {
        let mut b = Bounds::default();
        if !rgba.is_empty() {
            let (mut x, mut y, mut max_x, mut max_y) = (size.w, size.h, 0, 0);
            for (i, p) in rgba.chunks_exact(4).enumerate() {
                if p[3] != 0 {
                    x = x.min(i % size.w);
                    y = y.min(i / size.w);
                    max_x = max_x.max(i % size.w + 1);
                    max_y = max_y.max(i / size.w + 1);
                }
            }
            b = if max_x > 0 {
                Bounds {
                    x: x as i32,
                    y: y as i32,
                    w: max_x - x,
                    h: max_y - y,
                }
            } else {
                Bounds {
                    w: 1,
                    h: 1,
                    ..Default::default()
                }
            };
        }
        rect(v, b);
        let style = layer.map(|l| l.style.clone()).unwrap_or_default();
        let masked = layer.is_some_and(|l| l.style.masked || !l.mask.is_empty());
        u16b(v, 4 + masked as usize);
        for j in [3, 0, 1, 2] {
            u16b(v, if j == 3 { 65535 } else { j });
            u32b(v, 2 + b.w * b.h);
            u16b(pixels, 0);
            for y in b.y as usize..b.y as usize + b.h {
                let k = (y * size.w + b.x as usize) * 4;
                pixels.extend(rgba[k..k + 4 * b.w].chunks_exact(4).map(|p| p[j]));
            }
        }
        let mut extra = vec![];
        if masked {
            u16b(v, 65534);
            u32b(v, 2 + size.w * size.h);
            u16b(pixels, 0);
            let l = layer.unwrap();
            for y in 0..size.h as u32 {
                for x in 0..size.w as u32 {
                    pixels.push(l.mask.get(&(x / TILE, y / TILE)).map_or(255, |p| {
                        255 - p[((y % TILE * TILE + x % TILE) * 4 + 3) as usize]
                    }));
                }
            }
            u32b(&mut extra, 20);
            rect(&mut extra, size);
            extra.extend([255, if style.masked { 0 } else { 2 }, 0, 0]);
        } else {
            u32b(&mut extra, 0)
        }
        v.extend(b"8BIM");
        let code = BLENDS
            .iter()
            .find(|(_, m)| style.blend == *m)
            .map(|(k, _)| *k)
            .unwrap_or(b"norm");
        v.extend(code);
        v.extend([
            (style.opacity * 255.).round() as u8,
            style.clip as u8,
            if layer.is_some_and(|l| !l.visible) {
                10
            } else {
                8
            },
            0,
        ]);
        u32b(&mut extra, 0);
        let ascii = name
            .chars()
            .take(255)
            .map(|c| if c.is_ascii() { c as u8 } else { b'?' })
            .collect::<Vec<_>>();
        extra.push(ascii.len() as u8);
        extra.extend(ascii);
        while extra.len() % 4 != 0 {
            extra.push(0)
        }
        let mut utf = vec![];
        u32b(&mut utf, name.encode_utf16().count());
        for c in name.encode_utf16() {
            utf.extend(c.to_be_bytes())
        }
        tag(&mut extra, b"luni", &utf);
        if group != 0 {
            let mut desc = vec![];
            u32b(&mut desc, group);
            desc.extend(b"8BIMpass");
            tag(&mut extra, b"lsct", &desc);
        }
        block(v, &extra);
    }
    pub(super) fn encode(
        d: &Document,
        dpi: f32,
        sample: FrameSample,
        job: &TransferProgress,
    ) -> ResultT<Bytes> {
        if sample.authored >= d.authored_count() || sample.motion >= d.frames {
            return Err("Check frame and pose".into());
        }
        let b = Bounds {
            w: d.width as usize,
            h: d.height as usize,
            ..Default::default()
        };
        if b.w * b.h * d.layers.len() > 128 << 20 {
            return Err("Reduce PSD dimensions or layer count".into());
        }
        job.check()?;
        let mut header = b"8BPS\0\x01".to_vec();
        header.extend([0u8; 6]);
        u16b(&mut header, 4);
        u32b(&mut header, b.h);
        u32b(&mut header, b.w);
        u16b(&mut header, 8);
        u16b(&mut header, 3);
        u32b(&mut header, 0);
        let profile = d.working_space.icc();
        let mut res = vec![];
        let mut resolution = vec![];
        for _ in 0..2 {
            u32b(
                &mut resolution,
                (dpi.clamp(1., 65535.) * 65536.).round() as usize,
            );
            u16b(&mut resolution, 1);
            u16b(&mut resolution, 1);
        }
        resource(&mut res, 1005, &resolution);
        resource(&mut res, 1039, &profile.encode().map_err(msg)?);
        block(&mut header, &res);
        let mut records = vec![0, 0];
        let mut pixels = vec![];
        let mut group = "";
        let mut n = 0;
        let output = |p: Bytes| {
            if d.working_space == WorkingSpace::AdobeRgb {
                profiles::transform(&p, &d.working_space.storage(), &profile, 0)
            } else {
                Ok(p)
            }
        };
        for (i, l) in d.authored_layers(sample.authored).enumerate() {
            job.step(i, d.layers.len() + 1)?;
            if group != l.style.group {
                if !group.is_empty() {
                    emit(&mut records, &mut pixels, group, 1, None, b, &[]);
                    n += 1;
                }
                group = &l.style.group;
                if !group.is_empty() {
                    emit(&mut records, &mut pixels, "</Layer group>", 3, None, b, &[]);
                    n += 1;
                }
            }
            let mut solo = d.snapshot();
            solo.isolate_for_svg(sample.authored, l.id);
            solo.layers[0].visible = true;
            solo.layers[0].style = Default::default();
            solo.layers[0].mask.clear();
            let rgba = output(solo.render_sample(
                FrameSample {
                    authored: 0,
                    ..sample
                },
                None,
            ))?;
            job.check()?;
            let mut exported = l.clone();
            if d.layers.iter().any(|l| l.style.solo) {
                exported.visible &= l.style.solo;
            }
            emit(
                &mut records,
                &mut pixels,
                &l.name,
                0,
                Some(&exported),
                b,
                &rgba,
            );
            n += 1;
            if pixels.len() > 160 << 20 {
                return Err("Layer channels exceed 160 MiB · reduce canvas or layer count".into());
            }
        }
        if !group.is_empty() {
            emit(&mut records, &mut pixels, group, 1, None, b, &[]);
            n += 1;
        }
        records[..2].copy_from_slice(&(-(n as i16)).to_be_bytes());
        let len = records.len() + pixels.len();
        let len = len + len % 2;
        u32b(&mut header, len + 8);
        u32b(&mut header, len);
        header.extend(records);
        header.append(&mut pixels);
        drop(pixels);
        if header.len() % 2 != 0 {
            header.push(0)
        }
        u32b(&mut header, 0);
        job.step(d.layers.len(), d.layers.len() + 1)?;
        let merged = output(d.render_sample(sample, None))?;
        u16b(&mut header, 0);
        for j in 0..4 {
            job.check()?;
            header.extend(merged.chunks_exact(4).map(|p| {
                if j == 3 {
                    p[3]
                } else {
                    255 - (((255 - p[j]) as u32 * p[3] as u32 + 127) / 255) as u8
                }
            }));
        }
        Ok(header)
    }
    pub(super) fn publish(
        path: &Path,
        d: &Document,
        dpi: f32,
        sample: FrameSample,
        job: &TransferProgress,
    ) -> ResultT<()> {
        if path.exists() {
            return Err("Choose an unused PSD filename".into());
        }
        let data = encode(d, dpi, sample, job)?;
        let tmp = path.with_extension(format!("{}.partial", fresh_id()));
        let mut f = fs::File::create_new(&tmp).map_err(msg)?;
        let result = (|| {
            for part in data.chunks(1 << 20) {
                job.check()?;
                f.write_all(part).map_err(msg)?
            }
            f.sync_all().map_err(msg)?;
            drop(f);
            job.check()?;
            fs::hard_link(&tmp, path)
                .map_err(|e| format!("Choose a new filename on a local NTFS volume · {e}"))?;
            Ok(())
        })();
        let _ = fs::remove_file(tmp);
        result
    }
}
