use std::{
    io::Write,
    path::PathBuf,
};
#[cfg(not(target_os="ios"))]
use std::path::Path;
#[cfg(windows)]
use windows_sys::Win32::UI::{
    Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow, WindowsAndMessaging::*,
};

#[cfg(windows)]
fn pictures_folder() -> Result<PathBuf, String> {
    use windows_sys::Win32::UI::Shell::{FOLDERID_Pictures, SHGetKnownFolderPath};
    let mut raw = std::ptr::null_mut();
    // The Shell resolves redirected folders too. Its UTF-16 buffer is owned
    // by the caller and must be released even if the lookup fails.
    unsafe {
        let hr = SHGetKnownFolderPath(&FOLDERID_Pictures, 0, std::ptr::null_mut(), &mut raw);
        let result = if hr < 0 || raw.is_null() {
            Err("Cannot locate Pictures. Use Export artwork to choose a folder.".into())
        } else {
            use std::os::windows::ffi::OsStringExt;
            let path = windows::core::PWSTR(raw);
            let wide = path.as_wide();
            Ok(PathBuf::from(std::ffi::OsString::from_wide(wide)))
        };
        windows::Win32::System::Com::CoTaskMemFree(Some(raw.cast()));
        result
    }
}
#[cfg(not(any(windows, target_os="ios")))]
fn pictures_folder() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join("Pictures"))
        .ok_or_else(|| "Cannot locate Pictures".into())
}
#[cfg(not(target_os="ios"))]
pub fn picture_path(name: &str, ext: &str) -> Result<PathBuf, String> {
    next_picture(&pictures_folder()?.join("ProWiggly"), name, ext)
}
#[cfg(not(target_os="ios"))]
fn next_picture(folder: &std::path::Path, name: &str, ext: &str) -> Result<PathBuf, String> {
    let clean: String = name
        .chars()
        .take(80)
        .map(|ch| {
            if ch.is_control() || r#"<>:"/\|?*"#.contains(ch) {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let stem = clean.trim_matches([' ', '.']);
    let stem = if stem.is_empty() { "Untitled" } else { stem };
    std::fs::create_dir_all(folder).map_err(|e| format!("Cannot create Pictures folder: {e}"))?;
    for n in 1..=10000 {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let path = folder.join(format!("ProWiggly - {stem}{suffix}.{ext}"));
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(path);
        }
    }
    Err("Too many copies. Choose another name in Export artwork.".into())
}

#[cfg(test)]
#[test]
fn pictures_names_are_bounded_and_do_not_replace_earlier_copies() {
    let root = std::env::temp_dir().join(format!("pictures-test-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let first = next_picture(&root, "../sketch?:🖌", "png").unwrap();
    assert_eq!(first.parent(), Some(root.as_path()));
    assert!(!first.file_name().unwrap().to_string_lossy().contains('?'));
    std::fs::write(&first, b"first").unwrap();
    let second = next_picture(&root, "../sketch?:🖌", "png").unwrap();
    assert!(second.ends_with("ProWiggly - _sketch__🖌 (2).png"));
    assert_eq!(std::fs::read(&first).unwrap(), b"first");
    std::fs::remove_file(first).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[cfg(target_os="ios")]
pub fn home()->PathBuf{crate::ipad::root().join("Library/Application Support/ProWiggly")}
#[cfg(not(target_os="ios"))]
pub fn home() -> PathBuf {
    if let Some(p) = std::env::var_os("PROWIGGLY_PREFS") {
        return PathBuf::from(p).with_extension("desktop");
    }
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("ProWiggly")
}
pub fn log(msg: &str) {
    let root = home();
    let _ = std::fs::create_dir_all(&root);
    let path = root.join("desktop.log");
    if path.metadata().is_ok_and(|m| m.len() > 1 << 20) {
        let _ = std::fs::rename(&path, root.join("desktop.previous.log"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
    {
        let _ = writeln!(
            f,
            "{:?} [{}] {msg}",
            std::time::SystemTime::now(),
            std::process::id()
        );
    }
}
#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn critical(text: &str) {
    log(text);
    #[cfg(windows)]
    unsafe {
        MessageBoxW(
            GetActiveWindow(),
            wide(&format!("{text}\n\nDiagnostics in {}", home().display())).as_ptr(),
            wide("ProWiggly").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}
pub fn startup() {
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(
            wide("ProWiggly.Workspace").as_ptr(),
        );
        log(&format!(
            "Startup · console attached = {}",
            !windows_sys::Win32::System::Console::GetConsoleWindow().is_null()
        ));
    }
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        if std::thread::current().name() == Some("main") {
            critical(&format!("ProWiggly encountered a critical error.\n{info}"))
        } else {
            log(&info.to_string());
        }
    }));
}
pub fn icon() -> eframe::egui::IconData {
    let png = &include_bytes!("app.ico")[22..];
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .expect("Embedded W")
        .into_rgba8();
    eframe::egui::IconData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    }
}
#[cfg(target_os="ios")]
pub use crate::ipad::{choose,brush_files};
pub enum Picker {
    Psd,
    Svg,
    Icc,
    Brush(bool, bool),
    Open,
    Save,
    Image,
    Output(&'static str),
}
#[cfg(windows)]
pub fn choose(kind: Picker, dir: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let (caption, pattern, ext, save) = match kind {
        Picker::Brush(set, save) => {
            let ext = if set { "pwset" } else { "pwbrush" };
            (
                if save {
                    "Export a copy"
                } else {
                    "Import brushes"
                },
                format!("ProWiggly (*.{ext})\0*.{ext}"),
                ext,
                save,
            )
        }
        Picker::Svg => (
            "Import editable SVG",
            "SVG artwork\0*.svg".to_owned(),
            "svg",
            false,
        ),
        Picker::Icc => (
            "Choose proof profile",
            "ICC profiles\0*.icc;*.icm".to_owned(),
            "icc",
            false,
        ),
        Picker::Psd => (
            "Import layers",
            "Photoshop document\0*.psd".into(),
            "psd",
            false,
        ),
        Picker::Open => (
            "Open artwork",
            "Artwork (*.pwg, *.psd)\0*.pwg;*.psd".to_owned(),
            "pwg",
            false,
        ),
        Picker::Save => (
            "Save artwork as",
            "ProWiggly artwork (*.pwg)\0*.pwg".to_owned(),
            "pwg",
            true,
        ),
        Picker::Image => (
            "Import image",
            "Images\0*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.tif;*.tiff;*.psd".to_owned(),
            "",
            false,
        ),
        Picker::Output(e) => (
            "Export to a new location",
            format!("Artwork (*.{e})\0*.{e}"),
            e,
            true,
        ),
    };
    let filter = wide(&(pattern + "\0"));
    let title = wide(caption);
    let initial = wide(&dir.to_string_lossy());
    let extension = wide(ext);
    let mut file = vec![0u16; 32768];
    for (dst, v) in file.iter_mut().zip(name.encode_utf16().take(255)) {
        *dst = v;
    }
    // Win32 borrows all UTF-16 buffers only for the duration of this modal call.
    unsafe {
        let mut dialog: OPENFILENAMEW = std::mem::zeroed();
        dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        dialog.hwndOwner = GetActiveWindow();
        dialog.lpstrTitle = title.as_ptr();
        dialog.lpstrFilter = filter.as_ptr();
        dialog.lpstrInitialDir = initial.as_ptr();
        dialog.lpstrDefExt = extension.as_ptr();
        dialog.lpstrFile = file.as_mut_ptr();
        dialog.nMaxFile = file.len() as u32;
        dialog.Flags = OFN_EXPLORER
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_HIDEREADONLY
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            };
        let ok = if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        };
        if ok == 0 {
            let e = CommDlgExtendedError();
            return if e == 0 {
                Ok(None)
            } else {
                Err(format!("Windows file dialog error {e:#x}"))
            };
        }
    }
    let n = file
        .iter()
        .position(|x| *x == 0)
        .ok_or("Invalid filename")?;
    Ok(Some(PathBuf::from(
        String::from_utf16(&file[..n]).map_err(|_| "Invalid path")?,
    )))
}
#[cfg(not(any(windows,target_os="ios")))]
pub fn choose(_: Picker, _: &Path, _: &str) -> Result<Option<PathBuf>, String> {
    Err("Windows file picker unavailable".into())
}

#[cfg(windows)]
pub fn brush_files() -> Result<Vec<PathBuf>, String> {
    use std::os::windows::ffi::OsStringExt;
    let filter = wide("Procreate brushes and sets\0*.brush;*.brushset\0");
    let title = wide("Import Brushes");
    let mut buf = vec![0u16; 65536];
    unsafe {
        let mut d: OPENFILENAMEW = std::mem::zeroed();
        d.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        d.hwndOwner = GetActiveWindow();
        d.lpstrTitle = title.as_ptr();
        d.lpstrFilter = filter.as_ptr();
        d.lpstrFile = buf.as_mut_ptr();
        d.nMaxFile = buf.len() as u32;
        d.Flags = OFN_ALLOWMULTISELECT
            | OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST;
        if GetOpenFileNameW(&mut d) == 0 {
            let e = CommDlgExtendedError();
            return if e == 0 {
                Ok(vec![])
            } else {
                Err(format!("Windows file dialog error {e:#x}"))
            };
        }
    }
    let mut paths = buf
        .split(|u| *u == 0)
        .take_while(|s| !s.is_empty())
        .map(|s| PathBuf::from(std::ffi::OsString::from_wide(s)));
    let base = paths.next().ok_or("Missing path")?;
    let files: Vec<_> = paths.map(|p| base.join(p)).collect();
    Ok(if files.is_empty() { vec![base] } else { files })
}
#[cfg(not(any(windows,target_os="ios")))]
pub fn brush_files() -> Result<Vec<PathBuf>, String> {
    Err("Windows picker unavailable".into())
}
