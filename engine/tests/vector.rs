use prowiggly_engine::{WorkingSpace::*, vector::*, *};
fn square(x: f32) -> Contour {
    Contour::poly(&[[x, 12.], [x + 48., 12.], [x + 48., 60.], [x, 60.]], true)
}
fn art() -> (Document, u64) {
    let mut d = Document::new(128, 96);
    let id = d.add_vector("V").unwrap();
    let mut st = d.snapshot();
    st.set_scene(
        id,
        Scene {
            items: vec![Item {
                paths: vec![square(12.)],
                fill: Some([255, 0, 0, 255]),
                stroke: None,
                ..Default::default()
            }],
        },
    )
    .unwrap();
    d.install(st).unwrap();
    (d, id)
}
#[test]
fn cubic_split_trim_and_link() {
    let mut c = Contour::ellipse([0., 0.], [90., 80.]);
    let p = c.flatten(0.04);
    c.insert(0, 0.5);
    assert!(p.iter().any(|(q, _)| tools::dist(*q, c.nodes[1].p) < 0.02));
    c.nodes[1].handle(true, [45., 12.]);
    assert!(c.nodes[1].linked);
    c.trim(2);
    assert!(!c.closed);
    let b = c.trim(1).unwrap();
    assert_eq!(c.nodes[1].p, b.nodes[0].p);
}
#[test]
fn boolean_areas() {
    for (op, expected) in [3456., 1152., 1152., 2304.].into_iter().enumerate() {
        let cs = boolean(&square(0.), &square(24.), op).unwrap();
        let area = cs
            .iter()
            .map(|c| {
                c.flatten(0.1)
                    .windows(2)
                    .map(|p| p[0].0[0] * p[1].0[1] - p[1].0[0] * p[0].0[1])
                    .sum::<f32>()
                    * 0.5
            })
            .sum::<f32>()
            .abs();
        assert!((area - expected).abs() < 0.5, "{op} {area}");
    }
}
#[test]
fn pressure_and_curve_resize() {
    let mut it = Item {
        variable: true,
        width: 10.,
        paths: vec![Contour::poly(&[[0., 20.], [50., 20.], [100., 20.]], false)],
        ..Default::default()
    };
    it.paths[0].nodes[0].pressure = 0.2;
    let o = it.outline(0.1);
    assert!(o[0].nodes.iter().any(|n| (n.p[1] - 20.).abs() > 4.));
    assert!((o[0].nodes[0].p[1] - 20.).abs() < 2.);
    let (mut d, id) = art();
    it.paths = vec![Contour::ellipse([12., 12.], [80., 60.])];
    it.variable = false;
    d.set_scene(id, Scene { items: vec![it] }).unwrap();
    let before = d.render(0, true);
    d.canvas_edit(256, 192, [0.; 2], true, 2).unwrap();
    assert_eq!(d.scene(id).unwrap().items[0].width, 20.);
    assert_eq!(d.render(0, true).len(), before.len() * 4);
    assert!(d.scene(id).unwrap().items[0].paths[0].nodes.len() == 4);
}
#[test]
fn hybrid_motion_frame_reopen_undo() {
    let (mut d, id) = art();
    let mut s = d.scene(id).unwrap().clone();
    s.items[0].wig = Some(BrushVariation {
        playback: BrushPlayback::Randomized,
        ..Default::default()
    });
    let mut st = d.snapshot();
    st.set_scene(id, s.clone()).unwrap();
    d.install(st).unwrap();
    let a = d.render(0, false);
    assert_eq!(a, d.render(d.frames, false));
    assert_ne!(a, d.render(d.frames / 3, false));
    assert_eq!(d.scene(id).unwrap(), &s);
    assert!(d.undo());
    assert!(d.scene(id).unwrap().items[0].wig.is_none());
    assert!(d.redo());
    d.add_frame(true).unwrap();
    assert_eq!(d.scene(id).unwrap(), &s);
    let bytes = d.encode().unwrap();
    let b = Document::decode(&bytes).unwrap();
    assert_eq!(b.scene(id).unwrap(), &s);
    assert_eq!(b.authored_count(), 2);
    assert_eq!(b.render(0, false), a);
}
#[test]
fn icc_reference_and_roundtrip_warning() {
    let red =
        profiles::transform(&[255, 0, 0, 79], &LinearSrgb.icc(), &DisplayP3.icc(), 0).unwrap();
    for (x, y) in red.iter().zip([234, 51, 35, 79]) {
        assert!(x.abs_diff(y) <= 2, "{red:?}")
    }
    let p = profiles::proof(
        &[0, 255, 0, 80],
        DisplayP3,
        Some(&LinearSrgb.icc()),
        &DisplayP3.icc(),
        0,
        true,
    )
    .unwrap();
    assert_eq!(p, [255, 0, 179, 80]);
}
#[test]
fn assignment_conversion_history() {
    let (mut d, id) = art();
    let a = d.render(0, true);
    d.change_profile(DisplayP3, false, 0).unwrap();
    assert_eq!(d.render(0, true), a);
    assert!(d.undo());
    assert_eq!(d.working_space, LinearSrgb);
    d.change_profile(DisplayP3, true, 0).unwrap();
    assert_ne!(a, d.render(0, true));
    let b = Document::decode(&d.encode().unwrap()).unwrap();
    assert_eq!(b.working_space, DisplayP3);
    assert_eq!(b.scene(id), d.scene(id));
}
#[test]
fn local_print_profile() {
    let Ok(bytes) = std::fs::read("C:/Windows/System32/spool/drivers/color/RSWOP.icm") else {
        return;
    };
    let icc = moxcms::ColorProfile::new_from_slice(&bytes).unwrap();
    let p = profiles::transform(
        &[255, 255, 255, 255, 0, 0, 0, 255],
        &LinearSrgb.icc(),
        &icc,
        0,
    )
    .unwrap();
    println!("CMYK white and black {p:?}");
    assert!(p[..4].iter().all(|&i| i < 12) && p[7] > 100);
    let v = profiles::proof(
        &[255, 255, 255, 255, 0, 0, 0, 255],
        LinearSrgb,
        Some(&icc),
        &LinearSrgb.icc(),
        0,
        false,
    )
    .unwrap();
    assert!(v[0] > 225 && v[4] < 100, "{v:?}");
}

#[test]
fn cached_static_objects_under_animated_paths() {
    let (mut d, id) = art();
    let mut scene = d.scene(id).unwrap().clone();
    let mut top = scene.items[0].clone();
    top.paths = vec![square(35.)];
    top.fill = Some([0, 255, 0, 177]);
    top.wig = Some(Default::default());
    scene.items.push(top);
    let mut st = d.snapshot();
    st.set_scene(id, scene.clone()).unwrap();
    d.install(st).unwrap();
    for t in [0, 4, 8, 0, 8] {
        let f = FrameSample::legacy(t, false);
        let stage = d.resolve_vectors(f).unwrap();
        let layer = stage.layers.iter().find(|l| l.id == id).unwrap();
        assert!(layer.tiles == scene.render(128, 96, f, d.frames));
    }
}
