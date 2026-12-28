struct Bot { at:vec4f, state:vec4f, animation:vec4f, joints:array<vec4f,96> }
struct View { clip: mat4x4f, eye: vec4f, gun: mat4x4f, combat:vec4f, bots:array<Bot,24>, options:vec4f, head:mat4x4f, offhand:mat4x4f, rig:array<vec4f,105>, field:vec4f,titan:vec4f,sweep:vec4f,drive:vec4f,scene:vec4f,encounter:vec4f,spent:vec4f }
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
@group(0) @binding(12) var fossil:texture_2d<f32>;
@group(0) @binding(13) var wordmark:texture_2d<f32>;
@group(0) @binding(14) var azulejo:texture_2d<f32>;
@group(0) @binding(15) var harborHeight:texture_2d<f32>;
@group(0) @binding(16) var harborPrints:texture_2d<f32>;
@group(0) @binding(17) var linear_sampler:sampler;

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
    // Equipment and joint IDs must survive rasterization exactly.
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
    let edge=unpack4x8snorm(hull).xyz;
    if size.w== -5. {
        var clip=project(point,0.);
        clip.z=clip.w*.000001;
        return Paint(clip,vec3f(0.),point,vec2f(-5.,0.),point,vec2f(0.),point);
    }
    if size.w== -6. {
        let board=view.offhand;
        let pos=board[3].xyz+board[0].xyz*point.x*.82+board[1].xyz*point.z*.615;
        var clip=view.clip*vec4f(pos,1.);
        clip.z=clip.w*.99;
        return Paint(clip,vec3f(0.),point,vec2f(-6.,0.),point,point.xz*vec2f(.5,-.5)+.5,point);
    }
    if size.w == -11. {
        let part=paint>>24u;
        var axes=mat3x3f(view.offhand[0].xyz,view.offhand[1].xyz,view.offhand[2].xyz);
        var centre=view.offhand[3].xyz;
        var p=point+select(vec3f(0.),1.1*edge,ink);
        var n=unpack4x8snorm(face).xyz;
        if part!=0u {
            axes=mat3x3f(view.gun[0].xyz,view.gun[1].xyz,view.gun[2].xyz);
            centre=view.gun[3].xyz-axes[1]*view.offhand[0].w-axes[2]*.050;
            if part==3u {
                let t=view.offhand[1].w;
                if t>.42 {return Paint(vec4f(0.,0.,-1.,1.),vec3f(0.),point,vec2f(0.),point,vec2f(0.),point);}
                let a= -view.spent.w+4.*t;
                let world=view.spent.xyz+vec3f(rotate(p.xy,a)*.001,p.z*.001-.65*t-4.905*t*t);
                return Paint(project(world-view.eye.xyz,1.),unpack4x8unorm(paint).xyz,world,
                    vec2f(select(198.,-9.,ink),3.),vec3f(rotate(n.xy,a),n.z),vec2f(0.),point*.1);
            }
        }
        let pos=centre+axes*(p*.001);
        return Paint(view.clip*vec4f(pos,1.),unpack4x8unorm(paint).xyz,view.eye.xyz+toWorld(pos),
            vec2f(select(198.,-9.,ink),f32(part)),toWorld(axes*n),vec2f(0.),point*.1);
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
        let surface=vec2f(select(198.,-9.,ink),f32(part));
        return Paint(view.clip*vec4f(pos,1.),unpack4x8unorm(paint).xyz,view.eye.xyz+toWorld(pos),surface,toWorld(axes*n),vec2f(0.),point*.1);
    }
    {
        // Arsenal models are authored in centimetres around the barrel.
        let axes=mat3x3f(view.gun[0].xyz,view.gun[1].xyz,view.gun[2].xyz);
        if size.w == -4. {
            // A segmented health strip beside the grip, clear of both sights.
            let pos=view.gun[3].xyz+axes*vec3f(-.098,point.y*.00013-.051,point.z*3.25)
                    +cross(axes[1],axes[2])*point.x*14.;
            let clip=view.clip*vec4f(pos,1.);
            return Paint(clip,view.combat.xyz,vec3f(0.),vec2f(230.,view.combat.w),pos,point.xz*125.+.5,point);
        }
        // Axial recoil keeps the sight parallel to the sampled aim. Only
        // reloads and melee swings rotate the receiver away from that axis.
        let glove=size.w<= -7.;
        let left=size.w== -8.;
        let hood=!glove && (paint>>24u)==3u;
        if hood && view.offhand[3].w<=0. {
            return Paint(vec4f(0.,0.,-1.,1.),vec3f(0.),point,vec2f(0.),point,vec2f(0.),point);
        }
        let j=3u*select(paint>>24u,0u,hood);
        let a=view.rig[j];let b=view.rig[j+1u];let c=view.rig[j+2u];
        let bone=transpose(mat3x3f(a.xyz,b.xyz,c.xyz));
        let kick=select(view.gun[0].w*smoothstep(-.05,.29,1.-view.gun[0].w),0.,left);
        let id=u32(view.gun[3].w);
        // On these rigs joint one is the detachable magazine. The other
        // weapons keep their pump or coil when the energy cell drops.
        if !glove && view.offhand[0].w<0. && j==3u && (id==0u || id==1u || id==4u) {
            return Paint(vec4f(0.,0.,-1.,1.),vec3f(0.),point,vec2f(0.),point,vec2f(0.),point);
        }
        let reload=sin(view.gun[1].w*3.141593);
        let cut=select(0.,sin(view.gun[0].w*3.141593),id==6u);
        let angle=.23*reload-.94*cut;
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
        return Paint(view.clip*vec4f(pos,1.),rgb,view.eye.xyz+toWorld(pos),vec2f(model,1.+f32(paint>>24u)),toWorld(normal),vec2f(0.),point);
    }
}

// A radial print on the outside of the view leaves the sights clear.
// Use head angles instead of per-eye screen coordinates.
fn damageInk(color:vec3f,ray:vec3f)->vec4f{
    // Shade world motion only. Both eyes share the same head-forward cone,
    // even with asymmetric frusta. Keep the sights and damage cues clear.
    let mask=view.offhand[2].w;
    var rgb=color;
    if mask>0. {
        let facing=dot(ray,toWorld(view.head[2].xyz));
        let rim=1.-smoothstep(.53+.19*mask,.79+.14*mask,facing);
        rgb=mix(color,vec3f(.002,.003,.008),rim*mask);
    }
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

    // Bore out the solid decorative glass, including the outline pass.
    // Keep the original bezel, mounting shoe and exterior profile.
    let axis=view.offhand[3].w;
    let weapon=view.gun[3].w;
    if axis>0. && (weapon==1. || weapon==3.) && (model==200. || model== -9.) &&
       p.surface.y==1. && length(p.local.xz-vec2f(0.,axis))<select(1.79,2.38,weapon==3.) {discard;}
    if model== -9. {return displayInk(p.world,vec3f(.049,.058,.092));}
    // The launcher uses its own part IDs. Gloves have no weapon-coil ink.
    let launcher=model==198.;
    let id=select(4.,p.surface.y,model==200.);
    var o:Scenery;
    o.clip=p.clip;o.color=p.color;o.world=p.world;o.local=p.local;
    o.normal=p.normal;o.info=vec3f(id,model,0.);
    var rgb=rigColor(o,brushAt(o)).rgb;
    if launcher && p.surface.y==2. {
        let status=view.offhand[0].w;
        rgb=select(vec3f(.17,.97,1.),vec3f(1.,.76,.12),status>1.5)*select(.48,1.,status>.5);
        if status<0. {rgb=vec3f(.14,1.,.82);}
    }
    if view.field.w>0. {rgb=fieldLight(Painted(p.world,p.local*.01,vec3f(0.)),rgb);}
    return displayInk(p.world,rgb);
}
