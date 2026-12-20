use prowiggly_engine::{Brush, BrushPlayback, BrushVariation, Dab, Document, Sample, Stroke};

fn trace() -> Vec<Sample> {
    (0..=20)
        .map(|i| Sample {
            x: 18. + i as f32 * 4.,
            y: 42. + (i as f32 * 0.25).sin() * 12.,
            pressure: 0.3 + i as f32 * 0.03,
            time: i * 8,
        })
        .collect()
}

fn paint(doc: &mut Document, seed: u32, variation: BrushVariation) -> u64 {
    doc.paint_animated(
        3,
        trace(),
        Brush {
            dry: true,
            ..Brush::default()
        },
        seed,
        variation,
    )
    .unwrap()
}

fn positions(marks: &[Dab]) -> Vec<[f32; 2]> {
    marks.iter().map(|m| [m.x, m.y]).collect()
}

fn pose_order(stroke: &Stroke, frames: u32) -> Vec<usize> {
    let poses = [0, 1, 2].map(|pose| positions(&stroke.dabs_for_pose(pose, false)));
    (0..frames)
        .map(|frame| {
            let marks = positions(&stroke.dabs(frame, frames, false));
            poses.iter().position(|p| *p == marks).unwrap()
        })
        .collect()
}

#[test]
fn wiggle_moves_only_positions_and_keeps_original_pressure_and_grain() {
    let mut doc = Document::new(112, 80);
    paint(
        &mut doc,
        42,
        BrushVariation {
            position: 16.,
            ..BrushVariation::default()
        },
    );
    let stroke = &doc.layers[2].strokes[0];
    let base = stroke.dabs_for_pose(0, true);
    assert_eq!(stroke.samples, trace());
    let variants = [0, 1, 2].map(|pose| stroke.dabs_for_pose(pose, false));
    for variant in &variants {
        assert_ne!(positions(variant), positions(&base));
        assert_eq!(variant.len(), base.len());
        for (m, rest) in variant.iter().zip(&base) {
            assert_eq!(
                (m.radius, m.color, m.seed, m.dry, m.erase),
                (rest.radius, rest.color, rest.seed, rest.dry, rest.erase)
            );
        }
        for (shifted, original) in variant.windows(2).zip(base.windows(2)) {
            let gap_change = (shifted[1].y - shifted[0].y) - (original[1].y - original[0].y);
            assert!(gap_change.abs() < 1.);
        }
    }
    assert_ne!(positions(&variants[0]), positions(&variants[1]));
    assert_ne!(positions(&variants[1]), positions(&variants[2]));
    assert_ne!(positions(&variants[2]), positions(&variants[0]));
}

#[test]
fn independent_cycles_and_phase_keep_the_same_authored_times_across_fps() {
    let mut doc = Document::new(112, 80);
    paint(&mut doc, 7, BrushVariation::default());
    paint(
        &mut doc,
        7,
        BrushVariation {
            cycles: 3,
            phase_degrees: 120,
            ..BrushVariation::default()
        },
    );
    let strokes = &doc.layers[2].strokes;
    assert_eq!(
        pose_order(&strokes[0], 12),
        [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2]
    );
    assert_eq!(&pose_order(&strokes[1], 12)[..4], &[1, 1, 2, 0]);
    let frames = (0..12).map(|f| doc.render(f, false)).collect::<Vec<_>>();
    assert_eq!(doc.render(12, false), frames[0]);
    doc.set_timing(24, 1000, 4, 3).unwrap();
    for frame in [8, 2, 0, 11, 3, 6, 4, 9, 5, 1, 7, 10] {
        assert_eq!(doc.render(frame * 2, false), frames[frame as usize]);
    }
    assert_eq!(doc.render(24, false), frames[0]);
}

#[test]
fn randomized_cycles_reorder_only_three_seeded_poses_and_wrap() {
    let mut doc = Document::new(112, 80);
    let settings = BrushVariation {
        cycles: 4,
        playback: BrushPlayback::Randomized,
        ..BrushVariation::default()
    };
    paint(&mut doc, 18, settings);
    paint(&mut doc, 29, settings);
    let [stroke, other] = doc.layers[2].strokes.as_slice() else {
        panic!("two strokes")
    };
    let order = pose_order(stroke, 12);
    assert_ne!(order, pose_order(other, 12));
    for cycle in order.chunks_exact(3) {
        let mut set = cycle.to_vec();
        set.sort_unstable();
        assert_eq!(set, [0, 1, 2]);
    }
    assert!(order.windows(2).all(|pair| pair[0] != pair[1]));
    assert_ne!(order[11], order[0]);
    let decoded = Document::decode(&doc.snapshot().encode().unwrap()).unwrap();
    assert_eq!(pose_order(&decoded.layers[2].strokes[0], 12), order);
    for frame in [10, 3, 19, 0, 12] {
        assert_eq!(doc.render(frame, false), decoded.render(frame % 12, false));
    }
}

#[test]
fn selected_stroke_edits_are_undoable_and_undersampling_is_rejected() {
    let mut doc = Document::new(112, 80);
    doc.paint(1, trace(), Brush::default(), 6, 0., false)
        .unwrap();
    let first = paint(&mut doc, 9, BrushVariation::default());
    let second = paint(&mut doc, 10, BrushVariation::default());
    let changed = BrushVariation {
        position: 8.,
        cycles: 3,
        phase_degrees: 70,
        playback: BrushPlayback::Randomized,
    };
    doc.edit_animated(3, second, changed).unwrap();
    assert_eq!(doc.layers[2].strokes[0].id, first);
    assert_eq!(
        doc.layers[2].strokes[0].variation,
        Some(BrushVariation::default())
    );
    assert!(
        doc.edit_animated(
            3,
            second,
            BrushVariation {
                cycles: 5,
                ..changed
            }
        )
        .is_err()
    );
    assert!(
        doc.set_timing(12, 500, 1, 2)
            .unwrap_err()
            .contains(&format!("Stroke {second}"))
    );
    assert_eq!(doc.frames, 12);
    assert!(doc.undo());
    assert_eq!(
        doc.layers[2].strokes[1].variation,
        Some(BrushVariation::default())
    );
    assert!(doc.redo());
    assert_eq!(doc.layers[2].strokes[1].variation, Some(changed));
    let encoded = doc.snapshot().encode().unwrap();
    assert_eq!(&encoded[..4], b"PWG4");
    let loaded = Document::decode(&encoded).unwrap();
    for frame in 0..12 {
        assert_eq!(loaded.render(frame, false), doc.render(frame, false));
    }
}

#[test]
fn pwg3_migrates_old_global_speed_and_keeps_the_base_brush() {
    let mut source = Document::new(112, 80);
    let settings = BrushVariation {
        position: 6.,
        cycles: 3,
        ..BrushVariation::default()
    };
    paint(&mut source, 24, settings);
    let mut legacy = serde_json::to_value(&source).unwrap();
    legacy["brush_repeats"] = 3.into();
    legacy["layers"][2]["strokes"][0]["variation"] =
        serde_json::json!({ "position": 6., "thickness": 0.36, "texture": 0.75 });
    let raw = serde_json::to_vec(&legacy).unwrap();
    let payload = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 3);
    let bytes = [b"PWG3".as_slice(), &payload].concat();
    let loaded = Document::decode(&bytes).unwrap();
    let stroke = &loaded.layers[2].strokes[0];
    assert_eq!(stroke.variation, Some(settings));
    assert_eq!(stroke.brush, source.layers[2].strokes[0].brush);
    assert_eq!(stroke.samples, trace());
    for frame in 0..12 {
        assert_eq!(loaded.render(frame, false), source.render(frame, false));
    }
    assert_eq!(&loaded.encode().unwrap()[..4], b"PWG4");
    assert!(Document::decode(&[b"PWG2".as_slice(), &payload].concat()).is_err());
}
