fn choice(ui: &mut Ui, caption: &str, v: &mut usize, labels: &[&str]) -> bool {
    let old = *v;
    ui.horizontal(|ui| {
        ui.label(caption);
        egui::ComboBox::from_id_salt(caption)
            .selected_text(labels[*v])
            .width(164.)
            .show_ui(ui, |ui| {
                for (i, name) in labels.iter().enumerate() {
                    ui.selectable_value(v, i, *name);
                }
            });
    });
    old != *v
}
fn pair(ui: &mut Ui, name: &str, v: &mut Pt, lo: f32, hi: f32, unit: &str) -> bool {
    let old = *v;
    ui.horizontal(|ui| {
        ui.label(name);
        for k in 0..2 {
            ui.add(
                egui::DragValue::new(&mut v[k])
                    .speed(if unit == "×" { 0.01 } else { 0.5 })
                    .range(lo..=hi)
                    .suffix(unit),
            );
        }
    });
    *v != old
}
fn chips(ui: &mut Ui, index: &mut usize, labels: &[&str]) {
    ui.horizontal_wrapped(|ui| {
        for (i, name) in labels.iter().enumerate() {
            ui.selectable_value(index, i, *name);
        }
    });
}
fn read_source(ui: &mut Ui, p: &mut Params, names: &[(u64, String)]) {
    choice(
        ui,
        "Sample",
        &mut p.source,
        &["Current layer", "Visible layers", "Reference layer"],
    );
    if p.source == 2 {
        egui::ComboBox::from_id_salt("ref layer")
            .selected_text(
                names
                    .iter()
                    .find(|v| v.0 == p.reference)
                    .map_or("Choose layer", |v| &v.1),
            )
            .show_ui(ui, |ui| {
                for (id, n) in names {
                    ui.selectable_value(&mut p.reference, *id, n);
                }
            });
    }
    ui.horizontal(|ui| {
        ui.label("Tolerance");
        ui.add(egui::Slider::new(&mut p.tol, 0..=255));
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut p.connected, "Contiguous");
        ui.checkbox(&mut p.aa, "Anti-alias");
    });
    if p.connected {
        ui.horizontal(|ui| {
            ui.label("Close gaps");
            ui.add(egui::DragValue::new(&mut p.gap).range(0..=20).suffix(" px"));
        });
    }
    ui.weak(format!("Boundary frozen at motion sample {}.", p.pose + 1));
}
fn text_form(ui: &mut Ui, k: &mut Kit, c: Colors) {
    let t = &mut k.p.text;
    ui.weak(if k.p.existing {
        "Drag to move · corners resize · stem rotates"
    } else {
        "Click to place or select text"
    });
    let response = ui.add(
        egui::TextEdit::multiline(&mut t.body)
            .desired_rows(2)
            .desired_width(ui.available_width())
            .char_limit(2000),
    );
    if std::mem::take(&mut k.direct.focus_text) {
        response.request_focus();
    }
    egui::ComboBox::from_id_salt("face")
        .selected_text(&t.family)
        .width(244.)
        .show_ui(ui, |ui| {
            field(ui, &mut k.font_query, "Find installed font", 210., false);
            let s = k.font_query.to_lowercase();
            for name in k.fonts.iter().filter(|n| n.to_lowercase().contains(&s)) {
                ui.selectable_value(&mut t.family, name.clone(), name);
            }
        });
    ui.horizontal(|ui| {
        ui.color_edit_button_srgb(&mut t.color);
        ui.toggle_value(&mut t.bold, "Bold");
        ui.toggle_value(&mut t.italic, "Italic");
        ui.add(
            egui::DragValue::new(&mut t.size)
                .range(4.0..=600.)
                .suffix(" px"),
        );
    });
    chips(ui, &mut t.align, &["Left", "Center", "Right"]);
    ui.checkbox(&mut k.p.snap, "Snap to canvas");
    ui.collapsing("Spacing & precise placement", |ui| {
        ui.horizontal(|ui| {
            ui.label("Letter");
            ui.add(
                egui::DragValue::new(&mut t.tracking)
                    .range(-30.0..=100.)
                    .speed(0.1),
            );
            ui.label("Line");
            ui.add(
                egui::DragValue::new(&mut t.leading)
                    .range(0.2..=8.)
                    .speed(0.01),
            );
        });
        pair(ui, "Position", &mut t.pos, -4096., 8192., " px");
        precision(ui, c, "Rotation", &mut t.angle, -180.0..=180.0, "°", 1.);
        precision(ui, c, "Scale", &mut t.scale, 0.05..=6., "×", 0.01);
    });
}
fn transform_form(ui: &mut Ui, p: &mut Params, c: Colors) {
    let w = &mut p.warp;
    if choice(
        ui,
        "Method",
        &mut p.mode,
        &["Move & scale", "Perspective", "Mesh warp"],
    ) {
        w.grid([0, 1, 3][p.mode])
    }
    if p.mode == 2 {
        let mut n = w.mesh;
        if ui
            .add(egui::Slider::new(&mut n, 2..=8).text("Grid"))
            .changed()
        {
            w.grid(n)
        }
    }
    ui.weak(if p.mode == 0 {
        "Drag to move · corners resize · stem rotates"
    } else {
        "Drag any node, even outside the canvas"
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut p.lock, "Lock aspect");
        ui.checkbox(&mut p.snap, "Snap to canvas");
    });
    ui.collapsing("Position, scale & rotation", |ui| {
        pair(ui, "Position", &mut w.offset, -8192., 8192., " px");
        let old = w.scale;
        if pair(ui, "Scale", &mut w.scale, -10., 10., "×") {
            for i in 0..2 {
                if w.scale[i].abs() < 0.01 {
                    w.scale[i] = 0.01
                }
            }
            if p.lock {
                let i = if old[0] != w.scale[0] { 0 } else { 1 };
                w.scale[1 - i] = w.scale[1 - i].signum() * w.scale[i].abs()
            }
        }
        precision(ui, c, "Rotation", &mut w.degrees, -180.0..=180.0, "°", 1.);
    });
    ui.horizontal(|ui| {
        for (i, name) in ["Flip horizontal", "Flip vertical"].iter().enumerate() {
            if ui.button(*name).clicked() {
                w.scale[i] *= -1.
            }
        }
    });
    choice(
        ui,
        "Sampling",
        &mut w.filter,
        &["Nearest", "Bilinear", "Bicubic"],
    );
}
fn effect_form(ui: &mut Ui, p: &mut Params, c: Colors) {
    let e = &mut p.fx;
    if choice(ui, "Effect", &mut e.kind, &art::FX) {
        *e = Effect::new(e.kind)
    }
    let fields: &[(&str, f32, f32)] = match e.kind {
        0 => &[
            ("Hue", -180., 180.),
            ("Saturation", -1., 1.),
            ("Brightness", -1., 1.),
        ],
        1 => &[("Brightness", -1., 1.), ("Contrast", -1., 2.)],
        2 => &[
            ("Cyan / Red", -1., 1.),
            ("Magenta / Green", -1., 1.),
            ("Yellow / Blue", -1., 1.),
        ],
        3 => {
            curve_edit(ui, c, "Linear RGB", &mut e.v);
            &[]
        }
        4 => &[
            ("Black point", 0., 0.99),
            ("Gamma", 0.05, 4.),
            ("White point", 0.01, 1.),
        ],
        5 => &[("Exposure", -5., 5.)],
        6 => &[("Radius", 1., 36.)],
        7 => &[("Distance", 1., 64.), ("Angle", -180., 180.)],
        8 => &[("Amount", 0., 3.)],
        _ => &[("Amount", 0., 1.)],
    };
    for (i, &(label, a, b)) in fields.iter().enumerate() {
        precision(
            ui,
            c,
            label,
            &mut e.v[i],
            a..=b,
            "",
            if b > 10. { 1. } else { 0.01 },
        );
    }
    if e.kind == 4 {
        e.v[2] = e.v[2].max(e.v[0] + 0.01)
    }
    ui.weak("Pixel edit · release to finish a step");
}
fn guides_form(ui: &mut Ui, k: &mut Kit, c: Colors) {
    let g = &mut k.assist;
    toggle(ui, c, &mut g.show, "Show guides");
    ui.horizontal(|ui| {
        ui.checkbox(&mut g.grid, "Grid");
        ui.add(
            egui::DragValue::new(&mut g.step)
                .range(4..=512)
                .suffix(" px"),
        );
        ui.checkbox(&mut g.snap, "Snap");
    });
    choice(
        ui,
        "Symmetry",
        &mut g.sym,
        &["Off", "Horizontal", "Vertical", "Quadrant", "Radial"],
    );
    if g.sym == 4 {
        ui.add(egui::Slider::new(&mut g.rays, 2..=16).text("Copies"));
    }
    choice(
        ui,
        "Perspective",
        &mut g.persp,
        &["Off", "One point", "Two points", "Three points"],
    );
    if g.persp > 0 {
        ui.weak("Drag a point, the horizon or its angle handle");
        ui.add(egui::Slider::new(&mut g.density, 2..=16).text("Density"));
        ui.collapsing("Point coordinates", |ui| {
            for (i, v) in g.vanish.iter_mut().take(g.persp).enumerate() {
                pair(ui, &format!("Point {}", i + 1), v, -8192., 8192., "");
            }
        });
        ui.checkbox(&mut g.constrain, "Constrain to vanishing points");
    }
    ui.separator();
    toggle(ui, c, &mut g.quick, "QuickShape · hold 650 ms");
    ui.weak("Hold at the end of a stroke, then refine with handles.");
}
fn selection_toolbar(
    ui: &mut Ui,
    c: Colors,
    k: &mut Kit,
    names: &[(u64, String)],
    keys: &Keymap,
) -> Option<&'static str> {
    let mut action = None;
    let mode = k.p.mode;
    ui.spacing_mut().interact_size.y = 27.;
    ui.spacing_mut().button_padding = vec2(8., 4.);
    let width = ui.available_width();
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(width * 0.5 - 4., 34.),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                tabs(
                    ui,
                    "region",
                    c,
                    &mut k.p.mode,
                    &["Lasso", "Rect", "Oval", "Poly", "Wand"],
                );
            },
        );
        ui.allocate_ui_with_layout(
            vec2(width * 0.5 - 4., 34.),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                tabs(
                    ui,
                    "combine",
                    c,
                    &mut k.combine,
                    &["Replace", "Add", "Subtract", "Intersect"],
                );
            },
        );
    });
    if mode != k.p.mode {
        k.path.clear();
        k.drag = None;
        k.direct.modifier = None;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Feather");
        if ui
            .add(
                egui::DragValue::new(&mut k.feather)
                    .range(0..=64)
                    .suffix(" px"),
            )
            .changed()
            && let Some(base) = k.direct.feather_base.as_ref()
        {
            let mut m = (**base).clone();
            m.feather(k.feather);
            k.mask = Some(Arc::new(m));
            k.mask_tex = None;
            k.recipe = None;
        }
        ui.separator();
        ui.add_enabled_ui(k.mask.is_some(), |ui| {
            ui.add(
                egui::DragValue::new(&mut k.morph)
                    .range(1..=100)
                    .suffix(" px"),
            );
            for (label, sign) in [("Expand", 1), ("Contract", -1)] {
                if ui.button(label).clicked()
                    && let Some(m) = &mut k.mask
                {
                    Arc::make_mut(m).morph(sign * k.morph.max(1));
                    k.direct.feather_base = k.mask.clone();
                    k.mask_tex = None;
                    k.recipe = None;
                }
            }
        });
        ui.separator();
        ui.toggle_value(&mut k.hide, "Hide edges");
        if ui.toggle_value(&mut k.overlay, "Overlay").changed() {
            k.mask_tex = None;
        }
        if k.direct.tint == 0 {
            k.direct.tint = 32;
        }
        if k.overlay
            && ui
                .add(
                    egui::DragValue::new(&mut k.direct.tint)
                        .range(5..=95)
                        .suffix("%"),
                )
                .changed()
        {
            k.mask_tex = None;
        }
        if k.p.mode == 4 {
            ui.menu_button("Sample", |ui| {
                ui.set_width(258.);
                read_source(ui, &mut k.p, names);
            });
        }
        if k.p.mode == 3 {
            ui.weak("Close at first point");
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (key, label) in [
            ("selectall", "All"),
            ("inverse", "Invert"),
            ("deselect", "Deselect"),
            ("copyarea", "Copy"),
            ("cutarea", "Cut"),
            ("pastearea", "Paste"),
            ("warp", "Transform"),
        ] {
            if key == "copyarea" || key == "warp" {
                ui.separator();
            }
            let a = cmd(key);
            let mut btn = Button::new(label);
            if key == "warp" {
                btn = btn.fill(c.selection);
            }
            if ui
                .add(btn)
                .on_hover_text(format!("{}  {}", a.title, keys.keys(a).join(" / ")))
                .clicked()
            {
                action = Some(key);
            }
        }
        ui.menu_button("More", |ui| {
            ui.weak("Clipboard uses current pose");
            for id in ["copyvisible", "duparea"] {
                if ui.button(cmd(id).title).clicked() {
                    action = Some(id);
                    ui.close();
                }
            }
        });
    });
    action
}
fn shape_form(ui: &mut Ui, k: &mut Kit, c: Colors, wig: &mut bool) {
    let p = &mut k.p;
    choice(ui, "Shape", &mut p.shape, &art::SHAPES);
    if p.shape != 0 {
        ui.horizontal(|ui| {
            ui.checkbox(&mut p.fill, "Fill");
            ui.color_edit_button_srgb(&mut p.fill_color);
            ui.checkbox(&mut p.line, "Outline");
        });
        if !p.line {
            p.fill = true
        }
        ui.checkbox(&mut p.lock, "Equal width and height");
        if p.shape == 2 {
            precision(ui, c, "Corner radius", &mut p.radius, 0.0..=256., " px", 1.);
        }
        if p.shape >= 5 {
            ui.add(egui::Slider::new(&mut p.sides, 3..=24).text("Sides"));
        }
    }
    if p.line || p.shape == 0 {
        precision(ui, c, "Brush outline", &mut p.width, 2.0..=128., " px", 1.);
        toggle(ui, c, wig, "Wiggle outline");
    }
    ui.weak("Drag to draw. Move with the center handle or resize at either end.");
}
fn gradient_form(ui: &mut Ui, p: &mut Params) {
    chips(ui, &mut p.mode, &["Linear", "Radial"]);
    ui.weak("Drag either handle to set the direction.");
    let mut remove = None;
    let count = p.stops.len();
    for (i, (v, c, a)) in p.stops.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                ui.color_edit_button_srgb(c);
                ui.add(
                    egui::DragValue::new(v)
                        .range(0.0..=1.)
                        .speed(0.01)
                        .prefix("At "),
                );
                ui.add(
                    egui::DragValue::new(a)
                        .range(0.0..=1.)
                        .speed(0.01)
                        .prefix("Alpha "),
                );
                if count > 2 && ui.button("−").clicked() {
                    remove = Some(i)
                }
            });
        });
    }
    if let Some(i) = remove {
        p.stops.remove(i);
    }
    ui.horizontal(|ui| {
        if count < 12 && ui.button("Add stop").clicked() {
            p.stops.push((0.5, [232, 197, 115], 1.))
        }
        if ui.button("Reverse").clicked() {
            for s in &mut p.stops {
                s.0 = 1. - s.0
            }
            p.stops.reverse()
        }
    });
}
fn frame_range(ui: &mut Ui, a: &mut usize, b: &mut usize, n: usize) {
    ui.horizontal(|ui| {
        ui.label("Frames");
        let mut first = *a + 1;
        let mut last = *b + 1;
        ui.add(egui::DragValue::new(&mut first).range(1..=n));
        ui.label("to");
        ui.add(egui::DragValue::new(&mut last).range(first..=n));
        *a = first - 1;
        *b = last.max(first) - 1;
    });
}
impl App {
    fn tool_panel(&mut self, ctx: &Context, canvas: Rect) {
        let c = self.ws.colors;
        let left = self.ws.prefs.opt.side;
        let button = self.shelf_ui(ctx, canvas);
        self.tool_ring(ctx, canvas);
        self.reference_window(ctx);
        if !self.kit.open {
            if self.kit.mask.is_some() && !self.ws.prefs.tools.expanded {
                let pos = pos2(
                    if left {
                        canvas.right() - 215.
                    } else {
                        canvas.left() + 12.
                    },
                    button.bottom() + 6.,
                );
                let r = egui::Area::new(egui::Id::unique("live selection"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(pos)
                    .show(ctx, |ui| {
                        surface(c, false).inner_margin(5.).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (id, name) in [
                                    ("selectarea", "Selection"),
                                    ("warp", "Move"),
                                    ("deselect", "Clear"),
                                ] {
                                    if ui.button(name).on_hover_text(self.ws.hint(id)).clicked() {
                                        self.run(id, ctx);
                                    }
                                }
                            });
                        });
                    });
                self.guard(ctx, r.response.rect, false);
            }
            return;
        }
        let expanded = self.ws.prefs.tools.expanded;
        if expanded && !self.ws.prefs.tools.pin {
            return;
        }
        let tool = self.kit.p.tool;
        if tool=="vector"{self.vector_panel(ctx,canvas,left,expanded);return;} let bar = tool == "selectarea";
        let w = if bar {
            (canvas.width() - 42.).min(634.)
        } else {
            284.
        };
        let offset = if expanded && canvas.width() > 670. {
            318.
        } else {
            0.
        };
        let x = if left {
            canvas.right() - w - 34. - offset
        } else {
            canvas.left() + 12. + offset
        };
        let pos = if bar {
            pos2(canvas.center().x - w / 2. - 11., canvas.bottom() - 175.)
        } else {
            pos2(
                x,
                if offset > 0. {
                    canvas.top() + 8.
                } else {
                    canvas.top() + 64.
                },
            )
        };
        let mut command = None;
        let mut close = false;
        let mut finish = false;
        let id = egui::Id::unique("live inspector").with((
            left,
            expanded,
            bar,
            canvas.width() as u32,
            canvas.height() as u32,
        ));
        let area=egui::Area::new(id).order(egui::Order::Foreground).default_size(vec2(w+22.,if bar{162.}else{320.})).default_pos(pos).movable(true).constrain_to(canvas).show(ctx,|ui|{
        surface(c,true).inner_margin(11.).show(ui,|ui|{
        ui.set_width(w);
        ui.spacing_mut().item_spacing=vec2(5.,6.);
        ui.horizontal(|ui|{
            let title=if tool.is_empty(){"Layer"}else{cmd(tool).title};
            ui.label(egui::RichText::new(title).font(semi(17.)).color(c.accent));
            if bar{
                if w>595.{ui.weak("Shift adds · Ctrl subtracts · Both intersect");}
                for (id,name) in [("brush","Paint"),("erase","Erase")]{if ui.button(name).on_hover_text(self.ws.hint(id)).clicked(){command=Some(id);}}
                let prev=self.kit.direct.previous;
                if !prev.is_empty()&&!matches!(prev,"brush"|"erase"|"selectarea") && ui.button("Return").on_hover_text(cmd(prev).title).clicked(){command=Some(prev);}
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
              if ui.button("Done").on_hover_text("Return to painting").clicked(){close=true;}
              if ui.button(if self.kit.shelf.fold{"+"}else{"−"}).on_hover_text("Collapse controls").clicked(){self.kit.shelf.fold=!self.kit.shelf.fold;}
              if matches!(tool,"letter"|"warp"|"assistpaint"|"shapes"|"gradient") && ui.button("Fit").on_hover_text("Bring handles into view").clicked(){self.fit_handles(canvas);}
            });
        });
        if self.kit.shelf.fold{return;}
        if self.kit.direct.suppress{ui.disable();}
        inspector_body(ui,id.with(tool),canvas.height()-44.,false,false,|ui|{
        ui.set_width(w-6.);
 let count=self.doc.authored_count();let f=self.doc.selected_frame();
 let layer=self.drawing_layer().unwrap();let special=layer.text.is_some()||layer.image.is_some()||!layer.strokes.is_empty()||layer.amount!=0.;
 let scope=if tool=="letter"&&!self.kit.p.existing{format!("New layer   ·   Frame {}",f+1)}else if matches!(tool,"canvasedit"){"Entire artwork".to_string()}else if tool=="warp"&&self.selected_layers().len()>1{format!("{} layers",self.selected_layers().len())}else if layer.shared{"Shared background".into()}else{format!("{}   ·   Frame {}",short_label(&layer.name,17),f+1)};
 if !matches!(tool,"assistpaint"|"times"|"selectarea"){ui.weak(format!("{}{}",scope,if self.kit.mask.is_some()&&tool!="letter"{"   ·   Selection"}else{""}));}
 let names:Vec<_>=self.doc.layers.iter().map(|l|(l.id,l.name.clone())).collect();

 let old=self.kit.p.clone();let guides=self.kit.assist.clone();
 let old_wiggle=self.animated_brush;
 let k=&mut self.kit;
 match tool{
 "selectarea"=>{if let Some(key)=selection_toolbar(ui,c,k,&names,&self.ws.prefs.opt.keys){command=Some(key)}
 if k.p.mode==3&&k.path.len()>=3&&ui.button("Close polygon").clicked(){finish=true}}
 "warp"=>transform_form(ui,&mut k.p,c),
 "shapes"=>shape_form(ui,k,c,&mut self.animated_brush),
 "bucket"=>{read_source(ui,&mut k.p,&names);ui.horizontal(|ui|{ui.label("Grow fill");ui.add(egui::DragValue::new(&mut k.p.expand).range(0..=32).suffix(" px"));});ui.weak("Click the canvas or drag the toolbar color onto it.");}
 "gradient"=>gradient_form(ui,&mut k.p),
 "smudge"=>{chips(ui,&mut k.p.mode,&["Directional","Soft blend"]);if k.p.source>1{k.p.source=0}choice(ui,"Sample",&mut k.p.source,&["Current layer","Visible layers"]);
 precision(ui,c,"Strength",&mut k.p.strength,0.01..=1.,"",0.01);
 ui.label(format!("{}   ·   {:.0} px",self.ws.book.list[self.ws.index].name,self.ink.radius*2.));ui.weak("Use the brush library to change the tip. Smudge applies at pen lift.");}
 "liquify"=>{chips(ui,&mut k.p.mode,&["Push","Pinch","Expand","Twirl right","Twirl left","Restore"]);
 precision(ui,c,"Radius",&mut k.p.radius,4.0..=360.," px",1.);precision(ui,c,"Strength",&mut k.p.strength,0.01..=1.,"",0.01);
 }
 "adjust"=>effect_form(ui,&mut k.p,c),
 "letter"=>text_form(ui,k,c),
 "assistpaint"=>guides_form(ui,k,c),
 "times"=>{
 let mut hold=k.direct.hold.filter(|x|x.0==f).map_or(self.doc.hold(f),|x|x.1);ui.horizontal(|ui|{ui.label(format!("Hold frame {}",f+1));if ui.add(egui::DragValue::new(&mut hold).range(1..=60).suffix(" ticks")).changed(){k.direct.hold=Some((f,hold));self.dirty=true}});
 ui.horizontal(|ui|{ui.label("Onion skin");ui.toggle_value(&mut self.onion,"Previous");ui.toggle_value(&mut k.next,"Next");});
 let mut range=k.range.is_some();if ui.checkbox(&mut range,"Limit playback").changed(){k.range=range.then_some((0,count-1))}
 if let Some((a,b))=&mut k.range{frame_range(ui,a,b,count)}
 ui.weak("Holds repeat a drawing while the wiggle clock advances. Export has its own range.");
 if ui.button("Show timeline").clicked(){self.ws.timeline=true;}
 }
 "canvasedit"=>{
 chips(ui,&mut k.p.mode,&["Resize canvas","Resample","Crop"]);
 if k.p.mode!=2{ui.horizontal(|ui|{for (i,v)in k.p.size.iter_mut().enumerate(){ui.add(egui::DragValue::new(v).range(1..=4096).prefix(["W ","H "][i]).suffix(" px"));}});}
 if k.p.mode==0{ui.label("Anchor   ·   transparent padding");for j in 0..3{ui.horizontal(|ui|{for i in 0..3{ui.selectable_value(&mut k.p.anchor,j*3+i,["↖","↑","↗","←","•","→","↙","↓","↘"][j*3+i]);}});}}
 else if k.p.mode==1{choice(ui,"Sampling",&mut k.p.warp.filter,&["Nearest","Bilinear","Bicubic"]);}
 else{ui.weak("Crop to the current selection bounds.");}
 ui.horizontal(|ui|{ui.add(egui::DragValue::new(&mut k.p.dpi).range(1.0..=2400.).suffix(" DPI"));
 let [w,h]=k.p.size;ui.label(format!("{:.2} × {:.2} in",w as f32/k.p.dpi,h as f32/k.p.dpi));});
 ui.separator();let [before,after]=self.doc.history_span();let mut at=before;
 if ui.add(egui::Slider::new(&mut at,0..=before+after).text("History")).changed(){for _ in 0..at.abs_diff(before){self.history(at>before)}self.kit.p.size=[self.doc.width,self.doc.height];}
 }
 _=>()}
 let k=&mut self.kit;
 if matches!(tool,"gradient"|"bucket"|"shapes"){ui.checkbox(&mut k.p.new_layer,"Create on a new layer");}
 if count>1&&matches!(tool,"adjust"|"warp"|"gradient"|"shapes"|"bucket"){
 ui.checkbox(&mut k.p.multi,"Edit several frames");
 if k.p.multi{frame_range(ui,&mut k.p.first,&mut k.p.last,count);ui.weak("Shared layers change once across all frames.");}}
 let edited=old!=k.p||old_wiggle!=self.animated_brush;
 if tool=="letter" && old.text.body!=k.p.text.body && k.p.text.body.trim().is_empty(){
     // Blanking an editor invalidates any in-flight nonempty text preview.
     k.generation+=1;k.requested=false;k.automatic=false;k.preview=None;k.origin=None;
     k.direct.changed=false;self.dirty=true;
     k.error=if k.p.existing{"Enter text or delete the layer to remove it.".into()}else{String::new()};
 }
 let geometry=match tool{
 "warp"=>old.warp!=k.p.warp,
 "adjust"=>old.fx.kind==k.p.fx.kind && edited,
 "letter"=>old.text!=k.p.text && !k.p.text.body.trim().is_empty(),
 "gradient"|"shapes"=>edited&&k.path.len()==2,
 _=>false};
 if tool=="adjust" && old.fx.kind!=k.p.fx.kind{k.direct.source=None;}
 if edited{
    let current=match tool{"selectarea"=>Some((2,k.p.mode)),"warp"=>Some((3,k.p.mode)),"adjust"=>Some((4,k.p.fx.kind)),"shapes"=>Some((1,k.p.shape)),_=>None};
    if let Some((cat,i))=current{self.ws.prefs.tools.last[cat]=i;k.shelf.active=SHELVES[cat][i];}
 }
 if geometry || guides!=k.assist{
     if k.direct.begin.is_none(){k.direct.begin=Some((old,k.path.clone(),guides));}
     if geometry{k.changed();}else{k.direct.changed=true;}
 }
 if k.confirm || special&&!matches!(tool,"times"|"assistpaint"|"canvasedit"|"letter"|"selectarea"){
 ui.separator();if k.confirm{ui.label("Replace this layer in this frame with pixels? Text, placement and motion will become static.");
 ui.horizontal(|ui|{if ui.button("Rasterize").clicked(){command=Some("rasterize")}if ui.button("Keep editable").clicked(){k.confirm=false}});}
 else if ui.button("Rasterize current pose…").clicked(){command=Some("rasterize")}}
 if !k.error.is_empty(){ui.colored_label(c.accent,&k.error);}
 });
 if bar{return;}
 ui.separator();ui.horizontal(|ui|{
 if tool=="canvasedit"{
 if primary(ui,c,"Change canvas",true){command=Some("artapply");}
 }else{
 if ui.button("Undo").on_hover_text(self.ws.hint("undo")).clicked(){command=Some("undo");}
 if ui.button("Redo").on_hover_text(self.ws.hint("redo")).clicked(){command=Some("redo");}
 if self.kit.direct.source.is_some(){
 let compare=ui.button("Before").on_hover_text("Hold to compare").is_pointer_button_down_on();
 if compare!=self.kit.direct.compare {self.kit.direct.compare=compare;self.dirty=true;}
 }
 if matches!(tool,"warp"|"adjust") && ui.button("Reset").clicked(){command=Some("artreset");}
 }
 });
 });});
        self.guard(ctx, area.response.rect, false);
        if finish {
            if let Err(e) = self.end_selection() {
                self.status = e
            }
        }
        if close {
            self.stop_tool()
        } else if let Some(key) = command {
            self.run(key, ctx)
        }
    }
}

fn harmonies(c: [u8; 3]) -> Vec<[u8; 3]> {
    let [r, g, b] = c.map(|v| v as f32 / 255.);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0. {
        0.
    } else if max == r {
        (g - b) / d
    } else if max == g {
        2. + (b - r) / d
    } else {
        4. + (r - g) / d
    };
    [0., -0.5, 0.5, 2., 4., 3.]
        .map(|q| {
            [5., 3., 1.].map(|v| {
                let t = (v + h + q).rem_euclid(6.);
                ((max - d * t.min(4. - t).clamp(0., 1.)) * 255.).round() as u8
            })
        })
        .to_vec()
}
fn swatch_line(ui: &mut Ui, colors: &[[u8; 3]], ink: &mut [f32; 3]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for &c in colors {
            if ui
                .add_sized([28., 28.], Button::new("").fill(rgb(c)))
                .on_hover_text(format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]))
                .clicked()
            {
                *ink = c.map(|v| v as f32 / 255.)
            }
        }
    });
}
impl App {
    fn reference_window(&mut self, ctx: &Context) {
        let Some(r) = &mut self.kit.reference else {
            return;
        };
        let mut open = true;
        let win = egui::Window::new("Reference")
            .open(&mut open)
            .default_pos(pos2(ctx.content_rect().right() - 360., 108.))
            .default_width(312.)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::Slider::new(&mut r.zoom, 0.2..=8.).text("Zoom"));
                    if ui.button("Fit").clicked() {
                        r.zoom = 1.;
                        r.pan = Vec2::ZERO
                    }
                });
                let (rect, response) =
                    ui.allocate_exact_size(vec2(310., 232.), Sense::click_and_drag());
                if response.dragged() {
                    r.pan += response.drag_delta()
                }
                let size = vec2(r.image.w as f32, r.image.h as f32);
                let scale = (rect.width() / size.x).min(rect.height() / size.y) * r.zoom;
                let dst = Rect::from_center_size(rect.center() + r.pan, size * scale);
                ui.painter_at(rect)
                    .image(r.tex.id(), dst, UV, Color32::WHITE);
                if response.clicked()
                    && let Some(q) = response.interact_pointer_pos().filter(|q| dst.contains(*q))
                {
                    let p = (q - dst.min) / scale;
                    let i = 4
                        * ((p.y as u32).min(r.image.h - 1) * r.image.w
                            + (p.x as u32).min(r.image.w - 1)) as usize;
                    self.ink.color = std::array::from_fn(|k| r.image.rgba[i + k] as f32 / 255.)
                }
                ui.weak("Click to sample   ·   Drag to pan");
                swatch_line(ui, &r.palette, &mut self.ink.color);
                if ui.button("Add colors to recent").clicked() {
                    self.ws.prefs.opt.colors.splice(0..0, r.palette.clone());
                    self.ws.prefs.opt.colors.truncate(12)
                }
            });
        if let Some(w) = win {
            self.guard(ctx, w.response.rect, false)
        }
        if !open {
            self.kit.reference = None
        }
    }
    pub(super) fn paint_overlays(&mut self, ctx: &Context, p: &egui::Painter, v: view::View) {
        if self.kit.p.tool=="vector"{self.vector_overlay(p,v);} if self.kit.next && !self.play && self.shown_frame + 1 < self.doc.authored_count() {
            let i = self.shown_frame + 1;
            let rev = self.doc.revision_number();
            if self
                .kit
                .ghost
                .as_ref()
                .is_none_or(|s| s.0 != i || s.1 != rev)
            {
                self.kit.ghost = Some((i, rev, self.frame_texture(ctx, i, false, 384)))
            }
            v.image(
                p,
                self.kit.ghost.as_ref().unwrap().2.id(),
                Color32::from_rgba_unmultiplied(255, 137, 108, 76),
            );
        }
        let c = self.ws.colors.accent;
        let [w, h] = [v.size.x, v.size.y];
        let k = &mut self.kit;
        let segment = |a, b, col| {
            p.line_segment([v.screen(a), v.screen(b)], Stroke::new(1.25, col));
        };
        let handle = |q| {
            p.circle_filled(v.screen(q), 6., Color32::WHITE);
            p.circle_stroke(
                v.screen(q),
                6.,
                Stroke::new(2., Color32::from_rgb(45, 70, 96)),
            );
        };
        let g = &k.assist;
        if g.show {
            let guide = Color32::from_rgba_unmultiplied(53, 160, 255, 153);
            if g.grid {
                for x in (0..w as usize).step_by(g.step.max(4) as usize) {
                    segment([x as f32, 0.], [x as f32, h], guide)
                }
                for y in (0..h as usize).step_by(g.step.max(4) as usize) {
                    segment([0., y as f32], [w, y as f32], guide)
                }
            }
            if matches!(g.sym, 1 | 3) {
                segment([0., h / 2.], [w, h / 2.], guide)
            }
            if matches!(g.sym, 2 | 3) {
                segment([w / 2., 0.], [w / 2., h], guide)
            }
            if g.sym == 4 {
                for q in art::symmetry([w, h / 2.], [w / 2., h / 2.], 4, g.rays) {
                    segment([w / 2., h / 2.], q, guide)
                }
            }
            if g.persp > 0 {
                let [center, rot] = g.horizon();
                let dir = times_pt(sub(rot, center), 64.);
                segment(
                    sub(center, dir),
                    add(center, dir),
                    Color32::from_rgb(36, 123, 213),
                );
                if k.p.tool == "assistpaint" {
                    handle(rot);
                    let label = v.screen(rot) + vec2(0., -20.);
                    p.rect_filled(
                        Rect::from_center_size(label, vec2(48., 20.)),
                        5.,
                        self.ws.colors.panel,
                    );
                    p.text(label, Align2::CENTER_CENTER, "Angle", semi(12.), c);
                }
            }
            for (n, &q) in g.vanish.iter().take(g.persp).enumerate() {
                let density = g.density.max(2);
                for i in 0..=density {
                    let t = i as f32 / density as f32;
                    for end in [[t * w, 0.], [t * w, h], [0., t * h], [w, t * h]] {
                        let end = if g.persp == 1 {
                            add(q, turn(sub(end, q), bearing(g.vanish[0], g.vanish[1])))
                        } else {
                            end
                        };
                        segment(q, end, guide)
                    }
                }
                if k.p.tool == "assistpaint" {
                    handle(q);
                    let at = v.screen(q) + vec2(0., -21.);
                    p.rect_filled(
                        Rect::from_center_size(at, vec2(46., 20.)),
                        6.,
                        self.ws.colors.panel,
                    );
                    p.text(
                        at,
                        Align2::CENTER_CENTER,
                        format!("VP {}", n + 1),
                        semi(12.),
                        c,
                    );
                }
            }
        }
        if !k.hide
            && !(k.p.tool == "warp" && k.drag.is_some())
            && let Some(m) = &k.mask
        {
            if k.mask_tex.is_none() {
                k.direct.edges.clear();
                let mut bytes = vec![0u8; m.data.len() * 4];
                let width = m.w as usize;
                for (i, &a) in m.data.iter().enumerate() {
                    let x = i % width;
                    let y = i / width;
                    let edge = a >= 128
                        && (x == 0
                            || x + 1 == width
                            || y == 0
                            || y + 1 == m.h as usize
                            || m.data[i - 1] < 128
                            || m.data[i + 1] < 128
                            || m.data[i - width] < 128
                            || m.data[i + width] < 128);
                    let px = if edge {
                        if k.direct.edges.len() < 50000 {
                            k.direct.edges.push(i);
                        }
                        if (x + y) % 10 < 5 {
                            [255; 4]
                        } else {
                            [22, 26, 33, 255]
                        }
                    } else {
                        [
                            38,
                            149,
                            245,
                            if k.overlay {
                                ((a as u16 * k.direct.tint as u16) / 100) as u8
                            } else {
                                0
                            },
                        ]
                    };
                    bytes[i * 4..i * 4 + 4].copy_from_slice(&px)
                }
                k.mask_tex = Some(ctx.load_texture(
                    "Selection",
                    egui::ColorImage::from_rgba_unmultiplied([width, m.h as usize], &bytes),
                    egui::TextureOptions::NEAREST,
                ));
            }
            v.image(p, k.mask_tex.as_ref().unwrap().id(), Color32::WHITE);
            if !self.ws.prefs.reduce && !self.ws.prefs.opt.no_fx {
                ctx.request_repaint_after(Duration::from_millis(110));
                k.direct.phase = (ctx.input(|i| i.time) * 9.) as usize;
                let width = m.w as usize;
                for &i in k
                    .direct
                    .edges
                    .iter()
                    .step_by((k.direct.edges.len() / 10000).max(1))
                {
                    let (x, y) = (i % width, i / width);
                    let a = v.screen([x as f32 + 0.5, y as f32 + 0.5]);
                    if v.rect.contains(a) {
                        p.rect_filled(
                            Rect::from_center_size(a, Vec2::splat(v.scale.max(1.6))),
                            0.,
                            if (x + y + k.direct.phase) % 12 < 6 {
                                Color32::WHITE
                            } else {
                                Color32::BLACK
                            },
                        );
                    }
                }
            }
        }
        let box_overlay = |pts: [Pt; 4]| {
            for (a, b) in [(0, 1), (1, 3), (3, 2), (2, 0)] {
                p.line_segment(
                    [v.screen(pts[a]), v.screen(pts[b])],
                    Stroke::new(2.5, Color32::from_black_alpha(132)),
                );
                segment(pts[a], pts[b], Color32::WHITE);
            }
            let handles = box_handles(pts, v.scale);
            segment(
                mid(pts[0], pts[1]),
                handles[4],
                Color32::from_rgb(48, 137, 226),
            );
            for a in handles {
                handle(a);
            }
            p.circle_filled(v.screen(handles[4]), 3., Color32::from_rgb(48, 137, 226));
        };
        if k.p.tool == "letter" && !k.p.text.body.is_empty() {
            box_overlay(type_box(&k.p.text));
        }
        if k.drag.is_some() {
            if k.direct.snap[0] {
                segment([w / 2., -h], [w / 2., h * 2.], c);
            }
            if k.direct.snap[1] {
                segment([-w, h / 2.], [w * 2., h / 2.], c);
            }
        }
        if k.p.tool == "warp" {
            let t = &k.p.warp;
            let mut pts = t.nodes.clone();
            let n = t.mesh.max(1);
            if pts.is_empty() {
                let [[x, y], [u, z]] = t.rect;
                pts = vec![[x, y], [u, y], [x, z], [u, z]]
            }
            for (i, &q) in pts.iter().enumerate() {
                let a = t.map(q, false);
                if i % (n + 1) < n {
                    segment(a, t.map(pts[i + 1], false), c)
                }
                if i / (n + 1) < n {
                    segment(a, t.map(pts[i + n + 1], false), c)
                }
                if t.mesh > 0 {
                    handle(a)
                }
            }
            if t.mesh == 0 {
                box_overlay(corners(t.rect).map(|p| t.map(p, false)));
            }
        }
        if let (Some(a), Some(b)) = (k.path.first().map(pt), k.path.last().map(pt)) {
            match k.p.tool {
                "selectarea" => {
                    let line = match k.p.mode {
                        1 | 2 => art::shape_path(if k.p.mode == 1 { 1 } else { 3 }, a, b, 0., 4),
                        _ => k.path.iter().map(pt).collect(),
                    };
                    for ab in line.windows(2) {
                        segment(ab[0], ab[1], c)
                    }
                    if k.p.mode == 3 {
                        handle(a)
                    }
                }
                "gradient" | "shapes" => {
                    if k.p.tool == "gradient" {
                        segment(a, b, c)
                    }
                    handle(a);
                    handle(b);
                    handle([(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5])
                }
                _ => (),
            }
        }
        if k.p.tool == "liquify"
            && let Some(pos) = ctx.pointer_hover_pos().filter(|p| v.contains(*p))
        {
            p.circle_stroke(pos, k.p.radius * v.scale, Stroke::new(1.5, c));
        }
    }
}
