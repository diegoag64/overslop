struct Bot { at:vec4f, state:vec4f, mark:vec4f, joints:array<vec4f,96> }
struct View { clip: mat4x4f, eye: vec4f, gun: mat4x4f, combat:vec4f, bots:array<Bot,9>, options:vec4f, head:mat4x4f }
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var visibility:texture_2d<f32>;
@group(0) @binding(2) var shade_map:texture_2d<f32>;
@group(0) @binding(3) var pigments:texture_2d<f32>;
@group(0) @binding(4) var glaze:texture_2d<f32>;
@group(0) @binding(5) var leaves:texture_2d<f32>;
@group(0) @binding(6) var prints:texture_2d<f32>;
@group(0) @binding(7) var lamplight:texture_2d<f32>;
@group(0) @binding(8) var panel:texture_2d<f32>;
@group(0) @binding(9) var linear_sampler:sampler;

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
    if size.w < -1.5 {
        // Arsenal models are authored in centimetres around the barrel.
        let axes=mat3x3f(view.gun[0].xyz,view.gun[1].xyz,view.gun[2].xyz);
        if size.w == -4. {
            // A segmented health strip beside the grip, clear of both sights.
            let pos=view.gun[3].xyz+axes*vec3f(point.x*12.-.089,point.y*.0003-.048,point.z*1.65);
            let clip=view.clip*vec4f(pos,1.);
            return Paint(clip,view.combat.xyz,vec3f(0.),vec2f(210.,view.combat.w),pos,vec2f(point.x*125.+.5),point);
        }
        let pulse=size.w < -2.5;
        let muzzle=select(vec3f(0.,.17,.007),vec3f(0.,.44,.004),view.gun[3].w>.5);
        let offset=select(point*.01+select(vec3f(0.),edge*.0013,ink),point+muzzle,pulse)+vec3f(0.,.01,.095);
        let pos=view.gun[3].xyz+axes*offset;
        let normal=axes*unpack4x8snorm(face).xyz;
        let rgb=unpack4x8unorm(paint).xyz;
        let model=select(select(200.,220.,pulse),-9.,ink);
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
    if size.w>=220. {
        let slot=u32(size.w-220.);
        let source=view.bots[slot].at.xyz+vec3f(0.,0.,view.bots[slot].state.x*.6);
        let aim=view.bots[slot].mark;
        let delta=aim.xyz-source;
        let forward=normalize(delta+vec3f(.0001,0.,0.));
        let side=normalize(cross(forward,select(vec3f(0.,0.,1.),vec3f(1.,0.,0.),abs(forward.z)>.95)));
        let t=max(0.,aim.w-.19*(1.-point.y/24.));
        base=vec4f(source+delta*t,0.);
        vertex=(side*point.x+cross(forward,side)*point.z)*11.;
        rgb=vec3f(1.5,.67,.12);
    } else if size.w>=201. {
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
    let leaf=size.w>=90. && size.w<=93. && joint==5u;
    let uv=select(border.xy,vec2f(bitcast<f32>(paint),bitcast<f32>(hull)),size.w<0.);
    let model=select(select(size.w,190.,leaf),-9.,ink);
    // Open sheet vertices store barycentric edge distances in the hull slot.
    if (face>>24u)!=0u && size.w!=19. {local=edge;}
    let style=select(params.z,-100.,(face>>24u)!=0u && size.w!=19.);
    return Paint(project(world-view.eye.xyz,1.),rgb,world,vec2f(model,style),normal,uv,local);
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
        return vec4f(sky*sky,1.);
    }
    if p.surface.x==210. {
        let hp=p.color.x;
        let live=select(vec3f(.93,.16,.045),vec3f(.03,.9,.49),hp>.3);
        var bar=select(vec3f(.028,.037,.061),live,p.uv.x<=hp);
        bar=mix(bar,vec3f(1.),p.color.z);
        if p.surface.y!=0. {bar=select(vec3f(1.,.025,.01),vec3f(.04,.84,1.),p.surface.y>0.);}
        return vec4f(select(bar,vec3f(.01),fract(p.uv.x*10.)<.09),1.);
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
    }else if model<220. && model!=55. && model!=31. {
        let sun=normalize(vec3f(-.78,-.54,1.));
        let l=dot(n,sun);
        let band=.7*plate(l,.16,.063)+.3*plate(l,.75,.075);

        let foliage=(model>=42. && model<=47.) || (model>=90. && model<=95.) || model==190.;
        if model== -1. {
            rgb=ground(p,d);
            // Soft contacts below moving enemies, absent from the baked survey.
            if d<50. && view.options.z>.5 {
                for(var i=0u;i<9u;i++){
                    let delta=p.world-view.bots[i].at.xyz;
                    let r=dot(delta.xy,delta.xy);
                    let ao=(1.-smoothstep(.04,1.42,r))*(1.-smoothstep(.3,2.,abs(delta.z)));
                    rgb*=1.-select(0.,ao*.51,view.bots[i].state.x>0.);
                }
            }
        }else if foliage {
            if model==190.{
                let card=textureSampleGrad(leaves,linear_sampler,p.uv,dpdx(p.uv),dpdy(p.uv));
                if card.a<.49 {discard;}
                rgb*=.78+.42*card.r;
            }
            let tint=filtered(p.world.xy*.84+p.world.z*.34);
            rgb*=mix(vec3f(.71,.86,.91),vec3f(1.21,1.12,.86),tint);
        }else{
            let rig=model>=200.;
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
            let weight=select(1.,.36,model>=200.);
            rgb=rgb*light*mix(vec3f(1.),shade,weight)+vec3f(.019,.021,.033)*(1.-key*exposure);
            if view.options.z>1.5 && d<100. && !foliage {
                let projection=(p.world.xy+p.world.z*TOWARDS_SHADOW)*.013+vec2f(-.012,.004)*tm;
                let cloud=plate(inkWash(projection),.643,.073);
                rgb*=mix(vec3f(1.034,1.006,.979),vec3f(.74,.83,.972),cloud*(.31+.69*exposure));
                rgb+=bounceLight(p.world,n,rgb)*(1.-smoothstep(70.,100.,d));
            }
        }
        if p.surface.y== -100. && view.head[3].w>.5 {
            let edges=p.local/clamp(fwidth(p.local),vec3f(.0001),vec3f(.154));
            let stroke=1.-smoothstep(.22,1.18,min(edges.x,min(edges.y,edges.z)));
            let weight=select(.79,.48,model==42.)*(1.-smoothstep(9.,42.,d));
            rgb=mix(rgb,vec3f(.043,.057,.081),stroke*weight);
        }
    }
    let lum=dot(rgb,vec3f(.299,.587,.114));
    rgb=mix(vec3f(lum),rgb,1.062)+mix(vec3f(-.012,-.009,.004),vec3f(.017,.012,.004),smoothstep(.15,.74,lum));
    let haze=1.-exp(-.0028*max(0.,d-6.));
    rgb=mix(rgb,vec3f(.9,.855,.84),haze);
    let hurt=max(view.combat.y*.32,select(0.,.45,view.combat.w<0.));
    return vec4f(mix(rgb*rgb,vec3f(.69,.025,.014),hurt),1.);
}
