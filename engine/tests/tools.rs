use prowiggly_engine::{tools::*, *};
use std::sync::Arc;
fn rect(w: u32, h: u32, a: Pt, b: Pt) -> Mask {
    Mask::shape(w, h, &shape_path(1, a, b, 0., 4))
}
fn trace() -> Vec<Sample> {
    vec![
        Sample {
            x: 2.,
            y: 8.,
            pressure: 1.,
            time: 0,
        },
        Sample {
            x: 30.,
            y: 8.,
            pressure: 1.,
            time: 50,
        },
    ]
}
#[test]
fn mask_coverage_combine_and_clipped_motion() {
    let mut m = rect(32, 16, [0., 0.], [16., 16.]);
    let right = rect(32, 16, [8., 0.], [24., 16.]);
    let mut add = m.clone();
    add.combine(&right, 1);
    assert_eq!(add.at(23, 1), 1.);
    add.combine(&m, 2);
    assert_eq!(add.at(15, 1), 0.);
    m.combine(&right, 3);
    m.morph(1);
    assert_eq!(m.region(), Some([[7., 0.], [17., 16.]]));
    m.morph(-1);
    m.feather(1);
    assert!(m.at(8, 4) > 0. && m.at(8, 4) < 1.);
    let mut d = Document::new(32, 16);
    let r = Arc::new(Recipe {
        clip: Some(Arc::new(m.clone())),
        ..Default::default()
    });
    d.paint_recipe(
        1,
        trace(),
        Brush::default(),
        r,
        9,
        false,
        Some(BrushVariation::default()),
        0.,
    )
    .unwrap();
    let other = Document::decode(&d.encode().unwrap()).unwrap();
    for f in [0, 4, 8] {
        let img = d.render(f, false);
        assert_eq!(img, other.render(f, false));
        assert!(
            img.chunks_exact(4)
                .enumerate()
                .all(|(i, p)| p[3] == 0 || m.data[i] > 0)
        );
    }
    assert!(
        d.warp_layer(1, &Warp::new([[0.; 2], [32., 16.]]), None)
            .is_err()
    );
}
#[test]
fn fill_boundaries_gradient_and_tolerance() {
    let mut s = Surface::blank(25, 25);
    for y in 0..25 {
        s.px[y * 25 + 12] = [255; 4]
    }
    s.px[0] = [0, 0, 0, 3];
    let fill = s.flood([3., 5.], 2, true, 0, 0, false);
    assert_eq!(fill.at(0, 0), 0.);
    assert_eq!(fill.at(14, 0), 0.);
    assert_eq!(s.flood([3., 5.], 4, false, 0, 0, false).at(14, 0), 1.);
    s.px[12 * 25 + 12] = [0; 4];
    assert_eq!(s.flood([3., 5.], 4, true, 1, 0, false).at(18, 4), 0.);
    s.gradient(
        [0., 0.],
        [24., 0.],
        false,
        &[(0., [0, 0, 0, 255]), (1., [255; 4])],
    );
    assert_eq!(s.get(12, 1)[0], 133);
}
#[test]
fn warp_interpolation_and_mesh() {
    let mut s = Surface::blank(12, 12);
    s.px[13] = [255; 4];
    assert_eq!(s.sample(1.5, 1., 1)[0], 128);
    assert_eq!(s.sample(1., 1., 2), [255; 4]);
    let mut t = Warp::new([[0., 0.], [12., 12.]]);
    t.offset = [2., 1.];
    assert_eq!(t.apply(&s, None, 12, 12).get(3, 2), [255; 4]);
    for n in [1, 3] {
        t.grid(n);
        assert_eq!(t.apply(&s, None, 12, 12).get(3, 2), [255; 4]);
        t.nodes[0] = [3., 3.];
        assert_ne!(t.apply(&s, None, 12, 12).get(3, 2), [255; 4]);
    }
}
#[test]
fn canvas_history_shared_and_motion() {
    let mut d = Document::new(32, 16);
    d.add_background().unwrap();
    d.paint_recipe(
        1,
        trace(),
        Brush::default(),
        Arc::new(Recipe::default()),
        17,
        false,
        Some(BrushVariation::default()),
        0.,
    )
    .unwrap();
    d.set_hold(3).unwrap();
    d.add_frame(false).unwrap();
    assert_eq!(d.frame_at(0, 1, 2), 0);
    assert_eq!(d.frame_at(0, 1, 3), 1);
    assert_eq!(d.export_plan(true).unwrap().sample(9).authored, 1);
    let mut stage = d.snapshot();
    stage.canvas_edit(40, 24, [4., 4.], false, 1).unwrap();
    d.install(stage).unwrap();
    assert!(d.editing_layers().all(|l| l.strokes.is_empty()));
    d.select_frame(0);
    let s = d.editing_layers().find(|l| l.id == 1).unwrap().strokes[0].clone();
    assert_eq!(s.samples[0].x, 6.);
    assert!(s.variation.is_some());
    assert!(d.undo());
    assert_eq!(d.width, 32);
    assert!(d.redo());
    assert_eq!(d.height, 24);
    let restored = Document::decode(&d.encode().unwrap()).unwrap();
    assert_eq!(restored.hold(0), 3);
}
#[test]
fn filters_smear_liquify() {
    let mut s = Surface::blank(32, 16);
    s.px[8 * 32 + 12] = [64, 32, 8, 255];
    let orig = s.clone();
    let mut e = Effect::new(5);
    e.v[0] = 1.;
    s.effect(&e);
    assert_eq!(s.get(12, 8), [128, 64, 16, 255]);
    s.effect(&Effect::new(6));
    assert!(s.get(11, 8)[3] > 0 && s.get(12, 8)[3] < 255);
    let mut p = orig.clone();
    p.deform(&orig, &[[10., 8.], [13., 8.]], 0, 10., 1., None);
    assert_ne!(p.px, orig.px);
    p.deform(&orig, &[[10., 8.], [12., 8.]], 5, 10., 1., None);
    assert_eq!(p.get(12, 8), orig.get(12, 8));
    let marks = stamps(
        &trace(),
        Brush::default(),
        Arc::new(Recipe::default()),
        7,
        false,
    );
    p = orig.clone();
    p.smear(None, &marks, 0.8, false, None);
    assert_ne!(p.px, orig.px);
    for i in 0..10 {
        let mut p = orig.clone();
        let mut fx = Effect::new(i);
        if i < 3 || i == 5 {
            fx.v[0] = 0.2
        }
        if i == 0 {
            fx.v[0] = 90.
        }
        if i == 3 {
            fx.v[1] = 0.8
        }
        if i == 4 {
            fx.v[1] = 2.
        }
        p.effect(&fx);
        assert_ne!(p.px == orig.px, true, "filter {i}");
        assert!(p.px.iter().all(|q| q[..3].iter().all(|&v| v <= q[3])))
    }
}
#[test]
fn assist_and_quickshape() {
    for kind in [1, 3, 5] {
        let path = shape_path(kind, [2., 3.], [70., 90.], 0., 6);
        assert_eq!(recognize(&path).unwrap().0, kind)
    }
    assert_eq!(
        recognize(&[[0., 0.], [20., 20.], [30., 30.], [50., 50.], [61., 61.]])
            .unwrap()
            .0,
        0
    );
    assert_eq!(symmetry([1., 4.], [5., 5.], 3, 6)[3], [9., 6.]);
    assert_eq!(symmetry([1., 4.], [5., 5.], 4, 8).len(), 8);
    assert_eq!(guide([0., 0.], [5., 1.], &[[10., 0.], [0., 10.]]), [5., 0.]);
}

#[test]
fn pinned_mesh_preserves_feathered_opacity() {
    let mut s = Surface::blank(48, 48);
    s.px.fill([35, 40, 44, 160]);
    let mut mask = rect(48, 48, [9., 9.], [39., 39.]);
    mask.feather(3);
    let mut w = Warp::new(mask.region().unwrap());
    w.grid(3);
    w.nodes[5][1] -= 3.;
    w.nodes[6][0] += 2.;
    w.filter = 2;
    assert!(
        w.apply(&s, Some(&mask), 48, 48)
            .px
            .iter()
            .all(|&p| p == [35, 40, 44, 160])
    );
}
