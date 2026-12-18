mod combat;
mod draw;
mod inspect;
mod layout;
mod player;
use exact_gpu_device::*;
use host::StereoFrame;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const BUNDLE: &[u8] = include_bytes!(env!("BASIN_SHADER"));

struct Basin {
    scene: draw::Scene,
    key: ShaderKey,
    player: player::Player,
    first: bool,
}
impl Basin {
    fn new() -> Result<Self> {
        let player = player::Player::default();
        let body = player.body;
        let spawn = [body.x, body.y, body.eye()];
        let shaders = exact_gpu_manifest::decode_vulkan_manifest(BUNDLE)?;
        Ok(Self {
            scene: draw::Scene::new(spawn),
            key: shaders[0].reflection.key,
            player,
            first: true,
        })
    }
    fn frames(&mut self, pair: &StereoFrame, readback: bool) -> Result<[Frame; 2]> {
        let view = self.player.update(
            &pair.input,
            pair.focused,
            pair.focus_epoch,
            pair.time.as_nanos(),
        );
        let cameras = pair.cameras(0.045)?;
        let combat = self.player.combat.paint();
        let frames = std::array::from_fn(|i| {
            draw::frame(
                &self.scene,
                self.key,
                cameras[i],
                &view,
                (&self.player.combat, &combat),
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
