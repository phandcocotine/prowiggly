//! Restricted, offline SVG bridge. No system fonts, scripting, linked files or network.
use super::*;
use prowiggly_engine::{
    Blend, Picture, WorkingSpace, profiles,
    tools::{Pt, ResultT},
    vector::*,
};
use std::fmt::Write;
use std::sync::Arc;
use tiny_skia::{PathSegment as Seg, Point, Transform as Tr};
fn xy(t: Tr, x: f32, y: f32) -> Pt {
    let mut p = Point::from_xy(x, y);
    t.map_point(&mut p);
    [p.x, p.y]
}
fn contours(data: &tiny_skia::Path, t: Tr) -> ResultT<Vec<Contour>> {
    let point = |p: Point| xy(t, p.x, p.y);
    let mut out: Vec<Contour> = vec![];
    for seg in data.segments() {
        if let Seg::MoveTo(p) = seg {
            out.push(Contour::poly(&[point(p)], false));
            continue;
        }
        let c = out.last_mut().ok_or("Missing path start")?;
        let a = c.nodes.last_mut().ok_or("Empty SVG path")?;
        match seg {
            Seg::LineTo(p) => c.nodes.push(Node::at(point(p))),
            Seg::QuadTo(b, p) => {
                a.out = mix(a.p, point(b), 2. / 3.);
                let mut n = Node::at(point(p));
                n.incoming = mix(n.p, point(b), 2. / 3.);
                c.nodes.push(n);
            }
            Seg::CubicTo(b, d, p) => {
                a.out = point(b);
                let mut n = Node::at(point(p));
                n.incoming = point(d);
                c.nodes.push(n);
            }
            Seg::Close => {
                c.closed = true;
                if c.nodes.len() > 1 && c.nodes[0].p == c.nodes.last().unwrap().p {
                    let last = c.nodes.pop().unwrap();
                    c.nodes[0].incoming = last.incoming;
                }
            }
            _ => (),
        }
    }
    Ok(out)
}
fn ink(c: usvg::Color, a: f32) -> Ink {
    [c.red, c.green, c.blue, (a * 255.).round() as u8]
}
fn parse_path(p: &usvg::Path, group: u32, opacity: f32, clip: &[Contour]) -> ResultT<Item> {
    let t = p.abs_transform();
    let mut it = Item {
        paths: contours(p.data(), t)?,
        stroke: None,
        group,
        opacity,
        clip: clip.to_vec(),
        ..Default::default()
    };
    if let Some(f) = p.fill() {
        let a = f.opacity().get();
        it.evenodd = f.rule() == usvg::FillRule::EvenOdd;
        let grad = |base: &usvg::BaseGradient, radial: bool, start: Pt, end: Pt| {
            let tr = t.pre_concat(base.transform());
            Gradient {
                radial,
                a: xy(tr, start[0], start[1]),
                b: xy(tr, end[0], end[1]),
                stops: base
                    .stops()
                    .iter()
                    .map(|s| (s.offset().get(), ink(s.color(), s.opacity().get() * a)))
                    .collect(),
            }
        };
        it.fill = Some(match f.paint() {
            usvg::Paint::Color(c) => ink(*c, a),
            usvg::Paint::LinearGradient(g) => {
                it.gradient = Some(grad(g, false, [g.x1(), g.y1()], [g.x2(), g.y2()]));
                [0; 4]
            }
            usvg::Paint::RadialGradient(g) => {
                if (g.cx() - g.fx()).abs() > 0.001 || (g.cy() - g.fy()).abs() > 0.001 {
                    return Err("Offset radial focal points are unsupported".into());
                }
                it.gradient = Some(grad(
                    g,
                    true,
                    [g.cx(), g.cy()],
                    [g.cx() + g.r().get(), g.cy()],
                ));
                [0; 4]
            }
            _ => return Err("Pattern fills are unsupported".into()),
        });
    }
    if let Some(s) = p.stroke() {
        let usvg::Paint::Color(color) = s.paint() else {
            return Err("Use solid SVG strokes".into());
        };
        it.stroke = Some(ink(*color, s.opacity().get()));
        let scale = (t.sx * t.sy - t.kx * t.ky).abs().sqrt();
        it.width = s.width().get() * scale;
        it.dash = s
            .dasharray()
            .unwrap_or(&[])
            .iter()
            .map(|v| v * scale)
            .collect();
        it.offset = s.dashoffset() * scale;
        it.cap = match s.linecap() {
            usvg::LineCap::Butt => 0,
            usvg::LineCap::Round => 1,
            _ => 2,
        };
        it.join = match s.linejoin() {
            usvg::LineJoin::Round => 1,
            usvg::LineJoin::Bevel => 2,
            _ => 0,
        };
    }
    Ok(it)
}
enum Piece {
    Paths(Scene),
    Image(Picture),
}
fn walk(
    g: &usvg::Group,
    id: u32,
    serial: &mut u32,
    alpha: f32,
    clip: &[Contour],
    out: &mut Vec<Piece>,
) -> ResultT<()> {
    let opacity = g.opacity().get() * alpha;
    if g.mask().is_some() || !g.filters().is_empty() || g.blend_mode() != usvg::BlendMode::Normal {
        return Err("SVG mask, filter or blend group unsupported".into());
    }
    if opacity < 1. && g.children().len() > 1 {
        return Err("Isolated group opacity needs separate layers".into());
    }
    let mut local = Vec::new();
    if let Some(c) = g.clip_path() {
        if !clip.is_empty() || c.clip_path().is_some() {
            return Err("Nested clips are unsupported".into());
        }
        for child in c.root().children() {
            let usvg::Node::Path(p) = child else {
                return Err("Use plain paths inside an SVG clip".into());
            };
            local.extend(contours(
                p.data(),
                g.abs_transform()
                    .pre_concat(c.transform())
                    .pre_concat(p.abs_transform()),
            )?);
        }
    }
    let clip = if local.is_empty() { clip } else { &local };
    for child in g.children() {
        *serial += 1;
        if *serial > 4096 {
            return Err("Too many SVG elements".into());
        }
        match child {
            usvg::Node::Group(group) => {
                let tag = if group.children().len() > 1 {
                    *serial
                } else {
                    id
                };
                walk(group, tag, serial, opacity, clip, out)?;
            }
            usvg::Node::Path(p) => {
                if !p.is_visible() {
                    continue;
                }
                let it = parse_path(p, id, opacity, clip)?;
                if !matches!(out.last(), Some(Piece::Paths(_))) {
                    out.push(Piece::Paths(Scene::default()));
                }
                if let Some(Piece::Paths(scene)) = out.last_mut() {
                    scene.items.push(it);
                }
            }
            usvg::Node::Image(i) => {
                if !clip.is_empty() {
                    return Err("Clipped embedded images are unsupported".into());
                }
                let data = match i.kind() {
                    usvg::ImageKind::PNG(d) | usvg::ImageKind::JPEG(d) => d,
                    _ => return Err("Only embedded PNG and JPEG are accepted".into()),
                };
                let t = i.abs_transform();
                if t.sx <= 0. || t.ky.abs() + t.kx.abs() + (t.sx - t.sy).abs() > 0.001 {
                    return Err("Use proportional, unrotated embedded images".into());
                }
                let (w, h) = (i.size().width() as u32, i.size().height() as u32);
                if w as u64 * h as u64 > 16777216 {
                    return Err("Embedded image too large".into());
                }
                if out
                    .iter()
                    .filter_map(|p| match p {
                        Piece::Image(im) => Some(im.rgba.len()),
                        _ => None,
                    })
                    .sum::<usize>()
                    + w as usize * h as usize * 4
                    > 64 << 20
                {
                    return Err("Embedded SVG image budget exceeded".into());
                }
                let mut image = image::load_from_memory(data)
                    .map_err(|e| e.to_string())?
                    .to_rgba8()
                    .into_raw();
                for p in image.chunks_exact_mut(4) {
                    p[3] = (p[3] as f32 * opacity).round() as u8;
                }
                out.push(Piece::Image(Picture {
                    w,
                    h,
                    x: t.tx,
                    y: t.ty,
                    scale: t.sx,
                    rgba: Arc::new(image),
                    icc: Default::default(),
                }));
            }
            _ => return Err("Convert SVG text to outlines first".into()),
        }
    }
    Ok(())
}
pub fn import(doc: &mut Document, xml: &str) -> ResultT<u64> {
    if xml.len() > 12 << 20 {
        return Err("SVG file exceeds 12 MiB".into());
    }
    let tree = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            nodes_limit: 32768,
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())?;
    for (index, node) in tree.descendants().filter(|n| n.is_element()).enumerate() {
        if index > 8192 || node.ancestors().take(65).count() > 64 {
            return Err("SVG is too complex".into());
        }
        let name = node.tag_name().name();
        if !matches!(
            name,
            "svg"
                | "g"
                | "title"
                | "desc"
                | "defs"
                | "linearGradient"
                | "radialGradient"
                | "stop"
                | "clipPath"
                | "path"
                | "rect"
                | "ellipse"
                | "circle"
                | "polyline"
                | "polygon"
                | "line"
                | "image"
        ) {
            return Err(format!("Unsupported SVG element <{name}>"));
        }
        for a in node.attributes() {
            let v = a.value().trim();
            let attr = a.name();
            if attr.starts_with("on")
                || attr == "href"
                    && !(v.starts_with('#')
                        || name == "image"
                            && (v.starts_with("data:image/png;base64,")
                                || v.starts_with("data:image/jpeg;base64,")))
                || v.to_ascii_lowercase().contains("javascript:")
                || v.split("url(")
                    .skip(1)
                    .any(|x| !x.trim_start().starts_with('#'))
                || matches!(
                    attr,
                    "filter" | "mask" | "marker-start" | "marker-end" | "vector-effect"
                )
            {
                return Err(format!("Unsafe or unsupported SVG attribute {attr}"));
            }
        }
    }
    let mut opts = usvg::Options::default();
    opts.image_href_resolver.resolve_string = Box::new(|_, _| None);
    opts.image_href_resolver.resolve_data = Box::new(|mime, buf, _| match mime {
        "image/png" => Some(usvg::ImageKind::PNG(buf)),
        "image/jpeg" => Some(usvg::ImageKind::JPEG(buf)),
        _ => None,
    });
    let tree = usvg::Tree::from_str(xml, &opts).map_err(|e| e.to_string())?;
    let mut pieces = vec![];
    walk(tree.root(), 0, &mut 0, 1., &[], &mut pieces)?;
    let mut d = doc.snapshot();
    let mut selected = None;
    let scale = (d.width as f32 / tree.size().width())
        .min(d.height as f32 / tree.size().height())
        .min(1.);
    for piece in pieces {
        match piece {
            Piece::Paths(mut scene) => {
                scene.transform(|p| mul(p, scale), scale);
                convert_scene(&mut scene, WorkingSpace::LinearSrgb, d.working_space)?;
                let id = d.add_vector("SVG paths")?;
                d.set_scene(id, scene)?;
                selected = Some(id);
            }
            Piece::Image(mut im) => {
                if d.working_space != WorkingSpace::LinearSrgb {
                    im.rgba = Arc::new(profiles::transform(
                        &im.rgba,
                        &WorkingSpace::LinearSrgb.storage(),
                        &d.working_space.storage(),
                        0,
                    )?);
                }
                im.x *= scale;
                im.y *= scale;
                im.scale *= scale;
                let id = d.add_layer(LayerKind::Raster)?;
                d.rename(id, "Embedded image")?;
                d.tool_layer(id)?.image = Some(im);
                selected.get_or_insert(id);
            }
        }
    }
    let id = selected.ok_or("No supported visible SVG geometry")?;
    doc.install(d)?;
    Ok(id)
}
fn convert_scene(s: &mut Scene, a: WorkingSpace, b: WorkingSpace) -> ResultT<()> {
    if a == b {
        return Ok(());
    }
    let list: Vec<_> = s
        .items
        .iter_mut()
        .flat_map(|i| {
            i.fill.iter_mut().chain(i.stroke.iter_mut()).chain(
                i.gradient
                    .iter_mut()
                    .flat_map(|g| g.stops.iter_mut().map(|p| &mut p.1)),
            )
        })
        .collect();
    let colors: Vec<_> = list.iter().flat_map(|v| v.iter().copied()).collect();
    if !colors.is_empty() {
        let result = profiles::transform(&colors, &a.storage(), &b.storage(), 0)?;
        for (c, co) in list.into_iter().zip(result.chunks_exact(4)) {
            c.copy_from_slice(co)
        }
    }
    Ok(())
}
fn path_text(paths: &[Contour]) -> String {
    let mut d = String::new();
    for c in paths {
        let Some(p) = c.nodes.first() else { continue };
        write!(d, "M{} {}", p.p[0], p.p[1]).unwrap();
        let n = c.nodes.len();
        for i in 0..n - 1 + c.closed as usize {
            let a = &c.nodes[i];
            let b = &c.nodes[(i + 1) % n];
            if a.p == a.out && b.incoming == b.p {
                write!(d, "L{} {}", b.p[0], b.p[1]).unwrap();
            } else {
                write!(
                    d,
                    "C{} {} {} {} {} {}",
                    a.out[0], a.out[1], b.incoming[0], b.incoming[1], b.p[0], b.p[1]
                )
                .unwrap();
            }
        }
        if c.closed {
            d.push('Z')
        }
    }
    d
}
fn hex(c: Ink) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}
fn emit(s: &mut String, it: &Item, id: usize) -> ResultT<()> {
    if it.blend != Blend::Normal {
        return Err("Static SVG supports Normal object blending only".into());
    }
    let mut clip = String::new();
    if !it.clip.is_empty() {
        write!(
            s,
            "<defs><clipPath id='c{id}'><path d='{}'/></clipPath></defs>",
            path_text(&it.clip)
        )
        .unwrap();
        clip = format!("clip-path='url(#c{id})'")
    }
    let mut fill = "none".to_string();
    let mut alpha = 1.;
    if let Some(c) = it.fill {
        fill = hex(c);
        alpha = c[3] as f32 / 255.;
        if let Some(g) = &it.gradient {
            let [x, y] = g.a;
            let [u, v] = g.b;
            let (tag, atts) = if g.radial {
                (
                    "radialGradient",
                    format!(
                        "cx='{x}' cy='{y}' r='{}'",
                        prowiggly_engine::tools::dist(g.a, g.b)
                    ),
                )
            } else {
                (
                    "linearGradient",
                    format!("x1='{x}' y1='{y}' x2='{u}' y2='{v}'"),
                )
            };
            write!(s,"<defs><{tag} id='g{id}' gradientUnits='userSpaceOnUse' color-interpolation='linearRGB' {atts}>").unwrap();
            for (t, c) in &g.stops {
                write!(
                    s,
                    "<stop offset='{t}' stop-color='{}' stop-opacity='{}'/>",
                    hex(*c),
                    c[3] as f32 / 255.
                )
                .unwrap();
            }
            write!(s, "</{tag}></defs>").unwrap();
            fill = format!("url(#g{id})");
            alpha = 1.;
        }
    }
    let rule = if it.evenodd { "evenodd" } else { "nonzero" };
    write!(s, "<g opacity='{}' {clip}>", it.opacity).unwrap();
    if it.fill.is_some() || !it.variable {
        write!(
            s,
            "<path d='{}' fill='{fill}' fill-opacity='{alpha}' fill-rule='{rule}' ",
            path_text(&it.paths)
        )
        .unwrap();
        if let Some(c) = it.stroke.filter(|_| !it.variable) {
            write!(s,"stroke='{}' stroke-width='{}' stroke-opacity='{}' stroke-linecap='{}' stroke-linejoin='{}' ",hex(c),it.width,c[3] as f32/255.,["butt","round","square"][it.cap],["miter","round","bevel"][it.join]).unwrap();
            if !it.dash.is_empty() {
                write!(
                    s,
                    "stroke-dasharray='{}' stroke-dashoffset='{}' ",
                    it.dash
                        .iter()
                        .map(f32::to_string)
                        .collect::<Vec<_>>()
                        .join(" "),
                    it.offset
                )
                .unwrap();
            }
        }
        s.push_str("/>");
    }
    if let Some(c) = it.stroke.filter(|_| it.variable) {
        write!(
            s,
            "<path d='{}' fill='{}' fill-opacity='{}'/>",
            path_text(&it.outline(0.08)),
            hex(c),
            c[3] as f32 / 255.
        )
        .unwrap();
    }
    s.push_str("</g>");
    Ok(())
}
fn base64(buf: &[u8]) -> String {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for block in buf.chunks(3) {
        let n = u32::from_be_bytes([
            0,
            block[0],
            *block.get(1).unwrap_or(&0),
            *block.get(2).unwrap_or(&0),
        ]);
        for i in 0..4 {
            s.push(if i > block.len() {
                '='
            } else {
                alphabet[(n >> (18 - 6 * i) & 63) as usize] as char
            });
        }
    }
    s
}
pub fn export(d: &Document, frame: usize, pose: u32, wiggle: bool) -> ResultT<String> {
    let (w, h) = (d.width, d.height);
    let mut s = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' width='{w}' height='{h}' viewBox='0 0 {w} {h}'><title>ProWiggly static frame {}</title>",
        frame + 1
    );
    let f = FrameSample {
        authored: frame,
        motion: pose,
        rest: false,
        wiggle,
    };
    let mut id = 0;
    for l in d.authored_layers(frame).filter(|l| d.effective(l.id)) {
        if l.style.clip || l.style.masked || l.style.blend != Blend::Normal {
            return Err("SVG cannot preserve paint-layer masks, clipping stacks or layer blend modes. Export PNG or simplify a copy.".into());
        }
        if let Some(scene) = &l.vector {
            let mut scene = scene.as_ref().clone();
            convert_scene(&mut scene, d.working_space, WorkingSpace::LinearSrgb)?;
            let mut group = 0;
            for it in &mut scene.items {
                if group != it.group {
                    if group != 0 {
                        s.push_str("</g>")
                    }
                    group = it.group;
                    if group != 0 {
                        s.push_str("<g>")
                    }
                }
                it.opacity *= l.style.opacity;
                let shift = it.pose(f, d.frames);
                it.map(|p| plus(p, shift), 1.);
                id += 1;
                emit(&mut s, it, id)?;
            }
            if group != 0 {
                s.push_str("</g>")
            }
        } else if !l.tiles.is_empty() || !l.strokes.is_empty() || l.image.is_some() {
            let mut solo = d.snapshot();
            solo.isolate_for_svg(frame, l.id);
            let mut px = solo.render_sample(f, None);
            if d.working_space != WorkingSpace::LinearSrgb {
                px = profiles::transform(
                    &px,
                    &d.working_space.storage(),
                    &WorkingSpace::LinearSrgb.storage(),
                    0,
                )?;
            }
            let mut png = Vec::new();
            image::ImageEncoder::write_image(
                image::codecs::png::PngEncoder::new(&mut png),
                &px,
                w,
                h,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| e.to_string())?;
            write!(
                s,
                "<image width='{w}' height='{h}' xlink:href='data:image/png;base64,{}'/>",
                base64(&png)
            )
            .unwrap();
        }
        if s.len() > 12 << 20 {
            return Err("Hybrid SVG exceeds 12 MiB. Use a smaller document.".into());
        }
    }
    s.push_str("</svg>");
    Ok(s)
}
