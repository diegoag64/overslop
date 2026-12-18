use super::{feedback::Feedback, player::View};
use rogue_shooter_exact::{enemies::Horde, motion::Motion, vr, world};

pub const SLOTS: usize = 9;
const LINK_BYTES: usize = 32 * 3 * 16;
const BOT_BYTES: usize = 48 + LINK_BYTES;
pub const BYTES: usize = 16 + SLOTS * BOT_BYTES;

#[derive(Default)]
pub struct Combat {
    pub horde: Horde,
    pub health: u32,
    pub started: bool,
    tick: u32,
    hurt: u32,
    confirm: u32,
    pending: Option<Shot>,
    pub effects: super::effects::Effects,
}
#[derive(PartialEq)]
pub struct Poses {
    pub data: Vec<u8>,
    pub shadows: Vec<[f32; 11]>,
    pub sockets: [[f32; 3]; SLOTS],
}
struct Shot {
    muzzle: [f32; 3],
    grip: [f32; 3],
    dir: [f32; 3],
    arc: bool,
}

impl Combat {
    pub fn active(&self) -> bool {
        self.health > 0 && self.horde.remaining() > 0
    }
    pub fn start(&mut self, body: &Motion) {
        if self.active() {
            return;
        }
        *self = Self {
            health: 100,
            started: true,
            ..Default::default()
        };
        self.horde.spawn(1, [body.x, body.y, body.z], 1);
    }
    pub fn cancel(&mut self) {
        self.pending = None;
    }
    pub fn aim(&mut self, v: &View) {
        let [x, y, z, yaw] = v.origin;
        let (s, c) = yaw.sin_cos();
        let rotate = |[a, b, d, _]: [f32; 4]| [a * c - d * s, -a * s - d * c, b];
        let pos = rotate(v.gun[3]);
        let grip = [x + pos[0], y + pos[1], z + pos[2]];
        let dir = rotate(v.gun[1]);
        let up = rotate(v.gun[2]);
        let arc = v.weapon == Some(1);
        // World-space bore at the trigger edge, before cosmetic recoil.
        let (reach, rise) = if arc { (0.45, 0.099) } else { (0.18, 0.102) };
        let muzzle = std::array::from_fn(|i| grip[i] + reach * dir[i] + rise * up[i]);
        self.pending = Some(Shot {
            grip,
            muzzle,
            dir,
            arc,
        });
    }
    pub fn step(&mut self, body: &Motion) {
        self.step_in_view(
            body,
            [body.x, body.y, body.eye()],
            [0., 1., 0.],
            &mut Feedback::default(),
        );
    }
    pub fn step_in_view(
        &mut self,
        body: &Motion,
        eye: [f32; 3],
        forward: [f32; 3],
        feedback: &mut Feedback,
    ) {
        self.hurt = self.hurt.saturating_sub(1);
        self.confirm = self.confirm.saturating_sub(1);
        self.effects.advance();
        if let Some(shot) = self.pending.take() {
            let (cue, strength, ms) = if shot.arc {
                ("arc", 0.51, 64)
            } else {
                ("sidewinder", 0.76, 36)
            };
            feedback.play(cue, Some(shot.muzzle), 0.92, 1.);
            feedback.pulse(1, strength, ms);
            let (damage, element) = if shot.arc { (22, 3) } else { (36, 0) };
            if world::clear(eye, shot.grip) && world::clear(shot.grip, shot.muzzle) {
                let before = self.horde.bots;
                let hit = if self.active() {
                    self.horde.shoot(shot.muzzle, shot.dir, damage, element)
                } else {
                    None
                };
                if let Some(h) = &hit {
                    self.confirm = 7;
                    feedback.play("hit", Some(h.pos), 0.78, 1.);
                    if h.kills > 0 {
                        feedback.play("break", Some(h.pos), 0.72, 1.);
                        feedback.pulse(0, 0.39, 46);
                        if self.horde.remaining() == 0 {
                            feedback.play("win", None, 0.78, 1.);
                            feedback.pulse(0, 0.58, 120);
                        }
                    } else {
                        feedback.pulse(0, 0.17, 18);
                    }
                }
                let splash = self.effects.shot(
                    shot.muzzle,
                    shot.dir,
                    shot.arc,
                    hit,
                    &before,
                    &self.horde.bots,
                );
                if let Some(pos) = splash {
                    feedback.play("splash", Some(pos), 0.52, 1.35);
                }
            }
        }
        if !self.active() {
            return;
        }
        self.tick = self.tick.wrapping_add(1);
        let damage = vr::tick_in_view(&mut self.horde, body, self.tick, eye, forward);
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
        if damage > 0 {
            self.health = self.health.saturating_sub(damage);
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
    pub fn paint(&self) -> Poses {
        let mut shadows = Vec::new();
        let mut sockets = [[0.; 3]; SLOTS];
        let mut data = Vec::with_capacity(BYTES);
        let result = if !self.started {
            0.
        } else if self.health == 0 {
            -1.
        } else if self.horde.remaining() == 0 {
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
        for (i, b) in self.horde.bots[..SLOTS].iter().enumerate() {
            if b.hp == 0 {
                data.resize(data.len() + BOT_BYTES, 0);
                continue;
            }
            let alert = if b.charge > 0 || b.strike > 0 { 1. } else { 0. };
            let (palette, socket) = vr::enemy_palette(b, self.tick, i, &mut shadows);
            data.extend(
                [
                    b.x,
                    b.y,
                    b.z,
                    b.yaw,
                    b.height(),
                    b.flash as f32 / 6.,
                    alert,
                    b.hp as f32 / b.max_hp as f32,
                    socket[0],
                    socket[1],
                    socket[2],
                    vr::flight(b),
                ]
                .into_iter()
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
