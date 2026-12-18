//! Detect a short left jab or right Fang sweep in tracking space before locomotion or turning.
//! Keep only the last tenth of a second in memory, never publish pose history.
use super::*;
use exact_game_core::math::Vec3;
use rogue_shooter_exact::{crosswind::COUNTDOWN, vr::Strike};
use std::collections::VecDeque;

struct Sample {
    hand: Vec3,
    relative: Vec3,
    time: i64,
}

// False marks the first sample after a discontinuity.
fn record(recent: &mut VecDeque<Sample>, hand: Vec3, relative: Vec3, now: i64) -> bool {
    if let Some(prev) = recent.back() {
        let dt = now - prev.time;
        if !(1..=50_000_000).contains(&dt) || (hand - prev.hand).length() > 0.015 + dt as f32 * 8e-9
        {
            recent.clear();
        }
    }
    while recent.front().is_some_and(|s| now - s.time > 100_000_000) {
        recent.pop_front();
    }
    recent.push_back(Sample {
        hand,
        relative,
        time: now,
    });
    recent.len() > 1
}

#[derive(Default)]
pub(super) struct Sweep {
    recent: VecDeque<Sample>,
    available: i64,
}
impl Sweep {
    pub fn reset(&mut self) {
        self.recent.clear();
    }
    pub fn sample(&mut self, input: &XrInput, now: i64, active: bool) -> bool {
        if !active || now < self.available {
            self.reset();
            return false;
        }
        let hand = input.hands[1].grip.position;
        let relative = hand - input.head.position;
        record(&mut self.recent, hand, relative, now);
        let forward = input.head.forward();
        if self.recent.len() < 3 || relative.dot(forward) < 0.2 {
            return false;
        }
        // Measure travel across the view, so raising the blade straight
        // forward to aim or leaning with it doesn't launch an attack.
        for old in &self.recent {
            let dt = (now - old.time) as f32 * 1e-9;
            let delta = relative - old.relative;
            let across = delta - forward * delta.dot(forward);
            let d = across.length();
            if d >= 0.16 && d >= 1.6 * dt && (hand - old.hand).dot(across) >= 0.13 * d {
                self.available = now + 300_000_000;
                self.reset();
                return true;
            }
        }
        false
    }
}

#[derive(Default)]
pub(super) struct Jab {
    recent: VecDeque<Sample>,
    armed: bool,
    available: i64,
    pub pending: Option<Strike>,
}
impl Jab {
    pub fn reset(&mut self) {
        self.recent.clear();
        self.armed = false;
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tracked_fang_sweeps_once_without_firing_another_weapon() {
        for case in ["fang", "gun", "slow", "lost", "disabled"] {
            let mut p = Player::default();
            if case != "gun" {
                assert!(p.combat.arsenal.select(rogue_shooter_exact::arsenal::FANG));
            }
            p.combat.start(&p.body);
            p.disable_melee = case == "disabled";
            let mut input = XrInput {
                head_tracked: true,
                ..Default::default()
            };
            let mut swings = 0;
            for i in 0..64 {
                let right = &mut input.hands[1];
                right.active = true;
                right.tracked = case != "lost" || !(11..17).contains(&i);
                let dx = if case == "slow" { 0.006 } else { 0.027 };
                right.grip.position =
                    Vec3::new(0.3 - (i - 8i64).clamp(0, 12) as f32 * dx, -0.2, -0.4);
                p.update(&input, true, 1, i * 11_111_111);
                swings += p
                    .feedback
                    .sounds
                    .iter()
                    .filter(|s| s.name == "fang")
                    .count();
            }
            assert_eq!(swings, usize::from(case == "fang"), "{case}");
            assert_eq!(p.combat.shots, usize::from(case == "fang") as u32, "{case}");
        }
    }
    #[test]
    fn rejects_lean_slow_reach_grapple_cast_and_tracking_jumps() {
        for case in [
            "lean", "slow", "grapple", "cast", "warp", "disabled", "move", "inactive",
        ] {
            let mut player = Player::default();
            let mut input = XrInput::default();
            for i in 0..32 {
                let d = (i as f32 * 0.026).min(0.36);
                let left = &mut input.hands[0];
                left.active = true;
                left.tracked = true;
                left.grip.position = Vec3::new(-0.2, -0.2, -0.2 - d);
                match case {
                    "move" => input.head.position.z = -d,
                    "lean" => {
                        left.grip.position.z = -0.2;
                        input.head.position.z = d;
                    }
                    "slow" => left.grip.position.z = -0.2 - 0.009 * i as f32,
                    "grapple" => left.buttons = XrButton::Trigger.bit(),
                    "cast" => player.combat.cast.age = 2,
                    "disabled" => player.disable_melee = true,
                    "warp" => left.grip.position.z = if i < 6 { -0.2 } else { -0.62 },
                    _ => {}
                }
                player.sample_jab(&input, i * 11_111_111, [0.; 3], case != "inactive");
                assert!(player.jab.pending.is_none(), "{case}");
            }
        }
    }
    #[test]
    fn one_hit_per_extension_and_menu_consumes_pending_contact() {
        let mut p = Player::default();
        let mut input = XrInput::default();
        input.hands[0].active = true;
        input.hands[0].tracked = true;
        let mut punches = 0;
        for i in 0..100 {
            let d = ((i % 50) as f32 * 0.025).min(0.37);
            input.hands[0].grip.position = Vec3::new(-0.17, -0.23, -0.22 - d);
            p.sample_jab(&input, 10_000_000 * i, [0.; 3], true);
            if p.jab.pending.is_some() {
                punches += 1;
                if punches == 2 {
                    p.paused(&input, 1, i * 10_000_000);
                    assert!(p.jab.pending.is_none());
                }
                p.jab.pending = None;
            }
        }
        assert_eq!(punches, 2);
    }
}
impl Player {
    pub(super) fn sample_jab(&mut self, input: &XrInput, now: i64, anchor: [f32; 3], active: bool) {
        let left = input.hands[0];
        if !active
            || self.disable_melee
            || !left.active
            || !left.tracked
            || left.down(XrButton::Trigger)
            || left.down(XrButton::Secondary)
            || self.body.tether.is_some()
            || self.pending_cast.is_some()
            || self.combat.pending_power
            || !self.combat.hand_free()
            || self.combat.started && self.combat.health == 0
            || self
                .combat
                .practice
                .as_ref()
                .is_some_and(|s| s.live.tick < COUNTDOWN || s.live.winner.is_some())
        {
            self.jab.reset();
            return;
        }
        let [x, y, z, yaw] = self.origin(anchor);
        let head = input.head;
        let hand = left.grip.position;
        let relative = hand - head.position;
        let jab = &mut self.jab;
        if !record(&mut jab.recent, hand, relative, now) {
            jab.armed = false;
            jab.pending = None;
        }
        let forward = head.forward();
        let reach = relative.dot(forward);
        if reach < 0.32 && relative.length() < 0.57 {
            jab.armed = true;
        }
        if !jab.armed
            || reach < 0.35
            || now < jab.available
            || jab.pending.is_some()
            || jab.recent.len() < 3
        {
            return;
        }
        // Require a real hand movement as well as extension relative to the
        // head. Walking, leaning back, turning and wrist rotation don't count.
        for old in &jab.recent {
            let dt = (now - old.time) as f32 * 1e-9;
            let travel = relative - old.relative;
            let outward = travel.dot(forward);
            if outward < 0.14
                || outward < 1.45 * dt
                || outward < 0.65 * travel.length()
                || (hand - old.hand).dot(forward) < 0.11
            {
                continue;
            }
            let (s, c) = yaw.sin_cos();
            let rotate = |v: Vec3| Vec3::new(c * v.x - s * v.z, -s * v.x - c * v.z, v.y);
            let eye = Vec3::new(x, y, z) + rotate(head.position);
            jab.pending = Some(Strike::new(eye, eye + rotate(old.relative), rotate(travel)));
            jab.available = now + 400_000_000;
            jab.armed = false;
            jab.recent.clear();
            break;
        }
    }
}
