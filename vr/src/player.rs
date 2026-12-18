use host::input::{XrButton, XrInput};
use rogue_shooter_exact::motion::{Control, Motion};

#[derive(Default)]
pub struct Player {
    pub feedback: super::feedback::Feedback,
    pub combat: super::combat::Combat,
    start_ready: bool,
    pub body: Motion,
    yaw: f32,
    anchor: Option<(u32, [f32; 3])>,
    last: Option<(u64, i64)>,
    remainder: i64,
    tick: u32,
    stride: f32,
    turn_ready: bool,
    walk_ready: bool,
    fire_ready: bool,
    swap_ready: bool,
    weapon: usize,
    flash_until: i64,
}
pub struct View {
    pub origin: [f32; 4],
    pub gun: [[f32; 4]; 4],
    pub weapon: Option<usize>,
    pub left: Option<[[f32; 4]; 4]>,
}

impl Player {
    pub fn listener(&self, input: &XrInput, levels: [u8; 3], menu: bool) -> super::audio::Listener {
        let anchor = self.anchor.map_or([0.; 3], |a| a.1);
        let [ox, oy, oz, _] = self.origin(anchor);
        let (s, c) = self.yaw.sin_cos();
        let p = input.head.position;
        let r = input.head.right();
        super::audio::Listener {
            head: [ox + c * p.x - s * p.z, oy - s * p.x - c * p.z, oz + p.y],
            right: [c * r.x - s * r.z, -s * r.x - c * r.z, r.y],
            effects: f32::from(levels[0]) * 0.25,
            music: f32::from(levels[1]) * 0.25,
            momentum: (self.body.fov * 8.).clamp(0., 1.),
            fighting: self.combat.active(),
            down: self.combat.started && self.combat.health == 0,
            menu,
        }
    }
    fn cancel(&mut self) {
        self.combat.cancel();
        self.start_ready = false;
        self.remainder = 0;
        self.body.vx = 0.;
        self.body.vy = 0.;
        self.turn_ready = false;
        self.walk_ready = false;
        self.fire_ready = false;
        self.swap_ready = false;
        self.flash_until = 0;
    }
    pub fn update(&mut self, input: &XrInput, focused: bool, epoch: u64, now: i64) -> View {
        self.feedback.clear();
        let p = input.head.position;
        let reset = input.head_tracked && self.anchor.map(|a| a.0) != Some(input.recenters);
        if reset {
            self.anchor = Some((input.recenters, [p.x, -p.z, p.y]));
        }
        let active = focused && input.head_tracked;
        let last = self.last.replace((epoch, now));
        let elapsed = match last {
            Some((e, t))
                if active && !reset && e == epoch && (0..=100_000_000).contains(&(now - t)) =>
            {
                now - t
            }
            _ => {
                self.cancel();
                0
            }
        };
        let [left, right] = input.hands;
        let tracked = active && right.active && right.tracked;
        let mut shoot = false;
        let mut anchor = self.anchor.map_or([0.; 3], |a| a.1);
        if tracked {
            let start = right.down(XrButton::Primary);
            if start && self.start_ready && !self.combat.active() {
                self.combat.start(&self.body);
                self.feedback.play("deploy", None, 0.7, 1.);
                self.feedback.pulse(0, 0.34, 55);
                self.feedback.pulse(1, 0.34, 55);
            }
            self.start_ready = !start;
            let x = right.stick.x;
            if x.abs() < 0.35 {
                self.turn_ready = true;
            }
            if self.turn_ready && x.abs() > 0.75 {
                let angle = x.signum() * std::f32::consts::FRAC_PI_6;
                // Counter-rotate the tracking origin around the current head,
                // so a snap turn does not orbit a player who is leaning.
                let (s, c) = angle.sin_cos();
                let dx = p.x - anchor[0];
                let dy = -p.z - anchor[1];
                anchor[0] = p.x - (c * dx - s * dy);
                anchor[1] = -p.z - (s * dx + c * dy);
                self.anchor = Some((input.recenters, anchor));
                self.yaw = (self.yaw + angle) % std::f32::consts::TAU;
                self.turn_ready = false;
            }
            let swap = right.down(XrButton::Secondary);
            let fire = right.down(XrButton::Trigger);
            if self.swap_ready && swap {
                self.weapon ^= 1;
                self.feedback.play(
                    if self.weapon == 1 {
                        "arc-ready"
                    } else {
                        "sidewinder-ready"
                    },
                    None,
                    0.68,
                    1.,
                );
                self.feedback.pulse(1, 0.30, 24);
                self.flash_until = 0;
            } else if self.fire_ready && fire {
                self.flash_until = now + 85_000_000;
                shoot = true;
            }
            self.swap_ready = !swap;
            self.fire_ready = !fire;
        } else {
            self.combat.cancel();
            self.start_ready = false;
            self.turn_ready = false;
            self.fire_ready = false;
            self.swap_ready = false;
            self.flash_until = 0;
        }
        let view = self.view(anchor, right, tracked, now);
        if shoot {
            self.combat.aim(&view);
        }
        if active {
            let stick = left.stick;
            let walking = left.active && left.tracked;
            let length = stick.x.hypot(stick.y);
            if !walking {
                self.walk_ready = false;
            } else if length < 0.18 {
                self.walk_ready = true;
            }
            let gain = if self.walk_ready && length > 0.18 {
                ((length.min(1.) - 0.18) / 0.82) * 0.45 / length
            } else {
                0.
            };
            let forward = input.head.forward();
            let yaw = self.yaw + forward.x.atan2(-forward.z);
            // Feed the original collision controller at 60 Hz even at 90/120 Hz.
            self.remainder += elapsed * 60;
            while self.remainder >= 1_000_000_000 {
                self.remainder -= 1_000_000_000;
                let (s, c) = self.yaw.sin_cos();
                let [ox, oy, oz, _] = view.origin;
                let head = [ox + c * p.x - s * p.z, oy - s * p.x - c * p.z, oz + p.y];
                let look = [
                    c * forward.x - s * forward.z,
                    -s * forward.x - c * forward.z,
                    forward.y,
                ];
                self.combat
                    .step_in_view(&self.body, head, look, &mut self.feedback);
                if !walking || (self.combat.started && self.combat.health == 0) {
                    self.body.vx = 0.;
                    self.body.vy = 0.;
                    continue;
                }
                self.tick = self.tick.wrapping_add(1);
                let before = self.body;
                self.body.step(Control {
                    tick: self.tick,
                    yaw,
                    side: stick.x * gain,
                    forward: stick.y * gain,
                    ..Default::default()
                });
                if self.body.x.hypot(self.body.y) > rogue_shooter_exact::vr::RANGE {
                    self.body = before;
                    self.body.vx = 0.;
                    self.body.vy = 0.;
                }
                self.feedback
                    .movement(before, self.body, &mut self.stride, self.tick);
            }
        } else {
            self.walk_ready = false;
            self.body.vx = 0.;
            self.body.vy = 0.;
            self.remainder = 0;
        }
        let mut view = self.view(anchor, right, tracked, now);
        if active && left.active && left.tracked {
            view.left = Some(
                [
                    left.aim.right(),
                    left.aim.forward(),
                    left.aim.up(),
                    left.grip.position,
                ]
                .map(|v| [v.x, v.y, v.z, 0.]),
            );
        }
        view
    }
    fn origin(&self, anchor: [f32; 3]) -> [f32; 4] {
        let (s, c) = self.yaw.sin_cos();
        let [x, y, z] = anchor;
        [
            self.body.x - c * x - s * y,
            self.body.y + s * x - c * y,
            self.body.eye() - z,
            self.yaw,
        ]
    }
    fn view(
        &self,
        anchor: [f32; 3],
        right: host::input::XrController,
        tracked: bool,
        now: i64,
    ) -> View {
        let origin = self.origin(anchor);
        let grip = right.grip.position;
        let mut gun = [right.aim.right(), right.aim.forward(), right.aim.up(), grip]
            .map(|v| [v.x, v.y, v.z, 0.]);
        gun[3][3] = self.weapon as f32;
        let kick = if tracked && self.flash_until != 0 {
            (self.flash_until.saturating_sub(now) as f32 / 85_000_000.).clamp(0., 1.)
        } else {
            0.
        };
        gun[0][3] = kick;
        View {
            origin,
            gun,
            left: None,
            weapon: tracked.then_some(self.weapon),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hands() -> XrInput {
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for h in &mut input.hands {
            h.active = true;
            h.tracked = true;
        }
        input
    }

    #[test]
    fn same_walk_at_different_display_rates() {
        let walk = |hz: i64| {
            let mut player = Player::default();
            let mut input = hands();
            player.update(&input, true, 1, 0);
            input.hands[0].stick.y = 1.;
            for i in 1..=hz {
                player.update(&input, true, 1, i * 1_000_000_000 / hz);
            }
            assert_eq!(player.tick, 60);
            assert!(player.body.y > 2. && player.body.y < 2.6);
            assert!(player.body.x.abs() < 0.01);
            player.body
        };
        assert_eq!(walk(90), walk(120));
    }

    #[test]
    fn snap_once_around_leaning_head() {
        let mut player = Player::default();
        let mut input = hands();
        player.update(&input, true, 1, 0);
        input.head.position.x = 0.3;
        input.hands[1].stick.x = 1.;
        for i in 1..=10 {
            let [x, y, _, yaw] = player.update(&input, true, 1, i * 11_111_111).origin;
            assert!((yaw.to_degrees() - 30.).abs() < 0.001);
            assert!((x + 0.3 * yaw.cos() - 0.3).abs() < 0.0001);
            assert!((y - 0.3 * yaw.sin()).abs() < 0.0001);
        }
    }

    #[test]
    fn losing_focus_or_tracking_requires_neutral_controls() {
        let mut player = Player::default();
        let mut input = hands();
        player.update(&input, true, 1, 0);
        input.hands[0].stick.y = 1.;
        input.hands[1].buttons = XrButton::Trigger.bit();
        assert!(player.update(&input, true, 1, 20_000_000).gun[0][3] > 0.);
        let y = player.body.y;
        assert!(player.update(&input, false, 2, 40_000_000).weapon.is_none());
        for i in 3..=10 {
            assert!(player.update(&input, true, 3, i * 20_000_000).gun[0][3] == 0.);
            assert_eq!(player.body.y, y);
        }
        input = hands();
        player.update(&input, true, 3, 220_000_000);
        input.hands[1].tracked = false;
        assert!(player.update(&input, true, 3, 240_000_000).weapon.is_none());
        input.hands[1].tracked = true;
        input.hands[1].buttons = XrButton::Trigger.bit();
        assert!(player.update(&input, true, 3, 260_000_000).gun[0][3] == 0.);
    }
}

#[cfg(test)]
mod combat_tests {
    use super::*;
    fn setup() -> (Player, XrInput) {
        let mut p = Player::default();
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        input.hands[1].active = true;
        input.hands[1].tracked = true;
        input.hands[1].grip.position.z = -0.35;
        p.update(&input, true, 1, 0);
        input.hands[1].buttons = XrButton::Primary.bit();
        p.update(&input, true, 1, 17_000_000);
        assert_eq!(p.combat.horde.remaining(), 9);
        input.hands[1].buttons = 0;
        p.update(&input, true, 1, 34_000_000);
        (p, input)
    }
    #[test]
    fn snap_turn_aims_from_controller_and_each_press_hits_once() {
        let (mut p, mut input) = setup();
        let h = &mut p.combat.horde;
        *h = Default::default();
        let b = &mut h.bots[0];
        b.kind = 2;
        b.hp = 60;
        b.max_hp = 60;
        b.x = 2.5;
        b.y = 4.330127;
        b.z = p.body.eye() + 0.102 - b.height() / 2.;
        input.hands[1].stick.x = 1.;
        input.hands[1].buttons = XrButton::Trigger.bit();
        p.update(&input, true, 1, 51_000_000);
        assert_eq!(p.combat.horde.bots[0].hp, 24);
        let names: Vec<_> = p.feedback.sounds.iter().map(|s| s.name).collect();
        assert!(
            names.contains(&"sidewinder") && names.contains(&"hit"),
            "missing gun or impact cue"
        );
        assert!(p.feedback.pulses[1].is_some());
        p.update(&input, true, 1, 68_000_000);
        assert_eq!(p.combat.horde.bots[0].hp, 24);
        assert!(p.feedback.sounds.is_empty() && p.feedback.pulses[1].is_none());
        input.hands[1].buttons = 0;
        p.update(&input, true, 1, 85_000_000);
        input.hands[1].buttons = XrButton::Trigger.bit();
        p.update(&input, true, 1, 102_000_000);
        assert_eq!(p.combat.horde.remaining(), 0);
        for name in ["break", "win"] {
            assert!(p.feedback.sounds.iter().any(|s| s.name == name));
        }
        assert!(!p.combat.active());
    }
    #[test]
    fn arc_comet_chains_from_the_muzzle() {
        let (mut p, mut input) = setup();
        input.hands[1].buttons = XrButton::Secondary.bit();
        p.update(&input, true, 1, 51_000_000);
        p.combat.horde = Default::default();
        for (i, b) in p.combat.horde.bots[..2].iter_mut().enumerate() {
            b.kind = 2;
            b.hp = 50;
            b.max_hp = 50;
            b.x = i as f32 * 2.;
            b.y = 5.;
            b.z = p.body.eye() + 0.099 - b.height() / 2.;
        }
        input.hands[1].buttons = XrButton::Trigger.bit();
        p.update(&input, true, 1, 68_000_000);
        assert_eq!(p.combat.horde.bots[0].hp, 28);
        assert_eq!(p.combat.horde.bots[1].hp, 39);
        assert_eq!(
            p.feedback.sounds.iter().filter(|s| s.name == "hit").count(),
            1
        );
        assert!(p.feedback.sounds.iter().any(|s| s.name == "arc"));
        assert_eq!(p.feedback.pulses[1].unwrap().ms, 64);
    }
    #[test]
    fn focus_loss_cancels_pending_shot_and_freezes_wave() {
        let (mut p, mut input) = setup();
        let before = p.combat.horde;
        input.hands[1].buttons = XrButton::Trigger.bit();
        p.update(&input, true, 1, 35_000_000);
        for i in 1..100 {
            p.update(&input, false, 2, 35_000_000 + i * 20_000_000);
        }
        p.update(&input, true, 3, 2_035_000_000);
        assert!(p.feedback.sounds.is_empty() && p.feedback.pulses.iter().all(Option::is_none));
        assert_eq!(p.combat.horde, before);
        assert_eq!(p.combat.health, 100);
    }
    #[test]
    fn incoming_damage_defeat_and_restart() {
        let (mut p, mut input) = setup();
        let mut enemy = false;
        for i in 3..=3600 {
            p.update(&input, true, 1, i * 17_000_000);
            enemy |= p
                .feedback
                .sounds
                .iter()
                .any(|s| s.name == "enemy" && s.at.is_some());
            if p.combat.health == 0 {
                break;
            }
        }
        assert_eq!(p.combat.health, 0);
        assert!(enemy);
        assert!(p.feedback.sounds.iter().any(|s| s.name == "fall"));
        assert!(p.feedback.sounds.iter().any(|s| s.name == "hurt"));
        assert!(p.feedback.pulses.iter().all(|v| v.unwrap().ms == 162));
        input.hands[1].buttons = XrButton::Primary.bit();
        p.update(&input, true, 1, 62_000_000_000);
        assert_eq!(p.combat.health, 0);
        input.hands[1].buttons = 0;
        p.update(&input, true, 1, 62_020_000_000);
        input.hands[1].buttons = XrButton::Primary.bit();
        p.update(&input, true, 1, 62_040_000_000);
        assert_eq!(p.combat.health, 100);
        assert_eq!(p.combat.horde.remaining(), 9);
    }
}
