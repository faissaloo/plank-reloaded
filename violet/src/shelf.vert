#version 300 es
uniform vec4 rect;
uniform vec2 viewport;
uniform highp int mode;
out vec2 uv;
void main() {
    uv = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    vec2 p = rect.xy + rect.zw * uv;
    // The deck recedes from the front lip. Project its depth and interpolate
    // the material coordinates in perspective, keeping the icons upright.
    float w = mode == 0 ? 1.0 + 0.10 * uv.y : 1.0;
    gl_Position = vec4(2.0 * p.x / viewport.x - 1.0,
                       2.0 * p.y / viewport.y - w, 0.0, w);
}
