//! Local PCVR preferences. Stick travel never scales tracked poses.
use host::input::{XrController, XrInput};

pub const LABELS: [&str; 6] = [
    "Turning",
    "Snap angle",
    "Turn speed",
    "Move speed",
    "Vignette",
    "Weapon hand",
];
const VALUES: [&[&str]; 6] = [
    &["Snap", "Smooth", "Off"],
    &["15 DEG", "30 DEG", "45 DEG", "60 DEG"],
    &["45 DEG/S", "60 DEG/S", "90 DEG/S", "120 DEG/S", "180 DEG/S"],
    &["50%", "65%", "80%", "90%", "100%"],
    &["Off", "Light", "Medium", "Strong"],
    &["Right", "Left"],
];
pub const HINTS: [&str; 6] = [
    "SNAP, SMOOTH OR PHYSICAL ONLY",
    "ANGLE PER RIGHT STICK FLICK",
    "FULL STICK IN SMOOTH MODE",
    "SCALES WALK AND BOTH SPRINTS",
    "SOFT EDGES DURING MOTION",
    "GRAPPLE AND RADAR SWITCH SIDES",
];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comfort([u8; LABELS.len()]);
impl Default for Comfort {
    fn default() -> Self {
        Self([0, 1, 2, 4, 0, 0])
    }
}
impl Comfort {
    pub fn change(&mut self, row: usize, dir: i32) {
        self.0[row] = (i32::from(self.0[row]) + dir).rem_euclid(VALUES[row].len() as i32) as u8;
    }
    pub fn value(self, row: usize) -> &'static str {
        VALUES[row][self.0[row] as usize]
    }
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
    pub fn unpack(data: &[u8]) -> Option<(&[u8], Self)> {
        let old = 10 + super::ACTIONS.len() + 2;
        if data.len() <= old {
            return Some((data, Self::default()));
        }
        let (base, tail) = data.split_at(old);
        let options = Self(tail.try_into().ok()?);
        options
            .0
            .iter()
            .zip(VALUES)
            .all(|(&v, opts)| usize::from(v) < opts.len())
            .then_some((base, options))
    }
    pub fn smooth(self) -> bool {
        self.0[0] == 1
    }
    pub fn angle(self, stick: f32, seconds: f32) -> f32 {
        let degrees = match self.0[0] {
            0 => [15., 30., 45., 60.][self.0[1] as usize],
            1 => [45., 60., 90., 120., 180.][self.0[2] as usize] * seconds,
            _ => 0.,
        };
        (degrees * stick).to_radians()
    }
    pub fn speed(self) -> f32 {
        [0.5, 0.65, 0.8, 0.9, 1.][self.0[3] as usize]
    }
    pub fn vignette(self) -> f32 {
        [0., 0.45, 0.75, 1.][self.0[4] as usize]
    }
    pub fn lefty(self) -> bool {
        self.0[5] != 0
    }
    // Gameplay poses and triggers only. Buttons, sticks and menu pointers stay physical.
    pub fn hands(self, input: &XrInput) -> [XrController; 2] {
        let mut hands = input.hands;
        if self.lefty() {
            hands.swap(0, 1);
        }
        hands
    }
}

#[test]
fn comfort_save_roundtrip_and_legacy_upgrade() {
    let old = [0; 10 + super::ACTIONS.len() + 2];
    assert_eq!(Comfort::unpack(&old), Some((&old[..], Comfort::default())));
    let mut options = Comfort::default();
    for row in 0..LABELS.len() {
        options.change(row, 1);
    }
    let mut data = [&old[..], options.bytes()].concat();
    assert_eq!(Comfort::unpack(&data), Some((&old[..], options)));
    *data.last_mut().unwrap() = 2;
    assert!(Comfort::unpack(&data).is_none());
    data.pop();
    assert!(Comfort::unpack(&data).is_none());
}
