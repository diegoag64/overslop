//! Local weapon calibration. All lengths are in metres from the tracked grip.
use exact_game_core::math::{Lerp, Quat, Vec3};
use host::input::{XrButton, XrController};
use rogue_shooter_exact::{arsenal::FANG, world};

pub const LABELS: [&str; 7] = [
    "Sight",
    "Laser",
    "Grip pitch",
    "Aim smoothing",
    "Two-hand brace",
    "Roam target",
    "Reload",
];
pub const HINTS: [&str; 7] = [
    "LOOK THROUGH WITH ONE EYE",
    "SHOW THE SHOT PATH",
    "POSITIVE TILTS THE MUZZLE UP",
    "FILTER SMALL WRIST ROTATIONS",
    "SUPPORT UNDER THE FRONT GRIP",
    "FREE ROAM AT THE WATERFALL",
    "EJECT WITH RELOAD",
];
const VALUES: [&[&str]; 7] = [
    &["Original", "Holo"],
    &["Off", "Dot", "Beam"],
    &[
        "-20 DEG", "-15 DEG", "-10 DEG", "-5 DEG", "0 DEG", "+5 DEG", "+10 DEG", "+15 DEG",
        "+20 DEG",
    ],
    &["Off", "Light", "Medium", "Strong"],
    &["Off", "On"],
    &["Off", "5 M", "10 M", "25 M", "50 M"],
    &["Arcade", "Assisted", "Manual"],
];
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reload {
    Arcade,
    Assisted,
    Manual,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings([u8; LABELS.len()]);
impl Default for Settings {
    fn default() -> Self {
        Self([1, 0, 4, 0, 1, 0, 0])
    }
}
impl Settings {
    pub fn change(&mut self, row: usize, dir: i32) {
        self.0[row] = (self.0[row] as i32 + dir).rem_euclid(VALUES[row].len() as i32) as u8;
    }
    pub fn value(self, row: usize) -> &'static str {
        VALUES[row][self.0[row] as usize]
    }
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
    pub fn unpack(data: &[u8], previous: usize) -> Option<(&[u8], Self)> {
        if data.len() <= previous {
            return Some((data, Self::default()));
        }
        let (base, tail) = data.split_at(previous);
        let mut aim = Self::default();
        if !matches!(tail.len(), 6 | 7) {
            return None;
        }
        aim.0[..tail.len()].copy_from_slice(tail);
        aim.0
            .iter()
            .zip(VALUES)
            .all(|(&v, opts)| usize::from(v) < opts.len())
            .then_some((base, aim))
    }
    pub fn holo(self) -> bool {
        self.0[0] != 0
    }
    pub fn reload(self) -> Reload {
        [Reload::Arcade, Reload::Assisted, Reload::Manual][self.0[6] as usize]
    }
    pub fn laser(self) -> u8 {
        self.0[1]
    }
    pub fn distance(self) -> u8 {
        [0, 5, 10, 25, 50][self.0[5] as usize]
    }
}

pub const ZERO: f32 = 25.;
pub const BASE: f32 = 0.095;
pub struct Mount {
    pub reach: f32,
    pub bore: f32,
    pub sight: f32,
    pub rail: f32,
    pub radius: f32,
    pub accent: u32,
}
pub fn mount(id: usize, holo: bool) -> Mount {
    // Muzzle Y, bore Z, aperture Z, rail Y, lens radius (mm) and enamel.
    // Include the 10 mm forward translation in basin.wgsl. The two tube
    // centres match art/arsenal.py visor(), the Breacher has an open hood.
    let (y, z, h, rail, r, accent) = match id {
        0 => (259., 0., 105., 45., 24., 0xffbd19),
        1 => (450., 4., 75.4, 45., 18., 0x34e9ff),
        2 => (442., 3., 103., 55., 26., 0xff752b),
        3 => (556.5, 0., 86.3, 60., 24., 0xb79aff),
        4 => (177., 5.4, if holo { 65. } else { 39. }, 35., 22., 0xff424d),
        5 => (324.8, 10.2, 68., 92., 23., 0xffba55),
        FANG => (0., -95., -95., 0., 0., 0),
        7 => (412., 2., 78., 60., 17., 0xffce38),
        _ => unreachable!(),
    };
    Mount {
        reach: y * 0.001,
        bore: BASE + z * 0.001,
        sight: BASE + h * 0.001,
        rail: rail * 0.001,
        radius: r * 0.001,
        accent,
    }
}

#[derive(Default)]
pub struct Tracking {
    last: Option<(usize, Quat)>,
    pub supported: bool,
}
impl Tracking {
    pub fn sample(
        &mut self,
        settings: Settings,
        id: usize,
        mut gun: XrController,
        other: XrController,
        seconds: f32,
        free: bool,
    ) -> XrController {
        if id == FANG || !gun.tracked || !gun.active {
            *self = Self::default();
            return gun;
        }
        let pitch = (f32::from(settings.0[2]) - 4.) * 5.;
        let raw = gun.aim.rotation * Quat::from_axis_angle(Vec3::X, pitch.to_radians());
        gun.aim.rotation = raw;
        let mount = mount(id, settings.holo());
        let rest = gun.grip.position
            + gun.aim.forward() * (mount.reach * 0.60).clamp(0.12, 0.29)
            + gun.aim.up() * 0.018;
        self.supported = settings.0[4] != 0
            && free
            && other.active
            && other.tracked
            && !other.down(XrButton::Trigger)
            && (other.grip.position - rest).length() < if self.supported { 0.145 } else { 0.105 };
        let tau = [0., 0.018, 0.032, 0.052][settings.0[3] as usize]
            + if self.supported { 0.035 } else { 0. };
        if let Some((old, prev)) = self.last {
            if old == id && tau > 0. && seconds > 0. && seconds < 0.08 {
                // Fade out the filter on fast sweeps. Never delay translation.
                let fast = ((1. - raw.dot(prev).abs()) * 600.).clamp(0., 1.);
                gun.aim.rotation = prev.lerp(raw, 1. - (-seconds / tau).exp() * (1. - fast));
            }
        }
        self.last = Some((id, gun.aim.rotation));
        gun
    }
}

pub const RADIUS: f32 = 0.56;
#[derive(Default, Clone, Copy)]
pub struct Range {
    pub distance: u8,
    pub last: Option<[f32; 3]>,
}
impl Range {
    pub fn center(self) -> [f32; 3] {
        let y = f32::from(self.distance);
        [0., y, world::ground(0., y) + 1.65]
    }
    pub fn intersect(self, start: [f32; 3], dir: [f32; 3]) -> Option<[f32; 3]> {
        if self.distance == 0 || dir[1] <= 0.0001 {
            return None;
        }
        let [x, y, z] = self.center();
        let t = (y - start[1]) / dir[1];
        let pos = [start[0] + t * dir[0], y, start[2] + t * dir[2]];
        (t > 0. && (pos[0] - x).hypot(pos[2] - z) <= RADIUS && world::clear(start, pos))
            .then_some(pos)
    }
}

#[test]
fn aim_settings_preserve_previous_installs_and_reject_invalid_values() {
    let previous = [0; 25];
    assert_eq!(
        Settings::unpack(&previous, previous.len()),
        Some((&previous[..], Settings::default()))
    );
    let mut prefs = Settings::default();
    for row in 0..LABELS.len() {
        prefs.change(row, 1);
    }
    let mut data = [&previous[..], prefs.bytes()].concat();
    let mut legacy = prefs;
    legacy.change(6, -1);
    assert_eq!(
        Settings::unpack(&data[..data.len() - 1], previous.len()),
        Some((&previous[..], legacy))
    );
    assert_eq!(
        Settings::unpack(&data, previous.len()),
        Some((&previous[..], prefs))
    );
    *data.last_mut().unwrap() = 5;
    assert!(Settings::unpack(&data, previous.len()).is_none());
}

#[test]
fn range_is_clear_at_all_distances() {
    for distance in [5, 10, 25, 50] {
        let range = Range {
            distance,
            last: None,
        };
        let eye = rogue_shooter_exact::motion::Motion::default().eye();
        let center = range.center();
        let dy = (center[2] - eye) / center[1];
        assert_eq!(
            range.intersect([0., 0., eye], [0., 1., dy]),
            Some(center),
            "blocked at {distance}"
        );
        assert!(range.intersect([1., 0., eye], [0., 1., dy]).is_none());
    }
}
