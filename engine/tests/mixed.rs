use prowiggly_engine::{Brush, BrushPlayback, BrushVariation, Document, FrameSample, Sample};
fn line(x: f32, y: f32, end: f32) -> Vec<Sample> {
    [x, end]
        .into_iter()
        .enumerate()
        .map(|(i, x)| Sample {
            x,
            y,
            pressure: 1.,
            time: i as u32,
        })
        .collect()
}
fn ink(color: [f32; 3], radius: f32) -> Brush {
    Brush {
        color,
        radius,
        opacity: 1.,
        spacing: 1.,
        dry: false,
    }
}
fn at(buf: &[u8], x: usize, y: usize) -> [u8; 4] {
    let off = (128 * y + x) * 4;
    buf[off..off + 4].try_into().unwrap()
}
const RED: [f32; 3] = [1., 0., 0.];
const GREEN: [f32; 3] = [0., 1., 0.];
const BLUE: [f32; 3] = [0., 0., 1.];
#[test]
fn ordered_overpaint_mask_and_fresh_ink() {
    let mut d = Document::new(128, 96);
    d.paint(1, line(8., 48., 120.), ink(RED, 19.), 1, 0., false)
        .unwrap();
    let trace = line(25., 48., 108.);
    let id = d
        .paint_animated(
            1,
            trace.clone(),
            ink(BLUE, 11.),
            2,
            BrushVariation::default(),
        )
        .unwrap();
    d.paint(1, line(50., 48., 80.), ink(GREEN, 6.), 3, 0., false)
        .unwrap();
    let before = d.encode().unwrap();
    for f in 0..12 {
        let frame = d.render(f, false);
        assert_eq!(at(&frame, 10, 48), [255, 0, 0, 255]);
        assert_eq!(at(&frame, 32, 48), [0, 0, 255, 255]);
        assert_eq!(at(&frame, 64, 48), [0, 255, 0, 255]);
    }
    let cut = d
        .paint(1, line(63., 48., 65.), ink(RED, 8.), 4, 0., true)
        .unwrap();
    let erased = d.encode().unwrap();
    assert_eq!(&erased[..4], b"PWG7");
    assert!(d.motion(1, Some(cut), 9.).is_err());
    assert!(d.undo());
    assert_eq!(
        d.render(3, false),
        Document::decode(&before).unwrap().render(3, false)
    );
    assert!(d.redo());
    assert_eq!(erased, d.encode().unwrap());
    let mut d = Document::decode(&erased).unwrap();
    let source = d.layers[0].strokes[0].clone();
    assert_eq!(source.samples, trace);
    for position in [0., 3., 16.] {
        d.edit_animated(
            1,
            id,
            BrushVariation {
                position,
                cycles: 2,
                phase_degrees: 151,
                playback: BrushPlayback::Randomized,
            },
        )
        .unwrap();
        for f in 0..12 {
            for wiggle in [true, false] {
                let frame = d.render_sample(
                    FrameSample {
                        authored: 0,
                        motion: f,
                        wiggle,
                        rest: false,
                    },
                    None,
                );
                for x in 60..=68 {
                    assert_eq!(at(&frame, x, 48), [0; 4]);
                }
                assert_eq!(at(&frame, 76, 48), [0, 255, 0, 255]);
                assert_eq!(at(&frame, 10, 48), [255, 0, 0, 255]);
            }
        }
    }
    assert_eq!(d.layers[0].strokes[0].samples, source.samples);
    assert_eq!(d.layers[0].strokes[0].brush, source.brush);
    assert_eq!(d.authored_count(), 1);
    d.paint(1, line(60., 48., 68.), ink(BLUE, 2.), 5, 0., false)
        .unwrap();
    let mut saved = Document::decode(&d.encode().unwrap()).unwrap();
    for f in 0..12 {
        assert_eq!(at(&saved.render(f, false), 64, 48), [0, 0, 255, 255]);
    }
    saved.visibility(1, false).unwrap();
    assert_eq!(saved.render(0, false), vec![0; 128 * 96 * 4]);
    saved.visibility(1, true).unwrap();
    assert_eq!(saved.render(0, false), d.render(0, false));
}
#[test]
fn old_layers_and_duplicate_frames_remain_independent() {
    let mut d = Document::new(128, 96);
    let bg = d.add_background().unwrap();
    assert!(
        d.paint_animated(
            bg,
            line(8., 48., 110.),
            ink(RED, 18.),
            2,
            Default::default()
        )
        .is_err()
    );
    d.paint(bg, line(8., 48., 110.), ink(GREEN, 18.), 1, 0., false)
        .unwrap();
    d.paint(1, line(8., 48., 110.), ink(RED, 16.), 2, 0., false)
        .unwrap();
    d.paint_animated(
        3,
        line(8., 48., 110.),
        ink(BLUE, 10.),
        3,
        Default::default(),
    )
    .unwrap();
    d.add_frame(true).unwrap();
    let old = d.encode().unwrap();
    assert_eq!(&old[..4], b"PWG5");
    let mut d = Document::decode(&old).unwrap();
    d.select_frame(1);
    let original = d.render_thumbnail(0, true);
    assert_eq!(d.render_thumbnail(1, true), original);
    d.paint(3, line(63., 48., 65.), ink(GREEN, 7.), 4, 0., true)
        .unwrap();
    assert_eq!(at(&d.render_thumbnail(1, true), 64, 48), [255, 0, 0, 255]);
    d.paint(1, line(63., 48., 65.), ink(GREEN, 7.), 5, 0., true)
        .unwrap();
    for f in 0..12 {
        let frame = d.render_sample(
            FrameSample {
                authored: 1,
                motion: f,
                rest: false,
                wiggle: true,
            },
            None,
        );
        assert_eq!(at(&frame, 64, 48), [0, 255, 0, 255]);
        assert_eq!(at(&frame, 30, 48), [0, 0, 255, 255]);
    }
    assert_eq!(original, d.render_thumbnail(0, true));
    let bytes = d.encode().unwrap();
    let reopened = Document::decode(&bytes).unwrap();
    assert_eq!(reopened.authored_count(), 2);
    assert_eq!(reopened.layers.len(), 4);
    for frame in 0..2 {
        assert_eq!(
            reopened.render_thumbnail(frame, true),
            d.render_thumbnail(frame, true)
        );
    }
    let mut forged = bytes;
    forged[3] = b'5';
    assert!(Document::decode(&forged).is_err());
}
#[test]
fn soft_dry_eraser_matches_live_and_repeat_exports() {
    let mut d = Document::new(128, 96);
    d.paint(1, line(8., 48., 120.), ink(RED, 18.), 1, 0., false)
        .unwrap();
    let mut b = ink(BLUE, 8.);
    b.dry = true;
    b.opacity = 0.6;
    let mut path = line(8., 48., 120.);
    path[0].pressure = 0.25;
    d.paint_animated(1, path.clone(), b, 2, Default::default())
        .unwrap();
    let sample = FrameSample::legacy(4, false);
    let mut brush = ink(RED, 9.);
    brush.dry = true;
    brush.opacity = 0.35;
    let trace = line(62., 48., 65.);
    let marks = d.preview_dabs(&trace, brush, 31, true, None, sample);
    let preview = d.render_sample(sample, Some((1, &marks)));
    d.paint(1, trace, brush, 31, 0., true).unwrap();
    assert_eq!(preview, d.render_sample(sample, None));
    let loaded = Document::decode(&d.encode().unwrap()).unwrap();
    let stroke = &loaded.layers[0].strokes[0];
    assert_eq!(stroke.brush, b);
    assert_eq!(stroke.samples, path);
    let plan = d.export_plan(true).unwrap();
    for f in 0..plan.frames {
        assert_eq!(
            d.render_sample(plan.sample(f), None),
            loaded.render_sample(plan.sample(f), None)
        );
    }
}
