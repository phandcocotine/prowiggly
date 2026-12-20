use super::*;
use annotations::{Kind, Overlay, Sheet, Unit};
use std::fs;
use workspace::{Prefs, preset};
fn view() -> view::View {
    view::View {
        rect: Rect::from_min_max(Pos2::ZERO, Pos2::new(1400., 1100.)),
        size: Vec2::new(768., 512.),
        origin: Pos2::new(690., 530.),
        scale: 1.25,
        degrees: 0.,
        flip: false,
    }
}
fn point(notes: &mut Overlay, v: view::View, p: [f32; 2], down: bool) {
    notes.event(
        v,
        &Event::PointerButton {
            pos: v.screen(p),
            button: egui::PointerButton::Primary,
            pressed: down,
            modifiers: Default::default(),
        },
        false,
        false,
    )
}
fn click(notes: &mut Overlay, v: view::View, p: [f32; 2]) {
    point(notes, v, p, true);
    point(notes, v, p, false)
}
fn guides() -> Overlay {
    let mut n = Overlay::default();
    n.active = true;
    n.tool(Kind::Distance, false);
    point(&mut n, view(), [70., 50.], true);
    point(&mut n, view(), [370., 450.], false);
    n.tool(Kind::Angle, false);
    for p in [[510., 100.], [510., 245.], [690., 245.]] {
        click(&mut n, view(), p);
    }
    n
}
fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.001, "{a} != {b}");
}
fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "prowiggly-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}
#[test]
fn dimensions_dpi_angles_and_mirrored_handles() {
    let mut n = guides();
    let data = &mut n.data;
    assert_eq!(data.marks.len(), 2);
    assert_eq!(
        data.dimensions([70., 50.], [370., 450.]),
        [300., 400., 500.]
    );
    for (dpi, unit) in [
        (None, Unit::Inches),
        (Some(0.), Unit::Centimeters),
        (Some(f32::NAN), Unit::Millimeters),
        (Some(-20.), Unit::Inches),
    ] {
        data.dpi = dpi;
        data.unit = unit;
        assert_eq!(data.units(), (Unit::Pixels, 1.));
    }
    data.dpi = Some(300.);
    for (u, out) in [
        (Unit::Inches, 1.),
        (Unit::Centimeters, 2.54),
        (Unit::Millimeters, 25.4),
    ] {
        data.unit = u;
        near(data.dimensions([0., 0.], [300., 0.])[2], out)
    }
    for (p, out) in [([2., 2.], 45.), ([0., 2.], 90.), ([-2., 0.], 180.)] {
        near(annotations::angle([1., 0.], [0., 0.], p).unwrap(), out)
    }
    assert!(annotations::angle([0.; 2], [0.; 2], [1., 0.]).is_none());
    for flip in [false, true] {
        for degrees in [-36., 0., 90., 167.] {
            let v = view::View {
                scale: 1.13,
                origin: Pos2::new(676., 552.),
                degrees,
                flip,
                ..view()
            };
            let a = v.point(v.screen([70., 50.]));
            let b = v.point(v.screen([370., 450.]));
            near(Sheet::default().dimensions(a, b)[2], 500.);
        }
    }
    let v = view::View {
        degrees: 38.,
        flip: true,
        ..view()
    };
    point(&mut n, v, [690., 245.], true);
    point(&mut n, v, [645., 110.], false);
    let p = &n.data.marks[1].points;
    near(annotations::angle(p[0], p[1], p[2]).unwrap(), 45.);
    n.history(false);
    assert_eq!(n.data.marks[1].points[2], [690., 245.]);
    n.history(true);
    n.tool(Kind::Pen, true);
    click(&mut n, v, [70., 50.]);
    assert_eq!(n.data.marks.len(), 1);
    n.history(false);
    assert_eq!(n.data.marks.len(), 2);
    n.clear(true);
    assert_eq!(n.data.marks.len(), 0);
    n.history(false);
    n.tool(Kind::Distance, false);
    n.temp = true;
    click(&mut n, v, [210., 180.]);
    click(&mut n, v, [320., 240.]);
    assert!(n.temporary());
    assert_eq!(n.data.marks.len(), 2);
    n.keep();
    assert_eq!(n.data.marks.len(), 3);
    println!(
        "PASS 300 × 400 = 500 px, 300 DPI = 1 in / 2.54 cm / 25.4 mm, 45 / 90 / 180 degrees, invalid DPI fallback, transformed editing, eraser and history"
    );
}
#[test]
fn loadout_order_preferences_and_missing() {
    let f = folder("prefs").join("preferences.json");
    let mut p = Prefs::default();
    assert!(p.change("new", "Studio"));
    p.add_brush("ink");
    p.add_brush("wig-ink");
    p.add_brush("ink");
    p.add_brush("unknown:42");
    let i = p.active;
    p.sets[i].ids.swap(0, 1);
    assert!(p.change("rename", "Favorites"));
    assert!(p.change("duplicate", "Copy"));
    assert!(p.change("delete", ""));
    p.active = i;
    p.write(&f).unwrap();
    let read = Prefs::read(&f).unwrap();
    assert_eq!(p, read);
    assert_eq!(read.active_set().ids, ["wig-ink", "ink", "unknown:42"]);
    assert_eq!(preset("unknown:42"), None);
    assert!(preset("wig-ink").is_some());
}
fn decode(p: &Path) -> Vec<u8> {
    let bytes = fs::read(p).unwrap();
    let mut r = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut rgba = vec![0; r.output_buffer_size().unwrap()];
    let info = r.next_frame(&mut rgba).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    rgba.truncate(info.buffer_size());
    rgba
}
#[test]
fn saved_overlays_never_enter_artwork() {
    let dir = folder("export");
    let mut d = Document::new(112, 96);
    let trace = vec![
        Sample {
            x: 21.,
            y: 22.,
            time: 0,
            pressure: 0.9,
        },
        Sample {
            x: 91.,
            y: 74.,
            time: 22,
            pressure: 1.,
        },
    ];
    d.paint(1, trace.clone(), Brush::default(), 1, 0., false)
        .unwrap();
    d.paint_animated(3, trace, Brush::default(), 7, BrushVariation::default())
        .unwrap();
    d.add_frame(true).unwrap();
    let before = d.render_thumbnail(0, true);
    let mut n = guides();
    n.data.dpi = Some(300.);
    n.data.unit = Unit::Millimeters;
    n.tool(Kind::Arrow, false);
    point(&mut n, view(), [9., 40.], true);
    point(&mut n, view(), [76., 58.], false);
    let path = dir.join("review.pwg");
    files::save(&path, &d).unwrap();
    let (_, old, _) = files::open_sheet(&path).unwrap();
    assert_eq!(old, Sheet::default());
    let mut io = Background::new();
    io.submit_sheet(Action::Save, &d, &path, &n.data).unwrap();
    let saved = n.data.clone();
    n.clear(true);
    let end = Instant::now() + Duration::from_secs(20);
    while io.pending() > 0 {
        assert!(Instant::now() < end);
        for completed in io.poll() {
            completed.result.unwrap();
        }
        std::thread::sleep(Duration::from_millis(5))
    }
    let (doc, sheet, recovered) = files::open_sheet(&path).unwrap();
    assert!(!recovered);
    assert_eq!(sheet, saved);
    assert_eq!(before, doc.render_thumbnail(0, true));
    let mut notes = Overlay::from_sheet(sheet);
    notes.active = true;
    notes.tool(Kind::Distance, false);
    point(&mut notes, view(), [70., 50.], true);
    point(&mut notes, view(), [60., 80.], false);
    assert_eq!(notes.data.marks[0].points[0], [60., 80.]);
    for wiggle in [false, true] {
        let mut total = 0;
        for shown in [true, false] {
            notes.visible = shown;
            let suffix = format!("{wiggle}-{shown}");
            let still = dir.join(format!("{suffix}.png"));
            let sample = FrameSample {
                authored: 0,
                motion: 2,
                wiggle,
                rest: false,
            };
            files::publish_png(&still, &doc, sample, || Ok(())).unwrap();
            assert_eq!(decode(&still), d.render_sample(sample, None));
            let frames = dir.join(&suffix);
            total = files::publish_sequence(&frames, &doc, wiggle, || Ok(())).unwrap();
            let plan = d.export_plan(wiggle).unwrap();
            for i in 0..total {
                let name = format!("frame-{i:03}.png");
                let bytes = decode(&frames.join(&name));
                assert_eq!(bytes, d.render_sample(plan.sample(i), None));
                if !shown {
                    assert_eq!(
                        bytes,
                        decode(&dir.join(format!("{wiggle}-true")).join(&name))
                    );
                }
            }
        }
        println!(
            "Decoded RGBA equal to artwork-only reference, visible vs hidden · wiggle={wiggle} · still + {total} frames"
        );
    }
    let earlier = fs::read(&path).unwrap();
    files::save_sheet(&path, &doc, &notes.data, 0, || Ok(())).unwrap();
    let mut broken = fs::read(&path).unwrap();
    broken[13] ^= 1;
    fs::write(&path, broken).unwrap();
    let (_, backup, used) = files::open_sheet(&path).unwrap();
    assert!(used);
    assert_eq!(backup, saved);
    fs::write(&path, b"PWGXunknown").unwrap();
    assert!(files::save(&path, &doc).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"PWGXunknown");
    println!(
        "Verified PWG5 → PWG6 ({} bytes), snapshot, recovery, unknown version rejection, editable measurements and clean thumbnails",
        earlier.len()
    );
}

#[test]
fn artist_tools_preserve_layer_and_erase_only_earlier_marks() {
    let mut a = App::new(
        "Untitled.pwg".into(),
        "cpu".into(), None,None,None,
    );
    a.ws.demo_prefs(folder("artist").join("ws.json"));
    let mut path = vec![
        Sample {
            x: 100.,
            y: 100.,
            time: 0,
            pressure: 1.,
        },
        Sample {
            x: 240.,
            y: 100.,
            time: 20,
            pressure: 1.,
        },
    ];
    let layer = a.layer;
    a.select_preset(1);
    a.pointer = path.clone();
    a.finish();
    let brush = a.ink;
    a.set_animated_brush(true);
    a.pointer = path.clone();
    a.finish();
    let id = a.target.unwrap();
    let saved = a.selected_stroke().unwrap().variation;
    assert_eq!(a.layer, layer);
    assert_eq!(a.ink, brush);
    a.variation.position = 12.;
    a.set_animated_brush(false);
    assert_eq!(a.ink, brush);
    assert_eq!(a.selected_stroke().unwrap().variation, saved);
    a.select_preset(6);
    assert_eq!(a.layer, layer);
    assert!(a.animated_brush);
    a.pointer = path.clone();
    a.finish();
    a.eraser();
    assert_eq!(a.layer, layer);
    assert!(!a.animated_brush);
    path[0].x = 170.;
    path[1].x = 170.;
    a.pointer = path.clone();
    a.finish();
    let cut = |a: &App| a.doc.render(0, false)[(100 * 768 + 170) * 4 + 3];
    assert_eq!(cut(&a), 0);
    a.history(false);
    assert!(cut(&a) > 0);
    a.history(true);
    assert_eq!(cut(&a), 0);
    a.leave_eraser();
    assert!(a.animated_brush);
    a.select_preset(0);
    a.pointer = path;
    a.finish();
    assert!(cut(&a) > 0);
    a.select_stroke(Some(id));
    a.edited_variation.position = 14.;
    a.edit_wiggle(id);
    assert_eq!(
        a.selected_stroke().unwrap().variation.unwrap().position,
        14.
    );
    assert_eq!(a.doc.authored_count(), 1);
    assert_eq!(a.layer, layer);
}
#[test]
fn mixed_sheet_round_trip_and_clean_exports() {
    let dir = folder("mixed");
    let mut d = Document::new(112, 96);
    let line = |x, y| {
        vec![
            Sample {
                x,
                y,
                time: 0,
                pressure: 1.,
            },
            Sample {
                x: x + 60.,
                y,
                time: 20,
                pressure: 1.,
            },
        ]
    };
    d.paint(1, line(20., 40.), Brush::default(), 3, 0., false)
        .unwrap();
    d.paint_animated(1, line(20., 40.), Brush::default(), 4, Default::default())
        .unwrap();
    d.paint(
        1,
        line(54., 40.),
        Brush {
            opacity: 1.,
            ..Default::default()
        },
        5,
        0.,
        true,
    )
    .unwrap();
    d.paint(
        1,
        line(50., 42.),
        Brush {
            radius: 1.,
            ..Default::default()
        },
        6,
        0.,
        false,
    )
    .unwrap();
    d.add_frame(true).unwrap();
    let mut marks = guides();
    marks.data.dpi = Some(300.);
    let path = dir.join("mixed.pwg");
    files::save_sheet(&path, &d, &marks.data, 0, || Ok(())).unwrap();
    let (loaded, s, recovered) = files::open_sheet(&path).unwrap();
    assert!(!recovered);
    assert_eq!(s, marks.data);
    assert_eq!(loaded.encode().unwrap(), d.encode().unwrap());
    assert_eq!(&loaded.encode().unwrap()[..4], b"PWG7");
    for wiggle in [true, false] {
        let target = dir.join(format!("seq-{wiggle}"));
        let total = files::publish_sequence(&target, &loaded, wiggle, || Ok(())).unwrap();
        let plan = d.export_plan(wiggle).unwrap();
        for i in 0..total {
            assert_eq!(
                decode(&target.join(format!("frame-{i:03}.png"))),
                d.render_sample(plan.sample(i), None)
            );
        }
    }
    files::save_sheet(&path, &d, &marks.data, 0, || Ok(())).unwrap();
    fs::write(&path, b"PWG6 bad").unwrap();
    let (old, old_sheet, recovered) = files::open_sheet(&path).unwrap();
    assert!(recovered);
    assert_eq!(old_sheet, s);
    assert_eq!(old.encode().unwrap(), loaded.encode().unwrap());
}
