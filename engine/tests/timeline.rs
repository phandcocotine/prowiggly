use prowiggly_engine::{Brush, BrushPlayback, BrushVariation, Document, FrameSample, Sample};

fn trace(x: f32, y: f32) -> Vec<Sample> {
    [x, x + 8., x + 16.]
        .into_iter()
        .enumerate()
        .map(|(i, x)| Sample {
            x,
            y,
            pressure: 0.75,
            time: i as u32 * 12,
        })
        .collect()
}

fn paint(doc: &mut Document, layer: u64, x: f32, y: f32) {
    doc.paint(layer, trace(x, y), Brush::default(), 1, 0., false)
        .unwrap();
}

fn wiggle(doc: &mut Document, y: f32, cycles: u32) -> u64 {
    doc.paint_animated(
        3,
        trace(30., y),
        Brush::default(),
        23,
        BrushVariation {
            position: 9.,
            cycles,
            playback: BrushPlayback::Randomized,
            phase_degrees: 70,
        },
    )
    .unwrap()
}

#[test]
fn frame_edits_duplicate_reorder_delete_and_undo_independently() {
    let mut doc = Document::new(96, 72);
    paint(&mut doc, 1, 16., 18.);
    let first = wiggle(&mut doc, 36., 1);
    let original = doc.render_thumbnail(0, false);
    doc.add_frame(true).unwrap();
    assert_eq!(doc.selected_frame(), 1);
    assert_eq!(doc.render_thumbnail(1, false), original);
    let second = doc.editing_layers().find(|l| l.id == 3).unwrap().strokes[0].id;
    assert_ne!(first, second);
    doc.edit_animated(
        3,
        second,
        BrushVariation {
            cycles: 2,
            ..BrushVariation::default()
        },
    )
    .unwrap();
    paint(&mut doc, 1, 16., 56.);
    let changed = doc.render_thumbnail(1, false);
    assert_ne!(changed, original);
    assert_eq!(doc.render_thumbnail(0, false), original);
    doc.move_frame(0).unwrap();
    assert_eq!(doc.render_thumbnail(0, false), changed);
    doc.delete_frame().unwrap();
    assert_eq!(doc.authored_count(), 1);
    assert_eq!(doc.render_thumbnail(0, false), original);
    assert!(doc.delete_frame().is_err());
    assert!(doc.undo());
    assert_eq!(doc.render_thumbnail(0, false), changed);
    assert!(doc.undo());
    assert_eq!(doc.selected_frame(), 1);
    assert_eq!(doc.render_thumbnail(0, false), original);
    assert!(doc.redo());
    assert!(doc.redo());
    assert_eq!(doc.authored_count(), 1);
}

#[test]
fn blank_frames_share_background_and_round_trip_without_ghosts() {
    let mut doc = Document::new(96, 72);
    let background = doc.add_background().unwrap();
    paint(&mut doc, background, 15., 16.);
    paint(&mut doc, 1, 14., 32.);
    doc.add_frame(false).unwrap();
    assert!(doc.render_thumbnail(1, false).iter().all(|&b| b == 0));
    let backdrop = doc.render_thumbnail(1, true);
    assert!(backdrop.iter().any(|&b| b != 0));
    assert_ne!(doc.render_thumbnail(0, true), backdrop);
    paint(&mut doc, background, 55., 16.);
    assert_ne!(doc.render_thumbnail(1, true), backdrop);
    let background_arc = |frame| {
        doc.authored_layers(frame)
            .find(|l| l.id == background)
            .unwrap()
            .tiles
            .values()
            .next()
            .unwrap()
    };
    assert!(std::sync::Arc::ptr_eq(background_arc(0), background_arc(1)));
    assert!(doc.motion(background, None, 6.).is_err());
    let bytes = doc.snapshot().encode().unwrap();
    assert_eq!(&bytes[..4], b"PWG5");
    let reopened = Document::decode(&bytes).unwrap();
    assert_eq!(reopened.authored_count(), 2);
    assert_eq!(
        reopened.render_thumbnail(0, true),
        doc.render_thumbnail(0, true)
    );
    assert_eq!(
        reopened.render_thumbnail(1, true),
        doc.render_thumbnail(1, true)
    );
}

#[test]
fn independent_clocks_export_a_closed_loop_and_exclusion_preserves_artwork() {
    let mut doc = Document::new(96, 72);
    doc.set_authored_fps(8).unwrap();
    paint(&mut doc, 1, 15., 16.);
    wiggle(&mut doc, 27., 1);
    wiggle(&mut doc, 44., 3);
    doc.add_frame(false).unwrap();
    paint(&mut doc, 1, 61., 16.);
    wiggle(&mut doc, 55., 2);
    doc.add_frame(false).unwrap();
    paint(&mut doc, 1, 45., 16.);
    let before = doc.encode().unwrap();

    let both = doc.export_plan(true).unwrap();
    assert_eq!((both.fps, both.frames), (24, 72));
    assert_eq!(both.sample(both.frames), both.sample(0));
    assert_eq!(both.sample(3).authored, 1);
    assert_eq!(both.sample(9).authored, 0);
    assert_ne!(both.sample(9).motion, both.sample(0).motion);
    let still = doc.export_plan(false).unwrap();
    assert_eq!((still.fps, still.frames), (8, 3));
    assert_eq!(
        (0..3).map(|i| still.sample(i).authored).collect::<Vec<_>>(),
        [0, 1, 2]
    );
    let base = doc.render_sample(still.sample(0), None);
    assert_eq!(base, doc.render_thumbnail(0, true));
    assert_ne!(doc.render_sample(both.sample(0), None), base);
    assert_eq!(
        doc.render_sample(both.sample(72), None),
        doc.render_sample(both.sample(0), None)
    );
    assert_eq!(doc.encode().unwrap(), before);
}

#[test]
fn live_wiggle_uses_the_same_pose_as_the_committed_stroke() {
    let mut doc = Document::new(96, 72);
    let brush = Brush::default();
    let variation = BrushVariation {
        position: 9.,
        cycles: 2,
        ..BrushVariation::default()
    };
    let sample = FrameSample {
        authored: 0,
        motion: 5,
        wiggle: true,
        rest: false,
    };
    let samples = trace(30., 36.);
    let live = doc.preview_dabs(&samples, brush, 23, false, Some(variation), sample);
    let before_commit = doc.render_sample(sample, Some((3, &live)));
    doc.paint_animated(3, samples, brush, 23, variation)
        .unwrap();
    assert_eq!(doc.render_sample(sample, None), before_commit);
    assert_ne!(
        doc.render_sample(
            FrameSample {
                wiggle: false,
                ..sample
            },
            None
        ),
        before_commit
    );
    assert_eq!(doc.authored_count(), 1);
}
