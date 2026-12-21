use super::*;
use moxcms::{ColorProfile, DataColorSpace};
use prowiggly_engine::{WorkingSpace, profiles::*};
pub fn space_picker(ui: &mut egui::Ui, key: &str, space: &mut WorkingSpace) {
    egui::ComboBox::from_id_salt(key)
        .selected_text(space.label())
        .width(159.)
        .show_ui(ui, |ui| {
            for s in SPACES {
                ui.selectable_value(space, s, s.label());
            }
        });
}
pub fn intent_picker(ui: &mut egui::Ui, v: &mut usize) {
    let names = [
        "Relative colorimetric",
        "Perceptual",
        "Absolute colorimetric",
        "Saturation",
    ];
    ui.horizontal(|ui| {
        ui.label("Intent");
        egui::ComboBox::from_id_salt("ICC intent")
            .width(168.)
            .selected_text(names[*v])
            .show_ui(ui, |ui| {
                for (i, name) in names.into_iter().enumerate() {
                    ui.selectable_value(v, i, name);
                }
            });
    });
}
#[cfg(windows)]
pub fn read_profile(path: &Path) -> Result<ColorProfile, String> {
    if !path.is_file() || path.metadata().map_err(|e| e.to_string())?.len() > 16 << 20 {
        return Err("Select a local ICC profile up to 16 MiB".into());
    }
    ColorProfile::new_from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Invalid profile · {e}"))
}
#[cfg(windows)]
#[link(name = "gdi32")]
unsafe extern "system" {
    fn GetICMProfileW(dc: *mut std::ffi::c_void, n: *mut u32, out: *mut u16) -> i32;
}
#[cfg(target_os="ios")]
fn monitor()->Option<(ColorProfile,String)>{None}
#[cfg(windows)]
fn monitor() -> Option<(ColorProfile, String)> {
    use windows_sys::Win32::Graphics::Gdi::*;
    let mut buf = [0u16; 1024];
    let mut count = buf.len() as u32;
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let ok = GetICMProfileW(dc, &mut count, buf.as_mut_ptr());
        ReleaseDC(std::ptr::null_mut(), dc);
        if ok == 0 {
            return None;
        }
    }
    let path = PathBuf::from(String::from_utf16_lossy(
        &buf[..buf.iter().position(|&x| x == 0)?],
    ));
    let p = read_profile(&path).ok()?;
    (p.color_space == DataColorSpace::Rgb).then(|| {
        (
            p,
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
        )
    })
}
pub struct View {
    pub open: bool,
    pub target: WorkingSpace,
    pub intent: usize,
    pub warn: bool,
    pub enabled: bool,
    printer_bytes: Vec<u8>,
    pub printer: Option<(ColorProfile, String)>,
    pub monitor: (ColorProfile, String),
    pub confirm: Option<bool>,
    pub error: String,
    stamp: Option<(WorkingSpace, usize, bool, bool)>,
    pub cube: Vec<u8>,
    pub epoch: u64,
}
impl Default for View {
    fn default() -> Self {
        Self {
            open: false,
            target: Default::default(),
            intent: 0,
            warn: false,
            enabled: false,
            printer_bytes: vec![],
            printer: None,
            monitor: monitor()
                .unwrap_or_else(|| (ColorProfile::new_srgb(), "sRGB fallback".into())),
            confirm: None,
            error: String::new(),
            stamp: None,
            cube: vec![],
            epoch: 0,
        }
    }
}
impl View {
    pub fn refresh(&mut self, space: WorkingSpace) -> bool {
        let stamp = (space, self.intent, self.warn, self.enabled);
        if self.stamp == Some(stamp) {
            return false;
        }
        self.stamp = Some(stamp);
        self.epoch += 1;
        let mut samples = Vec::with_capacity(33 * 33 * 33 * 4);
        for b in 0..33 {
            for g in 0..33 {
                for r in 0..33 {
                    samples.extend([r, g, b].map(|v| ((v * 255 + 16) / 32) as u8));
                    samples.push(255);
                }
            }
        }
        match self.map(&samples, space) {
            Ok(out) => {
                self.error.clear();
                self.cube = if out == samples { vec![] } else { out };
            }
            Err(e) => {
                self.error = format!("Proof unavailable · {e}");
                self.enabled = false;
                self.warn = false;
                self.cube = transform(&samples, &space.storage(), &ColorProfile::new_srgb(), 0)
                    .unwrap_or_default();
            }
        }
        true
    }
    fn map(&self, p: &[u8], s: WorkingSpace) -> Result<Vec<u8>, String> {
        proof(
            p,
            s,
            self.printer
                .as_ref()
                .filter(|_| self.enabled)
                .map(|(v, _)| v),
            &self.monitor.0,
            self.intent,
            self.warn,
        )
    }
    pub fn cpu(&self, p: Vec<u8>, s: WorkingSpace) -> Vec<u8> {
        if self.cube.is_empty() {
            p
        } else {
            self.map(&p, s).unwrap_or(p)
        }
    }
    pub fn set_printer(&mut self, path: &Path) -> Result<(), String> {
        use std::io::Read;
        let mut raw = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take((16 << 20) + 1)
            .read_to_end(&mut raw)
            .map_err(|e| e.to_string())?;
        if raw.len() > 16 << 20 {
            return Err("ICC limit is 16 MiB".into());
        }
        let p = ColorProfile::new_from_slice(&raw).map_err(|e| e.to_string())?;
        if !matches!(p.color_space, DataColorSpace::Rgb | DataColorSpace::Cmyk) {
            return Err("Choose an RGB or CMYK output profile".into());
        }
        proof(
            &[120, 80, 65, 255],
            self.target,
            Some(&p),
            &self.monitor.0,
            self.intent,
            false,
        )?;
        self.printer_bytes = raw;
        self.printer = Some((
            p,
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
        ));
        self.enabled = true;
        self.stamp = None;
        Ok(())
    }
}
impl App {
    pub(super) fn color_panel5(&mut self, ctx: &egui::Context, canvas: Rect) {
        if !self.color.open {
            return;
        }
        let mut open = true;
        let c = self.ws.colors;
        let area=egui::Window::new("Color management").id(egui::Id::unique("color proof")).open(&mut open)
 .default_pos(if self.proof_left(){canvas.left_top()+egui::vec2(12.,60.)}else{canvas.right_top()+egui::vec2(-354.,12.)}).default_width(310.).constrain_to(canvas).resizable(false).collapsible(false)
 .show(ctx,|ui|{ui.set_width(305.);ui.spacing_mut().item_spacing.y=8.;
 let v=&mut self.color;
 ui.colored_label(c.accent,egui::RichText::new("Working RGB").strong());
 ui.label(format!("{}   ·   8-bit   ·   Linear blending",self.doc.working_space.label()));
 ui.horizontal(|ui|{ui.label("Change to");space_picker(ui,"target",&mut v.target);});
 intent_picker(ui,&mut v.intent);
 if v.target!=self.doc.working_space{
 ui.horizontal(|ui|{
 if ui.button("Convert…").on_hover_text("Preserve appearance within the destination gamut").clicked(){v.confirm=Some(true)}
 if ui.button("Assign…").on_hover_text("Reinterpret channel values").clicked(){v.confirm=Some(false)}
 });
 if let Some(convert)=v.confirm{
 ui.label(if convert{"Convert all frames and layers? Out-of-gamut colors may clip."}else{"Keep RGB numbers and change their meaning? Colors may shift."});
 ui.horizontal(|ui|{
 if ui.button(if convert{"Convert artwork"}else{"Assign profile"}).clicked(){
 match self.doc.change_profile(v.target,convert,v.intent){Ok(())=>{v.confirm=None;self.dirty=true;},Err(e)=>self.status=e}
 }if ui.button("Cancel").clicked(){v.confirm=None;}
 });
 }}
 ui.separator();ui.colored_label(c.accent,egui::RichText::new("Display & proof").strong());
 ui.weak("Windows display");ui.label(&v.monitor.1);
 if ui.button("Choose output ICC…").clicked(){
 match desktop::choose(desktop::Picker::Icc,Path::new(""),"").and_then(|path|path.map_or(Ok(()),|p|v.set_printer(&p))){
 Err(e)=>v.error=e,Ok(())=>{}}
 }
 if let Some((p,label))=&v.printer{ui.label(format!("{}   ·   {label}",if p.color_space==DataColorSpace::Cmyk{"CMYK"}else{"RGB"}));ui.checkbox(&mut v.enabled,"Soft proof");
 if p.color_space==DataColorSpace::Cmyk&&ui.button("Export CMYK TIFF…").on_hover_text("Current pose on white · document DPI").clicked(){
 match desktop::choose(desktop::Picker::Output("tiff"),Path::new(""),"Print.tiff").and_then(|dest|{if let Some(path)=dest{
 v.print(&self.doc,self.frame,self.live_wiggle,self.notes.data.dpi.unwrap_or(96.),&path)?;
 self.status="CMYK TIFF saved".into();
 }Ok(())}){Ok(())=>v.error.clear(),Err(e)=>v.error=e}
 }}
 ui.checkbox(&mut v.warn,"Highlight gamut loss");
 ui.weak("Magenta marks a round-trip change above 9 channel levels. Proofing affects only the canvas.");
 if !v.error.is_empty(){ui.colored_label(c.accent,&v.error);}
 });
        self.color.open = open;
        if let Some(a) = area {
            self.ws.blocked |= ctx
                .pointer_interact_pos()
                .is_some_and(|p| a.response.rect.contains(p));
        }
    }
}

impl View {
    pub fn print(
        &self,
        d: &Document,
        pose: u32,
        wiggle: bool,
        dpi: f32,
        path: &Path,
    ) -> Result<(), String> {
        use std::io::{Cursor, Write};
        use tiff::{
            encoder::{Rational, TiffEncoder, colortype::CMYK8},
            tags::{ResolutionUnit, Tag},
        };
        let (p, _) = self.printer.as_ref().ok_or("Select a CMYK profile")?;
        if p.color_space != DataColorSpace::Cmyk {
            return Err("Choose CMYK output".into());
        }
        let mut opt = media::Options::new(d, Some(dpi));
        opt.kind = media::Kind::Tiff;
        opt.first = d.selected_frame();
        opt.last = opt.first;
        opt.pose = pose;
        opt.wiggle = wiggle;
        opt.alpha = false;
        opt.bg = [255; 3];
        let raw = opt.plan(d)?.pixels(d, &opt, 0);
        let pixels = transform(&raw, &d.working_space.storage(), p, self.intent)?;
        let mut buffer = Cursor::new(Vec::new());
        {
            let mut enc = TiffEncoder::new(&mut buffer).map_err(|e| e.to_string())?;
            let mut img = enc
                .new_image::<CMYK8>(d.width, d.height)
                .map_err(|e| e.to_string())?;
            img.resolution(
                ResolutionUnit::Inch,
                Rational {
                    n: opt.dpi as u32,
                    d: 1,
                },
            );
            img.encoder()
                .write_tag(Tag::IccProfile, self.printer_bytes.as_slice())
                .map_err(|e| e.to_string())?;
            img.write_data(&pixels).map_err(|e| e.to_string())?;
        }
        let mut f = std::fs::File::create_new(path).map_err(|e| e.to_string())?;
        f.write_all(buffer.get_ref())
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())
    }
}
