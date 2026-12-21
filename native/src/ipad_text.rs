use prowiggly_engine::tools::*;
unsafe extern "C" {
    fn pw_fonts() -> *const std::ffi::c_char;
    fn pw_text(
        font: *const u8,
        body: *const u8,
        size: f32,
        flags: u32,
        angle: f32,
        x: f32,
        y: f32,
        w: u32,
        h: u32,
        alpha: *mut u8,
        metrics: *mut f32,
        tracking: f32,
        leading: f32,
        align: u32,
    );
}
pub fn fonts() -> Vec<String> {
    unsafe { std::ffi::CStr::from_ptr(pw_fonts()) }
        .to_string_lossy()
        .lines()
        .map(str::to_owned)
        .collect()
}
fn draw(t: &TypeLayer, w: u32, h: u32, alpha: *mut u8) -> Pt {
    let mut metrics = [0.; 2];
    let family = std::ffi::CString::new(t.family.replace(char::from(0), "")).unwrap();
    let body = std::ffi::CString::new(t.body.replace(char::from(0), "")).unwrap();
    unsafe {
        pw_text(
            family.as_ptr().cast(),
            body.as_ptr().cast(),
            t.size * t.scale,
            t.bold as u32 + 2 * t.italic as u32,
            t.angle.to_radians(),
            t.pos[0],
            t.pos[1],
            w,
            h,
            alpha,
            metrics.as_mut_ptr(),
            t.tracking * t.scale,
            t.leading,
            t.align as u32,
        )
    }
    metrics
}
pub fn extent(t: &TypeLayer) -> Pt {
    draw(t, 0, 0, std::ptr::null_mut())
}
pub fn render(t: &TypeLayer, w: u32, h: u32) -> ResultT<Surface> {
    if !t.valid() || t.body.trim().is_empty() {
        return Err("Enter text and check its size".into());
    }
    let mut mask = vec![0; (w * h) as usize];
    draw(t, w, h, mask.as_mut_ptr());
    let mut out = Surface::blank(w, h);
    for (px, a) in out.px.iter_mut().zip(mask) {
        *px = color(t.color, a as f32 / 255.);
    }
    Ok(out)
}
