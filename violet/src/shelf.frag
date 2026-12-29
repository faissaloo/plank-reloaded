#version 300 es
precision highp float;
in vec2 uv;
uniform sampler2D art;
uniform highp int mode;
uniform float strength;
out vec4 color;
void main(){
    float y = uv.y;
    if (mode == 0) {
        vec3 base = mix(vec3(.24,.225,.31),vec3(.48,.47,.56), y);
        base += .075 * exp(-36.0 * y) + .04 * smoothstep(.35,.39,y);
        float rim = min(min(y,1.0-y)/fwidth(y), min(uv.x,1.0-uv.x)/fwidth(uv.x));
        color = vec4(mix(vec3(.91,.89,1.),base,smoothstep(.25,1.4,rim))*.94,.94);
    } else if (mode == 1) {
        vec3 lip = mix(vec3(.11,.10,.15),vec3(.48,.47,.55),y);
        if(y>.82) lip=vec3(.84,.83,.92);
        if(y<.16) lip=vec3(.035,.03,.065);
        color=vec4(lip,1.);
    } else if (mode == 2) {
        vec2 d=(uv-.5)*2.;
        color=vec4(.025,.018,.06,1.) * (.72*exp(-4.*dot(d,d)));
    } else if (mode == 3) {
        float x = (uv.x-.5)*12. - (y-.5)*7.;
        color = (x<0.?vec4(.06,.05,.1,.8):vec4(.56,.54,.65,.75))*(1.-smoothstep(.55,1.3,abs(x)));
    } else if (mode == 4) {
        vec2 d=(uv-.5)*2.;
        float r=dot(d,d);
        color=vec4(.40,.12,1.,1.)*(.85*exp(-4.*r)) + vec4(.71,.80,1.,1.)*exp(-20.*r);
    } else {
        color=texture(art,vec2(uv.x,mode==5 ? y : 1.-y));
        color.rgb *= strength;
        if(mode==5) color *= .56*(1.-smoothstep(.09,.41,y));
    }
}
