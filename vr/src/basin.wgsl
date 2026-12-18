struct View { clip: mat4x4f, eye: vec4f, gun: mat4x4f }
@group(0) @binding(0) var<uniform> view: View;
struct Paint {
    @builtin(position) clip: vec4f,
    @location(0) color: vec3f,
    @location(1) world: vec3f,
    @location(2) surface: vec3f,
}
@vertex fn vs(@location(0) point: vec3f, @location(1) face: u32, @location(2) paint: u32,
              @location(3) at: vec4f, @location(4) size: vec4f, @location(5) params: vec3f,
              @location(6) hull: u32) -> Paint {
    if size.w < -1.5 {
        // Arsenal models are authored in centimetres around the barrel.
        let axes=mat3x3f(view.gun[0].xyz,view.gun[1].xyz,view.gun[2].xyz);
        let pulse=size.w < -2.5;
        let muzzle=select(vec3f(0.,.17,.007),vec3f(0.,.44,.004),view.gun[3].w>.5);
        let offset=select(point*.01,point+muzzle,pulse)+vec3f(0.,.01,.095);
        let pos=view.gun[3].xyz+axes*offset;
        let normal=axes*unpack4x8snorm(face).xyz;
        let light=.59+.56*max(dot(normal,vec3f(-.48,.8,.36)),0.);
        let rgb=unpack4x8unorm(paint).xyz;
        return Paint(view.clip*vec4f(pos,1.),select(rgb*rgb*light,rgb,pulse),pos,vec3f(200.,0.,0.));
    }
    let grade=params.xy;
    let c=cos(at.w); let s=sin(at.w);
    let turn=mat2x2f(c,-s,s,c);
    let pool=size.w==30. && params.z>=3.;
    let p=select(point,vec3f(point.x,point.z-.5,0.),pool)*size.xyz;
    let xy=turn*p.xy;
    let world=at.xyz+vec3f(xy,p.z+dot(grade,xy));
    let n=select(unpack4x8snorm(face).xyz,vec3f(0.,0.,1.),pool)/max(abs(size.xyz),vec3f(.001));
    let normal=normalize(vec3f(turn*n.xy-grade*n.z,n.z));
    let sun=max(dot(normal,vec3f(-.48,-.36,.8)),0.);
    let light=vec3f(.41,.49,.64)+vec3f(.77,.65,.49)*sun;
    let rgb=unpack4x8unorm(paint).xyz;
    let local=world-view.eye.xyz;
    // Z-up, +Y forward in the basin. OpenXR uses Y-up, -Z forward.
    let cy=cos(view.eye.w); let sy=sin(view.eye.w);
    let horizontal=mat2x2f(cy,sy,-sy,cy)*local.xy;
    let clip=view.clip*vec4f(horizontal.x,local.z,-horizontal.y,1.);
    let trail=select(0.,bitcast<f32>(hull),size.w<0.);
    return Paint(clip,rgb*rgb*light,local,vec3f(size.w,params.z,trail));
}
fn noise(p:vec2f)->f32{
    let i=floor(p);
    let f=smoothstep(vec2f(0.),vec2f(1.),fract(p));
    let k=dot(i,vec2f(1.,57.));
    let h=fract(sin(k+vec4f(0.,1.,57.,58.))*4375.13);
    return mix(mix(h.x,h.y,f.x),mix(h.z,h.w,f.x),f.y);
}
@fragment fn fs(p: Paint) -> @location(0) vec4f {
    let d=length(p.world);
    let haze=1.-exp(-.0028*d);
    var color=p.color;
    if p.surface.x<0. {
        let wash=noise(p.world.xy*1.4);
        let flecks=noise(p.world.xy*13.);
        let grass=smoothstep(-.18,.19,p.surface.z+wash*.8+flecks*.25-.62);
        let turf=mix(vec3f(.064,.21,.076),vec3f(.43,.58,.073),wash);
        color=mix(color,turf,grass)*(.81+.18*wash+.15*flecks);
    } else if abs(p.surface.x-30.)<.1 && p.surface.y<=3. {
        let falls=p.surface.y<2.;
        let uv=select(p.world.xy*vec2f(1.,6.),p.world.xz*vec2f(5.,.34),falls);
        let streak=noise(uv)*.7+noise(uv*3.)*.3;
        color=mix(vec3f(.014,.32,.53),vec3f(.21,.86,.91),streak);
        color=mix(color,vec3f(.9,1.,1.),smoothstep(.68,.8,streak));
    }
    return vec4f(mix(color,vec3f(.56,.79,.91),haze),1.);
}
