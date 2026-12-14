struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

fn vertex(i: u32) -> Vertex {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Vertex(vec4f(uv * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.), uv);
}
@vertex fn triangle(@builtin(vertex_index) i: u32) -> Vertex {
    return vertex(i);
}
@vertex fn mirror(@builtin(vertex_index) i: u32) -> Vertex {
    let v = vertex(i);
    return Vertex(v.position, vec2f(1. - v.uv.x, v.uv.y));
}
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var linear: sampler;

@fragment fn normal(v: Vertex) -> @location(0) vec4f {
    return vec4f(textureSample(source, linear, v.uv).rgb, 1.);
}
@fragment fn vivid(v: Vertex) -> @location(0) vec4f {
    let rgb = textureSample(source, linear, v.uv).rgb;
    let luma = dot(rgb, vec3f(0.2126, 0.7152, 0.0722));
    // Boost chroma gently, tapering off before any channel clips.
    let lo = min(rgb.r, min(rgb.g, rgb.b));
    let hi = max(rgb.r, max(rgb.g, rgb.b));
    let gain = min(0.12, min(lo, 1. - hi));
    return vec4f(rgb + gain * (rgb - vec3f(luma)), 1.);
}
