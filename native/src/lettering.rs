//! System font enumeration and grayscale glyph rasterization. Saved pixels remain
//! the authority when a font is unavailable. No font file is copied into a document.
use prowiggly_engine::tools::*;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::*;
pub fn fonts() -> Vec<String> {
    unsafe extern "system" fn collect(
        font: *const LOGFONTW,
        _: *const TEXTMETRICW,
        _: u32,
        user: isize,
    ) -> i32 {
        unsafe {
            let chars = &(*font).lfFaceName;
            let name = String::from_utf16_lossy(
                &chars[..chars.iter().position(|&v| v == 0).unwrap_or(chars.len())],
            );
            if !name.starts_with('@') {
                (*(user as *mut Vec<String>)).push(name)
            }
        }
        1
    }
    let mut names = Vec::<String>::new();
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        if !dc.is_null() {
            let mut f = LOGFONTW::default();
            f.lfCharSet = DEFAULT_CHARSET;
            EnumFontFamiliesExW(
                dc,
                &f,
                Some(collect),
                (&mut names as *mut Vec<String>) as isize,
                0,
            );
            DeleteDC(dc);
        }
    }
    names.sort();
    names.dedup();
    names
}
pub fn extent(t: &TypeLayer) -> Pt {
    let mut font = LOGFONTW::default();
    font.lfHeight = -(t.size * t.scale * 2.).round().max(1.) as i32;
    font.lfWeight = if t.bold { 700 } else { 400 };
    font.lfItalic = t.italic as u8;
    font.lfCharSet = DEFAULT_CHARSET;
    for (a, b) in font
        .lfFaceName
        .iter_mut()
        .take(31)
        .zip(t.family.encode_utf16())
    {
        *a = b
    }
    let em = t.size * t.scale;
    let mut extent = [em.max(8.), em * 1.3];
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return extent;
        }
        let f = CreateFontIndirectW(&font);
        if !f.is_null() {
            SelectObject(dc, f);
            SetTextCharacterExtra(dc, (t.tracking * t.scale * 2.).round() as i32);
            for (i, line) in t.body.lines().enumerate() {
                let s: Vec<u16> = line.encode_utf16().collect();
                let mut sz = windows_sys::Win32::Foundation::SIZE::default();
                GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32, &mut sz);
                extent[0] = extent[0].max(sz.cx as f32 / 2.);
                extent[1] = extent[1].max(sz.cy as f32 / 2. + i as f32 * em * t.leading);
            }
        }
        DeleteDC(dc);
        if !f.is_null() {
            DeleteObject(f);
        }
    }
    extent
}
pub fn render(t: &TypeLayer, w: u32, h: u32) -> ResultT<Surface> {
    if !t.valid() || t.body.trim().is_empty() {
        return Err("Enter some text and check its size".into());
    }
    let mut out = Surface::blank(w, h);
    let aa = if w.max(h) <= 1600 { 2. } else { 1. };
    let mut font = LOGFONTW::default();
    font.lfHeight = -(t.size * t.scale * aa).round().max(1.) as i32;
    font.lfWeight = if t.bold { 700 } else { 400 };
    font.lfItalic = t.italic as u8;
    font.lfCharSet = DEFAULT_CHARSET;
    font.lfQuality = ANTIALIASED_QUALITY;
    for (a, b) in font
        .lfFaceName
        .iter_mut()
        .take(31)
        .zip(t.family.encode_utf16())
    {
        *a = b
    }
    // Draw into a top-down temporary bitmap with room for rotation around the anchor.
    let side = ((w as f32).hypot(h as f32) * aa + 256.).ceil().min(6144.) as i32;
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = side;
    info.bmiHeader.biHeight = -side;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return Err("Font drawing unavailable".into());
        }
        let f = CreateFontIndirectW(&font);
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let result = (|| -> ResultT<()> {
            if f.is_null() || bmp.is_null() || bits.is_null() {
                return Err("Text preview could not be allocated".into());
            }
            SelectObject(dc, f);
            SelectObject(dc, bmp);
            let mut face = [0u16; 64];
            let n = GetTextFaceW(dc, 64, face.as_mut_ptr());
            if n < 1
                || String::from_utf16_lossy(&face[..n as usize]).trim_end_matches('\0') != t.family
            {
                return Err(
                    "Missing font. Choose a replacement to edit. Saved pixels are preserved."
                        .into(),
                );
            }
            std::ptr::write_bytes(bits as *mut u8, 0, (side * side * 4) as usize);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0xffffff);
            SetTextCharacterExtra(dc, (t.tracking * t.scale * aa).round() as i32);
            let lines: Vec<Vec<u16>> = t.body.lines().map(|s| s.encode_utf16().collect()).collect();
            let widths: Vec<_> = lines
                .iter()
                .map(|s| {
                    let mut size = windows_sys::Win32::Foundation::SIZE::default();
                    GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32, &mut size);
                    size.cx
                })
                .collect();
            let extent = *widths.iter().max().unwrap_or(&0);
            for (i, s) in lines.iter().enumerate() {
                if s.is_empty() {
                    continue;
                }
                let x = 16 + (extent - widths[i]) * t.align as i32 / 2;
                if TextOutW(
                    dc,
                    x,
                    16 + (i as f32 * t.size * t.scale * aa * t.leading) as i32,
                    s.as_ptr(),
                    s.len() as i32,
                ) == 0
                {
                    return Err("Windows could not draw this text".into());
                }
            }
            GdiFlush();
            let data = std::slice::from_raw_parts(bits as *const u8, (side * side * 4) as usize);
            let (s, c) = t.angle.to_radians().sin_cos();
            for y in 0..h {
                for x in 0..w {
                    let (u, v) = (x as f32 - t.pos[0], y as f32 - t.pos[1]);
                    let (a, b) = (16. + (u * c + v * s) * aa, 16. + (v * c - u * s) * aa);
                    if a >= 0. && b >= 0. && a < (side - 1) as f32 && b < (side - 1) as f32 {
                        let pixel = |dx, dy| {
                            data[(((b as i32 + dy) * side + a as i32 + dx) * 4) as usize] as f32
                        };
                        let (fx, fy) = if aa == 2. {
                            (0.5, 0.5)
                        } else {
                            (a.fract(), b.fract())
                        };
                        let coverage = (pixel(0, 0) * (1. - fx) + pixel(1, 0) * fx) * (1. - fy)
                            + (pixel(0, 1) * (1. - fx) + pixel(1, 1) * fx) * fy;
                        if coverage > 0. {
                            out.px[(y * w + x) as usize] = color(t.color, coverage / 255.)
                        }
                    }
                }
            }
            Ok(())
        })();
        DeleteDC(dc);
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        if !f.is_null() {
            DeleteObject(f);
        }
        result?;
    }
    Ok(out)
}
