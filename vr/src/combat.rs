use super::player::View;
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
        if !self.active() {
            return;
        }
        let [x, y, z, yaw] = v.origin;
        let (s, c) = yaw.sin_cos();
        let rotate = |[a, b, d, _]: [f32; 4]| [a * c - d * s, -a * s - d * c, b];
        let pos = rotate(v.gun[3]);
        let grip = [x + pos[0], y + pos[1], z + pos[2]];
        let dir = rotate(v.gun[1]);
        let up = rotate(v.gun[2]);
        let arc = v.weapon == Some(1);
        // Same grip-to-bore transform as the tracer in basin.wgsl.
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
        self.hurt = self.hurt.saturating_sub(1);
        self.confirm = self.confirm.saturating_sub(1);
        if !self.active() {
            return;
        }
        self.tick = self.tick.wrapping_add(1);
        if let Some(shot) = self.pending.take() {
            let eye = [body.x, body.y, body.eye()];
            let (damage, element) = if shot.arc { (22, 3) } else { (36, 0) };
            if world::clear(eye, shot.grip)
                && world::clear(shot.grip, shot.muzzle)
                && self
                    .horde
                    .shoot(shot.muzzle, shot.dir, damage, element)
                    .is_some()
            {
                self.confirm = 7;
            }
        }
        let damage = self.horde.tick([body.x, body.y, body.z], self.tick);
        if damage > 0 {
            self.health = self.health.saturating_sub(damage);
            self.hurt = 14;
        }
    }
    pub fn paint(&self) -> Vec<u8> {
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
                    b.aim[0],
                    b.aim[1],
                    b.aim[2],
                    vr::flight(b),
                ]
                .into_iter()
                .flat_map(f32::to_le_bytes),
            );
            data.extend(vr::enemy_palette(b, self.tick, i));
        }
        assert_eq!(data.len(), BYTES);
        data
    }
}
