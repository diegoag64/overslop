@vertex fn fullscreen(@location(0) p:vec2f)->@builtin(position) vec4f { return vec4f(p,0.,1.); }
@vertex fn foreground(@location(0) p:vec2f)->@builtin(position) vec4f { return vec4f(p,1.,1.); }

// Orient the disc in sky space so banking through the northern routes
// turns the rings with the mountains. Only the near arc crosses the disc.
fn eclipse(ray:vec3f,skyColor:vec3f,night:f32)->vec3f{
    let centre=normalize(vec3f(-.18,1.,.545));
    let right=normalize(cross(centre,vec3f(0.,0.,1.)));
    let up=cross(right,centre);
    let point=rotate(vec2f(dot(ray,right),dot(ray,up)),-.26);
    let dist=length(ray-centre);
    let width=max(.0006,fwidth(dist)*.78);
    let r=length(point*vec2f(1.,5.3));
    let dr=clamp(fwidth(r),.00045,.007);
    let arc=1.-smoothstep(.002,.002+dr,min(abs(r-.235),abs(r-.178)));
    let belt=(1.-smoothstep(.009,.009+dr,abs(r-.206)))*.64;
    let gold=vec3f(1.,.797,.418);
    let line=gold*(arc+belt)*(1.-smoothstep(.28,.36,dist));
    let corona=exp(-abs(dist-.126)*15.);
    let disk=vec3f(.108,.069,.22)+vec3f(.205,.081,.079)*smoothstep(-.06,.136,-point.y);
    let rim=1.-smoothstep(.002,.002+width,abs(dist-.126));
    let horizon=skyColor+vec3f(.588,.291,.083)*corona;
    var color=mix(disk,horizon,smoothstep(.126-width,.126+width,dist));
    color+=gold*rim+line*select(.0,.93,point.y<0. || dist>.126);
    return mix(skyColor,color,night);
}

@fragment fn sky(@builtin(position) p:vec4f)->@location(0) vec4f{
    let uv=p.xy/exact_globals.viewport;
    let xz=rotate(vec2f((uv.x-.5)*aspect(),.5-uv.y),-game.lens.y);
    let yz=rotate(vec2f(game.lens.z*.5,xz.y),game.eye.w);
    let ray=normalize(vec3f(rotate(vec2f(xz.x,yz.x),-game.eye.z),yz.y));
    let h=clamp(ray.z*1.35,0.,1.);
    let night=smoothstep(485.,653.,eye().y);
    let horizon=mix(vec3f(1.,.864,.694),vec3f(1.,.638,.408),night);
    let zenith=mix(vec3f(.055,.397,.737),vec3f(.206,.154,.433),night);
    var color=mix(horizon,zenith,pow(h,.682));
    let sun=dot(ray,normalize(vec3f(-.78,-.54,1.)));
    let glare=pow(max(sun,0.),8.);
    color=mix(color,vec3f(1.,.947,.751),.19*glare+.20*smoothstep(.981,.982,sun));
    color=mix(color,vec3f(1.,.985,.821),smoothstep(.995,.9954,sun));
    color=eclipse(ray,color,night);
    // Trace one, two or four drifting slices. Only the lower
    // slices cast the blue shadow, so the high edges catch the afternoon sun.
    var cover=0.;
    var base=0.;
    var scatterLight=0.;
    if ray.z>.04 {
        let wind=vec2f(game.clock.x*.011,0.);
        let alt=(eye().xy+ray.xy*(286.-eye().z)/ray.z)*.011+wind;
        let cirrus=inkWash(alt*vec2f(.19,.96))+.21*inkWash(alt*vec2f(.66,4.8));
        let brush=smoothstep(.68,.87,cirrus)*smoothstep(.05,.52,ray.z);
        color=mix(color,vec3f(.98,.91,.821),brush*.257);
        let layers=1u<<u32(game.quality.y);
        for(var i=0u;i<layers;i++){
            let z=f32(i);
            let xy=(eye().xy+ray.xy*(178.+z*17.-eye().z)/ray.z)*.006+wind;
            let q=vec2f(dot(xy,vec2f(.75,.65)),dot(xy,vec2f(-.65,.75)));
            let rough=inkWash(q*3.9+z*vec2f(.33,.49));
            let d=inkWash(xy)+.33*rough+.143*inkWash(xy*11.+z*.54)-.039*abs(z-1.2);
            let sunward=inkWash(xy-vec2f(.247,.171))+.42*inkWash((xy-vec2f(.051,.034))*4.57+z*.13);
            if d>cover {scatterLight=sunward-.053*z;}
            cover=max(cover,d);
            base=max(base,d-.12*z);
        }
    }
    let edge=clamp(.65*fwidth(cover),.002,.065);
    let band=clamp(.65*fwidth(base),.003,.075);
    let shadow=smoothstep(.90-band,.90+band,base);
    let ridge=1.-smoothstep(.02,.194,cover-.864);
    let indirect=plate(scatterLight,.752,.035);
    var cloud=mix(vec3f(.989,.933,.832),vec3f(.728,.808,.909),shadow*(.49+.51*indirect));
    cloud=mix(cloud,vec3f(.518,.654,.854),smoothstep(1.01-band,1.01+band,base)*(.27+.73*indirect));
    cloud+=vec3f(.073,.061,.035)*(1.-plate(scatterLight,.57,.055));
    let ink=(1.-smoothstep(.874-edge,.874+edge,cover))*smoothstep(.72,.859,base);
    cloud=mix(cloud,vec3f(.45,.616,.814),ink);
    let embers=mix(vec3f(1.,.709,.428),vec3f(.446,.348,.587),shadow);
    cloud=mix(cloud,embers,night);
    cloud+=vec3f(.082,.057,.038)*ridge;
    cloud+=vec3f(.096,.062,.014)*ridge*glare;
    let window=smoothstep(.108,.36,length(ray-normalize(vec3f(-.18,1.,.545))));
    let veil=mix(1.,window,smoothstep(.06,.712,night));
    color=mix(color,cloud+vec3f(.17,.072,.016)*glare,smoothstep(.864-edge,.864+edge,cover)*smoothstep(.04,.24,ray.z)*veil);
    if game.reserved.w>.5 {color=courtSky(ray,cover,edge,shadow);}
    return vec4f(printColor(color)+.012*(hash(p.xy)-.5),1.);
}

// The existing 28 diamonds per event cover the flash, fragments and smoke.
// Keep the whole animation tied to the event age, including paused replays.
struct Spark {
    @builtin(position) clip:vec4f,
    @location(0) local:vec2f,
    @location(1) @interpolate(flat) attr:vec4f,
}
@vertex fn sparks(@location(0) corner:vec2f,@builtin(vertex_index) index:u32,
                  @builtin(instance_index) instance:u32)->Spark {
    let data=atlas[exact_record(instance).word0];
    let mark=data.at;
    let view=camera(mark.xyz);
    let shard=particle(corner,index/6u,mark,data.size.xyz);
    let power=shard.power;
    let offset=shard.offset;
    let depth=shard.depth;
    // A nearby burst should never replace the entire field of view.
    let shrinkNear=clamp(view.y/(power*3.9),.13,1.);
    let position=view+vec3f(offset.x*shrinkNear,depth-.12,offset.y*shrinkNear);
    var o:Spark;
    o.clip=clip(position);
    o.local=corner;
    o.attr=shard.attr;
    return o;
}

@fragment fn fleck(o:Spark)->@location(0) vec4f {
    return particleColor(o.local,o.attr);
}

const inkColor=vec4f(.057,.077,.108,.94);
const gold=vec4f(1.,.759,.132,1.);
const paper=vec4f(1.,.985,.893,1.);
fn discharge(point:vec2f,kind:f32,age:f32)->vec4f {
    let center=bone(111u,vec4f(0.,0.,0.,1.))+shift();
    let q=point-1069.*vec2f(center.x,-center.z)/max(center.y,1.);
    let d=length(q);
    let tint=elementTint(kind);
    let hot=elementHot(kind);
    if kind==6. {
        // A taper and a broken second stroke leave the blade tip on the
        // outbound part of the cut. Both follow the faster third rank.
        let t=age*24./select(18.,13.,floor(game.clock.w/64.)==3.);
        let v=q.x/440.;
        if t<3. || t>16. || v<0. || v>1. {return vec4f(0.);}
        let arc=q.y+(.31+max(0.,t-7.)*.044)*q.x-.00035*q.x*q.x;
        let width=(11.+9.*sin(v*3.14159))*(1.-v);
        let edge=abs(arc)-width;
        let alpha=smoothstep(3.,6.,t)*(1.-smoothstep(12.,16.,t));
        if v>.1 && v<.82 && abs(arc+2.3*width+6.)<.21*width {
            return vec4f(tint,alpha*.76);
        }
        if edge>2. {return vec4f(0.);}
        let paint=select(tint,hot,abs(arc-.27*width)<.32*width);
        return vec4f(select(paint,inkColor.rgb,edge>0.),alpha*(1.-v*v));
    }
    return flashPaint(q,kind,age,game.clock.z);
}
// Two beats. The fatal hit cuts in from the edge, then the floor impact
// closes the iris and leaves the last view under a screen of printer's ink.
fn blackout(point:vec2f,t:f32)->vec4f{
    let edge=point/vec2f(540.*aspect(),540.);
    let radius=length(edge);
    let impact=1.-smoothstep(0.,22.,t);
    let down=smoothstep(5.,66.,t);
    let thump=smoothstep(49.,52.,t)*(1.-smoothstep(52.,64.,t));
    let pulse=1.-smoothstep(0.,12.,abs(t-73.));
    let sector=atan2(point.y,point.x+.001)*41.;
    let seed=hash(vec2f(floor(sector),73.));
    let cut=1.-abs(fract(sector)*2.-1.);
    let streak=smoothstep(.46,.99,radius+.29*seed*cut+.17*down);
    let rgb=mix(vec3f(.012,.018,.045),vec3f(.79,.018,.072),
        streak*(.81*impact+.42*thump+.11*pulse+.095));
    let screen=length(fract(rotate(point,.42)/8.)-.5);
    let dots=1.-smoothstep(.2,.39,screen);
    let ink=mix(.22,.83,down)+.08*dots*down;
    let rim=smoothstep(.24,1.2,radius+cut*.11);
    let bars=step(1.-.155*down,abs(edge.y));
    let alpha=mix(ink*down+.12*impact,.96,rim)+.18*impact*streak+.29*thump;
    return vec4f(rgb*(1.-.67*bars),min(1.,alpha+.24*bars));
}

// Filled on the negative side, feathered across one screen pixel. MSAA
// covers the triangle boundary, but can't see shapes inside a quad.
fn inkCoverage(distance:f32,edge:f32)->f32{
    return 1.-smoothstep(-edge,edge,distance);
}

@fragment fn hud(@builtin(position) p:vec4f)->@location(0) vec4f {
    let screen=exact_globals.viewport;
    let point=(p.xy-screen*.5)*(1080./screen.y);
    if game.condition.z==0. {return blackout(point,game.condition.x);}
    let uv=abs(point);
    let radial=length(uv);
    let age=game.clock.y;let hit=game.action.w;
    let kick=max(0.,1.-age/6.);
    let examining=game.action.y>0. || game.reserved.x>0.;
    if game.status.x==0. && !examining && game.action.x==0. && radial<65. {
        let big=max(uv.x,uv.y)-kick*7.;let small=min(uv.x,uv.y);
        let feather=.66*1080./screen.y;
        let bar=abs(big-12.5);
        let sight=min(max(bar-6.5,small-2.5),radial-3.);
        if sight<feather {
            let ready=game.status.z>.5 && radial<4.;
            let core=min(max(bar-5.5,small-1.35),radial-select(1.8,2.2,ready));
            let center=select(paper,vec4f(.16,1.,1.,1.),ready);
            let rgb=mix(inkColor.rgb,center.rgb,inkCoverage(core,feather));
            return vec4f(rgb,inkCoverage(sight,feather));
        }
        let diagonal=abs(uv.x-uv.y)*.707107;
        let gap=abs(radial-hit*1.5-22.5);
        let mark=max(diagonal-3.32,gap-7.5);
        if hit<7. && mark<feather {
            let color=select(gold,vec4f(elementTint(game.lens.w),1.),game.lens.w>0.);
            let core=max(diagonal-2.05,gap-6.5);
            return vec4f(mix(inkColor.rgb,color.rgb,inkCoverage(core,feather)),inkCoverage(mark,feather));
        }
    }
    if age<12. && radial>34. && game.action.x==0. && game.status.x==0. {
        let flash=discharge(point,game.lens.w,age);
        if flash.a>0. {return vec4f(flash.rgb,flash.a*smoothstep(34.,105.,radial));}
    }
    let edge=point/vec2f(540.*aspect(),540.);
    let shade=smoothstep(.39,1.92,dot(edge,edge));
    let pain=1.-smoothstep(0.,28.,game.condition.x);
    let ring=max(abs(edge.x),abs(edge.y));
    let boost=max(game.drive.y,game.drive.w);
    let kickout=max(boost,game.drive.z);
    let speed=max(smoothstep(8.,21.,game.condition.y),kickout);
    let glow=vec3f(.02,.72,.98);
    // Split each border into lanes. The tip of each ink stroke moves
    // outwards on its own clock, disappearing before the next one forms.
    if ring>.57 && speed>.01 && game.status.x==0. {
        let side=abs(edge.x)>abs(edge.y);
        let lane=select(edge.x*aspect(),edge.y,side)*24./ring;
        let seed=hash(vec2f(floor(lane),select(0.,2.,side)+step(0.,edge.x+edge.y)));
        let phase=fract(seed*19.+game.clock.x*(1.7+seed*2.1));
        let tip=1.04-(.15+.33*speed)*(.49+.51*seed)*(1.-phase);
        let k=smoothstep(tip,tip+.15,ring);
        let weight=(.025+.064*seed+.055*kickout)*k;
        let stroke=abs(fract(lane)-.5);
        if stroke<weight && seed>.29 {
            let tint=select(glow,gold.rgb,seed>.81);
            let rgb=mix(paper.rgb,tint,game.drive.x*step(.41,seed));
            return vec4f(rgb,speed*k*(.52+.28*boost)*(1.-.68*pain));
        }
    }
    let outer=smoothstep(.74,1.1,ring);
    let tint=mix(glow,gold.rgb,game.drive.y);
    let wash=mix(vec3f(.041,.063,.1),tint,(.28*game.drive.x+.69*boost)*outer);
    let alpha=.19*shade+outer*(.21*kickout+.12*game.drive.x);
    return vec4f(mix(wash,vec3f(1.,.095,.049),pain),mix(alpha,.84*shade,pain));
}

struct Overlay {
    @builtin(position) clip:vec4f,
    @location(0) uv:vec2f,
    @location(1) @interpolate(flat) paint:vec4f,
}
@vertex fn sprite(@location(0) uv:vec2f,@builtin(instance_index) index:u32)->Overlay{
    let t=atlas[exact_record(index).word0];
    var o:Overlay;
    var xy=t.at.xy+uv*t.at.zw;
    if t.size.z==3. {
        // A shared shear keeps narrow accents parallel to the panel.
        xy.x-=uv.y*t.at.w*t.size.w;
    }else if t.size.w!=0. {
        xy=t.at.xy+t.at.zw*.5+rotate((uv-.5)*t.at.zw,t.size.w);
    }
    if t.size.z>=32. && t.size.z<128. {xy.x+=(.5-uv.y)*t.at.w*.119;}
    o.clip=vec4f(xy*vec2f(2./(900.*aspect()),-2./900.)+vec2f(-1.,1.),1.,1.);
    o.uv=uv;o.paint=t.size;
    return o;
}
// Each row has three columns, arsenal first and then powers.
@group(1) @binding(7) var storeArt: texture_2d<f32>;
@group(1) @binding(8) var arsenalArt: texture_2d<f32>;
// The contour is stored in texels, positive inside. Keep the four taps
// inside their own glyph even on the smallest map and shop labels.
fn glyphDistance(cell:vec2f,at:vec2f)->f32 {
    let size=vec2f(48.,56.);
    let pos=cell*size+clamp(at,vec2f(.5),size-.5);
    return (textureSampleLevel(letters,linear_sampler,pos/vec2f(768.,336.),0.).a*255.-128.)/32.;
}
fn glyphInk(cell:vec2f,at:vec2f,edge:f32)->vec2f {
    let d=glyphDistance(cell,at);
    return smoothstep(vec2f(-edge),vec2f(edge),vec2f(d,d+2.55));
}
fn printLabel(o:Overlay)->vec4f{
    let pixel=max(fwidth(o.uv),vec2f(.0001));
    let k=u32(o.paint.z);var c=unpack(o.paint.x);var a=o.paint.y;
    let p=o.uv*2.-1.;
    let dist=length(p);
    let taxi=abs(p.x)+abs(p.y);
    let radiusEdge=1.32*max(min(pixel.x,pixel.y),length(pixel*p)/max(.001,dist));
    let diamondEdge=1.32*length(pixel);
    if k==128u {return vec4f(chartTerrain(o.uv,pixel),1.);}
    if k==131u {
        // Downward rival pin with a dark keyline on bright walls and sky.
        let side=max(-p.y-.78,.76*(p.y-.86)+1.43*abs(p.x));
        let edge=1.4*length(pixel);
        return vec4f(mix(inkColor.rgb,c,inkCoverage(side+.32,edge)),a*inkCoverage(side,edge));
    }
    if k==130u {
        // Open centre keeps the exact grapple contact visible.
        let band=abs(taxi-.63);
        let fill=inkCoverage(band-.145,diamondEdge);
        return vec4f(mix(inkColor.rgb,c,fill),a*inkCoverage(band-.31,diamondEdge));
    }
    if k==129u {
        // Two upward chevrons on a dark backing over the water.
        let chevron=abs(abs(p.y+.19-.74*abs(p.x))-.29);
        let mask=max(chevron-.13,abs(p.x)-.58);
        let edge=max(pixel.x,pixel.y);
        return vec4f(mix(c,inkColor.rgb,smoothstep(-edge,edge,mask)),1.-smoothstep(1.-edge,1.,dist));
    }
    if k>=10u && k<=15u {
        let i=k-10u;
        let cell=vec2f(f32(i%3u),f32(i/3u));
        let uv=(cell+o.uv)/vec2f(3.,2.);
        let icon=textureSampleLevel(storeArt,linear_sampler,uv,0.);
        return vec4f(icon.rgb,icon.a*a);
    }
    if k>=16u && k<24u {
        let i=k-16u;
        let cell=vec2f(f32(i%4u),f32(i/4u));
        let icon=textureSampleLevel(arsenalArt,linear_sampler,(cell+o.uv)/vec2f(4.,2.),0.);
        return vec4f(icon.rgb,icon.a*a);
    }
    if k>=32u {
        let i=k-32u;
        let cell=vec2f(f32(i%16u),f32(i/16u));
        let at=o.uv*vec2f(48.,56.);
        let footprint=pixel.y*56.;
        let edge=clamp(.36*footprint,.08,1.38);
        let tap=vec2f(.24*footprint);
        let other=vec2f(tap.x,-tap.y);
        // Integrate the fill and the outline separately. Averaging distance
        // first would close up narrow counters on low resolution screens.
        let ink=.25*(glyphInk(cell,at+tap,edge)+glyphInk(cell,at-tap,edge)+
                     glyphInk(cell,at+other,edge)+glyphInk(cell,at-other,edge));
        if c.r<.1 && c.g<.1 && c.b<.15 {
            a*=ink.x;
        }else{
            c=mix(inkColor.rgb,c,ink.x);
            a*=ink.y;
        }
    }else if k==1u {a*=inkCoverage(dist-1.,radiusEdge);}
    else if k==2u {a*=inkCoverage(taxi-1.,diamondEdge);}
    else if k==4u {a*=inkCoverage(abs(dist-.945)-.055,radiusEdge);}
    else if k==5u {
        let angle=12.*atan2(p.y,p.x+.00001);
        let slope=2.52*sin(angle)/max(.55,dist);
        a*=inkCoverage(dist-.76-.21*cos(angle),radiusEdge*sqrt(1.+slope*slope));
    }
    else if k==6u {a*=inkCoverage(abs(taxi-.88)-.12,diamondEdge);}
    else if k==7u {
        // Hand-inked bursts and a screen of dots, clipped to the illustration.
        let q=p*vec2f(1.86,1.);
        let r=length(q);
        let angle=atan2(q.y+.0001,q.x);
        let spoke=cos(23.*angle+1.6*sin(7.*angle)+.22*cos(19.*angle));
        let dark=vec3f(.025,.063,.128);
        let depth=clamp(.22+.5*r-.21*p.x,.19,.93);
        let wedge=smoothstep(.68,.78,spoke)*smoothstep(.36,1.3,r);
        let cell=fract(rotate(q,.43)*12.)-.5;
        let pitch=24.*max(pixel.x*1.86,pixel.y);
        let radius=.28*depth+.03;
        let dotInk=mix(inkCoverage(length(cell)-radius,.66*pitch),
                       3.14159*radius*radius,smoothstep(.4,.87,pitch));
        c=mix(c,dark,clamp(depth+.17*wedge+.40*dotInk,0.,1.));
    }else if k==8u {
        // The pointer tip is the top left corner, including on a scaled sheet.
        let q=o.uv;
        let cut=max(q.x-1.3*q.y,q.y-.98+.61*q.x);
        let edge=.66*length(pixel*vec2f(1.,1.3));
        a*=inkCoverage(cut-.02,edge);
        c=mix(inkColor.rgb,c,inkCoverage(max(cut+.172,.14-q.x),edge));
    }else if k==9u {
        // Reserve the shear at both ends so all five strokes are whole.
        let x=(o.uv.x+.22*(o.uv.y-1.))*(5./.78);
        let stripe=abs(x-clamp(floor(x),0.,4.)-.5);
        a*=inkCoverage(stripe-.275,(3.3/.78)*length(pixel*vec2f(1.,.22)));
    }
    return vec4f(c,a);
}
