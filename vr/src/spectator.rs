//! Recordable PC view. The desktop consumes the latest completed simulation
//! state. It never ticks gameplay, submits XR layers or waits on the XR queue.
mod target;
mod window;
use super::{combat::Combat, draw, effects, player::View, settings::Menu, Basin, Result, BUNDLE};
use exact_game_core::math::{Pose, Quat, Vec3};
use exact_gpu_device::*;
use exact_gpu_vulkan::VulkanDevice;
use host::{input::XrInput, EyeCamera, StereoFrame};
use rogue_shooter_exact::motion::Motion;
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

pub(super) const SIZE: [u32; 2] = [2560, 1440];
const PERIOD: Duration = Duration::from_nanos(16_666_667);

#[derive(Default)]
struct Stabilizer {
    previous: Option<(Pose, i64, u64, u32)>,
}
impl Stabilizer {
    fn sample(&mut self, head: Pose, time: i64, epoch: u64, recenters: u32) -> Pose {
        let mut pose = head;
        if let Some((prev, last, focus, origin)) = self.previous {
            let dt = time.saturating_sub(last);
            if (1..=100_000_000).contains(&dt) && focus == epoch && origin == recenters {
                // Suppress small twitches. Follow deliberate turns more quickly.
                let angle = (1. - prev.rotation.dot(head.rotation).abs()).clamp(0., 0.02);
                let rate = 13. + angle * 1300.;
                pose = Pose::between(prev, head, 1. - (-rate * dt as f32 * 1e-9).exp(), false);
            }
        }
        self.previous = Some((pose, time, epoch, recenters));
        pose
    }
}

pub(super) struct Snapshot {
    input: XrInput,
    epoch: u64,
    nanos: i64,
    time: f32,
    tick: u32,
    body: Motion,
    view: View,
    combat: Combat,
    menu: Menu,
    key: ShaderKey,
}
impl Snapshot {
    pub fn capture(basin: &Basin, pair: &StereoFrame) -> Self {
        let (view, time) = basin
            .last_view
            .expect("capture after stereo frame; fix: draw the stereo pair first");
        Self {
            input: pair.input,
            epoch: pair.focus_epoch,
            nanos: pair.time.as_nanos(),
            time,
            tick: basin.player.tick,
            body: basin.player.body,
            view,
            combat: basin.player.display_combat().into_owned(),
            menu: basin.menu.clone(),
            key: basin.key,
        }
    }
}

pub(super) struct Renderer {
    scene: draw::Scene,
    // Drop the borrowed image before its device, including on early return.
    target: target::Target,
    gpu: VulkanDevice,
    id: u64,
    camera: Stabilizer,
}
impl Renderer {
    pub fn new(validate: bool, output: [u32; 2]) -> Result<Self> {
        let mut gpu = if validate {
            VulkanDevice::with_validation(Default::default())?
        } else {
            VulkanDevice::new(Default::default())?
        };
        gpu.register_manifest(BUNDLE)?;
        Ok(Self {
            scene: draw::Scene::new(),
            // SAFETY: the device stays on this worker and outlives target.
            target: unsafe { target::Target::new(&gpu, output)? },
            gpu,
            id: 0,
            camera: Stabilizer::default(),
        })
    }
    pub fn render(&mut self, mut shot: Snapshot, output: [u32; 2]) -> Result<&[u8]> {
        // Keep the scene at 1440p. Exact's linear presentation sampler fits
        // it to the client pixels in the existing GPU pass, before readback.
        if self.target.size != output {
            // SAFETY: the device stays on this worker and outlives every
            // target. Each successful render drains its borrowed image.
            self.target = unsafe { target::Target::new(&self.gpu, output)? };
        }
        let p = shot.input.head;
        let mut pose = self.camera.sample(
            Pose {
                translation: p.position,
                rotation: p.rotation,
                ..Pose::IDENTITY
            },
            shot.nanos,
            shot.epoch,
            shot.input.recenters,
        );
        // Slightly lower framing keeps the weapon and launcher in the shot.
        // Keep the Build and Settings panels centered.
        if shot.view.board.is_none() && !shot.menu.open {
            pose.rotation = pose.rotation * Quat::from_axis_angle(Vec3::X, -0.095);
        }
        let y = 0.80;
        let x = y * SIZE[0] as f32 / SIZE[1] as f32;
        let camera = EyeCamera::frustum(pose, [-x, x, -y, y], 0.045, SIZE)
            .ok_or("invalid spectator pose; fix: check the tracked head and frustum")?;
        shot.input.head.position = pose.translation;
        shot.input.head.rotation = pose.rotation;
        let p = shot.input.head;
        let head = [p.right(), p.up(), p.forward(), p.position].map(|v| [v.x, v.y, v.z, 0.]);
        self.scene.populate(
            shot.combat.practice.as_ref().map(|p| &p.live),
            shot.tick,
            &shot.body,
            shot.view.origin,
            &[camera; 2],
            shot.menu.quality.0[1],
            shot.time,
        );
        let mut combat = shot.combat.paint();
        let paused = shot.menu.open || shot.view.board.is_some();
        if paused {
            combat.data[..16].fill(0);
        }
        self.scene.fx = effects::instances(
            &shot.combat,
            &combat,
            &shot.view,
            &shot.input,
            shot.menu.open,
            &self.scene.shadows,
        );
        // A settings edit may fall between desktop frames.
        shot.menu.dirty = shot.menu.open;
        let first = self.id == 0;
        let frame = draw::frame(
            &self.scene,
            shot.key,
            camera,
            &shot.view,
            (&shot.combat, &combat.data),
            &shot.menu,
            head,
            0., // The movement vignette is only for the headset.
            shot.time,
            first,
            false,
            0,
        );
        if first {
            self.scene.uploaded();
        }
        self.id += 1;
        let pixels = self
            .target
            .render(&mut self.gpu, SubmissionId(self.id), &frame)?;
        for reply in self.gpu.poll() {
            match reply.body {
                ReplyBody::Refused(r) => return Err(r.reason.into()),
                ReplyBody::Fault { reason, .. } => return Err(reason.into()),
                _ => {}
            }
        }
        Ok(pixels)
    }
    pub fn close(self) -> Result<()> {
        drop(self.target);
        let messages = self.gpu.close_with_validation_messages()?;
        if !messages.is_empty() {
            return Err(
                format!("{messages:?}; fix: resolve spectator Vulkan validation messages").into(),
            );
        }
        Ok(())
    }
}

#[derive(Default)]
struct Feed {
    latest: Mutex<Option<Snapshot>>,
    stop: AtomicBool,
    minimized: AtomicBool,
    presented: AtomicU64,
}

fn run(feed: &Feed) -> Result<()> {
    let mut window = window::Window::new()?;
    let mut renderer = Renderer::new(
        std::env::var_os("EXACT_VK_VALIDATE").is_some(),
        window.output_size(),
    )?;
    let mut next = Instant::now();
    while !feed.stop.load(Ordering::Relaxed) && window.pump() {
        let minimized = window.minimized();
        feed.minimized.store(minimized, Ordering::Relaxed);
        let now = Instant::now();
        if minimized || now < next {
            thread::sleep(if minimized {
                Duration::from_millis(30)
            } else {
                next - now
            });
            continue;
        }
        let shot = feed.latest.lock().unwrap().take();
        let Some(shot) = shot else {
            thread::park_timeout(PERIOD);
            continue;
        };
        // Keep a steady 60 Hz clock through normal timer jitter. After a
        // stall, resume with the newest frame instead of trying to catch up.
        next = (next + PERIOD).max(now + PERIOD - Duration::from_millis(1));
        let size = window.output_size();
        if window.show(renderer.render(shot, size)?, size)? {
            feed.presented.fetch_add(1, Ordering::Relaxed);
        }
    }
    renderer.close()
}

struct Worker {
    feed: Arc<Feed>,
    handle: thread::JoinHandle<()>,
}
impl Worker {
    fn stop(&self) {
        self.feed.stop.store(true, Ordering::Relaxed);
        self.handle.thread().unpark();
    }
}

#[derive(Default)]
pub(super) struct Output(Option<Worker>);
impl Output {
    pub fn presented(&self) -> u64 {
        self.0
            .as_ref()
            .map_or(0, |worker| worker.feed.presented.load(Ordering::Relaxed))
    }
    pub fn update(&mut self, basin: &mut Basin, pair: &StereoFrame) {
        if self.0.as_ref().is_some_and(|w| w.handle.is_finished()) {
            let w = self.0.take().unwrap();
            if !w.feed.stop.load(Ordering::Relaxed) {
                basin.menu.close_spectator();
            }
            let _ = w.handle.join();
        }
        if !basin.menu.spectator_enabled() {
            if let Some(w) = &self.0 {
                w.stop();
            }
            return;
        }
        if !pair.focused || !pair.input.head_tracked {
            return;
        }
        if self.0.is_none() {
            let feed = Arc::<Feed>::default();
            let shared = feed.clone();
            let worker = thread::Builder::new().name("overslop-spectator".into()).spawn(move || {
                if let Err(e) = run(&shared) {
                    eprintln!("Spectator stopped ({e}); fix: check Windows graphics and re-enable Spectator");
                }
            });
            match worker {
                Ok(handle) => self.0 = Some(Worker { feed, handle }),
                Err(e) => {
                    eprintln!("Spectator thread failed ({e}); fix: free resources and re-enable Spectator");
                    basin.menu.close_spectator();
                    return;
                }
            }
        }
        let worker = self.0.as_ref().unwrap();
        if !worker.feed.minimized.load(Ordering::Relaxed) {
            if let Ok(mut latest) = worker.feed.latest.try_lock() {
                *latest = Some(Snapshot::capture(basin, pair));
                worker.handle.thread().unpark();
            }
        }
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        if let Some(worker) = self.0.take() {
            worker.stop();
            let _ = worker.handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtering_is_time_based_and_resets_on_recenter_and_focus() {
        let start = Pose::IDENTITY;
        let end = Pose {
            translation: Vec3::X * 0.08,
            rotation: Quat::from_axis_angle(Vec3::Y, 0.04),
            ..Pose::IDENTITY
        };
        let mut f = Stabilizer::default();
        f.sample(start, 0, 1, 0);
        let mid = f.sample(end, 16_666_667, 1, 0);
        assert!(mid.translation.x > 0. && mid.translation.x < 0.08);
        assert!(mid.rotation.y > 0. && mid.rotation.y < end.rotation.y);
        assert_eq!(f.sample(start, 33_333_333, 1, 1), start);
        assert_eq!(f.sample(end, 50_000_000, 2, 1), end);
        assert_eq!(f.sample(start, 200_000_000, 2, 1), start);
    }
}
