use super::{feedback::Feedback, player::View};
use rogue_shooter_exact::{motion::Motion, vr, world, State};

pub const SLOTS: usize = 24;
const LINK_BYTES: usize = 32 * 3 * 16;
const BOT_BYTES: usize = 48 + LINK_BYTES;
pub const BYTES: usize = 16 + SLOTS * BOT_BYTES;

#[derive(Default, Clone)]
pub struct Combat {
    pub aiming: crate::aim::Settings,
    pub range: crate::aim::Range,
    pub practice: Option<Box<rogue_shooter_exact::crosswind::session::Session>>,
    pub transfer: Option<Motion>,
    pub started: bool,
    pub solo: bool,
    pub hurt: u32,
    pub confirm: u32,
    pub arsenal: vr::Arsenal,
    pub pending_reload: bool,
    pub pending_power: bool,
    pub launcher: Option<([f32; 3], [f32; 3])>,
    pending: Option<Shot>,
    pub effects: super::effects::Effects,
}
#[derive(PartialEq)]
pub struct Poses {
    pub data: Vec<u8>,
    pub shadows: Vec<[f32; 11]>,
    pub sockets: [[f32; 3]; SLOTS],
}
#[derive(Clone)]
struct Shot {
    muzzle: [f32; 3],
    grip: [f32; 3],
    dir: [f32; 3],
}

impl std::ops::Deref for Combat {
    type Target = State;
    fn deref(&self) -> &State {
        self.arsenal.state()
    }
}
impl std::ops::DerefMut for Combat {
    fn deref_mut(&mut self) -> &mut State {
        self.arsenal.state_mut()
    }
}
impl Combat {
    pub fn solo(seed: u32, entry: u32) -> Self {
        Self {
            started: true,
            solo: true,
            arsenal: vr::Arsenal::solo(seed, entry),
            ..Self::default()
        }
    }
    pub fn running(&self) -> bool {
        self.started && self.health > 0
    }
    pub fn active(&self) -> bool {
        self.health > 0 && self.horde.remaining() > 0
    }
    pub fn start(&mut self, body: &Motion) {
        if self.running() {
            return;
        }
        let id = self.arsenal.id();
        *self = Self {
            started: true,
            aiming: self.aiming,
            ..Default::default()
        };
        self.arsenal.select(id);
        self.arsenal.begin(*body);
    }
    pub fn cancel(&mut self) {
        self.disarm();
        self.arsenal.stop_flash();
    }
    pub fn disarm(&mut self) {
        self.pending = None;
        self.pending_reload = false;
        self.pending_power = false;
    }
    pub fn aim(&mut self, v: &View) {
        self.pending = Some(self.shot(v));
    }
    pub fn barrel(&self, v: &View) -> ([f32; 3], [f32; 3]) {
        let shot = self.shot(v);
        (shot.muzzle, shot.dir)
    }
    pub fn sight(&self, v: &View) -> ([f32; 3], Option<[f32; 3]>) {
        let Shot { muzzle, grip, dir } = self.shot(v);
        let stop = if let Some(session) = &self.practice {
            let vec = |[x, y, z]: [f32; 3]| exact_game_core::math::Vec3::new(x, y, z);
            session
                .live
                .vr_sight(vec(muzzle), vec(dir))
                .map(|p| [p.x, p.y, p.z])
        } else if !world::clear(grip, muzzle) {
            // Don't draw a laser backwards through the gun when the barrel
            // has clipped into cover. The firing check also refuses this ray.
            Some(muzzle)
        } else {
            self.range
                .intersect(muzzle, dir)
                .or_else(|| self.arsenal.sight(muzzle, dir))
        };
        (muzzle, stop)
    }
    fn shot(&self, v: &View) -> Shot {
        let [x, y, z, yaw] = v.origin;
        let (s, c) = yaw.sin_cos();
        let rotate = |[a, b, d, _]: [f32; 4]| [a * c - d * s, -a * s - d * c, b];
        let pos = rotate(v.gun[3]);
        let grip = [x + pos[0], y + pos[1], z + pos[2]];
        let dir = rotate(v.gun[1]);
        let up = rotate(v.gun[2]);
        let id = v.weapon.unwrap_or_else(|| self.arsenal.id());
        let mount = crate::aim::mount(id, self.aiming.holo());
        let muzzle = std::array::from_fn(|i| grip[i] + mount.reach * dir[i] + mount.bore * up[i]);
        // Intersect the optical axis at the zero distance. Preserve the
        // muzzle origin for nearby cover, contact effects and audio.
        let slope = (mount.sight - mount.bore) / (crate::aim::ZERO - mount.reach);
        let length = 1f32.hypot(slope);
        let dir = std::array::from_fn(|i| (dir[i] + slope * up[i]) / length);
        Shot { grip, muzzle, dir }
    }
    pub fn step(&mut self, body: &Motion) {
        self.step_in_view(
            body,
            [body.x, body.y, body.eye()],
            [0., 1., 0.],
            None,
            &mut Feedback::default(),
        );
    }
    pub fn step_in_view(
        &mut self,
        body: &Motion,
        eye: [f32; 3],
        forward: [f32; 3],
        punch: Option<vr::Strike>,
        feedback: &mut Feedback,
    ) {
        self.hurt = self.hurt.saturating_sub(1);
        self.confirm = self.confirm.saturating_sub(1);
        self.effects.advance();
        if self.started && self.health == 0 {
            self.cancel();
            return;
        }
        let mut before = self.horde;
        if self.started {
            let wave = self.wave;
            let launch = self
                .launcher
                .filter(|(at, _)| world::clear(eye, *at))
                .unwrap_or((eye, forward));
            let cast = std::mem::take(&mut self.pending_power);
            self.transfer = self.arsenal.advance(*body, forward, cast, launch);
            if self.events & (1 << 24) != 0 {
                feedback.play("overslop", None, 0.9, 1.);
                for hand in 0..2 {
                    feedback.pulse(hand, 0.72, 96);
                }
            }
            if self.events & (1 << 19) != 0 {
                feedback.play("cast", Some(launch.0), 0.85, 1.);
                feedback.equipment(0, 0.6, 74);
            }
            let c = self.cast;
            if c.impact == 1 || self.events & (1 << 20) != 0 {
                let cue = match (c.kind, c.impact) {
                    (1, 1) => "vortex",
                    (1, _) => "implosion",
                    (2, _) => "eruption",
                    _ => "thunder",
                };
                feedback.play(cue, Some([c.center.x, c.center.y, c.center.z]), 0.8, 1.);
                feedback.equipment(0, 0.45, 45);
            }
            if self.wave != wave {
                before = self.horde;
                feedback.play("deploy", None, 0.75, 1.);
            }
            if self.transfer.is_some() {
                self.cancel();
                return;
            }
        }
        let shot = self.pending.take();
        let id = self.arsenal.id();
        let old = self.arsenal.reload();
        let reload = std::mem::take(&mut self.pending_reload);
        let fired = if self.aiming.reload() == crate::aim::Reload::Arcade {
            self.arsenal.tick(shot.is_some(), reload)
        } else {
            self.arsenal.physical_tick(shot.is_some())
        };
        let new = self.arsenal.reload();
        for (mark, &cue) in [1, 49, 81]
            .into_iter()
            .zip(rogue_shooter_exact::audio::RELOADS[id])
        {
            if old < mark && new >= mark {
                feedback.play(cue, None, 0.78, 1.);
                feedback.equipment(1, if mark == 49 { 0.37 } else { 0.21 }, 25);
            }
        }
        if let Some(shot) = shot.filter(|_| fired) {
            let (cue, strength, ms) = [
                ("shot", 0.46, 31),
                ("arc", 0.51, 64),
                ("solar", 0.68, 60),
                ("void", 0.58, 74),
                ("sidewinder", 0.76, 36),
                ("wildfire", 0.81, 73),
                ("fang", 0.32, 35),
                ("breacher", 0.95, 93),
            ][id];
            feedback.play(cue, Some(shot.muzzle), 0.92, 1.);
            feedback.equipment(1, strength, ms);
            if world::clear(eye, shot.grip) && world::clear(shot.grip, shot.muzzle) {
                let before = self.horde.bots;
                let plate = (!self.started && id != rogue_shooter_exact::arsenal::FANG)
                    .then(|| self.range.intersect(shot.muzzle, shot.dir))
                    .flatten();
                let trace = if let Some(pos) = plate {
                    self.range.last = Some(pos);
                    self.confirm = 7;
                    feedback.play("hit", Some(pos), 0.8, 1.);
                    vr::Trace {
                        wall: Some(pos),
                        ..Default::default()
                    }
                } else {
                    self.arsenal.shoot(*body, shot.muzzle, shot.dir)
                };
                let mut damaged = before
                    .iter()
                    .zip(&self.arsenal.state().horde.bots)
                    .filter(|(a, b)| a.hp > b.hp);
                if let Some((bot, after)) = damaged.next() {
                    self.confirm = 7;
                    let pos = trace
                        .impacts
                        .first()
                        .map(|&(_, p)| p)
                        .unwrap_or_else(|| bot.center());
                    feedback.play("hit", Some(pos), 0.78, 1.);
                    if after.hp == 0 || damaged.any(|(_, b)| b.hp == 0) {
                        feedback.play("break", Some(pos), 0.72, 1.);
                        feedback.equipment(0, 0.39, 46);
                    } else {
                        feedback.equipment(0, 0.17, 18);
                    }
                }
                if let Some(pos) = self.effects.shot(
                    shot.muzzle,
                    shot.dir,
                    id,
                    trace,
                    &before,
                    &self.arsenal.state().horde.bots,
                ) {
                    feedback.play("splash", Some(pos), 0.52, 1.35);
                }
            }
        }
        if let Some(strike) = punch.filter(|_| self.hand_free()) {
            let hit = self.tracked_punch(eye, strike);
            self.punch_feedback(hit, feedback);
        }
        if !self.started {
            return;
        }
        let damage = if self.active() {
            let tick = self.time;
            vr::tick_in_view(&mut self.horde, body, tick, eye, forward)
        } else {
            0
        };
        let cleared = self.arsenal.finish(&before, damage);
        // A new pulse is created during kill settlement, including on the
        // last enemy. Secondary kills share the same discharge and cooldown.
        if self.drive.pulse == rogue_shooter_exact::drive::PULSE {
            if let Some(ring) = self
                .runner
                .effects
                .iter()
                .find(|e| e.age == 0 && e.kind == 5 && e.element == 1 && e.amount == 6)
            {
                feedback.play("deploy", Some(ring.pos), 0.85, 1.);
            }
            feedback.equipment(0, 0.64, 82);
        }
        if cleared {
            feedback.play("win", None, 0.78, 1.);
            feedback.equipment(0, 0.58, 120);
            return;
        }
        if let Some(bot) = self
            .horde
            .bots
            .iter()
            .filter(|b| b.hp > 0 && b.strike == 9)
            .min_by(|a, b| {
                let distance =
                    |b: &rogue_shooter_exact::enemies::Bot| (b.x - eye[0]).hypot(b.y - eye[1]);
                distance(a).total_cmp(&distance(b))
            })
        {
            feedback.play("enemy", Some(bot.center()), 0.76, 1.);
        }
        if let Some(pos) = vr::incoming(&mut self.horde, body) {
            feedback.play("incoming", Some(pos), 0.8, 1.);
        }
        if self.events & 512 != 0 {
            self.hurt = 14;
            feedback.play("hurt", None, 0.85, 1.);
            let dead = self.health == 0;
            if dead {
                feedback.play("fall", None, 0.86, 1.);
            }
            for hand in 0..2 {
                feedback.pulse(
                    hand,
                    if dead { 0.9 } else { 0.61 },
                    if dead { 162 } else { 86 },
                );
            }
        }
    }
    pub fn punch_feedback(&mut self, hit: Option<vr::PunchContact>, feedback: &mut Feedback) {
        feedback.play("sleeve", None, 0.75, 1.1);
        if let Some(hit) = hit {
            self.confirm = 7;
            self.effects.punch(hit);
            feedback.play("knock", Some(hit.pos), 1., 1.);
            if hit.ko {
                feedback.play("break", Some(hit.pos), 0.74, 1.);
            }
            feedback.equipment(
                0,
                if hit.ko { 0.9 } else { 0.72 },
                if hit.ko { 76 } else { 54 },
            );
        }
    }
    pub fn paint(&self) -> Poses {
        let mut shadows = Vec::new();
        let mut sockets = [[0.; 3]; SLOTS];
        let mut data = Vec::with_capacity(BYTES);
        let result = if !self.started {
            0.
        } else if self.health == 0 {
            -1.
        } else if self.wave != 0 && self.horde.remaining() == 0 {
            1.
        } else {
            0.
        };
        let hp = if self.started {
            self.health as f32 / 100.
        } else {
            1.
        };
        data.extend(
            [hp, self.hurt as f32 / 14., self.confirm as f32 / 7., result]
                .into_iter()
                .flat_map(f32::to_le_bytes),
        );
        if let Some(session) = &self.practice {
            let m = &session.live;
            for (i, p) in m.roster().iter().enumerate().skip(1) {
                if !p.active() && p.hurt >= 36 {
                    continue;
                }
                data.resize(16 + i * BOT_BYTES, 0);
                let pos = p.pawn.pos;
                data.extend(
                    [
                        pos.x,
                        pos.y,
                        pos.z,
                        p.pawn.yaw,
                        1.,
                        200. + i as f32,
                        0.,
                        1.,
                        (1. - p.hurt as f32 / 9.).max(0.),
                        if p.shield > 0 {
                            2.
                        } else {
                            f32::from(!p.active())
                        },
                        if !p.active() {
                            0.
                        } else if m.opponent(0, i) {
                            0xff4056 as f32
                        } else {
                            0x43f4ef as f32
                        },
                        0.,
                    ]
                    .into_iter()
                    .flat_map(f32::to_le_bytes),
                );
                let (palette, muzzle) = vr::courier_pose(m, i, &mut shadows);
                sockets[i] = muzzle;
                data.extend(palette);
            }
            data.resize(BYTES, 0);
            return Poses {
                data,
                shadows,
                sockets,
            };
        }
        for (i, b) in self.horde.bots[..SLOTS].iter().enumerate() {
            if b.hp == 0 {
                data.resize(data.len() + BOT_BYTES, 0);
                continue;
            }
            let alert = if b.charge > 0 || b.strike > 0 { 1. } else { 0. };
            let (palette, socket) =
                vr::enemy_palette(b, self.time, self.round_age, i, &mut shadows);
            data.extend(
                [
                    b.x,
                    b.y,
                    b.z,
                    b.yaw,
                    b.height(),
                    if b.kind == 14 { 60. } else { b.kind as f32 },
                    alert,
                    b.hp as f32 / b.max_hp as f32,
                ]
                .into_iter()
                .chain(b.animation())
                .flat_map(f32::to_le_bytes),
            );
            sockets[i] = socket;
            data.extend(palette);
        }
        assert_eq!(data.len(), BYTES);
        Poses {
            data,
            sockets,
            shadows,
        }
    }
}
