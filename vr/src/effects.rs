//! Effects retain hit positions in basin space. One list serves both eyes.
//! A live gun pose may move between two render submissions or during a flash.
use super::{
    combat::{Combat, Poses},
    player::View,
};
use rogue_shooter_exact::{
    enemies::{Bot, Hit},
    vr,
};
type Point = [f32; 3];
const ZERO: Point = [0.; 3];
pub const CAPACITY: usize = 8192;

#[derive(Default)]
pub struct Effects(Vec<Shot>);
struct Shot {
    start: Point,
    end: Point,
    dir: Point,
    age: u8,
    element: f32,
    chain: [Option<Point>; 3],
    contacts: Vec<Contact>,
}
struct Contact {
    pos: Point,
    damage: u32,
    kind: f32,
}
impl Effects {
    pub fn advance(&mut self) {
        self.0.retain_mut(|e| {
            e.age += 1;
            e.age < 33
        });
    }
    pub fn shot(
        &mut self,
        start: Point,
        dir: Point,
        arc: bool,
        hit: Option<Hit>,
        before: &[Bot],
        after: &[Bot],
    ) -> Option<Point> {
        let mut contacts = Vec::new();
        let mut chain = [None; 3];
        let end = if let Some(hit) = hit {
            chain = hit.arc;

            // The first chain entry is the primary bot centre. Its actual
            // surface hit is closer. Match slots by their pre-tick centres.
            for (old, new) in before.iter().zip(after) {
                if new.hp >= old.hp {
                    continue;
                }
                let first = !arc || chain[0] == Some(old.center());
                let pos = if first { hit.pos } else { old.center() };
                contacts.push(Contact {
                    pos,
                    damage: old.hp - new.hp,
                    kind: if new.hp == 0 { 2. } else { 1. },
                });
            }
            hit.pos
        } else {
            let wall = vr::wall(start, dir);
            let stop = wall.unwrap_or_else(|| std::array::from_fn(|i| start[i] + dir[i] * 110.));
            let splash = vr::splash(start, dir, stop);
            if let Some(pos) = splash.or(wall) {
                contacts.push(Contact {
                    pos,
                    damage: 0,
                    kind: if splash.is_some() { 3. } else { 0. },
                });
            }
            splash.unwrap_or(stop)
        };
        let splash = contacts.iter().find(|c| c.kind == 3.).map(|c| c.pos);
        self.0.push(Shot {
            start,
            end,
            dir,
            age: 0,
            element: if arc { 1. } else { 4. },
            chain,
            contacts,
        });
        splash
    }
}

// Matches the 44-byte instance layout. Each effect uses a single shared quad.
#[derive(Default)]
struct Batch(Vec<u8>);
impl Batch {
    fn push(&mut self, kind: f32, [x, y, z]: Point, t: f32, [a, b, c]: Point, params: Point) {
        debug_assert!(self.0.len() / 44 < CAPACITY);
        self.0.extend(
            [x, y, z, t, a, b, c, kind]
                .into_iter()
                .chain(params)
                .flat_map(f32::to_le_bytes),
        );
    }
    fn line(&mut self, a: Point, b: Point, width: f32, tint: u32, opacity: f32) {
        if a != b {
            self.push(300., a, opacity, b, [width, tint as f32, 0.]);
        }
    }
    fn arc(&mut self, a: Point, b: Point, age: f32) {
        // The same eight-piece discharge and two-tick jitter as reactions.rs.
        let mut last = a;
        for i in 1..=8 {
            let t = i as f32 / 8.;
            let phase = i as f32 * 14.5 + (age * 0.5).floor() * 3.9;
            let kick = 1.3 * t * (1. - t);
            let noise = [phase.cos(), phase.sin(), (phase * 2.2).cos()];
            let pos = std::array::from_fn(|j| a[j] + (b[j] - a[j]) * t + noise[j] * kick);
            self.line(last, pos, 0.067 - 0.008 * age, 0x12eaff, 1. - age / 8.);
            last = pos;
        }
    }
    fn label(&mut self, pos: Point, t: f32, text: &str, ko: bool) {
        if ko {
            self.push(307., pos, t, ZERO, ZERO);
        }
        self.text(pos, t, text, 304., f32::from(ko));
    }
    fn text(&mut self, pos: Point, t: f32, text: &str, kind: f32, style: f32) {
        let font = include_bytes!("../../assets/letters.bin");
        let advance = |ch: u8| font[usize::from(ch - 32)] as f32 + 1.;
        let mut x = -text.bytes().map(advance).sum::<f32>() * 0.5;
        for ch in text.bytes() {
            let w = advance(ch);
            self.push(kind, pos, t, [(ch - 32) as f32, x + 16., style], ZERO);
            x += w;
        }
    }
    fn shot(&mut self, shot: &Shot) {
        let age = shot.age as f32;
        let arc = shot.element == 1.;
        if age < 4. {
            if arc {
                // The bore stroke is thinner than the branching discharge.
                self.line(shot.start, shot.end, 0.009, 0x1beaff, 0.83 - age * 0.15);
            } else {
                let start = std::array::from_fn(|i| {
                    shot.start[i] + (shot.end[i] - shot.start[i]) * age * 0.15
                });
                self.line(start, shot.end, 0.004, 0xff3157, 0.8 - age * 0.19);
            }
        }
        if age < 6. {
            for pair in shot.chain.windows(2) {
                if let [Some(a), Some(b)] = *pair {
                    self.arc(a, b, age);
                }
            }
        }
        for hit in &shot.contacts {
            if age < if hit.kind == 2. { 33. } else { 19. } {
                for i in (0..28).rev() {
                    self.push(
                        301.,
                        hit.pos,
                        age,
                        [hit.kind, hit.damage as f32, shot.element],
                        [i as f32, 0., 0.],
                    );
                }
            }
            if age < 27. && hit.damage > 0 {
                self.label(hit.pos, age, &format!("+{}", hit.damage), false);
                if hit.kind == 2. {
                    self.label(hit.pos, age, "KO!", true);
                }
            }
        }
        if !arc && age < 16. {
            for i in 0..3 {
                self.push(308., shot.start, age, [i as f32, 0., 0.], shot.dir);
            }
        }
        if age < 6. {
            self.push(302., shot.start, age, [shot.element, 0., 0.], ZERO);
        }
    }
}
pub fn instances(
    combat: &Combat,
    poses: &Poses,
    view: &View,
    input: &host::input::XrInput,
    menu: bool,
    shadows: &[[f32; 11]],
) -> Vec<u8> {
    let mut out = Batch::default();
    let [x, y, z, yaw] = view.origin;
    let (s, c) = yaw.sin_cos();
    let basin = |a, b, d| [x + c * a - s * d, y - s * a - c * d, z + b];
    let p = input.head.position;
    let head = basin(p.x, p.y, p.z);
    let mut stamp = |v: [f32; 11]| out.0.extend(v.into_iter().flat_map(f32::to_le_bytes));
    for &v in poses.shadows.iter().chain(shadows) {
        stamp(v);
    }
    vr::atmosphere(head, &mut stamp);
    for (b, &socket) in combat.horde.bots.iter().zip(&poses.sockets) {
        if b.hp == 0 {
            continue;
        }
        let center = b.center();
        let distance = (center[0] - head[0]).hypot(center[1] - head[1]);
        if distance > 10. || b.hp < b.max_hp || b.charge > 0 {
            let at = [b.x, b.y, b.z + b.height() * 1.15 + 0.18];
            out.push(
                306.,
                at,
                b.hp as f32 / b.max_hp as f32,
                [f32::from(b.charge > 0), distance, 0.],
                ZERO,
            );
        }
        if b.charge == 0 && b.strike == 0 {
            continue;
        }
        vr::strike(head, b, socket, |model, at, size, style, grade| {
            if model == 31 {
                out.line(at, size, style, grade[0] as u32, 1.);
            } else {
                out.push(303., at, grade[1], [size[0], style, grade[0]], ZERO);
            }
        });
    }
    for shot in &combat.effects.0 {
        out.shot(shot);
    }
    if let Some(hand) = view.left.filter(|_| !menu && combat.active()) {
        let [a, b, d, _] = hand[3];
        let mut wrist = basin(a, b, d);
        wrist[2] += 0.14;
        let d = (wrist[0] - head[0])
            .hypot(wrist[1] - head[1])
            .hypot(wrist[2] - head[2]);
        if d > 0.29 {
            out.push(305., wrist, 0., ZERO, ZERO);
            let kills = super::combat::SLOTS.saturating_sub(combat.horde.remaining() as usize);
            out.push(313., wrist, 0., ZERO, ZERO);
            out.text(wrist, 0., &format!("{kills} KILLS"), 314., 0.);
        }
    }
    if !menu && combat.started && !combat.active() {
        let won = combat.health > 0;
        out.push(309., head, f32::from(won), ZERO, ZERO);
        out.text(
            head,
            0.,
            if won { "WAVE CLEAR" } else { "KNOCKED OUT" },
            310.,
            0.,
        );
        out.text(head, 0., "A  PLAY AGAIN", 310., 1.);
    }
    assert!(
        out.0.len() <= CAPACITY * 44,
        "too many effects; fix: raise the stereo instance capacity"
    );
    out.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use rogue_shooter_exact::{enemies::Horde, motion::Motion, world};

    #[test]
    fn chained_hits_keep_the_damage_at_each_contact_after_a_kill() {
        let mut h = Horde::default();
        let eye = [0., 0., Motion::default().eye()];
        for (i, b) in h.bots[..2].iter_mut().enumerate() {
            b.kind = 2;
            b.hp = if i == 0 { 8 } else { 50 };
            b.max_hp = 50;
            b.x = i as f32 * 2.;
            b.y = 5.;
            b.z = eye[2] - b.height() / 2.;
        }
        let dir = [0., 1., 0.];
        let before = h.bots;
        let hit = h.shoot(eye, dir, 22, 3).unwrap();
        let pos = hit.pos;
        let mut effects = Effects::default();
        effects.shot(eye, dir, true, Some(hit), &before, &h.bots);
        let contacts = &effects.0[0].contacts;
        assert_eq!(contacts.len(), 2);
        assert_eq!(
            (contacts[0].damage, contacts[0].kind, contacts[0].pos),
            (8, 2., pos)
        );
        assert_eq!(
            (contacts[1].damage, contacts[1].kind, contacts[1].pos),
            (11, 1., before[1].center())
        );
        for _ in 0..32 {
            effects.advance();
        }
        assert_eq!(effects.0[0].contacts[0].pos, pos);
        effects.advance();
        assert!(effects.0.is_empty());
    }
    #[test]
    fn shot_stops_at_the_first_water_surface() {
        let h = world::water(-14., 14.).unwrap();
        let start = [-14., 14., h + 2.];
        let mut effects = Effects::default();
        effects.shot(start, [0., 0., -1.], false, None, &[], &[]);
        assert_eq!(effects.0[0].end, [-14., 14., h]);
        assert_eq!(effects.0[0].contacts[0].kind, 3.);
        assert!(vr::splash(start, [0., 0., -1.], [-14., 14., h + 1.]).is_none());
    }
}
