//! The board stays in tracking space while the player looks around. Both
//! eyes and the aim ray use the same centre, basis and metres per sheet unit.
use crate::{combat::Combat, feedback::Feedback};
use host::input::{XrButton, XrInput};

const SCALE: f32 = 2.5 / 1280.;
type Point = [f32; 3];
#[derive(Default, Clone, Copy)]
pub struct Board {
    pub axes: [[f32; 4]; 4],
    pub beam: Option<[Point; 2]>,
    pub pause: Option<rogue_shooter_exact::vr::PauseSheet>,
    ready: bool,
}
impl Board {
    pub fn place(&mut self, input: &XrInput) {
        let head = input.head;
        let centre = head.position + head.forward() * 1.45;
        self.axes = [head.right(), head.up(), head.forward(), centre].map(|v| [v.x, v.y, v.z, 0.]);
        self.axes[3][3] = SCALE;
        self.beam = None;
        self.ready = false;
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
        self.beam = hit.map(|(_, end)| [origin, end]);
        let held = hand.down(XrButton::Trigger);
        let click = tracked && self.ready && held && hit.is_some();
        self.ready = tracked && !held;
        (hit.map(|(xy, _)| xy), click)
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
        let click = pressed && !toggle;
        let tab = combat.shop.tab;
        let credits = combat.credits;
        let id = combat.arsenal.id();
        let power = combat.power;
        if tracked || toggle {
            combat.arsenal.browse(toggle, pointer, click);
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
