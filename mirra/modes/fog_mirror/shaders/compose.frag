#version 450
layout(location=0) in vec2 uv;
layout(location=0) out vec4 color;
layout(std140,binding=0) uniform Params { vec4 p; };
layout(binding=1) uniform sampler2D source;
layout(binding=2) uniform sampler2D blurred;
layout(binding=3) uniform sampler2D mask;
void main() {
    vec3 original = texture(source,uv).rgb;
    vec3 fog = texture(blurred,uv).rgb*1.18;
    float gray = dot(fog, vec3(0.2126,0.7152,0.0722));
    fog = mix(vec3(gray),fog,0.82);
    fog = mix(fog,vec3(242,238,231)/255.0,p.y);
    float alpha = clamp(texture(mask,uv).r*p.x/0.55,0,1);
    color = vec4(mix(original,fog,alpha),1);
}
