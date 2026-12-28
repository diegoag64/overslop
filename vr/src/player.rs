mod handling;
mod melee;
pub use handling::Wheel;
mod practice;
mod smoothing;
use super::controls::{Controls, DODGE, JUMP, NEXT, PREV, RELOAD, SLIDE, SPRINT};
use host::input::{XrButton, XrInput};
use rogue_shooter_exact::motion::{Cast, Control, Motion};

#[derive(Default)]
pub struct Player {
    kit: handling::Handling,
    history: smoothing::History,
    aim: crate::aim::Tracking,
    jab: melee::Jab,
    sweep: melee::Sweep,
    pub comfort: super::settings::Comfort,
    pub vignette: f32,
    pub disable_melee: bool,
    pub feedback: super::feedback::Feedback,
    pub combat: super::combat::Combat,
    start_ready: bool,
    board: super::shop::Board,
    pub body: Motion,
    yaw: f32,
    anchor: Option<(u32, [f32; 3])>,
    last: Option<(u64, i64)>,
    remainder: i64,
    pub tick: u32,
    stride: f32,
    pub controls: Controls,
    practice_input: rogue_shooter_exact::crosswind::session::PracticeInput,
    pending_jump: bool,
    pending_slide: bool,
    pending_dodge: bool,
    pace: Pace,
    fire_ready: bool,
    hook_ready: bool,
    power_ready: bool,
    pending_cast: Option<Cast>,
}
#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Pace {
    // Require a neutral stick after tracking loss or a menu.
    #[default]
    Blocked,
    Walk,
    Sprint(u32),
    Tactical,
}

impl Player {
    fn movement_gain(&mut self, input: &XrInput, active: bool, press: bool) -> f32 {
        let left = input.hands[0];
        let length = left.stick.x.hypot(left.stick.y);
        if !active
            || !left.active
            || !left.tracked
            || self.combat.started && self.combat.health == 0
        {
            self.pace = Pace::Blocked;
            return 0.;
        }
        if length <= 0.18 {
            self.pace = Pace::Walk;
            return 0.;
        }
        if self.pace == Pace::Blocked {
            return 0.;
        }
        let hand = self.controls.bindings.hand(SPRINT);
        if !input.hands[hand].active || !input.hands[hand].tracked {
            self.pace = Pace::Walk;
        } else if press {
            // Match the game's 16-tick double tap. Latch both running
            // speeds so the player never has to hold a stick click.
            self.pace = match self.pace {
                Pace::Walk => {
                    self.feedback.pulse(hand, 0.2, 24);
                    Pace::Sprint(self.tick)
                }
                Pace::Sprint(start) if self.tick.wrapping_sub(start) < 16 => {
                    self.feedback.pulse(hand, 0.46, 48);
                    Pace::Tactical
                }
                _ => Pace::Walk,
            };
        }
        // The deliberate double click unlocks the game's full analog range.
        let scale = match self.pace {
            Pace::Blocked => 0.,
            Pace::Walk => 0.45,
            Pace::Sprint(_) => 0.65,
            Pace::Tactical => 1.,
        };
        (length.min(1.) - 0.18) / 0.82 * scale / length * self.comfort.speed()
    }
}
#[derive(Clone, Copy)]
pub struct Hook {
    pub start: [f32; 3],
    pub end: [f32; 3],
    pub extension: f32,
    pub attached: bool,
    pub tick: u32,
}
#[derive(Clone, Copy)]
pub struct View {
    pub wheel: Option<Wheel>,
    pub magazine: Option<handling::Magazine>,
    pub supported: bool,
    pub tactical: bool,
    pub origin: [f32; 4],
    pub gun: [[f32; 4]; 4],
    pub weapon: Option<usize>,
    pub left: Option<[[f32; 4]; 4]>,
    pub hook: Option<Hook>,
    pub board: Option<super::shop::Board>,
    pub waypoint: Option<[f32; 2]>,
}

// Use the rendered launcher's cable guide in both presentation modes.
fn launcher(origin: [f32; 4], left: host::input::XrController) -> ([f32; 3], [f32; 3]) {
    let [x, y, z, yaw] = origin;
    let (s, c) = yaw.sin_cos();
    let [reach, rise] = super::launcher::PORT.map(|mm| mm * 0.001);
    let p = left.grip.position + left.aim.forward() * reach + left.aim.up() * rise;
    let f = left.aim.forward();
    (
        [x + c * p.x - s * p.z, y - s * p.x - c * p.z, z + p.y],
        [c * f.x - s * f.z, -s * f.x - c * f.z, f.y],
    )
}

impl Player {
    pub fn listener(&self, input: &XrInput, levels: [u8; 3], menu: bool) -> super::audio::Listener {
        let anchor = self.anchor.map_or([0.; 3], |a| a.1);
        let [ox, oy, oz, _] = self.origin(anchor);
        let (s, c) = self.yaw.sin_cos();
        let p = input.head.position;
        let r = input.head.right();
        let score = if self.combat.started && self.combat.health == 0 {
            [0.; 3]
        } else if menu {
            [0.045, 0.026, 0.]
        } else if self.combat.started {
            rogue_shooter_exact::audio::score_gains(&self.combat)
        } else {
            let speed = (self.body.fov * 8.).clamp(0., 1.);
            [0.115 + 0.035 * speed, 0.024 + 0.09 * speed, 0.]
        };
        super::audio::Listener {
            head: [ox + c * p.x - s * p.z, oy - s * p.x - c * p.z, oz + p.y],
            right: [c * r.x - s * r.z, -s * r.x - c * r.z, r.y],
            effects: f32::from(levels[0]) * 0.25,
            score: score.map(|gain| gain * f32::from(levels[1]) * 0.25),
            down: self.combat.started && self.combat.health == 0,
            menu,
        }
    }
    fn cancel(&mut self) {
        self.kit.clear();
        self.history.reset();
        self.jab.reset();
        self.sweep.reset();
        self.cancel_hook();
        self.combat.cancel();
        self.start_ready = false;
        self.remainder = 0;
        self.body.vx = 0.;
        self.body.vy = 0.;
        self.controls.reset();
        self.aim = Default::default();
        self.practice_input = Default::default();
        self.pending_jump = false;
        self.pending_slide = false;
        self.pending_dodge = false;
        self.pace = Pace::Blocked;
        self.fire_ready = false;
    }
    fn cancel_hook(&mut self) {
        self.hook_ready = false;
        self.power_ready = false;
        self.pending_cast = None;
        self.body.cancel_cast();
    }
    pub fn resume_build(&mut self, input: &XrInput) -> super::shop::Board {
        self.board.place(input);
        self.combat.shop.pointer = false;
        self.board
    }

    // Pausing is different from losing tracking. Freeze the simulation in
    // place, including momentum and tether, and consume menu button edges.
    pub fn paused(&mut self, input: &XrInput, epoch: u64, now: i64) -> View {
        self.kit.clear();
        self.vignette = 0.;
        self.history.reset();
        self.jab.reset();
        self.sweep.reset();
        self.feedback.clear();
        self.last = Some((epoch, now));
        if input.head_tracked && self.anchor.map(|a| a.0) != Some(input.recenters) {
            let p = input.head.position;
            self.anchor = Some((input.recenters, [p.x, -p.z, p.y]));
        }
        self.start_ready = false;
        self.controls.reset();
        self.aim = Default::default();
        self.fire_ready = false;
        self.pace = Pace::Blocked;
        self.hook_ready = false;
        self.power_ready = false;
        self.practice_input = Default::default();
        self.pending_jump = false;
        self.pending_slide = false;
        self.pending_dodge = false;
        self.pending_cast = None;
        self.combat.disarm();
        self.view(self.anchor.map_or([0.; 3], |a| a.1), input.hands[1], false)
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
        let right = input.hands[1];
        let tracked = active && right.active && right.tracked;
        let start = right.down(XrButton::Primary);
        let toggle = tracked
            && self.start_ready
            && start
            && self.combat.running()
            && !reset
            && last.is_some_and(|(e, _)| e == epoch);
        if self.combat.practice.is_none() && (toggle || self.combat.choosing) {
            self.kit.clear();
            if !self.combat.choosing || reset || last.is_none_or(|(e, _)| e != epoch) {
                self.board.place(input);
            }
            self.history.reset();
            self.jab.reset();
            self.sweep.reset();
            self.start_ready = tracked && !start;
            self.fire_ready = false;
            self.hook_ready = false;
            self.power_ready = false;
            self.pending_jump = false;
            self.pending_slide = false;
            self.pending_dodge = false;
            self.pending_cast = None;
            self.pace = Pace::Blocked;
            self.controls.reset();
            self.aim = Default::default();
            self.combat.disarm();
            self.vignette = 0.;
            self.board
                .update(input, tracked, toggle, &mut self.combat, &mut self.feedback);
            let mut view = self.view(self.anchor.map_or([0.; 3], |a| a.1), right, false);
            view.board = self.combat.choosing.then_some(self.board);
            return view;
        }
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
        self.feedback.left_handed = self.comfort.lefty();
        let smooth = self.comfort.smooth();
        let live = active && (!self.combat.started || self.combat.health > 0);
        let (wheel, selection) = self.wheel_input(input, now, live && elapsed > 0);
        let mut buttons = *input;
        let spare = &mut buttons.hands[usize::from(self.comfort.lefty())];
        if spare.tracked && spare.active {
            self.kit.grip_consumed =
                spare.down(XrButton::Squeeze) && (self.kit.grip_consumed || self.kit.busy());
        }
        if self.kit.grip_consumed {
            spare.buttons &= !XrButton::Squeeze.bit();
        }
        let mut actions = self.controls.sample(&buttons, active && !wheel, smooth);
        if wheel {
            self.controls.reset();
            self.combat.disarm();
            self.practice_input.fire = None;
            self.fire_ready = false;
        }
        let seconds = elapsed as f32 * 1e-9;
        let angle = self.comfort.angle(actions.turn, seconds);
        // Rise quickly during artificial motion, release more gently. The
        // tracked head never contributes and discontinuities clear the mask.
        let shade = self.comfort.vignette();
        if !active || elapsed == 0 || shade == 0. || self.combat.started && self.combat.health == 0
        {
            self.vignette = 0.;
        } else {
            let travel = self.body.speed().hypot(self.body.vz.abs()) / 3.;
            let spin = if smooth { actions.turn.abs() * 1.6 } else { 0. };
            let target = shade * travel.max(spin).clamp(0., 1.);
            let rate = if target > self.vignette { 18. } else { 9. };
            self.vignette += (target - self.vignette) * (1. - (-seconds * rate).exp());
            if self.vignette < 0.001 {
                self.vignette = 0.;
            }
        }
        let mut shoot = false;
        let mut anchor = self.anchor.map_or([0.; 3], |a| a.1);
        if angle != 0. {
            // Counter-rotate the tracking origin around the current head,
            // so a turn does not orbit a player who is leaning.
            let (s, c) = angle.sin_cos();
            let dx = p.x - anchor[0];
            let dy = -p.z - anchor[1];
            anchor[0] = p.x - (c * dx - s * dy);
            anchor[1] = -p.z - (s * dx + c * dy);
            self.anchor = Some((input.recenters, anchor));
            self.yaw = (self.yaw + angle) % std::f32::consts::TAU;
        }
        // One sampled weapon pose drives the mesh, optic, barrel and fire
        // events. Leave the original input available for menu pointers.
        let mut posed = *input;
        let index = usize::from(!self.comfort.lefty());
        let [support, gun] = self.comfort.hands(input);
        let free = !self.kit.busy()
            && self.body.tether.is_none()
            && !self.combat.pending_power
            && !input.hands[0].down(XrButton::Secondary)
            && (!self.combat.started || self.combat.health > 0);
        if active {
            posed.hands[index] = self.aim.sample(
                self.combat.aiming,
                self.combat.arsenal.id(),
                gun,
                support,
                seconds,
                free,
            );
        }
        let gun_tracked = active && gun.active && gun.tracked;
        let next = actions.pressed[NEXT];
        let prev = actions.pressed[PREV];
        if self.combat.practice.is_none() && gun_tracked {
            self.change_weapon(selection, (next != prev).then_some(next));
        } else if self.combat.practice.is_some()
            && (next != prev || selection.is_some_and(|id| id != self.combat.arsenal.id()))
        {
            actions.pressed[NEXT] = true;
            actions.pressed[PREV] = false;
            self.kit.clear();
            self.fire_ready = false;
        }
        let loading = self.magazine_input(&posed, now, live, actions.pressed[RELOAD]);
        if self.combat.aiming.reload() != crate::aim::Reload::Arcade {
            actions.pressed[RELOAD] = false;
        }
        if loading || wheel {
            self.fire_ready = false;
            self.practice_input.fire = None;
            if loading {
                self.cancel_hook();
            }
        }
        let input = &posed;
        let gestures =
            active && !loading && !wheel && (smooth || angle == 0.) && !self.aim.supported;
        self.sample_jab(input, now, anchor, gestures);
        let gain = self.movement_gain(input, active, actions.pressed[SPRINT]);
        if self.combat.practice.is_some() {
            let mut view = self.update_practice(input, active, elapsed, actions, anchor, gain);
            self.decorate(&mut view);
            return view;
        }
        if tracked {
            if start && self.start_ready && !self.combat.running() {
                if self.combat.in_court() {
                    self.body = self.combat.arsenal.exit_court();
                }
                self.combat.start(&self.body);
                self.feedback.play("deploy", None, 0.7, 1.);
                self.feedback.pulse(0, 0.34, 55);
                self.feedback.pulse(1, 0.34, 55);
            }
            self.start_ready = !start;
        } else {
            self.start_ready = false;
        }
        let [left, right] = self.comfort.hands(input);
        let tracked = active && right.active && right.tracked;
        if tracked {
            let fire = right.down(XrButton::Trigger);
            if actions.pressed[RELOAD] {
                self.combat.pending_reload = true;
            }
            self.fire_ready |= !fire;
            shoot = self.fire_ready && fire;
        } else {
            // A lost gun must not swallow a queued cast from the other hand.
            let cast = self.combat.pending_power;
            self.combat.cancel();
            self.combat.pending_power = cast;
            self.fire_ready = false;
        }
        shoot |= self.sweep.sample(
            input,
            right.grip.position,
            now,
            tracked
                && gestures
                && !self.disable_melee
                && self.combat.arsenal.id() == rogue_shooter_exact::arsenal::FANG
                && (!self.combat.started || self.combat.health > 0)
                && !right.down(XrButton::Trigger),
        );
        let mut view = self.view(anchor, right, tracked);
        self.shooting_origin(&mut view, elapsed);
        if shoot {
            self.combat.aim(&view);
        }
        if active {
            let feet = input.hands[0];
            let stick = feet.stick;
            let walking = feet.active && feet.tracked;
            let launcher_tracked = left.active && left.tracked && !loading;
            let held = launcher_tracked && left.down(XrButton::Trigger);
            let power = feet.down(XrButton::Secondary);
            self.combat.launcher = launcher_tracked.then(|| launcher(view.origin, left));
            self.combat.pending_power = launcher_tracked
                && walking
                && self.combat.running()
                && (self.combat.pending_power || (self.power_ready && power));
            self.power_ready = launcher_tracked && walking && !power;
            if !launcher_tracked || (self.combat.started && self.combat.health == 0) {
                self.cancel_hook();
            } else {
                if held && self.hook_ready {
                    let (start, dir) = launcher(view.origin, left);
                    self.pending_cast =
                        Some(self.body.hand_cast(start, dir, self.tick.wrapping_add(1)));
                }
                self.hook_ready = !held;
            }
            let alive = !self.combat.started || self.combat.health > 0;
            let available = |action| {
                let hand = input.hands[self.controls.bindings.hand(action)];
                alive && walking && hand.active && hand.tracked
            };
            // A tap between two 60 Hz steps must survive a display frame.
            self.pending_jump = available(JUMP) && (self.pending_jump || actions.pressed[JUMP]);
            self.pending_slide = available(SLIDE) && (self.pending_slide || actions.pressed[SLIDE]);
            self.pending_dodge = available(DODGE) && (self.pending_dodge || actions.pressed[DODGE]);
            let forward = input.head.forward();
            let yaw = self.yaw + forward.x.atan2(-forward.z);
            // Feed the original collision controller at 60 Hz even at 90/120 Hz.
            self.remainder += elapsed * 60;
            while self.remainder >= 1_000_000_000 {
                self.remainder -= 1_000_000_000;
                let (s, c) = self.yaw.sin_cos();
                let [ox, oy, oz, _] = self.origin(anchor);
                let head = [ox + c * p.x - s * p.z, oy - s * p.x - c * p.z, oz + p.y];
                let look = [
                    c * forward.x - s * forward.z,
                    -s * forward.x - c * forward.z,
                    forward.y,
                ];
                self.history.capture(&self.body, &self.combat, None);
                self.combat.step_in_view(
                    &self.body,
                    head,
                    look,
                    self.jab.pending.take(),
                    &mut self.feedback,
                );
                if let Some(body) = self.combat.transfer.take() {
                    self.body = body;
                    self.pace = Pace::Blocked;
                    self.history.reset();
                    self.jab.reset();
                    self.sweep.reset();
                    self.cancel_hook();
                    continue;
                }
                if shoot && self.remainder >= 1_000_000_000 {
                    self.combat.aim(&view);
                }
                if self.combat.started && self.combat.health == 0 {
                    self.cancel_hook();
                    self.pending_jump = false;
                    self.pending_slide = false;
                    self.pending_dodge = false;
                    self.pace = Pace::Blocked;
                    self.body.vx = 0.;
                    self.body.vy = 0.;
                    continue;
                }
                if !walking {
                    self.body.vx = 0.;
                    self.body.vy = 0.;
                    if self.body.grounded {
                        continue;
                    }
                }
                self.tick = self.tick.wrapping_add(1);
                if self.combat.running() {
                    self.body.dodge_cooldown = self.combat.body.dodge_cooldown;
                }
                let before = self.body;
                let cast = self.pending_cast.take();
                let control = Control {
                    tick: self.tick,
                    yaw,
                    side: stick.x * gain,
                    forward: stick.y * gain,
                    sprint: matches!(self.pace, Pace::Sprint(_)),
                    tactical: self.pace == Pace::Tactical,
                    slide: std::mem::take(&mut self.pending_slide),
                    slide_held: actions.slide_held && walking,
                    dodge: std::mem::take(&mut self.pending_dodge),
                    haste: self.combat.has(2),
                    air_jump: self.combat.has(0),
                    jump: std::mem::take(&mut self.pending_jump),
                    jump_held: actions.jump_held && walking,
                    grapple: cast.is_some() || (held && before.tether.is_some()),
                    ..Default::default()
                };
                self.body.step_with_cast(control, cast);
                rogue_shooter_exact::arena::confine(&mut self.body, self.combat.in_court());
                if self.body.dodging() && !before.dodging() {
                    self.feedback.play("dodge", None, 0.75, 1.);
                    self.feedback
                        .pulse(self.controls.bindings.hand(DODGE), 0.42, 40);
                }
                if self.body.mode() == "SLIDE" && before.mode() != "SLIDE" {
                    self.feedback.play("slide", None, 0.75, 1.);
                    self.feedback
                        .pulse(self.controls.bindings.hand(SLIDE), 0.29, 66);
                }
                if cast.is_some() {
                    let (start, _) = launcher(view.origin, left);
                    self.feedback.play("grapple", Some(start), 0.8, 1.);
                    if self.body.tether.is_some() {
                        self.feedback.equipment(0, 0.64, 64);
                    } else {
                        self.feedback.equipment(0, 0.18, 19);
                    }
                } else if before.tether.is_some() && self.body.tether.is_none() {
                    self.feedback.equipment(0, 0.24, 25);
                }
                self.feedback
                    .movement(before, self.body, &mut self.stride, self.tick);
            }
        } else {
            self.body.vx = 0.;
            self.body.vy = 0.;
            self.remainder = 0;
        }
        let mut view = self.view(anchor, right, tracked);
        if active && left.active && left.tracked && !self.aim.supported {
            let (start, dir) = launcher(view.origin, left);
            if !self.combat.started || self.combat.health > 0 {
                let cable = self.body.cable().or_else(|| {
                    if !self.hook_ready {
                        return None;
                    }
                    self.body
                        .hand_cast(start, dir, self.tick.wrapping_add(1))
                        .point()
                        .map(|p| (p, 0.))
                });
                view.hook = cable.map(|(end, extension)| Hook {
                    start,
                    end,
                    extension,
                    attached: self.body.tether.is_some(),
                    tick: self.tick,
                });
            }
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
        self.decorate(&mut view);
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
    fn view(&self, anchor: [f32; 3], right: host::input::XrController, tracked: bool) -> View {
        let origin = self.origin(anchor);
        let grip = right.grip.position;
        let mut gun = [right.aim.right(), right.aim.forward(), right.aim.up(), grip]
            .map(|v| [v.x, v.y, v.z, 0.]);
        let arsenal = &self.combat.arsenal;
        gun[3][3] = arsenal.id() as f32;
        gun[0][3] = if tracked && arsenal.reload() == 0 {
            (1. - arsenal.flash() as f32 / if arsenal.id() == 6 { 18. } else { 5.1 }).max(0.)
        } else {
            0.
        };
        gun[1][3] = arsenal.reload() as f32 / 104.;
        gun[2][3] = self.combat.barrier as f32 / 30.;
        View {
            wheel: None,
            magazine: None,
            supported: self.aim.supported,
            tactical: self.pace == Pace::Tactical,
            origin,
            hook: None,
            board: None,
            waypoint: None,
            gun,
            left: None,
            weapon: tracked.then_some(arsenal.id()),
        }
    }
}

#[cfg(test)]
mod melee_tests {
    use super::*;
    use exact_game_core::math::Vec3;
    use rogue_shooter_exact::crosswind::{Difficulty, Mode, COUNTDOWN};

    fn jab(p: &mut Player, interrupted: bool) -> usize {
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for h in &mut input.hands {
            h.active = true;
            h.tracked = true;
        }
        let mut hits = 0;
        for i in 0..24 {
            let hand = &mut input.hands[0];
            hand.grip.position = Vec3::new(
                -0.16,
                -0.23,
                -0.22 - 0.026 * ((i - 4i64).clamp(0, 11) as f32),
            );
            hand.tracked = !interrupted || (i < 6 || i > 14);
            p.update(&input, true, 1, i * 11_111_111);
            if p.feedback.sounds.iter().any(|s| s.name == "knock") {
                hits += 1;
                assert!(p.feedback.pulses[0].unwrap().strength > 0.45);
            }
        }
        hits
    }

    #[test]
    fn physical_punch_respects_teams_and_spawn_protection() {
        for seat in [1, 2] {
            let mut p = Player::practice(Mode::Teams, Difficulty::Standard);
            let m = &mut p.combat.practice.as_mut().unwrap().live;
            m.tick = COUNTDOWN;
            m.players[seat].pawn.pos = m.players[0].pawn.pos + Vec3::new(-0.16, 1.1, 0.);
            m.players[seat].shield = if seat == 1 { 75 } else { 0 };
            assert_eq!(jab(&mut p, false), 0);
            assert_eq!(
                p.combat.practice.as_ref().unwrap().live.players[seat].hp,
                100
            );
        }
    }

    #[test]
    fn physical_punch_during_reload_requires_uninterrupted_tracking() {
        for interrupted in [true, false] {
            let mut p = Player::default();
            p.combat.start(&p.body);
            p.combat.horde = Default::default();
            p.combat.reload = 12;
            let b = &mut p.combat.horde.bots[0];
            b.kind = 2;
            b.x = p.body.x - 0.16;
            b.y = p.body.y + 1.35;
            b.z = p.body.eye() - 1.;
            b.hp = 100;
            b.max_hp = 100;
            assert_eq!(jab(&mut p, interrupted), usize::from(!interrupted));
            assert_eq!(
                p.combat.horde.bots[0].hp,
                if interrupted { 100 } else { 58 }
            );
            assert!(p.combat.reload > 12);
            assert_eq!(p.combat.shots, 0);
        }
    }

    #[test]
    fn physical_punch_in_local_practice_can_score_without_ammo() {
        let mut p = Player::practice(Mode::Teams, Difficulty::Standard);
        let m = &mut p.combat.practice.as_mut().unwrap().live;
        m.tick = COUNTDOWN;
        m.players[1].pawn.pos = m.players[0].pawn.pos + Vec3::new(-0.16, 1.1, 0.);
        m.players[1].hp = 40;
        assert_eq!(jab(&mut p, false), 1);
        let m = &p.combat.practice.as_ref().unwrap().live;
        assert_eq!(m.score(0), 1);
        assert_eq!(m.players[0].ammo, [24, 16]);
        assert_eq!(m.players[0].shots, 0);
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
    fn overslop_slide_jump_dodge_activates_once_and_freezes_without_focus() {
        let mut p = Player::default();
        let mut input = hands();
        p.combat.start(&p.body);
        p.update(&input, true, 1, 0);
        input.hands[0].stick.y = 1.;
        let mut cues = 0;
        for frame in 1..=44 {
            input.hands[0].buttons = match frame {
                1 => XrButton::Stick.bit(),
                30 => XrButton::Squeeze.bit(),
                _ => 0,
            };
            input.hands[1].buttons = match frame {
                33 => XrButton::Secondary.bit(),
                38 => XrButton::Squeeze.bit(),
                _ => 0,
            };
            p.update(&input, true, 1, frame * 17_000_000);
            if frame == 32 {
                assert_eq!(p.combat.drive.links(), 1);
            }
            if frame == 36 {
                assert_eq!(p.combat.drive.links(), 2);
            }
            if p.feedback.sounds.iter().any(|cue| cue.name == "overslop") {
                cues += 1;
                assert!(p.feedback.pulses.iter().all(Option::is_some));
            }
        }
        assert_eq!(cues, 1);
        let active = p.combat.drive;
        let duration = rogue_shooter_exact::drive::DURATION;
        assert!((duration - 7..duration).contains(&active.active));
        assert!(p.listener(&input, [4; 3], false).score[2] > 0.);
        assert_eq!(p.listener(&input, [4; 3], true).score[2], 0.);
        p.update(&input, false, 2, 900_000_000);
        assert_eq!(p.combat.drive, active);
        assert!(p.feedback.sounds.is_empty());
    }

    #[test]
    fn overslop_launch_plate_is_distinct_from_a_fast_jump() {
        let mut p = Player::default();
        p.combat.start(&p.body);
        for (vz, speed, links) in [
            (8., 4., 0),
            (0., 0., 0),
            (8., 8., 1),
            (0., 0., 1),
            (23., 8., 2),
        ] {
            p.body.vz = vz;
            p.body.vy = speed;
            p.combat.step(&p.body);
            assert_eq!(p.combat.drive.links(), links);
        }
        for _ in 0..rogue_shooter_exact::drive::WINDOW {
            p.combat.step(&p.body);
        }
        assert_eq!(p.combat.drive.links(), 0);
    }

    #[test]
    fn grips_trigger_dodge_and_running_slide_once() {
        let mut p = Player::default();
        let mut input = hands();
        p.update(&input, true, 1, 0);
        input.hands[1].buttons = XrButton::Squeeze.bit();
        p.update(&input, true, 1, 17_000_000);
        assert!(p.body.dodging());
        for frame in 2..50 {
            p.update(&input, true, 1, frame * 17_000_000);
        }
        assert!(!p.body.dodging());
        p.body.vy = 7.;
        input.hands[0].stick.y = 1.;
        input.hands[0].buttons = XrButton::Squeeze.bit();
        p.update(&input, true, 1, 50 * 17_000_000);
        assert_eq!(p.body.mode(), "SLIDE");
    }

    #[test]
    fn jump_tap_survives_between_ticks_without_switching_weapons() {
        let mut p = Player::default();
        let mut input = hands();
        p.update(&input, true, 1, 0);
        input.hands[1].buttons = XrButton::Secondary.bit();
        p.update(&input, true, 1, 8_000_000);
        input.hands[1].buttons = 0;
        p.update(&input, true, 1, 17_000_000);
        assert!(p.body.vz > 7. && !p.body.grounded);
        assert_eq!(p.combat.arsenal.id(), 4);
        assert!(p.feedback.sounds.iter().any(|s| s.name == "jump"));
        for i in 2..60 {
            p.update(&input, true, 1, i * 17_000_000);
        }
        assert!(p.body.grounded);
    }

    #[test]
    fn jump_and_run_match_at_90_and_120_hz_and_held_jump_does_not_repeat() {
        let run = |hz: i64| {
            let mut p = Player::default();
            let mut input = hands();
            p.update(&input, true, 1, 0);
            input.hands[0].stick.y = 1.;
            input.hands[0].buttons = XrButton::Stick.bit();
            input.hands[1].buttons = XrButton::Secondary.bit();
            let mut jumps = 0;
            for i in 1..=hz {
                p.update(&input, true, 1, i * 1_000_000_000 / hz);
                jumps += p
                    .feedback
                    .sounds
                    .iter()
                    .filter(|s| s.name == "jump")
                    .count();
            }
            assert_eq!(jumps, 1);
            assert!(p.body.grounded && p.body.y > 3.);
            p.body
        };
        assert_eq!(run(90), run(120));
    }
    #[test]
    fn remapped_jump_cancels_on_tracking_or_focus_loss_until_release() {
        for lose_focus in [false, true] {
            let mut p = Player::default();
            let mut input = hands();
            let default = p.controls.bindings;
            p.controls.bindings.change(JUMP, -1, default);
            p.update(&input, true, 1, 0);
            input.hands[1].buttons = XrButton::Squeeze.bit();
            p.update(&input, true, 1, 8_000_000);
            assert!(p.pending_jump);
            input.hands[1].tracked = lose_focus;
            p.update(&input, !lose_focus, 1, 10_000_000);
            input.hands[1].tracked = true;
            input.hands[1].stick.y = 1.;
            p.update(&input, true, 1, 28_000_000);
            p.update(&input, true, 1, 45_000_000);
            assert!(p.body.grounded && !p.pending_jump);
            assert_eq!(p.combat.arsenal.id(), 4);
            input.hands[1].stick.y = 0.;
            input.hands[1].buttons = 0;
            p.update(&input, true, 1, 62_000_000);
            input.hands[1].buttons = XrButton::Squeeze.bit();
            p.update(&input, true, 1, 79_000_000);
            assert!(!p.body.grounded);
        }
    }
    #[test]
    fn tactical_sprint_double_click_scores_a_running_jump_at_both_cadences() {
        for hz in [90, 120] {
            let mut p = Player::default();
            let mut input = hands();
            p.combat.start(&p.body);
            for i in 0..=hz / 2 {
                input.hands[0].stick.y = f32::from(i > 0);
                input.hands[0].buttons = if i == 1 || i == hz / 6 {
                    XrButton::Stick.bit()
                } else {
                    0
                };
                input.hands[1].buttons = if i == hz / 2 - 5 {
                    XrButton::Secondary.bit()
                } else {
                    0
                };
                p.update(&input, true, 1, i * 1_000_000_000 / hz);
                if i == hz / 2 - 6 {
                    assert_eq!(p.body.mode(), "TAC SPRINT", "{hz} Hz");
                }
            }
            assert_eq!(p.combat.drive.links(), 1);
            assert!(!p.body.grounded);
        }
    }

    #[test]
    fn tactical_sprint_can_charge_pacemaker_from_standing() {
        use rogue_shooter_exact::build::defense::PACEMAKER;
        let mut p = Player::default();
        let mut input = hands();
        p.combat.start(&p.body);
        // Leave the spawn road clear for an uninterrupted 30 m run.
        p.combat.horde = Default::default();
        p.combat.wait = 300;
        p.combat.defense.rank[PACEMAKER] = 1;
        p.combat.health = 50;
        for i in 0..=180 {
            input.hands[0].stick.y = f32::from(i > 0);
            input.hands[0].buttons = if matches!(i, 1 | 8) {
                XrButton::Stick.bit()
            } else {
                0
            };
            p.update(&input, true, 1, i * 16_666_667);
            if i == 120 {
                assert_eq!(p.combat.health, 50);
            }
        }
        assert_eq!(p.combat.health, 53);
    }

    #[test]
    fn sprint_rebind_and_cancellation_do_not_leak_taps() {
        for cancel in ["click", "center", "pause", "focus", "lost", "timeout"] {
            let mut p = Player::default();
            // Move sprint to the right grip and check that the feedback follows.
            let keys = p.controls.bindings;
            p.controls.bindings.change(SPRINT, 5, keys);
            let mut input = hands();
            p.update(&input, true, 1, 0);
            input.hands[0].stick.y = 1.;
            for i in 1..=26 {
                let second = if cancel == "timeout" { 20 } else { 6 };
                input.hands[1].buttons = if i == 1 || i == second || (i == 10 && cancel == "click")
                {
                    XrButton::Squeeze.bit()
                } else {
                    0
                };
                input.hands[1].tracked = cancel != "lost" || i != 9;
                input.hands[0].stick.y = f32::from(cancel != "center" || i != 9);
                let time = i * 16_666_667;
                if cancel == "pause" && i == 9 {
                    p.paused(&input, 1, time);
                    continue;
                }
                let view = p.update(&input, cancel != "focus" || i != 9, 1, time);
                if i == second && cancel != "timeout" {
                    assert!(view.tactical);
                    assert!(p.feedback.pulses[1].unwrap().strength > 0.4);
                }
                if i >= 10 {
                    assert!(!view.tactical, "{cancel}");
                }
            }
            assert!(p.body.speed() <= 2.53, "{cancel}");
        }
    }

    #[test]
    fn crosswind_double_click_uses_the_arenas_own_speed_cap() {
        use rogue_shooter_exact::crosswind::{Difficulty, Mode, COUNTDOWN};
        let mut p = Player::practice(Mode::Teams, Difficulty::Standard);
        p.combat.practice.as_mut().unwrap().live.tick = COUNTDOWN;
        let mut input = hands();
        for i in 0..=28 {
            input.hands[0].stick.y = f32::from(i > 0);
            input.hands[0].buttons = if matches!(i, 3 | 9) {
                XrButton::Stick.bit()
            } else {
                0
            };
            p.update(&input, true, 1, i * 16_666_667);
        }
        let v = p.combat.practice.as_ref().unwrap().live.players[0].pawn.vel;
        assert!((v.x.hypot(v.y) - 12.8).abs() < 0.1, "{v:?}");
    }

    #[test]
    fn sprint_click_latches_for_one_run() {
        let mut p = Player::default();
        let mut input = hands();
        p.update(&input, true, 1, 0);
        input.hands[0].stick.y = 1.;
        for i in 1..=20 {
            input.hands[0].buttons = if i == 1 { XrButton::Stick.bit() } else { 0 };
            p.update(&input, true, 1, i * 17_000_000);
        }
        assert!(p.body.speed() > 4.);
        input.hands[0].stick.y = 0.;
        p.update(&input, true, 1, 21 * 17_000_000);
        input.hands[0].stick.y = 1.;
        for i in 22..=36 {
            p.update(&input, true, 1, i * 17_000_000);
        }
        assert!(p.body.speed() < 2.6);
    }

    #[test]
    fn both_directions_wrap_once_and_never_snap_on_the_same_deflection() {
        let mut p = Player::default();
        let mut input = hands();
        let mut now = 0;
        let mut frame = |x, y| {
            input.hands[1].stick.x = x;
            input.hands[1].stick.y = y;
            now += 16_666_667;
            p.update(&input, true, 1, now).weapon
        };
        assert_eq!(frame(0., 0.), Some(4));
        for (y, ids) in [
            (1., [1, 2, 3, 5, 6, 7, 0, 4]),
            (-1., [0, 7, 6, 5, 3, 2, 1, 4]),
        ] {
            for id in ids {
                assert_eq!(frame(0.2, y), Some(id));
                assert_eq!(frame(0., y), Some(id));
                assert_eq!(frame(1., 0.), Some(id));
                frame(0., 0.);
            }
        }
        assert_eq!(p.yaw, 0.);
    }

    #[test]
    fn physical_reload_needs_a_fresh_grab_and_dock() {
        use exact_game_core::math::Vec3;
        let mut p = Player::default();
        p.combat.aiming.change(6, 2);
        p.combat.ammo = 0;
        let mut input = hands();
        input.hands[1].grip.position = Vec3::new(0.12, -0.2, -0.4);
        let mut now = 0;
        let mut step = |p: &mut Player, buttons, grab, at, tracked| {
            input.hands[1].buttons = buttons;
            input.hands[0].grip.position = at;
            input.hands[0].tracked = tracked;
            input.hands[0].buttons = if grab { XrButton::Squeeze.bit() } else { 0 };
            now += 16_666_667;
            p.update(&input, true, 1, now);
        };
        let hip = Vec3::new(-0.22, -0.58, -0.21);
        let well = Vec3::new(0.12, -0.34, -0.42);
        for _ in 0..130 {
            step(&mut p, 0, false, hip, true);
        }
        assert_eq!(p.combat.ammo, 0);
        step(&mut p, XrButton::Stick.bit(), false, hip, true);
        step(&mut p, 0, true, hip, true);
        step(&mut p, 0, true, hip, false);
        for _ in 0..110 {
            step(&mut p, 0, true, well, true);
        }
        assert_eq!(p.combat.ammo, 0);
        step(&mut p, 0, false, hip, true);
        step(&mut p, 0, true, hip, true);
        step(&mut p, 0, true, well, true);
        for _ in 0..55 {
            step(&mut p, 0, false, well, true);
        }
        assert_eq!(p.combat.ammo, 12);
    }
    #[test]
    fn assisted_reload_seats_every_ranged_weapon_with_either_hand() {
        use exact_game_core::math::Vec3;
        for id in [0, 1, 2, 3, 4, 5, 7] {
            for lefty in [false, true] {
                let mut p = Player::default();
                if lefty {
                    p.comfort.change(5, 1);
                }
                p.combat.arsenal.select(id);
                p.combat.aiming.change(6, 1);
                p.combat.ammo = 0;
                let mut input = hands();
                let hand = usize::from(lefty);
                let sign = if lefty { -1. } else { 1. };
                input.hands[1 - hand].grip.position = Vec3::new(0.12 * sign, -0.2, -0.4);
                for i in 0..120 {
                    input.hands[hand].grip.position = match i {
                        0..=57 => Vec3::new(-0.3 * sign, -0.1, -0.3),
                        58..=60 => Vec3::new(-0.22 * sign, -0.58, -0.21),
                        _ => Vec3::new(0.12 * sign, -0.34, -0.5),
                    };
                    let v = p.update(&input, true, 1, i * 16_666_667);
                    if i == 60 {
                        assert!(v.magazine.unwrap().carrying);
                        assert_eq!(p.combat.ammo, 0);
                    }
                }
                assert_eq!(p.combat.ammo, p.combat.capacity(), "slot {id}");
                assert_eq!(p.combat.reload, 0);
            }
        }
    }
    #[test]
    fn wheel_rejects_locked_slots_and_swaps_back_without_turning() {
        let mut p = Player::default();
        p.combat.start(&p.body);
        p.combat.inventory = (1 << 4) | (1 << 2);
        let mut input = hands();
        let mut now = 0;
        let mut choose = |x, y, frames| {
            for i in 0..=frames + 1 {
                now += 16_666_667;
                input.hands[0].buttons = if i > 0 && i <= frames {
                    XrButton::DpadLeft.bit()
                } else {
                    0
                };
                input.hands[1].stick.x = x;
                input.hands[1].stick.y = y;
                p.update(&input, true, 1, now);
            }
            assert_eq!(p.yaw, 0.);
            p.combat.arsenal.id()
        };
        assert_eq!(choose(0., 1., 16), 4);
        assert_eq!(choose(1., 0., 16), 2);
        assert_eq!(choose(0., 0., 16), 2);
        assert_eq!(choose(0., 0., 3), 4);
    }
    #[test]
    fn manual_reload_starts_on_right_click() {
        let mut player = Player::default();
        let mut input = hands();
        let mut now = 0;
        let mut frame = |button: Option<XrButton>| {
            input.hands[1].buttons = button.map_or(0, |b| b.bit());
            now += 16_666_667;
            player.update(&input, true, 1, now).weapon
        };
        assert_eq!(frame(None), Some(4));
        frame(Some(XrButton::Trigger));
        frame(None);
        frame(Some(XrButton::Stick));
        assert!(player
            .feedback
            .sounds
            .iter()
            .any(|s| s.name == "sidewinder-out"));
    }
    #[test]
    fn held_trigger_reloads_every_magazine_at_the_authored_rate() {
        use rogue_shooter_exact::{arsenal::STOCK, audio::RELOADS};
        for (id, capacity) in STOCK.into_iter().enumerate() {
            let mut player = Player::default();
            player.combat.arsenal.select(id);
            let mut input = hands();
            player.update(&input, true, 1, 0);
            input.hands[1].buttons = XrButton::Trigger.bit();
            let period = [7, 6, 15, 25, 13, 23, 18, 32][id];
            let duration = [104, 92, 115, 108, 66, 83, 0, 126][id];
            let next = capacity.max(3) * period + 1;
            let mut cues = Vec::new();
            let mut shots = Vec::new();
            for tick in 1..=next + duration {
                player.update(&input, true, 1, i64::from(tick) * 16_666_667);
                let gun = &player.combat.arsenal;
                if gun.flash() == 0 {
                    shots.push(tick);
                }
                if tick >= next && tick < next + duration {
                    assert!(gun.reload() > 0);
                    assert_eq!(gun.ammo(), if gun.reload() >= 72 { capacity } else { 0 });
                    for sound in &player.feedback.sounds {
                        cues.push(sound.name);
                        assert!(player.feedback.pulses[1].is_some());
                    }
                } else {
                    assert_eq!(gun.reload(), 0);
                }
            }
            assert_eq!(cues, RELOADS[id]);
            assert_eq!(shots.pop(), Some(next + duration));
            assert_eq!(
                shots,
                (0..capacity.max(3))
                    .map(|i| i * period + 1)
                    .collect::<Vec<_>>()
            );
            assert_eq!(player.combat.arsenal.ammo(), capacity.saturating_sub(1));
        }
    }
    #[test]
    fn reverse_cycle_preserves_stock_and_reload_freezes_on_focus_loss() {
        let mut p = Player::default();
        let mut input = hands();
        p.update(&input, true, 1, 0);
        input.hands[1].buttons = XrButton::Trigger.bit();
        p.update(&input, true, 1, 17_000_000);
        input.hands[1].buttons = 0;
        input.hands[1].stick.y = -1.;
        assert_eq!(p.update(&input, true, 1, 34_000_000).weapon, Some(0));
        input.hands[1].stick.y = 0.;
        p.update(&input, true, 1, 42_000_000);
        input.hands[1].stick.y = 1.;
        assert_eq!(p.update(&input, true, 1, 51_000_000).weapon, Some(4));
        assert_eq!(p.combat.arsenal.ammo(), 11);
        input.hands[1].stick.y = 0.;
        input.hands[1].buttons = XrButton::Stick.bit();
        p.update(&input, true, 1, 68_000_000);
        let mark = p.combat.arsenal.reload();
        assert_eq!(mark, 1);
        input.hands[1].buttons = 0;
        input.hands[1].stick.y = 1.;
        assert_eq!(p.update(&input, true, 1, 85_000_000).weapon, Some(4));
        input.hands[1].stick.y = 0.;
        let paused = p.combat.arsenal.reload();
        p.update(&input, false, 2, 102_000_000);
        p.update(&input, true, 3, 8_000_000_000);
        assert_eq!(p.combat.arsenal.reload(), paused);
        input.hands[1].buttons = 0;
        for i in 1..=70 {
            p.update(&input, true, 3, 8_000_000_000 + i * 17_000_000);
        }
        assert_eq!(p.combat.arsenal.ammo(), 12);
        assert_eq!(p.combat.arsenal.reload(), 0);
    }
    fn aim_at_cliff() -> XrInput {
        let mut input = hands();
        crate::inspect::cliff_pose(&mut input.hands[0]);
        input
    }
    #[test]
    fn grapple_left_trigger_swings_independently_and_release_keeps_momentum() {
        let mut player = Player::default();
        let mut input = aim_at_cliff();
        let sight = player.update(&input, true, 1, 0).hook.unwrap();
        assert_eq!(sight.extension, 0.);
        input.hands[0].buttons = XrButton::Trigger.bit();
        player.update(&input, true, 1, 17_000_000);
        let anchor = player
            .body
            .tether
            .expect("left hand should catch the cliff");
        assert!(anchor[0] < -3. && anchor[2] > 3.);
        assert_eq!(sight.end, anchor);
        assert!(player.feedback.sounds.iter().any(|s| s.name == "grapple"));
        assert!(player.feedback.pulses[0].is_some());
        input.hands[0].aim = Default::default();
        input.hands[1].buttons = XrButton::Trigger.bit();
        for i in 2..=24 {
            player.update(&input, true, 1, i * 17_000_000);
            assert_eq!(player.body.tether, Some(anchor));
            assert!(!player.feedback.sounds.iter().any(|s| s.name == "grapple"));
        }
        assert!(player.combat.arsenal.ammo() < 12);
        assert!(player.body.speed() > 8. && !player.body.grounded);
        let speed = player.body.speed();
        input.hands[0].buttons = 0;
        player.update(&input, true, 1, 25 * 17_000_000);
        assert!(player.body.tether.is_none() && player.body.speed() >= speed - 0.15);
    }

    #[test]
    fn grapple_loss_cancels_queued_and_live_casts_until_release() {
        for lost_focus in [false, true] {
            for time in [5_000_000, 17_000_000] {
                let mut player = Player::default();
                let mut input = aim_at_cliff();
                player.update(&input, true, 1, 0);
                input.hands[0].buttons = XrButton::Trigger.bit();
                player.update(&input, true, 1, time);
                assert_eq!(player.body.tether.is_some(), time > 16_000_000);
                input.hands[0].tracked = lost_focus;
                let view = player.update(&input, !lost_focus, 1, time + 1_000_000);
                assert!(view.hook.is_none() && player.body.tether.is_none());
                input.hands[0].tracked = true;
                for i in 1..=5 {
                    let view = player.update(&input, true, 1, time + i * 17_000_000);
                    assert!(view.hook.is_none() && player.body.tether.is_none());
                    assert!(!player.feedback.sounds.iter().any(|s| s.name == "grapple"));
                }
                input.hands[0].buttons = 0;
                player.update(&input, true, 1, time + 110_000_000);
                input.hands[0].buttons = XrButton::Trigger.bit();
                player.update(&input, true, 1, time + 127_000_000);
                assert!(player.body.tether.is_some());
            }
        }
    }
    #[test]
    fn grapple_miss_cannot_attach_when_aim_changes_before_tick() {
        let mut player = Player::default();
        let mut input = aim_at_cliff();
        let cliff = input.hands[0].aim;
        let q = &mut input.hands[0].aim.rotation;
        q.x = std::f32::consts::FRAC_1_SQRT_2;
        q.y = 0.;
        q.z = 0.;
        q.w = q.x;
        assert!(player.update(&input, true, 1, 0).hook.is_none());
        input.hands[0].buttons = XrButton::Trigger.bit();
        player.update(&input, true, 1, 5_000_000);
        input.hands[0].aim = cliff;
        let mut sounds = 0;
        for i in 1..=42 {
            let view = player.update(&input, true, 1, i * 17_000_000);
            sounds += player
                .feedback
                .sounds
                .iter()
                .filter(|s| s.name == "grapple")
                .count();
            if i == 1 {
                assert!(view.hook.as_ref().unwrap().end[2] > 80.);
            }
            if i == 42 {
                assert!(view.hook.is_none());
            }
            assert!(player.body.tether.is_none() && player.body.grounded);
        }
        assert_eq!(sounds, 1);
    }
    #[test]
    fn grapple_uses_the_same_physics_at_90_and_120_hz() {
        let swing = |hz: i64| {
            let mut player = Player::default();
            let mut input = aim_at_cliff();
            player.update(&input, true, 1, 0);
            for frame in 1..=hz {
                input.hands[0].buttons = if frame <= hz / 2 {
                    XrButton::Trigger.bit()
                } else {
                    0
                };
                player.update(&input, true, 1, frame * 1_000_000_000 / hz);
            }
            assert_eq!(player.tick, 60);
            assert!(player.body.tether.is_none() && player.body.x < -1.);
            player.body
        };
        assert_eq!(swing(90), swing(120));
    }

    #[test]
    fn grapple_crosses_the_old_spawn_radius_without_losing_momentum() {
        let mut p = Player::default();
        let mut input = hands();
        p.update(&input, true, 1, 0);
        let radius = 100.;
        p.body.y = radius - 0.01;
        p.body.z = 45.;
        p.body.grounded = false;
        p.body.vy = 14.;
        p.body.tether = Some([0., radius + 10., 50.]);
        input.hands[0].buttons = XrButton::Trigger.bit();
        p.hook_ready = false;
        p.update(&input, true, 1, 17_000_000);
        assert!(
            p.body.tether.is_some() && p.body.y > radius && p.body.vy > 10.,
            "{:?}",
            p.body
        );
    }

    #[test]
    fn grapple_can_aim_away_from_a_wall_when_the_left_glove_clips_it() {
        let mut body = Motion::default();
        body.x = 4.16;
        body.y = 8.25;
        let ray = [-0.96, 0., -0.28];
        let eye = [body.x, body.y, body.eye()];
        let from = [4.62, body.y, body.eye()];
        let ground = body
            .hand_cast(eye, ray, 1)
            .point()
            .expect("clear escape ray");
        assert_eq!(body.hand_cast(from, ray, 1).point(), Some(ground));
        assert!(body.hand_cast(from, [1., 0., 0.], 1).point().is_none());
    }

    #[test]
    fn comfort_turns_around_the_head_at_both_rates() {
        for hz in [90, 120] {
            let mut player = Player::default();
            let mut input = hands();
            player.comfort.change(0, 1);
            player.comfort.change(4, -1);
            player.update(&input, true, 1, 0);
            input.head.position.x = 0.3;
            input.hands[1].stick.x = 1.;
            for i in 1..=hz {
                let [x, y, _, yaw] = player
                    .update(&input, true, 1, i * 1_000_000_000 / hz)
                    .origin;
                assert!(
                    (x + 0.3 * yaw.cos() - 0.3).abs() < 0.0001
                        && (y - 0.3 * yaw.sin()).abs() < 0.0001
                );
            }
            assert!((player.yaw.to_degrees() - 90.).abs() < 0.001);
            assert!(player.vignette > 0.95);
            let before = player.yaw;
            player.update(&input, false, 2, 1_010_000_000);
            player.update(&input, true, 2, 1_020_000_000);
            assert_eq!(player.yaw, before);
            assert_eq!(player.vignette, 0.);
        }
    }

    #[test]
    fn comfort_hands_and_speed_leave_physical_bindings_in_place() {
        let mut player = Player::default();
        let mut input = hands();
        player.comfort.change(5, 1);
        player.comfort.change(3, 1);
        player.comfort.change(1, 1);
        input.hands[0].grip.position.x = -0.2;
        input.hands[1].grip.position.x = 0.25;
        player.update(&input, true, 1, 0);
        input.hands[0].stick.y = 1.;
        assert!((player.movement_gain(&input, true, false) - 0.225).abs() < 0.001);
        input.hands[0].buttons = XrButton::Trigger.bit();
        input.hands[1].stick.x = -1.;
        let v = player.update(&input, true, 1, 17_000_000);
        assert_eq!(v.gun[3][0], -0.2);
        assert_eq!(v.left.unwrap()[3][0], 0.25);
        assert!((v.origin[3].to_degrees() + 45.).abs() < 0.001);
        assert!(player.feedback.pulses[0].is_some() && player.feedback.pulses[1].is_none());
        assert!(player.body.tether.is_none());
    }
    #[test]
    fn comfort_turn_lock_and_room_motion_do_not_trigger_other_actions() {
        let mut p = Player::default();
        let mut input = hands();
        p.comfort.change(0, 1);
        p.comfort.change(4, -1);
        p.update(&input, true, 1, 0);
        input.head.position.x = 0.25;
        p.update(&input, true, 1, 10_000_000);
        assert_eq!(p.vignette, 0.);
        let id = p.combat.arsenal.id();
        input.hands[1].stick.x = 0.675;
        p.update(&input, true, 1, 20_000_000);
        assert!((p.yaw.to_degrees() - 0.45).abs() < 0.001);
        input.hands[1].stick.x = 0.;
        input.hands[1].stick.y = 1.;
        p.update(&input, true, 1, 30_000_000);
        assert_eq!(id, p.combat.arsenal.id());
        input.hands[1].stick.y = 0.;
        p.update(&input, true, 1, 40_000_000);
        input.hands[1].stick.y = 1.;
        p.update(&input, true, 1, 50_000_000);
        assert_ne!(id, p.combat.arsenal.id());
        input.hands[1].stick.y = 0.;
        p.update(&input, true, 1, 60_000_000);
        p.comfort.change(0, 1);
        input.hands[1].stick.x = -1.;
        let before = p.yaw;
        for i in 7..100 {
            p.update(&input, true, 1, i * 10_000_000);
        }
        assert_eq!(p.yaw, before);
        assert_eq!(p.vignette, 0.);
    }
    #[test]
    fn sight_zero_matches_the_baked_weapon() {
        let mut p = Player::default();
        let input = hands();
        for (id, mm) in [
            (0, 105.),
            (1, 75.4),
            (2, 103.),
            (3, 86.3),
            (4, 65.),
            (5, 68.),
            (7, 78.),
        ] {
            p.combat.arsenal.select(id);
            let v = p.view([0.; 3], input.hands[1], true);
            let (start, dir) = p.combat.barrel(&v);
            let target_z = p.body.eye() + 0.095 + mm * 0.001;
            let at = start[2] + (25. - start[1]) * dir[2] / dir[1];
            assert!(
                (at - target_z).abs() < 0.001,
                "slot {id} misses sight by {} mm",
                (at - target_z) * 1000.
            );
        }
    }

    #[test]
    fn aim_range_matches_actual_trigger_contacts_both_hands() {
        use exact_game_core::math::{Quat, Vec3};
        for id in [0, 1, 2, 3, 4, 5, 7] {
            for distance in [5, 10, 25, 50] {
                let mut p = Player::default();
                let mut input = hands();
                let hand = usize::from(distance <= 10);
                if hand == 0 {
                    p.comfort.change(5, 1);
                }
                p.combat.arsenal.select(id);
                p.combat.range.distance = distance;
                let [_, d, h] = p.combat.range.center();
                let gun = &mut input.hands[hand];
                let mount = crate::aim::mount(id, true);
                gun.aim.rotation = Quat::from_axis_angle(Vec3::X, (h - p.body.eye()).atan2(d));
                gun.grip.position = gun.aim.forward() * 0.38 - gun.aim.up() * mount.sight;
                let view = p.update(&input, true, 1, 0);
                let (_, point) = p.combat.sight(&view);
                let predicted = point.unwrap();
                assert!((predicted[2] - h).abs() < 0.12);
                input.hands[hand].buttons = XrButton::Trigger.bit();
                p.update(&input, true, 1, 17_000_000);
                assert_eq!(p.combat.range.last, Some(predicted), "gun {id} at {d} m");
            }
        }
    }

    #[test]
    fn moving_trigger_between_ticks_keeps_the_visible_sight_origin() {
        let mut p = Player::default();
        let mut input = hands();
        p.smoothing(true, 8_333_333);
        p.combat.range.distance = 5;
        input.hands[1].grip.position.z = -0.38;
        input.hands[1].grip.position.y = -0.16;
        p.update(&input, true, 1, 0);
        input.hands[0].stick.x = 1.;
        p.update(&input, true, 1, 16_666_667);
        input.hands[1].buttons = XrButton::Trigger.bit();
        let mut frame = p.update(&input, true, 1, 25_000_000);
        let simulated = frame.origin[0];
        p.smooth_view(&mut frame);
        assert!((simulated - frame.origin[0]).abs() > 0.001);
        let expected = p.combat.sight(&frame).1.unwrap();
        assert!(p.combat.range.last.is_none());
        input.hands[1].buttons = 0;
        p.update(&input, true, 1, 33_333_334);
        let actual = p.combat.range.last.unwrap();
        for i in 0..3 {
            assert!((expected[i] - actual[i]).abs() < 0.0001);
        }
    }

    #[test]
    fn aim_brace_releases_for_hook_and_lost_tracking() {
        use exact_game_core::math::{Quat, Vec3};
        let mut p = Player::default();
        let mut input = hands();
        p.combat.arsenal.select(1);
        input.hands[0].grip.position = Vec3::new(0., 0.018, -0.27);
        let view = p.update(&input, true, 1, 0);
        assert!(view.supported && view.left.is_none());
        input.hands[1].aim.rotation = Quat::from_axis_angle(Vec3::X, 0.02);
        let view = p.update(&input, true, 1, 11_111_111);
        assert!((0.001..0.012).contains(&view.gun[1][1]));
        input.hands[0].buttons = XrButton::Trigger.bit();
        let view = p.update(&input, true, 1, 22_222_222);
        assert!(!view.supported && view.left.is_some());
        p.combat.aiming.change(3, -1);
        input.hands[1].tracked = false;
        assert!(p.update(&input, true, 1, 33_333_333).weapon.is_none());
        input.hands[1].tracked = true;
        input.hands[1].aim.rotation = Quat::IDENTITY;
        p.combat.aiming.change(2, 1);
        let view = p.update(&input, true, 1, 44_444_444);
        assert!((view.gun[1][1] - 5f32.to_radians().sin()).abs() < 1e-5);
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
    fn repeated_clears_reach_the_court_and_return_to_the_same_basin_position() {
        let (mut p, _) = setup();
        let origin = p.body;
        let run = &mut p.combat;
        for wave in 1..=30 {
            assert_eq!(run.wave, wave);
            assert!(run.active());
            assert_eq!(run.in_court(), wave == 30);
            if wave == 21 {
                assert_eq!(run.horde.remaining(), 24);
            }
            if wave == 30 {
                assert_eq!(run.horde.bots[0].kind, 14);
            }
            assert_eq!(run.paint().data.len(), super::super::combat::BYTES);
            let before = run.horde;
            for bot in &mut run.horde.bots {
                bot.hp = 0;
            }
            assert!(run.arsenal.finish(&before, 0));
            let wallet = run.credits;
            let wait = run.wait;
            for _ in 0..wait {
                run.step(&p.body);
                if let Some(dest) = run.transfer.take() {
                    p.body = dest;
                }
            }
            assert_eq!(run.credits, wallet);
        }
        assert_eq!(run.wave, 31);
        assert_eq!((p.body.x, p.body.y), (origin.x, origin.y));
        assert!(!run.in_court());
    }
    #[test]
    fn shared_shop_prices_rerolls_defenses_and_magazine_upgrades() {
        let (mut p, _) = setup();
        let run = &mut p.combat;
        run.credits = 300;
        run.arsenal.browse(true, None, false);
        run.arsenal.browse(false, Some([1030., 710.]), true);
        assert_eq!(run.credits, 280);
        run.arsenal.browse(false, Some([640., 300.]), true);
        assert_eq!((run.credits, run.defense.count()), (195, 1));
        run.arsenal.browse(false, Some([640., 185.]), true);
        run.arsenal.browse(false, Some([1050., 300.]), true);
        assert_eq!((run.credits, run.tier[4], run.capacity()), (15, 2, 18));
        run.arsenal.browse(false, Some([1050., 300.]), true);
        assert_eq!(run.shop.message(), "NOT ENOUGH CR");
        assert_eq!(run.credits, 15);
        run.arsenal.browse(false, Some([1110., 78.]), true);
        assert!(!run.choosing);
    }
    #[test]
    fn build_pauses_both_clocks_and_a_purchase_never_fires_the_weapon() {
        let (mut p, mut input) = setup();
        let before = (p.tick, p.combat.time, p.combat.horde, p.combat.ammo);
        let mut frame = 2;
        let mut press = |p: &mut Player, buttons: u32, x: f32, y: f32, tracked: bool| {
            frame += 1;
            let hand = &mut input.hands[1];
            hand.buttons = buttons;
            hand.tracked = tracked;
            hand.aim.position.x = (x - 640.) * 2.5 / 1280.;
            hand.aim.position.y = (450. - y) * 2.5 / 1280.;
            p.update(&input, true, 1, frame * 17_000_000);
        };
        let a = XrButton::Primary.bit();
        let trigger = XrButton::Trigger.bit();
        press(&mut p, a | trigger, 640., 450., true);
        press(&mut p, trigger, 640., 450., true);
        assert!(p.combat.choosing);
        assert_eq!(p.combat.credits, 100);
        press(&mut p, 0, 640., 450., false);
        press(&mut p, trigger, 640., 450., true);
        assert_eq!(p.combat.credits, 100);
        press(&mut p, 0, 1030., 185., true);
        press(&mut p, trigger, 1030., 185., true);
        press(&mut p, 0, 640., 550., true);
        press(&mut p, trigger, 640., 550., true);
        assert_eq!((p.combat.power, p.combat.credits), (2, 15));
        assert!(p.feedback.pulses[1].is_some());
        press(&mut p, a | trigger, 640., 550., true);
        assert!(!p.combat.choosing);
        assert_eq!(
            before,
            (p.tick, p.combat.time, p.combat.horde, p.combat.ammo)
        );
        press(&mut p, trigger, 640., 550., true);
        assert_eq!(p.combat.ammo, before.3);
        input.hands[0].active = true;
        input.hands[0].tracked = true;
        input.hands[0].grip.position.x = -0.3;
        input.hands[0].grip.position.z = -0.42;
        input.hands[1].buttons = 0;
        p.update(&input, true, 1, (frame + 1) * 17_000_000);
        input.hands[0].buttons = XrButton::Secondary.bit();
        for i in 2..18 {
            p.update(&input, true, 1, (frame + i) * 17_000_000);
        }
        assert_eq!(p.combat.cast.kind, 2);
        assert!(p.combat.cast.center.x < -0.25 && p.combat.cast.center.y > 1.);
        assert!(p.combat.deploy > 400);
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
        for i in 5..=16 {
            p.update(&input, true, 1, i * 17_000_000);
        }
        input.hands[1].buttons = XrButton::Trigger.bit();
        p.update(&input, true, 1, 17 * 17_000_000);
        assert_eq!(p.combat.horde.remaining(), 0);
        for name in ["break", "win"] {
            assert!(p.feedback.sounds.iter().any(|s| s.name == name));
        }
        assert!(!p.combat.active());
        assert_eq!(
            (
                p.combat.credits,
                p.combat.kills,
                p.combat.round_pay,
                p.combat.wait
            ),
            (139, 1, 39, 160)
        );
        for _ in 0..160 {
            p.combat.step(&p.body);
        }
        assert!(
            p.combat.horde.remaining() > 9,
            "wave two must start after the clear"
        );
    }
    #[test]
    fn overslop_ko_pulses_once_and_only_damages_nearby_bots() {
        let (mut p, mut input) = setup();
        p.combat.horde = Default::default();
        p.combat.drive.active = 120;
        for (b, x) in p.combat.horde.bots.iter_mut().zip([0., 2., 8.]) {
            b.kind = 2;
            b.x = x;
            b.y = 5.;
            b.z = p.body.eye() + 0.10 - b.height() / 2.;
            b.hp = if x == 0. { 1 } else { 100 };
            b.max_hp = b.hp;
        }
        input.hands[1].buttons = XrButton::Trigger.bit();
        p.update(&input, true, 1, 51_000_000);
        assert_eq!(
            p.combat.horde.bots.each_ref().map(|b| b.hp)[..3],
            [0, 74, 100]
        );
        assert_eq!(p.combat.drive.pulse, rogue_shooter_exact::drive::PULSE);
        assert!(p
            .feedback
            .sounds
            .iter()
            .any(|s| s.name == "deploy" && s.at.is_some()));
        assert_eq!(p.feedback.pulses[0].unwrap().ms, 82);
        input.hands[1].buttons = 0;
        p.update(&input, true, 1, 68_000_000);
        assert!(!p.feedback.sounds.iter().any(|s| s.name == "deploy"));
        assert!(p.feedback.pulses[0].is_none());
    }
    #[test]
    fn arc_comet_chains_from_the_muzzle() {
        let (mut p, mut input) = setup();
        input.hands[1].stick.y = 1.;
        p.update(&input, true, 1, 51_000_000);
        input.hands[1].stick.y = 0.;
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
    fn controller_attacks_resolve_sweeps_blasts_and_piercing() {
        for (id, primary, secondary) in [
            (0, 20, 0),
            (2, 48, 24),
            (3, 85, 63),
            (5, 78, 78),
            (6, 95, 95),
            (7, 108, 36),
        ] {
            let (mut p, mut input) = setup();
            p.combat.arsenal.select(id);
            p.combat.horde = Default::default();
            for (index, b) in p.combat.horde.bots[..2].iter_mut().enumerate() {
                b.hp = 200;
                b.max_hp = 200;
                b.kind = 2;
                b.x = if index == 1 && id != 3 { 0.65 } else { 0. };
                b.y = if index == 1 && id == 3 { 5. } else { 3. };
                b.z = p.body.eye() + 0.1 - b.height() / 2.;
            }
            input.hands[1].buttons = XrButton::Trigger.bit();
            p.update(&input, true, 1, 51_000_000);
            let bots = &p.combat.horde.bots;
            assert_eq!(200 - bots[0].hp, primary, "primary {id}");
            assert_eq!(200 - bots[1].hp, secondary, "secondary {id}");
            assert_eq!(bots[0].burn > 0, matches!(id, 2 | 5));
            assert!(p.feedback.pulses.iter().all(Option::is_some));
        }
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
