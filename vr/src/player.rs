use host::input::{XrButton, XrInput};
use rogue_shooter_exact::motion::{Control, Motion};

#[derive(Default)]
pub struct Player {
    pub body: Motion,
    yaw: f32,
    anchor: Option<(u32, [f32; 3])>,
    last: Option<(u64, i64)>,
    remainder: i64,
    tick: u32,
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
    pub firing: bool,
}

impl Player {
    fn cancel(&mut self) {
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
        let mut anchor = self.anchor.map_or([0.; 3], |a| a.1);
        if tracked {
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
                self.flash_until = 0;
            } else if self.fire_ready && fire {
                self.flash_until = now + 85_000_000;
            }
            self.swap_ready = !swap;
            self.fire_ready = !fire;
        } else {
            self.turn_ready = false;
            self.fire_ready = false;
            self.swap_ready = false;
            self.flash_until = 0;
        }
        if active && left.active && left.tracked {
            let stick = left.stick;
            let length = stick.x.hypot(stick.y);
            if length < 0.18 {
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
            }
        } else {
            self.walk_ready = false;
            self.body.vx = 0.;
            self.body.vy = 0.;
            self.remainder = 0;
        }
        let (s, c) = self.yaw.sin_cos();
        let [x, y, z] = anchor;
        let origin = [
            self.body.x - c * x - s * y,
            self.body.y + s * x - c * y,
            self.body.eye() - z,
            self.yaw,
        ];
        let grip = right.grip.position;
        let mut gun = [right.aim.right(), right.aim.forward(), right.aim.up(), grip]
            .map(|v| [v.x, v.y, v.z, 0.]);
        gun[3][3] = self.weapon as f32;
        View {
            origin,
            gun,
            weapon: tracked.then_some(self.weapon),
            firing: tracked && now < self.flash_until,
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
        assert!(player.update(&input, true, 1, 20_000_000).firing);
        let y = player.body.y;
        assert!(player.update(&input, false, 2, 40_000_000).weapon.is_none());
        for i in 3..=10 {
            assert!(!player.update(&input, true, 3, i * 20_000_000).firing);
            assert_eq!(player.body.y, y);
        }
        input = hands();
        player.update(&input, true, 3, 220_000_000);
        input.hands[1].tracked = false;
        assert!(player.update(&input, true, 3, 240_000_000).weapon.is_none());
        input.hands[1].tracked = true;
        input.hands[1].buttons = XrButton::Trigger.bit();
        assert!(!player.update(&input, true, 3, 260_000_000).firing);
    }
}
