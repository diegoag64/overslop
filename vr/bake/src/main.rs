#[path = "../../src/layout.rs"]
mod layout;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let validator = exact_gpu_bake::SpirvValidator::open(
        std::env::var_os("SPIRV_VAL").unwrap_or_else(|| "spirv-val".into()),
    )?;
    let shader = exact_gpu_bake::bake_vulkan(
        concat!(
            include_str!("../../src/basin.wgsl"),
            "\n",
            include_str!("../../src/materials.wgsl"),
            "\n",
            include_str!("../../../src/particles.wgsl"),
            "\n",
            include_str!("../../../src/atmosphere.wgsl"),
            "\n",
            include_str!("../../src/effects.wgsl")
        ),
        &[&layout::vertices()],
        &validator,
    )?;
    let path = std::env::args_os()
        .nth(1)
        .expect("fix: provide output path");
    std::fs::write(path, exact_gpu_manifest::encode_vulkan_manifest(&[shader])?)?;
    Ok(())
}
