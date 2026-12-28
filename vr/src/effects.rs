//! Effects retain hit positions in basin space. One list serves both eyes.
//! A live gun pose may move between two render submissions or during a flash.
use super::{
    combat::{Combat, Poses},
    player::View,
};
use rogue_shooter_exact::{
    arsenal::{FANG, NAMES},
    enemies::Bot,
    vr,
};
type Point = [f32; 3];
const ZERO: Point = [0.; 3];
pub const CAPACITY: usize = 8192;

#[derive(Default, Clone)]
pub struct Effects {
    shots: Vec<Shot>,
    punches: Vec<(u8, Contact)>,
}
#[derive(Clone)]
struct Shot {
    start: Point,
    end: Point,
    dir: Point,
    age: u8,
    element: f32,
    blast: Option<(Point, u32)>,
    chain: [Option<Point>; 3],
    contacts: Vec<Contact>,
}
#[derive(Clone)]
struct Contact {
    pos: Point,
    damage: u32,
    kind: f32,
}
impl Effects {
    pub fn practice_shot(
        &mut self,
        start: Point,
        dir: Point,
        p: rogue_shooter_exact::crosswind::Fighter,
        kill: bool,
    ) {
        let end = [p.target.x, p.target.y, p.target.z];
        let mut contacts = Vec::new();
        if p.hit == 0
            || (p.target - exact_game_core::math::Vec3::new(start[0], start[1], start[2])).length()
                < 94.99
        {
            contacts.push(Contact {
                pos: end,
                damage: if p.hit != 0 {
                    0
                } else if p.alt {
                    18
                } else {
                    9
                },
                kind: if kill {
                    2.
                } else if p.hit == 0 {
                    1.
                } else {
                    0.
                },
            });
        }
        self.shots.push(Shot {
            start,
            end,
            dir,
            age: 0,
            element: f32::from(p.alt),
            blast: None,
            chain: [None; 3],
            contacts,
        });
    }
    pub fn punch(&mut self, h: vr::PunchContact) {
        self.punches.push((
            0,
            Contact {
                pos: h.pos,
                damage: h.taken,
                kind: if h.ko { 2. } else { 1. },
            },
        ));
    }
    pub fn advance(&mut self) {
        self.punches.retain_mut(|(age, _)| {
            *age += 1;
            *age < 33
        });
        self.shots.retain_mut(|e| {
            e.age += 1;
            e.age < 33
        });
    }
    pub fn shot(
        &mut self,
        start: Point,
        dir: Point,
        id: usize,
        trace: vr::Trace,
        before: &[Bot],
        after: &[Bot],
    ) -> Option<Point> {
        let mut contacts = Vec::new();
        let vr::Trace {
            chain,
            impacts,
            wall,
            blast,
        } = trace;
        for (slot, (old, new)) in before.iter().zip(after).enumerate() {
            if new.hp >= old.hp {
                continue;
            }
            let pos = impacts
                .iter()
                .find(|(i, _)| *i == slot)
                .map(|&(_, p)| p)
                .unwrap_or_else(|| old.center());
            contacts.push(Contact {
                pos,
                damage: old.hp - new.hp,
                kind: if new.hp == 0 { 2. } else { 1. },
            });
        }
        let stop = impacts
            .last()
            .map(|&(_, p)| p)
            .or(wall)
            .unwrap_or_else(|| std::array::from_fn(|i| start[i] + dir[i] * 110.));
        let splash = if impacts.is_empty() && !matches!(id, 5 | FANG) {
            vr::splash(start, dir, stop)
        } else {
            None
        };
        if let Some(pos) = splash.or(wall) {
            contacts.push(Contact {
                pos,
                damage: 0,
                kind: if splash.is_some() { 3. } else { 0. },
            });
        }
        let end = splash.unwrap_or(stop);
        self.shots.push(Shot {
            start,
            end,
            dir,
            age: 0,
            element: id as f32,
            blast,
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
    fn cable(&mut self, hook: &super::player::Hook) {
        let start = hook.start;
        if hook.extension == 0. {
            self.push(317., hook.end, 0., ZERO, ZERO);
            return;
        }
        // Quadratic spacing keeps the coil smooth near the tracked hand.
        let delta: Point = std::array::from_fn(|i| hook.end[i] - start[i]);
        let [x, y, z] = delta;
        let length = x.hypot(y).hypot(z);
        if length < 0.01 {
            return;
        }
        let horizontal = x.hypot(y);
        let (s, c) = if horizontal > 0.001 {
            (x / horizontal, y / horizontal)
        } else {
            (0., 1.)
        };
        let right = [c, -s, 0.];
        let up = [-s * z / length, -c * z / length, horizontal / length];
        let reach = hook.extension.powi(2);
        let axis = |t: f32| std::array::from_fn(|i| start[i] + delta[i] * reach * t);
        let width = |t: f32| (0.006 + 0.003 * length * reach * t).min(0.072);
        let mut last = start;
        for i in 1..=32 {
            let u = i as f32 / 32.;
            let t = u * u;
            let (sin, cos) = (28. * u - 13. * hook.tick as f32 / 60.).sin_cos();
            let r = width(t) * 1.38 * (std::f32::consts::PI * u).sin();
            let p = axis(t);
            let next = std::array::from_fn(|j| p[j] + (right[j] * cos + up[j] * sin) * r);
            self.push(
                300.,
                axis((u - 1. / 32.).powi(2)),
                0.98,
                p,
                [width(t) * 1.3, 0x17dffa as f32, 1.],
            );
            self.line(last, next, width(t) * 0.52, 0xd8ffff, 0.95);
            last = next;
        }
        let pulse = 1. - (hook.tick % 28) as f32 / 28.;
        self.line(
            axis((pulse - 0.063).max(0.)),
            axis(pulse),
            width(pulse) * 1.45,
            0xffe58d,
            1.,
        );
        self.push(
            317.,
            axis(1.),
            if hook.attached { 1. } else { 2. },
            ZERO,
            ZERO,
        );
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
    fn contact(&mut self, hit: &Contact, age: f32, element: f32) {
        if age < if hit.kind == 2. { 33. } else { 19. } {
            for i in (0..28).rev() {
                self.push(
                    301.,
                    hit.pos,
                    age,
                    [hit.kind, hit.damage as f32, element],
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
    fn shot(&mut self, shot: &Shot) {
        let age = shot.age as f32;
        let arc = shot.element == 1.;
        let id = shot.element as usize;
        let tint = [
            0xffcc35, 0x1beaff, 0xff7926, 0xa694ff, 0xff3157, 0xff8822, 0x71ffef, 0xffde75,
        ][id];
        if let Some(([x, y, z], radius)) = shot.blast.filter(|_| age < 16.) {
            let t = age / 16.;
            let ring = |n: f32| {
                let (s, c) = (n * std::f32::consts::TAU / 24.).sin_cos();
                let r = (0.15 + 0.85 * t.sqrt()) * radius as f32;
                [x + s * r, y + c * r, z + 0.05]
            };
            for n in 0..24 {
                self.line(
                    ring(n as f32),
                    ring(n as f32 + 1.),
                    0.073 * (1. - t),
                    tint,
                    1. - t,
                );
            }
        }
        if matches!(id, 5 | FANG) && age < 8. {
            let [x, y, z] = shot.dir;
            let len = x.hypot(y);
            let (s, c) = if len > 0.001 {
                (x / len, y / len)
            } else {
                (0., 1.)
            };
            let side = [c, -s, 0.];
            let up = [-s * z, -c * z, len];
            let ray = |a: f32, h: f32, reach: f32| {
                std::array::from_fn(|i| {
                    shot.start[i] + reach * (shot.dir[i] * a.cos() + side[i] * a.sin() + up[i] * h)
                })
            };
            let fade = 1. - age / 8.;
            if id == FANG {
                // Two tapering strokes sweep diagonally across the cut.
                for trail in [0., 1.] {
                    let point = |u: f32| {
                        ray(
                            u * 0.63 + age * 0.036 - 0.16,
                            -u * 0.22 + 0.09 * (1. - u * u) - 0.046 * trail,
                            1.28 + age * 0.13 - trail * 0.17,
                        )
                    };
                    for n in -10..10 {
                        let u = n as f32 * 0.1;
                        let w = 1. - (u + 0.05).powi(2);
                        self.line(
                            point(u),
                            point(u + 0.1),
                            w * fade * (0.031 - trail * 0.023),
                            tint,
                            fade * w.sqrt(),
                        );
                    }
                }
            } else {
                for n in -6..=6 {
                    let u = n as f32;
                    let a = u * 0.042;
                    let h = (u * 7.3).sin() * 0.045;
                    let travel = age * 0.87;
                    let reach = 2.9 + travel + (u * 2.6).cos();
                    self.line(
                        ray(a, h, travel),
                        ray(a, h, reach),
                        0.009 * fade,
                        tint,
                        fade,
                    );
                    self.line(
                        ray(a, h, reach + 0.28),
                        ray(a, h, reach + 0.57),
                        0.014 * fade,
                        0xffcc35,
                        fade,
                    );
                }
            }
        } else if age < 4. {
            if arc {
                // The bore stroke is thinner than the branching discharge.
                self.line(shot.start, shot.end, 0.009, 0x1beaff, 0.83 - age * 0.15);
            } else {
                let start = std::array::from_fn(|i| {
                    shot.start[i] + (shot.end[i] - shot.start[i]) * age * 0.15
                });
                self.line(
                    start,
                    shot.end,
                    if id == 4 { 0.004 } else { 0.012 },
                    tint,
                    0.8 - age * 0.19,
                );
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
            self.contact(hit, age, shot.element);
        }
        if !arc && id != FANG && age < 16. {
            for i in 0..3 {
                self.push(308., shot.start, age, [i as f32, 0., 0.], shot.dir);
            }
        }
        if id != FANG && age < 6. {
            self.push(302., shot.start, age, [shot.element, 0., 0.], ZERO);
        }
    }
}
pub fn instances(
    combat: &Combat,
    poses: &Poses,
    view: &View,
    input: &host::input::XrInput,
    options_open: bool,
    shadows: &[[f32; 11]],
) -> Vec<u8> {
    let menu = view.board.is_some();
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
    let arena = combat.practice.as_ref().map(|p| &p.live);
    if let Some(m) = arena {
        use exact_game_core::math::Vec3;
        use rogue_shooter_exact::crosswind::{COUNTDOWN, NAMES};
        let xyz = |v: Vec3| [v.x, v.y, v.z];
        vr::harbor_pickups(m, |a, b, w, c| out.line(a, b, w, c, 1.));
        for (i, p) in m.roster().iter().enumerate().skip(1) {
            if !p.active() {
                continue;
            }
            let rival = m.opponent(0, i);
            let color = if rival { 0xff4056 } else { 0x43f4ef };
            let eye = p.pawn.eye();
            let dir = p.pawn.aim();
            let start = poses.sockets[i];
            if let Some(hook) = p.pawn.hook {
                out.line(xyz(eye - Vec3::Z * 0.25), xyz(hook), 0.019, color, 1.);
            }
            if p.flash < 5 && p.shots > 0 {
                if p.flash < 3 {
                    let tip = xyz(Vec3::new(start[0], start[1], start[2]) + dir * 0.41);
                    out.line(start, tip, 0.079, 0xffeaa4, 1.);
                }
                out.line(
                    start,
                    xyz(p.target),
                    if p.alt { 0.068 } else { 0.032 },
                    color,
                    1. - p.flash as f32 / 5.,
                );
            }
            if !menu
                && m.tick >= COUNTDOWN
                && m.players[0].active()
                && (!rival || vr::visible_head(m, 0, i))
            {
                let mark = xyz(eye + Vec3::Z * 0.43);
                if rival {
                    out.push(323., mark, 2., ZERO, ZERO);
                } else {
                    out.push(325., mark, 1., ZERO, ZERO);
                    out.text(mark, 1., NAMES[i], 324., 1.);
                }
            }
        }
    } else {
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
        vr::attacks(combat, |at, size, angle, style, [a, b]| {
            if style == 0. {
                out.line(at, size, a, b as u32, 1.);
            } else {
                out.push(321., at, angle, size, [style, a, b]);
            }
        });
        // Shared discharge contacts are independent of weapon impact traces.
        for e in combat
            .runner
            .effects
            .iter()
            .filter(|e| e.kind == 5 && e.age < 33)
        {
            for i in (0..28).rev() {
                out.push(
                    301.,
                    e.pos,
                    e.age as f32,
                    [5., e.amount as f32, e.element as f32],
                    [i as f32, 0., 0.],
                );
            }
        }
    }
    for (age, hit) in &combat.effects.punches {
        out.contact(hit, *age as f32, 0.);
    }
    if !menu && !combat.started && combat.range.distance != 0 {
        let plate = combat.range;
        let [x, y, z] = plate.center();
        let radius = crate::aim::RADIUS;
        let mark = plate.last.map_or([3., 3., 0.], |p| {
            [(p[0] - x) / radius, (p[2] - z) / radius, 0.]
        });
        out.line([x, y, z - 1.68], [x, y, z - 0.46], 0.046, 0x202743, 1.);
        out.push(328., [x, y, z], radius, mark, ZERO);
        let label = if let Some(p) = plate.last {
            format!(
                "{} M   {:.0} MM",
                plate.distance,
                (p[0] - x).hypot(p[2] - z) * 1000.
            )
        } else {
            format!("{} M", plate.distance)
        };
        out.text([x, y, z + radius + 0.14], 1., &label, 324., 0.);
    }
    for shot in &combat.effects.shots {
        out.shot(shot);
    }
    if let Some(hook) = view.hook.as_ref().filter(|_| !menu) {
        out.cable(hook);
    }
    if let Some(id) = view.weapon.filter(|_| !menu) {
        let gun = &combat.arsenal;
        let holo = combat.aiming.holo();
        let laser = combat.aiming.laser();
        if id != FANG && gun.reload() == 0 && view.magazine.is_none() && (holo || laser != 0) {
            let m = crate::aim::mount(id, holo);
            let (start, stop) = combat.sight(view);
            let (_, dir) = combat.barrel(view);
            if laser != 0 && stop != Some(start) {
                let end = stop.unwrap_or_else(|| std::array::from_fn(|i| start[i] + dir[i] * 95.));
                if laser == 2 {
                    out.line(start, end, 0.0015, 0xff2f42, 0.77);
                }
                if stop.is_some() {
                    // Bias towards the muzzle to clear the contacted surface.
                    out.push(
                        329.,
                        std::array::from_fn(|i| end[i] - 0.018 * dir[i]),
                        0.,
                        ZERO,
                        ZERO,
                    );
                }
            }
            if holo {
                let focus = stop.unwrap_or_else(|| {
                    std::array::from_fn(|i| start[i] + dir[i] * crate::aim::ZERO)
                });
                out.push(
                    327.,
                    focus,
                    m.accent as f32,
                    [m.rail, m.sight, m.radius],
                    [
                        f32::from(matches!(id, 1 | 3)),
                        f32::from(view.supported),
                        0.,
                    ],
                );
            }
        }
        let label = if id == FANG {
            "MELEE".to_string()
        } else if let Some(m) = view.magazine {
            if m.carrying {
                "INSERT"
            } else if combat.aiming.reload() == crate::aim::Reload::Manual {
                "GRIP HIP"
            } else {
                "REACH HIP"
            }
            .to_string()
        } else if gun.reload() > 0 {
            "RELOAD".to_string()
        } else if gun.ammo() == 0 && combat.aiming.reload() == crate::aim::Reload::Manual {
            "EJECT".to_string()
        } else {
            format!("{} / {}", gun.ammo(), combat.capacity())
        };
        let low = f32::from(id != FANG && gun.ammo() * 4 <= combat.capacity() && gun.reload() == 0);
        out.push(315., ZERO, low, ZERO, ZERO);
        out.text(ZERO, low, NAMES[id], 316., 0.);
        out.text(ZERO, low, &label, 316., 1.);
        if let Some(m) = view.magazine {
            // Centre the insertion cue on the controller, below the
            // actual receiver. The top of the cell reaches into the socket.
            out.push(332., ZERO, f32::from(m.carrying), [m.socket, 0., 0.], ZERO);
        }
    }
    let waypoint = view
        .waypoint
        .filter(|_| !menu && (!combat.started || combat.health > 0));
    if let Some([x, y]) = waypoint {
        let distance = (x - head[0]).hypot(y - head[1]);
        if distance > 2. {
            let z = rogue_shooter_exact::world::floor(x, y);
            let target = [x, y, z + 2.3 + distance * 0.036];
            out.push(323., target, 0., ZERO, ZERO);
            out.push(325., target, 0., ZERO, ZERO);
            out.text(
                target,
                0.,
                &format!("{} M", distance.round() as u32),
                324.,
                1.,
            );
        }
    }
    let casting = view.hook.as_ref().is_some_and(|hook| hook.extension > 0.);
    // Keep the wrist display out of the hit burst during the follow-through.
    let striking = combat
        .effects
        .punches
        .last()
        .is_some_and(|(age, _)| *age < 14);
    let roam_sprint = !combat.started && view.tactical;
    if let Some(hand) = view
        .left
        .filter(|_| !menu && !striking && (combat.running() || waypoint.is_some() || roam_sprint))
    {
        let [a, b, d, _] = hand[3];
        let mut wrist = basin(a, b, d);
        wrist[2] += 0.17;
        let d = (wrist[0] - head[0])
            .hypot(wrist[1] - head[1])
            .hypot(wrist[2] - head[2]);
        if d > 0.29 && arena.is_some() && !casting {
            wrist[2] -= 0.16;
            out.push(313., wrist, 0., ZERO, ZERO);
            out.text(wrist, 0., &format!("{} HP", combat.health), 314., 0.);
            out.text(
                wrist,
                0.,
                if view.tactical {
                    "TAC SPRINT"
                } else {
                    "A SCORES"
                },
                314.,
                1.,
            );
        }
        if arena.is_none()
            && d > 0.29
            && combat.running()
            && (!casting || combat.drive.active > 0 || combat.drive.window > 0)
        {
            for [x, y, w, h, color, alpha, shape, angle] in vr::vr_wrist(combat, view.tactical) {
                out.push(326., [x, y, w], h, [color, alpha, shape], [angle, 0., 0.]);
            }
        }
        if d > 0.29 && !casting && (combat.active() || waypoint.is_some() || roam_sprint) {
            if roam_sprint && waypoint.is_none() {
                wrist[2] -= 0.16;
            } else {
                out.push(
                    305.,
                    wrist,
                    0.,
                    waypoint.map_or(ZERO, |[x, y]| [x, y, 1.]),
                    ZERO,
                );
            }
            let status = if combat.started {
                format!("R{}  {} CR", combat.wave, combat.credits)
            } else {
                "FREE ROAM".into()
            };
            out.push(313., wrist, 0., ZERO, ZERO);
            out.text(wrist, 0., &status, 314., 0.);
            let power = match combat.power {
                1 => "GRAVITY",
                2 => "FIRE",
                3 => "STORM",
                _ => "A BUILD",
            };
            let info = if roam_sprint {
                "TAC SPRINT".into()
            } else if !combat.started {
                "A START".into()
            } else if combat.power == 0 {
                format!("{} KO  {power}", combat.kills)
            } else if combat.deploy > 0 {
                format!("{power}  {}S", combat.deploy.div_ceil(60))
            } else {
                format!("{power}  READY")
            };
            out.text(wrist, 0., &info, 314., 1.);
        }
    }
    if arena.is_none()
        && !menu
        && combat.started
        && !combat.active()
        && !(combat.solo && combat.health == 0)
    {
        let won = combat.health > 0;
        let starting = combat.wave == 0;
        out.push(309., head, f32::from(won), ZERO, ZERO);
        out.text(
            head,
            0.,
            if starting {
                "GET READY"
            } else if won {
                "ROUND CLEAR"
            } else {
                "KNOCKED OUT"
            },
            310.,
            0.,
        );
        let hint = if starting {
            "ROUND 1   A BUILD".into()
        } else if won {
            format!(
                "+{} CR   A BUILD   {}S",
                combat.round_pay,
                combat.wait.div_ceil(60)
            )
        } else {
            "A  PLAY AGAIN".into()
        };
        out.text(head, 0., &hint, 310., 1.);
    }
    let boss = &combat.horde.bots[0];
    // Options draws a texture on the same board instead of the parent sheet.
    let board = view.board.filter(|_| !options_open);
    if (!menu && arena.is_some())
        || board.is_some()
        || (!menu && combat.running() && boss.hp > 0 && boss.kind >= 12)
    {
        let kind = if board.is_some() { 320. } else { 322. };
        let sheet = board.and_then(|b| b.pause);
        let overlay = if let Some(m) = arena.filter(|_| {
            !menu
                || sheet.is_some_and(|s| {
                    matches!(s.page, vr::PausePage::Standings | vr::PausePage::Finish)
                })
        }) {
            vr::arena_overlay(m, menu, sheet.is_some_and(|s| s.frame))
        } else if let Some(sheet) = sheet {
            sheet.overlay(combat)
        } else {
            combat.arsenal.overlay(board.is_some_and(|b| b.using_pad()))
        };
        for [x, y, w, h, color, alpha, shape, angle] in overlay {
            out.push(kind, [x, y, w], h, [color, alpha, shape], [angle, 0., 0.]);
        }
    }
    if let Some(board) = board {
        if let Some([a, b]) = board.beam {
            let [start, end] = [a, b].map(|[x, y, z]| basin(x, y, z));
            out.line(start, end, 0.002, 0x38f6ff, 0.75);
        }
    }
    if let Some(wheel) = view.wheel {
        let current = combat.arsenal.id();
        let focus = wheel.hover.unwrap_or(current);
        out.push(
            330.,
            ZERO,
            wheel.hover.map_or(-1., |v| v as f32),
            [wheel.owned as f32, current as f32, wheel.slots() as f32],
            ZERO,
        );
        let hint = if wheel.hover.is_none() {
            "R STICK"
        } else if !wheel.contains(focus) {
            "LOCKED"
        } else if current == focus {
            "EQUIPPED"
        } else if combat.reload > 0 && !wheel.practice {
            "RELOADING"
        } else {
            "RELEASE"
        };
        out.text(ZERO, 0., NAMES[focus], 331., 0.);
        out.text(ZERO, 0., hint, 331., 1.);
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
    fn wrist_defense_shows_live_module_timers_and_shield() {
        use rogue_shooter_exact::build::defense::{DYNAMO, MEND};
        let mut c = Combat::default();
        c.start(&Motion::default());
        let labels = |c: &Combat| {
            vr::vr_wrist(c, false)
                .filter(|s| s[1] < -17.5 && s[6] >= 32.)
                .map(|s| s[6] as u8 as char)
                .collect::<String>()
        };
        assert_eq!(labels(&c), "");
        c.health = 45;
        c.barrier = 6;
        c.defense.rank[MEND] = 1;
        c.defense.rank[DYNAMO] = 1;
        assert_eq!(labels(&c), "6SHIELDMEND4SDYNAMO3S");
        for _ in 0..61 {
            c.step(&Motion::default());
        }
        assert_eq!(labels(&c), "6SHIELDMEND3SDYNAMO2S");
    }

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
        let mut gun = vr::Arsenal::default();
        gun.select(1);
        assert!(gun.tick(true, false));
        let trace = gun.resolve(&mut h, Motion::default(), eye, dir);
        let pos = trace.impacts[0].1;
        let mut effects = Effects::default();
        effects.shot(eye, dir, 1, trace, &before, &h.bots);
        let contacts = &effects.shots[0].contacts;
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
        assert_eq!(effects.shots[0].contacts[0].pos, pos);
        effects.advance();
        assert!(effects.shots.is_empty());
    }
    #[test]
    fn shot_stops_at_the_first_water_surface() {
        let h = world::water(-14., 14.).unwrap();
        let start = [-14., 14., h + 2.];
        let mut effects = Effects::default();
        let dir = [0., 0., -1.];
        let trace =
            vr::Arsenal::default().resolve(&mut Horde::default(), Motion::default(), start, dir);
        effects.shot(start, dir, 4, trace, &[], &[]);
        assert_eq!(effects.shots[0].end, [-14., 14., h]);
        assert_eq!(effects.shots[0].contacts[0].kind, 3.);
        assert!(vr::splash(start, [0., 0., -1.], [-14., 14., h + 1.]).is_none());
    }
}
