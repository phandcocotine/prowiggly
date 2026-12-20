use prowiggly_engine::*;

fn trace() -> Vec<Sample> {
    vec![
        Sample {
            x: 240.,
            y: 48.,
            pressure: 0.25,
            time: 0,
        },
        Sample {
            x: 275.,
            y: 48.,
            pressure: 1.,
            time: 100,
        },
    ]
}
#[test]
fn pressure_resampling_and_tiles() {
    let mut doc = Document::new(512, 128);
    let dabs = dabs(&trace(), Brush::default(), 7, false);
    assert_eq!(dabs.first().unwrap().x, 240.);
    assert_eq!(dabs.last().unwrap().x, 275.);
    assert!(dabs[0].radius < dabs.last().unwrap().radius);
    assert!(dabs.windows(2).all(|p| p[1].x - p[0].x <= 3.01));
    doc.paint(1, trace(), Brush::default(), 7, 3., false)
        .unwrap();
    assert_eq!(doc.layers[0].tiles.len(), 2);
    let rgba = doc.render(0, false);
    assert!((252..260).all(|x| rgba[(48 * 512 + x) * 4 + 3] > 0));
    assert_eq!(rgba[3], 0);
    assert!(doc.undo());
    assert!(doc.layers[0].tiles.is_empty());
    assert!(doc.redo());
    assert_eq!(doc.render(0, false), rgba);
}
#[test]
fn stable_motion_save_and_edit() {
    let mut doc = Document::new(512, 128);
    doc.paint(2, trace(), Brush::default(), 3, 0., false)
        .unwrap();
    let id = doc
        .paint(3, trace(), Brush::default(), 7, 7., false)
        .unwrap();
    doc.motion(2, None, 7.).unwrap();
    let frames: Vec<_> = (0..12).map(|f| doc.render(f, false)).collect();
    for f in [9, 1, 10, 0, 11, 7, 2, 3] {
        assert_eq!(doc.render(f, false), frames[f as usize]);
    }
    assert_eq!(doc.render(12, false), frames[0]);
    assert_ne!(frames[0], frames[1]);
    let clean = Document::decode(&doc.encode().unwrap()).unwrap();
    assert_eq!(clean.render(5, false), frames[5]);
    let brush = doc.layers[2].strokes[0].brush;
    let rest = doc.render(3, true);
    doc.motion(3, Some(id), 0.).unwrap();
    doc.motion(2, None, 0.).unwrap();
    assert_eq!(doc.render(3, false), rest);
    assert_eq!(doc.layers[2].strokes[0].id, id);
    assert_eq!(doc.layers[2].strokes[0].brush, brush);
    assert!(doc.undo());
    assert!(doc.redo());
    assert_eq!(doc.render(3, false), rest);
}
#[test]
fn malformed_checkpoints() {
    let doc = Document::new(128, 128);
    let mut bytes = doc.encode().unwrap();
    assert!(Document::decode(&bytes[..10]).is_err());
    bytes[3] = 255;
    assert!(Document::decode(&bytes).is_err());
}

#[test]
fn compositing_erase_and_static_coverage() {
    let mut doc = Document::new(256, 256);
    let point = |x, y| {
        vec![Sample {
            x,
            y,
            pressure: 1.,
            time: 0,
        }]
    };
    let red = Brush {
        color: [1., 0., 0.],
        opacity: 1.,
        ..Brush::default()
    };
    let blue = Brush {
        color: [0., 0., 1.],
        opacity: 0.5,
        ..red
    };
    let pixel = |image: &[u8]| -> [u8; 4] {
        let at = (100 * 256 + 100) * 4;
        image[at..at + 4].try_into().unwrap()
    };
    doc.paint(1, point(100.5, 100.5), red, 1, 0., false)
        .unwrap();
    assert_eq!(pixel(&doc.render(0, false)), [255, 0, 0, 255]);
    doc.paint(2, point(100.5, 100.5), blue, 2, 0., false)
        .unwrap();
    let mixed = pixel(&doc.render(0, false));
    assert_eq!(mixed, [187, 0, 188, 255]);
    assert_eq!(doc.render(0, false), doc.render(9, false));
    doc.paint(2, point(100.5, 100.5), red, 3, 0., true).unwrap();
    assert_eq!(pixel(&doc.render(0, false)), [255, 0, 0, 255]);
    doc.paint(1, point(100.5, 100.5), red, 3, 0., true).unwrap();
    assert_eq!(pixel(&doc.render(0, false)), [0, 0, 0, 0]);
}
#[test]
fn strokes_keep_explicit_order_and_state_on_failure() {
    let mut doc = Document::new(128, 128);
    let mut wrong = trace();
    wrong[0].time = 1_000;
    let before = doc.encode().unwrap();
    assert!(doc.paint(1, wrong, Brush::default(), 0, 0., false).is_err());
    assert_eq!(doc.encode().unwrap(), before);
    assert!(!doc.undo());
}
