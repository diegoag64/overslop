// Adapted from the desktop light, effects, ink, basin and water shaders.
fn plate(v:f32,t:f32,w:f32)->f32{return smoothstep(t-w,t+w,v);}
fn hash(p:vec2f)->f32{
    var f=fract(vec3f(p.xyx)*vec3f(.1031,.103,.0973));
    f+=dot(f,f.yzx+33.33);
    return fract((f.x+f.y)*f.z);
}
fn inkWash(p:vec2f)->f32{
    return textureSampleLevel(glaze,linear_sampler,p/16.,0.).a;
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

fn trail(survey:vec2f)->f32 {
    let u=survey.x;
    let v=survey.y;
    let track=abs(fract(vec2f(u,v)/96.+.5)-.5)*96.;
    let diagonal=abs(fract(vec2f(u-v+96.,u+v-96.)/vec2f(288.,384.)+.5)-.5)*vec2f(288.,384.);
    let radius=length(vec2f(u,v-360.));
    let rings=abs(fract((radius-109.)/163.+.5)-.5)*163.;
    let dirt=min(track.x,track.y)-1.79;
    let fork=min(diagonal.x,diagonal.y)*.70710678-1.07;
    return min(min(dirt,fork),rings-1.43);
}
fn maskAt(tex:texture_2d<f32>,uv:vec2f,frequency:vec2f,grad:mat2x2f)->vec4f{
    return textureSampleGrad(tex,linear_sampler,uv*frequency,grad[0]*frequency,grad[1]*frequency)-.502;
}
fn rockPlane(p:vec3f,n:vec3f)->vec2f{
    return select(vec2f(select(p.x,p.y,abs(n.x)>abs(n.y)),p.z),p.xy,abs(n.z)>.72);
}
fn skyPaint(ray:vec3f)->vec3f{
    let h=clamp(ray.z*1.35,0.,1.);
    let night=smoothstep(485.,653.,eye().y);
    let horizon=mix(vec3f(1.,.864,.694),vec3f(1.,.638,.408),night);
    let zenith=mix(vec3f(.055,.397,.737),vec3f(.206,.154,.433),night);
    var color=mix(horizon,zenith,pow(h,.682));
    let sun=dot(ray,normalize(vec3f(-.78,-.54,1.)));
    let glare=pow(max(sun,0.),8.);
    color=mix(color,vec3f(1.,.947,.751),.19*glare+.20*smoothstep(.981,.982,sun));
    color=mix(color,vec3f(1.,.985,.821),smoothstep(.995,.9954,sun));

    // Trace one, two or four drifting slices. Only the lower
    // slices cast the blue shadow, so the high edges catch the afternoon sun.
    var cover=0.;
    var base=0.;
    var scatterLight=0.;
    if ray.z>.04 {
        let wind=vec2f(view.options.x*.011,0.);
        let alt=(eye().xy+ray.xy*(286.-eye().z)/ray.z)*.011+wind;
        let cirrus=inkWash(alt*vec2f(.19,.96))+.21*inkWash(alt*vec2f(.66,4.8));
        let brush=smoothstep(.68,.87,cirrus)*smoothstep(.05,.52,ray.z);
        color=mix(color,vec3f(.98,.91,.821),brush*.257);
        let layers=1u<<u32(view.options.y);
        for(var i=0u;i<layers;i++){
            let z=f32(i);
            let xy=(eye().xy+ray.xy*(178.+z*17.-eye().z)/ray.z)*.006+wind;
            let q=vec2f(dot(xy,vec2f(.75,.65)),dot(xy,vec2f(-.65,.75)));
            let rough=inkWash(q*3.9+z*vec2f(.33,.49));
            let d=inkWash(xy)+.33*rough+.143*inkWash(xy*11.+z*.54)-.039*abs(z-1.2);
            let sunward=inkWash(xy-vec2f(.247,.171))+.42*inkWash((xy-vec2f(.051,.034))*4.57+z*.13);
            if d>cover {scatterLight=sunward-.053*z;}
            cover=max(cover,d);
            base=max(base,d-.12*z);
        }
    }
    let edge=clamp(.65*fwidth(cover),.002,.065);
    let band=clamp(.65*fwidth(base),.003,.075);
    let shadow=smoothstep(.90-band,.90+band,base);
    let ridge=1.-smoothstep(.02,.194,cover-.864);
    let indirect=plate(scatterLight,.752,.035);
    var cloud=mix(vec3f(.989,.933,.832),vec3f(.728,.808,.909),shadow*(.49+.51*indirect));
    cloud=mix(cloud,vec3f(.518,.654,.854),smoothstep(1.01-band,1.01+band,base)*(.27+.73*indirect));
    cloud+=vec3f(.073,.061,.035)*(1.-plate(scatterLight,.57,.055));
    let ink=(1.-smoothstep(.874-edge,.874+edge,cover))*smoothstep(.72,.859,base);
    cloud=mix(cloud,vec3f(.45,.616,.814),ink);
    let embers=mix(vec3f(1.,.709,.428),vec3f(.446,.348,.587),shadow);
    cloud=mix(cloud,embers,night);
    cloud+=vec3f(.082,.057,.038)*ridge;
    cloud+=vec3f(.096,.062,.014)*ridge*glare;
    let window=smoothstep(.108,.36,length(ray-normalize(vec3f(-.18,1.,.545))));
    let veil=mix(1.,window,smoothstep(.06,.712,night));
    color=mix(color,cloud+vec3f(.17,.072,.016)*glare,smoothstep(.864-edge,.864+edge,cover)*smoothstep(.04,.24,ray.z)*veil);

    return color;
}
fn ground(p:Paint,dist:f32)->vec3f{
    let uv=p.world.xy;
    let grad=mat2x2f(dpdx(uv),dpdy(uv));
    let h=p.world.y;
    var rgb=vec3f(0.);
    let reach=smoothstep(113.,195.,h);
    let dry=smoothstep(333.,403.,h);
    let gate=smoothstep(574.,649.,h);
    let lightMap=textureSampleLevel(shade_map,linear_sampler,(uv+vec2f(500.,140.))*.001,0.);
    let patches=filtered(uv*.32)*.68+.32*filtered(uv*1.61);
    let flecks=maskAt(glaze,uv,vec2f(5.8/16.),grad).a+.502;
    let fine=1.-smoothstep(9.,39.,dist);
    let stamp=maskAt(pigments,uv,vec2f(.218,.17),grad);
    let brush=maskAt(pigments,uv+vec2f(.28,.33)/.104,vec2f(.104),grad);
    // Wide flowing colour masses stay legible from the cables above.
    let broad=filtered(uv*.036);
    let wash=.46*plate(patches,.38,.035)+.37*plate(patches,.565,.025)+.17*plate(patches,.71,.024);
    let pasture=mix(vec3f(.16,.403,.237),vec3f(.68,.795,.24),.56*wash+.44*broad);
    let alpine=mix(vec3f(.183,.41,.356),vec3f(.779,.813,.476),.42*wash+.58*broad);
    let ochre=mix(vec3f(.553,.266,.135),vec3f(.919,.685,.229),.57*wash+.43*broad);
    let heather=mix(vec3f(.178,.197,.322),vec3f(.601,.396,.674),.45*wash+.55*broad);
    let turf=mix(mix(pasture,alpine,reach),mix(ochre,heather,gate),dry);
    let earth=mix(mix(vec3f(.895,.641,.398),vec3f(.737,.352,.18),dry),vec3f(.513,.411,.505),gate);
    let trailEdge=trail(p.uv);
    let border=trailEdge+1.2*(patches-.5)+.34*(flecks-.5)+stamp.a*.7;
    let paving=1.-lightMap.r;
    let street=plate(paving+.29*(patches-.5)+stamp.b,.32,.123);
    let court=plate(paving+.18*(patches-.5),.756,.069);
    let grass=(1.-street)*plate(border,.045,.112)*plate(patches+.31*broad,.22+dry*.28,.055);
    let tracks=abs(trailEdge+.81+.23*(patches-.5));
    let rut=(1.-plate(tracks,.119,.045))*plate(flecks,.205,.094);
    let ridge=1.-plate(abs(tracks-.167),.041,.017);
    let edge=(1.-plate(abs(border+.075),.053,.036))*plate(flecks,.4,.053);
    let tone=.876+.191*wash+.052*plate(flecks,.74,.025)-.156*rut+(.094*ridge-.30*edge)*fine;
    let surface=stamp.g*.96+stamp.b*.76+brush.g*.78;
    let detail=mix(surface,stamp.a*.67+brush.a*.68,grass);
    let courses=maskAt(glaze,uv,vec2f(.215),grad).b;
    let worn=plate(lightMap.a+.12*stamp.g,.927,.054);
    let stoneRoad=max(court,(1.-grass)*plate(broad+.24*patches,.665,.046)*worn);
    let wet=(1.-plate(lightMap.g,.055,.025))*plate(lightMap.g,.001,.001);
    let blocks=mix(mix(vec3f(.733,.598,.463),vec3f(.58,.476,.417),dry),vec3f(.424,.361,.521),gate);
    let road=mix(earth,mix(earth*.72+vec3f(.167,.15,.175),blocks,court),stoneRoad);
    let tiles=uv*vec2f(.64,1.36)+stamp.a*.043+patches*.031;
    let grout=abs(fract(tiles+vec2f(floor(tiles.y)*.5,0.))-.5);
    let mortar=plate(max(grout.x,grout.y),.457,.027);
    let paver=hash(floor(tiles+vec2f(floor(tiles.y)*.5,0.)))-.5;
    let stones=(paver*.144-.288*mortar+.079*plate(grout.y,.37,.018))*court*fine;
    rgb=mix(road,turf,grass)*(tone+detail*fine+courses*1.26*stoneRoad*fine+stones);
    rgb*=mix(vec3f(.79,.87,1.),vec3f(1.),lightMap.a)*lightMap.a*(1.-.31*wet);

    return rgb;
}
// Filter decoded colours at the ray hit. Blending the packed RGB332
// indices directly would flash unrelated colours as the eye crosses a texel.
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
    let chop=.013+.012*near+.035*spray;
    let normal=normalize(vec3f((broad-.5)+(grain-.5)*.42,(foam-.5)*1.97,1./chop));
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
    rgb=mix(rgb,vec3f(.941,.994,.938),lip);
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

fn tinPrint(o:Paint,base:vec3f,weather:f32,chips:f32,band:f32,d:f32)->vec3f {
    let p=o.local.xy;
    let seed=fract(o.surface.y);
    let radius=o.uv.x;
    let near=1.-smoothstep(10.,41.,d);
    let phase=fract(p.x*3.26+seed);
    let ridge=abs(phase-.5);
    let seam=1.-plate(ridge,.092,.043);
    let shoulder=1.-plate(abs(phase-.631),.029,.022);
    let oxide=filtered(p*vec2f(8.72,.67)+seed);
    let flake=plate(oxide*.48+.62*weather+chips,.776,.072);
    var rgb=base;
    if radius>0. && d<129. {
        let q=vec2f(p.x,o.uv.y-p.y)/radius;
        if max(abs(q.x),abs(q.y))<.997 {
            let district=u32(o.surface.y);
            let offset=vec2f(f32(district%2u),f32(district/2u));
            let mural=textureSampleGrad(prints,linear_sampler,offset*.5+(q+1.)*.25,dpdx(q)*.25,dpdy(q)*.25).rgb;
            let alpha=plate(max(mural.r,max(mural.g,mural.b)),.128,.065);
            let coat=mural*mix(vec3f(.629,.574,.748),vec3f(1.13,1.097,.97),band);
            let dry=plate(oxide+.49*chips,.282,.052);
            let coverage=.91-.34*flake+.04*dry-.26*step(o.color.r,.42);
            rgb=mix(rgb,coat,coverage*alpha*(1.-smoothstep(78.,129.,d)));
        }
    }
    // Rust collects at the kick plate under the corrugation. A narrow
    // highlight catches the folded return opposite each recessed screw.
    let edge=1.-plate(abs(o.local.z-.166),.005,.002);
    let join=1.-plate(abs(fract(p.x*.64+seed)-.5),.012,.006);
    let kick=1.-plate(o.local.z,.163,.006);
    let key=length(vec2f((phase-.5)*.31,abs(fract(p.y*.61)-.5)*1.64));
    let bolt=1.-plate(key,.022,.008);
    let streak=plate(oxide-.38*chips,.724,.049);
    rgb*=1.+near*(.144*shoulder-.214*seam-.106*streak-.296*edge-.25*bolt);
    rgb=mix(rgb,vec3f(.643,.713,.684)*(.47+.61*band-.23*join+chips),kick*.68);
    return mix(rgb,vec3f(.487,.239,.101),near*flake*(.13+.3*seam+.22*kick));
}

fn siding(o:Paint,uv:vec2f,band:f32,d:f32)->vec3f {
    let yard=u32(o.surface.y)%4u;
    let base=array<vec3f,4>(vec3f(.213,.618,.64),vec3f(.222,.397,.641),vec3f(.698,.264,.141),vec3f(.378,.303,.524))[yard];
    let weather=filtered(uv*vec2f(3.8,.4));
    let chips=maskAt(glaze,uv,vec2f(.137,.189),mat2x2f(dpdx(uv),dpdy(uv))).g;
    let wall=mix(base,vec3f(.893,.769,.547),.076+.61*step(.59,fract(o.surface.y)));
    let horizontal=abs(o.local.z-.675);
    let rail=1.-plate(horizontal,.046,.004);
    let pinstripe=1.-plate(abs(horizontal-.073),.009,.003);
    let dash=plate(fract((uv.x+uv.y)*.63),.58,.014);
    let trim=mix(vec3f(.97,.732,.234),vec3f(.089,.126,.213),dash*.78);
    let gap=plate(abs(o.local.x)+.056*chips,o.uv.x+.093,.015);
    let enamel=mix(wall,trim,select(1.,gap,o.uv.x>0.)*(rail*.97+pinstripe*.78));
    let coat=mix(enamel,vec3f(.67,.486,.365),.52*plate(weather+chips,.858,.036));
    return tinPrint(o,coat,weather,chips,band,d)*(1.+chips*.81);
}

fn sandstone(base:vec3f,pos:vec3f,uv:vec2f,n:vec3f,grad:mat2x2f,d:f32)->vec3f{
    let rock=filtered(uv*vec2f(.36,.71));
    let trace=maskAt(pigments,uv+rock*.029/vec2f(.112,.17),vec2f(.112,.17),grad);
    let stroke=maskAt(pigments,uv,vec2f(.278),grad);
    let fault=filtered(uv*vec2f(.068,.154));
    let split=fract(pos.z*.316+.43*fault+.16*rock+.013*pos.x+.012*pos.y+.024*stroke.a);
    let cut=1.-smoothstep(.012,.039,split);
    let lip=smoothstep(.94,.991,split);
    let chalk=mix(vec3f(.736,.618,.497),vec3f(.991,.882,.693),smoothstep(.66,.97,base.r));
    let shell=mix(vec3f(.814,.55,.351),chalk,.42+.51*plate(fault+.23*rock,.652,.03));
    let near=1.-smoothstep(18.,69.,d);
    let grain=maskAt(glaze,uv,vec2f(.071,.181),grad).r;
    let cracks=(.145*lip-.45*cut)*(1.-abs(n.z))*(1.-smoothstep(72.,193.,d));
    return shell*(1.+cracks+(grain*.23+trace.r*1.39+stroke.b*.87+stroke.a*.17)*near);
}

fn waterlinePaint(o:Paint,base:vec3f,n:vec3f,l:f32,d:f32)->vec3f {
    let p=o.local;
    let id=-1.-round(o.uv.x);
    let model=o.surface.x;
    let close=1.-smoothstep(6.,22.,d);
    let flecks=(textureSampleLevel(pigments,linear_sampler,(p.xy+p.z*.45)*1.31,0.)-.502)*close;
    let towardsEye=normalize(eye()-o.world);
    if model==159. {
        let level=o.world.z-o.surface.y;
        let grain=filtered(o.world.xy*17.+view.options.x*vec2f(.36,1.84));
        let mark=level+.026*(grain-.49);
        let wet=plate(mark,.05,.02);
        let tip=dot(n,normalize(towardsEye+vec3f(-.57,-.43,.73)));
        let glint=plate(tip,.96,.015)*close;
        let vein=1.-plate(abs(p.y*.36-p.x-p.z*.91+.043+.067*flecks.a),.008,.005);
        var rock=base*(.92+.22*wet+flecks.g+flecks.a*.41);
        rock=mix(rock*vec3f(.47,.714,.872),rock,wet);
        rock+=vec3f(.93,.909,.714)*(.32*glint+.208*vein*close);
        return mix(rock,vec3f(.724,.964,.897),.83*(1.-plate(mark,.012,.008)));
    }
    if model==157. && id== -2. {
        let glint=filtered(o.world.xy*vec2f(13.,21.)+view.options.x*1.84);
        return vec3f(.063,.338,.339)+vec3f(.238,.363,.349)*plate(glint,.68,.091);
    }
    let dye=array<vec3f,4>(vec3f(1.,1.056,.901),vec3f(.868,1.,1.145),
                             vec3f(1.223,.928,.773),vec3f(1.095,.779,1.373))[u32(o.surface.y)];
    let fall=fract(o.surface.y);
    let tip=select(p.z*1.03,p.z*7.,model==157.);
    let lit=plate(abs(l)+.546*tip,.719,.054);
    var color=o.color*mix(vec3f(.723,.78,.932),vec3f(1.113,1.134,1.),lit);
    color*=dye*(.964+.151*fall+.46*flecks.a+.267*flecks.r);
    if model==157. {
        if id<= -3. && o.color.r>o.color.g {
            let petal=select(vec3f(1.19,.775,.997),vec3f(1.146,1.019,.782),fall>.41);
            color=mix(color*petal,o.color*1.27,.4*lit);
            color+=vec3f(.181,.097,.042)*plate(tip,.845,.074);
        }else{
            let shine=abs(dot(n,normalize(towardsEye+vec3f(-.57,-.43,.73))));
            color+=vec3f(.435,.522,.317)*plate(shine,.979,.009)*close;
        }
    }
    return color;
}
