use prowiggly_engine::*;
fn dot(x: f32) -> Vec<Sample> {
    vec![Sample {
        x,
        y: 8.,
        pressure: 1.,
        time: 0,
    }]
}
fn brush() -> Brush {
    Brush {
        radius: 3.,
        opacity: 1.,
        color: [1., 0., 0.],
        dry: false,
        ..Default::default()
    }
}
fn alpha(d: &Document, x: usize) -> u8 {
    d.render_sample(
        FrameSample {
            authored: d.selected_frame(),
            ..FrameSample::legacy(0, true)
        },
        None,
    )[(8 * d.width as usize + x) * 4 + 3]
}
#[test]
fn stack_mask_history() {
    let mut d = Document::new(32, 16);
    d.layers.truncate(1);
    d.paint(1, dot(8.), brush(), 1, 0., false).unwrap();
    let copy = d.duplicate_layer(1).unwrap();
    d.rename(copy, "Light").unwrap();
    d.style_many(&[1, copy], |s| s.group = "Wood".into())
        .unwrap();
    d.reorder(copy, 0).unwrap();
    assert_eq!(d.layers[0].name, "Light");
    d.remove_layers(&[copy]).unwrap();
    d.undo();
    assert_eq!(d.layers.len(), 2);
    d.redo();
    d.style_many(&[1], |s| {
        s.alpha = true;
        s.masked = true
    })
    .unwrap();
    d.paint(1, dot(20.), brush(), 1, 0., false).unwrap();
    assert_eq!(alpha(&d, 20), 0);
    d.add_frame(true).unwrap();
    d.mask_target = Some(1);
    d.paint(1, dot(8.), brush(), 1, 0., false).unwrap();
    assert_eq!(alpha(&d, 8), 0);
    d.undo();
    assert_eq!(alpha(&d, 8), 255);
    d.redo();
    let bytes = d.encode().unwrap();
    assert_eq!(&bytes[..4], b"PWG8");
    let mut reopened = Document::decode(&bytes).unwrap();
    assert_eq!(alpha(&reopened, 8), 255);
    reopened.select_frame(1);
    assert_eq!(alpha(&reopened, 8), 0);
    reopened.mask_target = Some(1);
    reopened.paint(1, dot(8.), brush(), 1, 0., true).unwrap();
    assert_eq!(alpha(&reopened, 8), 255);
    reopened.style_many(&[1], |s| s.locked = true).unwrap();
    assert!(reopened.paint(1, dot(1.), brush(), 1, 0., false).is_err());
}
#[test]
fn merge_preserves_motion_or_requires_conversion() {
    let mut d = Document::new(32, 16);
    d.layers.truncate(1);
    let a = d.add_layer(LayerKind::Raster).unwrap();
    d.paint_animated(a, dot(8.), brush(), 2, BrushVariation::default())
        .unwrap();
    let before = d.render(2, false);
    d.merge_down(a, false).unwrap();
    assert_eq!(before, d.render(2, false));
    assert_eq!(d.layers[0].strokes.len(), 1);
    let b = d.add_layer(LayerKind::Raster).unwrap();
    d.paint(b, dot(21.), brush(), 1, 0., false).unwrap();
    d.style_many(&[b], |s| s.clip = true).unwrap();
    assert_eq!(alpha(&d, 21), 0);
    d.style_many(&[b], |s| s.clip = false).unwrap();
    assert!(d.merge_down(b, false).is_err());
    let img = d.render(0, false);
    d.merge_down(b, true).unwrap();
    assert_eq!(img, d.render(0, false));
    d.undo();
    assert_eq!(d.layers[0].strokes.len(), 1);
}
#[test]
fn independent_vectors() {
    // Neutral pairs reduce the nonseparable modes to the appropriate luminance.
    let expected = [
        0.75, 0.1875, 0.8125, 0.375, 0.25, 0.75, 0.375, 0.625, 1., 0., 1., 0.5, 0.625, 0.25, 0.25,
        0.25, 0.75,
    ];
    for ((mode, _), reference) in MODES.into_iter().zip(expected) {
        let got = blend([0.25; 3], [0.75; 3], mode);
        assert!((got[0] - reference).abs() < 1e-5, "{mode:?} {got:?}")
    }
    assert_eq!(blend([0.; 3], [1.; 3], Blend::ColorDodge), [0.; 3]);
    assert_eq!(blend([1.; 3], [0.; 3], Blend::ColorBurn), [1.; 3]);
    // Luminances 0.362 and 0.471, chroma ranges 0.4 and 0.2.
    for (mode, expected) in [
        (Blend::Hue, [0.62, 0.22, 0.42]),
        (Blend::Saturation, [0.281, 0.381, 0.481]),
        (Blend::Color, [0.491, 0.291, 0.391]),
        (Blend::Luminosity, [0.309, 0.509, 0.709]),
    ] {
        let got = blend([0.2, 0.4, 0.6], [0.6, 0.4, 0.5], mode);
        for (a, b) in got.into_iter().zip(expected) {
            assert!((a - b).abs() < 1e-5, "{mode:?} {got:?}");
        }
    }
    let mut dst = [0, 0, 128, 128];
    composite_pixel(&mut dst, &[128, 0, 0, 128], 0.5, Blend::Multiply);
    assert_eq!(dst, [32, 0, 96, 160]);
    let color = blend([0.5; 3], [1., 0., 0.], Blend::Color);
    assert!((color[0] - 1.).abs() < 1e-5 && (color[1] - 2. / 7.).abs() < 1e-5);
}
#[test]
fn extended_mixed() {
    let now = std::time::Instant::now();
    let mut d = Document::new(768, 512);
    d.layers.truncate(1);
    let mut b = brush();
    b.radius = 1.5;
    for i in 0..4096 {
        let trace = (0..32)
            .map(|t| Sample {
                x: 4. + (i % 110) as f32 * 6. + t as f32 * 0.25,
                y: 8. + (i / 110) as f32 * 10.,
                time: t,
                pressure: 0.85,
            })
            .collect();
        if i % 8 == 0 {
            d.paint_animated(1, trace, b, i, BrushVariation::default())
                .unwrap();
        } else {
            d.paint(1, trace, b, i, 0., i % 5 == 0).unwrap();
        }
    }
    let elapsed = now.elapsed();
    let render = std::time::Instant::now();
    let a = d.render(3, false);
    let ms = render.elapsed();
    let bytes = d.encode().unwrap();
    let loaded = Document::decode(&bytes).unwrap();
    assert_eq!(loaded.layers[0].strokes.len(), 4096);
    assert_eq!(loaded.render(3, false), a);
    eprintln!(
        "4096 operations 131072 samples at 768x512 in {elapsed:?}, render {ms:?}, checkpoint {} bytes, bounded history accounting {} bytes",
        bytes.len(),
        d.history_bytes()
    );
}

#[test]
fn cached_stack_with_mask_and_clip() {
    let mut d = Document::new(517, 135);
    d.layers.truncate(1);
    for x in [8., 289., 514.] {
        d.paint(1, dot(x), brush(), 22, 0., false).unwrap();
    }
    let upper = d.duplicate_layer(1).unwrap();
    d.style_many(&[upper], |s| {
        s.blend = Blend::SoftLight;
        s.clip = true;
        s.opacity = 0.7;
    })
    .unwrap();
    d.style_many(&[1], |s| s.masked = true).unwrap();
    let mut cache = PresentationCache::default();
    let f = FrameSample::legacy(0, true);
    let mut prior = None;
    for i in 0..9 {
        match i {
            2 => {
                d.mask_target = Some(1);
                d.paint(1, dot(8.), brush(), 97, 0., false).unwrap();
            }
            3 => assert!(d.undo()),
            4 => assert!(d.redo()),
            5 => d.layers[0].visible = false,
            6 => d.layers[0].visible = true,
            7 => d
                .style_many(&[upper], |s| s.blend = Blend::Multiply)
                .unwrap(),
            8 => {
                d.style_many(&[upper], |s| s.clip = false).unwrap();
                d.reorder(upper, 0).unwrap();
            }
            _ => {}
        }
        let cached = d.cached_presentation(&mut cache, f, None);
        assert!(
            cached.render_sample(f, None) == d.render_sample(f, None),
            "stack {i}"
        );
        let tile = cached.layers[0].tiles.get(&(1, 0)).cloned();
        if (1..=4).contains(&i) {
            assert!(std::sync::Arc::ptr_eq(
                prior.as_ref().unwrap(),
                tile.as_ref().unwrap()
            ));
        }
        prior = tile;
    }
}
