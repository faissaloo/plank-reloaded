#version 300 es
precision highp float;
in vec4 pigment;
in float softness;
out vec4 color;
void main(){
    float radius=length(gl_PointCoord-.5);
    color=pigment*(1.-softness*smoothstep(.30,.68,radius));
}
