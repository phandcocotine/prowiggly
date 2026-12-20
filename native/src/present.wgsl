@group(0) @binding(0) var artwork: texture_2d<f32>;
@group(0) @binding(1) var art_filter: sampler;

@group(0) @binding(2) var proof: texture_3d<f32>;
struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex fn vertex(@location(0) pos: vec2<f32>, @location(1) uv:vec2<f32>) -> VertexOut {
    return VertexOut(vec4(pos,0.,1.),uv);
}

fn display(input: VertexOut) -> vec3<f32> {
    let sample = textureSample(artwork, art_filter, input.uv);
    let cell = vec2<u32>(input.pos.xy / 14.);
    let shade = select(0.74, 0.91, ((cell.x + cell.y) & 1u) == 0u);
    var rgb=sample.rgb;
    if textureDimensions(proof).x > 1u {
        let straight=clamp(rgb / max(sample.a,0.00001),vec3(0.),vec3(1.));
        let encoded=select(straight*12.92,1.055*pow(straight,vec3(1./2.4))-0.055,straight>vec3(0.0031308));
        rgb=textureSampleLevel(proof,art_filter,(encoded*32.0+0.5)/33.0,0.).rgb*sample.a;
    }
    return rgb + shade * (1. - sample.a);
}

@fragment fn linear_target(input: VertexOut) -> @location(0) vec4<f32> {
    return vec4(display(input), 1.);
}
@fragment fn gamma_target(input: VertexOut) -> @location(0) vec4<f32> {
    let linear = display(input);
    let rgb = select(linear * 12.92, 1.055 * pow(linear, vec3(1. / 2.4)) - 0.055, linear > vec3(0.0031308));
    return vec4(rgb, 1.);
}
