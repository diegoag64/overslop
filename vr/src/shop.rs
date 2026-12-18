//! The board stays in tracking space while the player looks around. Both
//! eyes and the aim ray use the same centre, basis and metres per sheet unit.
use crate::{combat::Combat, feedback::Feedback};
use exact_game_core::math::Vec3;
use host::input::{XrButton, XrInput};

const SCALE: f32 = 2.5 / 1280.;
type Point = [f32; 3];
#[derive(Default, Clone, Copy)]
pub struct Board {
    pub axes: [[f32; 4]; 4],
    pub beam: Option<[Point; 2]>,
    pub pause: Option<rogue_shooter_exact::vr::PauseSheet>,
    ready: bool,
    focus: Option<[usize; 2]>,
    back_ready: bool,
    pad_aim: Option<Vec3>,
}
impl Board {
    pub fn place(&mut self, input: &XrInput) {
        let head = input.head;
        // Take only the heading. When looking straight up or down the
        // horizontal projection of the right axis is better conditioned.
        let f = head.forward();
        let heading = if f.x.hypot(f.z) < 0.01 {
            let r = head.right();
            r.z.atan2(r.x)
        } else {
            f.x.atan2(-f.z)
        };
        let (s, c) = heading.sin_cos();
        let right = Vec3::new(c, 0., s);
        let forward = Vec3::new(s, 0., -c);
        let centre = head.position + forward * 1.45;
        self.axes = [right, Vec3::Y, forward, centre].map(|v| [v.x, v.y, v.z, 0.]);
        self.axes[3][3] = SCALE;
        self.beam = None;
        self.ready = false;
        self.focus = None;
        self.back_ready = false;
        self.pad_aim = None;
    }
    fn hit(&self, origin: Point, dir: Point) -> Option<([f32; 2], Point)> {
        let [right, up, normal, centre] = self.axes;
        let dot = |a: Point, b: [f32; 4]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let rel = |p: Point| std::array::from_fn(|i| p[i] - centre[i]);
        let along = dot(dir, normal);
        if along < 0.05 {
            return None;
        }
        let t = -dot(rel(origin), normal) / along;
        if !(0.01..=4.).contains(&t) {
            return None;
        }
        let end = std::array::from_fn(|i| origin[i] + dir[i] * t);
        let x = 640. + dot(rel(end), right) / SCALE;
        let y = 450. - dot(rel(end), up) / SCALE;
        ((0.0..=1280.).contains(&x) && (0.0..=900.).contains(&y)).then_some(([x, y], end))
    }
    pub fn point(&mut self, input: &XrInput, tracked: bool) -> (Option<[f32; 2]>, bool) {
        let hand = input.hands[1];
        let p = hand.aim.position;
        let origin = [p.x, p.y, p.z];
        let f = hand.aim.forward();
        let hit = if tracked {
            self.hit(origin, [f.x, f.y, f.z])
        } else {
            None
        };
        // A resting laser must not steal the D-pad selection. Hand control
        // back to the ray after a deliberate change of aim on the board.
        if super::controls::direction(input).is_some() {
            self.pad_aim = Some(f);
        } else if hit.is_some() && self.pad_aim.is_some_and(|at| at.dot(f) < 0.99) {
            self.pad_aim = None;
            self.focus = None;
        }
        let pad = self.pad_aim.is_some();
        let hit = hit.filter(|_| !pad);
        self.beam = hit.map(|(_, end)| [origin, end]);
        let held = hand.down(XrButton::Trigger);
        let click = tracked && self.ready && held && (hit.is_some() || pad);
        self.ready = tracked && !held;
        (hit.map(|(xy, _)| xy), click)
    }
    pub fn using_pad(&self) -> bool {
        self.pad_aim.is_some()
    }
    pub fn update(
        &mut self,
        input: &XrInput,
        tracked: bool,
        toggle: bool,
        combat: &mut Combat,
        feedback: &mut Feedback,
    ) {
        let (pointer, pressed) = self.point(input, tracked);
        let tab = combat.shop.tab;
        let back = input.hands[1].down(XrButton::Secondary);
        let cancel = tracked && self.back_ready && back;
        self.back_ready = tracked && !back;
        let accept = toggle && self.focus.is_some();
        let toggle = cancel || (toggle && !accept);
        let step = super::controls::direction(input);
        let mut cursor = pointer;
        if !toggle && (self.focus.is_some() || step.is_some()) {
            cursor = Some(rogue_shooter_exact::vr::shop_step(
                tab,
                &mut self.focus,
                step.unwrap_or_default(),
            ));
            self.beam = None;
        }
        let click = (pressed || accept) && !toggle;
        let credits = combat.credits;
        let id = combat.arsenal.id();
        let power = combat.power;
        if tracked || toggle || self.focus.is_some() {
            combat.arsenal.browse(toggle, cursor, click);
        } else {
            combat.shop.pointer = false;
        }
        if toggle || !combat.choosing || tab != combat.shop.tab {
            feedback.play("sleeve", None, 0.65, 1.);
            feedback.pulse(1, 0.24, 24);
        } else if click {
            let bought =
                credits != combat.credits || id != combat.arsenal.id() || power != combat.power;
            feedback.play(
                if bought { "deploy" } else { "hit" },
                None,
                0.54,
                if bought { 1.25 } else { 0.7 },
            );
            feedback.pulse(1, if bought { 0.55 } else { 0.14 }, 42);
        }
    }
}
