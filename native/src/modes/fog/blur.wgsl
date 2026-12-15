struct Vertex {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn triangle(@builtin(vertex_index) i:u32) -> Vertex {
    let uv=vec2f(f32((i<<1u)&2u),f32(i&2u));
    return Vertex(vec4f(uv*vec2f(2,-2)+vec2f(-1,1),0,1),uv);
}
@group(0) @binding(0) var source:texture_2d<f32>;
@group(0) @binding(1) var linear:sampler;
@group(0) @binding(2) var<uniform> params:vec4f;
@group(0) @binding(3) var density:texture_2d<f32>;

@fragment fn gaussian(v:Vertex)->@location(0) vec4f {
    var sum=vec3f(0);
    var total=0.0;
    for(var i=-6;i<=6;i++){
        let k=f32(i)/3.0;
        let weight=exp(-0.5*k*k);
        sum+=weight*textureSampleLevel(source,linear,v.uv+params.xy*k,0.0).rgb;
        total+=weight;
    }
    if params.z < 0.0 { return vec4f(sum/total,1.0); }
    let fog=sum*(1.18/total);
    let gray=dot(fog,vec3f(0.2126,0.7152,0.0722));
    let tint=mix(mix(vec3f(gray),fog,0.82),vec3f(242,238,231)/255.0,params.w);
    let alpha=clamp(textureSampleLevel(density,linear,v.uv,0.0).r*params.z/0.55,0.0,1.0);
    return vec4f(tint,alpha);
}
