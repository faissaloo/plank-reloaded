#version 300 es
precision highp float;
in vec2 uv;
in vec3 position;
uniform sampler2D art;
uniform vec4 tint;
uniform vec4 pose;
out vec4 color;
void main(){
    color=texture(art,uv)*vec4(pow(tint.rgb,vec3(1./2.2))*tint.a,tint.a);
    if(color.a<.1)discard;
    vec3 n=normalize(cross(dFdy(position),dFdx(position)));
    float key=abs(dot(n,normalize(vec3(-.55,.7,1.))));
    color.rgb*=1.+(.5*key-.26)*min(1.,length(sin(pose))*4.);
}
