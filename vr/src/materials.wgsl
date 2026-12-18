// Adapted from the desktop light, effects, ink, basin and water shaders.
fn plate(v:f32,t:f32,w:f32)->f32{return smoothstep(t-w,t+w,v);}
fn hash(p:vec2f)->f32{
    var f=fract(vec3f(p.xyx)*vec3f(.1031,.103,.0973));
    f+=dot(f,f.yzx+33.33);
    return fract((f.x+f.y)*f.z);
}
fn filtered(p:vec2f)->f32{
    return textureSampleGrad(glaze,linear_sampler,p/16.,dpdx(p)/16.,dpdy(p)/16.).a;
}
const TOWARDS_SHADOW=vec2f(.78,.54);
fn surveyTexel(uv:vec2f)->vec2f {
    return (uv+vec2f(560.,200.))*(f32(textureDimensions(visibility).x)/1120.)-.5;
}
fn lightDepth(i:vec2i)->f32 {
    return dot(textureLoad(visibility,i,0).rg,vec2f(256.,1.)*(255./192.))-96.;
}
fn lightAt(pos:vec3f,n:vec3f)->f32 {
    if view.options.z<.5 {return 1.;}
    let slope=abs(n.z-dot(n.xy,TOWARDS_SHADOW));
    let normal=select(vec3f(0.),n,dot(n,vec3f(-.78,-.54,1.))>0.);
    let p=pos+normal*.23;
    let uv=surveyTexel(p.xy+TOWARDS_SHADOW*p.z);
    let bias=.22+.44*(1.-min(1.,slope));
    if view.options.z<1.5 {
        return 1.-smoothstep(bias,bias+.58,lightDepth(vec2i(round(uv)))-p.z);
    }
    let ij=vec2i(floor(uv));
    let uvw=fract(uv);
    // Gather the packed high and low bytes separately. WGSL starts
    // at the lower left of the footprint. Reorder to horizontal pairs
    // before filtering the four comparisons, never the packed depths.
    let centre=vec2f(ij+vec2i(1))/vec2f(textureDimensions(visibility));
    let hi=textureGather(0,visibility,linear_sampler,centre).wzxy;
    let lo=textureGather(1,visibility,linear_sampler,centre).wzxy;
    let delta=hi*(256.*255./192.)+lo*(255./192.)-96.-p.z;
    let light=vec4f(1.)-smoothstep(vec4f(bias),vec4f(bias+.58),delta);
    return mix(mix(light.x,light.y,uvw.x),mix(light.z,light.w,uvw.x),uvw.y);
}

fn reflectedPaint(texel:vec2i,falls:vec3f,light:f32)->vec3f {
    let code=u32(textureLoad(visibility,texel,0).a*255.+.5);
    let color=vec3f(f32(code>>5u)/7.,f32((code>>2u)&7u)/7.,f32(code&3u)/3.);
    let bounced=color*vec3f(.915,1.,1.14)*light+vec3f(.058,.093,.128);
    return select(bounced,falls,code==0u);
}
// Trace against the upper envelope of the same geometry used for sunlight.
// Stop at the first column on the reflected ray. The overhead survey sees
// off-screen cliffs, canopies and roofs but has no moving actor silhouettes.
fn reservoirRay(origin:vec3f,direction:vec3f,sky:vec3f)->vec3f {
    var t=.85;
    var last=0.;
    let ray=vec3f(direction.xy,max(.024,direction.z));
    let start=surveyTexel(origin.xy);
    let stride=ray.xy*(f32(textureDimensions(visibility).x)/1120.);
    for(var i=0u;i<30u;i++){
        let coord=start+stride*t;
        let sample=textureLoad(visibility,vec2i(round(coord)),0);
        let alt=sample.b*255.-64.;
        if alt>origin.z+ray.z*t+.46 {
            // Refine the crossing at grazing angles, including the lip of a fall.
            for(var j=0u;j<3u;j++){
                let mid=(t+last)*.5;
                let test=textureLoad(visibility,vec2i(round(start+stride*mid)),0);
                if test.b*255.-64.>origin.z+ray.z*mid+.46 {
                    t=mid;
                }else{last=mid;}
            }
            let p=origin+ray*t;
            let streak=inkWash(vec2f(p.x*4.,p.z*.98+view.options.x*3.6));
            let falls=mix(vec3f(.34,.706,.765),vec3f(.949,.989,.906),plate(streak,.46,.114));
            let layer=inkWash(p.xy*.56+p.z*.24);
            let light=.52+.27*plate(layer,.52,.118);
            let uv=start+stride*t;
            let a=vec2i(floor(uv));
            let f=fract(uv);
            let top=mix(reflectedPaint(a,falls,light),reflectedPaint(a+vec2i(1,0),falls,light),f.x);
            let bottom=mix(reflectedPaint(a+vec2i(0,1),falls,light),reflectedPaint(a+vec2i(1),falls,light),f.x);
            return mix(mix(top,bottom,f.y),sky,.63*smoothstep(23.,109.,t));
        }
        last=t;
        t+=.59+f32(i)*.171;
    }
    return sky;
}

fn poolSurface(pos:vec3f,d:f32,tm:f32)->vec3f {
    let p=pos.xy;
    let bath=textureSampleLevel(shade_map,linear_sampler,(p+vec2f(500.,140.))*.001,0.);
    let depth=bath.g;
    let spray=1.-smoothstep(.04,.83,bath.b);
    let eyeRay=normalize(eye()-pos);
    let broad=filtered(p*.61+tm*vec2f(.08,.196));
    let front=filtered(p*vec2f(1.37,6.31)+tm*vec2f(-.31,1.26)+.83*broad);
    let ripple=filtered(p*vec2f(2.93,13.78)+tm*vec2f(.48,2.16)+front*1.13);
    let grain=filtered(p*vec2f(16.3,37.1)+tm*vec2f(-1.27,4.6));
    let near=1.-smoothstep(10.,61.,d);
    let foam=front*.67+ripple*.33;
    let moving=length((view.eye.xyz+toWorld(view.head[3].xyz)).xy-p);
    let wake=playerWake(moving);
    let rings=sin(moving*12.1-tm*7.9+1.46*ripple);
    let chop=.013+.012*near+.035*spray+.035*wake;
    let normal=normalize(vec3f((broad-.5)+(grain-.5)*.42,(foam-.5)*1.97+.27*rings*wake,1./chop));
    let reflected=reflect(-eyeRay,normal);
    let angle=clamp(dot(eyeRay,normal),0.,1.);
    let fresnel=.124+.767*pow(1.-angle,3.4);
    let dusk=smoothstep(422.,673.,p.y);
    let clouds=inkWash(reflected.xy*2.61+tm*.019);
    let horizon=mix(vec3f(.976,.919,.759),vec3f(.58,.81,.982),plate(clouds,.39,.12));
    let sky=mix(mix(horizon,vec3f(.174,.589,.935),smoothstep(.15,.91,reflected.z)),
         mix(vec3f(.984,.654,.541),vec3f(.508,.398,.849),reflected.z),dusk);
    var mirror=sky;
    let weight=(1.-smoothstep(61.,103.,d))*smoothstep(.139,.219,fresnel);
    if view.options.w>.5 && weight>.001 {
        mirror=mix(sky,reservoirRay(pos,reflected,sky),weight);
    }
    // The two moving caustic networks have different frequencies. Keep
    // their shared glints fine, quieter and greener below the waterfall.
    let caustic=abs(filtered(p*3.65+vec2f(-.6,.17)*tm+front*.3)-filtered(p*2.81+vec2f(.55,.88)*tm));
    let caustics=1.-plate(caustic,.043,.026);
    let sand=vec3f(.522,.834,.641)*(.811+.24*broad);
    let clear=vec3f(.027,.598,.547)+vec3f(.073,.112,.054)*plate(broad,.53,.088);
    let deep=vec3f(.014,.268,.346);
    let pigment=mix(clear,deep,smoothstep(.41,1.46,depth+.38*(broad-.5)));
    var rgb=mix(sand,pigment,smoothstep(.014,.39,depth));
    // Follow the refracted view ray across the shallow bed. The parallax
    // vanishes at the bank and the stone relief fades in deeper water.
    let bottom=(1.-smoothstep(.16,.78,depth))*smoothstep(.12,.61,angle)
        *(1.-smoothstep(8.,21.,d));
    if bottom>.001 {
        let ray=refract(-eyeRay,normal,.751);
        let travel=min(depth/max(.39,-ray.z),1.36);
        let bed=p+ray.xy*travel+vec2f(front-.5,ripple-.5)*(.038+.13*depth);
        let stones=textureSampleLevel(prints,linear_sampler,bed*vec2f(.32,.338),0.).a;
        let mineral=mix(vec3f(.538,.701,.544),vec3f(.277,.634,.651),broad);
        let gravel=mineral*(.47+1.05*stones)+vec3f(.184,.115,.045)*plate(stones,.74,.048);
        rgb=mix(rgb,gravel,bottom*(.518+.261*plate(broad,.51,.12)));
    }
    rgb+=near*(caustics*vec3f(.083,.14,.089)+.083*(ripple-.45))*(1.-depth*.73);
    rgb=mix(rgb,mirror,fresnel*(1.-spray*.46));
    let sun=max(0.,dot(reflected,normalize(vec3f(-.78,-.54,1.))));
    rgb+=vec3f(1.,.871,.544)*(.36*pow(sun,55.)+.84*plate(sun,.996,.0018));
    // Ragged contact foam, a second thin wake left on the retreating
    // bank, and a handful of fractured strokes catching direct light.
    let shore=depth+.09*(grain-.5)+.13*(ripple-.5)+.041*sin(tm*2.6+2.1*front);
    let offset=abs(shore-.153-.046*sin(tm*2.13+front*3.7));
    let broken=(1.-plate(offset,.017,.013))*plate(foam,.466,.055);
    let churn=spray+.47*(ripple-.5)+.52*(grain-.5);
    let splash=max(1.-plate(shore,.048,.021),plate(churn,.61,.057));
    let spec=plate(front*.381+.37*ripple+.249*grain,.777,.031)*near;
    let lip=max(broken,max(splash,spec*.92));
    rgb=mix(rgb,vec3f(.698,.937,.864),.58*plate(churn,.21,.11));
    rgb=mix(rgb,vec3f(.941,.994,.938),max(lip,wake*plate(rings,.8,.066)));
    return rgb;
}

fn fallingWater(p:vec3f,q:vec3f,tm:f32)->vec3f {
    // Droplets accelerate as they fall. Start with a calmer lip, break
    // the sheet into ribbons and pass the lower edge into aerosol.
    let fall=sqrt(max(0.,1.023-q.z));
    let speed=tm*2.47-11.7*fall;
    let warp=.08*sin(p.x*4.2+speed*.61)+.19*filtered(vec2f(p.x*.93,speed*.56));
    let stream=filtered(vec2f(p.x*5.21+warp,speed*.57));
    let lace=filtered(vec2f(16.3*p.x+2.*warp,speed*1.72));
    let foam=filtered(vec2f(p.x+warp,speed*1.17));
    let thickness=1.-abs(q.x)*2.;
    // While the rails contain the flow the whole width stays wet.
    // Below the bracket the outer edge can shear off into droplets.
    let split=1.-smoothstep(.83,.957,q.z);
    let margin=thickness+mix(.012,-.04+.12*(lace-.5)+.09*warp,split);
    if margin<0. { discard; }
    let mist=1.-smoothstep(.005,.196,q.z);
    let surge=.56*stream+.22*foam+.22*lace+.12*mist+.083*plate(q.z,.94,.039);
    let under=vec3f(.08,.409,.511);
    let milk=vec3f(.868,.961,.923);
    var rgb=mix(under,vec3f(.254,.709,.777),plate(surge,.333,.047));
    rgb=mix(rgb,vec3f(.558,.872,.856),plate(surge,.455,.033));
    rgb=mix(rgb,milk,plate(surge,.588,.044));
    rgb=mix(rgb,vec3f(1.,.994,.958),plate(surge,.716,.019));
    rgb=mix(rgb,vec3f(.768,.934,.906),mist*.71);
    return mix(vec3f(.086,.302,.361),rgb,plate(margin,.011,.01));
}
fn bounceLight(pos:vec3f,n:vec3f,base:vec3f)->vec3f {
    let tile=floor((pos.xy+vec2f(512.,152.))*.25);
    let count=i32(textureDimensions(lamplight).x/256u);
    let key=vec2i(tile)*vec2i(count,1);
    let center=tile*4.-vec2f(510.,150.);
    var energy=vec3f(0.);
    for(var i=0;i<count;i++){
        let lamp=round(textureLoad(lamplight,key+vec2i(i,0),0)*255.);
        if lamp.w<.5 {break;}
        let v=vec3f(center+(lamp.xy-128.)*(1./12.),lamp.z*.5-40.)-pos;
        let r=array<f32,5>(8.,5.,6.,6.,4.)[u32(lamp.w)-1u];
        let d2=dot(v,v);
        if d2>=r*r {continue;}
        var pigment=array<vec3f,5>(
            vec3f(1.28,.285,.027),vec3f(.54,.278,.085),vec3f(.058,.62,.75),
            vec3f(.451,.174,.7),vec3f(.046,.286,.397)
        )[u32(lamp.w)-1u];
        let direct=dot(n,v)*inverseSqrt(d2+.001);
        if lamp.w==1. {
            let t=view.options.x*6.5+lamp.z;
            pigment*=.96+.061*sin(t)+.045*sin(2.76*t);
        }
        let falloff=1.-d2/(r*r);
        let celMask=.17+.49*plate(direct,.09,.054)+.34*plate(direct,.562,.041);
        energy+=pigment*(falloff*falloff)*celMask;
    }
    return energy*(.402+base*.61);
}
