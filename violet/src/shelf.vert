#version 300 es
uniform vec4 rect;
uniform float hideOffset;
uniform vec2 viewport;
uniform highp int mode;
out vec2 uv;
void main() {
    uv = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    // Rasterize a guard band so the fragment shader covers both halves
    // of the edge pixel, including samples outside the projected deck.
    if(mode == 0) uv += (uv*2.0-1.0)*vec2(6.0,2.0)/rect.zw;
    vec2 p = rect.xy + rect.zw * uv;
    // The deck recedes from the front lip. Project its depth and interpolate
    // the material coordinates in perspective, keeping the icons upright.
    float w = mode == 0 ? 1.0 + 0.10 * uv.y : 1.0;
    gl_Position = vec4(2.0 * p.x / viewport.x - 1.0,
                       2.0 * (p.y-hideOffset*w) / viewport.y - w, 0.0, w);
}
