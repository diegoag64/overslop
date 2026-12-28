// All billboards share one head basis, including their animation phase.
// Only the final projection depends on the eye. World geometry can occlude
// each fragment, while the effects themselves never write depth.
struct Painted {world:vec3f,local:vec3f,params:vec3f}
const inkColor=vec4f(.057,.077,.108,.94);
fn unpack(v:f32)->vec3f {return unpack4x8unorm(u32(v)).bgr;}
@vertex fn ev(@location(0) point:vec3f,@location(1) face:u32,@location(2) paint:u32,
              @location(3) at:vec4f,@location(4) size:vec4f,@location(5) params:vec3f,
              @location(6) hull:u32)->Paint {
    let q=point.xz;
    let kind=size.w;
    if kind==332. {
        let gun=view.gun;
        let centre=gun[3].xyz+gun[1].xyz*size.x-gun[2].xyz*.145;
        let pos=centre+.041*(view.head[0].xyz*q.x+view.head[1].xyz*q.y);
        return Paint(view.clip*vec4f(pos,1.),size.xyz,centre,vec2f(kind,at.w),params,q,centre);
    }
    if kind==330. || kind==331. {
        let axes=view.offhand;
        var uv=q;
        var xy=q*.69;
        if kind==331. {
            let hint=size.z>.5;
            xy=vec2f(0.,select(.040,-.045,hint))+(q*vec2f(24.,27.)+vec2f(size.y,0.))*select(.00136,.00103,hint);
            let cell=vec2f(size.x%16.,floor(size.x/16.));
            uv=(cell+q*vec2f(.49,-.49)+.5)/vec2f(16.,6.);
        }
        let centre=axes[3].xyz+axes[0].xyz*xy.x+axes[1].xyz*xy.y;
        var clip=view.clip*vec4f(centre,1.);
        clip.z=clip.w*.96;
        return Paint(clip,size.xyz,centre,vec2f(kind,at.w),params,uv,centre);
    }
    if kind==320. || kind==322. || kind==326. {
        let uv=q*vec2f(.5,-.5)+.5;
        var xy=at.xy+uv*at.zw;
        if size.z==3. || size.z==901. {xy.x-=uv.y*at.w*params.x;}
        else if params.x!=0. {xy=at.xy+at.zw*.5+rotate((uv-.5)*at.zw,params.x);}
        if size.z>=32. && size.z<128. {xy.x+=(.5-uv.y)*at.w*.119;}
        let panel=view.offhand;
        var pos=panel[3].xyz+panel[3].w*((xy.x-640.)*panel[0].xyz+(450.-xy.y)*panel[1].xyz);
        if kind==322. {
            pos=view.head[3].xyz+view.head[2].xyz*2.2
                +.0032*((xy.x-640.)*view.head[0].xyz+(505.-xy.y)*view.head[1].xyz);
        }
        if kind==326. {
            // Same tracked center and binocular basis as the radar. Preserve
            // its physical depth so nearer equipment can occlude the strip.
            pos=panel[3].xyz+vec3f(0.,.17,0.)+.156*view.head[1].xyz
                +.00081*(xy.x*view.head[0].xyz-xy.y*view.head[1].xyz);
        }
        var clip=view.clip*vec4f(pos,1.);
        if kind!=326. {clip.z=clip.w*.96;}
        return Paint(clip,size.yzz,pos,vec2f(kind,size.x),params,uv,pos);
    }
    let head=view.eye.xyz+toWorld(view.head[3].xyz);
    let right=toWorld(view.head[0].xyz);
    let up=toWorld(view.head[1].xyz);
    let forward=toWorld(view.head[2].xyz);
    let depth=dot(at.xyz-head,forward);
    let d=distance(at.xyz,head);
    var pos=at.xyz;
    var attr=size.xyz;
    var uv=q;
    var data=params;
    var offset=vec2f(0.);
    if kind==327. {
        // Intersect each eye's ray to the SAME contact with the glass.
        // The reticle slides within the aperture as the eye moves and
        // disappears behind its edge. No screen-space or cyclopean dot.
        let axis=toWorld(view.gun[1].xyz);
        let lateral=toWorld(view.gun[0].xyz);
        let vertical=toWorld(view.gun[2].xyz);
        let kick=view.gun[0].w*smoothstep(-.05,.29,1.-view.gun[0].w);
        let center=view.eye.xyz+toWorld(view.gun[3].xyz)+axis*(size.x-.023*kick)+vertical*size.y;
        let glass=center+size.z*(q.x*lateral+q.y*vertical);
        let ray=at.xyz-eye();
        let plane=dot(center-eye(),axis);
        let along=dot(ray,axis);
        let hit=eye()-center+ray*(plane/max(.001,along));
        let aim=vec2f(dot(hit,lateral),dot(hit,vertical))/size.z;
        let visible=plane>.055 && along>plane && dot(normalize(ray),axis)>.82;
        let scale=clamp(.0034*plane/size.z,.05,.15);
        return Paint(project(glass-view.eye.xyz,1.),unpack(at.w),glass,vec2f(kind,params.x),
            vec3f(select(vec2f(9.),aim,visible),scale),q,params);
    }
    if kind==328. {
        pos+=vec3f(q.x,0.,q.y)*at.w;
        return Paint(project(pos-view.eye.xyz,1.),attr,pos,vec2f(kind,at.w),params,q,at.xyz);
    }
    if kind==329. {
        pos+=(right*q.x+up*q.y)*max(.008,.006*d);
        return Paint(project(pos-view.eye.xyz,1.),attr,pos,vec2f(kind,at.w),params,q,at.xyz);
    }
    if kind==321. {
        let shape=params.x;
        let h=q.y*.5+.5;
        if shape>=43. {
            let delta=head.xy-at.xy;
            let axis=normalize(vec2f(-delta.y,delta.x)+vec2f(.00001));
            let shift=q.x*min(size.x,.154*length(delta))+h*at.w;
            pos+=vec3f(axis*shift,h*size.y+size.z)*smoothstep(.6,3.4,length(delta));
        }else if shape==42. {
            pos+=vec3f(cos(at.w)*q.x,-sin(at.w)*q.x,q.y)*size.x;
        }else if shape==36. {
            let delta=size.xyz-at.xyz;
            let side=normalize(cross(delta,head-at.xyz)+vec3f(.00001));
            let width=min(at.w,.012*max(0.,min(depth,dot(size.xyz-head,forward))))*mix(1.,params.z,h);
            pos=mix(at.xyz,size.xyz,h)+(side*q.x+normalize(delta+vec3f(.00001))*q.y*.61)*width;
        }else{
            let limit=array<f32,13>(.37,.37,.225,.126,.26,.045,.096,.091,.032,.164,.056,.132,.096);
            var r=min(size.x,max(.01,depth*limit[u32(shape-30.)]));
            if shape<=31. && params.z<16. {r*=smoothstep(4.,10.,params.z);}
            if shape==33. {
                pos+=right*q.x*r+vec3f(0.,0.,(q.y+1.)*r-.075);
            }else{pos+=(right*q.x+up*q.y)*r;}
        }
        return Paint(project(pos-view.eye.xyz,1.),params,pos,vec2f(kind,shape),params,q,vec3f(q.x*.5,0.,h));
    }
    if kind==300. {
        let delta=size.xyz-at.xyz;
        let v=cross(delta,head-at.xyz);
        let side=select(right,v/max(length(v),.00001),length(v)>.00001);
        let t=q.x*.5+.5;
        pos=mix(at.xyz,size.xyz,t)+side*q.y*params.x;
        attr=unpack4x8unorm(u32(params.y)).bgr;
    }else if kind==301. {
        let shard=particle(q,u32(params.x),at,size.xyz);
        let shrink=clamp(depth/(shard.power*3.9),.13,1.);
        offset=shard.offset*shrink;
        pos+=forward*(shard.depth-.12)*shrink;
        attr=shard.attr.xyz;
        data.x=shard.attr.w;
    }else if kind==302. {
        offset=q*min(select(.113,.139,size.x==1.),d*.19);
        pos-=forward*.014;
    }else if kind==308. {
        let life=at.w/16.;
        let phase=size.x*2.4+life*.89;
        offset=(q*(.014+.025*life)+vec2f(cos(phase)*.031*life,sin(phase)*.025*life+.127*life*life));
        pos+=params*(.04+life*(.05+size.x*.034));
    }else if kind==303. {
        let near=select(.056,.132,size.y==41.);
        offset=q*min(size.x,max(.01,depth*near));
    }else if kind==304. || kind==307. {
        let ko=kind==307. || size.z>.5;
        let pop=max(0.,1.-at.w/8.);
        let scale=clamp(d,2.,35.)*.001*min(1.,(27.-at.w)/7.);
        let base=select(vec2f(48.,43.+2.45*at.w),vec2f(-55.,51.+1.75*at.w),ko);
        if kind==307. {
            offset=(base+q*vec2f(51.,28.)*(1.+.24*pop))*scale;
        }else{
            offset=(base+(q*vec2f(24.,28.)+vec2f(size.y,0.))*(.71+.21*pop))*scale;
            let cell=vec2f(size.x%16.,floor(size.x/16.));
            uv=(cell+q*vec2f(.49,-.49)+.5)/vec2f(16.,6.);
        }
        pos-=forward*min(.38,d*.086);
    }else if kind==305. {
        offset=q*.087;
    }else if kind==306. {
        offset=q*clamp(d*.017,.105,.77);
    }
    if kind==311. {
        let shift=rotate(q*.5*size.xy,-size.z);
        pos+=vec3f(shift,dot(shift,params.xy));
    }else if kind==312. {
        let puff=drift(at,vec4f(size.xy,1.,size.z),vec4f(0.),view.options.x,view.eye.w,q);
        pos=puff.pos;
        offset=puff.offset;
        attr=puff.pigment;
        if size.z==1.{attr=mix(attr,vec3f(.9,.855,.84),1.-exp(-.0028*max(0.,distance(pos,head)-6.)));}
        data=vec3f(puff.state.y*smoothstep(.5,2.8,dot(pos-head,forward)),puff.state.zw);
        pos+=offset.x*right+offset.y*up;
        return Paint(project(pos-view.eye.xyz,1.),attr,pos,vec2f(kind,size.z),data,q,at.xyz);
    }else if kind==313. {
        offset=vec2f(0.,.109)+q*vec2f(.084,.025);
    }else if kind==314. {
        offset=vec2f(0.,select(.119,.099,size.z>.5))+(q*vec2f(24.,27.)+vec2f(size.y,0.))*select(.00039,.00034,size.z>.5);
        let cell=vec2f(size.x%16.,floor(size.x/16.));
        uv=(cell+q*vec2f(.49,-.49)+.5)/vec2f(16.,6.);
    }else if kind==317. {
        // Keep the sight at the surface depth in both eyes.
        let radius=clamp(d*.023,.024,1.45);
        offset=q*radius;
    }else if kind==315. || kind==316. {
        // Gripped display, in metres. Keep it level during the reload tilt.
        offset=q*vec2f(.060,.028);
        if kind==316. {
            let amount=size.z>.5;
            offset=vec2f(0.,select(.012,-.009,amount))+(q*vec2f(24.,27.)+vec2f(size.y,0.))*select(.00033,.00052,amount);
            let cell=vec2f(size.x%16.,floor(size.x/16.));
            uv=(cell+q*vec2f(.49,-.49)+.5)/vec2f(16.,6.);
        }
        // The housing changes sides in left-handed mode. Keep glyphs readable.
        let textRight=cross(view.gun[1].xyz,view.gun[2].xyz);
        let panel=view.gun[3].xyz-.098*view.gun[0].xyz+offset.x*textRight
            -.051*view.gun[1].xyz+(offset.y+.044)*view.gun[2].xyz;
        return Paint(view.clip*vec4f(panel,1.),attr,panel,vec2f(kind,at.w),data,uv,at.xyz);
    }else if kind>=323. && kind<=325. {
        // Billboard in the same world position for both eyes. The distance
        // and bearing stay readable even for markers across the basin.
        let scale=max(1.,d);
        offset=q*.027*scale;
        if kind==325. {
            offset=(vec2f(0.,.053)+q*vec2f(.067,.021))*scale;
        }else if kind==324. {
            offset=(vec2f(0.,.053)+(q*vec2f(24.,27.)+vec2f(size.y,0.))*.00063)*scale;
            let cell=vec2f(size.x%16.,floor(size.x/16.));
            uv=(cell+q*vec2f(.49,-.49)+.5)/vec2f(16.,6.);
        }
    }else if kind>=309. {
        // Keep the restart prompt binocular and at a stable reading distance.
        pos=head+forward*1.75+up*.28;
        if kind==309. {
            offset=q*vec2f(.79,.235);
        }else{
            let hint=size.z>.5;
            let line=select(.074,-.12,hint);
            offset=vec2f(0.,line)+(q*vec2f(24.,27.)+vec2f(size.y,0.))*select(.0038,.0021,hint);
            let cell=vec2f(size.x%16.,floor(size.x/16.));
            uv=(cell+q*vec2f(.49,-.49)+.5)/vec2f(16.,6.);
        }
    }
    pos+=offset.x*right+offset.y*up;
    var clip=project(pos-view.eye.xyz,1.);
    if kind>=309. && kind<=310. {clip.z=clip.w*.92;}
    // The grip query already checks both hand and body sightlines. Waterfall
    // paint can cover the underlying cliff. Bias only the UI depth, keeping
    // the two projected centres and the rope itself in world space.
    if kind>=323. && kind<=325. && at.w<1.5 {clip.z=max(clip.z,clip.w*.025);}
    if kind==317. && at.w<1.5 {clip.z=max(clip.z,clip.w*.025);}
    return Paint(clip,attr,pos,vec2f(kind,at.w),data,uv,at.xyz);
}

fn radar(q:vec2f,destination:vec3f)->vec4f{
    let r=length(q);
    if r>1. {discard;}
    let ink=vec3f(.045,.068,.131);
    let gold=vec3f(1.,.765,.16);
    var rgb=ink;
    if r<.935{
        let a=atan2(q.y,q.x+.0001);
        let ring=min(abs(r-.49),abs(r-.86));
        let tick=abs(fract(a*1.909859+.5)-.5);
        rgb=mix(vec3f(.065,.151,.231),vec3f(.286,.49,.602),1.-smoothstep(.008,.024,ring));
        if tick<.037 && r>.78{rgb=vec3f(.74,.86,.87);}
        if abs(q.x)<q.y*.63 {rgb+=vec3f(.047,.116,.135);}
        let head=view.eye.xyz+toWorld(view.head[3].xyz);
        let f=toWorld(view.head[2].xyz).xy;
        let dir=f/max(.001,length(f));
        for(var i=0u;i<24u;i++){
            if view.bots[i].state.x==0.{continue;}
            let delta=view.bots[i].at.xy-head.xy;
            let p=vec2f(dot(delta,vec2f(dir.y,-dir.x)),dot(delta,dir))/max(36.,length(delta)*1.22);
            let d=length(q-p);
            if d<.104{rgb=ink;}
            if d<.073{rgb=select(vec3f(1.,.174,.166),vec3f(1.,.974,.682),view.bots[i].state.z>.5);}
        }
        if destination.z>.5 {
            let delta=destination.xy-head.xy;
            let pin=vec2f(dot(delta,vec2f(dir.y,-dir.x)),dot(delta,dir))/max(36.,length(delta)*1.22);
            let v=abs(q-pin);
            if v.x+v.y<.18 {rgb=ink;}
            if v.x+v.y<.135 {rgb=gold;}
        }
        if abs(q.x)<(.153-q.y)*.48 && q.y> -.114+abs(q.x)*.48 {rgb=gold;}
    }else if r<.967{rgb=vec3f(.26,.97,1.);}
    // Keep contacts opaque against the terrain, with translucent glass
    // between the rings and a cyan rim matching the projector.
    return vec4f(rgb,select(.84,1.,r>.93 || rgb.r>.6));
}

@fragment fn ef(p:Paint)->@location(0) vec4f{
    let kind=p.surface.x;
    let t=p.surface.y;
    if kind==321. {
        let color=powerPaint(Painted(p.world,p.local,vec3f(t,round(p.color.y),p.color.z)));
        return vec4f(color.rgb*color.rgb,color.a);
    }
    if kind==320. || kind==322. || kind==326. {
        if round(p.color.y)==900. {
            let d=.25*fwidth(p.uv);
            let a=textureSampleLevel(wordmark,linear_sampler,p.uv+d,0.);
            let b=textureSampleLevel(wordmark,linear_sampler,p.uv-d,0.);
            let c=textureSampleLevel(wordmark,linear_sampler,p.uv+vec2f(d.x,-d.y),0.);
            let e=textureSampleLevel(wordmark,linear_sampler,p.uv+vec2f(-d.x,d.y),0.);
            let logo=(a+b+c+e)*.25;
            return vec4f(logo.rgb*logo.rgb,logo.a);
        }
        if round(p.color.y)==901. {
            let selected=unpack(t).r>.8;
            let u=p.uv.y+.43*(p.uv.x-.5);
            let base=select(vec3f(.091,.157,.236),vec3f(1.,.752,.113),selected);
            let upper=select(vec3f(.129,.205,.303),vec3f(1.,.906,.392),selected);
            let bottom=select(vec3f(.064,.096,.163),vec3f(.934,.58,.16),selected);
            let rgb=select(select(upper,base,u>.39),bottom,u>.84);
            return vec4f(rgb*rgb,1.);
        }
        let paint=printLabel(Overlay(p.clip,p.uv,vec4f(t,p.color.x,round(p.color.y),0.)));
        return vec4f(paint.rgb*paint.rgb,paint.a);
    }
    let q=p.uv;
    let ink=vec3f(.049,.046,.108);
    let gold=vec3f(1.,.764,.117);
    var c=vec4f(p.color,1.);
    if kind==332. {
        let rim=abs(length(q)-.87);
        let arrow=abs(q.y+.78*abs(q.x)-.20);
        let edge=min(rim,max(arrow,abs(q.x)-.32));
        if edge>.129 {discard;}
        let accent=select(gold,vec3f(.08,1.,.76),t>.5);
        return vec4f(select(ink,accent*accent,edge<.068),.94);
    }
    if kind==330. {
        let r=length(q);
        if r>1. {discard;}
        let aqua=vec3f(.18,.98,.92);
        let count=round(p.color.z);
        let stepAngle=6.2831853/count;
        let phase=select(0.,-1.5707963,count==2.);
        let slot=round((atan2(q.x,q.y+.00001)-phase)/stepAngle);
        let id=u32((slot+count)%count);
        let selected=f32(id)==t;
        let equipped=f32(id)==round(p.color.y);
        let owned=(u32(round(p.color.x))&(1u<<id))!=0u;
        let axis=vec2f(sin(slot*stepAngle+phase),cos(slot*stepAngle+phase));
        let side=abs(dot(q,vec2f(axis.y,-axis.x)));
        let gap=dot(q,axis)*sin(stepAngle*.5)-side*cos(stepAngle*.5);
        let accent=select(select(vec3f(.25,.35,.47),aqua,equipped),gold,selected);
        let pane=select(vec3f(.11,.18,.29),vec3f(.16,.25,.36),q.y>.04);
        var rgb=select(ink,select(pane,gold,selected),owned);
        if r<.41 {
            rgb=select(ink,vec3f(.11,.16,.25),q.y>0.);
            if abs(r-.38)<.009 {rgb=select(aqua,gold,t>=0.);}
            if abs(q.y)<.003 && abs(q.x)<.21 {rgb=vec3f(.28,.36,.5);}
        } else if gap<.012 || r>.979 {
            rgb=ink;
        } else if r>.938 || r<.44 || gap<.021 {
            rgb=accent;
        } else {
            let icon=(q-axis*.682)*vec2f(2.12,-2.12)+.5;
            if all(icon>vec2f(0.)) && all(icon<vec2f(1.)) {
                let cell=vec2f(f32(id%4u),f32(id/4u));
                let paint=textureSampleLevel(arsenalArt,linear_sampler,(cell+icon)/vec2f(4.,2.),0.);
                rgb=mix(rgb,paint.rgb,paint.a*select(.30,1.,owned));
            }
            if equipped && abs(r-.905)<.014 && side<.11 {rgb=aqua;}
            if !owned && abs(dot(q,axis)-.87)<.018 && side<.063 {rgb=vec3f(.67,.75,.82);}
        }
        return vec4f(rgb*rgb,1.);
    }
    if kind==327. {
        let edge=select(max(abs(q.x),abs(q.y)),length(q),t>.5);
        if edge>1. {discard;}
        let rim=smoothstep(.88,.98,edge);
        let color=select(p.color,vec3f(.12,1.,.57),p.local.y>.5);
        let distance=length(q-p.normal.xy)/p.normal.z;
        let aa=clamp(fwidth(distance)*.6,.07,.72);
        let fill=1.-smoothstep(.86-aa,.86+aa,distance);
        let keyline=1.-smoothstep(1.46-aa,1.46+aa,distance);
        let tick=abs(distance-3.4)<.38 && min(abs(q.x-p.normal.x),abs(q.y-p.normal.y))>p.normal.z*.97;
        var lens=vec4f(mix(vec3f(.05,.48,.68),color,rim),.06+.7*rim);
        if tick {lens=vec4f(.25,1.,.92,.95);}
        return mix(lens,vec4f(mix(ink,vec3f(1.,.075,.018),fill),1.),keyline);
    }
    if kind==328. {
        let r=length(q);
        if r>1. {discard;}
        let band=floor(r*5.);
        var stripe=select(vec3f(.89,.87,.66),vec3f(.024,.046,.092),band%2.==1.);
        if r<.2 {stripe=select(vec3f(.019,.034,.074),gold,r>.145);}
        if r>.86 {stripe=select(ink,gold,r>.91 && r<.97);}
        if min(abs(q.x),abs(q.y))<.023 && r>.2 && r<.86 {stripe=vec3f(.04,.57,.71);}
        let mark=length(q-p.color.xy);
        if mark<max(.055,.0019*distance(eye(),p.world)) {stripe=vec3f(.009,1.,.64);}
        return vec4f(stripe,1.);
    }
    if kind==329. {
        let r=length(q);
        if r>1. {discard;}
        return vec4f(1.,.025+.8*(1.-smoothstep(.12,.32,r)),.045,1.-smoothstep(.4,1.,r));
    }
    if kind==300. {
        let edge=abs(q.y);
        let core=1.-smoothstep(.22,.49,edge);
        c=vec4f(mix(p.color,vec3f(1.,.992,.886),core*.94),t*(1.-smoothstep(.7,1.,edge)));
        if p.normal.z>.5 {
            c=vec4f(mix(ink,c.rgb,1.-smoothstep(.57,.72,edge)),c.a);
            c.a=t*(1.-smoothstep(.84,1.,edge));
        }
    }else if kind==301. {
        // Mode, palette and attack shape are integer tags. Perspective
        // interpolation must not change a smoke lobe into a solid quad.
        let mode=round(p.color.x);
        if (mode==0. || mode==5. || mode==7.) && abs(q.x)+abs(q.y)>1.{discard;}
        c=particleColor(q,vec4f(mode,round(p.color.y),p.color.z,p.normal.x));
    }else if kind==302. {
        let arm=round(p.color.x);
        c=flashPaint(q*204.,arm,t,4.);
        let u=length(q);
        let a=atan2(q.y,q.x+.00001);
        let spike=pow(abs(cos(3.*a+.23*t)),12.);
        let fade=max(0.,1.-t/4.);
        let ray=abs(fract(a*1.27324+t*.025)-.5);
        if ray<.075*(1.-u) && u<.83*fade && u>.18 {
            c=vec4f(elementTint(arm),.93*fade);
        }
        let flare=(.19+.46*spike)*fade;
        if u<flare{
            c=vec4f(mix(vec3f(1.),elementHot(arm),smoothstep(.06,.24,u)),1.);
        }
    }else if kind==308. {
        let phase=p.color.x*2.4;
        let u=t/16.;
        let d=length(q)+.1*sin(atan2(q.y,q.x+.0001)*5.+phase+u*4.);
        if d>.86 {discard;}
        let shade=mix(vec3f(.285,.258,.347),vec3f(.941,.858,.766),plate(d-.22*q.y,.45,.07));
        c=vec4f(shade,(1.-u)*.33*smoothstep(0.,3.,t));
    }else if kind==303. {
        c=vec4f(strikePaint(q,round(p.color.y),round(p.color.z),t),1.);
    }else if kind==304. || kind==310. || kind==314. || kind==316. || kind==324. || kind==331. {
        let mask=textureSampleLevel(letters,linear_sampler,q,0.).r;
        let width=clamp(fwidth(mask)*.55,.027,.14);
        let fill=smoothstep(.48-width,.48+width,mask);
        c=vec4f(mix(ink,select(gold,vec3f(1.),p.color.z>.5),fill),smoothstep(.29-width,.29+width,mask));
        if kind==324. && t>.5 {c=vec4f(mix(ink,vec3f(.06,.94,1.),fill),c.a);}
    }else if kind==323. {
        if t>1.5 {
            if abs(q.x)>.68 || abs(q.y-.57*abs(q.x))>.20 {discard;}
            return vec4f(1.,.04,.085,1.);
        }
        let edge=abs(q.x)+abs(q.y);
        if edge>1. {discard;}
        c=vec4f(select(ink,gold,edge<.82 && edge>.48),1.);
        if edge<.23 {c=vec4f(1.,1.,1.,1.);}
    }else if kind==317.{
        let r=length(q);
        let m=min(abs(q.x),abs(q.y));
        let latch=t>.5;
        let accent=select(vec3f(.12,.97,1.),gold,latch);
        let rim=abs(r-.65);
        let ticks=m<.14 && r>.38 && r<.96;
        if t>1.5 {
            if r>.29 {discard;}
            c=vec4f(vec3f(.46,1.,1.),.9);
        }else{
            if r>.19 && !ticks && rim>.156 {discard;}
            let fill=(rim<.083 && m>.14) || (ticks && m<.075 && r<.886);
            c=vec4f(select(select(ink,accent,fill),vec3f(1.),r<.113),.96);
        }
    }else if kind==315.{
        let side=abs(q.x-.028*q.y);
        if side>.983 {discard;}
        let accent=select(gold,vec3f(1.,.16,.09),t>.5);
        var plateColor=select(ink,accent,side>.929);
        if q.y< -.82 && view.gun[1].w>0. && q.x<view.gun[1].w*2.-1.{
            plateColor=vec3f(.17,.96,.85);
        }
        c=vec4f(plateColor,.965);
    }else if kind==305.{
        c=radar(q,p.color);
    }else if kind==313. || kind==325.{
        let edge=abs(q.x-.09*q.y);
        if edge>.91 {discard;}
        c=vec4f(select(ink,gold,edge>.79),1.);
    }else if kind==306. {
        // An angular floor on the marker keeps distant silhouettes readable.
        // Leave the body, hit volume and occlusion at their authored size.
        let v=abs(q.x);
        let edge=max(v-.72,abs(q.y+.27-v*.62)-.26);
        let charge=p.color.x>.5;
        let tint=select(vec3f(1.,.18,.15),vec3f(1.,.92,.3),charge);
        if t<1. && abs(q.y-.68)<.22{
            c=vec4f(select(ink,tint,q.x<t*1.92-.96 && abs(q.y-.68)<.12),1.);
        }else{
            if edge>.13 {discard;}
            c=vec4f(select(ink,tint,edge<0.),select(smoothstep(10.,14.,p.color.y),1.,charge || t<1.));
        }
    }else if kind==311. {
        c=contactPaint(q*.5,t,p.world,p.normal.z);
    }else if kind==312. {
        c=vaporPaint(q,vec4f(t,p.normal),p.color);
    }else if kind==309. {
        let x=q.x-.061*q.y;
        let edge=max(abs(x)+.12*abs(q.y),abs(q.y));
        if edge>1. || abs(x)>.92 {discard;}
        let accent=select(vec3f(1.,.244,.147),vec3f(.112,.954,.936),t>.5);
        var panelColor=select(vec3f(.08,.117,.182),ink,q.y< -.16);
        if edge>.91 || abs(x)>.83 || abs(q.y+.16)<.014 {panelColor=accent;}
        if edge>.964 || abs(x)>.891 {panelColor=ink;}
        c=vec4f(panelColor,.975);
    }else if kind==307.{
        let edge=abs(q.x-.16*q.y)+.29*abs(q.y);
        if edge>1. {discard;}
        c=vec4f(select(ink,vec3f(1.,.355,.13),edge<.9 && abs(q.y)<.84),1.);
    }
    return vec4f(c.rgb*c.rgb,c.a);
}
fn noise(p:vec2f)->f32{
    let i=floor(p);let u=fract(p);let a=u*u*(3.-2.*u);
    return mix(mix(hash(i),hash(i+vec2f(1.,0.)),a.x),mix(hash(i+vec2f(0.,1.)),hash(i+1.),a.x),a.y);
}
