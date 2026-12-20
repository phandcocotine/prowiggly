// Workflow checks drive the native pointer mapper, including presses on the surround.
fn editor_view() -> view::View {
    view::View {
        rect: Rect::from_min_size(Pos2::ZERO, vec2(1050., 720.)),
        size: vec2(256., 192.),
        origin: pos2(579., 318.),
        scale: 1.73,
        degrees: 31.,
        flip: true,
    }
}
fn tool_input(a: &mut App, ctx: &Context, points: &[(Pt, Option<bool>)], mods: egui::Modifiers) {
    let v = editor_view();
    let mut raw = egui::RawInput {
        screen_rect: Some(v.rect),
        ..Default::default()
    };
    for &(pt, pressed) in points {
        let pos = v.screen(pt);
        if let Some(pressed) = pressed {
            raw.events.push(Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: mods,
            });
        } else {
            raw.events.push(Event::PointerMoved(pos));
        }
    }
    let _ = ctx.run_ui(raw, |ui| {
        let input = a.brush_input(ui);
        assert!(a.tool_events(ui, v, false, &input));
        a.commit_boundary(ctx);
    });
}
fn drag_tool(a: &mut App, ctx: &Context, from: Pt, to: Pt) {
    tool_input(
        a,
        ctx,
        &[(from, Some(true)), (mid(from, to), None), (to, Some(false))],
        Default::default(),
    );
    resolve_edit(a, ctx);
}
fn workspace_art() -> App {
    let mut a = app();
    a.doc = Document::new(256, 192);
    a.select(1);
    a
}
#[test]
fn shelf_wheel_loadouts_and_shortcuts() {
    let mut a = workspace_art();
    let ctx = Context::default();
    for (g, ids) in SHELVES.iter().enumerate() {
        for (i, &id) in ids.iter().enumerate() {
            assert_eq!(shelf_index(id), Some((g, i)));
            assert!(cmd(id).assignable());
        }
    }
    for (key, id) in [
        ("Q", "quick"),
        ("R", "load"),
        ("T", "toolwheel"),
        ("Shift+T", "toolbox"),
        ("F6", "timeline"),
    ] {
        assert_eq!(a.ws.prefs.opt.keys.lookup(key, false).unwrap().id, id);
    }
    a.run("toolbox", &ctx);
    assert!(a.ws.prefs.tools.expanded);
    a.run("art1_3", &ctx);
    assert_eq!(a.kit.p.shape, 3);
    assert!(!a.ws.prefs.tools.expanded);
    a.run("toolwheel", &ctx);
    a.wheel_key(&ctx, Key::Num3);
    a.wheel_key(&ctx, Key::Num5);
    assert_eq!(a.kit.p.tool, "selectarea");
    assert_eq!(a.kit.p.mode, 4);
    a.run("toolwheel", &ctx);
    a.wheel_key(&ctx, Key::Escape);
    assert!(a.kit.shelf.wheel.is_none());
    let s = &mut a.ws.prefs.tools;
    s.flat = true;
    s.docked = false;
    s.pin = true;
    s.pos = Some([23., 90.]);
    s.sets.push(Loadout {
        name: "Color pass".into(),
        ids: vec!["gradient".into(), "bucket".into()],
    });
    s.sets[0].ids.swap(0, 1);
    s.favorites.swap(0, 1);
    let file = std::env::temp_dir().join(format!("shelf-{}.json", std::process::id()));
    a.ws.prefs.write(&file).unwrap();
    a.ws.prefs = Prefs::read(&file).unwrap();
    assert_eq!(a.ws.prefs.tools.items(10), ["bucket", "gradient"]);
    assert_eq!(a.ws.prefs.tools.last[1], 3);
    assert_eq!(a.ws.prefs.tools.last[2], 4);
    assert_eq!(a.ws.prefs.tools.recent[0], "art2_4");
    a.run("toolwheel", &ctx);
    a.wheel_key(&ctx, Key::Enter);
    assert!(a.erase);
}
#[test]
fn select_add_subtract_paint_copy_transform_clear() {
    let mut a = workspace_art();
    let ctx = Context::default();
    a.run("art2_1", &ctx);
    drag_tool(&mut a, &ctx, [15., 30.], [115., 154.]);
    for (shift, x) in [(true, 112.), (false, 100.)] {
        tool_input(
            &mut a,
            &ctx,
            &[([x, 60.], Some(true)), ([133., 115.], Some(false))],
            egui::Modifiers {
                shift,
                ctrl: !shift,
                ..Default::default()
            },
        );
        assert_eq!(a.kit.mask.as_ref().unwrap().at(123, 95) > 0., shift);
    }
    let selection = a.kit.mask.clone().unwrap();
    tool_input(
        &mut a,
        &ctx,
        &[([20., 37.], Some(true)), ([95., 100.], None)],
        Default::default(),
    );
    a.run("cancel", &ctx);
    assert!(Arc::ptr_eq(&selection, a.kit.mask.as_ref().unwrap()));
    a.run("erase", &ctx);
    a.run("brush", &ctx);
    let recipe = a.selected_recipe();
    a.doc
        .paint_recipe(
            1,
            vec![dot([40., 80.], 0), dot([225., 80.], 20)],
            a.ink,
            recipe,
            45,
            false,
            None,
            0.,
        )
        .unwrap();
    let s = a.doc.pixels(1, 0).unwrap();
    assert!(s.get(55, 80)[3] > 0);
    assert_eq!(s.get(158, 80)[3], 0);
    a.run("copyarea", &ctx);
    a.run("warp", &ctx);
    a.kit.direct.suppress = false;
    drag_tool(&mut a, &ctx, [50., 90.], [117., 90.]);
    assert!(a.kit.mask.as_ref().unwrap().at(133, 80) > 0.);
    a.history(false);
    assert_eq!(a.kit.mask.as_ref().unwrap().at(133, 80), 0.);
    a.history(true);
    assert!(a.kit.mask.as_ref().unwrap().at(133, 80) > 0.);
    a.run("deselect", &ctx);
    assert!(a.kit.mask.is_none());
    assert!(a.kit.clipboard.is_some());
}
#[test]
fn surround_affine_perspective_mesh_and_no_paint() {
    for id in ["warp", "art3_1", "art3_2"] {
        let mut a = workspace_art();
        let ctx = Context::default();
        a.run(id, &ctx);
        a.kit.p.warp.offset = [30., 0.];
        let v = editor_view();
        let corner = [286., 192.];
        let end = [304., 212.];
        assert!(!v.contains(v.screen(corner)));
        assert!(v.rect.contains(v.screen(corner)));
        drag_tool(&mut a, &ctx, corner, end);
        let w = &a.kit.p.warp;
        if w.mesh > 0 {
            assert!(art::dist(w.map(*w.nodes.last().unwrap(), false), end) < 0.01);
        } else {
            assert!(w.scale[0] > 1.05);
        }
        assert!(a.pointer.is_empty());
        assert_eq!(a.doc.history_span(), [1, 0]);
        let rev = a.doc.content_id();
        drag_tool(&mut a, &ctx, [120., 90.], [164., 85.]);
        assert_ne!(a.doc.content_id(), rev);
        a.history(false);
        assert_eq!(a.doc.content_id(), rev);
        a.history(true);
        assert_eq!(a.doc.history_span(), [2, 0]);
    }
}
#[test]
fn guide_drag_horizon_and_save() {
    let mut a = workspace_art();
    let ctx = Context::default();
    let original = a.doc.render(0, false);
    a.run("art5_4", &ctx);
    let q = a.kit.assist.vanish[1];
    drag_tool(&mut a, &ctx, q, [285., 54.]);
    drag_tool(&mut a, &ctx, [285., 54.], [314., 65.]);
    assert!(art::dist(a.kit.assist.vanish[1], [314., 65.]) < 0.01);
    let c = a.kit.assist.horizon()[0];
    drag_tool(&mut a, &ctx, c, add(c, [0., 24.]));
    assert!((a.kit.assist.vanish[1][1] - 89.).abs() < 0.01);
    let rot = a.kit.assist.horizon()[1];
    drag_tool(&mut a, &ctx, rot, add(rot, [0., 40.]));
    let g = a.kit.assist.clone();
    assert!(g.vanish[1][1] > 90.);
    a.history(false);
    assert_ne!(a.kit.assist, g);
    a.history(true);
    assert_eq!(a.kit.assist, g);
    let path = std::env::temp_dir().join(format!("guides-{}.pwg", std::process::id()));
    files::save_sheet(&path, &a.doc, &a.notes.data, 0, || Ok(())).unwrap();
    let (d, s, _) = files::open_sheet(&path).unwrap();
    assert_eq!(s.guides, Some(g.clone()));
    assert_eq!(d.render(0, false), original);
    a.notes = annotations::Overlay::from_sheet(s);
    a.reset_canvas();
    assert_eq!(a.kit.assist, g);
}

#[test]
fn text_place_resize_rotate_and_reselect() {
    let mut a = workspace_art();
    let ctx = Context::default();
    a.run("letter", &ctx);
    drag_tool(&mut a, &ctx, [65., 50.], [65., 50.]);
    assert_eq!(a.doc.content_id(), 0);
    a.kit.p.text.body = "Wave".into();
    a.kit.p.text.size = 23.;
    a.kit.changed();
    a.commit_boundary(&ctx);
    resolve_edit(&mut a, &ctx);
    let id = a.layer;
    let family = a.kit.p.text.family.clone();
    assert_eq!(a.doc.history_span(), [1, 0]);
    let pts = type_box(&a.kit.p.text);
    drag_tool(&mut a, &ctx, pts[3], add(pts[3], [32., 18.]));
    assert!(a.kit.p.text.scale > 1.1);
    let p = box_handles(type_box(&a.kit.p.text), editor_view().scale)[4];
    drag_tool(&mut a, &ctx, p, add(p, [27., 3.]));
    assert!(a.kit.p.text.angle.abs() > 10.);
    let pts = type_box(&a.kit.p.text);
    let c = mid(pts[0], pts[3]);
    drag_tool(&mut a, &ctx, c, add(c, [7., 21.]));
    assert_eq!(a.doc.history_span(), [4, 0]);
    assert_eq!(id, a.layer);
    a.run("brush", &ctx);
    a.select(1);
    a.run("letter", &ctx);
    drag_tool(&mut a, &ctx, add(c, [7., 21.]), add(c, [7., 21.]));
    assert_eq!(a.layer, id);
    assert_eq!(a.kit.p.text.family, family);
    assert!(a.kit.p.existing);
    a.history(false);
    assert!(a.kit.p.text.angle.abs() > 10.);
}
#[test]
fn continuous_edit_cancel_latest_and_switch() {
    let mut a = workspace_art();
    let ctx = Context::default();
    a.run("gradient", &ctx);
    drag_tool(&mut a, &ctx, [30., 90.], [180., 90.]);
    let start = a.doc.render(0, false);
    assert_eq!(a.doc.history_span(), [1, 0]);
    a.run("art4_5", &ctx);
    a.kit.begin_interaction();
    for x in 1..=10 {
        a.kit.p.fx.v[0] = x as f32 / 10.;
        a.kit.changed();
        a.preview_job(&ctx);
    }
    a.run("cancel", &ctx);
    resolve_edit(&mut a, &ctx);
    assert!(a.kit.display().is_none());
    assert_eq!(a.doc.render(0, false), start);
    assert_eq!(a.doc.history_span(), [1, 0]);
    a.kit.begin_interaction();
    for x in 1..=12 {
        a.kit.p.fx.v[0] = x as f32 / 10.;
        a.kit.changed();
        a.preview_job(&ctx);
    }
    a.run("liquify", &ctx);
    assert_ne!(a.doc.render(0, false), start);
    assert_eq!(a.doc.history_span(), [2, 0]);
    a.kit.direct.suppress = false;
    drag_tool(&mut a, &ctx, [62., 72.], [110., 98.]);
    assert_eq!(a.doc.history_span(), [3, 0]);
    drag_tool(&mut a, &ctx, [90., 130.], [122., 110.]);
    assert_eq!(a.doc.history_span(), [4, 0]);
    a.run("undo", &ctx);
    assert_eq!(a.doc.history_span(), [3, 1]);
    a.run("redo", &ctx);
    assert_eq!(a.doc.history_span(), [4, 0]);
}

#[test]
fn live_edit_boundary_one_revision_and_scope_switch() {
    let mut a = workspace_art();
    let ctx = Context::default();
    let other = a.doc.add_layer(LayerKind::Raster).unwrap();
    a.run("gradient", &ctx);
    drag_tool(&mut a, &ctx, [27., 52.], [147., 57.]);
    a.run("art4_5", &ctx);
    let before = a.doc.content_id();
    let count = a.doc.history_span()[0];
    a.kit.begin_interaction();
    for n in 0..=6 {
        let mut input = egui::RawInput::default();
        if n == 0 || n == 6 {
            input.events.push(Event::PointerButton {
                pos: pos2(25., 92.),
                button: egui::PointerButton::Primary,
                pressed: n == 0,
                modifiers: Default::default(),
            });
        }
        let _ = ctx.run_ui(input, |_| {
            a.kit.p.fx.v[0] = n as f32 / 4.;
            a.kit.changed();
            a.commit_boundary(&ctx);
            a.preview_job(&ctx);
        });
        if n < 6 {
            assert_eq!(a.doc.content_id(), before);
        }
    }
    resolve_edit(&mut a, &ctx);
    assert_eq!(a.doc.history_span()[0], count + 1);
    let first = a.doc.content_id();
    a.kit.p.fx.v[0] = 2.;
    a.kit.changed();
    a.preview_job(&ctx);
    a.select(other);
    assert_ne!(a.doc.content_id(), first);
    assert_eq!(a.layer, other);
    assert!(a.doc.pixels(other, 0).unwrap().px.iter().all(|p| p[3] == 0));
    a.history(false);
    assert_eq!(a.doc.content_id(), first);
    a.history(false);
    assert_eq!(a.doc.content_id(), before);
}

#[test]
fn vector_gestures_save_and_cancel() {
    let mut a = workspace_art();
    let ctx = Context::default();
    a.run("vrect", &ctx);
    let id = a.layer;
    drag_tool(&mut a, &ctx, [75., 20.], [201., 140.]);
    let sc = a.doc.scene(id).unwrap().clone();
    assert_eq!(sc.items.len(), 1);
    assert!(sc.items[0].paths[0].closed);
    let c = &sc.items[0].paths[0];
    assert!((c.nodes[2].p[0] - 201.).abs() < 0.1);
    assert!((c.nodes[2].p[1] - 140.).abs() < 0.1);
    a.run("vnode", &ctx);
    drag_tool(&mut a, &ctx, [75., 20.], [-22., 25.]);
    let n = a.doc.scene(id).unwrap().items[0].paths[0].nodes[0].p;
    assert!((n[0] + 22.).abs() < 0.1, "{n:?}");
    a.run("undo", &ctx);
    assert_eq!(a.doc.scene(id).unwrap(), &sc);
    a.run("redo", &ctx);
    let before = a.doc.content_id();
    tool_input(
        &mut a,
        &ctx,
        &[([-22., 25.], Some(true)), ([-44., 24.], None)],
        Default::default(),
    );
    assert!(a.kit.display().is_some());
    a.run("cancel", &ctx);
    assert!(a.kit.display().is_none());
    assert_eq!(a.doc.content_id(), before);
    tool_input(
        &mut a,
        &ctx,
        &[([-44., 24.], Some(false))],
        Default::default(),
    );
    a.run("vpen", &ctx);
    drag_tool(&mut a, &ctx, [90., 70.], [99., 79.]);
    drag_tool(&mut a, &ctx, [130., 80.], [150., 100.]);
    let path = &a.doc.scene(id).unwrap().items[1].paths[0];
    assert_eq!(path.nodes.len(), 2);
    assert!(path.nodes[0].linked);
    let tmp = std::env::temp_dir().join(format!("vector-recover-{}.pwg", std::process::id()));
    files::save_sheet(&tmp, &a.doc, &a.notes.data, 0, || Ok(())).unwrap();
    let (b, _, _) = files::open_sheet(&tmp).unwrap();
    std::fs::remove_file(tmp).unwrap();
    assert_eq!(b.scene(id), a.doc.scene(id));
}
#[test]
fn svg_paths_and_safety() {
    let mut a = workspace_art();
    let id=crate::svg::import(&mut a.doc,r#"<svg xmlns="http://www.w3.org/2000/svg" width="256" height="192"><defs><linearGradient id="g"><stop stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><g transform="translate(7,6)"><rect width="100" height="40" fill="url(#g)"/><path d="M20,50C40 60 70 20 100 60" stroke="black" fill="none"/></g></svg>"#).unwrap();
    let scene = a.doc.scene(id).unwrap();
    assert_eq!(scene.items.len(), 2);
    assert!(scene.items[0].gradient.is_some());
    let svg = crate::svg::export(&a.doc, 0, 0, true).unwrap();
    let mut d = Document::new(256, 192);
    let id = crate::svg::import(&mut d, &svg).unwrap();
    assert_eq!(d.scene(id).unwrap().items.len(), 2);
    assert_eq!(a.doc.render(0, true), d.render(0, true));
    for x in [
        "<script/>",
        "<image href='file:///foo'/>",
        "<image href='https://example.com'/>",
        "<g onclick='foo'/>",
        "<foreignObject/>",
    ] {
        assert!(crate::svg::import(&mut d, &format!("<svg>{x}</svg>")).is_err())
    }
}

#[test]
fn hybrid_icc_clip_export_and_recovery() {
    use prowiggly_engine::{Blend, WorkingSpace::*};
    let mut a = workspace_art();
    a.doc
        .edit_pixels(1, None, |p| p.px.fill(art::color([20, 80, 150], 1.)))
        .unwrap();
    let id=crate::svg::import(&mut a.doc,r#"<svg xmlns="http://www.w3.org/2000/svg" width="256" height="192"><defs><clipPath id="c"><rect width="60" height="60"/></clipPath></defs><circle cx="60" cy="60" r="46" clip-path="url(#c)" fill="red"/></svg>"#).unwrap();
    let px = a.doc.render(0, false);
    assert!(px[(256 * 50 + 50) * 4] > 240);
    assert!(px[(256 * 50 + 70) * 4] < 50);
    let svg = crate::svg::export(&a.doc, 0, 0, true).unwrap();
    assert!(svg.contains("data:image/png"));
    let mut b = Document::new(256, 192);
    crate::svg::import(&mut b, &svg).unwrap();
    let result = b.render(0, false);
    assert!(
        px.iter()
            .zip(&result)
            .map(|(x, y)| x.abs_diff(*y) as u64)
            .sum::<u64>()
            < px.len() as u64
    );
    a.doc
        .style_many(&[id], |s| s.blend = Blend::Multiply)
        .unwrap();
    assert!(crate::svg::export(&a.doc, 0, 0, true).is_err());
    assert!(a.doc.undo());
    a.doc.change_profile(DisplayP3, true, 0).unwrap();
    let saved = a.doc.content_id();
    let tmp = std::env::temp_dir().join(format!("hybrid-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let f = tmp.join("test.pwg");
    files::save_sheet(&f, &a.doc, &a.notes.data, 0, || Ok(())).unwrap();
    files::save_sheet(&f, &a.doc, &a.notes.data, 0, || Ok(())).unwrap();
    std::fs::write(&f, b"PWGB truncated").unwrap();
    let (recovered, _, backup) = files::open_sheet(&f).unwrap();
    assert!(backup);
    assert_eq!(recovered.scene(id), a.doc.scene(id));
    assert_eq!(recovered.working_space, DisplayP3);
    let dest = tmp.join("output.png");
    let mut o = media::Options::new(&a.doc, Some(300.));
    o.kind = media::Kind::Png;
    o.space = AdobeRgb;
    media::publish(&a.doc, &o, &dest, &Default::default()).unwrap();
    let im = media::load_into(&dest, DisplayP3).unwrap();
    assert!(!im.icc.is_empty());
    assert!(im.rgba[0].abs_diff(a.doc.render(0, false)[0]) < 6);
    let profile = Path::new("C:/Windows/System32/spool/drivers/color/RSWOP.icm");
    if profile.exists() {
        a.color.set_printer(profile).unwrap();
        assert!(a.color.refresh(DisplayP3));
        assert_eq!(a.color.cube.len(), 33 * 33 * 33 * 4);
        let dest = tmp.join("sep.tiff");
        a.color.print(&a.doc, 0, true, 300., &dest).unwrap();
        let mut r = tiff::decoder::Decoder::new(std::fs::File::open(dest).unwrap()).unwrap();
        assert_eq!(r.colortype().unwrap(), tiff::ColorType::CMYK(8));
        assert_eq!(
            r.get_tag_u8_vec(tiff::tags::Tag::IccProfile).unwrap(),
            std::fs::read(profile).unwrap()
        );
    }
    assert_eq!(a.doc.content_id(), saved);
    std::fs::remove_dir_all(tmp).unwrap();
}

#[test]
fn vector_wheel_transform_gradient_and_pressure() {
    let ctx = Context::default();
    let mut a = workspace_art();
    a.run("toolwheel", &ctx);
    a.wheel_key(&ctx, Key::Num8);
    a.wheel_key(&ctx, Key::Num6);
    assert_eq!(a.kit.vec_edit.mode, 5);
    drag_tool(&mut a, &ctx, [70., 35.], [180., 121.]);
    let id = a.layer;
    let before = a.doc.scene(id).unwrap().clone();
    a.run("vmove", &ctx);
    drag_tool(&mut a, &ctx, [70., 35.], [-28., -15.]);
    let moved = a.doc.scene(id).unwrap().clone();
    assert!(moved.items[0].bounds()[0][0] < -20.);
    drag_tool(&mut a, &ctx, [-28., -15.], [-13., -12.]);
    assert!(a.doc.scene(id).unwrap().items[0].bounds()[0][0] > -18.);
    a.run("undo", &ctx);
    assert_eq!(a.doc.scene(id).unwrap(), &moved);
    a.run("undo", &ctx);
    assert_eq!(a.doc.scene(id).unwrap(), &before);
    a.run("vgrad", &ctx);
    drag_tool(&mut a, &ctx, [80., 55.], [162., 94.]);
    let g = a.doc.scene(id).unwrap().items[0].gradient.as_ref().unwrap();
    assert!((g.b[0] - 162.).abs() < 1.);
    a.run("vbrush", &ctx);
    drag_tool(&mut a, &ctx, [40., 131.], [170., 162.]);
    let sc = a.doc.scene(id).unwrap();
    assert!(sc.items[1].variable && sc.items[1].paths[0].nodes.len() >= 3);
    assert!(a.doc.edit_pixels(id, None, |_| {}).is_err());
    let mut st = a.doc.snapshot();
    st.rasterize(id, 0).unwrap();
    assert!(st.scene(id).is_none());
    assert_eq!(st.render(0, true), a.doc.render(0, true));
}

fn inspector_frame(a: &mut App, ctx: &Context, screen: Vec2, events: Vec<Event>) -> Rect {
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
        events,
        predicted_dt: 0.05,
        ..Default::default()
    };
    let canvas = Rect::from_min_max(pos2(0., 66.), pos2(screen.x, screen.y - 96.));
    let _ = ctx.run_ui(raw, |_| a.vector_panel(ctx, canvas, false, false));
    ctx.memory(|m| m.area_rect(egui::Id::unique("Vector studio")).unwrap())
}
#[test]
fn vector_inspector_sizes_follow_contents_and_window() {
    let ctx = Context::default();
    let mut a = workspace_art();
    a.initialize_fonts(&ctx);
    a.run("vrect", &ctx);
    drag_tool(&mut a, &ctx, [24., 14.], [140., 125.]);
    let id = egui::Id::unique("Vector studio");
    for (w, h, zoom) in [
        (1920., 1080., 100),
        (1366., 768., 100),
        (1920., 1080., 125),
        (1920., 1080., 150),
        (1280., 800., 150),
        (1440., 900., 200),
    ] {
        let size = vec2(w, h) * 100. / zoom as f32;
        a.ws.prefs.opt.scale = zoom;
        a.ws.prefs.left = zoom == 125 || zoom == 200;
        a.ws.prefs.reduce = zoom == 150;
        ctx.set_zoom_factor(zoom as f32 / 100.);
        ctx.global_style_mut(|s| a.ws.colors.style(s, &a.ws.prefs));
        for mode in [4, 3, 0, 1, 2, 5, 6, 7, 8, 9] {
            a.run(SHELVES[7][mode], &ctx);
            let mut r = Rect::NOTHING;
            for _ in 0..12 {
                r = inspector_frame(&mut a, &ctx, size, vec![]);
            }
            let (view, content) = ctx.data_mut(|d| {
                d.get_temp::<(Rect, Vec2)>(id.with(a.kit.vec_edit.mode).with("metrics"))
                    .unwrap()
            });
            let dim = format!("{w}x{h} {zoom}% {mode} {r:?}, body {view:?} content {content:?}");
            assert!(
                r.left() >= -1.
                    && r.top() >= 65.
                    && r.right() <= size.x + 1.
                    && r.bottom() <= size.y - 94.,
                "{dim}"
            );
            assert!(
                view.height() >= content.y.min(76.) - 1. && content.x <= view.width() + 2.,
                "{dim}"
            );
            if size.y >= 768. {
                assert!(
                    content.y <= view.height() + 2.,
                    "unexpected scrolling {dim}"
                );
            }
            if a.ws.prefs.left {
                assert!(r.center().x > size.x / 2., "{dim}");
            }
            if mode == 3 && zoom == 100 {
                assert!(view.height() > 200., "{dim}");
            }
        }
        // Return from an empty Pen layer to selected artwork for the next workspace.
        let lid = a
            .doc
            .layers
            .iter()
            .find(|l| a.doc.scene(l.id).is_some_and(|s| !s.items.is_empty()))
            .unwrap()
            .id;
        a.select(lid);
        a.kit.vec_edit.pick(0);
    }
}
#[test]
fn vector_inspector_resize_move_minimize_and_reopen() {
    let ctx = Context::default();
    let mut a = workspace_art();
    a.initialize_fonts(&ctx);
    ctx.global_style_mut(|s| {
        a.ws.colors.style(s, &a.ws.prefs);
        s.animation_time = 0.;
    });
    a.run("vbrush", &ctx);
    let content = a.doc.content_id();
    let size = vec2(1500., 900.);
    let frame = |a: &mut App, e| inspector_frame(a, &ctx, size, e);
    let drag = |a: &mut App, p: Pos2, d: Vec2| {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(a, vec![Event::PointerMoved(p)]);
        frame(a, vec![button(p, true)]);
        frame(a, vec![Event::PointerMoved(p + d * 0.5)]);
        frame(a, vec![Event::PointerMoved(p + d)]);
        frame(a, vec![button(p + d, false)]);
        frame(a, vec![])
    };
    for _ in 0..5 {
        frame(&mut a, vec![]);
    }
    let r = frame(&mut a, vec![]);
    let moved = drag(&mut a, r.left_top() + vec2(155., 20.), vec2(106., 20.));
    assert!(moved.left() > r.left() + 80., "{r:?} {moved:?}");
    let resized = drag(
        &mut a,
        moved.right_bottom() - vec2(11., 11.),
        vec2(105., 88.),
    );
    assert!(
        resized.width() > r.width() + 80. && resized.height() > r.height() + 60.,
        "{r:?} {resized:?} {:?}",
        a.ws.prefs.vector_panel
    );
    let saved = a.ws.prefs.vector_panel;
    a.ws.prefs.vector_panel.mini = true;
    for _ in 0..3 {
        frame(&mut a, vec![]);
    }
    assert!(frame(&mut a, vec![]).height() < 80.);
    a.ws.prefs.vector_panel.mini = false;
    for _ in 0..4 {
        frame(&mut a, vec![]);
    }
    assert!((frame(&mut a, vec![]).size() - resized.size()).length() < 3.);
    let file = std::env::temp_dir().join(format!("inspector-{}.json", std::process::id()));
    a.ws.prefs.write(&file).unwrap();
    assert_eq!(Prefs::read(&file).unwrap().vector_panel, saved);
    std::fs::remove_file(file).unwrap();
    assert_eq!(a.doc.content_id(), content);
}

#[test]
fn inspector_switch_from_empty_to_wiggly_pressure_stroke() {
    let mut a = workspace_art();
    let ctx = Context::default();
    a.initialize_fonts(&ctx);
    ctx.global_style_mut(|s| a.ws.colors.style(s, &a.ws.prefs));
    let size = vec2(1536., 864.);
    a.run("vbrush", &ctx);
    for _ in 0..10 {
        inspector_frame(&mut a, &ctx, size, vec![]);
    }
    let before = inspector_frame(&mut a, &ctx, size, vec![]);
    drag_tool(&mut a, &ctx, [45., 44.], [170., 116.]);
    let mut sc = a.doc.scene(a.layer).unwrap().clone();
    sc.items[0].wig = Some(Default::default());
    a.doc.set_scene(a.layer, sc).unwrap();
    let id = egui::Id::unique("Vector studio");
    let mut heights = vec![];
    for _ in 0..14 {
        heights.push(inspector_frame(&mut a, &ctx, size, vec![]).height());
    }
    let after = *heights.last().unwrap();
    assert!(after > before.height() + 140., "{before:?} {heights:?}");
    assert!(
        heights
            .iter()
            .any(|h| *h > before.height() + 5. && *h < after - 5.),
        "{heights:?}"
    );
    let (view, body) = ctx.data_mut(|d| {
        d.get_temp::<(Rect, Vec2)>(id.with(3usize).with("metrics"))
            .unwrap()
    });
    assert!(body.y <= view.height() + 2., "{view:?} {body:?}");
}
#[test]
fn contextual_inspector_grows_after_short_tool() {
    let ctx = Context::default();
    let id = egui::Id::unique("growing inspector");
    for n in [1, 1, 9, 9] {
        let _ = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 780.))),
                ..Default::default()
            },
            |_| {
                egui::Area::new(id)
                    .default_size(vec2(310., 50.))
                    .show(&ctx, |ui| {
                        ui.set_width(300.);
                        ui.heading("Tool");
                        inspector_body(ui, id, 600., false, false, |ui| {
                            for _ in 0..n {
                                ui.allocate_space(vec2(220., 36.));
                            }
                        });
                    });
            },
        );
    }
    let (view, body) = ctx.data_mut(|d| d.get_temp::<(Rect, Vec2)>(id.with("metrics")).unwrap());
    assert!(
        view.height() >= 320. && body.y <= view.height() + 2.,
        "{view:?} {body:?}"
    );
}
