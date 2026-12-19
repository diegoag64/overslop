
// Only linked in the Studio preview. Crosswind uses Z-up world metres.
struct WinterLook {
    twilight:f32, fog:f32, snow:f32, cover:f32,
    glow:f32, rows:f32, pad:vec2f,
}
@group(1) @binding(22) var<storage,read> winter: WinterLook;

// Shared by daylight and winter. Only edited batches carry full rotations.
fn quayOffset(t:Item,p:vec3f)->vec3f {
    if t.params.w==0. { return vec3f(rotate(p.xy,t.at.w),p.z)*t.size.x; }
    let q=vec3f(t.at.w,t.size.w,t.params.z);
    let scaled=p*t.size.xyz;
    return scaled+2.*cross(q,cross(q,scaled)+(t.params.w-2.)*scaled);
}
fn quayPlace(t:Item,p:vec3f,paint:f32)->vec4f {
    return vec4f(quayOffset(t,p)+t.at.xyz,select(paint,t.params.y-1.,t.params.y>0.));
}

@vertex fn draftVertex(@location(0) index:u32, @builtin(instance_index) instance:u32)->QuayOut {
    let t=atlas[exact_record(instance).word0];
    let face=atlas[u32(t.params.x)+index/3u];
    let corner=index%3u;
    let v=select(select(face.at,face.size,corner==1u),face.params,corner==2u);
    let placed=quayPlace(t,v.xyz,v.w);
    return QuayOut(clip(camera(placed.xyz)),placed.xyz,v.xyz,unpack(placed.w),0u);
}

@vertex fn winterVertex(v:QuayIn)->QuayOut {
    var o=quayVertex(v);
    let item=atlas[exact_record(v.instance).word0];
    // Preserve the packed finish and fade. Mark the whole window, including its frame.
    o.kind |= u32(item.params.x)<<16u;
    if (o.kind&255u)==28u {
        let cover=2.*fract(item.params.x);
        o.world-=quayOffset(item,vec3f(0.,0.,(1.-cover)*max(0.,o.local.z-.06)));
        o.rgb=unpack(f32(v.paint));
        o.clip=clip(camera(o.world));
    }
    return o;
}

fn winterHorizon()->vec3f {
    return mix(vec3f(.81,.79,.99),vec3f(.39,.27,.68),winter.twilight);
}

fn winterSurface(o:QuayOut)->vec4f {
    let p=o.world;
    let dist=distance(p,eye());
    let normal=normalize(cross(dpdx(p),dpdy(p)));
    let n=select(-normal,normal,dot(normal,eye()-p)>0.);
    let base=quayPaint(o).rgb;
    let k=o.kind&255u;
    let window=o.kind>>16u;
    let dusk=winter.twilight;
    let moon=mix(vec3f(.74,.83,1.),vec3f(.145,.175,.42),dusk);
    var col=base*moon+vec3f(.019,.018,.055)*dusk;
    let top=textureSampleLevel(harborHeight,linear_sampler,p.xy/96.+.5,0.).g*21.25;
    let openAir=1.-smoothstep(.1,.72,top-p.z);
    if n.z>.48 && k!=10u && k!=5u && k!=9u {
        let wind=noise(p.xy*1.7)+noise(p.xy*.41)*.6;
        let layer=smoothstep(.0,.4,1.65*winter.cover-.85*wind)*openAir;
        let powder=mix(vec3f(.91,.955,1.),vec3f(.34,.42,.75),dusk);
        col=mix(col,powder*(.68+.26*base.g+.10*wind),layer);
    }
    if k==28u {col=mix(vec3f(.94,.97,1.),vec3f(.43,.55,.97),dusk)*(.8+.2*n.z);}
    let warmth=vec3f(1.,.48,.12)*winter.glow;
    if window==2u {
        let edge=abs(o.local.x);
        let falloff=exp(-max(0.,edge-.45)*7.)*smoothstep(-.13,.3,o.local.z);
        col+=warmth*.49*falloff;
        if k==5u {
            let curtains=.93+.07*cos(o.local.x*24.);
            let glass=mix(vec3f(1.,.41,.077),vec3f(1.,.90,.43),clamp(o.local.z*.65,0.,1.));
            col=mix(col,glass*curtains*1.35,winter.glow);
        }
    }
    if k==9u || k==18u || k==15u {col+=warmth*1.45+o.rgb*.25;}
    // Pool light around the nearest pair of lampposts on each promenade.
    if winter.rows>.5 && p.z<4. {
        let stepY=14./max(1.,winter.rows-1.);
        let row=clamp(round((abs(p.y)-13.5)/stepY),0.,winter.rows-1.);
        let d=abs(p.xy)-vec2f(2.97,13.5+row*stepY);
        col+=warmth*exp(-dot(d,d)*.36)*(.36+.38*max(0.,n.z));
    }
    let mist=1.-exp(-winter.fog*max(0.,dist-5.)*.026);
    return vec4f(mix(col,winterHorizon(),mist),1.);
}

@fragment fn winterPaint(o:QuayOut)->@location(0) vec4f {
    return winterSurface(o);
}

@fragment fn winterOrnament(o:QuayOut)->@location(0) vec4f {
    let col=winterSurface(o);
    let radius=f32((o.kind>>8u)&255u)/16.;
    let dither=fract(52.9829189*fract(dot(floor(o.clip.xy),vec2f(.06711056,.00583715))));
    if smoothstep(radius*.57,radius,distance(o.world,eye()))<=dither {discard;}
    return col;
}

@fragment fn winterSky(@builtin(position) p:vec4f)->@location(0) vec4f {
    let uv=p.xy/exact_globals.viewport;
    let xz=rotate(vec2f((uv.x-.5)*aspect(),.5-uv.y),-game.lens.y);
    let yz=rotate(vec2f(game.lens.z*.5,xz.y),game.eye.w);
    let ray=normalize(vec3f(rotate(vec2f(xz.x,yz.x),-game.eye.z),yz.y));
    let sky=mix(vec3f(.17,.47,.88),vec3f(.018,.022,.12),winter.twilight);
    var col=mix(winterHorizon(),sky,smoothstep(-.14,.43,ray.z));
    let st=ray.xy/(1.+max(ray.z,0.))*196.;
    let star=hash(floor(st));
    col+=smoothstep(.985,1.,star)*(1.-smoothstep(.03,.21,length(fract(st)-.5)))*winter.twilight;
    let d=distance(ray,normalize(vec3f(-.26,1.,.19)));
    col+=vec3f(.38,.54,1.)*(.42*exp(-d*10.)+.34*exp(-d*31.));
    col=mix(col,vec3f(.94,.98,1.),1.-smoothstep(.055,.058,d));
    return vec4f(col,1.);
}

struct Flake {
    @builtin(position) clip:vec4f,
    @location(0) corner:vec2f,
    @location(1) @interpolate(flat) info:vec4f,
    @location(2) @interpolate(flat) alpha:f32,
}
@vertex fn snowfall(@location(0) corner:vec2f,@builtin(vertex_index) index:u32)->Flake {
    // The camera picks a range of integer columns. The column itself owns
    // every trajectory, so walking or turning never drags flakes with the eye.
    let id=index/6u;
    let cell=vec2f(f32(id%32u),f32((id/32u)%32u))-16.+floor(eye().xy/1.25);
    let key=cell+f32(id/1024u)*vec2f(61.,-73.);
    let a=hash(key);
    let b=hash(key+17.);
    let phase=hash(key-23.);
    let t=game.clock.x;
    let drift=vec2f(.59*sin(.71*t+phase*56.),.38*cos(.48*t+a*32.));
    let xy=(cell+vec2f(a,b))*1.25+drift;
    let z=32.*fract(phase-t*(.025+.027*b));
    let info=vec4f(xy,z,hash(key+64.));
    let view=camera(vec3f(xy,z));
    let dist=length(view);
    let size=(.009+.026*a)*(.88+.12*cos(phase*7.+t));
    let opacity=smoothstep(.35,1.5,dist)*(1.-smoothstep(12.,18.,dist));
    if opacity<.001 {return Flake(vec4f(0.,0.,-1.,1.),corner,info,0.);}
    return Flake(clip(view+vec3f(corner.x,0.,corner.y)*size),corner,info,opacity);
}
@fragment fn snowCrystal(f:Flake)->@location(0) vec4f {
    let ground=textureSampleLevel(harborHeight,linear_sampler,f.info.xy/96.+.5,0.).g*21.25;
    if f.info.w>=winter.snow || f.info.z<=ground { discard; }
    return vec4f(.90,.94,1.,f.alpha*(1.-smoothstep(.22,1.,length(f.corner))));
}
