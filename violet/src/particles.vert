#version 300 es
precision highp float;
uniform sampler2D art;
uniform highp sampler2D surface;
uniform bool hasMesh;
uniform int grid, effect;
uniform vec4 source; // centre, logical icon size, output scale
uniform vec2 viewport;
uniform float progress;
out vec4 pigment;
out float softness;

float hash(vec3 p){
    p=fract(p*vec3(.1031,.1030,.0973));
    p+=dot(p,p.yzx+33.33);
    return fract((p.x+p.y)*p.z);
}

float turbulence(vec3 p){
    vec2 i=floor(p.xy), f=fract(p.xy);
    f=f*f*(3.-2.*f);
    return mix(mix(hash(vec3(i,p.z)),hash(vec3(i+vec2(1,0),p.z)),f.x),
               mix(hash(vec3(i+vec2(0,1),p.z)),hash(vec3(i+1.,p.z)),f.x),f.y)-.5;
}

// Nearest irregular fracture centre in model space. Depth discontinuities
// separate overlapping parts even when they touch in the projected image.
vec3 shard(vec3 p){
    vec3 cell=floor(p*7.);
    float best=10.;
    vec3 center=cell;
    for(int i=0;i<27;i++){
        vec3 k=cell+vec3(i%3,(i/3)%3,i/9)-1.;
        vec3 candidate=k+.12+.76*vec3(hash(k),hash(k+7.),hash(k+18.));
        vec3 d=candidate-p*7.;
        if(dot(d,d)<best){
            best=dot(d,d);
            center=candidate;
        }
    }
    return center/7.;
}

void main(){
    vec2 cell=vec2(gl_VertexID%grid,gl_VertexID/grid);
    vec2 xy=(cell+.5)/float(grid)-.5;
    vec2 uv=vec2(.5+xy.x,.5-xy.y);
    float lod=max(0.,log2(float(textureSize(art,0).x)/float(grid)));
    pigment=textureLod(art,uv,lod);
    gl_Position=vec4(2.,2.,0.,1.);
    gl_PointSize=1.;
    softness=0.;
    if(pigment.a<.035)return;

    vec4 geom=hasMesh ? textureLod(surface,uv,0.)*2.-1. : vec4(0.,0.,1.,0.);
    if(geom.w<-.99)geom=vec4(0.,0.,1.,0.);
    vec3 p=vec3(xy,geom.w);
    vec3 n=geom.xyz;
    float seed=hash(vec3(cell,1.));
    float jitter=hash(vec3(cell,9.));
    float t=progress;
    float diameter=1.;
    bool blast=(effect&4)!=0;
    bool fire=(effect&16)!=0;
    bool dust=(effect&2)!=0;

    if(blast){
        vec3 c=shard(p);
        float r=hash(c*31.);
        float age=max(0.,t-.085*length(c));
        vec3 axis=normalize(vec3(r-.5,hash(c*13.)-.5,.4));
        float angle=(r-.5)*15.*age;
        vec3 q=p-c;
        vec3 spun=q*cos(angle)+cross(axis,q)*sin(angle)+axis*dot(axis,q)*(1.-cos(angle));
        vec3 velocity=normalize(c+vec3(.001))*(1.1+1.55*r);
        velocity.y+=.95;
        vec3 pos=c+spun+velocity*age;
        pos.y-=2.45*age*age;
        xy=pos.xy/(1.+max(-.25,(p.z-pos.z)*.22));
        pigment.rgb*=.76+.24*cos(angle);
        pigment.rgb=mix(pigment.rgb,vec3(1.,.79,.36)*pigment.a,
                        .85*sin(3.14159*min(1.,age*6.)));
        pigment*=1.-smoothstep(.56,1.,t);
    }

    if(fire){
        // Lower exposed faces ignite first. The same grain blackens, cools
        // to mineral ash, then breaks free in the rising air.
        float folds=.135*turbulence(vec3(p.xy*6.+p.z,4.))
                   +.062*turbulence(vec3(p.xy*15.,8.));
        float ignite=clamp(.05+.45*(p.y+.5)+folds-.05*n.y+.043*seed-.04*p.z,.01,.56);
        float age=t-ignite;
        float heat=smoothstep(-.046,.01,age)*(1.-smoothstep(.016,.092,age));
        float light=dot(pigment.rgb,vec3(.21,.72,.07))/pigment.a;
        float gray=(.14+.48*light+.16*seed)*(.66+.34*n.z);
        vec3 ash=vec3(.94,.92,.90)*gray;
        vec3 burnt=mix(vec3(.062,.045,.04),ash,smoothstep(.055,.115,age));
        pigment.rgb=mix(pigment.rgb,burnt*pigment.a,smoothstep(-.05,.015,age));
        vec3 flame=mix(vec3(1.,.20,.015),vec3(1.,.94,.49),heat*heat*jitter);
        pigment.rgb=mix(pigment.rgb,flame*pigment.a,heat);
        bool ember=seed>.91;
        float loose=max(0.,age-(ember?.015:.18+.085*jitter));
        float travel=loose*(.7+1.6*seed);
        xy.y+=travel*(.53+loose)+loose*n.y*.2;
        xy.x+=loose*(n.x*.3+jitter-.45)+.052*sin(27.*loose+14.*p.y)*smoothstep(0.,.12,loose);
        if(ember && loose>0.){
            pigment.rgb=mix(flame,ash,smoothstep(.02,.14,loose))*pigment.a;
            diameter+=2.6*(1.-smoothstep(.0,.10,loose));
        }
        softness=smoothstep(0.,.05,loose);
        pigment*=(1.-smoothstep(.06,.19+.20*jitter,loose))*(1.-smoothstep(.86,1.,t));
    }

    if(dust){
        float onset=clamp(.05+.52*(p.x+.5)+.15*p.y+.09*p.z+.115*seed,.01,.70);
        float age=max(0.,t-onset);
        float drift=age*(.6+1.85*jitter);
        xy+=drift*vec2(.8+.28*n.x,.13+.68*seed+.24*n.y);
        xy.y+=age*.22*sin(12.*age+seed*16.+p.y*8.);
        diameter=mix(diameter,1.+.45*seed,smoothstep(0.,.07,age));
        softness=max(softness,smoothstep(0.,.05,age));
        pigment*=(1.-smoothstep(.12,.34+.25*seed,age))*(1.-smoothstep(.84,1.,t));
    }
    gl_PointSize=source.w*diameter;
    gl_Position=vec4(2.*(source.xy+source.z*xy)/viewport-1.,0.,1.);
}
