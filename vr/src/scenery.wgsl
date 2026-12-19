// VR packs style last. Reconstruct the desktop Item before evaluating the
// shared motion programs. Scenery keeps model, joint and water style flat.
struct Item {at:vec4f,size:vec4f,params:vec4f}
fn pixelScale()->f32 {return view.scene.x;}
fn sceneTime()->f32 {return view.options.x;}
fn arrivalAge()->f32 {return view.scene.w;}
fn momentum()->vec4f {return view.drive;}
fn creature(model:f32)->bool {return (model>=0. && model<14.) || model==60.;}
fn vegetation(model:f32)->bool {
    return model==23. || model==38. || (model>=42. && model<=47.) || (model>=90. && model<=97.);
}

@vertex fn sv(@location(0) point:vec3f, @location(1) face:u32, @location(2) paint:u32,
              @location(3) at:vec4f, @location(4) packedSize:vec4f, @location(5) params:vec3f,
              @location(6) hull:u32)->Scenery {
    let ink=packedSize.w>500.;
    let model=select(packedSize.w,packedSize.w-512.,ink);
    let scale=packedSize.xyz;
    let t=Item(at,vec4f(scale,model),vec4f(params.z,params.xy,0.));
    let id= -1.-f32(paint>>24u);
    let tm=view.options.x;
    var p=point;
    var n=unpack4x8snorm(face).xyz;
    var color=unpack4x8unorm(paint).xyz;
    var o:Scenery;
    o.params=t.params;
    o.local=p;
    o.border=unpack4x8snorm(hull).xyz;
    o.info=vec3f(id,model,select(1.,-1.,(face>>24u)!=0u && view.head[3].w>.5));
    if model>=201. {
        let slot=u32(model-201.);
        let base=view.bots[slot].at;
        let state=view.bots[slot].state;
        let j=(paint>>24u)*3u;
        let u=view.bots[slot].joints[j];
        let v=view.bots[slot].joints[j+1u];
        let w=view.bots[slot].joints[j+2u];
        let width=clamp(distance(base.xyz,eye())*.0028,.005,.095);
        let rest=vec4f(point+select(vec3f(0.),o.border*width/state.x,ink),1.);
        p=vec3f(dot(u,rest),dot(v,rest),dot(w,rest))*state.x;
        n=vec3f(dot(u.xyz,n),dot(v.xyz,n),dot(w.xyz,n));
        p=base.xyz+vec3f(rotate(p.xy,-base.w),p.z);
        n=vec3f(rotate(n.xy,-base.w),n.z);
        o.info.y=state.y;
        o.params=view.bots[slot].animation;
    }else if model<0. {
        o.info=vec3f(0.,-1.,0.);
        o.border=vec3f(bitcast<f32>(paint),bitcast<f32>(hull),point.y+34.*sin(.016*point.x)+13.*sin(.041*point.x));
        color=vec3f(.917,.694,.455);
    }else if model==31. {
        let delta=scale-at.xyz;
        let f=normalize(delta+vec3f(0.,0.,.0001));
        let ax=normalize(cross(f,select(vec3f(0.,0.,1.),vec3f(1.,0.,0.),abs(f.z)>.98)));
        p=at.xyz+delta*(point.y+.5)+(ax*point.x+cross(f,ax)*point.z)*params.z;
        color=unpack(params.x);
    }else if vegetation(model) {
        // @plant-motion
    }else{
        if ink {p+=o.border*clamp(length(t.at.xyz-eye())*.0021,.006,.115)/max(scale,vec3f(.01));}
        // @prop-motion
    }
    o.world=p;o.color=color;o.normal=normalize(n);
    o.clip=project(p-view.eye.xyz,1.);
    return o;
}

fn displayInk(world:vec3f,c:vec3f)->vec4f {
    return damageInk(c*c,normalize(world-eye()));
}
fn display(o:Scenery,c:vec3f)->vec4f {
    return displayInk(o.world,c);
}
@fragment fn si(o:Scenery)->@location(0) vec4f {
    if o.info.z<=0. {discard;}
    if o.info.y>=200. && o.info.y<208. && o.params.z>0. {return display(o,unpack(o.params.z));}
    if creature(o.info.y) && arrivalAge()<24. && arrival(o)<.045 {discard;}
    return display(o,scatter(vec3f(.049,.058,.092),o.world,length(o.world-eye()),o.clip.xy));
}
@fragment fn sg(o:Scenery)->@location(0) vec4f {
    return display(o,surveyPaint(o).rgb);
}
@fragment fn sf(o:Scenery)->@location(0) vec4f {
    let b=brushAt(o);
    if vegetation(o.info.y) {return display(o,leafColor(o,b,0.).rgb);}
    return display(o,pigment(o,b).rgb);
}
@fragment fn sc(o:Scenery)->@location(0) vec4f {
    let b=brushAt(o);
    let model=o.info.y;
    if creature(model) && arrivalAge()<24. && arrival(o)<0. {discard;}
    if model==30. {return display(o,finishSurface(o,b,waterAndMarks(o)).rgb);}
    if model==145. && o.info.x== -2. {
        return display(o,finishSurface(o,b,weirWater(o,view.options.x)).rgb);
    }
    if vegetation(model) {
        var spray=0.;
        if model>=90. && model<=93. && o.info.x== -6. {
            let rosette=textureSampleGrad(leaves,linear_sampler,o.border.xy,dpdx(o.border.xy),dpdy(o.border.xy));
            if rosette.a<.49 {discard;}
            spray=rosette.r;
        }
        return display(o,leafColor(o,b,spray).rgb);
    }
    return display(o,pigment(o,b).rgb);
}
