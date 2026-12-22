use super::*;
include!("workflow_tests.rs");
include!("exchange_tests.rs");
fn app() -> App {
    let mut a = App::new("unused.pwg".into(), "cpu".into(), None, None, None);
    a.ws.stored = None;
    a.ws.prefs = Prefs::default();
    a
}
fn raw(k: Key, m: egui::Modifiers, repeat: bool) -> egui::RawInput {
    let mut r = egui::RawInput::default();
    r.focused = true;
    r.events.push(Event::Key {
        key: k,
        physical_key: Some(k),
        pressed: true,
        modifiers: m,
        repeat,
    });
    r
}
fn hit(a: &mut App, key: Key, m: egui::Modifiers) {
    a.keys_input(&Context::default(), &mut raw(key, m, false))
}
#[test]
fn paper_and_pictures_preserve_the_editable_document() {
    let mut a = app();
    let ctx = Context::default();
    a.run("paper", &ctx);
    assert!(a.ws.ctrl.sheet == Some(SheetUi::Paper));
    a.ws.close_sheet();
    a.doc.set_paper(prowiggly_engine::Paper::Kraft).unwrap();
    let id = a.doc.content_id();
    let file = std::env::temp_dir().join(format!("pw-paper-{}.png", std::process::id()));
    let opt = media::Options::still(&a.doc, None);
    a.ws.publish.start(&a.doc, opt.clone(), ExportTarget::File(file.clone()), &ctx).unwrap();
    assert!(a.ws.publish.start(&a.doc, opt, ExportTarget::File(file.clone()), &ctx).is_err());
    assert_eq!(a.doc.content_id(),id);
    assert!(a.doc.undo());
    a.ws.publish.job.take().unwrap().result.recv_timeout(std::time::Duration::from_secs(15)).unwrap().unwrap();
    let image = image::open(&file).unwrap().to_rgba8();
    let pixels = image.get_pixel(0,0).0;
    assert_eq!(pixels[3],255);
    assert!(pixels[0] > pixels[2]);
    std::fs::remove_file(file).unwrap();
    assert!(a.doc.redo());
    assert_eq!(a.doc.content_id(),id);
}
#[test]
fn action_contracts() {
    let map = Keymap::default();
    let mut ids = std::collections::HashSet::new();
    for a in ACTIONS {
        assert!(ids.insert(a.id));
        assert!(a.icon < 40 && !a.detail.is_empty() && !a.title.is_empty());
        assert!(map.conflicts(a, &map.keys(a)).is_empty(), "{}", a.id);
        for s in a.keys {
            assert!(valid_key(s) || a.id == "cancel", "{s}");
            assert_eq!(map.lookup(s, a.scope == "note").unwrap().id, a.id);
            assert!(score(a, &map, s).is_some())
        }
    }
    assert!(map.lookup("S", false).is_none());
    for key in [
        "Alt+F4",
        "Alt+Tab",
        "Ctrl+Shift+Escape",
        "Ctrl+Alt+Delete",
        "Shift+Tab",
        "SuperLeft",
        "Escape",
        "foo",
    ] {
        assert!(!valid_key(key), "{key}")
    }
    eprintln!("{} stable actions, unique context bindings", ids.len());
}
#[test]
fn keyboard_dispatch_and_contexts() {
    let mut a = app();
    let m = egui::Modifiers::NONE;
    hit(&mut a, Key::E, m);
    assert!(a.erase);
    hit(&mut a, Key::B, m);
    assert!(!a.erase);
    let old = a.ink;
    hit(&mut a, Key::OpenBracket, egui::Modifiers::SHIFT);
    assert!(a.ink.opacity < old.opacity);
    assert_eq!(old.radius, a.ink.radius);
    hit(&mut a, Key::N, m);
    hit(&mut a, Key::M, egui::Modifiers::SHIFT);
    assert_eq!(a.notes.kind, Kind::Angle);
    hit(&mut a, Key::E, m);
    assert!(a.notes.eraser && !a.erase);
    hit(&mut a, Key::N, m);
    hit(&mut a, Key::Space, egui::Modifiers::SHIFT);
    assert!(a.play);
    hit(&mut a, Key::F5, m);
    assert!(!a.play);
    a.keys_input(&Context::default(), &mut raw(Key::W, m, true));
    assert!(a.live_wiggle);
    hit(&mut a, Key::F1, m);
    assert_eq!(a.ws.ctrl.sheet, Some(SheetUi::Guide));
    hit(&mut a, Key::E, m);
    assert!(!a.erase);
}
#[test]
fn recording_conflicts_and_shared_hints() {
    let mut a = app();
    let k = &mut a.ws.prefs.opt.keys;
    let before = k.clone();
    assert!(
        k.assign(cmd("live"), vec!["E".into()], false)
            .unwrap_err()
            .contains("Painting")
    );
    assert_eq!(k, &before);
    k.assign(cmd("live"), vec!["E".into(), "F2".into()], true)
        .unwrap();
    assert!(k.keys(cmd("erase")).is_empty() && k.keys(cmd("rub")).is_empty());
    assert!(!k.lookup("W", false).is_some());
    assert_eq!(a.ws.hint("live"), "Live wiggle · E / F2");
    assert_eq!(score(cmd("live"), &a.ws.prefs.opt.keys, "f2"), Some(0));
    hit(&mut a, Key::F2, egui::Modifiers::NONE);
    assert!(!a.live_wiggle);
    a.ws.ctrl.selected = "live".into();
    a.ws.ctrl.capture = true;
    hit(&mut a, Key::E, egui::Modifiers::CTRL);
    assert_eq!(
        a.ws.ctrl.conflict.as_ref().unwrap().last().unwrap(),
        "Ctrl+E"
    );
}
#[test]
fn text_focus_navigation_and_modal_guards() {
    let mut a = app();
    let ctx = Context::default();
    let mut s = String::new();
    for _ in 0..2 {
        let _ = ctx.run_ui(Default::default(), |ui| {
            ui.text_edit_singleline(&mut s).request_focus()
        });
    }
    assert!(ctx.text_edit_focused());
    for key in [Key::N, Key::W, Key::E, Key::Tab] {
        let mut r = raw(key, egui::Modifiers::NONE, false);
        a.keys_input(&ctx, &mut r);
        assert!(!r.events.is_empty());
    }
    assert!(!a.erase && !a.notes.active && !a.ws.focus && a.live_wiggle);
    let ctx = Context::default();
    a.ws.ctrl.canvas = false;
    let _ = ctx.run_ui(Default::default(), |ui| ui.button("Panel").request_focus());
    let mut r = raw(Key::Tab, egui::Modifiers::NONE, false);
    a.keys_input(&ctx, &mut r);
    assert!(!r.events.is_empty() && !a.ws.focus);
}
#[test]
fn temporary_tools_restore_on_release_and_blur() {
    let mut a = app();
    let ctx = Context::default();
    a.select_preset(6);
    let saved = (a.ink, a.animated_brush);
    let mut r = raw(Key::Space, egui::Modifiers::NONE, false);
    let _ = ctx.run_ui(r.clone(), |ui| a.held_tools(ui.ctx()));
    assert!(a.ws.ctrl.pan);
    if let Event::Key { pressed, .. } = &mut r.events[0] {
        *pressed = false;
    }
    let _ = ctx.run_ui(r, |ui| a.held_tools(ui.ctx()));
    assert!(!a.ws.ctrl.pan);
    let mut r = raw(Key::AltLeft, egui::Modifiers::ALT, false);
    r.events.push(Event::ModifiersChanged(egui::Modifiers::ALT));
    let _ = ctx.run_ui(r, |ui| a.held_tools(ui.ctx()));
    assert!(a.ws.ctrl.pick);
    let mut loss = egui::RawInput::default();
    loss.focused = false;
    a.keys_input(&ctx, &mut loss);
    assert!(!a.ws.ctrl.pan && !a.ws.ctrl.pick && a.ws.ctrl.suppress);
    assert_eq!(saved, (a.ink, a.animated_brush));
    assert!(a.pointer.is_empty());
}
#[test]
fn command_search_and_unavailable_action() {
    let mut a = app();
    let ctx = Context::default();
    for term in ["eyedropper", "pipette", "eydrpr", "i"] {
        assert!(score(cmd("sample"), &a.ws.prefs.opt.keys, term).is_some())
    }
    let n = a.doc.authored_count();
    a.run("remove", &ctx);
    assert_eq!(a.doc.authored_count(), n);
    assert!(a.status.contains("at least"));
    a.run("create", &ctx);
    assert_eq!(a.doc.authored_count(), n + 1);
    a.run("prev", &ctx);
    assert_eq!(a.doc.selected_frame(), 0);
}
#[test]
fn file_roundtrips_and_recovery() {
    let root = std::env::temp_dir().join(format!("pw-interactions-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let mut p = Prefs::default();
    p.opt.slots.swap(1, 4);
    p.opt.buttons[0] = "load".into();
    p.opt.side = true;
    p.opt.scale = 150;
    p.opt
        .keys
        .assign(cmd("live"), vec!["F2".into()], false)
        .unwrap();
    p.opt.maps.insert("Drawing".into(), p.opt.keys.clone());
    p.opt.extra[1] = Some([58, 29, 17]);
    p.opt.opacity = 92;
    p.opt.themes.insert("Earth".into(), p.theme_file());
    for kind in 0..3 {
        let path = root.join(format!("{kind}.json"));
        transfer_file(&mut p, &path, kind, true).unwrap();
        let mut dest = Prefs::default();
        transfer_file(&mut dest, &path, kind, false).unwrap();
        match kind {
            0 => assert_eq!(p, dest),
            1 => assert_eq!(p.opt.keys, dest.opt.keys),
            _ => assert_eq!(p.theme_file(), dest.theme_file()),
        }
        let old = dest.clone();
        std::fs::write(&path, r#"{"version":1,"overrides":{"live":["E"]}}"#).unwrap();
        assert!(transfer_file(&mut dest, &path, kind, false).is_err());
        assert_eq!(dest, old);
        std::fs::remove_file(path).unwrap();
    }
    let file = root.join("prefs.json");
    std::fs::write(&file, r#"{"version":1,"theme":2,"left":true}"#).unwrap();
    let legacy = Prefs::read(&file).unwrap();
    assert!(legacy.left && legacy.theme == 2 && legacy.version == 2);
    std::fs::write(&file, r#"{"version":2,"opt":{"scale":0}}"#).unwrap();
    assert!(Prefs::read(&file).is_err());
    p.write(&file).unwrap();
    assert_eq!(Prefs::read(&file).unwrap(), p);
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(root).unwrap()
}
#[test]
fn accessibility_keeps_paint_and_motion() {
    let mut a = app();
    let paint = a.doc.encode().unwrap();
    let ink = a.ink;
    for scale in [100, 125, 150, 200] {
        let p = &mut a.ws.prefs;
        p.opt.scale = scale;
        p.reduce = true;
        p.opt.contrast = true;
        p.opt.extra = [Some([0, 0, 0]); 6];
        assert!(p.valid_options());
        let c = Colors::new(p, false);
        let mut style = egui::Style::default();
        c.style(&mut style, p);
        assert!(ratio(c.text, c.panel) > 7. && ratio(c.text, c.toolbar) > 7.);
        assert_eq!(style.animation_time, 0.);
        assert_eq!(c.alpha, 1.);
        assert!(a.live_wiggle);
        assert_eq!(ink, a.ink);
        assert_eq!(paint, a.doc.encode().unwrap());
    }
}

#[test]
fn layer_and_export_dispatch() {
    let mut a = app();
    let ctx = Context::default();
    let count = a.doc.layers.len();
    a.run("copylayer", &ctx);
    assert_eq!(a.doc.layers.len(), count + 1);
    let copy = a.layer;
    a.run("mask", &ctx);
    assert_eq!(a.doc.mask_target, Some(copy));
    a.run("undo", &ctx);
    assert_eq!(a.doc.mask_target, None);
    a.run("redo", &ctx);
    assert!(a.drawing_layer().unwrap().style.masked);
    let initial = a.doc.layers.iter().position(|l| l.id == copy).unwrap();
    a.run("layerdown", &ctx);
    assert_eq!(
        a.doc.layers.iter().position(|l| l.id == copy).unwrap() + 1,
        initial
    );
    a.run("export", &ctx);
    assert!(matches!(a.ws.ctrl.sheet, Some(SheetUi::Publish)));
    for _ in 0..200 {
        a.poll_publish(&ctx);
        if a.ws.publish.opt.is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("No export settings")
}

fn scratch(tag: &str) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("pw-{tag}-{}-{stamp}", std::process::id()));
    fs::create_dir(&path).unwrap();
    path
}
fn drain(a: &mut App) {
    for _ in 0..400 {
        for c in a.io.poll() {
            a.completed(c.id, c.result)
        }
        if a.io.pending() == 0 {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("Pending file job")
}
fn mark(a: &mut App, erase: bool) {
    a.doc
        .paint(
            1,
            vec![Sample {
                x: 5.,
                y: 5.,
                pressure: 1.,
                time: 1,
            }],
            prowiggly_engine::Brush::default(),
            42,
            0.,
            erase,
        )
        .unwrap();
}
#[test]
fn clean_identity_undo_branch_and_sheet() {
    let mut a = app();
    a.ws.prefs.compact = true;
    a.live_wiggle = false;
    a.dirty = true;
    a.notes.visible = false;
    assert!(!a.modified());
    mark(&mut a, false);
    a.saved = Some((a.path.clone(), a.doc.content_id(), a.notes.data.clone()));
    let label = a.doc.layers[0].name.clone();
    a.doc.rename(1, &label).unwrap();
    a.doc.reorder(1, 0).unwrap();
    a.doc.style_many(&[1], |_| {}).unwrap();
    assert!(!a.modified());
    mark(&mut a, true);
    assert!(a.modified());
    a.history(false);
    assert!(!a.modified());
    a.history(true);
    assert!(a.modified());
    a.history(false);
    a.history(false);
    mark(&mut a, false);
    assert!(a.modified(), "Divergent history shares no clean ID");
    a.saved = Some((a.path.clone(), a.doc.content_id(), a.notes.data.clone()));
    a.notes.data.dpi = Some(180.);
    assert!(a.modified());
    a.notes.data.dpi = None;
    for k in [Kind::Pen, Kind::Distance] {
        a.notes.data.marks.push(Arc::new(annotations::Mark {
            kind: k,
            points: vec![[0., 1.], [2., 3.]],
            color: [40; 3],
            width: 2.,
        }));
        assert!(a.modified());
        a.notes.data.marks.clear();
        assert!(!a.modified());
    }
    a.doc.add_frame(true).unwrap();
    assert!(a.modified());
    a.history(false);
    assert!(!a.modified());
    a.doc.motion(1, None, 4.).unwrap();
    assert!(a.modified());
}
#[test]
fn guard_cancel_failure_and_discard() {
    let mut a = app();
    mark(&mut a, false);
    let root = scratch("guard");
    let bad = root.join("missing").join("lost.pwg");
    for intent in [
        Intent::Exit,
        Intent::Close,
        Intent::New,
        Intent::Open(bad.clone()),
    ] {
        a.request_change(intent);
        assert_eq!(a.ws.ctrl.sheet, Some(SheetUi::Confirm));
        a.resolve_confirmation(None);
        assert!(a.modified() && !a.desk.exit && a.desk.pending.is_none());
    }
    let before = a.path.clone();
    a.submit_save(Ok(None), Some(Intent::Exit));
    assert!(a.desk.waiting.is_none() && a.modified() && a.saved.is_none());
    a.submit_save(Ok(Some(bad.clone())), Some(Intent::Exit));
    drain(&mut a);
    assert!(a.desk.waiting.is_none() && a.modified() && !a.desk.exit);
    assert_eq!(a.path, before);
    a.request_change(Intent::Open(bad));
    a.resolve_confirmation(Some(false));
    assert_eq!(a.path, before);
    assert!(a.modified());
    a.request_change(Intent::Close);
    a.resolve_confirmation(Some(false));
    assert!(!a.modified());
    assert!(a.saved.is_none());
    fs::remove_dir_all(root).unwrap()
}
#[test]
fn background_save_is_revision_specific_and_rechecks_exit() {
    let root = scratch("save");
    let mut a = app();
    a.desk.root = root.clone();
    let file = root.join("Light.PWG");
    mark(&mut a, false);
    a.submit_save(Ok(Some(file.clone())), Some(Intent::Exit));
    assert!(a.saved.is_none());
    a.doc.rename(1, "After save").unwrap();
    drain(&mut a);
    assert!(a.modified());
    a.desktop_tick(&Context::default());
    assert!(!a.desk.exit && a.ws.ctrl.sheet == Some(SheetUi::Confirm));
    a.resolve_confirmation(None);
    a.history(false);
    assert!(!a.modified());
    a.history(true);
    assert!(a.modified());
    a.request_change(Intent::Exit);
    a.resolve_confirmation(Some(true));
    drain(&mut a);
    a.desktop_tick(&Context::default());
    assert!(a.desk.exit && !a.modified());
    assert_eq!(
        files::open_sheet(&file).unwrap().0.layers[0].name,
        "After save"
    );
    assert_eq!(Locations::load(&root).recent, vec![file]);
    fs::remove_dir_all(root).unwrap()
}
#[test]
fn recovery_saves_copy_and_skips_running_sessions() {
    let root = scratch("recover");
    let original = root.join("Original.pwg");
    let mut a = app();
    mark(&mut a, false);
    a.submit_save(Ok(Some(original.clone())), None);
    drain(&mut a);
    let bytes = fs::read(&original).unwrap();
    a.doc.rename(1, "Recovered").unwrap();
    let mut r = Recovery::start(&root).unwrap();
    r.due = Instant::now();
    let path = r.path.clone();
    a.desk.recovery = Some(r);
    a.desktop_tick(&Context::default());
    drain(&mut a);
    assert!(a.modified() && path.exists());
    assert_eq!(fs::read(&original).unwrap(), bytes);
    assert_ne!(Recovery::start(&root).unwrap().path, path);
    drop(a);
    let mut b = app();
    let recovered = Recovery::start(&root).unwrap();
    assert_eq!(recovered.path, path);
    b.desk.recovery = Some(recovered);
    b.desk.prompt = true;
    b.recover_art(true);
    assert_eq!(b.doc.layers[0].name, "Recovered");
    assert_eq!(b.lapse.reel.len(), 1);
    assert!(b.modified() && b.saved.is_none());
    b.request_change(Intent::Exit);
    b.resolve_confirmation(Some(false));
    assert!(!path.exists());
    drop(b);
    fs::remove_dir_all(root).unwrap()
}
#[test]
fn creation_background_layers_and_shortcuts() {
    let mut a = app();
    let ctx = Context::default();
    a.run("new", &ctx);
    assert_eq!(a.ws.ctrl.sheet, Some(SheetUi::New));
    a.desk.name = "Paper".into();
    a.desk.draft = CanvasPrefs {
        space: Default::default(),
        w: 42,
        h: 34,
        dpi: 400,
        paper: 3,
        rgb: [255, 0, 0],
    };
    a.create_drawing();
    assert_eq!(a.notes.data.resolution(), Some(400.));
    assert_eq!((a.doc.width, a.doc.height), (42, 34));
    assert!(a.modified() && a.saved.is_none() && a.doc.layers[0].shared);
    assert_eq!(&a.doc.render(0, false)[..4], &[255, 0, 0, 255]);
    a.run("copylayer", &ctx);
    let n = a.layer;
    a.ws.stack.multi = vec![1, n];
    a.run("lock", &ctx);
    assert!(a.doc.layers.iter().skip(1).all(|l| l.style.locked));
    a.history(false);
    a.ws.stack.multi.clear();
    a.run("dellayer", &ctx);
    assert_eq!(a.doc.layers.len(), 2);
    a.history(false);
    assert_eq!(a.doc.layers.len(), 3);
    for (chord, id) in [
        ("Ctrl+S", "save"),
        ("Ctrl+Shift+S", "as"),
        ("Ctrl+W", "closedoc"),
    ] {
        assert_eq!(a.ws.prefs.opt.keys.lookup(chord, false).unwrap().id, id)
    }
}

#[test]
fn brush_storage_and_exchange() {
    let root = scratch("brushes");
    let mut book = Book::load(root.join("library.json"));
    assert!(book.list.iter().all(BrushFile::valid));
    let b = book.list[10].clone();
    assert!(book.upsert(b.clone(), false).is_err());
    let mut e = BrushEditor::new(b.clone(), b.clone(), LINEAR_CURVE);
    let img = root.join("texture.png");
    files::png(
        &img,
        2,
        2,
        &[
            255, 255, 255, 255, 0, 0, 0, 255, 55, 55, 55, 255, 128, 128, 128, 255,
        ],
    )
    .unwrap();
    e.load_texture(false, &img).unwrap();
    e.load_texture(true, &img).unwrap();
    e.draft.name = "Thistle".into();
    e.draft.category = "Sketchbook".into();
    e.draft.wiggle = true;
    e.draft.motion.cycles = 2;
    let n = book.upsert(e.draft.clone(), true).unwrap();
    let id = book.list[n].id.clone();
    book.shelf.global[1] = 0.4;
    book.shelf.sizes.insert(id.clone(), vec![7., 19.]);
    book.shelf.order.swap(0, 1);
    book.save().unwrap();
    let restored = Book::load(root.join("library.json"));
    assert_eq!(restored.list, book.list);
    assert_eq!(restored.shelf.order, book.shelf.order);
    assert_eq!(restored.shelf.sizes[&id], [7., 19.]);
    assert_eq!(restored.shelf.global[1], 0.4);
    let load = Loadout {
        name: "Sketch".into(),
        ids: vec!["absent".into(), id.clone(), "pencil".into()],
    };
    let path = root.join("brush.pwset");
    write_local(&path, &book.package(n, Some(load.clone()))).unwrap();
    let mut dest = Book::load(root.join("other.json"));
    let (index, set) = dest.accept(read_local(&path).unwrap()).unwrap();
    assert_eq!(set.unwrap(), load);
    assert!(dest.find("absent").is_none());
    assert_eq!(dest.list[index.unwrap()], book.list[n]);
    let mut single = book.package(n, None);
    single.brushes[0].name = "Revised".into();
    let (new_id, _) = dest.accept(single).unwrap();
    assert_ne!(index, new_id);
    let mut invalid = book.package(n, None);
    Arc::make_mut(
        Arc::make_mut(&mut invalid.brushes[0].recipe)
            .tip
            .as_mut()
            .unwrap(),
    )
    .pixels[0] ^= 1;
    assert!(dest.accept(invalid).is_err());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn protect_editor_and_switch_tools() {
    let mut a = app();
    a.select_preset(10);
    a.run("studio", &Context::default());
    let e = a.ws.editor.as_mut().unwrap();
    assert!(!e.dirty());
    e.draft.name = "Keep".into();
    a.leave_editor(true);
    let e = a.ws.editor.as_ref().unwrap();
    assert!(e.discard && e.exit);
    assert_eq!(e.draft.name, "Keep");
    assert_ne!(a.ws.book.list[10].name, "Keep");
    a.ws.editor.as_mut().unwrap().draft = e.initial.clone();
    a.leave_editor(false);
    assert!(a.ws.editor.is_none());
    a.eraser();
    assert!(a.erase && !a.active_recipe().square);
    a.leave_eraser();
    assert!(a.active_recipe().square);
    assert_eq!(a.ink.radius, a.ws.book.list[10].radius);
    let input = SensorFrame {
        points: vec![(pos2(10., 5.), Some(0.4), Some([27., 36.]))],
        curve: LINEAR_CURVE,
        tilt: 0.4,
    };
    assert!((input.pressure(pos2(10., 5.), 0.85) - 0.6).abs() < 0.001);
    assert_eq!(input.pressure(pos2(15., 5.), 0.85), 0.85);
}
#[test]
fn advanced_checkpoint_recovery_and_export() {
    let root = scratch("pwg9");
    let mut d = Document::new(212, 56);
    let book = factory();
    for (i, wig, erase) in [(10, false, false), (5, true, false), (15, false, true)] {
        let b = &book[i];
        d.paint_recipe(
            1,
            proof_path(212., 56.),
            b.ink([0.3, 0.4, 0.2]),
            b.recipe.clone(),
            i as u32,
            erase,
            wig.then_some(b.motion),
            0.,
        )
        .unwrap();
    }
    let path = root.join("saved.pwg");
    let mut sheet = annotations::Sheet::default();
    sheet.name = Some("Motion".into());
    for _ in 0..2 {
        files::save_sheet(&path, &d, &sheet, 0, || Ok(())).unwrap();
    }
    fs::write(&path, b"PWG6 interrupted").unwrap();
    let (doc, meta, backup) = files::open_sheet(&path).unwrap();
    assert!(backup && meta == sheet);
    let mut o = media::Options::new(&doc, None);
    o.kind = media::Kind::Sequence;
    o.alpha = true;
    o.wiggle = true;
    let folder = root.join(format!("out.{}", o.kind.ext()));
    media::publish(&doc, &o, &folder, &Default::default()).unwrap();
    for i in 0..12 {
        let decoded = image::open(folder.join(format!("frame-{i:04}.png")))
            .unwrap()
            .to_rgba8();
        assert!(decoded.as_raw() == &d.render_sample(o.plan(&d).unwrap().sample(&d, &o, i), None));
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn studio_pressure_samples_and_sections() {
    let mut a = app();
    a.select_preset(10);
    a.open_editor();
    let ctx = Context::default();
    a.initialize_fonts(&ctx);
    for n in 0..BRUSH_SECTIONS.len() {
        a.ws.editor.as_mut().unwrap().section = n;
        let _ = ctx.run_ui(Default::default(), |ui| {
            ui.set_width(1090.);
            ui.set_height(620.);
            a.brush_editor(ui);
        });
        let e = a.ws.editor.as_ref().unwrap();
        assert!(
            !e.dirty(),
            "{} unexpectedly modified the draft",
            BRUSH_SECTIONS[n]
        );
        assert!(e.texture.is_some());
    }
    let e = a.ws.editor.as_ref().unwrap();
    let point = &e.traces[1][18];
    let adjusted = point.resolve([0., 0.65, 0.8, 0.95, 1.], 0., false);
    assert!(adjusted.pressure > point.sample.pressure);
}

fn resolve_edit(a: &mut App, ctx: &Context) {
    for _ in 0..500 {
        a.preview_job(ctx);
        if a.kit.job.is_none() && !a.kit.requested {
            assert!(a.kit.error.is_empty(), "{}", a.kit.error);
            return;
        }
        std::thread::sleep(Duration::from_millis(6));
    }
    panic!("unfinished preview")
}
#[test]
fn selection_shape_clipboard_preview_and_cancel() {
    let mut a = app();
    let ctx = Context::default();
    a.doc = Document::new(128, 96);
    a.select(1);
    a.run("selectarea", &ctx);
    a.kit.p.mode = 1;
    a.kit.path = vec![dot([0., 0.], 0), dot([64., 96.], 2)];
    a.end_selection().unwrap();
    a.run("shapes", &ctx);
    a.kit.p.shape = 3;
    a.kit.p.fill = true;
    a.kit.p.line = false;
    a.kit.path = vec![dot([10., 10.], 0), dot([119., 86.], 2)];
    a.kit.request();
    resolve_edit(&mut a, &ctx);
    assert_eq!(a.doc.content_id(), 0);
    let s = a.kit.display().unwrap().pixels(1, 0).unwrap();
    assert!(s.get(50, 50)[3] > 0);
    assert_eq!(s.get(70, 50)[3], 0);
    a.run("artapply", &ctx);
    let before = a.doc.render(0, false);
    a.run("copyarea", &ctx);
    a.run("cutarea", &ctx);
    assert!(a.doc.render(0, false).iter().all(|v| *v == 0));
    a.run("pastearea", &ctx);
    assert_eq!(a.doc.render(0, false), before);
    a.run("deselect", &ctx);
    a.run("warp", &ctx);
    a.kit.p.warp.offset = [21., 2.];
    a.kit.request();
    resolve_edit(&mut a, &ctx);
    assert!(a.kit.display().unwrap().render(0, false) != before);
    a.run("cancel", &ctx);
    assert!(a.kit.display().is_none());
    assert!(a.doc.render(0, false) == before);
    a.run("adjust", &ctx);
    a.kit.p.fx = Effect::new(5);
    a.kit.p.fx.v[0] = -1.;
    a.kit.request();
    resolve_edit(&mut a, &ctx);
    a.run("artapply", &ctx);
    assert!(a.doc.render(0, false) != before);
    a.history(false);
    assert!(a.doc.render(0, false) == before);
}
#[test]
fn type_offline_edit_and_reopen() {
    let mut a = app();
    a.doc = Document::new(340, 220);
    a.select(1);
    let ctx = Context::default();
    a.run("letter", &ctx);
    assert!(a.kit.fonts.contains(&"Segoe UI".to_owned()));
    a.kit.p.text.body = "Two\nlines".into();
    a.kit.p.text.pos = [10., 12.];
    a.kit.request();
    resolve_edit(&mut a, &ctx);
    a.run("artapply", &ctx);
    let img = a.doc.render(0, false);
    assert!(img.iter().any(|v| *v > 0));
    let d = Document::decode(&a.doc.encode().unwrap()).unwrap();
    assert!(d.render(0, false) == img);
    a.doc = d;
    a.run("letter", &ctx);
    assert!(a.kit.p.existing);
    assert_eq!(a.kit.p.text.body, "Two\nlines");
    a.kit.p.text.bold = true;
    a.kit.p.text.angle = 24.;
    a.kit.p.text.tracking = 4.;
    a.kit.request();
    resolve_edit(&mut a, &ctx);
    a.run("artapply", &ctx);
    assert!(a.doc.render(0, false) != img);
    let mut bad = a.drawing_layer().unwrap().text.clone().unwrap();
    bad.family = "__missing__".into();
    assert!(lettering::render(&bad, 340, 220).is_err());
}
#[test]
fn staged_fill_multi_frame_shared_motion_and_holds() {
    let mut a = app();
    a.doc = Document::new(160, 120);
    a.select(1);
    let bg = a.doc.add_background().unwrap();
    a.doc.add_frame(false).unwrap();
    a.doc.add_frame(false).unwrap();
    a.doc.select_frame(0);
    let ctx = Context::default();
    a.run("bucket", &ctx);
    a.kit.path = vec![dot([20., 20.], 0)];
    a.kit.p.multi = true;
    a.kit.p.last = 1;
    a.kit.request();
    resolve_edit(&mut a, &ctx);
    a.run("artapply", &ctx);
    for f in 0..3 {
        let l = a.doc.authored_layers(f).find(|l| l.id == 1).unwrap();
        assert_eq!(l.tiles.is_empty(), f == 2);
        assert!(
            a.doc
                .authored_layers(f)
                .find(|l| l.id == bg)
                .unwrap()
                .tiles
                .is_empty()
        );
    }
    a.doc.set_hold(2).unwrap();
    let mut o = media::Options::new(&a.doc, None);
    o.kind = media::Kind::Sequence;
    let plan = o.plan(&a.doc).unwrap();
    assert_eq!(plan.frames, 4);
    assert_eq!(plan.sample(&a.doc, &o, 1).authored, 0);
    assert_eq!(plan.sample(&a.doc, &o, 2).authored, 1);
    a.doc
        .paint_recipe(
            1,
            proof_path(160., 120.),
            a.ink,
            a.active_recipe(),
            9,
            false,
            Some(Default::default()),
            0.,
        )
        .unwrap();
    let mut moved = a.doc.snapshot();
    let mut tr = Warp::new([[0., 0.], [160., 120.]]);
    tr.offset = [4., 5.];
    moved.warp_layer(1, &tr, None).unwrap();
    assert!(
        moved.editing_layers().find(|l| l.id == 1).unwrap().strokes[0]
            .variation
            .is_some()
    );
    assert!(moved.edit_pixels(1, None, |_| {}).is_err());
}

#[test]
fn latest_preview_history_and_grouped_tools() {
    let ctx = Context::default();
    let mut a = app();
    a.doc = Document::new(128, 96);
    a.select(1);
    a.ink.opacity = 1.;
    a.run("gradient", &ctx);
    a.kit.path = vec![dot([10., 40.], 0), dot([110., 40.], 50)];
    a.kit.request();
    a.preview_job(&ctx);
    a.kit.p.stops[0].1 = [255, 0, 0];
    a.kit.request();
    resolve_edit(&mut a, &ctx);
    assert_eq!(
        a.kit.display().unwrap().pixels(1, 0).unwrap().get(0, 0),
        [255, 0, 0, 255]
    );
    a.run("artapply", &ctx);
    a.run("canvasedit", &ctx);
    a.kit.p.size = [160, 120];
    a.kit.p.dpi = 240.;
    a.run("artapply", &ctx);
    resolve_edit(&mut a, &ctx);
    assert_eq!(a.doc.width, 160);
    assert_eq!(a.notes.data.dpi, Some(240.));
    assert_eq!(a.doc.pixels(1, 0).unwrap().get(0, 0), [0; 4]);
    a.history(false);
    assert_eq!(a.doc.width, 128);
    assert_eq!(a.doc.pixels(1, 0).unwrap().get(0, 0), [255, 0, 0, 255]);
    a.run("selectarea", &ctx);
    a.eraser();
    assert!(a.erase && !a.kit.pointer_tool());
}

#[test]
fn touch_navigation_and_history() {
    use egui::TouchPhase::*;
    let mut a = app();
    let ctx = Context::default();
    let finger = |i, phase, x, y| Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(i),
        phase,
        pos: pos2(x, y),
        force: None,
    };
    let run = |a: &mut App, events: Vec<Event>| {
        let raw = egui::RawInput {
            focused: true,
            events,
            ..Default::default()
        };
        let mut captured = false;
        let _ = ctx.run_ui(raw, |ui| {
            captured = a.touch_canvas(ui, Rect::from_min_size(Pos2::ZERO, vec2(700., 500.)), false)
        });
        assert!(captured);
    };
    mark(&mut a, false);
    let prev = a.doc.content_id();
    let down = || {
        vec![
            finger(777, Start, 150., 100.),
            finger(778, Start, 250., 100.),
        ]
    };
    let up = || vec![finger(777, End, 150., 100.), finger(778, End, 250., 100.)];
    run(&mut a, down());
    run(&mut a, vec![finger(778, Move, 350., 140.)]);
    assert!(a.zoom > 1. && a.ws.rot > 0.);
    run(&mut a, up());
    assert_eq!(a.doc.content_id(), prev);
    run(&mut a, down());
    run(&mut a, up());
    assert_ne!(a.doc.content_id(), prev);
    let mut three = down();
    three.push(finger(779, Start, 300., 100.));
    run(&mut a, three);
    let mut ends = up();
    ends.push(finger(779, End, 300., 100.));
    run(&mut a, ends);
    assert_eq!(a.doc.content_id(), prev);
}
#[test]
fn gallery_uses_saved_artwork_without_replacing_active_document() {
    let mut a = app();
    let dir = scratch("recent");
    let path = dir.join("Proof.pwg");
    files::save(&path, &Document::new(51, 30)).unwrap();
    a.desk.locations.recent.push(path.clone());
    let ctx = Context::default();
    let before = a.doc.content_id();
    for i in 0..120 {
        let _ = ctx.run_ui(Default::default(), |ui| a.gallery(ui, i == 0));
        if a.desk.gallery.images.contains_key(&path) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(a.desk.gallery.images[&path].is_some());
    assert_eq!(a.doc.content_id(), before);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn long_pointer_continues_and_undoes_as_one() {
    let mut a = app();
    a.doc = Document::new(160, 160);
    a.layer = 1;
    a.animated_brush = true;
    a.erase = false;
    a.ink.spacing = 1.;
    let s = |i: u32| Sample {
        x: 10. + (i % 2) as f32 * 100.,
        y: 45.,
        pressure: 0.9,
        time: i,
    };
    a.pointer.push(s(0));
    for i in 1..340 {
        a.extend_ink(s(i));
    }
    a.finish();
    assert!(a.doc.layers[0].strokes.len() >= 2, "{}", a.status);
    assert!(a.doc.undo());
    assert!(a.doc.layers[0].strokes.is_empty());
    assert!(a.doc.redo());
    assert!(a.doc.layers[0].strokes.len() >= 2);
}

#[test]
fn menu_opens_at_title_and_dismisses_without_painting() {
    let mut a = app();
    a.ws.ctrl.file_anchor = Some(Rect::from_min_size(pos2(132., 15.), vec2(168., 36.)));
    let ctx = Context::default();
    let frame = |a: &mut App, events: Vec<Event>, size: Vec2| {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let _ = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                focused: true,
                ..Default::default()
            },
            |ui| {
                if a.ws.panel == Some(File) {
                    let menu = a.document_menu(ui.ctx(), screen);
                    if size.y > 700. {
                        assert!(menu.height() >= 580. && menu.bottom() <= screen.bottom());
                    }
                }
            },
        );
    };
    let size = vec2(1120., 760.);
    let tap = |pos: Pos2, pressed| {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            },
        ]
    };
    a.run("file", &ctx);
    for _ in 0..3 {
        frame(&mut a, vec![], size);
    }
    assert_eq!(a.ws.panel, Some(File));
    let outside = pos2(510., 180.);
    frame(&mut a, tap(outside, true), size);
    assert!(a.ws.panel.is_none() && a.ws.blocked);
    frame(&mut a, tap(outside, false), size);
    a.run("file", &ctx);
    for _ in 0..2 {
        frame(&mut a, vec![], size);
    }
    let first = pos2(196., 78.);
    frame(&mut a, tap(first, true), size);
    frame(&mut a, tap(first, false), size);
    assert!(matches!(a.ws.ctrl.sheet, Some(SheetUi::New)));
    assert!(a.ws.panel.is_none());
    a.ws.close_sheet();
    a.run("file", &ctx);
    frame(&mut a, vec![], vec2(330., 330.));
    hit(&mut a, Key::Escape, Default::default());
    assert!(a.ws.panel.is_none());
    for group in FILE_GROUPS {
        for (id, _) in *group {
            assert_eq!(&cmd(id).id, id);
        }
    }
}
#[test]
fn fast_size_opacity_and_persistence() {
    let mut a = app();
    a.select_preset(2);
    a.ink.radius = 6.;
    a.ink.opacity = 0.7;
    let old = a.doc.content_id();
    let ctx = Context::default();
    let ctrl = egui::Modifiers {
        ctrl: true,
        ..Default::default()
    };
    let fire = |a: &mut App, events: Vec<Event>| {
        let mut events = events;
        events.insert(0, Event::ModifiersChanged(ctrl));
        let raw = egui::RawInput {
            events,
            focused: true,
            ..Default::default()
        };
        let mut consumed = false;
        let _ = ctx.run_ui(raw, |ui| consumed |= a.brush_gesture(ui, true));
        assert!(consumed);
    };
    let wheel = |shift| Event::MouseWheel {
        source: egui::MouseWheelSource::Trackpad,
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0., 3.),
        modifiers: egui::Modifiers { shift, ..ctrl },
        phase: egui::TouchPhase::Move,
    };
    fire(&mut a, vec![wheel(false)]);
    let size = a.ink.radius;
    assert!(size > 6. && a.ink.opacity == 0.7);
    fire(&mut a, vec![wheel(true)]);
    assert!(a.ink.radius == size && a.ink.opacity > 0.7);
    let press = pos2(50., 70.);
    fire(
        &mut a,
        vec![
            Event::PointerMoved(press),
            Event::PointerButton {
                pos: press,
                pressed: true,
                button: egui::PointerButton::Secondary,
                modifiers: ctrl,
            },
        ],
    );
    fire(&mut a, vec![Event::PointerMoved(press + vec2(80., 0.))]);
    assert!(a.ink.radius > size + 16.);
    hit(&mut a, Key::Escape, Default::default());
    assert_eq!(a.ink.radius, size);
    assert_eq!(a.doc.content_id(), old);
    a.ws.prefs.eraser = Some([9., 0.6]);
    a.ws.prefs.timeline_open = true;
    a.ws.prefs.last_color = Some([51, 102, 153]);
    let dir = scratch("brushprefs");
    let path = dir.join("workspace.json");
    a.ws.prefs.write(&path).unwrap();
    let mut b = app();
    b.ws.prefs = Prefs::read(&path).unwrap();
    b.restore_paint_preferences();
    assert_eq!(b.ws.index, 2);
    assert!(b.ws.timeline);
    assert_eq!(b.ink.color, [0.2, 0.4, 0.6]);
    assert_eq!(b.eraser_size, [9., 0.6]);
    assert_eq!(b.ink.radius, size);
    assert_eq!(b.ink.opacity, a.ink.opacity);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn brush_loadouts_always_start_radial_and_hub_opens_sidebar() {
    let mut a = app();
    let ctx = Context::default();
    let center = pos2(450., 370.);
    let frame = |a: &mut App, events: Vec<Event>| {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 740.))),
            focused: true,
            events,
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |ui| {
            a.ws.setup(ui);
            a.palette_windows(ui.ctx());
        });
    };
    a.ws.prefs.reduce = true;
    a.ws.prefs.radial = false;
    a.ws.prefs.pin = true;
    a.ws.prefs.shelf_mini = true;
    frame(&mut a, vec![Event::PointerMoved(center)]);
    a.run("load", &ctx);
    assert_eq!(a.ws.wheel, Some((center, true)));
    assert!(!a.ws.sidebar);
    for _ in 0..3 {
        frame(&mut a, vec![Event::PointerMoved(center)]);
    }
    for pressed in [true, false] {
        frame(
            &mut a,
            vec![Event::PointerButton {
                pos: center,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: Default::default(),
            }],
        );
    }
    assert!(a.ws.sidebar && !a.ws.prefs.shelf_mini && a.ws.wheel.is_none());
    a.run("load", &ctx);
    assert!(a.ws.wheel.is_some_and(|(_, brushes)| brushes) && !a.ws.sidebar);
    a.run("load", &ctx);
    assert!(a.ws.wheel.is_none() && !a.ws.sidebar);
    a.run("quick", &ctx);
    assert!(a.ws.wheel.is_some_and(|(_, brushes)| !brushes));
}
#[test]
fn clean_eraser_coverage_strength_and_edge() {
    let mut a = app();
    a.doc = Document::new(64, 64);
    a.doc.layers.truncate(1);
    a.layer = 1;
    a.doc.layers[0]
        .tiles
        .insert((0, 0), Arc::new(vec![255; prowiggly_engine::TILE_BYTES]));
    a.select_preset(10);
    a.animated_brush = true;
    let prior = a.ink;
    let brush = a.active_recipe();
    a.eraser();
    assert!(!a.animated_brush && !a.ink.dry);
    let r = a.active_recipe();
    assert!(!r.square && r.tip.is_none() && r.grain.is_none());
    assert_eq!(r.size_pressure, 0.);
    let erase_dot = |a: &mut App, opacity: f32, softness: f32| {
        a.ink.radius = 10.;
        a.ink.opacity = opacity;
        a.remember();
        a.set_eraser_softness(softness);
        a.pointer = vec![Sample {
            x: 32.5,
            y: 32.5,
            pressure: 0.1,
            time: 0,
        }];
        a.finish();
        assert!(a.pending_paint.is_none());
        let pixels = a.doc.render(0, true);
        let at = |x: usize| pixels[4 * (32 * 64 + x) + 3];
        [at(32), at(40), at(45)]
    };
    assert_eq!(erase_dot(&mut a, 1., 0.), [0, 0, 255]);
    assert!(a.doc.undo());
    let mid = erase_dot(&mut a, 0.5, 0.);
    assert!((126..=129).contains(&mid[0]) && mid[1] == mid[0] && mid[2] == 255);
    assert!(a.doc.undo());
    let soft = erase_dot(&mut a, 1., 0.7);
    assert_eq!(soft[0], 0);
    assert!((70..230).contains(&soft[1]));
    assert_eq!(soft[2], 255);
    let dir = scratch("erase");
    let path = dir.join("prefs.json");
    a.ws.prefs.write(&path).unwrap();
    let mut b = app();
    b.ws.prefs = Prefs::read(&path).unwrap();
    b.restore_paint_preferences();
    b.eraser();
    assert!((b.active_recipe().hardness - 0.3).abs() < 0.001);
    assert_eq!(b.ink.radius, 10.);
    fs::remove_dir_all(dir).unwrap();
    a.leave_eraser();
    assert_eq!(a.active_recipe(), brush);
    assert!(a.animated_brush);
    assert_eq!(
        [a.ink.radius, a.ink.opacity, a.ink.spacing],
        [prior.radius, prior.opacity, prior.spacing]
    );
}

#[test]
fn timelapse_command_preview_and_pause_leave_artwork_intact() {
    let mut a = app();
    let ctx = Context::default();
    assert!(a.ws.prefs.record_lapse);
    assert!(FILE_GROUPS.iter().flat_map(|group| group.iter()).any(|(id, _)| *id == "timelapse"));
    a.run("timelapse", &ctx);
    assert!(a.ws.ctrl.sheet == Some(SheetUi::Timelapse));
    let render = |a: &mut App| {
        let _ = ctx.run_ui(Default::default(), |ui| a.timelapse_ui(ui));
    };
    render(&mut a);
    a.ws.close_sheet();
    a.doc = Document::new(128, 96);
    mark(&mut a, false);
    a.record_edits(&ctx);
    let id = a.doc.content_id();
    for _ in 0..200 {
        a.record_edits(&ctx);
        if !a.lapse.busy(&a.doc) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(a.lapse.reel.len(), 1);
    a.run("timelapse", &ctx);
    render(&mut a);
    assert!(a.ws.replay.preview.is_some());
    assert_eq!(a.doc.content_id(), id);
    a.ws.prefs.record_lapse = false;
    a.doc.undo();
    a.record_edits(&ctx);
    a.ws.prefs.record_lapse = true;
    a.record_edits(&ctx);
    assert!(!a.lapse.busy(&a.doc));
    assert_eq!(a.lapse.reel.len(), 1);
}
