#[path = "../../src/layout.rs"]
mod layout;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let validator = exact_gpu_bake::SpirvValidator::open(
        std::env::var_os("SPIRV_VAL").unwrap_or_else(|| "spirv-val".into()),
    )?;
    // Share the game's distance-field lettering, illustrated cards and inks.
    // The terrain chart is a separate renderer and is never part of Build.
    let hud = include_str!("../../../src/effects.wgsl");
    let range = |start: &str, end: &str| -> Result<&str, String> {
        let from = hud.find(start).ok_or_else(|| {
            format!("missing {start}; fix: update the shared HUD shader sections")
        })?;
        let until = hud[from..]
            .find(end)
            .ok_or_else(|| format!("missing {end}; fix: update the shared HUD shader sections"))?;
        Ok(&hud[from..from + until])
    };
    let mut source = String::from(concat!(
        include_str!("../../src/basin.wgsl"),
        "\n",
        include_str!("../../src/materials.wgsl"),
        "\n",
        include_str!("../../../src/particles.wgsl"),
        "\n",
        include_str!("../../../src/atmosphere.wgsl"),
        "\n",
        include_str!("../../src/effects.wgsl")
    ));
    source.push_str(range("struct Overlay", "@vertex fn sprite")?);
    source.push_str(range("fn inkCoverage", "@fragment fn hud")?);
    source.push_str(range("fn glyphDistance", "if k==128u")?);
    source.push_str(
        &hud[hud
            .find("if k>=10u")
            .ok_or("missing shop paint; fix: check shared printLabel")?..],
    );
    // The stereo vertex path supplies the same plate coordinates and parameters.
    let abilities = include_str!("../../../src/abilities.wgsl");
    let creatures = include_str!("../../../src/creatures.wgsl");
    for section in [
        include_str!("../../../src/titan.wgsl"),
        &creatures[creatures
            .find("fn breach(")
            .ok_or("missing titan art; fix: check creatures.wgsl")?..],
        &abilities[abilities
            .find("fn powerPaint(")
            .ok_or("missing power art; fix: check abilities.wgsl")?..],
    ] {
        source.push_str(
            &section
                .replace("game.clock.x", "view.options.x")
                .replace("game.", "view."),
        );
    }
    let shader = exact_gpu_bake::bake_vulkan(&source, &[&layout::vertices()], &validator)?;
    let path = std::env::args_os()
        .nth(1)
        .expect("fix: provide output path");
    std::fs::write(path, exact_gpu_manifest::encode_vulkan_manifest(&[shader])?)?;
    Ok(())
}
