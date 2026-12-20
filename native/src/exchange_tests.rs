fn batch6_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(name)
}
fn output6() -> PathBuf {
    let p = std::env::temp_dir().join(format!("prowiggly-exchange-{}", std::process::id()));
    fs::create_dir_all(&p).unwrap();
    p
}
#[test]
#[ignore = "Requires external Krita PSD fixture"]
fn external_krita_psd() {
    let path = batch6_fixture("Prior Art/rusty-painter/testdata/krita-layers-16bit.psd");
    let data = fs::read(path).unwrap();
    let image = psd::read(&data, false, &Default::default()).unwrap();
    let d = image.doc;
    let flat = psd::read(&data, true, &Default::default()).unwrap();
    files::png(
        &output6().join("KritaMerged.png"),
        200,
        120,
        &flat.doc.render(0, true),
    )
    .unwrap();
    assert!(
        d.layers
            .iter()
            .any(|l| (l.style.opacity - 191. / 255.).abs() < 0.001)
    );
    eprintln!(
        "Krita {:?} {:?}",
        image.warnings,
        d.layers
            .iter()
            .map(|l| (&l.name, l.visible, &l.style.group, l.style.blend))
            .collect::<Vec<_>>()
    );
    assert_eq!((d.width, d.height, d.layers.len()), (200, 120, 4));
    assert!(d.layers.iter().any(|l| !l.visible));
    assert!(
        d.layers.iter().any(
            |l| l.style.blend == prowiggly_engine::Blend::Multiply && !l.style.group.is_empty()
        )
    );
    files::png(&output6().join("Krita.png"), 200, 120, &d.render(0, true)).unwrap();
}
#[test]
fn layered_exchange_sample() {
    let mut a = app();
    let ctx = Context::default();
    let dir = output6();
    a.initialize_fonts(&ctx);
    a.setup_exchange_test(&ctx);
    a.stop_tool();
    let d = &mut a.doc;
    d.layers.last_mut().unwrap().style.group = "Regatta".into();
    let id = d.add_layer(LayerKind::Raster).unwrap();
    d.edit_pixels(id, None, |p| {
        for (k, v) in p.px.iter_mut().enumerate() {
            if k / 768 > 305 {
                *v = art::color([125, 189, 212], 0.88)
            }
        }
    })
    .unwrap();
    let mut mask = art::Surface::blank(768, 512);
    for (k, v) in mask.px.iter_mut().enumerate() {
        *v = [(k % 768 / 3) as u8; 4];
    }
    let l = d.tool_layer(id).unwrap();
    l.style.group = "Regatta".into();
    l.name = "Deep water".into();
    l.mask = mask.pack();
    l.style.masked = true;
    l.style.clip = true;
    l.style.opacity = 0.6;
    l.style.blend = prowiggly_engine::Blend::Multiply;
    let id = d.add_layer(LayerKind::Raster).unwrap();
    let l = d.tool_layer(id).unwrap();
    l.visible = false;
    l.name = "Sketch".into();
    let sample = prowiggly_engine::FrameSample::legacy(0, false);
    let job = TransferProgress::default();
    let original = d.content_id();
    let start = Instant::now();
    let encoded = psd::encode(d, 300., sample, &job).unwrap();
    let encode = start.elapsed();
    fs::write(dir.join("Regatta.psd"), &encoded).unwrap();
    let now = Instant::now();
    let opened = psd::read(&encoded, false, &job).unwrap();
    eprintln!(
        "PSD {} bytes encode {:?} decode {:?} {:?}",
        encoded.len(),
        encode,
        now.elapsed(),
        opened.warnings
    );
    let back = opened.doc;
    assert_eq!(back.layers.len(), 4);
    assert!(!back.layers[3].visible);
    assert!(back.layers[2].style.masked && back.layers[2].style.clip);
    assert_eq!(back.layers[2].style.group, "Regatta");
    assert_eq!(
        back.layers[2].style.blend,
        prowiggly_engine::Blend::Multiply
    );
    assert_eq!(opened.dpi, 300.);
    let frame = d.render_sample(sample, None);
    files::png(&dir.join("PWG.png"), 768, 512, &frame).unwrap();
    assert_eq!(back.working_space, d.working_space);
    assert_ne!(d.render(0, false), d.render(d.frames / 2, false));
    assert_eq!(original, d.content_id());
    assert!(psd::read(&encoded[..500], false, &job).is_err());
    job.stop.store(true, AtomicOrder::Relaxed);
    assert!(psd::encode(d, 300., sample, &job).is_err());
}
#[test]
fn psd_frame_placement_and_undo() {
    let mut a = workspace_art();
    let mut d = Document::new(a.doc.width, a.doc.height);
    d.layers.truncate(1);
    d.add_frame(true).unwrap();
    d.edit_pixels(1, None, |p| p.px.fill([255, 0, 0, 255]))
        .unwrap();
    let mut s = prowiggly_engine::FrameSample::legacy(0, false);
    let encode = |s| psd::encode(&d, 240., s, &Default::default()).unwrap();
    let empty = encode(s);
    s.authored = 1;
    let red = encode(s);
    assert_ne!(empty, red);
    let p = psd::read(&red, false, &Default::default()).unwrap();
    let n = a.doc.layers.len();
    a.place_psd(p.doc).unwrap();
    assert_eq!(a.doc.layers.len(), n + 1);
    assert!(a.modified());
    assert!(a.doc.undo());
    assert_eq!(a.doc.layers.len(), n);
    assert!(a.doc.redo());
    a.doc.add_frame(true).unwrap();
    a.place_psd(psd::read(&red, false, &Default::default()).unwrap().doc)
        .unwrap();
    assert_eq!(a.doc.layers.len(), n + 2);
}
#[test]
#[ignore = "Requires external licensed brush fixtures"]
fn procreate_import_motion_and_library() {
    let paths = [
        batch6_fixture("brushes/cats-basics.brushset"),
        batch6_fixture("phase1/importer/fixtures/Monopixel.brush"),
    ];
    let job = TransferProgress::default();
    let start = Instant::now();
    let rows = read_brush_batch(&paths, &job).unwrap();
    eprintln!("7 brushes {:?}", start.elapsed());
    let dir = output6();
    let mut names = vec![];
    for row in &rows {
        eprintln!("{} {}", row.label, row.why);
        let Some(b) = row.brush.as_ref() else {
            continue;
        };
        assert!(b.valid() && !b.wiggle);
        assert!(!b.source.as_ref().unwrap().raw.is_empty());
        let mut ink = b.ink([0.06, 0.26, 0.49]);
        ink.radius = 10.;
        ink.spacing = (b.spacing * ink.radius / b.radius).max(0.6);
        for (i, motion) in [
            None,
            Some(BrushVariation {
                position: 8.,
                ..Default::default()
            }),
        ]
        .into_iter()
        .enumerate()
        {
            let mut d = Document::new(380, 104);
            d.layers.truncate(1);
            d.paint_recipe(
                1,
                proof_path(380., 104.),
                ink,
                b.recipe.clone(),
                72,
                false,
                motion,
                0.,
            )
            .unwrap();
            let image = d.render(0, false);
            assert_eq!(image, d.render(0, false));
            assert!(image.iter().any(|v| *v > 0));
            if i == 1 {
                assert_ne!(image, d.render(d.frames / 2, false), "{}", b.name);
            }
            files::png(
                &dir.join(format!("proof{}-{i}.png", names.len())),
                380,
                104,
                &image,
            )
            .unwrap();
        }
        names.push(b.name.clone());
    }
    fs::write(dir.join("names.txt"), names.join("\n")).unwrap();
    assert_eq!((names.len(), rows.len()), (6, 7));
    let mut book = Book::load(scratch("sets").join("brushes.json"));
    let basic = rows[0].brush.as_ref().unwrap();
    assert_eq!(basic.name, "Basic 01");
    assert_eq!(basic.recipe.size_pressure, 1.);
    assert_eq!(basic.spacing, 0.5);
    assert!(basic.recipe.grain.is_some());
    assert!(basic.source.as_ref().unwrap().partial);
    let mono = rows[6].brush.as_ref().unwrap();
    assert_eq!(mono.name, "Monopixel");
    assert_eq!(mono.recipe.tip.as_ref().unwrap().width, 1);
    let keys = merge_brushes(&mut book.shelf, rows, Conflict::Skip).unwrap();
    assert!(
        book.shelf
            .custom
            .iter()
            .any(|b| b.recipe.tip.as_ref().unwrap().width == 1024)
    );
    let dup = || read_brush_batch(&[batch6_fixture("brushes/first-derived.brush")], &job).unwrap();
    assert!(merge_brushes(&mut book.shelf, dup(), Conflict::Skip).is_err());
    assert_eq!(
        merge_brushes(&mut book.shelf, dup(), Conflict::Replace).unwrap()[0],
        keys[0]
    );
    assert_ne!(
        merge_brushes(&mut book.shelf, dup(), Conflict::Both).unwrap()[0],
        keys[0]
    );
    Prepared::stage(&book.path, &book.shelf, &job)
        .unwrap()
        .commit(&book.path)
        .unwrap();
    let mut book = Book::load(book.path);
    assert!(!book.read_only);
    let idx = book.find(&keys[0]).unwrap();
    let b = book.list[idx].clone();
    let mut variant = b.clone();
    variant.wiggle = true;
    variant.motion.playback = prowiggly_engine::BrushPlayback::Randomized;
    let i = book.upsert(variant, true).unwrap();
    assert_ne!(i, idx);
    assert!(!book.list[idx].wiggle);
    let mut prefs = Prefs::default();
    prefs.add_brush(&keys[0]);
    let after: Prefs = serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
    assert!(after.active_set().ids.contains(&keys[0]));
    let mut d = Document::new(320, 120);
    d.layers.truncate(1);
    for (erase, wiggle) in [
        (false, None),
        (false, Some(book.list[i].motion)),
        (true, None),
    ] {
        d.paint_recipe(
            1,
            proof_path(320., 120.),
            b.ink([0.2; 3]),
            b.recipe.clone(),
            74,
            erase,
            wiggle,
            0.,
        )
        .unwrap();
    }
    let erased = d.render(0, false);
    assert!(d.undo());
    assert_ne!(erased, d.render(0, false));
    assert!(d.redo());
    let pwg = book.path.with_extension("pwg");
    files::save_sheet(&pwg, &d, &Default::default(), 0, || Ok(())).unwrap();
    drop(book);
    assert_eq!(files::open_sheet(&pwg).unwrap().0.render(0, false), erased);
    job.stop.store(true, AtomicOrder::Relaxed);
    assert!(read_brush_batch(&paths, &job).is_err());
}
#[test]
fn procreate_markers_and_author_metadata() {
    use std::io::{Cursor, Write};
    let zip = |name: &str, data: &[u8]| {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        z.start_file(name, opts).unwrap();
        z.write_all(data).unwrap();
        z.finish().unwrap().into_inner()
    };
    let job = TransferProgress::default();
    assert!(
        archive(&zip("a/Reset/.empty", b""), &job)
            .unwrap()
            .is_empty()
    );
    assert!(archive(&zip("a/.empty", b"payload"), &job).is_err());
    for payload in [b"".as_slice(), b"hidden"] {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        z.start_file(".empty", opts).unwrap();
        z.write_all(payload).unwrap();
        let bytes = z.finish().unwrap().into_inner();
        assert_eq!(archive(&bytes, &job).is_ok(), payload.is_empty());
    }
    assert!(archive(&zip("../.empty", b""), &job).is_err());
    assert!(archive(&zip("a/AuthorPicture/AuthorPicture.png", b"other"), &job).is_err());

    // Build a small version 4 dry brush in memory without bundling an owner's set.
    let mut record = plist::Dictionary::new();
    record.insert("$class".into(), plist::Value::Uid(plist::Uid::new(2)));
    record.insert("name".into(), "Dry pen".into());
    record.insert("bundledShapePath".into(), "Bundled.png".into());
    record.insert("version".into(), 4i64.into());
    record.insert("plotSpacingVersion".into(), 1i64.into());
    record.insert("shapeInverted".into(), true.into());
    let mut class = plist::Dictionary::new();
    class.insert("$classname".into(), "SilicaBrush".into());
    let mut top = plist::Dictionary::new();
    top.insert("root".into(), plist::Value::Uid(plist::Uid::new(1)));
    let mut env = plist::Dictionary::new();
    env.insert("$archiver".into(), "NSKeyedArchiver".into());
    env.insert("$version".into(), 100000i64.into());
    env.insert("$top".into(), top.into());
    env.insert(
        "$objects".into(),
        plist::Value::Array(vec!["$null".into(), record.into(), class.into()]),
    );
    let mut raw = vec![];
    plist::Value::Dictionary(env)
        .to_writer_binary(&mut raw)
        .unwrap();
    let mut png = Cursor::new(vec![]);
    image::GrayImage::new(2, 2)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let author = zip("a/AuthorPicture/AuthorPicture.png", png.get_ref());
    assert!(archive(&author, &job).unwrap().is_empty());
    let mut assets = Members::new();
    assets.insert("Brush.archive".into(), raw);
    assets.insert("Shape.png".into(), png.into_inner());
    let b = map_brush(&assets, "", "Test", &mut 4)
        .unwrap()
        .brush
        .unwrap();
    assert!(b.source.unwrap().partial);
    assert_eq!(b.recipe.tip.as_ref().unwrap().pixels, [255; 4]);
    assets.insert("Reset/Shape.png".into(), assets["Shape.png"].clone());
    let active = map_brush(&assets, "", "Test", &mut 4)
        .unwrap()
        .brush
        .unwrap();
    assert!(!active.source.unwrap().reset_textures);
    assets.remove("Shape.png");
    let fallback = map_brush(&assets, "", "Test", &mut 4)
        .unwrap()
        .brush
        .unwrap();
    assert!(fallback.source.unwrap().reset_textures);
    assets.remove("Reset/Shape.png");
    assert!(
        map_brush(&assets, "", "Test", &mut 4)
            .unwrap()
            .brush
            .is_none()
    );
}
#[test]
#[ignore = "Requires the owner's local ride brush via PW_RIDE_BRUSH"]
fn procreate_ride_backup_textures() {
    let path = PathBuf::from(std::env::var_os("PW_RIDE_BRUSH").unwrap());
    let rows = read_brush_batch(&[path], &Default::default()).unwrap();
    assert_eq!(rows.len(), 1);
    let mut shelf = Shelf::default();
    merge_brushes(&mut shelf, rows, Conflict::Skip).unwrap();
    let shelf: Shelf = serde_json::from_slice(&serde_json::to_vec(&shelf).unwrap()).unwrap();
    let b = &shelf.custom[0];
    let source = b.source.as_ref().unwrap();
    assert!(b.valid() && source.partial && source.reset_textures);
    assert_eq!(b.recipe.tip.as_ref().unwrap().width, 17);
    assert_eq!(b.recipe.grain.as_ref().unwrap().width, 1024);
    assert!(b.recipe.size_pressure > 0.85);
    let mut d = Document::new(380, 160);
    d.layers.truncate(1);
    d.paint_recipe(
        1,
        proof_path(380., 160.),
        b.ink([0.2; 3]),
        b.recipe.clone(),
        72,
        false,
        None,
        0.,
    )
    .unwrap();
    assert!(d.render(0, false).chunks_exact(4).any(|p| p[3] > 0));
}
#[test]
fn brush_loadout_picker_clicks_and_reopens() {
    let mut a = workspace_art();
    let ctx = Context::default();
    a.initialize_fonts(&ctx);
    a.ws.prefs.reduce = true;
    assert!(a.ws.prefs.change("new", "My ink"));
    a.switch(Loadouts);
    // Imported presets are appended to the store but shown first in the library.
    let mut imported = a.ws.book.list[0].clone();
    imported.id = "user-test-ink".into();
    imported.name = "Test ink".into();
    a.ws.book.shelf.order.insert(0, imported.id.clone());
    a.ws.book.list.push(imported);
    let ids = a.ws.book.shelf.order[..2].to_vec();
    let labels: Vec<_> = ids
        .iter()
        .map(|id| short_label(&a.ws.book.list[a.ws.book.find(id).unwrap()].name, 13))
        .collect();
    let frame = |a: &mut App, events| {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            predicted_dt: 0.05,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            a.ws.setup(ui);
            a.contexts(&ctx, screen, true);
        })
    };
    let click = |a: &mut App, label: &str| {
        for _ in 0..4 {
            frame(a, vec![]);
        }
        let pos = frame(a, vec![])
            .shapes
            .iter()
            .find_map(|s| {
                if let egui::Shape::Text(t) = &s.shape
                    && t.galley.text() == label
                {
                    Some(t.pos + t.galley.size() * 0.5)
                } else {
                    None
                }
            })
            .unwrap_or_else(|| panic!("Missing {label}"));
        frame(a, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                a,
                vec![Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: Default::default(),
                }],
            );
        }
        assert!(a.ws.panel == Some(Loadouts));
    };
    click(&mut a, "Add brushes");
    assert!(a.ws.loadout_search.is_some());
    click(&mut a, &labels[0]);
    click(&mut a, &labels[1]);
    assert_eq!(a.ws.prefs.active_set().ids, ids);
    click(&mut a, &labels[0]);
    click(&mut a, "Done");
    assert!(a.ws.loadout_search.is_none());
    let path = scratch("brush-picker").join("prefs.json");
    a.ws.prefs.write(&path).unwrap();
    let saved = Prefs::read(&path).unwrap();
    assert_eq!(saved.active_set().ids, ids[1..]);
}
#[test]
#[ignore = "Requires the owner's local J.Graffity pen set via PW_GRAFFITY_SET"]
fn procreate_graffity_set() {
    let path = PathBuf::from(std::env::var_os("PW_GRAFFITY_SET").unwrap());
    let rows = read_brush_batch(&[path], &Default::default()).unwrap();
    assert_eq!(rows.len(), 4);
    assert!(rows[0].brush.is_none() && rows[0].why.contains("Dual brush"));
    let mut shelf = Shelf::default();
    let ids = merge_brushes(&mut shelf, rows, Conflict::Skip).unwrap();
    assert_eq!(ids.len(), 3);
    let shelf: Shelf = serde_json::from_slice(&serde_json::to_vec(&shelf).unwrap()).unwrap();
    for (b, name) in shelf
        .custom
        .iter()
        .zip(["J new SD", "J.Graffity 2", "J.Graffity 1"])
    {
        assert_eq!(b.name, name);
        assert!(b.valid() && b.source.as_ref().unwrap().partial);
        let tip = b.recipe.tip.as_ref().unwrap();
        assert_eq!((tip.width, tip.height), (1024, 1024));
        assert_eq!(tip.pixels[0], 0);
        assert!(tip.pixels[512 * 1024 + 512] > 128);
        let mut d = Document::new(380, 160);
        d.layers.truncate(1);
        d.paint_recipe(
            1,
            proof_path(380., 160.),
            b.ink([0.2; 3]),
            b.recipe.clone(),
            72,
            false,
            None,
            0.,
        )
        .unwrap();
        let pixels = d.render(0, false);
        assert!(pixels.chunks_exact(4).any(|p| p[3] > 0));
        eprintln!("{} · library roundtrip and stroke passed", b.name);
    }
}
#[test]
fn brush_rejects_unsafe_input() {
    use std::io::Write;
    for filename in [
        "../Brush.archive",
        "launch.exe",
        "bad/../../Grain.png",
        "bad:stream/Brush.archive",
    ] {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        z.start_file(filename, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"bplist00").unwrap();
        let data = z.finish().unwrap().into_inner();
        assert!(archive(&data, &Default::default()).is_err())
    }
    assert!(brush_plist(b"bplist00").is_err());
}
#[test]
fn thousand_brush_library() {
    let mut book = Book::load(scratch("scaling").join("brushes.json"));
    let now = Instant::now();
    for i in 0..1200 {
        let mut b = book.list[0].clone();
        b.name = format!("Test {i}");
        b.id = format!("user-{i}");
        book.list.push(b);
    }
    book.save().unwrap();
    let save = now.elapsed();
    let now = Instant::now();
    let restored = Book::load(book.path);
    assert_eq!(restored.shelf.custom.len(), 1200);
    eprintln!("1200 presets save {save:?} load {:?}", now.elapsed());
}

#[test]
fn psd_gray_cmyk_and_alpha() {
    fn flat(mode: u16, planes: &[u8], profile: &[u8]) -> Vec<u8> {
        let mut v = b"8BPS\0\x01".to_vec();
        v.extend([0; 6]);
        v.extend((planes.len() as u16).to_be_bytes());
        v.extend(1u32.to_be_bytes());
        v.extend(1u32.to_be_bytes());
        v.extend(8u16.to_be_bytes());
        v.extend(mode.to_be_bytes());
        v.extend([0; 4]);
        let mut res = vec![];
        if !profile.is_empty() {
            res.extend(b"8BIM");
            res.extend(1039u16.to_be_bytes());
            res.extend([0; 2]);
            res.extend((profile.len() as u32).to_be_bytes());
            res.extend(profile);
            if profile.len() % 2 != 0 {
                res.push(0)
            }
        }
        v.extend((res.len() as u32).to_be_bytes());
        v.extend(res);
        v.extend([0; 6]);
        v.extend(planes);
        v
    }
    let job = TransferProgress::default();
    let gray = psd::read(&flat(1, &[143], &[]), false, &job)
        .unwrap()
        .doc
        .render(0, true);
    assert!(gray[0].abs_diff(143) < 2 && gray[0] == gray[1] && gray[1] == gray[2]);
    assert!(psd::read(&flat(4, &[0; 4], &[]), false, &job).is_err());
    let printer = Path::new("C:/Windows/System32/spool/drivers/color/RSWOP.icm");
    if printer.exists() {
        let profile = fs::read(printer).unwrap();
        let rgb = psd::read(&flat(4, &[0, 255, 255, 255], &profile), false, &job)
            .unwrap()
            .doc
            .render(0, true);
        eprintln!("SWOP cyan {rgb:?}");
        assert!(rgb[0] < rgb[1] && rgb[0] < rgb[2]);
    }
    let mut d = Document::new(8, 8);
    d.layers.truncate(1);
    d.edit_pixels(1, None, |s| s.px[0] = art::color([255, 0, 0], 0.5))
        .unwrap();
    let s = prowiggly_engine::FrameSample::legacy(0, false);
    let bytes = psd::encode(&d, 72., s, &job).unwrap();
    for merged in [true, false] {
        let im = psd::read(&bytes, merged, &job).unwrap().doc.render(0, true);
        assert_eq!(&im[..4], &[255, 0, 0, 128]);
        assert_eq!(im[7], 0);
    }
}
#[test]
fn exchange_cancel_guard_and_stale_library() {
    let mut a = app();
    let dir = scratch("guard");
    a.ws.book = Book::load(dir.join("brushes.json"));
    let t = &mut a.ws.transfer;
    t.stage(&a.ws.book, |_| Ok((vec![], Keys::new(), "Test".into())));
    let (_, h) = t.task.take().unwrap();
    let ExchangeView::Commit(stage) = h.join().unwrap().unwrap() else {
        panic!()
    };
    a.ws.book.shelf.order.swap(0, 1);
    assert!(a.install_library(*stage).is_err());
    assert!(!a.ws.book.path.exists());
    let j = TransferProgress::default();
    j.stop.store(true, AtomicOrder::Relaxed);
    assert!(Prepared::stage(&a.ws.book.path, &a.ws.book.shelf, &j).is_err());
    let p = dir.join("new.psd");
    let s = prowiggly_engine::FrameSample::legacy(0, false);
    assert!(psd::publish(&p, &a.doc, 72., s, &j).is_err());
    assert!(!p.exists());
    fs::write(&p, b"original").unwrap();
    assert!(psd::publish(&p, &a.doc, 72., s, &Default::default()).is_err());
    assert_eq!(fs::read(&p).unwrap(), b"original");
    a.desk.unsaved = true;
    a.ws.transfer.ready = Some((
        psd::Opened {
            doc: Document::new(512, 400),
            dpi: 212.,
            warnings: vec![],
        },
        "Test".into(),
    ));
    a.request_change(Intent::Psd);
    assert!(matches!(a.desk.pending, Some(Intent::Psd)));
    a.resolve_confirmation(None);
    assert_ne!(a.doc.width, 512);
    a.request_change(Intent::Psd);
    a.resolve_confirmation(Some(false));
    assert_eq!(a.doc.width, 512);
    assert_eq!(a.notes.data.dpi, Some(212.));
    assert!(a.modified());
}

impl App {
    fn setup_exchange_test(&mut self, ctx: &Context) {
        let mut d = Document::new(768, 512);
        d.layers.truncate(1);
        d.rename(1, "Gouache · morning haze").unwrap();
        d.edit_pixels(1, None, |p| {
            p.gradient(
                [0., 0.],
                [0., 320.],
                false,
                &[
                    (0., art::color([113, 188, 205], 1.)),
                    (0.66, art::color([255, 224, 174], 1.)),
                    (1., art::color([255, 169, 113], 1.)),
                ],
            );
            for (i, px) in p.px.iter_mut().enumerate() {
                let t = (((i as u32).wrapping_mul(2246822519) ^ (i as u32).wrapping_mul(41717))
                    % 31) as f32
                    / 500.
                    - 0.03;
                for x in &mut px[..3] {
                    *x = (*x as f32 + t * 255.).clamp(0., 255.) as u8
                }
            }
        })
        .unwrap();
        let id=crate::svg::import(&mut d,r##"<svg xmlns="http://www.w3.org/2000/svg" width="768" height="512">
 <defs>
 <linearGradient id="water" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#118698"/><stop offset="1" stop-color="#102f50"/></linearGradient>
 <linearGradient id="silk" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#fff8d9"/><stop offset="1" stop-color="#ffd9a0"/></linearGradient>
 </defs>
 <circle cx="309" cy="212" r="99" fill="#fff8da"/>
 <path d="M0 251Q56 243 109 275 Q174 280 233 316 L0 318Z" fill="#758b94"/>
 <path d="M0 284Q35 272 160 319H0Z M583 311 C650 300 676 230 768 236 V331H560Z" fill="#42627a"/>
 <path d="M661 303Q736 254 768 280V322H630Z" fill="#1c415b"/>
 <path d="M0 303 Q242 314 768 301V512H0Z" fill="url(#water)"/>
 <path d="M0 315Q196 310 398 321L244 325L407 330L143 335L318 329L191 324Z M225 352L376 347L325 354L367 357L246 359L278 355Z M184 378L353 369L304 379L363 382L135 388L243 380Z" fill="#ffcc8a"/>
 <path d="M312 325 Q444 338 610 311L570 347Q447 368 360 352Z" fill="#102b45"/>
 <path d="M336 333Q443 346 596 323L589 330Q414 350 340 336Z" fill="#f77b46"/>
 <path d="M479 68L446 331" stroke="#19384d" stroke-width="4"/>
 <path d="M479 69L448 77L477 83Z" fill="#e04530"/>
 <path d="M486 107 C489 174 509 238 591 299 Q542 295 465 315Z" fill="url(#silk)"/>
 <path d="M492 187Q511 253 575 294L473 307Q511 278 492 187Z" fill="#eeaf68"/>
 <path d="M471 89 C435 158 314 212 296 306 Q365 277 440 316 C405 243 467 163 471 89Z" fill="#ef432e"/>
 <path d="M299 302Q345 253 425 267L434 308Q363 275 299 302Z" fill="#af2831"/>
 <path d="M333 227 Q356 215 435 219 L431 233 Q360 222 324 240Z" fill="#fff4cb"/>
 <path d="M76 108 Q91 105 102 119 Q110 109 131 112Q108 113 101 126Q93 113 76 108Z M153 147Q161 145 171 152Q178 144 195 147Q178 149 171 157Q160 148 153 147Z" fill="#223c58"/>
 <path d="M0 421 Q172 386 392 418T768 371V512H0Z" fill="#11657a"/>
 <path d="M0 462C235 353 417 540 768 391V512H0Z" fill="#112f4b"/>
 <path d="M0 443Q104 381 267 425Q94 394 0 459Z M414 445 Q654 426 745 372Q669 444 414 445Z" fill="#51adb0"/>
 <path d="M370 364Q441 373 578 355 M421 387Q548 390 669 369 M161 468Q203 456 339 477" stroke="#ffd599" fill="none" stroke-width="4" stroke-linecap="round"/>
 </svg>"##).unwrap();
        let mut sc = d.scene(id).unwrap().clone();
        let sail = sc
            .items
            .iter()
            .position(|it| it.paths[0].nodes[0].p == [471., 89.])
            .unwrap();
        let last = sc.items.len() - 1;
        for (i, speed) in [(sail, 1), (last, 2), (15, 1)] {
            sc.items[i].wig = Some(BrushVariation {
                position: 2.,
                cycles: speed,
                phase_degrees: (i * 19 % 360) as u32,
                playback: BrushPlayback::Randomized,
            });
            sc.items[i].seed = 7919 * i as u32;
        }
        sc.items[last].variable = true;
        sc.items[last].taper = [0.3, 0.4];
        d.set_scene(id, sc).unwrap();
        d.rename(id, "Regatta · paths").unwrap();
        d.change_profile(prowiggly_engine::WorkingSpace::DisplayP3, true, 0)
            .unwrap();
        self.doc = d;
        self.path = "Regatta.pwg".into();
        self.notes.data.dpi = Some(300.);
        self.select(id);
        self.run("vnode", ctx);
        self.kit.vec_edit.pick(sail);
        self.dirty = true;
    }
}
