//! Game actions use the independent inputs exposed by the pinned OpenXR host.
use exact_game_core::math::Vec2;
use host::input::{XrButton, XrInput};

const PAD: [XrButton; 4] = [
    XrButton::DpadUp,
    XrButton::DpadDown,
    XrButton::DpadLeft,
    XrButton::DpadRight,
];

pub fn direction(input: &XrInput) -> Option<[i8; 2]> {
    PAD.iter()
        .position(|&key| input.hands[0].down(key))
        .map(|i| [[0, 1], [0, -1], [-1, 0], [1, 0]][i])
}

#[derive(Default)]
pub struct Dpad {
    armed: Option<(u64, u32)>,
    wheel: Option<(u64, u32)>,
}
impl Dpad {
    // Route each press once, even if the press itself changes the active page.
    // Work on a copy so the physical poses and spectator inputs stay intact.
    pub fn route(&mut self, pair: &host::StereoFrame, in_menu: bool) -> XrInput {
        let mut input = pair.input;
        let dir = direction(&input);
        let right = input.hands[1];
        let left = &mut input.hands[0];
        let tracked = pair.focused && input.head_tracked && left.active && left.tracked;
        let space = (pair.focus_epoch, input.recenters);
        let fresh = tracked && self.armed == Some(space);
        let wheel = tracked
            && right.active
            && right.tracked
            && !in_menu
            && dir == Some([-1, 0])
            && (fresh || self.wheel == Some(space));
        self.wheel = wheel.then_some(space);
        self.armed = (tracked && dir.is_none()).then_some(space);
        if let Some([x, y]) = dir {
            if !fresh || !in_menu {
                for button in PAD {
                    left.buttons &= !button.bit();
                }
            }
            if wheel {
                left.buttons |= XrButton::DpadLeft.bit();
            } else if fresh {
                if in_menu {
                    left.stick = Vec2::new(x as f32, y as f32);
                } else if y != 0 {
                    left.buttons |= if y < 0 {
                        XrButton::Primary
                    } else {
                        XrButton::Secondary
                    }
                    .bit();
                } else {
                    left.buttons |= if x < 0 {
                        XrButton::DpadLeft
                    } else {
                        XrButton::DpadRight
                    }
                    .bit();
                }
            }
        }
        input
    }
}

pub const ACTIONS: [&str; 7] = [
    "Jump",
    "Sprint",
    "Next weapon",
    "Prev weapon",
    "Reload",
    "Slide",
    "Dodge",
];
pub const JUMP: usize = 0;
pub const SPRINT: usize = 1;
pub const NEXT: usize = 2;
pub const PREV: usize = 3;
pub const RELOAD: usize = 4;
pub const SLIDE: usize = 5;
pub const DODGE: usize = 6;

// Stable order in pcvr-v1.bin. Reserve the triggers, start and menu so that
// even a custom layout can always open settings, save and cancel.
#[derive(Clone, Copy)]
enum Key {
    Button(usize, XrButton),
    Vertical(i8),
}
const KEYS: [(Key, &str); 7] = [
    (Key::Button(1, XrButton::Secondary), "X"),
    (Key::Button(0, XrButton::Stick), "L click"),
    (Key::Vertical(1), "R stick up"),
    (Key::Vertical(-1), "R stick down"),
    (Key::Button(1, XrButton::Stick), "R click"),
    (Key::Button(0, XrButton::Squeeze), "L grip"),
    (Key::Button(1, XrButton::Squeeze), "R grip"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bindings([u8; ACTIONS.len()]);

impl Default for Bindings {
    fn default() -> Self {
        Self([0, 1, 2, 3, 4, 5, 6])
    }
}
impl Bindings {
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        // Keep the original five actions on upgrade, including custom grips.
        let result = if bytes.len() == 5 {
            let mut keys = Self::default();
            keys.0[..5].copy_from_slice(bytes);
            let mut remaining = (0..KEYS.len() as u8).filter(|k| !bytes.contains(k));
            keys.0[5] = remaining.next()?;
            keys.0[6] = remaining.next()?;
            keys
        } else {
            Self(bytes.try_into().ok()?)
        };
        bytes
            .iter()
            .enumerate()
            .all(|(i, &k)| (k as usize) < KEYS.len() && !bytes[..i].contains(&k))
            .then_some(result)
    }
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
    pub fn name(self, row: usize, frame: bool) -> &'static str {
        let index = self.0[row] as usize;
        if index == 0 && !frame {
            "B"
        } else {
            KEYS[index].1
        }
    }
    pub fn change(&mut self, row: usize, dir: i32, original: Self) {
        let next = (i32::from(self.0[row]) + dir).rem_euclid(KEYS.len() as i32) as u8;
        // Scrolling past a bound input should not displace its action.
        *self = original;
        if let Some(other) = self.0.iter().position(|&k| k == next) {
            self.0.swap(row, other);
        } else {
            self.0[row] = next;
        }
    }
    pub fn hand(self, action: usize) -> usize {
        match KEYS[self.0[action] as usize].0 {
            Key::Button(hand, _) => hand,
            Key::Vertical(_) => 1,
        }
    }
}

#[derive(Default)]
pub struct Controls {
    pub bindings: Bindings,
    armed: [bool; ACTIONS.len()],
    held: [bool; ACTIONS.len()],
    stick_ready: bool,
    horizontal: bool,
    vertical: i8,
}
pub struct Actions {
    pub turn: f32,
    pub pressed: [bool; ACTIONS.len()],
    pub jump_held: bool,
    pub slide_held: bool,
}
impl Controls {
    pub fn reset(&mut self) {
        *self = Self {
            bindings: self.bindings,
            ..Default::default()
        };
    }
    pub fn sample(&mut self, input: &XrInput, active: bool, smooth: bool) -> Actions {
        let [left, right] = input.hands;
        let tracked = [left, right].map(|h| active && h.active && h.tracked);
        let (x, y) = (right.stick.x, right.stick.y);
        let mut turn = 0.;
        // Lock one direction until both axes return to centre. A diagonal
        // gesture cannot turn the player and change weapons together.
        if !tracked[1] || x.abs().max(y.abs()) < 0.35 {
            self.horizontal = false;
            self.vertical = 0;
            self.stick_ready = tracked[1];
        } else if self.stick_ready {
            if x.abs() > y.abs() * 1.2 && (smooth || x.abs() > 0.75) {
                self.horizontal = true;
                self.stick_ready = false;
                turn = x.signum();
            } else if y.abs() > 0.75 && y.abs() > x.abs() * 1.2 {
                self.vertical = y.signum() as i8;
                self.stick_ready = false;
            }
        }
        if smooth && self.horizontal {
            turn = x.signum() * ((x.abs() - 0.35) / 0.65).clamp(0., 1.);
        }
        let mut pressed = [false; ACTIONS.len()];
        for (action, event) in pressed.iter_mut().enumerate() {
            let down = match KEYS[self.bindings.0[action] as usize].0 {
                Key::Button(hand, button) => input.hands[hand].down(button),
                Key::Vertical(dir) => self.vertical == dir,
            };
            let valid = tracked[self.bindings.hand(action)];
            *event = valid && self.armed[action] && down;
            self.held[action] = valid && down && (*event || self.held[action]);
            self.armed[action] = valid && !down;
        }
        Actions {
            turn,
            pressed,
            jump_held: self.held[JUMP],
            slide_held: self.held[SLIDE],
        }
    }
}
