//! Local hand interactions. All positions here are in tracking space.
use super::*;
use crate::aim::Reload;
use exact_game_core::math::Vec3;
use rogue_shooter_exact::{arsenal::FANG, audio::RELOADS};

#[derive(Clone, Copy)]
pub struct Wheel {
    pub axes: [[f32; 4]; 4],
    pub owned: u32,
    pub hover: Option<usize>,
    pub practice: bool,
}

impl Wheel {
    pub fn slots(&self) -> usize {
        if self.practice {
            2
        } else {
            8
        }
    }
    pub fn contains(&self, id: usize) -> bool {
        self.owned & (1 << id) != 0
    }
}

#[derive(Clone, Copy)]
pub struct Magazine {
    pub axes: [[f32; 4]; 4],
    pub carrying: bool,
    pub socket: f32,
    pub drop_time: f32,
    pub spent: [f32; 4],
}

#[derive(Default)]
pub(super) struct Handling {
    down: Option<i64>,
    wheel: Option<Wheel>,
    previous: Option<usize>,
    range_back: bool,
    ejected: Option<(usize, i64)>,
    carrying: bool,
    grab_ready: bool,
    pub(super) grip_consumed: bool,
    spent: [f32; 4],
    pickup: Vec3,
    magazine: Option<Magazine>,
}

impl Handling {
    pub(super) fn clear(&mut self) {
        *self = Self {
            previous: self.previous,
            grip_consumed: self.grip_consumed,
            ..Self::default()
        };
    }
    pub(super) fn busy(&self) -> bool {
        self.down.is_some() || self.ejected.is_some()
    }
}

impl Player {
    pub fn take_range_back(&mut self) -> bool {
        std::mem::take(&mut self.kit.range_back)
    }

    // Capture both stick axes from press through release. A short tap goes
    // back one target in Free Roam or swaps to the last weapon in a run.
    pub(super) fn wheel_input(
        &mut self,
        input: &XrInput,
        now: i64,
        live: bool,
    ) -> (bool, Option<usize>) {
        let kit = &mut self.kit;
        let valid = live && input.hands.iter().all(|h| h.active && h.tracked);
        let left = input.hands[0].down(XrButton::DpadLeft);
        if !valid {
            kit.down = None;
            kit.wheel = None;
            return (false, None);
        }
        let practice = self.combat.practice.is_some();
        if !left {
            let Some(start) = kit.down.take() else {
                return (false, None);
            };
            let selection = if let Some(wheel) = kit.wheel.take() {
                wheel.hover.filter(|&id| wheel.contains(id))
            } else if now - start < 180_000_000 {
                if !self.combat.started {
                    kit.range_back = true;
                    None
                } else if practice {
                    Some(1 - self.combat.arsenal.id())
                } else {
                    kit.previous
                }
            } else {
                None
            };
            return (true, selection);
        }
        let start = *kit.down.get_or_insert(now);
        if now - start >= 180_000_000 {
            let wheel = kit.wheel.get_or_insert_with(|| {
                let mut board = crate::shop::Board::default();
                board.place(input);
                Wheel {
                    axes: board.axes,
                    owned: if practice { 3 } else { self.combat.inventory },
                    hover: None,
                    practice,
                }
            });
            let stick = input.hands[1].stick;
            let count = wheel.slots();
            let angle = if practice {
                stick.y.atan2(-stick.x)
            } else {
                stick.x.atan2(stick.y)
            };
            let hovered = (stick.x.hypot(stick.y) > 0.53).then(|| {
                ((angle / std::f32::consts::TAU * count as f32).round() as i32)
                    .rem_euclid(count as i32) as usize
            });
            if wheel.hover != hovered {
                wheel.hover = hovered;
                if let Some(id) = hovered {
                    self.feedback
                        .pulse(1, if wheel.contains(id) { 0.24 } else { 0.08 }, 18);
                }
            }
        }
        (true, None)
    }

    pub(super) fn change_weapon(&mut self, id: Option<usize>, cycle: Option<bool>) {
        let old = self.combat.arsenal.id();
        let changed = match (id, cycle) {
            (Some(slot), _) => self.combat.arsenal.select(slot),
            (_, Some(next)) => self.combat.arsenal.cycle(next),
            _ => false,
        };
        if changed {
            self.kit.clear();
            self.kit.previous = Some(old);
            self.combat.cancel();
            self.fire_ready = false;
            let cue = RELOADS[self.combat.arsenal.id()]
                .last()
                .copied()
                .unwrap_or("sleeve");
            self.feedback.play(cue, None, 0.68, 1.);
            self.feedback.equipment(1, 0.30, 24);
        }
    }

    pub(super) fn magazine_input(
        &mut self,
        input: &XrInput,
        now: i64,
        live: bool,
        reload: bool,
    ) -> bool {
        let [support, gun] = self.comfort.hands(input);
        let [x, y, z, yaw] = self.origin(self.anchor.map_or([0.; 3], |a| a.1));
        let grip = support.down(XrButton::Squeeze);
        let mode = self.combat.aiming.reload();
        let kit = &mut self.kit;
        let id = self.combat.arsenal.id();
        let valid = live && gun.active && gun.tracked && support.active && support.tracked;
        let grab = valid && grip && kit.grab_ready;
        kit.grab_ready = valid && !grip;
        kit.magazine = None;
        if !live
            || !gun.active
            || !gun.tracked
            || mode == Reload::Arcade
            || id == FANG
            || support.down(XrButton::Trigger)
            || self.body.tether.is_some()
            || self.combat.ammo >= self.combat.capacity()
            || self.combat.reload > 0
            || kit.ejected.is_some_and(|(slot, _)| slot != id)
        {
            kit.ejected = None;
            kit.carrying = false;
            return false;
        }
        let assisted = mode == Reload::Assisted;
        let socket = [0.115, 0.13, 0.14, 0.155, 0.02, 0.12, 0., 0.16][id];
        let dock = gun.grip.position + gun.aim.forward() * socket - gun.aim.up() * 0.14;
        if kit.ejected.is_none() && (reload || assisted && self.combat.ammo == 0) {
            kit.ejected = Some((id, now));
            let (s, c) = yaw.sin_cos();
            let dir = gun.aim.forward();
            kit.spent = [
                x + c * dock.x - s * dock.z,
                y - s * dock.x - c * dock.z,
                z + dock.y,
                yaw + dir.x.atan2(-dir.z),
            ];
            self.combat.disarm();
            self.practice_input.fire = None;
            self.feedback.play(RELOADS[id][0], None, 0.8, 1.);
            self.feedback.equipment(1, 0.42, 32);
        }
        let Some((_, start)) = kit.ejected else {
            return false;
        };
        // The hip follows heading only, even while looking down at the belt.
        let f = input.head.forward();
        let (s, c) = f.x.atan2(-f.z).sin_cos();
        let forward = Vec3::new(s, 0., -c);
        let right = Vec3::new(c, 0., s);
        let hip = input.head.position
            + forward * 0.21
            + right * if self.comfort.lefty() { 0.22 } else { -0.22 }
            - Vec3::Y * 0.58;
        let hand = support.grip.position;
        let near = (hand - hip).length() < if assisted { 0.25 } else { 0.19 };
        // Keep controller centres apart. The top of the carried cell extends
        // past the palm into the gun, even on the short Sidewinder grip.
        let elapsed = (now - start) as f32 * 1e-9;
        if !valid || !assisted && !grip {
            kit.carrying = false;
        } else if !kit.carrying && near && (assisted || grab) {
            kit.carrying = true;
            kit.pickup = hand;
            self.feedback.play("sleeve", None, 0.64, 1.15);
            self.feedback.equipment(0, 0.28, 24);
        } else if kit.carrying
            && kit.down.is_none()
            && (hand - kit.pickup).length() > 0.10
            && (hand - dock).length() < if assisted { 0.145 } else { 0.09 }
        {
            if let Some(session) = &mut self.combat.practice {
                let me = &mut session.live.players[0];
                me.reload = if me.alt { 29 } else { 33 };
                self.combat.reload = if me.alt { 64 } else { 72 };
            } else {
                self.combat.arsenal.insert_magazine();
            }
            self.feedback.play(RELOADS[id][1], None, 0.9, 1.);
            self.feedback.equipment(0, 0.49, 40);
            self.feedback.equipment(1, 0.35, 34);
            kit.carrying = false;
            kit.ejected = None;
            return true;
        }
        let axes = if kit.carrying {
            [
                support.aim.right(),
                support.aim.forward(),
                support.aim.up(),
                hand,
            ]
        } else {
            [right, forward, Vec3::Y, hip]
        };
        kit.magazine = Some(Magazine {
            axes: axes.map(|v| [v.x, v.y, v.z, 0.]),
            carrying: kit.carrying,
            socket,
            drop_time: elapsed,
            spent: kit.spent,
        });
        true
    }

    pub(super) fn decorate(&self, view: &mut View) {
        if self.combat.started && self.combat.health == 0 {
            return;
        }
        view.wheel = self.kit.wheel;
        view.magazine = if view.wheel.is_none() {
            self.kit.magazine
        } else {
            None
        };
        if view.wheel.is_some() || view.magazine.is_some() {
            view.left = None;
            view.hook = None;
        }
        if view.wheel.is_some() {
            view.weapon = None;
        }
    }
}
