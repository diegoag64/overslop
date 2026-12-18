// All billboards share one head basis, including their animation phase.
// Only the final projection depends on the eye. World geometry can occlude
// each fragment, while the effects themselves never write depth.
@vertex fn ev(@location(0) point:vec3f,@location(1) face:u32,@location(2) paint:u32,
              @location(3) at:vec4f,@location(4) size:vec4f,@location(5) params:vec3f,
              @location(6) hull:u32)->Paint {
    let q=point.xz;
    let kind=size.w;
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
        offset=vec2f(0.,.098)+q*vec2f(.059,.014);
    }else if kind==314. {
        offset=vec2f(0.,.098)+(q*vec2f(24.,27.)+vec2f(size.y,0.))*.00045;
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
        let axes=mat3x3f(view.gun[0].xyz,view.gun[1].xyz,view.gun[2].xyz);
        let panel=view.gun[3].xyz+axes*vec3f(offset.x-.098,-.051,offset.y+.044);
        return Paint(view.clip*vec4f(panel,1.),attr,panel,vec2f(kind,at.w),data,uv,at.xyz);
    }else if kind>=309. {
        // Keep the restart prompt binocular and at a stable reading distance.
        pos=head+forward*1.75+up*.28;
        if kind==309. {
            offset=q*vec2f(.79,.235);
        }else{
            let hint=size.z>.5;
            let line=select(.074,-.12,hint);
            offset=vec2f(0.,line)+(q*vec2f(24.,27.)+vec2f(size.y,0.))*select(.0042,.0023,hint);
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
    if kind==317. && at.w<1.5 {clip.z=max(clip.z,clip.w*.025);}
    return Paint(clip,attr,pos,vec2f(kind,at.w),data,uv,at.xyz);
}

fn radar(q:vec2f)->vec4f{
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
        for(var i=0u;i<9u;i++){
            if view.bots[i].state.x==0.{continue;}
            let delta=view.bots[i].at.xy-head.xy;
            let p=vec2f(dot(delta,vec2f(dir.y,-dir.x)),dot(delta,dir))/max(36.,length(delta)*1.22);
            let d=length(q-p);
            if d<.104{rgb=ink;}
            if d<.073{rgb=select(vec3f(1.,.174,.166),vec3f(1.,.974,.682),view.bots[i].state.z>.5);}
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
    let q=p.uv;
    let ink=vec3f(.049,.046,.108);
    let gold=vec3f(1.,.764,.117);
    var c=vec4f(p.color,1.);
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
    }else if kind==304. || kind==310. || kind==314. || kind==316. {
        let mask=textureSampleLevel(letters,linear_sampler,q,0.).r;
        let width=clamp(fwidth(mask)*.55,.027,.14);
        let fill=smoothstep(.48-width,.48+width,mask);
        c=vec4f(mix(ink,select(gold,vec3f(1.),p.color.z>.5),fill),smoothstep(.29-width,.29+width,mask));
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
        c=radar(q);
    }else if kind==313.{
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
