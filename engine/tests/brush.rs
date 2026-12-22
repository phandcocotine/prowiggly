use prowiggly_engine::*;
use std::sync::Arc;
fn trace() -> Vec<Sample> {
    [
        (14., 27., 0.25),
        (33., 14., 0.75),
        (48., 39., 1.),
        (82., 23., 0.4),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (x, y, pressure))| Sample {
        x,
        y,
        pressure,
        time: i as u32 * 22,
    })
    .collect()
}
fn ink() -> Brush {
    Brush {
        color: [0.8, 0.2, 0.3],
        spacing: 1.5,
        ..Default::default()
    }
}
fn pattern() -> Arc<Pattern> {
    Arc::new(Pattern::new(3, 3, vec![0, 60, 255, 255, 144, 22, 190, 34, 255]).unwrap())
}
fn proof(r: Recipe, seed: u32) -> Vec<u8> {
    let mut d = Document::new(96, 56);
    d.paint_recipe(1, trace(), ink(), Arc::new(r), seed, false, None, 0.)
        .unwrap();
    d.render(0, false)
}
#[test]
fn controls_change_real_pixels() {
    let base = Recipe {
        aspect: 0.6,
        grain: Some(pattern()),
        depth: 0.75,
        flow: 0.45,
        ..Default::default()
    };
    let image = proof(base.clone(), 9);
    macro_rules! check{($($key:ident:$v:expr),*)=>{$(assert_ne!(proof(Recipe{$key:$v,..base.clone()},9)==image,true,"{}",stringify!($key));)*}}
    check!(tip:Some(pattern()),square:true,angle:40.,orient:true,count:3,jitter:0.4,scatter:0.35,scale:4.,moving:true,grain_angle:48.,contrast:2.,depth:0.,smoothing:0.8,stabilize:0.4,streamline:0.5,pressure:[0.,0.52,0.7,0.8,1.],size_speed:0.4,alpha_speed:-0.6,size_pressure:0.,alpha_pressure:1.,start:0.38,end:0.38,flow:0.8,buildup:0.,hardness:0.1,edge:0.75,hue:0.2,saturation:0.6,brightness:0.4,opacity_jitter:0.9);
    let seed = Recipe {
        scatter: 0.5,
        jitter: 0.7,
        hue: 0.1,
        ..base
    };
    assert!(proof(seed.clone(), 9) == proof(seed.clone(), 9));
    assert!(proof(seed.clone(), 9) != proof(seed, 10));
}
#[test]
fn synthetic_pen_and_mouse() {
    let curve = [0., 0.4, 0.7, 0.9, 1.];
    assert_eq!(input_pressure(None, 0.85, None, curve, 0.8), 0.85);
    assert_eq!(input_pressure(Some(0.5), 0.85, None, curve, 0.), 0.7);
    let p = input_pressure(Some(0.5), 0.85, Some([27., 36.]), curve, 0.4);
    assert!((p - 0.9).abs() < 0.001);
    let m = stamps(
        &trace(),
        ink(),
        Arc::new(Recipe {
            start: 0.2,
            end: 0.5,
            ..Default::default()
        }),
        42,
        false,
    );
    assert!(m[0].radius < 0.2 && m.last().unwrap().radius < 0.2 && m.iter().any(|d| d.radius > 7.));
}
#[test]
fn coverage_limits_flow_opacity_layer() {
    let peak = |buildup, opacity, layer| {
        let mut d = Document::new(96, 56);
        d.paint_recipe(
            1,
            trace(),
            Brush { opacity, ..ink() },
            Arc::new(Recipe {
                flow: 0.25,
                buildup,
                count: 4,
                ..Default::default()
            }),
            8,
            false,
            None,
            0.,
        )
        .unwrap();
        d.style_many(&[1], |s| s.opacity = layer).unwrap();
        d.render(0, false)
            .chunks_exact(4)
            .map(|v| v[3])
            .max()
            .unwrap()
    };
    assert!(peak(0., 1., 1.) <= 64);
    assert!(peak(1., 1., 1.) > 220);
    assert!((125..=128).contains(&peak(1., 0.5, 1.)));
    assert!((62..=65).contains(&peak(1., 0.5, 0.5)));
}
#[test]
fn mixed_wiggle_erase_save_and_export() {
    let mut d = Document::new(96, 56);
    let mut r = Arc::new(Recipe {
        grain: Some(pattern()),
        depth: 0.8,
        scatter: 0.15,
        hue: 0.1,
        ..Default::default()
    });
    for v in [None, Some(BrushVariation::default())] {
        d.paint_recipe(1, trace(), ink(), r.clone(), 41, false, v, 0.)
            .unwrap();
    }
    let a = d.layers[0].strokes[0].dabs_for_pose(0, false);
    let b = d.layers[0].strokes[0].dabs_for_pose(1, false);
    assert!(a.iter().zip(&b).any(|(a, b)| a.x != b.x || a.y != b.y));
    for (a, b) in a.iter().zip(b) {
        assert_eq!((a.radius, a.color, a.seed), (b.radius, b.color, b.seed));
    }
    let before = d.render(0, false);
    Arc::make_mut(&mut r).hardness = 0.15;
    assert!(before == d.render(0, false));
    d.paint_recipe(1, trace(), ink(), r.clone(), 51, true, None, 0.)
        .unwrap();
    let after = d.render(0, false);
    assert!(
        before
            .chunks_exact(4)
            .zip(after.chunks_exact(4))
            .any(|(a, b)| b[3] < a[3] && b[3] > 0)
    );
    assert!(d.undo() && before == d.render(0, false));
    assert!(d.redo() && after == d.render(0, false));
    d.style_many(&[1], |s| s.alpha = true).unwrap();
    assert!(
        d.paint_recipe(1, trace(), ink(), r.clone(), 52, true, None, 0.)
            .is_err()
    );
    d.style_many(&[1], |s| {
        s.alpha = false;
        s.masked = true
    })
    .unwrap();
    d.mask_target = Some(1);
    d.paint_recipe(1, trace(), ink(), r.clone(), 51, false, None, 0.)
        .unwrap();
    d.mask_target = None;
    assert!(after != d.render(0, false));
    d.paint_recipe(2, trace(), ink(), r, 73, false, None, 0.)
        .unwrap();
    d.style_many(&[2], |s| s.clip = true).unwrap();
    let raw = d.encode().unwrap();
    assert_eq!(&raw[..4], b"PWG9");
    let copy = Document::decode(&raw).unwrap();
    for wig in [true, false] {
        let plan = d.export_plan(wig).unwrap();
        for i in 0..12 {
            let f = plan.sample(i);
            assert!(d.render_sample(f, None) == copy.render_sample(f, None));
        }
    }
    assert!(copy.render(0, false) != copy.render(4, false));
}
#[test]
fn shared_texture_extended_session() {
    let mut d = Document::new(256, 256);
    let start = std::time::Instant::now();
    let recipe = Arc::new(Recipe {
        grain: Some(Arc::new(
            Pattern::new(256, 256, (0..65536).map(|n| (n * 37) as u8).collect()).unwrap(),
        )),
        depth: 0.7,
        ..Default::default()
    });
    for i in 0..2048 {
        let mut path = trace();
        for s in &mut path {
            s.x += (i % 160) as f32;
            s.y += (i % 200) as f32;
        }
        d.paint_recipe(
            1,
            path,
            Brush {
                radius: 3.,
                spacing: 3.,
                ..ink()
            },
            recipe.clone(),
            i,
            i % 7 == 4,
            (i % 11 == 0 && i % 7 != 4).then(BrushVariation::default),
            0.,
        )
        .unwrap();
    }
    let elapsed = start.elapsed();
    let raw = d.encode().unwrap();
    let other = Document::decode(&raw).unwrap();
    let t = std::time::Instant::now();
    let im = d.render(4, false);
    eprintln!(
        "2048 retained marks incl textured erasure + wiggle, 256²: {:?} commit, {} bytes, {:?} CPU frame",
        elapsed,
        raw.len(),
        t.elapsed()
    );
    assert!(im == other.render(4, false));
    assert!(Arc::ptr_eq(
        other.layers[0].strokes[0].recipe.as_ref().unwrap(),
        other.layers[0].strokes[1].recipe.as_ref().unwrap()
    ));
}

#[test]
fn cached_pose_matches_export_across_edits() {
    let mut d = Document::new(96, 56);
    let mut cache = PoseCache::default();
    let r = Arc::new(Recipe {
        depth: 0.7,
        ..Default::default()
    });
    for n in 0..5 {
        if n == 3 {
            assert!(d.undo());
        } else if n == 4 {
            assert!(d.redo());
        } else {
            d.paint_recipe(
                1,
                trace(),
                ink(),
                r.clone(),
                n,
                n == 2,
                (n == 0).then(BrushVariation::default),
                0.,
            )
            .unwrap();
        }
        for i in [0, 4, 8, 12, 0, 4] {
            let f = FrameSample::legacy(i, false);
            let prepared = d
                .prepare_brush_layers(&mut cache, f, None)
                .unwrap()
                .unwrap();
            assert!(prepared.render_sample(f, None) == d.render_sample(f, None));
        }
    }
}

#[test]
fn excess_stamp_count_rejected_before_commit() {
    let mut d = Document::new(128, 128);
    let path = vec![
        Sample {
            x: 0.,
            y: 10.,
            pressure: 1.,
            time: 0,
        },
        Sample {
            x: 4050.,
            y: 20.,
            pressure: 1.,
            time: 4000,
        },
    ];
    for mode in [None, Some(BrushVariation::default())] {
        let result = d.paint_recipe(
            1,
            path.clone(),
            Brush {
                spacing: 0.5,
                ..ink()
            },
            Arc::new(Recipe {
                count: 8,
                ..Default::default()
            }),
            1,
            false,
            mode,
            0.,
        );
        assert!(result.unwrap_err().contains("spacing"));
        assert_eq!(d.content_id(), 0);
    }
}

#[test]
fn continuous_preview_cost() {
    let d = Document::new(768, 512);
    let recipe = Arc::new(Recipe {
        start: 0.08,
        end: 0.16,
        smoothing: 0.28,
        size_pressure: 0.92,
        ..Default::default()
    });
    let brush = Brush {
        radius: 8.,
        spacing: 2.,
        ..ink()
    };
    let path: Vec<_> = (0..6020)
        .map(|i| Sample {
            x: 384. + 320. * (i as f32 * 0.013).sin(),
            y: 256. + 197. * (i as f32 * 0.009).cos(),
            time: i * 4,
            pressure: 0.85,
        })
        .collect();
    let mut cache = PoseCache::default();
    let mut samples = Vec::new();
    for i in 0..18 {
        let start = std::time::Instant::now();
        let f = FrameSample::legacy((i % 3) as u32 * d.frames / 3, false);
        let dabs = d.recipe_preview(
            &path[..6000 + i],
            brush,
            recipe.clone(),
            99,
            false,
            Some(Default::default()),
            f,
        );
        let stage = d
            .prepare_brush_layers(&mut cache, f, Some((1, &dabs)))
            .unwrap()
            .unwrap();
        assert!(!stage.layers[0].tiles.is_empty());
        if i >= 3 {
            samples.push(start.elapsed().as_secs_f64() * 1000.);
        }
    }
    samples.sort_by(f64::total_cmp);
    eprintln!(
        "6000 samples, cycling all three poses, preview generation + tile preparation, median {:.2} ms max {:.2} ms",
        samples[7], samples[14]
    );
}

#[test]
fn growing_preview_matches_fresh_transfer() {
    let mut d = Document::new(513, 83);
    let r = Arc::new(Recipe {
        start: 0.06,
        end: 0.1,
        smoothing: 0.38,
        buildup: 0.2,
        ..Default::default()
    });
    let mut path: Vec<_> = (0..220)
        .map(|i| Sample {
            x: 12. + i as f32 * 2.4,
            y: 38. + 22. * (i as f32 * 0.1).cos(),
            pressure: 0.7,
            time: i * 6,
        })
        .collect();
    let mut cache = PoseCache::default();
    d.style_many(&[1], |s| s.masked = true).unwrap();
    for i in 0..19 {
        match i {
            5 => {
                d.paint(1, trace(), ink(), 93, 0., false).unwrap();
            }
            7 => {
                assert!(d.undo());
            }
            8 => {
                assert!(d.redo());
            }
            9 => path[2].x += 9.,
            11 => d.mask_target = Some(1),
            15 => {
                d.mask_target = None;
                d.style_many(&[1], |s| s.alpha = true).unwrap();
            }
            _ => {}
        }
        let f = FrameSample::legacy(i % 3 * d.frames / 3, false);
        let marks = d.recipe_preview(
            &path[..190 + i as usize],
            ink(),
            r.clone(),
            61,
            false,
            Some(Default::default()),
            f,
        );
        let live = Some((1, &marks[..]));
        let stage = d
            .prepare_brush_layers(&mut cache, f, live)
            .unwrap()
            .unwrap();
        assert!(
            stage.render_sample(f, None) == d.render_sample(f, live),
            "mismatch at {i}"
        );
    }
}

#[test]
fn long_gesture_round_trip_and_grouped_undo() {
    let mut d = Document::new(100, 100);
    let r = Arc::new(Recipe::default());
    let path: Vec<_> = (0..12000)
        .map(|i| Sample {
            x: 40. + 20. * (i as f32 * 0.01).cos(),
            y: 26.,
            pressure: 0.7,
            time: i,
        })
        .collect();
    let mut prev = None;
    for seed in 0..3 {
        d.paint_recipe(
            1,
            path.clone(),
            ink(),
            r.clone(),
            seed,
            false,
            Some(Default::default()),
            0.,
        )
        .unwrap();
        if let Some(p) = prev {
            d.join_ink_chunk(p);
        }
        prev = Some(d.content_id());
    }
    let saved = Document::decode(&d.encode().unwrap()).unwrap();
    assert!(d.undo());
    assert!(d.layers[0].strokes.is_empty());
    assert!(d.redo());
    assert_eq!(d.layers[0].strokes.len(), 3);
    let f = FrameSample::legacy(4, false);
    assert!(saved.render_sample(f, None) == d.render_sample(f, None));
}

fn surface_trace(pressure: f32) -> Vec<Sample> {
    [8., 128., 240., 314.]
        .into_iter()
        .enumerate()
        .map(|(i, x)| Sample {
            x,
            y: 36.,
            pressure,
            time: i as u32 * 100,
        })
        .collect()
}

#[test]
fn tooth_affects_pigment_without_the_background_and_builds_in_passes() {
    let b = Brush {
        radius: 22.,
        opacity: 1.,
        spacing: 1.,
        ..ink()
    };
    let draw = |doc: &mut Document, pressure| {
        doc.paint_recipe(
            1,
            surface_trace(pressure),
            b,
            Default::default(),
            27,
            false,
            None,
            0.,
        )
        .unwrap();
    };
    let coverage = |d: &Document| -> Vec<u8> {
        let image = d.render(0, true);
        (22..300).map(|x| image[(36 * 320 + x) * 4 + 3]).collect()
    };
    let mut profiles = Vec::new();
    for paper in Paper::ALL {
        let mut d = Document::new(320, 72);
        d.set_surface(paper, false).unwrap();
        let mut heavy = d.snapshot();
        draw(&mut d, 0.38);
        draw(&mut heavy, 0.94);
        let light = coverage(&d);
        let dark = coverage(&heavy);
        if paper == Paper::None {
            assert!(light.iter().all(|v| *v >= 254));
        } else {
            assert!(light.iter().any(|v| *v < 80), "{paper:?}");
            assert!(light.iter().any(|v| *v > 210));
            assert!(dark.iter().zip(&light).filter(|(a, b)| a > b).count() > 40);
            draw(&mut d, 0.38);
            assert!(coverage(&d).iter().zip(&light).any(|(a, b)| a > b));
            assert!(d.undo());
            assert_eq!(coverage(&d), light);
            let image = d.render(0, true);
            d.set_paper(Paper::None).unwrap();
            assert_eq!(image, d.render(0, true));
            d.paint_recipe(
                1,
                surface_trace(1.),
                b,
                Default::default(),
                27,
                true,
                None,
                0.,
            )
            .unwrap();
            assert!(coverage(&d).iter().all(|v| *v == 0));
        }
        assert!(!profiles.contains(&light));
        profiles.push(light);
    }
}

#[test]
fn paper_wiggle_live_commit_reopen_and_switch_match() {
    let mut d = Document::new(320, 72);
    d.set_surface(Paper::Cotton, false).unwrap();
    let mut cache = PoseCache::default();
    let b = Brush {
        radius: 16.,
        ..ink()
    };
    let r = Arc::new(Recipe {
        depth: 0.32,
        ..Default::default()
    });
    let samples = surface_trace(0.66);
    let wig = Some(BrushVariation::default());
    let mut expected = vec![];
    for i in [0, 4, 8] {
        let f = FrameSample::legacy(i, false);
        let marks = d.recipe_preview(&samples, b, r.clone(), 34, false, wig, f);
        let live = d
            .prepare_brush_layers(&mut cache, f, Some((1, &marks)))
            .unwrap()
            .unwrap();
        expected.push(live.render(i, false));
    }
    assert_ne!(expected[0], expected[1]);
    d.paint_recipe(1, samples, b, r, 34, false, wig, 0.)
        .unwrap();
    d.set_surface(Paper::Linen, false).unwrap();
    let opened = Document::decode(&d.encode().unwrap()).unwrap();
    for (i, image) in [0, 4, 8].into_iter().zip(expected) {
        let held = opened
            .prepare_brush_layers(&mut cache, FrameSample::legacy(i, false), None)
            .unwrap()
            .unwrap();
        assert!(opened.render(i, false) == image);
        assert!(held.render(i, false) == image);
    }
}
