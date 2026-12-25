@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var linear: sampler;
@group(0) @binding(2) var person: texture_2d<f32>;

@group(0) @binding(3) var lighting: texture_2d<f32>;

struct Vertex {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) screen: vec2f,
    @location(2) color: vec4f,
    @location(3) tile: f32,
    @location(4) back: f32,
}

@vertex fn sprite(@builtin(vertex_index) idx: u32, @location(0) rect: vec4f,
                  @location(1) style: vec4f, @location(2) color: vec4f,
                  @location(3) size: vec4f, @location(4) offset: vec2f) -> Vertex {
    let corners = array<vec2f, 6>(vec2f(0,0), vec2f(1,0), vec2f(0,1),
                                 vec2f(0,1), vec2f(1,0), vec2f(1,1));
    let uv = corners[idx];
    let delta = (uv - 0.5) * rect.zw;
    let screen = (rect.xy + vec2f(dot(delta,vec2f(style.x,-style.y)),
                                  dot(delta,style.yx))) / size.xy;
    let coords = select(screen * size.zw + offset, size.zw, style.z == -7.0);
    return Vertex(vec4f(screen * vec2f(2,-2) + vec2f(-1,1),0,1),
                  uv, coords, color, style.z, style.w);
}

@fragment fn paint(v: Vertex) -> @location(0) vec4f {
    var rgba = v.color;
    let r = length(v.uv - 0.5) * 2.0;
    if v.tile >= 0.0 {
        // The first 8 rows are 256px items. The lower half holds either
        // 128px tree branches (80+) or 512px snow and accessories (160+).
        let large = v.tile >= 160.0;
        let lower = v.tile >= 80.0;
        let tile = v.tile - select(0.0, select(80.0,160.0,large), lower);
        let extent = select(256.0,select(128.0,512.0,large),lower);
        let columns = 2048.0 / extent;
        let origin = vec2f(tile % columns, floor(tile / columns)) * extent
                   + vec2f(0.0,select(0.0,2048.0,lower));
        let texel = origin + clamp(v.uv * extent, vec2f(0.5), vec2f(extent-0.5));
        rgba *= textureSampleLevel(atlas,linear,texel / vec2f(textureDimensions(atlas)),0.0);
    } else if v.tile == -7.0 {
        let texel = clamp(v.uv * v.screen,vec2f(0.5),v.screen - 0.5);
        rgba *= textureSampleLevel(atlas,linear,texel / vec2f(textureDimensions(atlas)),0.0);
    } else if v.tile == -2.0 {
        if r >= 1.0 { discard; }
        rgba.a *= 1.0 - smoothstep(0.84,1.0,r);
    } else if v.tile == -3.0 {
        if r >= 1.0 { discard; }
        let t = 1.0 - r;
        rgba.a *= t * t * sqrt(t);
    } else if v.tile == -4.0 {
        if r >= 1.0 { discard; }
        rgba.a *= 1.0 - smoothstep(0.045,0.11,abs(r-0.88));
    } else if v.tile == -6.0 {
        // Reveal camera detail through the night shade, strongest on the subject.
        // The light field spans the output. Segmentation spans the camera viewport.
        let light = textureSampleLevel(lighting,linear,v.uv,0.0).r;
        let personMask = textureSampleLevel(person,linear,v.screen,0.0).r;
        // Combine the broad warm halos here instead of drawing hundreds
        // of overlapping translucent sprites on the integrated GPU.
        rgba += light * light * vec4f(0.16,0.14,0.10,0.0);
        rgba.a *= 1.0 - light * (0.31 + 0.58 * personMask);
    } else if v.tile == -5.0 {
        let p = v.uv - vec2f(.45,.5);
        let edge = select(max(abs(p.y)-.19,abs(p.x+.09)-.04),
                          abs(length(p)-.19)-.04,p.x>0.0);
        rgba = mix(rgba,vec4f(1.0),1.0-smoothstep(.0,.02,min(edge,
                   max(abs(abs(p.y)-.19)-.04,abs(p.x+.045)-.05))));
        rgba.a *= 1.0 - smoothstep(.92,1.0,r);
    }
    if v.back > 0.5 {
        rgba.a *= 1.0 - smoothstep(0.25,0.76,textureSampleLevel(person,linear,v.screen,0.0).r);
    }
    return rgba;
}
