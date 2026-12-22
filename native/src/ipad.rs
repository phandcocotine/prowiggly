//! The UIKit picker is asynchronous. Resume exactly one command on the next UI pass.
use crate::desktop::Picker;
use std::{
    cell::RefCell,
    ffi::{CStr, CString, c_char},
    path::{Path, PathBuf},
};
unsafe extern "C" {
    fn pw_add_to_photos(path: *const c_char) -> i32;
    fn pw_pick(multiple: bool);
    fn pw_name(name: *const c_char);
    fn pw_sample(id: u64, values: *mut f32) -> bool;
    fn pw_suspended() -> bool;
}
pub fn root() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").expect("iPad application sandbox"))
}
pub fn documents() -> PathBuf {
    root().join("Documents")
}
pub fn destination(name: &str, extension: &str) -> PathBuf {
    let leaf = Path::new(name)
        .file_stem()
        .and_then(|n| n.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Artwork")
        .replace([':', '/', '\\'], "-");
    let root = documents();
    let mut file = root.join(format!("{leaf}.{extension}"));
    let mut n = 1;
    while file.exists() {
        n += 1;
        file = root.join(format!("{leaf} {n}.{extension}"))
    }
    file
}
// Called by the export worker. Only remove a file our encoder successfully created.
pub fn photos(
    ext: &str,
    encode: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<String, String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("ProWiggly-{stamp}.{ext}"));
    let name = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
    encode(&path)?;
    let result = unsafe { pw_add_to_photos(name.as_ptr()) };
    let _ = std::fs::remove_file(path);
    if result != 0 {
        crate::desktop::log(&format!("Photos failed {ext} (status {result})"));
    }
    match result {
        0 => {
            crate::desktop::log(&format!("Photos saved {ext}"));
            Ok("Saved to Photos".into())
        }
        1 => Err("Allow ProWiggly to add photos in Settings → Privacy & Security → Photos.".into()),
        _ => Err("Photos could not save this export. Check storage or export to Files.".into()),
    }
}
pub fn suspended() -> bool {
    unsafe { pw_suspended() }
}
pub fn is_pen(id: u64) -> bool {
    pen_sample(id).is_some()
}
pub fn pen_sample(id: u64) -> Option<(f32, [f32; 2])> {
    let mut v = [0.; 3];
    unsafe { pw_sample(id, v.as_mut_ptr()) }.then_some((v[0], [v[1], v[2]]))
}
#[derive(Default)]
struct Files {
    task: &'static str,
    purpose: Option<&'static str>,
    done: bool,
    paths: Vec<PathBuf>,
    error: Option<String>,
}
thread_local! {static FILES:RefCell<Files>=Default::default();}
pub fn purpose(key: &'static str) {
    FILES.with_borrow_mut(|f| f.purpose = Some(key));
}
fn begin(task: &'static str) {
    FILES.with_borrow_mut(|f| {
        *f = Files {
            task,
            ..Default::default()
        }
    });
}
pub fn name_artwork(name: &str) {
    begin("name");
    let title = CString::new(name).unwrap_or_default();
    unsafe { pw_name(title.as_ptr()) }
}
pub fn choose(kind: Picker, _dir: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let purpose = FILES.with_borrow_mut(|f| f.purpose.take());
    let task = match kind {
        Picker::Output(e) => return Ok(Some(destination(name, e))),
        Picker::Save => return Ok(Some(destination(name, "pwg"))),
        Picker::Brush(set, true) => {
            return Ok(Some(destination(
                name,
                if set { "pwset" } else { "pwbrush" },
            )));
        }
        Picker::Open => "open",
        Picker::Image => purpose.unwrap_or("import"),
        Picker::Icc => "icc",
        Picker::Psd => "psdimport",
        Picker::Svg => "svgopen",
        Picker::Brush(true, false) => "setimport",
        Picker::Brush(false, false) => "brushimport",
    };
    if let Some(file) = FILES.with_borrow_mut(|f| {
        if f.done && f.task == task {
            f.paths.pop()
        } else {
            None
        }
    }) {
        return Ok(Some(file));
    }
    begin(task);
    unsafe { pw_pick(false) }
    Ok(None)
}
pub fn brush_files() -> Result<Vec<PathBuf>, String> {
    if let Some(paths) = FILES.with_borrow_mut(|f| {
        if f.done && f.task == "brushfiles" {
            Some(std::mem::take(&mut f.paths))
        } else {
            None
        }
    }) {
        return Ok(paths);
    }
    begin("brushfiles");
    unsafe { pw_pick(true) }
    Ok(vec![])
}
// Called synchronously by the UIKit delegate on the main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pw_selected(path: *const c_char, error: bool, last: bool) {
    FILES.with_borrow_mut(|f| {
        if !path.is_null() {
            let text = unsafe { CStr::from_ptr(path) }
                .to_string_lossy()
                .into_owned();
            if error {
                f.error = Some(text)
            } else {
                f.paths.push(PathBuf::from(text))
            }
        }
        f.done = last;
    });
}
pub fn ready() -> Option<(&'static str, Option<PathBuf>, Option<String>)> {
    FILES.with_borrow(|f| {
        f.done
            .then(|| (f.task, f.paths.first().cloned(), f.error.clone()))
    })
}
pub fn pending() -> bool {
    FILES.with_borrow(|f| !f.task.is_empty())
}
pub fn clear() {
    begin("")
}

pub fn keep_artwork(path: &Path) -> Result<PathBuf, String> {
    use std::io::Write;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Missing filename")?;
    let data = crate::files::read_bytes(path)?;
    crate::files::decode(&data)?;
    let local = documents().join(name);
    if local.exists() && crate::files::read_bytes(&local).is_ok_and(|v| v == data) {
        return Ok(local);
    }
    let target = destination(name, "pwg");
    let mut file = std::fs::File::create_new(&target).map_err(|e| e.to_string())?;
    if let Err(e) = file.write_all(&data).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(&target);
        return Err(e.to_string());
    }
    Ok(target)
}
