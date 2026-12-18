mod audio;
mod combat;
mod controls;
mod draw;
mod effects;
mod feedback;
mod inspect;
mod launcher;
mod layout;
mod player;
mod settings;
#[cfg(test)]
mod travel;
use exact_gpu_device::*;
use host::StereoFrame;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const BUNDLE: &[u8] = include_bytes!(env!("BASIN_SHADER"));

struct Basin {
    scene: draw::Scene,
    key: ShaderKey,
    player: player::Player,
    first: bool,
    menu: settings::Menu,
    start: Option<i64>,
    inspection_time: f32,
}
impl Basin {
    fn new() -> Result<Self> {
        let player = player::Player::default();
        let shaders = exact_gpu_manifest::decode_vulkan_manifest(BUNDLE)?;
        Ok(Self {
            scene: draw::Scene::new(),
            key: shaders[0].reflection.key,
            player,
            first: true,
            menu: settings::Menu::load(
                std::env::args().nth(1).as_deref() == Some("--pcvr"),
                std::env::args().nth(2),
            )?,
            start: None,
            inspection_time: 0.,
        })
    }
    fn frames(&mut self, pair: &StereoFrame, readback: bool) -> Result<[Frame; 2]> {
        let was_open = self.menu.open;
        let old_levels = self.menu.levels;
        self.menu.update(&pair.input, pair.focused);
        self.player.controls.bindings = self.menu.bindings;
        let now = pair.time.as_nanos();
        let elapsed = now - *self.start.get_or_insert(now);
        let tm = if readback {
            self.inspection_time
        } else {
            elapsed as f32 * 1e-9
        };
        let p = pair.input.head;
        let head = [p.right(), p.up(), p.forward(), p.position].map(|v| [v.x, v.y, v.z, 0.]);
        let view = self.player.update(
            &pair.input,
            pair.focused && !was_open && !self.menu.open,
            pair.focus_epoch,
            pair.time.as_nanos(),
        );
        if self.menu.open
            && pair.focused
            && pair.input.head_tracked
            && old_levels != self.menu.levels
        {
            if old_levels[0] != self.menu.levels[0] {
                self.player.feedback.play("hit", None, 0.62, 1.);
            }
            if old_levels[2] != self.menu.levels[2] {
                self.player.feedback.pulse(0, 0.65, 48);
            }
        }
        let cameras = pair.cameras(0.045)?;
        self.scene.populate(
            self.player.tick,
            &self.player.body,
            view.origin,
            &cameras,
            self.menu.quality.0[1],
            tm,
        );
        let mut combat = self.player.combat.paint();
        // Preview the actual colours even if the player opened the menu
        // mid-hit or after a defeat. The simulation stays untouched.
        if self.menu.open {
            combat.data[..16].fill(0);
        }
        self.scene.fx = effects::instances(
            &self.player.combat,
            &combat,
            &view,
            &pair.input,
            self.menu.open,
            &self.scene.shadows,
        );
        let frames = std::array::from_fn(|i| {
            draw::frame(
                &self.scene,
                self.key,
                cameras[i],
                &view,
                (&self.player.combat, &combat.data),
                &self.menu,
                head,
                tm,
                self.first,
                readback,
                i as u32,
            )
        });
        if self.first {
            self.scene.uploaded();
        }
        self.first = false;
        Ok(frames)
    }
}

fn main() -> Result<()> {
    let mut basin = Basin::new()?;
    match std::env::args().nth(1).as_deref() {
        Some("--inspect") => inspect::run(&mut basin),
        Some("--bench") => inspect::bench(&mut basin),
        Some("--pcvr") => {
            let loader = std::env::current_exe()?.with_file_name("openxr_loader.dll");
            // SAFETY: run.mjs stages the checksum-verified Khronos loader next to this binary.
            let mut headset =
                unsafe { host::windows::open(&loader, "OVERSLOP VR", Default::default(), false) }?;
            // The generic Frame profile combines X, Y and B into Secondary.
            headset.use_frame_x_for_secondary();
            let profiles = headset.frame_controllers();
            headset.register_manifest(BUNDLE)?;
            let output = audio::Output::open();
            headset.run_with_focus(
                |focused| {
                    if !focused {
                        output.publish(None, &[]);
                    }
                },
                |pair, haptic| {
                    for reply in &pair.replies {
                        match &reply.body {
                            ReplyBody::Refused(r) => return Err(r.reason.clone().into()),
                            ReplyBody::Fault { reason, .. } => return Err(reason.clone().into()),
                            _ => {}
                        }
                    }
                    basin.menu.frame = profiles
                        .as_ref()
                        .is_some_and(|p| p.active().contains(&true));
                    let frames = basin.frames(&pair, false)?;
                    if pair.focused && pair.input.head_tracked {
                        let feedback = &basin.player.feedback;
                        feedback.vibrate(&pair.input, basin.menu.levels[2], haptic);
                        output.publish(
                            Some(basin.player.listener(
                                &pair.input,
                                basin.menu.levels,
                                basin.menu.open,
                            )),
                            &feedback.sounds,
                        );
                    } else {
                        output.publish(None, &[]);
                    }
                    Ok(Some(frames))
                },
            )?;
            Ok(())
        }
        _ => Err("choose a mode; fix: run bun vr/run.mjs inspect or bun vr/run.mjs pcvr".into()),
    }
}
