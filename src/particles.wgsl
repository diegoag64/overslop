// Shared by the desktop, web and stereoscopic clients. Offsets are in
// metres in the camera plane. Each client supplies its own projection.
fn elementTint(kind:f32)->vec3f {
    if kind==1. {return vec3f(.072,.92,1.);}
    if kind==2. {return vec3f(1.,.302,.054);}
    if kind==3. {return vec3f(.742,.365,1.);}
    if kind==4. {return vec3f(1.,.13,.32);}
    if kind==5. {return vec3f(1.,.386,.053);}
    if kind==6. {return vec3f(.12,1.,.89);}
    if kind==7. {return vec3f(1.,.72,.055);}
    return vec3f(1.,.686,.095);
}
fn elementHot(kind:f32)->vec3f {
    if kind==1. {return vec3f(.817,1.,1.);}
    if kind==2. {return vec3f(1.,.897,.316);}
    if kind==3. {return vec3f(1.,.736,1.);}
    if kind==4. {return vec3f(1.,.86,.87);}
    if kind==5. {return vec3f(1.,.94,.48);}
    if kind==6. {return vec3f(.88,1.,1.);}
    return vec3f(1.,1.,.835);
}
struct Shard {offset:vec2f,depth:f32,power:f32,attr:vec4f}
fn particle(corner:vec2f,i:u32,mark:vec4f,style:vec3f)->Shard {
    let kind=style.x;
    let large=kind==2.;
    let wet=kind==3.;
    let charge=kind==4. || kind==5.;
    let element=select(style.z,style.y,kind==4.);
    let r=hash(vec2f(f32(i),mark.x+mark.z));
    let t=mark.w;
    let life=select(11.+8.*r,22.+11.*r,large||charge);
    let u=min(1.,t/life);
    let shrink=1.-u*u;
    let spin=select(.003,.038,element==3.);
    let a=6.283185*(f32(i)+r)/27.+t*spin;
    let axis=vec2f(cos(a),sin(a));
    let across=vec2f(-axis.y,axis.x);
    let power=select(.74,select(1.52,3.4,style.y>=600.),large);
    var mode=0.;
    var offset=vec2f(0.);
    var depth=0.;
    if large && style.y>=600. && i>=24u {
        // Stagger a white-hot core, two broken rings and a starburst.
        // Reuse four of the 28 shards so a boss costs no extra draws.
        mode=8.+f32(i-24u);
        let spread=min(1.,u*2.6);
        let radius=array<f32,4>(6.,13.,18.,22.)[i-24u];
        offset=corner*radius*(.34+.66*spread);
        depth=.04*f32(i-24u);
    }else if i==27u && !wet {
        // One radial plate, drawn behind the hand-inked fragments.
        mode=1.;
        let size=select(.42,.91,large||charge);
        let radius=size*(.51+1.25*u)*power;
        offset=corner*radius*1.44*select(1.,0.,u>.72);
    }else if charge {
        // Rising four-point stars trace a double helix around the emitter.
        mode=2.;
        let radius=(.23+.64*r)*(.25+u);
        let orbit=axis.x*cos(.12*t)-axis.y*sin(.12*t);
        let center=vec2f(orbit*radius,(.16+1.47*r)*(2.*u-u*u));
        offset=center+corner*vec2f(.059,.112)*shrink*(.61+r);
        depth=.33*axis.y;
    }else if element==2. && !wet && i%3u==1u {
        // Scorched enamel lifts off in bright, wind-bent tongues. Leave
        // the gaps between them open as the next targets come into view.
        mode=6.;
        let spread=(.19+.94*r)*(1.-(1.-u)*(1.-u));
        let drift=axis*spread+vec2f(.16*sin(9.*u+27.*r),u*(.89+1.15*r));
        let size=vec2f(.15+.09*r,.31+.29*r)*shrink;
        offset=(drift+corner*size)*power;
        depth=-.13;
    }else if large && i%4u==0u {
        mode=3.;
        let center=axis*(.22+u*(.66+r)) + vec2f(0.,u*.95);
        offset=(center+corner*(.36+r*.33)*shrink)*power;
        depth=.08;
    }else{
        var travel=.13+t*(.068+.109*r);
        var drop=.003*t*t;
        var span=vec2f(.15+.28*r,.028+.019*r);
        if element==1. && !wet {
            mode=4.;
            span=vec2f(.32+.36*r,.126);
            drop*=.36;
        }else if element==3. && !wet {
            mode=7.;
            // The small shards contract on contact. A frozen knockout
            // reverses the motion into a spray of tumbling facets.
            travel=select(1.-u,u*(2.-u),large)*(1.+r);
            span=vec2f(.126+r*.14,.082+r*.034);
            drop=select(0.,u*u*.87,large);
        }
        if wet {
            mode=5.;
            travel*=.61;
            span=vec2f(.11,.048);
        }
        let drift=axis*travel-vec2f(0.,drop);
        offset=(drift+(axis*corner.x*span.x+across*corner.y*span.y)*shrink)*power;
        depth=-.026-r*.16;
    }
    return Shard(offset,depth,power,vec4f(mode,element,u,r));
}

fn particleColor(local:vec2f,attr:vec4f)->vec4f {
    let mode=attr.x;
    let kind=attr.y;
    let u=attr.z;
    let r=attr.w;
    let q=abs(local);
    let ink=vec3f(.104,.084,.18);
    let tint=elementTint(kind);
    let hot=elementHot(kind);
    var rgb=select(tint,hot,r>.58);
    if mode>=8. {
        let a=atan2(local.y,local.x+.0001)*.159155;
        let d=length(q);
        let tooth=abs(fract(a*17.+u*.32)-.5);
        let fade=1.-u;
        if mode==8. {
            if d>(.51+tooth*.46)*fade {discard;}
            rgb=select(vec3f(1.,.73,.13),vec3f(1.,1.,.84),d<.42*fade);
        }else if mode<11. {
            let err=abs(d-.58-.044*tooth);
            if err>.081*fade || fract(a*9.+.27*mode+u*.6)<u*.87 {discard;}
            rgb=select(ink,select(vec3f(1.,.54,.04),hot,mode==10.),err<.055*fade);
        }else{
            if tooth>.125*fade || d>.68-2.6*tooth || d<.11+.49*u {discard;}
            rgb=select(vec3f(1.,.29,.034),vec3f(1.,.89,.37),tooth<.05);
        }
    }else if mode==1. {
        let d=length(q);
        let turn=atan2(local.y,local.x+.0001)*.159155;
        let teeth=abs(fract(10.*turn)-.5);
        let contour=d+teeth*(.47-.54*u);
        let ring=abs(contour-.555);
        if ring>.185-.249*u {discard;}
        rgb=select(tint,hot,ring<.068-.091*u);
        if contour>.711-.24*u {rgb=ink;}
    }else if mode==2. {
        let edge=q.x+q.y+q.x*q.y*5.;
        if edge>1. {discard;}
        rgb=select(hot,tint,edge>.39);
    }else if mode==3. {
        let lobes=length(q)+.17*min(q.x,q.y);
        if lobes>.676 {discard;}
        rgb=select(ink,vec3f(.291,.221,.283),lobes<.62);
        if lobes<.437-.21*local.y {rgb=mix(tint,vec3f(.524,.414,.439),step(.45,u));}
        if lobes<.227-.21*local.y && u<.42 {rgb=hot;}
    }else if mode==4. {
        let bolt=abs(fract(local.x*1.85+.5)-.5)-.25;
        let dist=abs(local.y-bolt*.93*(1.-q.x));
        if dist>.275*(1.-q.x) {discard;}
        rgb=select(tint,hot,dist<.111*(1.-q.x));
    }else if mode==5. {
        rgb=select(vec3f(.46,.885,1.),vec3f(.923,1.,1.),r>.45);
    }else if mode==6. {
        let x=local.x+.19*sin(8.*u-5.*local.y+17.*r);
        let line=abs(x)+abs(local.y+.28)*select(.85,.58,local.y> -.28);
        if line>.57 {discard;}
        rgb=select(ink,tint,line<.493);
        if line<.31 {rgb=hot;}
        if line<.14 {rgb=vec3f(1.,1.,.87);}
    }else if mode==7. {
        let rim=q.x+q.y;
        rgb=select(ink,tint,rim<.86);
        if local.y<.1*local.x && rim<.75 {rgb=hot;}
        if q.y<.09 && rim<.7 {rgb=vec3f(.93,1.,1.);}
    }else if q.x+q.y>.837 && r<.46 {
        rgb=ink;
    }
    return vec4f(rgb,1.);
}

fn flashPaint(q:vec2f,kind:f32,age:f32,seed:f32)->vec4f {
    let d=length(q);
    let tint=elementTint(kind);
    let hot=elementHot(kind);
    let duration=array<f32,8>(4.,5.,9.,12.,6.,8.,11.,10.)[u32(kind)];
    let u=age/duration;
    if u>=1. || d>204. {return vec4f(0.);}
    let halo=max(0.,1.-d/204.);
    let glow=vec4f(tint,.48*halo*halo*(1.-u));
    if kind==0. || d>175. {return glow;}
    let a=atan2(q.y,q.x+.00001)*.159155+.137*fract(.393*seed);
    var line=999.;
    if kind==1. {
        // Rotating, forked arcs. Each angular sector gets its own reach.
        let sector=5.*a+u*.31;
        let reach=87.+41.*fract(.43*floor(sector));
        let zig=abs(fract(d*.029-u)-.5);
        let bolt=(fract(sector)-.5)+.46*(zig-.25);
        if d>21.+u*40. && d<reach+u*18. {
            line=abs(bolt)*d;
            if d>69. && d<reach-14. {line=min(line,abs(bolt-.14)*d+1.4);}
        }
    }else if kind==2. {
        // A scalloped corona expands and breaks up into separate flame tips.
        let flare=abs(fract(a*9.+u*.72)-.5);
        let radius=49.+80.*u+42.*flare;
        if u<.39 || flare>.32*u {line=abs(d-radius)*.54;}
    }else if kind==3. {
        // Counter-rotating tails tighten into the centre of the prism.
        let tail=fract(3.*a+u*1.19);
        let radius=107.-69.*u+27.*tail;
        let orbit=abs(d-radius);
        if tail>.13 {line=orbit+2.*(1.-tail);}
        if fract(6.*a-u*1.4)<.39 {line=min(line,abs(d-radius*.68)+2.);}
    }else if kind==4. {
        // Twin echoes in the shape of the Sidewinder's badge.
        let diamond=abs(q.x)+abs(q.y);
        line=abs(diamond-47.-92.*u)*.72;
        if u>.15 {line=min(line,abs(diamond-14.-89.*u)+1.4);}
    }else if kind==5. {
        let ray=a*7.+.16*u;
        let variation=fract(.47*floor(ray));
        let reach=96.+44.*variation+28.*u;
        if d>22.+u*73. && d<reach {
            let tip=d/reach;
            line=abs(fract(ray)-.5)*d*.66+tip*tip*3.8;
        }
        if fract(a*14.)>.68 {line=min(line,abs(d-61.-59.*u)+1.6);}
    }else{
        // Stagger the shock fronts of the heavy cast by half a facet.
        let sector=fract(a*8.+.26*u);
        let face=d*cos((sector-.5)*.785398);
        if sector>.07+.31*u {line=abs(face-59.-92.*u);}
        if u>.19 && sector<.65 {line=min(line,abs(face-17.-96.*u)+1.48);}
    }
    let width=6.4-4.6*u;
    if line>width+1.7 {return glow;}
    if line>width {return vec4f(vec3f(.057,.077,.108),.7*(1.-u));}
    return vec4f(select(tint,hot,line<width*.45),1.-u*u);
}

fn strikePaint(p:vec2f,shape:f32,kind:f32,t:f32)->vec3f {
    let d=length(p);
    let a=atan2(p.y,p.x+.00001)*.159155;
    let ink=vec3f(.059,.04,.129);
    var c=ink;
    // Hostile orbs stay red across every attack. Only the hot core
    // changes from amber through peach to magenta.
    let core=vec3f(1.,.94-.13*kind,.082+.19*kind);
    let danger=vec3f(1.,.063,.016);
    if shape==40. {
        let sweep=fract(a*3.-t*1.8);
        let rim=abs(d-.74-.13*sweep);
        let edge=d-.12*abs(sin(a*12.566));
        if edge>.54 && (rim>.098 || sweep>.68) {discard;}
        c=select(ink,danger,edge<.46 || rim<.063);
        if d<.32 {c=core;}
        if d<.19 {c=vec3f(1.);}
    }else{
        let sector=a*11.+t*.32;
        let tooth=.23+.18*hash(vec2f(floor(sector),kind));
        let ridge=abs(d-.44-tooth*(1.-2.*abs(fract(sector)-.5)));
        let width=.155*(1.-t);
        if ridge>width {discard;}
        c=select(ink,danger,ridge<width*.76);
        if ridge<width*.38 {c=core;}
    }
    return c;
}
