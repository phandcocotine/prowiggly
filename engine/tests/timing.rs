#![allow(clippy::float_cmp)]
use prowiggly_engine::{Brush, Document, Sample, TILE, TILE_BYTES, srgb};
use std::sync::Arc;

#[test]
fn line_boil_clock_agrees_at_matching_timestamps() {
    let mut doc = Document::new(288, 72);
    let stroke_id = doc
        .paint(
            3,
            vec![
                Sample {
                    x: 8.,
                    y: 20.,
                    pressure: 0.4,
                    time: 0,
                },
                Sample {
                    x: 270.,
                    y: 41.,
                    pressure: 1.,
                    time: 70,
                },
            ],
            Brush {
                dry: true,
                ..Brush::default()
            },
            0x10108,
            4.,
            false,
        )
        .unwrap();
    doc.set_timing(12, 1000, 4, 3).unwrap();
    let low: Vec<_> = (0..12).map(|frame| doc.render(frame, false)).collect();
    let rest = doc.render(0, true);
    doc.set_timing(24, 1000, 4, 3).unwrap();
    assert_eq!(doc.layers[2].strokes[0].id, stroke_id);
    assert_eq!(doc.render(23, true), rest);
    for n in [9, 0, 6, 4, 2, 11, 1, 5, 3, 8, 10, 7] {
        let t = doc.timing();
        assert_eq!(t.pose(n * 2), n % 3);
        assert_eq!(doc.render(n * 2, false), low[n as usize]);
        assert_eq!(doc.render(n * 2 + 1, false), low[n as usize]);
    }
    assert_ne!(low[0], low[1]);
    assert_eq!(doc.render(24, false), low[0]);
    assert_eq!(doc.duration_ms(), 1000);
    assert!(doc.undo());
    assert_eq!(doc.fps, 12);
    assert!(doc.redo());
    assert_eq!(doc.fps, 24);
}

#[test]
fn misaligned_or_undersampled_timings_are_rejected_without_changes() {
    let mut doc = Document::new(5, 5);
    assert!(doc.set_timing(12, 500, 4, 3).is_err());
    assert!(doc.set_timing(12, 1001, 4, 3).is_err());
    assert!(doc.set_timing(48, 1000, 64, 16).is_err());
    assert_eq!((doc.fps, doc.frames, doc.duration_ms()), (12, 12, 1000));
    assert!(!doc.undo());
    doc.set_timing(24, 500, 4, 3).unwrap();
    assert_eq!((doc.fps, doc.frames, doc.duration_ms()), (24, 12, 500));
    assert_eq!(doc.timing().pose(11), 2);
    assert_eq!(doc.timing().pose(12), 0);
}

#[test]
fn phase_1_checkpoints_preserve_their_original_rate() {
    let old = include_bytes!("workflow-v1.pwg");
    let doc = Document::decode(old).expect("preserved Phase 1 demo");
    assert_eq!(doc.timing().repeats, 4);
    let mut serialized = serde_json::to_value(&doc).unwrap();
    let object = serialized.as_object_mut().unwrap();
    object.retain(|k, _| {
        matches!(
            k.as_str(),
            "width" | "height" | "fps" | "frames" | "layers" | "next_id"
        )
    });
    object.insert("fps".into(), 24.into());
    object.insert("frames".into(), 24.into());
    let json = serde_json::to_vec(&serialized).unwrap();
    let mut legacy = b"PWG1".to_vec();
    legacy.extend(miniz_oxide::deflate::compress_to_vec_zlib(&json, 3));
    let mut doc = Document::decode(&legacy).unwrap();
    assert_eq!(doc.duration_ms(), 1000);
    assert_eq!(doc.timing().repeats, 8);
    assert_eq!(doc.timing().pose(5), 2);
    assert_eq!(&doc.encode().unwrap()[..4], b"PWG1");
    doc.set_timing(24, 1000, 4, 3).unwrap();
    let encoded = doc.encode().unwrap();
    assert_eq!(&encoded[..4], b"PWG2");
    let result = Document::decode(&encoded).unwrap();
    assert_eq!(result.timing(), doc.timing());
    assert_eq!(result.render(6, false), doc.render(6, false));
}

#[test]
fn snapshot_shares_live_tiles_and_omits_edit_history() {
    let mut doc = Document::new(12, 12);
    doc.paint(
        1,
        vec![Sample {
            x: 4.,
            y: 4.,
            pressure: 1.,
            time: 0,
        }],
        Brush::default(),
        0,
        0.,
        false,
    )
    .unwrap();
    doc.set_timing(24, 1000, 4, 3).unwrap();
    let mut snapshot = doc.snapshot();
    assert!(!snapshot.undo());
    assert!(!snapshot.redo());
    assert_eq!(doc.timing(), snapshot.timing());
    assert!(Arc::ptr_eq(
        &doc.layers[0].tiles[&(0, 0)],
        &snapshot.layers[0].tiles[&(0, 0)]
    ));
    assert!(doc.undo());
    assert_eq!(snapshot.fps, 24);
}

#[test]
fn fractional_raster_uses_the_adjacent_tile_and_preserves_rest() {
    let mut doc = Document::new(8, 264);
    let layer = &mut doc.layers[1];
    let mut above = vec![0; TILE_BYTES];
    let at = (((TILE - 1) * TILE + 2) * 4) as usize;
    above[at..at + 4].copy_from_slice(&[128, 0, 0, 128]);
    let mut below = vec![0; TILE_BYTES];
    below[8..12].copy_from_slice(&[0, 0, 64, 64]);
    layer.tiles.insert((0, 0), Arc::new(above));
    layer.tiles.insert((0, 1), Arc::new(below));
    doc.motion(2, None, 0.5).unwrap();
    let frac = doc.render_fractional(6, false);
    let integer = doc.render(6, false);
    let at = ((255 * 8 + 2) * 4) as usize;
    let encode = |v| (255. * srgb(v)).round() as u8;
    assert_eq!(
        &frac[at..at + 4],
        &[encode(64. / 96.), 0, encode(32. / 96.), 96]
    );
    assert_eq!(&integer[at..at + 4], &[0, 0, 255, 64]);
    assert_eq!(doc.render_fractional(6, true), doc.render(6, true));
    assert_eq!(
        doc.render_fractional(12, false),
        doc.render_fractional(0, false)
    );
}
