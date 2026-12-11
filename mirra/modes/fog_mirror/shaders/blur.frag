#version 450
layout(location=0) in vec2 uv;
layout(location=0) out vec4 color;
layout(std140,binding=0) uniform Params { vec4 p; };
layout(binding=1) uniform sampler2D source;
void main() {
    vec4 sum = vec4(0);
    float total = 0;
    for (int i=-6; i<=6; ++i) {
        float k = float(i) / 3.0;
        float weight = exp(-0.5*k*k);
        sum += texture(source, uv+p.xy*p.z*float(i))*weight;
        total += weight;
    }
    color = sum/total;
}
