//! One set of cues per stereo frame, even when several simulation ticks run.
#[derive(Default)]
pub struct Feedback {
    pub left_handed: bool,
    pub sounds: Vec<Sound>,
    pub pulses: [Option<Pulse>; 2],
}
#[derive(Clone, Copy)]
pub struct Sound {
    pub name: &'static str,
    pub at: Option<[f32; 3]>,
    pub gain: f32,
    pub pitch: f32,
}
#[derive(Clone, Copy)]
pub struct Pulse {
    pub strength: f32,
    pub ms: u32,
}
use host::input::XrInput;
use rogue_shooter_exact::motion::Motion;
impl Feedback {
    pub fn clear(&mut self) {
        self.sounds.clear();
        self.pulses = [None; 2];
    }
    pub fn play(&mut self, name: &'static str, at: Option<[f32; 3]>, gain: f32, pitch: f32) {
        // One cue per category in a volley, including multi-target Arc kills.
        if !self.sounds.iter().any(|s| s.name == name) {
            self.sounds.push(Sound {
                name,
                at,
                gain,
                pitch,
            });
        }
    }
    // Route combat cues to the held device. Button and menu cues stay physical.
    pub fn equipment(&mut self, role: usize, strength: f32, ms: u32) {
        self.pulse(role ^ usize::from(self.left_handed), strength, ms);
    }
    pub fn pulse(&mut self, hand: usize, strength: f32, ms: u32) {
        // OpenXR replaces a running pulse. Preserve the stronger event when
        // firing and taking damage land in the same stereo submission.
        if self.pulses[hand].is_none_or(|p| strength >= p.strength) {
            self.pulses[hand] = Some(Pulse { strength, ms });
        }
    }
    pub fn vibrate(&self, input: &XrInput, level: u8, mut send: impl FnMut(&str)) {
        if level == 0 || !input.head_tracked {
            return;
        }
        for (i, h) in input.hands.iter().enumerate() {
            let Some(p) = self.pulses[i] else { continue };
            if h.active && h.tracked {
                let hand = ["left", "right"][i];
                let amplitude = p.strength * f32::from(level) / 4.;
                let seconds = p.ms as f32 / 1000.;
                send(&format!(
                    r#"{{"xr":{{"hand":"{hand}","amplitude":{amplitude:.3},"seconds":{seconds:.3}}}}}"#
                ));
            }
        }
    }
    pub fn movement(&mut self, before: Motion, body: Motion, stride: &mut f32, tick: u32) {
        if body.wet && !before.wet {
            self.play("splash", None, 0.72, 1.);
        } else if !body.grounded
            && body.tether.is_none()
            && body.vz > 6.
            && body.vz < 10.
            && (before.grounded || body.vz > before.vz + 1. || before.tether.is_some())
        {
            self.play("jump", None, 0.65, 1.);
        } else if body.grounded && !before.grounded && before.vz < -4. {
            self.play("land", None, 0.62, 1.);
        }
        if body.grounded || body.wet {
            *stride += (body.x - before.x).hypot(body.y - before.y);
            if *stride >= 0.93 {
                *stride -= 0.93;
                let variation = (tick.wrapping_mul(0x9e37_79b9) >> 24) as f32 / 2048. - 0.0625;
                if body.wet {
                    self.play("splash", None, 0.44, 1.26 + variation);
                } else {
                    self.play("step", None, 0.44, 0.94 + variation);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pulse_strength_tracking_and_priority() {
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for hand in &mut input.hands {
            hand.tracked = true;
            hand.active = true;
        }
        let mut cues = Feedback::default();
        cues.pulse(1, 0.76, 36);
        cues.pulse(1, 0.20, 20);
        cues.pulse(0, 0.39, 46);
        let requests = |input: &XrInput, level| {
            let mut sent = Vec::new();
            cues.vibrate(input, level, |s| sent.push(s.to_owned()));
            sent
        };
        assert_eq!(
            requests(&input, 2),
            [
                r#"{"xr":{"hand":"left","amplitude":0.195,"seconds":0.046}}"#,
                r#"{"xr":{"hand":"right","amplitude":0.380,"seconds":0.036}}"#
            ]
        );
        assert!(requests(&input, 0).is_empty());
        input.hands[1].tracked = false;
        assert_eq!(requests(&input, 4).len(), 1);
        input.head_tracked = false;
        assert!(requests(&input, 4).is_empty());
    }
    #[test]
    fn ground_water_and_stationary_motion() {
        let mut cues = Feedback::default();
        let a = Motion::default();
        let mut b = a;
        b.grounded = true;
        let mut stride = 0.;
        cues.movement(a, b, &mut stride, 1);
        assert!(cues.sounds.is_empty());
        b.x += 0.95;
        cues.movement(a, b, &mut stride, 2);
        assert_eq!(cues.sounds[0].name, "step");
        cues.clear();
        b.wet = true;
        cues.movement(a, b, &mut stride, 3);
        assert_eq!(cues.sounds.len(), 1);
        assert_eq!(cues.sounds[0].name, "splash");
    }
}
