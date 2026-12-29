in vec2 uv;
uniform highp int mode;
uniform float strength;
uniform vec3 shelf;
uniform float reflection;
out vec4 color;
void main(){
    float y = uv.y;
    if(mode==7){color=removal((uv-.5)*3.4);return;}
    if (mode == 0) {
        // Measure edge coverage in framebuffer pixels at any output scale.
        vec2 edge = min(uv,1.0-uv)/max(fwidth(uv),vec2(1e-6));
        float rim = min(edge.x,edge.y);
        float coverage = smoothstep(-.58,.58,rim);
        vec3 base = shelf;
        vec3 bevel = mix(shelf,vec3(1.),.42);
        color = vec4(mix(bevel,base,smoothstep(.35,1.55,rim)),1.)*coverage;
    } else if (mode == 1) {
        float pixel=fwidth(y);
        vec3 lip = shelf*.68;
        lip=mix(lip,mix(shelf,vec3(1.),.32),smoothstep(1.-1.5*pixel,1.-.5*pixel,y));
        lip=mix(shelf*.21,lip,smoothstep(.5*pixel,1.5*pixel,y));
        color=vec4(lip,1.);
    } else if (mode == 2) {
        vec2 d=(uv-.5)*2.;
        color=vec4(.025,.018,.06,1.) * (.72*exp(-4.*dot(d,d)));
    } else if (mode == 3) {
        float x = (uv.x-.5)*12. - (y-.5)*7.;
        float aa = fwidth(x)*.6;
        vec4 line = mix(vec4(.06,.05,.1,.8),vec4(.56,.54,.65,.75),smoothstep(-aa,aa,x));
        color = line*(1.-smoothstep(1.-aa,1.+aa,abs(x)));
    } else if (mode == 4) {
        vec2 d=(uv-.5)*2.;
        float r=dot(d,d);
        color=vec4(.40,.12,1.,1.)*(.85*exp(-4.*r)) + vec4(.71,.80,1.,1.)*exp(-20.*r);
    } else {
        color=texture(art,vec2(uv.x,mode==5 ? y : 1.-y));
        color.rgb *= strength;
        if(mode==5) color *= reflection*(1.-smoothstep(.09,.41,y));
    }
}
