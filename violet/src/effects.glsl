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
    if(kind==1){
        // The disintegration boundary travels diagonally. Loose grains rise away.
        float edge=t*1.56-.62;
        float d=p.x+p.y*.36+noise(p*32.)*.18-edge;
        vec4 c=sampleIcon(p)*smoothstep(0.,.07,d);
        for(int i=0;i<8;++i){
            float k=float(i)/8.;
            vec2 q=p-vec2(.54+.58*k,.19+.56*fract(k*5.))*t*t;
            vec2 cell=floor(q*38.);
            float seed=hash(cell);
            float visible=step(abs(seed-k),.0625)*step(q.x+q.y*.36+seed*.18,edge);
            visible*=1.-smoothstep(.81,1.,t);
            vec2 f=fract(q*38.)-.5;
            c+=sampleIcon((cell+.5)/38.)*visible*(1.-smoothstep(.16,.48,length(f)))*(1.-c.a);
        }
        return c;
    }
    if(kind==2){
        // Break the original texture into independently spinning fragments.
        vec4 c=vec4(0.);
        for(int i=0;i<36;++i){
            vec2 cell=vec2(i%6,i/6);
            vec2 origin=(cell+.5)/6.-.5;
            float seed=hash(cell);
            vec2 velocity=normalize(origin)*(.38+seed*1.04)+vec2(0.,.52);
            vec2 q=p-origin-velocity*t+vec2(0.,1.13*t*t);
            float a=(seed-.5)*11.*t;
            q=mat2(cos(a),sin(a),-sin(a),cos(a))*q/(1.-t*.72);
            if(max(abs(q.x),abs(q.y))<1./12.)c+=sampleIcon(origin+q)*(1.-c.a);
        }
        float flash=sin(3.14159*min(1.,t*3.5))*exp(-dot(p,p)*9.);
        return mix(c,vec4(1.,.74,.32,1.),flash)*(1.-smoothstep(.54,1.,t));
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
    // A turbulent combustion front rises from the foot and leaves glowing edges.
    vec4 c=sampleIcon(p);
    float n=noise(p*vec2(12.,6.)-vec2(0.,t*8.))+.45*noise(p*27.-t*11.);
    float d=p.y+.5-1.53*t+.30*n+.04;
    float heat=1.-smoothstep(0.,.24,d);
    vec3 flame=mix(vec3(1.,.14,.01),vec3(1.,.94,.46),heat*heat);
    vec4 burning=mix(c,vec4(flame*c.a,c.a),heat)*smoothstep(-.1,.02,d);
    float sparks=(1.-smoothstep(.02,.24,abs(d)))*smoothstep(.66,1.12,n)
                 *(1.-smoothstep(.21,.52,abs(p.x)))*smoothstep(0.,.2,t);
    return (burning+vec4(1.,.39,.03,1.)*sparks*(1.-burning.a))*(1.-smoothstep(.9,1.,t));
}

// Composite the selected layers in premultiplied space. The silhouettes
// share one time origin and the same icon texture.
vec4 removal(vec2 p){
    vec4 sum=vec4(0.);
    float coverage=0.;
    for(int i=0;i<5;i++){
        if((effect & (1<<i))==0)continue;
        vec4 c=layerEffect(p,i);
        sum+=c;
        coverage=max(coverage,c.a);
    }
    return sum*(coverage/max(sum.a,.0001));
}
