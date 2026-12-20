//! Windows H.264 export. Run on the export worker, with no external executable.
use super::{Options, Path, Plan, Result};
use std::os::windows::ffi::OsStrExt;
use windows::{
    Win32::{
        Media::MediaFoundation::*,
        System::{Com::*, LibraryLoader::*},
    },
    core::{PCWSTR, w},
};

struct Session;
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}
fn failure(e: windows::core::Error) -> String {
    format!(
        "Windows H.264 export failed ({e}). Check Media Feature Pack or try smaller even dimensions."
    )
}
fn start() -> Result<Session> {
    // Check the delayed imports before calling Media Foundation on Windows N.
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !AVAILABLE.get_or_init(|| unsafe {
        LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).is_ok()
            && LoadLibraryExW(w!("mfreadwrite.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).is_ok()
    }) {
        return Err("Install the Windows Media Feature Pack to export MP4.".into());
    }
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(failure)?;
        if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
            CoUninitialize();
            return Err(failure(e));
        }
    }
    Ok(Session)
}

fn media_type(p: Plan, bitrate: Option<u32>) -> windows::core::Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        if let Some(b) = bitrate {
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            t.SetUINT32(&MF_MT_AVG_BITRATE, b)?;
        } else {
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            t.SetUINT32(&MF_MT_DEFAULT_STRIDE, p.w)?;
        }
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, ((p.w as u64) << 32) | p.h as u64)?;
        t.SetUINT64(&MF_MT_FRAME_RATE, ((p.fps as u64) << 32) | 1)?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1 << 32) | 1)?;
        t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_sRGB.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        Ok(t)
    }
}

// Convert opaque sRGB into limited-range BT.709 with 2x2 averaged chroma.
fn nv12(rgba: &[u8], w: usize, h: usize, dst: &mut [u8]) {
    let (luma, uv) = dst.split_at_mut(w * h);
    for y in (0..h).step_by(2) {
        for x in (0..w).step_by(2) {
            let mut u = 0;
            let mut v = 0;
            let start = y * w + x;
            for i in [start, start + 1, start + w, start + w + 1] {
                let [r, g, b] = [0, 1, 2].map(|j| rgba[i * 4 + j] as i32);
                luma[i] = (16 + ((47 * r + 157 * g + 16 * b + 128) >> 8)) as u8;
                u += -26 * r - 87 * g + 113 * b;
                v += 112 * r - 102 * g - 10 * b;
            }
            let j = (y / 2) * w + x;
            uv[j] = (128 + ((u + 512) >> 10)).clamp(16, 240) as u8;
            uv[j + 1] = (128 + ((v + 512) >> 10)).clamp(16, 240) as u8;
        }
    }
}
pub(super) fn mp4(
    path: &Path,
    o: &Options,
    p: Plan,
    frame: impl Fn(u32) -> Result<Vec<u8>>,
) -> Result<()> {
    let _session = start()?;
    let name: Vec<u16> = std::path::absolute(path)
        .map_err(super::err)?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let rate = (p.w as f64 * p.h as f64 * p.fps as f64 * (0.045 + 0.003 * o.quality as f64))
        .clamp(400000., 60000000.) as u32;
    let output = media_type(p, Some(rate)).map_err(failure)?;
    let input = media_type(p, None).map_err(failure)?;
    let mut bytes = vec![0; (p.w * p.h * 3 / 2) as usize];
    let ticks = |i: u32| i as i64 * 10_000_000 / p.fps as i64;
    unsafe {
        let writer =
            MFCreateSinkWriterFromURL(PCWSTR(name.as_ptr()), None, None).map_err(failure)?;
        let stream = writer.AddStream(&output).map_err(failure)?;
        writer
            .SetInputMediaType(stream, &input, None)
            .map_err(failure)?;
        writer.BeginWriting().map_err(failure)?;
        for i in 0..p.frames {
            nv12(&frame(i)?, p.w as usize, p.h as usize, &mut bytes);
            let buffer = MFCreateMemoryBuffer(bytes.len() as u32).map_err(failure)?;
            let mut ptr = std::ptr::null_mut();
            buffer.Lock(&mut ptr, None, None).map_err(failure)?;
            // The lock is held only for a non-panicking copy of the exact allocation.
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
            buffer.Unlock().map_err(failure)?;
            buffer
                .SetCurrentLength(bytes.len() as u32)
                .map_err(failure)?;
            let sample = MFCreateSample().map_err(failure)?;
            sample.AddBuffer(&buffer).map_err(failure)?;
            sample.SetSampleTime(ticks(i)).map_err(failure)?;
            sample
                .SetSampleDuration(ticks(i + 1) - ticks(i))
                .map_err(failure)?;
            writer.WriteSample(stream, &sample).map_err(failure)?;
        }
        writer.Finalize().map_err(failure)
    }
}
