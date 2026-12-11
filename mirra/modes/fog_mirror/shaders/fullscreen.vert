#version 450
layout(location=0) out vec2 uv;
void main() {
    vec2 p[3] = vec2[](vec2(-1,1), vec2(3,1), vec2(-1,-3));
    vec2 t[3] = vec2[](vec2(0,0), vec2(2,0), vec2(0,2));
    gl_Position = vec4(p[gl_VertexIndex],0,1);
    uv = t[gl_VertexIndex];
}
