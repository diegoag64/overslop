struct Bot { at:vec4f, state:vec4f, mark:vec4f, joints:array<vec4f,96> }
struct View { clip: mat4x4f, eye: vec4f, gun: mat4x4f, combat:vec4f, bots:array<Bot,24>, options:vec4f, head:mat4x4f, offhand:mat4x4f, rig:array<vec4f,105>, field:vec4f,titan:vec4f,sweep:vec4f,drive:vec4f }
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var visibility:texture_2d<f32>;
@group(0) @binding(2) var shade_map:texture_2d<f32>;
@group(0) @binding(3) var pigments:texture_2d<f32>;
@group(0) @binding(4) var glaze:texture_2d<f32>;
@group(0) @binding(5) var leaves:texture_2d<f32>;
@group(0) @binding(6) var prints:texture_2d<f32>;
@group(0) @binding(7) var lamplight:texture_2d<f32>;
@group(0) @binding(8) var letters:texture_2d<f32>;
@group(0) @binding(9) var panel:texture_2d<f32>;
@group(0) @binding(10) var storeArt:texture_2d<f32>;
@group(0) @binding(11) var arsenalArt:texture_2d<f32>;
@group(0) @binding(12) var linear_sampler:sampler;

fn rotate(p:vec2f,a:f32)->vec2f{
    return mat2x2f(cos(a),sin(a),-sin(a),cos(a))*p;
}
fn toWorld(v:vec3f)->vec3f{
    let c=cos(view.eye.w);let s=sin(view.eye.w);
    return vec3f(mat2x2f(c,-s,s,c)*vec2f(v.x,-v.z),v.y);
}
fn eye()->vec3f{return view.eye.xyz+toWorld(vec3f(view.head[0].w,view.head[1].w,view.head[2].w));}
fn project(v:vec3f,w:f32)->vec4f{
    let c=cos(view.eye.w);let s=sin(view.eye.w);
    let xy=mat2x2f(c,s,-s,c)*v.xy;
    return view.clip*vec4f(xy.x,v.z,-xy.y,w);
}
struct Paint {
    @builtin(position) clip: vec4f,
    @location(0) color: vec3f,
    @location(1) world: vec3f,
    // Model and style are constant per instance. Perspective interpolation
    // can round pool style 3 above the water cutoff on alternating rows.
    @location(2) @interpolate(flat) surface: vec2f,
    @location(3) normal: vec3f,
    @location(4) uv: vec2f,
    @location(5) local:vec3f,
}
@vertex fn vs(@location(0) point: vec3f, @location(1) face: u32, @location(2) paint: u32,
              @location(3) at: vec4f, @location(4) packedSize: vec4f, @location(5) params: vec3f,
              @location(6) hull: u32) -> Paint {
    let ink=packedSize.w>500.;
    let size=vec4f(packedSize.xyz,select(packedSize.w,packedSize.w-512.,ink));
    let tm=view.options.x;
    let edge=unpack4x8snorm(hull).xyz;
    if size.w== -5. {
        var clip=project(point,0.);
        clip.z=clip.w*.000001;
        return Paint(clip,vec3f(0.),point,vec2f(-5.,0.),point,vec2f(0.),point);
    }
    if size.w== -6. {
        let pos=view.head[3].xyz+view.head[2].xyz*1.55+view.head[0].xyz*point.x*.82+view.head[1].xyz*point.z*.615;
        var clip=view.clip*vec4f(pos,1.);
        clip.z=clip.w*.99;
        return Paint(clip,vec3f(0.),point,vec2f(-6.,0.),point,point.xz*vec2f(.5,-.5)+.5,point);
    }
    if size.w == -10. {
        let axes=mat3x3f(view.offhand[0].xyz,view.offhand[1].xyz,view.offhand[2].xyz);
        let part=paint>>24u;
        var p=point;
        var n=unpack4x8snorm(face).xyz;
        if ink {p+=edge*1.1;}
        if part==1u {
            let hub=vec2f(-32.,-10.);
            let turn=view.offhand[1].w;
            p=vec3f(p.x,hub+rotate(p.yz-hub,turn));
            n=vec3f(n.x,rotate(n.yz,turn));
        }
        let pos=view.offhand[3].xyz+axes*(p*.001);
        let surface=vec2f(select(199.,-9.,ink),f32(part));
        return Paint(view.clip*vec4f(pos,1.),unpack4x8unorm(paint).xyz,view.eye.xyz+toWorld(pos),surface,toWorld(axes*n),vec2f(0.),point*.001);
    }
    if size.w < -1.5 {
        // Arsenal models are authored in centimetres around the barrel.
        let axes=mat3x3f(view.gun[0].xyz,view.gun[1].xyz,view.gun[2].xyz);
        if size.w == -4. {
            // A segmented health strip beside the grip, clear of both sights.
            let pos=view.gun[3].xyz+axes*vec3f(point.x*14.-.098,point.y*.00013-.051,point.z*3.25);
            let clip=view.clip*vec4f(pos,1.);
            return Paint(clip,view.combat.xyz,vec3f(0.),vec2f(230.,view.combat.w),pos,point.xz*125.+.5,point);
        }
        // The mesh recoils about the grip. Aim and hit tests stay in the
        // sampled controller frame, with no camera movement.
        let glove=size.w<= -7.;
        let left=size.w== -8.;
        let j=3u*select(min(paint>>24u,2u),paint>>24u,glove);
        let a=view.rig[j];let b=view.rig[j+1u];let c=view.rig[j+2u];
        let bone=transpose(mat3x3f(a.xyz,b.xyz,c.xyz));
        let kick=select(view.gun[0].w*smoothstep(-.05,.29,1.-view.gun[0].w),0.,left);
        let id=u32(view.gun[3].w);
        let recoil=array<f32,8>(.069,.054,.082,.058,.094,.127,0.,.161);
        let reload=sin(view.gun[1].w*3.141593);
        let cut=select(0.,sin(view.gun[0].w*3.141593),id==6u);
        let angle=kick*kick*recoil[id]+.23*reload-.94*cut;
        let lift=mat3x3f(vec3f(1.,0.,0.),vec3f(0.,cos(angle),sin(angle)),vec3f(0.,-sin(angle),cos(angle)));
        let p=(bone*point+vec3f(a.w,b.w,c.w))*.01+select(vec3f(0.),bone*edge*select(.0013,.00075,glove),ink);
        let tilt=.34*reload+cut*(view.gun[0].w-.5)*3.;
        let roll=mat3x3f(vec3f(cos(tilt),0.,-sin(tilt)),vec3f(0.,1.,0.),vec3f(sin(tilt),0.,cos(tilt)));
        let held=axes*roll*lift;
        var pos=view.gun[3].xyz+held*(p+vec3f(0.,.01-.023*kick,.095));
        var normal=held*bone*unpack4x8snorm(face).xyz;
        if left {
            let hand=mat3x3f(view.offhand[0].xyz,view.offhand[1].xyz,view.offhand[2].xyz);
            pos=view.offhand[3].xyz+hand*p;
            normal=hand*bone*unpack4x8snorm(face).xyz;
        }
        let rgb=unpack4x8unorm(paint).xyz;
        let model=select(select(200.,199.,glove),-9.,ink);
        return Paint(view.clip*vec4f(pos,1.),rgb,view.eye.xyz+toWorld(pos),vec2f(model,0.),toWorld(normal),vec2f(0.),point*.01);
    }
    var base=at;
    var vertex=point;
    var faceNormal=unpack4x8snorm(face).xyz;
    var scale=size.xyz;
    var rgb=unpack4x8unorm(paint).xyz;
    let joint=paint>>24u;
    if ink && size.w<201. {
        vertex+=edge*clamp(length(at.xyz-eye())*.00185,.004,.095)/max(scale,vec3f(.01));
    }
    if size.w>=201. {
        let slot=u32(size.w-201.);
        base=view.bots[slot].at;
        let state=view.bots[slot].state;
        scale=vec3f(state.x);
        let j=(paint>>24u)*3u;
        let u=view.bots[slot].joints[j];
        let v=view.bots[slot].joints[j+1u];
        let w=view.bots[slot].joints[j+2u];
        let width=clamp(distance(base.xyz,eye())*.0028,.005,.095);
        let rest=vec4f(point+select(vec3f(0.),edge*width/state.x,ink),1.);
        vertex=vec3f(dot(u,rest),dot(v,rest),dot(w,rest));
        faceNormal=vec3f(dot(u.xyz,faceNormal),dot(v.xyz,faceNormal),dot(w.xyz,faceNormal));
        rgb=mix(rgb,vec3f(1.,.25,.06),state.z*.68);
        rgb=mix(rgb,vec3f(1.),state.y);
    }
    if size.w==31. {
        let delta=size.xyz-at.xyz;
        let f=normalize(delta+vec3f(0.,0.,.0001));
        let ax=normalize(cross(f,select(vec3f(0.,0.,1.),vec3f(1.,0.,0.),abs(f.z)>.98)));
        let world=at.xyz+delta*(point.y+.5)+(ax*point.x+cross(f,ax)*point.z)*params.z;
        let tint=unpack4x8unorm(u32(params.x)).bgr;
        return Paint(project(world-view.eye.xyz,1.),tint,world,vec2f(31.,0.),ax,vec2f(0.),point);
    }
    if ((size.w==71. || size.w==77.) && joint==1u) || (size.w==37. && joint==3u) {
        let hub=vec2f(0.,select(select(4.12,9.41,size.w==77.),13.,size.w==37.));
        let a=tm*select(select(.54,-.24,size.w==77.),.74,size.w==37.);
        let rot=mat2x2f(cos(a),sin(a),-sin(a),cos(a));
        vertex=vec3f(rot*(vertex.xz-hub)+hub,vertex.y).xzy;
        faceNormal=vec3f(rot*faceNormal.xz,faceNormal.y).xzy;
    }
    if size.w==55. {
        let t=fract(rgb.r+tm*(.92+.41*fract(rgb.r*51.)));
        let arc=fract(rgb.r*23.);
        vertex.z+=4.*t*(1.-t)*(.38+arc*1.27);
        vertex.y-=t*(.32+arc*1.86);
        vertex.x+=t*1.4*(fract(rgb.r*83.)-.5);
        rgb=vec3f(.86,.992,1.);
    }
    if (size.w>=42. && size.w<=47.) || (size.w>=90. && size.w<=95.) {
        let wind=sin(dot(at.xy,vec2f(.72,.43))+tm*1.84+point.z*.62);
        vertex.x+=max(0.,point.z)*wind*select(.047,.008,size.w>=90. || size.w==45.);
    }
    var local=point;
    var grade=params.xy;
    var border=edge;
    // The grapple survey uses these same pivots and the 60 Hz simulation
    // angle, including during pause. Do not apply the angle as a slope.
    if size.w==27. || size.w==74. {
        grade=vec2f(0.);
        if size.w==74. || joint==3u {
            let hub=vec2f(0.,select(21.72,-8.52,size.w==74.));
            vertex=vec3f(vertex.x,rotate(vertex.yz-hub,params.x)+hub);
            faceNormal=vec3f(faceNormal.x,rotate(faceNormal.yz,params.x));
        }
    }else if size.w==161. {
        // Two suspension leads with different sag, as in grips::Mesh::drape.
        grade=vec2f(0.);
        let f=vertex.x;
        let sag=params.y*select(1.,1.17,joint==1u);
        vertex.x=f-.5;
        vertex.z+=vertex.x*params.x-4.*f*(1.-f)*sag;
        faceNormal.x-=faceNormal.z*(params.x+8.*sag*vertex.x);
    }
    if size.w==89.{
        grade=vec2f(0.);
        // The CPU supplies the actual tangent and roll of this bird.
        // Short volleys on the climb, long glides on the descent.
        let beat=tm*21.6+params.z;
        let lift=smoothstep(-.22,.29,params.y);
        let effort=smoothstep(.28,1.04,sin(tm*2.13+params.z)+.72*lift);
        let side=sign(vertex.x);
        if joint==1u || joint==2u {
            if joint==2u {
                // The outer feathers trail the wrist on the recovery
                // stroke. Leave the common edge fixed at the fold.
                let flex=smoothstep(.395,.52,abs(vertex.x));
                let lag=-side*flex*(.19+effort*(.14+.42*cos(beat)));
                let wrist=vec3f(.39*side,.063,.057);
                let sweep=-side*flex*effort*(.107+.105*cos(beat));
                let q=vertex-wrist;
                vertex=vec3f(rotate(q.xz,lag),q.y).xzy;
                vertex=vec3f(rotate(vertex.xy,sweep),vertex.z)+wrist;
                faceNormal=vec3f(rotate(faceNormal.xz,lag),faceNormal.y).xzy;
                faceNormal=vec3f(rotate(faceNormal.xy,sweep),faceNormal.z);
            }
            let swing=side*(.121+.037*sin(beat*.29)+effort*(.083+.753*sin(beat)));
            let root=vec2f(.05*side,.023);
            vertex=vec3f(rotate(vertex.xz-root,swing)+root,vertex.y).xzy;
            faceNormal=vec3f(rotate(faceNormal.xz,swing),faceNormal.y).xzy;
        }else if joint==3u {
            let flare=side*(.175*abs(params.x)-.073*lift);
            let droop=.198*params.y+.052*sin(beat*.41);
            let tail=vec3f(0.,-.174,.006);
            vertex=vec3f(rotate(vertex.xy-tail.xy,flare),vertex.z-tail.z);
            vertex=vec3f(vertex.x,rotate(vertex.yz,droop))+tail;
            faceNormal=vec3f(rotate(faceNormal.xy,flare),faceNormal.z);
            faceNormal=vec3f(faceNormal.x,rotate(faceNormal.yz,droop));
        }
        vertex=vec3f(rotate(vertex.xz,params.x),vertex.y).xzy;
        faceNormal=vec3f(rotate(faceNormal.xz,params.x),faceNormal.y).xzy;
        vertex=vec3f(vertex.x,rotate(vertex.yz,params.y));
        faceNormal=vec3f(faceNormal.x,rotate(faceNormal.yz,params.y));
    }
    if size.w==59.{
        let gust=at.y*.138+at.x*.076+tm*1.3;
        if joint==1u {
            let area=u32(params.z);
            let dye=array<vec3f,4>(vec3f(.969,.223,.133),vec3f(.054,.699,.755),vec3f(1.,.415,.087),vec3f(.671,.217,.721))[area];
            let stripe=array<vec3f,4>(vec3f(1.,.944,.748),vec3f(1.,.756,.17),vec3f(.181,.337,.472),vec3f(1.,.828,.247))[area];
            rgb=select(select(dye,dye*.624,rgb.r<.79),stripe,rgb.g>.85);
            let flap=tm*4.3-vertex.x*3.18+sin(gust)*.57;
            let flex=max(0.,vertex.x-.066);
            vertex.y+=flex*.117*sin(flap);
            vertex.z+=flex*.047*cos(flap+.92);
            faceNormal=normalize(faceNormal+vec3f(.312*flex*cos(flap)*faceNormal.y,0.,0.));
        }else if joint==2u {
            let spin=tm*2.94-.734*cos(gust)+at.y;
            vertex=vec3f(rotate(vertex.xy,spin),vertex.z);
            faceNormal=vec3f(rotate(faceNormal.xy,spin),faceNormal.z);
        }
    }
    if size.w==75. && joint==1u{
        let pull=max(0.,point.x-1.36);
        vertex.y+=pull*.164*sin(tm*3.9-point.x+at.y);
        vertex.z+=pull*.093*sin(tm*5.1-point.x*1.7+at.y);
    }
    if size.w==22.{vertex.x+=.035*point.z*sin(tm*2.+at.y+point.z);}
    if size.w==157.{
        let roll=sin(tm*2.27+at.x*1.36+at.y*.7);
        if joint!=1u {vertex.z+=min(max(.012,point.z)*.37,.005)*roll;}
        vertex.x+=.021*roll;
        vertex.y+=.016*sin(tm*1.82+at.y);
    }
    if size.w==158.{
        let bend=max(point.z,0.);
        let phase=at.y*.93+at.x*.37+tm*2.04;
        let gust=sin(phase)+.27*sin(phase*2.31+bend);
        vertex.x+=bend*bend*(.044*gust+.013*sin(phase+point.x*6.));
        vertex.y+=bend*bend*.025*sin(phase*.79);
    }
    if size.w>=157. && size.w<=159.{border.x=f32(joint);}
    if size.w==19. {
        let side=abs(point.x)>abs(point.y);
        let across=select(-point.x*scale.x*sign(point.y),point.y*scale.y*sign(point.x),side);
        local=vec3f(across,point.z*scale.z,point.z);
        let inward=select(point.y,point.x,side);
        let mural=((params.y<0.)==side) && inward*params.x>0.;
        border=vec3f(select(0.,abs(params.x),mural),abs(params.y),0.);
        grade=vec2f(0.);
    }
    let c=cos(base.w); let s=sin(base.w);
    let turn=mat2x2f(c,-s,s,c);
    let pool=size.w==30. && params.z>=3.;
    let p=select(vertex,vec3f(point.x,point.z-.5,0.),pool)*scale;
    let xy=turn*p.xy;
    let world=base.xyz+vec3f(xy,p.z+dot(grade,xy));
    let n=select(faceNormal,vec3f(0.,0.,1.),pool)/max(abs(scale),vec3f(.001));
    let normal=normalize(vec3f(turn*n.xy-grade*n.z,n.z));
    if size.w>=157. && size.w<=159. && !ink{
        return Paint(project(world-view.eye.xyz,1.),rgb,world,vec2f(size.w,params.z),normal,border.xy,point);
    }
    let leaf=size.w>=90. && size.w<=93. && joint==5u;
    let uv=select(border.xy,vec2f(bitcast<f32>(paint),bitcast<f32>(hull)),size.w<0.);
    let model=select(select(size.w,190.,leaf),-9.,ink);
    // Open sheet vertices store barycentric edge distances in the hull slot.
    if (face>>24u)!=0u && size.w!=19. {local=edge;}
    let style=select(params.z,-100.,(face>>24u)!=0u && size.w!=19.);
    return Paint(project(world-view.eye.xyz,1.),rgb,world,vec2f(model,style),normal,uv,local);
}

// A radial print on the outside of the view leaves the sights clear.
// Use head angles instead of per-eye screen coordinates.
fn damageInk(rgb:vec3f,ray:vec3f)->vec4f{
    // A brief wash at the outer angles replaces the desktop zoom. Damage
    // always takes priority, and the headset projection stays unchanged.
    let boost=max(view.drive.y,view.drive.w);
    if boost>0. && view.combat.y<=0. {
        let outer=1.-smoothstep(.49,.77,dot(ray,toWorld(view.head[2].xyz)));
        let tint=mix(vec3f(.01,.52,.96),vec3f(1.,.51,.025),view.drive.y);
        return vec4f(mix(rgb,tint,.16*outer*boost),1.);
    }
    if view.combat.y<=0. && view.combat.w>=0. {return vec4f(rgb,1.);}
    let side=dot(ray,toWorld(view.head[0].xyz));
    let up=dot(ray,toWorld(view.head[1].xyz));
    let sector=atan2(up,side+.0001)*41.;
    let cut=(1.-abs(fract(sector)*2.-1.))*hash(vec2f(floor(sector),73.));
    let r=length(vec2f(side,up))+.115*cut;
    let rim=smoothstep(.43,.84,r);
    let down=select(0.,1.,view.combat.w<0.);
    let base=mix(rgb,vec3f(.007,.01,.023),down*(.32+.39*rim));
    let amount=max(view.combat.y*(.065+.49*rim),down*.33*rim);
    return vec4f(mix(base,vec3f(.65,.008,.017),amount),1.);
}

@fragment fn fs(p:Paint)->@location(0) vec4f {
    let model=p.surface.x;
    let tm=view.options.x;
    if model== -6. {
        let v=textureSampleLevel(panel,linear_sampler,clamp(p.uv,vec2f(.001),vec2f(.999)),0.).rgb;
        return vec4f(v*v,1.);
    }
    if model== -5. {
        let sky=skyPaint(normalize(p.world));
        return damageInk(sky*sky,normalize(p.world));
    }
    if p.surface.x==230. {
        let q=vec2f(p.uv.x-.046*(p.uv.y-.5),p.uv.y);
        let edge=max(abs(q.x-.5)*2.,abs(q.y-.5)*2.);
        if edge>.969 {discard;}
        let ink=vec3f(.009,.012,.026);
        let hp=view.combat.x;
        var live=select(vec3f(.93,.05,.019),vec3f(.022,.82,.49),hp>.3);
        if p.surface.y!=0. {live=select(vec3f(1.,.025,.01),vec3f(.04,.84,1.),p.surface.y>0.);}
        var bar=ink;
        let cross=abs((q-vec2f(.12,.5))*vec2f(4.31,1.));
        if min(cross.x,cross.y)<.091 && max(cross.x,cross.y)<.275 {bar=live;}
        let u=(q.x-.21)/.74;
        if u>=0. && u<1. && abs(q.y-.5)<.26 && fract(u*10.)>.125 {
            bar=select(vec3f(.058,.061,.11),live,u<=hp || p.surface.y!=0.);
            bar=mix(bar,vec3f(1.),.78*view.combat.z+select(0.,.18,q.y>.64));
        }
        if q.y>.85 && q.x<.905 {bar=vec3f(1.,.53,.04);}
        if q.y<.2 && u>=0. && u<view.gun[2].w {bar=vec3f(.015,.84,.98);}
        return vec4f(bar,1.);
    }

    let ray=eye()-p.world;
    let d=length(ray);
    let gaze=normalize(ray);
    let n=normalize(p.normal);
    var rgb=p.color;
    let water=model==30. && p.surface.y<=3.;
    if model== -9. {
        rgb=vec3f(.064,.058,.128);
    }else if water{
        if p.surface.y==3. {
            rgb=poolSurface(p.world,d,tm);
        }else if p.surface.y==1.{
            rgb=fallingWater(p.world,p.local,tm);
        }else{
            let flow=vec2f(p.world.x*2.8,p.world.z*.33+tm*4.7);
            let height=filtered(flow)+.28*filtered(flow*2.1)+.081*filtered(flow*5.)-p.local.z;
            if height<0. {discard;}
            rgb=mix(vec3f(.53,.913,.974),vec3f(.98,1.,.976),1.-plate(height,.25,.022));
        }
    }else if model<225. && model!=55. && model!=31. {
        let sun=normalize(vec3f(-.78,-.54,1.));
        let l=dot(n,sun);
        let band=.7*plate(l,.16,.063)+.3*plate(l,.75,.075);

        let foliage=(model>=42. && model<=47.) || (model>=90. && model<=95.) || model==190.;
        if model== -1. {
            rgb=ground(p,d);
        }else if model>=157. && model<=159.{
            rgb=waterlinePaint(p,rgb,n,l,d);
        }else if foliage {
            if model==190.{
                let card=textureSampleGrad(leaves,linear_sampler,p.uv,dpdx(p.uv),dpdy(p.uv));
                if card.a<.49 {discard;}
                rgb*=.78+.42*card.r;
            }
            let tint=filtered(p.world.xy*.84+p.world.z*.34);
            rgb*=mix(vec3f(.71,.86,.91),vec3f(1.21,1.12,.86),tint);
        }else{
            let rig=model>=199.;
            let pos=select(p.world,p.local*3.,rig);
            let uv=select(rockPlane(pos,n),vec2f(pos.x+.476*pos.y,pos.z-.654*pos.y),rig);
            let grad=mat2x2f(dpdx(uv),dpdy(uv));
            let mark=maskAt(pigments,uv,vec2f(.18,.21),grad);
            let chips=maskAt(glaze,uv,vec2f(.41,.38),grad);
            let close=1.-smoothstep(12.,65.,d);
            let wear=mark.b*.51+mark.g*.48+chips.g*.46;
            rgb*=1.+wear*close+.1*mark.r;
            if model==19. && p.color.g>.32 && p.color.b>.45 && abs(n.z)<.7 {
                rgb=siding(p,vec2f(pos.x+pos.y,pos.z),band,d);
            }
            if model==18. || model==24. || (model>=48. && model<=51.){
                rgb=sandstone(p.color,p.world,uv,n,grad,d);
            }
            let rim=1.-abs(dot(n,gaze));
            rgb+=vec3f(1.,.83,.54)*plate(rim,.84,.08)*max(l,0.)*.29;
            if rig {
                let highlight=dot(n,normalize(gaze+sun));
                rgb+=vec3f(1.,.91,.71)*plate(highlight,.94,.031)*.23;
            }
        }
        let key=select(band,.23+.61*abs(l),foliage);
        let light=mix(vec3f(.45,.417,.604),vec3f(1.18,1.12,1.03),key);
        let emission=rgb.g>.84 && rgb.b>.9 && rgb.r<.65;
        if !emission {
            let lit=lightAt(p.world,select(n,vec3f(0.,0.,1.),foliage));
            let exposure=.18+.82*smoothstep(.055,.964,lit);
            let fill=mix(vec3f(.817,.796,.947),vec3f(.34,.46,.652),select(key,.89,foliage));
            let shade=mix(fill,vec3f(1.),exposure);
            let weight=select(1.,.36,model>=199.);
            rgb=rgb*light*mix(vec3f(1.),shade,weight)+vec3f(.019,.021,.033)*(1.-key*exposure);
            if view.options.z>1.5 && d<100. && !foliage {
                let projection=(p.world.xy+p.world.z*TOWARDS_SHADOW)*.013+vec2f(-.012,.004)*tm;
                let cloud=plate(inkWash(projection),.643,.073);
                rgb*=mix(vec3f(1.034,1.006,.979),vec3f(.74,.83,.972),cloud*(.31+.69*exposure));
                rgb+=bounceLight(p.world,n,rgb)*(1.-smoothstep(70.,100.,d));
            }
        }
        if model>=201. && model<225. {
            let botState=view.bots[u32(model-201.)].state;
            let edge=1.-plate(abs(dot(n,gaze)),.237,.055);
            rgb+=vec3f(.26,.213,.161)*edge*plate(l,.19,.03);
            if p.color.r>.91 && p.color.g<.48 {
                rgb=select(vec3f(1.,.387,.088),vec3f(1.,.876,.533),botState.z>.5);
            }
            rgb+=edge*botState.z*vec3f(.66,.09,.025);
            rgb=mix(rgb,vec3f(1.),botState.y);
        }
        if model==199. && p.surface.y==2. {
            let status=view.offhand[0].w;
            rgb=select(vec3f(.17,.97,1.),vec3f(1.,.76,.12),status>1.5)*select(.48,1.,status>.5);
        }
        if model==200. {
            let flash=view.gun[0].w;
            let tips=array<f32,8>(.25,.44,.44,.55,.17,.32,.01,.41);
            let tip=tips[u32(view.gun[3].w)];
            rgb+=elementTint(view.gun[3].w)*flash*flash*.53*smoothstep(tip-.23,tip,p.local.y);
        }
        if (model==199. || model==200.) && view.drive.x>0. {
            // Desktop rig ink in metre-scale local coordinates. Use the
            // shared head direction to keep the bright rim stable in stereo.
            let gleam=fract(dot(p.local,vec3f(.4,.8,.6))-tm*.95);
            let line=1.-smoothstep(.007,.026,abs(gleam-.5));
            let toward=normalize(view.eye.xyz+toWorld(view.head[3].xyz)-p.world);
            let edge=1.-smoothstep(.16,.34,abs(dot(toward,n)));
            let energy=vec3f(.035,.76,.99)*edge*(.46+.42*view.drive.w);
            rgb+=view.drive.x*(energy+vec3f(1.,.71,.28)*line*(.32+.18*band));
        }
        if p.surface.y== -100. && view.head[3].w>.5 {
            let edges=p.local/clamp(fwidth(p.local),vec3f(.0001),vec3f(.154));
            let stroke=1.-smoothstep(.22,1.18,min(edges.x,min(edges.y,edges.z)));
            let weight=select(.79,.48,model==42.)*(1.-smoothstep(9.,42.,d));
            rgb=mix(rgb,vec3f(.043,.057,.081),stroke*weight);
        }
    }
    if view.titan.w!=0. || view.field.w>0. {
        let deck=model==135. || model==136. || model==137. || (model>=102. && model<=121.) ||
            (model>=145. && model<=151.) || model==24. || model==28. || model==29. ||
            model==87. || model==35. || model==56. || (model>=19. && model<=21.) || (model>=48. && model<=50.);
        let floor=model== -1. || (water && p.surface.y==3.) || (deck && n.z>.7);
        if floor && view.titan.w!=0. {rgb=titanFloor(p.world,rgb);}
        if view.field.w>0. {
            let o=Painted(p.world,p.local,vec3f(0.));
            if floor {rgb=groundField(o,rgb);}
            else if model>=14. && !water && model!=31. {rgb=fieldLight(o,rgb);}
        }
    }
    let lum=dot(rgb,vec3f(.299,.587,.114));
    rgb=mix(vec3f(lum),rgb,1.062)+mix(vec3f(-.012,-.009,.004),vec3f(.017,.012,.004),smoothstep(.15,.74,lum));
    let haze=1.-exp(-.0028*max(0.,d-6.));
    rgb=mix(rgb,vec3f(.9,.855,.84),haze);
    return damageInk(rgb*rgb,-gaze);
}
