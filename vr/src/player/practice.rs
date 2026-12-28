//! Feed a single local Crosswind session at 60 Hz. Head, muzzle and launcher
//! have independent tracking poses even when multiple ticks share a frame.
use super::*;
use exact_game_core::math::Vec3;
use rogue_shooter_exact::crosswind::{map, session::Session, Difficulty, Match, Mode, COUNTDOWN};

fn vec([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}
fn point(v: Vec3) -> [f32; 3] {
    [v.x, v.y, v.z]
}

impl Player {
    pub fn practice(mode: Mode, difficulty: Difficulty) -> Self {
        let mut session = Box::new(Session::practice(mode));
        session.difficulty = difficulty;
        let mut player = Self::default();
        player.combat.started = true;
        player.yaw = session.live.players[0].pawn.yaw;
        player.sync_match(&session.live);
        player.combat.practice = Some(session);
        player
    }
    pub fn sync_match(&mut self, m: &Match) {
        let me = m.players[0];
        self.tick = m.tick;
        self.combat.time = m.tick;
        self.combat.runner = me.vr_runner();
        self.body = self.combat.body;
        self.combat.hurt = 14u32.saturating_sub(me.hurt.into());
        self.combat.confirm = 7u32.saturating_sub(me.hit.into());
    }
    pub(super) fn update_practice(
        &mut self,
        input: &XrInput,
        active: bool,
        elapsed: i64,
        actions: crate::controls::Actions,
        anchor: [f32; 3],
        gain: f32,
    ) -> View {
        let [left, right] = self.comfort.hands(input);
        let gun = active && right.tracked && right.active;
        let hand = active && left.tracked && left.active && !self.kit.busy();
        let f = input.head.forward();
        let heading = f.x.atan2(-f.z);
        if self.tick == 0 && active {
            self.yaw = self.combat.practice.as_ref().unwrap().live.players[0]
                .pawn
                .yaw
                - heading;
        }
        let stick = input.hands[0].stick;
        let fire = gun && right.down(XrButton::Trigger);
        self.fire_ready = gun && (!fire || self.fire_ready);
        let pull = hand && left.down(XrButton::Trigger);
        if gun && fire && self.fire_ready {
            let mut view = self.view(anchor, right, gun);
            self.shooting_origin(&mut view, elapsed);
            let (start, dir) = self.combat.barrel(&view);
            self.practice_input.fire = Some((vec(start), vec(dir)));
        } else if !gun {
            self.practice_input.fire = None;
        }
        // The interpolation history checks which arena owns the sample.
        // Leave the session in place until the trigger pose has been sampled.
        let mut session = self.combat.practice.take().unwrap();
        let p = &mut self.practice_input;
        p.jump |= actions.pressed[JUMP];
        p.dash |= actions.pressed[DODGE];
        p.slide |= actions.pressed[SLIDE];
        p.cycle |= actions.pressed[NEXT] != actions.pressed[PREV];
        p.reload |= actions.pressed[RELOAD];
        p.attach = hand && (p.attach || pull && self.hook_ready);
        self.hook_ready = hand && !pull;
        self.remainder += elapsed * 60;
        while self.remainder >= 1_000_000_000 && session.live.winner.is_none() {
            self.remainder -= 1_000_000_000;
            let view = self.view(anchor, right, gun);
            let mut step = std::mem::take(&mut self.practice_input);
            step.yaw = self.yaw + heading;
            // Crosswind gives sprint and tactical the same top speed.
            step.sprint = matches!(self.pace, Pace::Sprint(_) | Pace::Tactical);
            step.movement = [stick.x * gain, stick.y * gain];
            if step.fire.is_none() && fire && self.fire_ready {
                let (start, dir) = self.combat.barrel(&view);
                step.fire = Some((vec(start), vec(dir)));
            }
            if pull || step.attach {
                let (start, dir) = launcher(view.origin, left);
                step.grapple = Some((vec(start), vec(dir)));
            }
            step.punch = self.jab.pending.take();
            let jab = step.punch.is_some();
            let barrel = step.fire;
            let before = session.live.players[0];
            let body = self.body;
            self.combat.effects.advance();
            self.history
                .capture(&self.body, &self.combat, Some(&session.live));
            let impact = session.practice_tick(step);
            // The match starts a reload automatically on an empty chamber.
            // Only the local VR fighter waits for a real insertion.
            if self.combat.aiming.reload() != crate::aim::Reload::Arcade && before.reload == 0 {
                session.live.players[0].reload = 0;
            }
            let m = &session.live;
            let confirm = self.combat.confirm.saturating_sub(1);
            self.sync_match(m);
            self.combat.confirm = self.combat.confirm.max(confirm);
            if jab {
                self.combat.punch_feedback(impact, &mut self.feedback);
            }
            let me = m.players[0];
            if !before.active() && me.active() {
                self.yaw = me.pawn.yaw - heading;
                self.fire_ready = false;
                self.stride = 0.;
                self.feedback.play("deploy", None, 0.75, 1.);
            } else if me.active() {
                self.feedback
                    .movement(body, self.body, &mut self.stride, self.tick);
            }
            if self.tick == COUNTDOWN {
                self.feedback.play("deploy", None, 0.75, 1.);
            }
            if me.shots != before.shots {
                let (start, dir) = barrel.unwrap();
                let gun_kill =
                    me.kills.saturating_sub(before.kills) > u16::from(impact.is_some_and(|h| h.ko));
                self.combat
                    .effects
                    .practice_shot(point(start), point(dir), me, gun_kill);
                self.feedback.play(
                    if me.alt { "arc" } else { "shot" },
                    Some(point(start)),
                    0.9,
                    1.,
                );
                self.feedback
                    .equipment(1, 0.48, if me.alt { 62 } else { 30 });
                if me.hit == 0 {
                    self.feedback.play(
                        if gun_kill { "break" } else { "hit" },
                        Some(point(me.target)),
                        0.8,
                        1.,
                    );
                }
            }
            for other in &m.roster()[1..] {
                if other.flash == 0 {
                    self.feedback
                        .play("enemy", Some(point(other.pawn.eye())), 0.65, 1.);
                }
            }
            if me.pawn.hook.is_some() && before.pawn.hook.is_none() {
                self.feedback.play("grapple", None, 0.75, 1.);
                self.feedback.equipment(0, 0.64, 64);
            }
            if me.alt != before.alt || (me.reload == 0) != (before.reload == 0) {
                self.feedback.play("sleeve", None, 0.68, 1.);
                self.feedback.equipment(1, 0.3, 24);
            }
            if me.hurt == 0 {
                self.feedback
                    .play(if me.active() { "hurt" } else { "fall" }, None, 0.85, 1.);
                for hand in 0..2 {
                    self.feedback.pulse(hand, 0.6, 70);
                }
            }
            if me.healed == 0 {
                self.feedback.play("deploy", None, 0.65, 1.3);
            }
            if let Some(winner) = m.winner {
                self.feedback
                    .play(if winner == 0 { "win" } else { "fall" }, None, 0.8, 1.);
            }
        }
        let me = session.live.players[0];
        self.combat.practice = Some(session);
        let mut view = self.view(anchor, right, gun && me.active());
        if hand && me.active() && !self.aim.supported {
            let (start, dir) = launcher(view.origin, left);
            let pawn = me.pawn;
            let target = pawn.hook.or_else(|| {
                if !self.hook_ready || pawn.reel > 1 || !map::clear(pawn.eye(), vec(start)) {
                    return None;
                }
                map::hook(vec(start), vec(dir)).filter(|&p| map::clear(pawn.eye(), p))
            });
            view.hook = target.map(|end| Hook {
                start,
                end: point(end),
                extension: f32::from(pawn.hook.is_some()),
                attached: pawn.hook.is_some(),
                tick: self.tick,
            });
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use rogue_shooter_exact::crosswind::session::PracticeInput;
    #[test]
    fn crosswind_independent_barrel_launcher_and_walls() {
        let mut s = Session::practice(Mode::FreeForAll);
        s.live.tick = COUNTDOWN;
        let eye = s.live.players[0].pawn.eye();
        let muzzle = eye + Vec3::X * 0.25;
        let target = muzzle + Vec3::Y * 3.;
        s.live.players[1].pawn.pos = Vec3::new(target.x, target.y, 0.);
        let aim = (0..32)
            .map(|i| {
                let (x, y) = (i as f32 * 0.19635).sin_cos();
                Vec3::new(x, y, 0.35).normalize_or_zero()
            })
            .find(|&v| v.x.abs() > 0.5 && map::hook(eye, v).is_some())
            .unwrap();
        s.practice_tick(PracticeInput {
            fire: Some((muzzle, Vec3::Y)),
            grapple: Some((eye, aim)),
            attach: true,
            yaw: std::f32::consts::PI,
            ..Default::default()
        });
        let p = s.live.players[0];
        assert_eq!(p.pawn.hook, map::hook(eye, aim));
        assert_eq!(p.hit, 0);
        assert_eq!(s.live.players[1].hp, 91);
        assert_eq!(p.ammo, [23, 16]);
        s.live.players[0].wait = 0;
        s.practice_tick(PracticeInput {
            fire: Some((eye - Vec3::Z * 3., Vec3::Y)),
            ..Default::default()
        });
        assert_eq!(s.live.players[0].shots, 1);
        assert_eq!(s.live.players[0].pawn.hook, None);
    }

    #[test]
    fn physical_crosswind_reload_and_wheel_only_affect_local_fighter() {
        let mut player = Player::practice(Mode::Teams, Difficulty::Standard);
        let m = &mut player.combat.practice.as_mut().unwrap().live;
        m.tick = COUNTDOWN;
        m.players[0].ammo[0] = 0;
        player.combat.aiming.change(6, 1);
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for h in &mut input.hands {
            h.active = true;
            h.tracked = true;
        }
        input.hands[1].grip.position = Vec3::new(0.16, -0.2, -0.4);
        for i in 0..125 {
            input.hands[0].grip.position = match i {
                0..=42 => Vec3::new(-0.3, -0.1, -0.3),
                43..=51 => Vec3::new(-0.22, -0.58, -0.21),
                _ => Vec3::new(0.16, -0.34, -0.51),
            };
            if (100..=120).contains(&i) {
                input.hands[0].buttons = XrButton::DpadLeft.bit();
                input.hands[1].stick.x = 1.;
            } else {
                input.hands[0].buttons = 0;
            }
            let v = player.update(&input, true, 1, i * 16_666_667);
            if i == 42 {
                assert_eq!(player.combat.reload, 0);
                assert_eq!(player.combat.ammo, 0);
            }
            if i == 96 {
                assert_eq!(player.combat.ammo, 24);
            }
            if i == 119 {
                assert_eq!(v.wheel.unwrap().hover, Some(1));
            }
        }
        assert_eq!(player.combat.arsenal.id(), 1);
    }
    #[test]
    fn comfort_crosswind_left_trigger_fires_and_right_stick_turns() {
        let mut player = Player::practice(Mode::Teams, Difficulty::Veteran);
        player.combat.practice.as_mut().unwrap().live.tick = COUNTDOWN;
        player.comfort.change(5, 1);
        player.comfort.change(0, 1);
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for hand in &mut input.hands {
            hand.active = true;
            hand.tracked = true;
        }
        player.update(&input, true, 1, 0);
        player.update(&input, true, 1, 17_000_000);
        let before = player.yaw;
        input.hands[0].buttons = XrButton::Trigger.bit();
        input.hands[1].stick.x = 1.;
        player.update(&input, true, 1, 34_000_000);
        assert!(((player.yaw - before).to_degrees() - 1.53).abs() < 0.001);
        assert_eq!(player.combat.shots, 1);
        assert!(player.feedback.pulses[0].is_some());
    }
    #[test]
    fn crosswind_rearms_after_pauses_and_keeps_short_edges() {
        let mut player = Player::practice(Mode::Teams, Difficulty::Veteran);
        player.combat.practice.as_mut().unwrap().live.tick = COUNTDOWN;
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for h in &mut input.hands {
            h.active = true;
            h.tracked = true;
        }
        let trigger = XrButton::Trigger.bit();
        input.hands[1].buttons = trigger;
        player.paused(&input, 1, 0);
        player.update(&input, true, 1, 17_000_000);
        assert_eq!(player.tick, COUNTDOWN + 1);
        assert_eq!(player.combat.shots, 0);
        input.hands[1].buttons = 0;
        player.update(&input, true, 1, 34_000_000);
        input.hands[1].buttons = trigger;
        player.update(&input, true, 1, 40_000_000);
        input.hands[1].buttons = 0;
        player.update(&input, true, 1, 51_000_000);
        assert_eq!(player.combat.shots, 1);
        assert!(player.feedback.pulses[1].is_some());
        input.hands[1].stick.y = -1.;
        player.update(&input, true, 1, 55_000_000);
        input.hands[1].stick.y = 0.;
        player.update(&input, true, 1, 68_000_000);
        assert_eq!(player.combat.weapon, 1);
        assert_eq!(player.combat.ammo, 16);
        let tick = player.tick;
        player.update(&input, false, 1, 85_000_000);
        player.update(&input, true, 2, 102_000_000);
        assert_eq!(player.tick, tick);
    }
}
