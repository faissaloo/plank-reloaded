#version 300 es
precision highp float;
uniform sampler2D art;
uniform int effect;
uniform float progress;
float hash(vec2 p) {
    vec3 v=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973));
    v+=dot(v,v.yzx+33.33);
    return fract((v.x+v.y)*v.z);
}
float noise(vec2 p) {
    vec2 i=floor(p), f=fract(p);
    f=f*f*(3.-2.*f);
    return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),
               mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);
}
vec4 sampleIcon(vec2 p) {
    if(max(abs(p.x),abs(p.y))>.5)return vec4(0.);
    return textureLod(art,vec2(.5+p.x,.5-p.y),1.);
}
vec4 layerEffect(vec2 p,int kind){
    float t=progress;
    if(kind==0){
        // Soft overlapping smoke lobes over a rapidly shrinking icon.
        float r=1.-smoothstep(0.,.42,t);
        vec4 base=sampleIcon(p/max(.001,r))*r;
        float a=0., shade=0.;
        for(int i=0;i<15;++i){
            float k=float(i)*2.4;
            vec2 center=vec2(cos(k),sin(k))*(.14+.34*fract(k*.175))*sqrt(t);
            center.y+=t*.29;
            float d=length(p-center)/(.12+.16*sin(t*3.14))+.18*noise(p*14.+t);
            float cloud=(1.-smoothstep(.15,1.,d))*smoothstep(.02,.2,t)*(1.-smoothstep(.29,.99,t));
            shade=mix(shade,.52+.44*clamp(.6+(p.y-center.y)*3.+.12*cos(k),0.,1.),cloud);
            a+=cloud*(1.-a);
        }
        return base*(1.-a)+vec4(shade*vec3(.93,.91,1.),a);
    }
    if(kind==3){
        float row=floor(p.y*43.);
        float n=hash(vec2(row,floor(t*22.)));
        p.x+=(n-.5)*t*.95;
        vec4 c=sampleIcon(p);
        vec4 red=sampleIcon(p+vec2(t*.12,0.));
        vec4 blue=sampleIcon(p-vec2(t*.12,0.));
        return vec4(red.r,c.g,blue.b,max(c.a,max(red.a,blue.a)))*step(t,n)*(1.-t*t);
    }
    return vec4(0.);
}

vec4 removal(vec2 p){
    vec4 puff=(effect & 1)!=0 ? layerEffect(p,0) : vec4(0.);
    vec4 glitch=(effect & 8)!=0 ? layerEffect(p,3) : vec4(0.);
    return (puff+glitch)*(max(puff.a,glitch.a)/max(puff.a+glitch.a,.0001));
}
