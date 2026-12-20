struct TileOut {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) origin: vec2f,
}

fn corner(vertex: u32) -> vec2f {
    let corners = array<vec2f, 6>(
        vec2f(0., 0.), vec2f(0., 1.), vec2f(1., 0.),
        vec2f(1., 0.), vec2f(0., 1.), vec2f(1., 1.),
    );
    return corners[vertex];
}

@vertex
fn tile_vertex(
    @builtin(vertex_index) vertex: u32,
    @location(0) rect: vec4f,
    @location(1) origin: vec2f,
) -> TileOut {
    return TileOut(vec4f(rect.xy + corner(vertex) * rect.zw, 0., 1.), origin);
}

@group(0) @binding(0) var image: texture_2d<f32>;

@fragment
fn tile_fragment(in: TileOut) -> @location(0) vec4f {
    return textureLoad(image, vec2i(floor(in.position.xy - in.origin)), 0);
}

@fragment
fn clear_fragment() -> @location(0) vec4f {
    return vec4f(0.);
}

struct DabOut {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) center_radius: vec3f,
    @location(1) @interpolate(flat) rgba: vec4f,
    @location(2) @interpolate(flat) grain: vec2u,
}

@vertex
fn dab_vertex(
    @builtin(vertex_index) vertex: u32,
    @location(0) rect: vec4f,
    @location(1) center_radius: vec3f,
    @location(2) rgba: vec4f,
    @location(3) grain: vec2u,
) -> DabOut {
    return DabOut(vec4f(rect.xy + corner(vertex) * rect.zw, 0., 1.), center_radius, rgba, grain);
}

fn random_signed(seed: u32) -> f32 {
    var value = seed;
    value = (value ^ (value >> 16u)) * 0x7feb352du;
    value = (value ^ (value >> 15u)) * 0x846ca68bu;
    return f32((value ^ (value >> 16u)) >> 8u) / 8388608. - 1.;
}

@fragment
fn dab_fragment(in: DabOut) -> @location(0) vec4f {
    let delta = in.position.xy - in.center_radius.xy;
    var alpha = clamp(in.center_radius.z + 0.5 - length(delta), 0., 1.) * in.rgba.a;
    if in.grain.y != 0u {
        let texel = vec2u(max(vec2f(0.), floor(delta + vec2f(256.))));
        let grain = random_signed((texel.x * 0x1f123bb5u) ^ (texel.y * 0x5f356495u) ^ in.grain.x);
        alpha *= clamp((grain + 0.55) * 1.25, 0., 1.);
    }

    // Match quantization of the CPU reference's source dab before blending.
    return floor(vec4f(in.rgba.rgb * alpha, alpha) * 255. + 0.5) / 255.;
}
