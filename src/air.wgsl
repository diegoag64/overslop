// One camera-facing piece of a plume. Every offset is evaluated from run
// time so Build stops the wind too. No emission history to replay or save.
struct Plume {
    @builtin(position) clip:vec4f,
    @location(0) uv:vec2f,
    @location(1) @interpolate(flat) state:vec4f,
    @location(2) @interpolate(flat) pigment:vec3f,
}
@vertex fn plume(@location(0) corner:vec2f, @builtin(instance_index) i:u32)->Plume{
    let p=atlas[exact_record(i).word0];
    let t=game.clock.x;
    let uv=corner*2.-1.;
    let puff=drift(p.at,p.size,p.params,t,game.eye.z,uv);
    let view=camera(puff.pos);
    var color=puff.pigment;
    if p.size.w==1. {color=fog(color,puff.pos,length(puff.pos-eye()));}
    var state=puff.state;
    state.y*=smoothstep(.5,2.8,view.y);
    return Plume(clip(view+vec3f(puff.offset.x,0.,puff.offset.y)),uv,state,color);
}
@fragment fn vapor(o:Plume)->@location(0) vec4f {
    return vaporPaint(o.uv,o.state,o.pigment);
}
