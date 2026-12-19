//! Interpolate only the simulated motion. The host supplies a fresh tracking
//! pose for every display frame, including frames that don't advance the game.
use super::*;
use crate::combat::{Combat, SLOTS};
use rogue_shooter_exact::crosswind::{Match, MAX};
use std::borrow::Cow;

#[derive(Clone, Copy, Default)]
struct Actor {
    xyz: [f32; 3],
    yaw: f32,
    // Zero marks an empty or defeated seat.
    identity: u16,
}
#[derive(Default)]
pub(super) struct History {
    enabled: bool,
    slow_frames: u8,
    previous: Option<Sample>,
}
struct Sample {
    eye: [f32; 3],
    wave: u32,
    actors: [Actor; SLOTS],
    practice: bool,
}
impl History {
    pub fn reset(&mut self) {
        self.previous = None;
    }
    pub fn capture(&mut self, body: &Motion, combat: &Combat, arena: Option<&Match>) {
        if !self.enabled || combat.started && combat.health == 0 {
            self.reset();
            return;
        }
        let mut actors = [Actor::default(); SLOTS];
        if let Some(m) = arena {
            for (a, p) in actors.iter_mut().zip(m.roster()) {
                let v = p.pawn.pos;
                *a = Actor {
                    xyz: [v.x, v.y, v.z],
                    yaw: p.pawn.yaw,
                    identity: u16::from(p.active()),
                };
            }
        } else {
            for (a, b) in actors.iter_mut().zip(&combat.horde.bots) {
                *a = Actor {
                    xyz: [b.x, b.y, b.z],
                    yaw: b.yaw,
                    identity: if b.hp == 0 { 0 } else { 1 + u16::from(b.kind) },
                };
            }
        }
        self.previous = Some(Sample {
            eye: [body.x, body.y, body.eye()],
            wave: combat.wave,
            actors,
            practice: arena.is_some(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rogue_shooter_exact::crosswind::{Difficulty, Mode};

    #[test]
    fn bodies_interpolate_without_changing_simulation_or_bridging_respawns() {
        let mut p = Player::default();
        p.combat.start(&p.body);
        p.smoothing(true, 11_111_111);
        p.remainder = 500_000_000;
        let b = &mut p.combat.horde.bots[0];
        b.hp = 100;
        b.x = 0.;
        b.yaw = 3.13;
        p.history.capture(&p.body, &p.combat, None);
        p.combat.horde.bots[0].x = 0.2;
        p.combat.horde.bots[0].yaw = -3.13;
        let snapshot = p.combat.horde;
        let displayed = p.display_combat().horde.bots[0];
        assert!((displayed.x - 0.1).abs() < 0.001 && displayed.yaw.abs() > 3.);
        assert_eq!(p.combat.horde, snapshot);
        p.combat.horde.bots[0].hp = 0;
        assert_eq!(p.display_combat().horde.bots[0].x, 0.2);
        p.smoothing(true, 22_222_222);
        assert!(p.history.enabled);
        p.smoothing(false, 11_111_111);
        assert!(matches!(p.display_combat(), Cow::Borrowed(_)));

        let mut p = Player::practice(Mode::Teams, Difficulty::Standard);
        p.smoothing(true, 11_111_111);
        p.remainder = 500_000_000;
        let old = p.combat.practice.as_ref().unwrap().live;
        p.history.capture(&p.body, &p.combat, Some(&old));
        let players = &mut p.combat.practice.as_mut().unwrap().live.players;
        players[1].pawn.pos.x += 0.4;
        players[2].pawn.pos.x += 10.;
        let presented = p.display_combat();
        let poses = &presented.practice.as_ref().unwrap().live.players;
        assert!((poses[1].pawn.pos.x - old.players[1].pawn.pos.x - 0.2).abs() < 0.001);
        assert_eq!(poses[2].pawn.pos.x, old.players[2].pawn.pos.x + 10.);
        drop(presented);
        p.paused(&XrInput::default(), 1, 1);
        assert!(matches!(p.display_combat(), Cow::Borrowed(_)));
    }
}

fn blend(before: Actor, xyz: [f32; 3], yaw: f32, phase: f32) -> ([f32; 3], f32) {
    let delta = std::array::from_fn::<_, 3, _>(|i| xyz[i] - before.xyz[i]);
    if delta.iter().map(|d| d * d).sum::<f32>() >= 1. {
        return (xyz, yaw);
    }
    let angle = yaw - before.yaw;
    (
        std::array::from_fn(|i| before.xyz[i] + phase * delta[i]),
        before.yaw + phase * angle.sin().atan2(angle.cos()),
    )
}
impl Player {
    pub fn smoothing(&mut self, enabled: bool, period_ns: i64) {
        let history = &mut self.history;
        if enabled && (1..16_666_666).contains(&period_ns) {
            history.enabled = true;
            history.slow_frames = 0;
        } else {
            // SteamVR can report a multiple of the refresh period for one
            // missed frame. Dropping interpolation then would jump a tick.
            history.slow_frames = history.slow_frames.saturating_add(1);
            if !enabled || history.slow_frames >= 3 {
                history.enabled = false;
                history.reset();
            }
        }
    }
    fn sample(&self) -> Option<(&Sample, f32)> {
        let old = self.history.previous.as_ref()?;
        let c = &self.combat;
        if c.started && c.health == 0
            || c.practice.is_some() != old.practice
            || c.practice.as_ref().is_some_and(|s| s.live.winner.is_some())
        {
            return None;
        }
        let [x, y, z] = old.eye;
        let d =
            (self.body.x - x).powi(2) + (self.body.y - y).powi(2) + (self.body.eye() - z).powi(2);
        (d < 1.).then_some((old, self.remainder as f32 * 1e-9))
    }
    // A sampled trigger can precede the next tick. Advance the display
    // phase to this input's timestamp before retaining its muzzle. At the
    // tick boundary the current body becomes the next interval's start.
    pub(super) fn shooting_origin(&self, v: &mut View, elapsed: i64) {
        self.interpolate_origin(v, elapsed as f32 * 60e-9);
    }
    pub fn smooth_view(&self, v: &mut View) {
        self.interpolate_origin(v, 0.);
    }
    fn interpolate_origin(&self, v: &mut View, advance: f32) {
        let Some((old, phase)) = self.sample() else {
            return;
        };
        for (i, current) in [self.body.x, self.body.y, self.body.eye()]
            .into_iter()
            .enumerate()
        {
            let correction = (old.eye[i] - current) * (1. - phase - advance).max(0.);
            v.origin[i] += correction;
            if let Some(hook) = &mut v.hook {
                hook.start[i] += correction;
            }
        }
    }
    // A private presentation copy keeps hit tests, AI, scores and collision
    // on the authoritative tick. Use the same phase for both eyes and OBS.
    pub fn display_combat(&self) -> Cow<'_, Combat> {
        let Some((old, phase)) = self.sample() else {
            return Cow::Borrowed(&self.combat);
        };
        if !self.combat.started || old.wave != self.combat.wave {
            return Cow::Borrowed(&self.combat);
        }
        let mut c = self.combat.clone();
        if let Some(s) = &mut c.practice {
            for (p, &a) in s.live.players.iter_mut().zip(&old.actors[..MAX]).skip(1) {
                if a.identity == 0 || !p.active() {
                    continue;
                }
                let pos = p.pawn.pos;
                let ([x, y, z], yaw) = blend(a, [pos.x, pos.y, pos.z], p.pawn.yaw, phase);
                p.pawn.pos = exact_game_core::math::Vec3::new(x, y, z);
                p.pawn.yaw = yaw;
            }
        } else {
            for (b, &a) in c.horde.bots.iter_mut().zip(&old.actors) {
                if b.hp == 0 || a.identity != 1 + u16::from(b.kind) {
                    continue;
                }
                ([b.x, b.y, b.z], b.yaw) = blend(a, [b.x, b.y, b.z], b.yaw, phase);
            }
        }
        Cow::Owned(c)
    }
}
