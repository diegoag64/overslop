mod draw;
mod inspect;
mod layout;
use exact_gpu_device::*;
use host::StereoFrame;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const BUNDLE: &[u8] = include_bytes!(env!("BASIN_SHADER"));

struct Basin {
    scene: draw::Scene,
    key: ShaderKey,
    spawn: [f32; 3],
    anchor: Option<(u32, [f32; 3])>,
    first: bool,
}
impl Basin {
    fn new() -> Result<Self> {
        let body = rogue_shooter_exact::motion::Motion::default();
        let spawn = [body.x, body.y, body.eye()];
        let shaders = exact_gpu_manifest::decode_vulkan_manifest(BUNDLE)?;
        Ok(Self {
            scene: draw::Scene::new(spawn),
            key: shaders[0].reflection.key,
            spawn,
            anchor: None,
            first: true,
        })
    }
    fn frames(&mut self, pair: &StereoFrame, readback: bool) -> Result<[Frame; 2]> {
        let input = &pair.input;
        if input.head_tracked && self.anchor.map(|a| a.0) != Some(input.recenters) {
            let p = input.head.position;
            let [x, y, z] = self.spawn;
            self.anchor = Some((input.recenters, [x - p.x, y + p.z, z - p.y]));
        }
        let origin = self.anchor.map_or(self.spawn, |a| a.1);
        let cameras = pair.cameras(0.045)?;
        let frames = std::array::from_fn(|i| {
            draw::frame(
                &self.scene,
                self.key,
                cameras[i],
                origin,
                self.first,
                readback,
                i as u32,
            )
        });
        self.first = false;
        Ok(frames)
    }
}

fn main() -> Result<()> {
    let mut basin = Basin::new()?;
    match std::env::args().nth(1).as_deref() {
        Some("--inspect") => inspect::run(&mut basin),
        Some("--pcvr") => {
            let loader = std::env::current_exe()?.with_file_name("openxr_loader.dll");
            // SAFETY: run.mjs stages the checksum-verified Khronos loader next to this binary.
            let mut headset =
                unsafe { host::windows::open(&loader, "OVERSLOP VR", Default::default(), false) }?;
            headset.register_manifest(BUNDLE)?;
            headset.run_stereo(|pair| {
                for reply in &pair.replies {
                    match &reply.body {
                        ReplyBody::Refused(r) => return Err(r.reason.clone().into()),
                        ReplyBody::Fault { reason, .. } => return Err(reason.clone().into()),
                        _ => {}
                    }
                }
                Ok(Some(basin.frames(&pair, false)?))
            })?;
            Ok(())
        }
        _ => Err("choose a mode; fix: run bun vr/run.mjs inspect or bun vr/run.mjs pcvr".into()),
    }
}
