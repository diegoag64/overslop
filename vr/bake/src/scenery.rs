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
