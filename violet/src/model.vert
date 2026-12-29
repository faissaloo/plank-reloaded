#version 300 es
layout(location=0) in vec3 point;
layout(location=1) in vec2 texcoord;
uniform vec4 pose;
uniform mat4 part;
out vec2 uv;
out vec3 position;
mat2 rotation(float a){return mat2(cos(a),sin(a),-sin(a),cos(a));}
void main(){
    vec3 p=(part*vec4(point,1.)).xyz;
    // Stretch along the vertical axis, conserving volume across the other two.
    float stretch=1.+.38*pose.z;
    p.xz/=sqrt(stretch);
    p.x+=pose.z*.095*sin(4.*(point.y+.4));
    p.y*=stretch;
    p.xz=rotation(-pose.x)*p.xz;
    p.yz=rotation(pose.y)*p.yz;
    p.xy=rotation(pose.w)*p.xy;
    position=p;
    float fit=1.+.55*abs(pose.z)+.36*min(1.,abs(pose.w));
    gl_Position=vec4(2.*p.x/fit,-2.*p.y/fit,-p.z,1.);
    uv=texcoord;
}
