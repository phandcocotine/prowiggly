use prowiggly_engine::{Brush, Dab, Document, Sample, TILE, linear};
use prowiggly_gpu::Gpu;
use std::sync::Arc;

#[test]
fn hardware_renders_seams_alpha_erasure_and_dirty_tiles() {
    let backend = if std::env::var("PROWIGGLY_TEST_BACKEND").as_deref() == Ok("dx12") {
        wgpu::Backends::DX12
    } else {
        wgpu::Backends::VULKAN
    };
    let mut gpu = pollster::block_on(Gpu::new(backend)).expect("explicit hardware test adapter");
    let mut doc = Document::new(260, 11);
    let tile = |rgba: [u8; 4]| Arc::new(rgba.repeat((TILE * TILE) as usize));
    doc.layers[0].tiles.insert((0, 0), tile([32, 0, 0, 64]));
    doc.layers[0].tiles.insert((1, 0), tile([32, 0, 0, 64]));
    let layer = doc.layers[0].id;
    let first = gpu.render(&doc, 0, false, None).unwrap();
    let pixel = |data: &[u8], x: usize, y: usize| -> [u8; 4] {
        data[(y * 260 + x) * 4..][..4].try_into().unwrap()
    };
    assert_eq!(pixel(&first, 255, 3), pixel(&first, 256, 3));
    assert_eq!(pixel(&first, 255, 3), [188, 0, 0, 64]);
    assert_eq!(
        gpu.last_stats.uploaded_tile_bytes,
        2 * (TILE * TILE * 4) as u64
    );
    let steady = gpu.render(&doc, 0, false, None).unwrap();
    assert_eq!(first, steady);
    assert_eq!(gpu.last_stats.uploaded_tile_bytes, 0);
    assert_eq!(gpu.last_stats.dirty_pixels, 0);
    let erase = Dab {
        stamp: None,
        x: 256.0,
        y: 5.0,
        radius: 3.0,
        color: [0.0, 0.0, 0.0, 1.0],
        seed: 19,
        dry: false,
        erase: true,
    };
    let erased = gpu.render(&doc, 0, false, Some((layer, &[erase]))).unwrap();
    assert_eq!(pixel(&erased, 255, 4), [0; 4]);
    assert_eq!(pixel(&erased, 256, 4), [0; 4]);
    assert_eq!(pixel(&erased, 260 - 1, 0), pixel(&first, 260 - 1, 0));
    doc.layers[0].tiles.insert((1, 0), tile([0, 32, 0, 64]));
    let after = gpu.render(&doc, 0, false, None).unwrap();
    assert_eq!(gpu.last_stats.uploaded_tile_bytes, (TILE * TILE * 4) as u64);
    assert_eq!(pixel(&after, 255, 4), [188, 0, 0, 64]);
    assert_eq!(pixel(&after, 256, 4), [0, 188, 0, 64]);
    assert_eq!(gpu.last_stats.dirty_pixels, 8 * 11);

    let mut motion = Document::new(262, 257);
    motion.layers[1]
        .tiles
        .insert((0, 1), tile([0, 80, 64, 128]));
    motion.motion(2, None, 12.0).unwrap();
    motion
        .paint(
            3,
            vec![
                Sample {
                    x: 249.6,
                    y: 128.0,
                    pressure: 0.5,
                    time: 0,
                },
                Sample {
                    x: 260.7,
                    y: 138.6,
                    pressure: 0.85,
                    time: 28,
                },
            ],
            Brush {
                dry: true,
                opacity: 0.48,
                ..Brush::default()
            },
            7551,
            3.0,
            false,
        )
        .unwrap();
    let frame5 = gpu.render(&motion, 5, false, None).unwrap();
    let frame0 = gpu.render(&motion, 0, false, None).unwrap();
    assert_ne!(frame0, frame5);
    assert_eq!(frame0, gpu.render(&motion, 12, false, None).unwrap());
    assert_eq!(frame5, gpu.render(&motion, 5, false, None).unwrap());

    let cpu = motion.render(5, false);
    for (gpu, cpu) in frame5.chunks_exact(4).zip(cpu.chunks_exact(4)) {
        assert!(gpu[3].abs_diff(cpu[3]) <= 2);
        for c in 0..3 {
            let a = linear(gpu[c] as f32 / 255.0) * u32::from(gpu[3]) as f32;
            let b = linear(cpu[c] as f32 / 255.0) * u32::from(cpu[3]) as f32;
            assert!((a - b).abs() <= 2.0, "RGB premultiplied values {a} and {b}");
        }
    }
}

#[test]
fn direct_view_survives_simulated_cache_loss() {
    let backend = if std::env::var("PROWIGGLY_TEST_BACKEND").as_deref() == Ok("dx12") {
        wgpu::Backends::DX12
    } else {
        wgpu::Backends::VULKAN
    };
    let mut gpu = pollster::block_on(Gpu::new(backend)).unwrap();
    let mut doc = Document::new(260, 64);
    let brush = Brush {
        radius: 7.,
        ..Brush::default()
    };
    doc.paint(
        1,
        vec![Sample {
            x: 255.5,
            y: 15.,
            pressure: 1.,
            time: 0,
        }],
        brush,
        5,
        0.,
        false,
    )
    .unwrap();
    let checkpoint = doc.encode().unwrap();
    let _ = gpu.render_view(&doc, 0, false, None).unwrap();
    assert_eq!(gpu.last_stats.readback_bytes, 0);
    gpu.wait_idle().unwrap();
    let before = gpu.render(&doc, 0, false, None).unwrap();
    gpu.clear_resources();
    let _ = gpu.render_view(&doc, 0, false, None).unwrap();
    assert_eq!(gpu.last_stats.readback_bytes, 0);
    gpu.wait_idle().unwrap();
    assert_eq!(before, gpu.render(&doc, 0, false, None).unwrap());
    assert_eq!(checkpoint, doc.encode().unwrap());
}

#[test]
fn growing_wiggly_preview_with_mask() {
    use prowiggly_engine::{BrushVariation, FrameSample, Recipe};
    let backend = if std::env::var("PROWIGGLY_TEST_BACKEND").as_deref() == Ok("dx12") {
        wgpu::Backends::DX12
    } else {
        wgpu::Backends::VULKAN
    };
    let mut gpu = pollster::block_on(Gpu::new(backend)).unwrap();
    let mut d = Document::new(768, 512);
    d.style_many(&[1], |s| s.masked = true).unwrap();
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
        ..Default::default()
    };
    let path: Vec<_> = (0..6020)
        .map(|i| Sample {
            x: 384. + 320. * (i as f32 * 0.013).sin(),
            y: 256. + 197. * (i as f32 * 0.009).cos(),
            time: i * 4,
            pressure: 0.85,
        })
        .collect();
    let mut elapsed = Vec::new();
    for i in 0..18 {
        let start = std::time::Instant::now();
        let t = (i % 3) as u32 * d.frames / 3;
        let f = FrameSample::legacy(t, false);
        let marks = d.recipe_preview(
            &path[..6000 + i],
            brush,
            recipe.clone(),
            77,
            false,
            Some(BrushVariation::default()),
            f,
        );
        let live = Some((1, &marks[..]));
        gpu.render_sample(&d, f, live).unwrap();
        gpu.wait_idle().unwrap();
        if i >= 3 {
            elapsed.push(start.elapsed().as_secs_f64() * 1000.)
        }
        if i >= 15 {
            let got = gpu.render(&d, t, false, live).unwrap();
            let reference = d.render_sample(f, live);
            assert!(got.iter().zip(reference).all(|(a, b)| a.abs_diff(b) <= 1));
        }
    }
    elapsed.sort_by(f64::total_cmp);
    eprintln!(
        "6000 samples direct GPU including masked composite and device wait, median {:.2} ms max {:.2} ms",
        elapsed[7], elapsed[14]
    );
}
