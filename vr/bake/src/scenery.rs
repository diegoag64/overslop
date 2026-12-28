//! Reuse the game's pose and paint programs with tracked cameras and VR bindings.
fn section<'a>(source: &'a str, from: &str, until: &str) -> Result<&'a str, String> {
    let error =
        || format!("missing {from} through {until}. fix: check VR scenery shader boundaries");
    let tail = &source[source.find(from).ok_or_else(error)?..];
    if until.is_empty() {
        return Ok(tail);
    }
    Ok(&tail[..tail.find(until).ok_or_else(error)?])
}

pub fn append(source: &mut String) -> Result<(), String> {
    let ink = include_str!("../../../src/ink.wgsl");
    let plants = include_str!("../../../src/plants.wgsl");
    let wrapper = include_str!("../../src/scenery.wgsl")
        .replace(
            "// @prop-motion",
            section(ink, "// The matching pivots", "            n=normalize(n);")?,
        )
        .replace(
            "// @plant-motion",
            section(plants, "if model>=90. && model<=97.", "o.world=p;")?,
        );
    let effects = include_str!("../../../src/effects.wgsl");
    let court = include_str!("../../../src/court.wgsl");
    let quay = include_str!("../../../src/crosswind.wgsl");
    // Positions are expanded once at upload. Keep the arena's original
    // vertex animation, light survey, tile prints and surface finishes.
    source.push_str(&[
        section(quay, "struct QuayOut", "fn qShort")?,
        "@vertex fn qv(@location(0) point:vec3f,@location(1) finish:u32,@location(2) paint:u32,
           @location(3) at:vec4f,@location(4) scale:vec4f,@location(5) params:vec3f,@location(6) hull:u32)->QuayOut {
           let k=finish&255u; let time=sceneTime(); var p=point;",
        section(quay,"let local=p;","let placed=quayPlace(")?,
        // Match the non-Studio quayPlace with the VR instance attributes.
        "p=vec3f(rotate(p.xy,at.w),p.z)*scale.x+at.xyz;
         return QuayOut(project(p-view.eye.xyz,1.),p,local,unpack(f32(paint)),finish);}
         fn quayQuality()->vec2f{return vec2f(view.options.z,view.head[3].w);}",
        section(quay,"fn quaySun","@fragment fn porcelain")?,
        "@fragment fn qf(o:QuayOut)->@location(0) vec4f {
          let c=quayPaint(o).rgb;
          let radius=f32(o.kind>>8u)/16.;
          if radius>0. && distance(o.world,view.eye.xyz+toWorld(view.head[3].xyz))<radius*.72 {discard;}
          return displayInk(o.world,c);
        }",
    ].join("\n").replace("t.at.","at.")
       .replace("game.clock.x","sceneTime()").replace("game.quality.x","quayQuality().x")
       .replace("game.quality.w","quayQuality().y").replace("surface_sampler","linear_sampler"));
    let shared = [
        section(ink, "const SPARK_JOINT", "struct Frame")?,
        section(effects, "fn eclipse(", "@fragment fn sky")?,
        "fn skyPaint(ray:vec3f)->vec3f {",
        section(
            effects,
            "let h=clamp(ray.z",
            "return vec4f(printColor(color)",
        )?,
        "return printColor(color);}",
        section(court, "fn courtSky(", "fn inCourt(")?,
        section(ink, "fn arrival(", "// Interleaved gradient")?,
        section(
            include_str!("../../../src/abilities.wgsl"),
            "fn gearPaint(",
            "fn powerPlate(",
        )?,
        section(ink, "struct Painted", "fn rotate(")?,
        include_str!("../../../src/basin.wgsl"),
        include_str!("../../../src/meridian.wgsl"),
        include_str!("../../../src/reef.wgsl"),
        section(
            include_str!("../../../src/light.wgsl"),
            "fn daylight(",
            "// A tile is four",
        )?,
        section(
            include_str!("../../../src/water.wgsl"),
            "fn playerWake(",
            "fn poolSurface(",
        )?,
        section(include_str!("../../../src/water.wgsl"), "fn weirWater(", "")?,
        section(court, "fn courtFloor(", "")?,
        section(plants, "fn leafColor(", "")?,
        section(ink, "fn printColor(", "@fragment fn shadow")?,
        section(ink, "fn fog(", "// Keep the whole opaque")?,
        section(ink, "fn waterAndMarks(", "")?,
        &wrapper,
    ]
    .join("\n");
    let mut shader = String::new();
    for line in shared.lines() {
        if line.starts_with("@group") {
            continue;
        }
        // Avoid uncorrelated screen-space grain and ray jitter in the two eyes.
        if line.trim_start().starts_with("let jitter=fract(") {
            shader.push_str("let jitter=.5;");
        } else if line.contains("let grain=hash(o.clip.xy)") {
            shader.push_str("let grain=0.;");
        } else {
            shader.push_str(line);
        }
        shader.push('\n');
    }
    source.push_str(
        &shader
            .replace("Painted", "Scenery")
            .replace(
                "@fragment fn paintSurvey(o:Scenery)->@location(0)",
                "fn surveyPaint(o:Scenery)->",
            )
            .replace("surface_sampler", "linear_sampler")
            .replace("wrap_sampler", "linear_sampler")
            .replace("game.clock.x", "sceneTime()")
            .replace("game.lens.z*exact_globals.viewport.y", "pixelScale()")
            .replace("game.quality.x", "view.options.z")
            // Close surface strokes follow the ink setting independently of shadows.
            .replace("game.quality.w", "view.head[3].w")
            .replace("game.lens.x", "eye().z")
            .replace("game.condition.y", "view.scene.y")
            .replace("game.status.w", "view.scene.z")
            .replace("game.eye.y", "eye().y")
            .replace("game.reserved.w", "view.encounter.w")
            .replace("game.reserved.z", "view.encounter.z")
            .replace("game.action.z", "arrivalAge()")
            .replace("game.quality.y", "view.options.y")
            .replace("game.lens.w", "view.gun[3].w")
            .replace("game.clock.y", "view.encounter.x")
            .replace("floor(game.clock.w/64.)", "view.encounter.y")
            .replace("game.condition.w", "0.")
            .replace("game.drive", "momentum()")
            // The desktop rig uses camera-space centimetres. In stereo the
            // light is world-space and charge lines follow the held mesh.
            .replace("if id>0. && dot(pos,n)", "if id>0. && dot(pos-eye(),n)")
            .replace(
                "let view=normalize(-pos);",
                "let view=normalize(eye()-pos);",
            )
            .replace(
                "dot(pos,vec3f(.004,.008,.006))",
                "dot(o.local,vec3f(.004,.008,.006))",
            )
            .replace("game.field", "view.field")
            .replace("game.titan", "view.titan")
            .replace(
                "groundField(o,rgb)",
                "groundField(Painted(o.world,o.local,vec3f(0.)),rgb)",
            )
            .replace(
                "fieldLight(o,rgb)",
                "fieldLight(Painted(o.world,o.local,vec3f(0.)),rgb)",
            )
            .replace("noise(flow", "filtered(flow"),
    );
    Ok(())
}
