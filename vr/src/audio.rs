//! PCVR stereo output. The render thread publishes one listener and a bounded
//! batch per pair. Device startup and recovery stay outside the XR render loop.
use super::feedback::Sound;
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SizedSample,
};
use std::sync::{
    atomic::{AtomicBool, Ordering::Relaxed},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Default)]
pub struct Listener {
    pub head: [f32; 3],
    pub right: [f32; 3],
    pub effects: f32,
    pub score: [f32; 3],
    pub down: bool,
    pub menu: bool,
}
impl Listener {
    // A near-field floor keeps the held gun audible in both ears.
    fn gains(self, s: Sound) -> [f32; 2] {
        let Some(at) = s.at else { return [s.gain; 2] };
        let [x, y, z] = std::array::from_fn(|i| at[i] - self.head[i]);
        let d = x.hypot(y).hypot(z);
        let side = x * self.right[0] + y * self.right[1] + z * self.right[2];
        let pan = (side / d.max(0.8)).clamp(-1., 1.) * 0.82;
        let level = s.gain / (1. + (d - 2.).max(0.) * 0.031);
        [(1. - pan).sqrt() * level, (1. + pan).sqrt() * level]
    }
}
#[derive(Default)]
struct Inbox {
    listener: Option<Listener>,
    pending: Vec<(Instant, Sound)>,
    reset: bool,
    last: Option<Instant>,
}
impl Inbox {
    fn publish(&mut self, listener: Option<Listener>, sounds: &[Sound]) {
        if listener.is_none()
            // Wave starts reset old voices. A spatial discharge uses the
            // same clip and must leave the shot and KO audible.
            || sounds.iter().any(|s| s.name == "deploy" && s.at.is_none())
            || listener.map(|l| l.menu) != self.listener.map(|l| l.menu)
        {
            self.pending.clear();
            self.reset = true;
        }
        self.listener = listener;
        if listener.is_some() {
            let now = Instant::now();
            if self
                .last
                .is_some_and(|t| now.duration_since(t) > Duration::from_millis(100))
            {
                self.pending.clear();
                self.reset = true;
            }
            self.last = Some(now);
            self.pending
                .retain(|(when, _)| now.duration_since(*when) < Duration::from_millis(100));
            for &s in sounds {
                if self.pending.len() == 32 {
                    break;
                }
                self.pending.push((now, s));
            }
        }
    }
}
struct Clip {
    name: &'static str,
    rate: u32,
    stereo: bool,
    data: Arc<[i16]>,
}
impl Clip {
    fn len(&self) -> usize {
        self.data.len() / (1 + usize::from(self.stereo))
    }
    fn sample(&self, position: f64, repeat: bool) -> [f32; 2] {
        let n = position as usize;
        let k = position.fract() as f32;
        let channels = 1 + usize::from(self.stereo);
        let next = if n + 1 < self.len() {
            n + 1
        } else if repeat {
            0
        } else {
            n
        };
        let channel = |ch: usize| {
            let a = self.data[n * channels + ch] as f32;
            let b = self.data[next * channels + ch] as f32;
            (a + (b - a) * k) / 32768.
        };
        [channel(0), channel(channels - 1)]
    }
}
fn bank() -> Arc<[Clip]> {
    rogue_shooter_exact::audio::samples()
        .map(|(name, s)| Clip {
            name,
            rate: s.rate,
            stereo: s.stereo,
            data: s.data,
        })
        .collect()
}
#[derive(Clone, Copy)]
struct Voice {
    clip: usize,
    sound: Sound,
    cursor: f64,
    step: f64,
    gains: [f32; 2],
    target: [f32; 2],
}
struct Mixer {
    clips: Arc<[Clip]>,
    rate: u32,
    loops: [usize; 4],
    phases: [f64; 4],
    gains: [f32; 4],
    voices: [Option<Voice>; 24],
    listener: Option<Listener>,
    fx: f32,
}
impl Mixer {
    fn new(clips: Arc<[Clip]>, rate: u32) -> Self {
        let loops = ["ambient", "score.rhythm", "score.motion", "score.crown"]
            .map(|name| clips.iter().position(|c| c.name == name).unwrap());
        Self {
            clips,
            rate,
            loops,
            phases: [0.; 4],
            gains: [0.; 4],
            voices: [None; 24],
            listener: None,
            fx: 0.,
        }
    }
    fn receive(&mut self, inbox: &mut Inbox) {
        if inbox.reset {
            self.voices.fill(None);
            inbox.reset = false;
        }
        self.listener = inbox.listener;
        let Some(scene) = self.listener else {
            self.gains = [0.; 4];
            self.fx = 0.;
            return;
        };
        let now = Instant::now();
        for (when, sound) in inbox.pending.drain(..) {
            if now.duration_since(when) >= Duration::from_millis(100) {
                continue;
            }
            let Some(clip) = self.clips.iter().position(|c| c.name == sound.name) else {
                continue;
            };
            let step =
                f64::from(sound.pitch) * f64::from(self.clips[clip].rate) / f64::from(self.rate);
            let i = self
                .voices
                .iter()
                .position(Option::is_none)
                .unwrap_or_else(|| {
                    self.voices.rotate_left(1);
                    self.voices.len() - 1
                });
            self.voices[i] = Some(Voice {
                clip,
                sound,
                cursor: 0.,
                step,
                gains: scene.gains(sound),
                target: scene.gains(sound),
            });
        }
        for v in self.voices.iter_mut().flatten() {
            v.target = scene.gains(v.sound);
        }
    }
    fn render<T: SizedSample + FromSample<f32>>(&mut self, out: &mut [T], channels: usize) {
        let Some(scene) = self.listener else {
            out.fill(T::from_sample(0.));
            return;
        };
        let [rhythm, motion, crown] = scene.score;
        let targets = [
            if scene.down || scene.menu {
                0.
            } else {
                scene.effects * 0.64
            },
            rhythm,
            motion,
            crown,
        ];
        let smooth = 1. / (0.018 * self.rate as f32);
        for frame in out.chunks_exact_mut(channels) {
            let mut lr = [0.; 2];
            self.fx += (scene.effects - self.fx) * smooth;
            for slot in &mut self.voices {
                let Some(v) = slot else { continue };
                let clip = &self.clips[v.clip];
                let s = clip.sample(v.cursor, false);
                for ch in 0..2 {
                    // Ease sudden changes in direction, especially on snap turns.
                    v.gains[ch] += (v.target[ch] - v.gains[ch]) * (smooth * 5.);
                    lr[ch] += s[ch] * v.gains[ch] * self.fx;
                }
                v.cursor += v.step;
                if v.cursor >= clip.len() as f64 {
                    *slot = None;
                }
            }
            for (i, &target) in targets.iter().enumerate() {
                let clip = &self.clips[self.loops[i]];
                self.gains[i] += (target - self.gains[i]) * smooth;
                let p = &mut self.phases[i];
                let s = clip.sample(*p, true);
                for ch in 0..2 {
                    lr[ch] += s[ch] * self.gains[i];
                }
                *p += f64::from(clip.rate) / f64::from(self.rate);
                if *p >= clip.len() as f64 {
                    *p -= clip.len() as f64;
                }
            }
            // Preserve quiet detail. Leave margin on simultaneous KO and hurt.
            for v in &mut lr {
                let x = *v * 0.81;
                *v = x / (1. + x * x).sqrt();
            }
            frame.fill(T::from_sample(0.));
            if channels == 1 {
                frame[0] = T::from_sample((lr[0] + lr[1]) * 0.5);
            } else {
                frame[0] = T::from_sample(lr[0]);
                frame[1] = T::from_sample(lr[1]);
            }
        }
    }
}

type Shared = Arc<Mutex<Inbox>>;
fn stream(queue: Shared, clips: Arc<[Clip]>, lost: Arc<AtomicBool>) -> super::Result<cpal::Stream> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no default output device")?;
    let config = device.default_output_config()?;
    let channels = usize::from(config.channels());
    let mixer = Mixer::new(clips, config.sample_rate());
    let error = move |e: cpal::Error| {
        if !matches!(
            e.kind(),
            cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied
        ) {
            lost.store(true, Relaxed);
        }
    };
    fn build<T: SizedSample + FromSample<f32>>(
        device: &cpal::Device,
        config: &cpal::SupportedStreamConfig,
        channels: usize,
        mut mixer: Mixer,
        queue: Shared,
        error: impl FnMut(cpal::Error) + Send + 'static,
    ) -> Result<cpal::Stream, cpal::Error> {
        device.build_output_stream(
            config.config(),
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
                if let Ok(mut state) = queue.try_lock() {
                    mixer.receive(&mut state);
                }
                mixer.render(out, channels);
            },
            error,
            None,
        )
    }
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config, channels, mixer, queue, error)?,
        cpal::SampleFormat::I16 => build::<i16>(&device, &config, channels, mixer, queue, error)?,
        other => return Err(format!("unsupported audio format {other}").into()),
    };
    stream.play()?;
    eprintln!(
        "PCVR audio: {} Hz, {channels} channels",
        config.sample_rate()
    );
    Ok(stream)
}

pub struct Output {
    queue: Shared,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Output {
    pub fn open() -> Self {
        let queue = Arc::new(Mutex::new(Inbox {
            pending: Vec::with_capacity(32),
            ..Default::default()
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let (worker, quit) = (queue.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            let clips = bank();
            let lost = Arc::new(AtomicBool::new(false));
            let mut active = None;
            let mut retry = Instant::now();
            let mut warned = false;
            while !quit.load(Relaxed) {
                let focused = worker.lock().unwrap().listener.is_some();
                if !focused || lost.swap(false, Relaxed) {
                    active = None;
                }
                if focused && active.is_none() && Instant::now() >= retry {
                    match stream(worker.clone(), clips.clone(), lost.clone()) {
                        Ok(s) => {
                            active = Some(s);
                            warned = false;
                        }
                        Err(e) => {
                            if !warned {
                                eprintln!("PCVR audio unavailable ({e}), retrying; fix: select a working Windows output for SteamVR");
                                warned = true;
                            }
                            retry = Instant::now() + Duration::from_secs(2);
                        }
                    }
                }
                std::thread::park_timeout(Duration::from_millis(100));
            }
        });
        Self {
            queue,
            stop,
            thread: Some(thread),
        }
    }
    pub fn publish(&self, listener: Option<Listener>, sounds: &[Sound]) {
        let mut state = self.queue.lock().unwrap();
        let transition = state.listener.is_some() != listener.is_some();
        state.publish(listener, sounds);
        if transition {
            self.thread.as_ref().unwrap().thread().unpark();
        }
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    // Explicit device probe. With no listener the callback writes silence.
    #[test]
    #[ignore = "requires a Windows audio endpoint"]
    fn silent_output_callback() {
        let queue = Arc::new(Mutex::new(Inbox {
            reset: true,
            ..Default::default()
        }));
        let lost = Arc::new(AtomicBool::new(false));
        let _stream = stream(queue.clone(), test_bank(), lost.clone()).unwrap();
        let start = Instant::now();
        while queue.lock().unwrap().reset && start.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            !queue.lock().unwrap().reset && !lost.load(Relaxed),
            "output did not request samples; fix: check the Windows default output"
        );
    }
    fn test_bank() -> Arc<[Clip]> {
        static BANK: std::sync::OnceLock<Arc<[Clip]>> = std::sync::OnceLock::new();
        BANK.get_or_init(bank).clone()
    }
    fn scene() -> Listener {
        Listener {
            right: [1., 0., 0.],
            effects: 1.,
            ..Default::default()
        }
    }
    fn shot(name: &'static str) -> Sound {
        Sound {
            name,
            at: Some([3., 0., 0.]),
            pitch: 1.,
            gain: 1.,
        }
    }
    #[test]
    fn authored_cues_are_audible_and_spatial_at_both_output_rates() {
        for rate in [44100, 48000] {
            for name in [
                "sidewinder",
                "arc",
                "shot",
                "solar",
                "void",
                "wildfire",
                "fang",
                "breacher",
                "sleeve",
                "grapple",
                "step",
                "jump",
                "land",
                "splash",
                "deploy",
                "overslop",
                "hurt",
                "fall",
                "incoming",
                "enemy",
                "win",
                "hit",
                "break",
            ]
            .into_iter()
            .chain(
                rogue_shooter_exact::audio::RELOADS
                    .into_iter()
                    .flatten()
                    .copied(),
            ) {
                let mut mixer = Mixer::new(test_bank(), rate);
                let mut bus = Inbox::default();
                bus.publish(Some(scene()), &[shot(name)]);
                mixer.receive(&mut bus);
                let mut pcm = vec![0f32; rate as usize / 2];
                mixer.render(&mut pcm, 2);
                let energy = |channel| {
                    pcm.as_chunks::<2>()
                        .0
                        .iter()
                        .map(|p| {
                            let v: f32 = p[channel];
                            v * v
                        })
                        .sum::<f32>()
                };
                assert!(
                    energy(1) > 0.001 && energy(1) > energy(0) * 1.5,
                    "missing rightward {name} at {rate}"
                );
                assert!(pcm.iter().all(|v| v.is_finite() && v.abs() < 1.));
            }
        }
    }
    #[test]
    fn turn_reverses_pan_and_focus_clears_queued_and_live_hits() {
        let mut bus = Inbox::default();
        let mut mixer = Mixer::new(test_bank(), 48000);
        let mut listener = scene();
        bus.publish(Some(listener), &[shot("arc")]);
        mixer.receive(&mut bus);
        let mut pcm = [0f32; 2048];
        mixer.render(&mut pcm, 2);
        assert!(pcm
            .as_chunks::<2>()
            .0
            .iter()
            .any(|p| p[1].abs() > 2. * p[0].abs()));
        listener.right = [-1., 0., 0.];
        bus.publish(Some(listener), &[]);
        mixer.receive(&mut bus);
        mixer.render(&mut pcm, 2);
        assert!(pcm
            .as_chunks::<2>()
            .0
            .iter()
            .any(|p| p[0].abs() > 2. * p[1].abs()));
        bus.publish(Some(listener), &[shot("hit")]);
        bus.publish(None, &[]);
        mixer.receive(&mut bus);
        mixer.render(&mut pcm, 2);
        assert!(pcm.iter().all(|&v| v == 0.));
        bus.publish(Some(listener), &[shot("win")]);
        bus.pending[0].0 -= Duration::from_secs(1);
        mixer.receive(&mut bus);
        assert!(mixer.voices.iter().all(Option::is_none));
    }
    #[test]
    fn music_loops_in_sync_and_effects_can_be_muted() {
        let mut bus = Inbox::default();
        let mut mixer = Mixer::new(test_bank(), 48000);
        let mut pcm = vec![0i16; 96000];
        bus.publish(Some(Listener::default()), &[shot("arc")]);
        mixer.receive(&mut bus);
        mixer.render(&mut pcm, 2);
        assert!(pcm.iter().all(|&v| v == 0));
        for i in 0..mixer.loops.len() {
            mixer.phases[i] = mixer.clips[mixer.loops[i]].len() as f64 - 1.;
        }
        bus.publish(
            Some(Listener {
                score: [0.21, 0.09, 0.095],
                ..Default::default()
            }),
            &[],
        );
        mixer.receive(&mut bus);
        mixer.render(&mut pcm, 2);
        assert!(pcm.iter().any(|&v| v.abs() > 30));
        assert_eq!(mixer.phases[1], mixer.phases[2]);
        assert_eq!(mixer.phases[1], mixer.phases[3]);
        assert!(pcm.as_chunks::<2>().0.iter().any(|p| p[0] != p[1]));
    }
}
