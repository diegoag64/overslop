//! PCVR presentation preferences. Never enter the game's saved state.
mod comfort;
pub use comfort::Comfort;
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Settings,
    Controls,
    Comfort,
    Aim,
}

use super::controls::{Bindings, ACTIONS};
use host::input::{XrButton as Button, XrInput};
use std::path::PathBuf;
const NAMES: [&str; 4] = ["performance", "balanced", "high", "ultra"];
const LABELS: [&str; 7] = [
    "Preset",
    "Anti-aliasing",
    "Meadow",
    "Sun shadows",
    "Reflections",
    "Ink outlines",
    "Cloud layers",
];
const VALUES: [&[&str]; 6] = [
    &["Off", "4x MSAA"],
    &["Off", "Near", "Full", "Extended"],
    &["Off", "Hard", "Soft"],
    &["Sky", "Basin"],
    &["Off", "On"],
    &["1", "2", "4"],
];
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Quality(pub [u8; 6]);
const PRESETS: [Quality; 4] = [
    Quality([0, 0, 1, 0, 0, 0]),
    Quality([0, 1, 2, 0, 1, 0]),
    Quality([1, 2, 2, 1, 1, 1]),
    Quality([1, 3, 2, 1, 1, 2]),
];
impl Quality {
    fn decode(data: &[u8]) -> Option<Self> {
        let q = Self(data.try_into().ok()?);
        q.0.iter()
            .zip(VALUES)
            .all(|(&v, opts)| usize::from(v) < opts.len())
            .then_some(q)
    }
    fn name(self) -> &'static str {
        PRESETS
            .iter()
            .position(|&p| p == self)
            .map_or("custom", |i| NAMES[i])
    }
    fn change(&mut self, row: usize, dir: i32) {
        if row == 0 {
            let pos = PRESETS.iter().position(|q| q == self).unwrap_or(2);
            *self = PRESETS[(pos as i32 + dir).rem_euclid(4) as usize];
        } else {
            let v = &mut self.0[row - 1];
            *v = (i32::from(*v) + dir).rem_euclid(VALUES[row - 1].len() as i32) as u8;
        }
    }
}

const HANDS: usize = LABELS.len();
const SPECTATOR: usize = HANDS + 1;
const MIX_START: usize = SPECTATOR + 1;
const MIX_LABELS: [&str; 3] = ["Effects", "Music", "Haptics"];
const LEVELS: [&str; 5] = ["Off", "25%", "50%", "75%", "100%"];
const DEFAULT_MIX: [u8; 3] = [3, 2, 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionOptions {
    pub smooth: bool,
    pub melee: bool,
}
impl Default for MotionOptions {
    fn default() -> Self {
        Self {
            smooth: true,
            melee: true,
        }
    }
}
impl MotionOptions {
    fn bits(self) -> u8 {
        u8::from(self.smooth) | (u8::from(self.melee) << 1)
    }
    fn unpack(data: &[u8]) -> Option<(&[u8], Self)> {
        if data.len() == 10 + ACTIONS.len() + 2 {
            let (&bits, old) = data.split_last()?;
            (bits <= 3).then_some((
                old,
                Self {
                    smooth: bits & 1 != 0,
                    melee: bits & 2 != 0,
                },
            ))
        } else {
            Some((data, Self::default()))
        }
    }
}

// Preserve the six graphics bytes in existing installs. Preset changes
// never touch the independent effects, music and vibration levels.
fn decode(data: &[u8]) -> Option<(Quality, [u8; 3], bool, Bindings, bool)> {
    let (data, spectator) = if data.len() == 10 + ACTIONS.len() + 1 {
        match data.split_last()? {
            (&flag @ 0..=1, bytes) => (bytes, flag == 1),
            _ => return None,
        }
    } else {
        (data, false)
    };
    let (data, bindings) = if data.len() > 10 {
        (&data[..10], Bindings::decode(&data[10..])?)
    } else {
        (data, Bindings::default())
    };
    let q = Quality::decode(data.get(..6)?)?;
    let (levels, gloves) = match &data[6..] {
        [] => (DEFAULT_MIX, false),
        [a, b, c] => ([*a, *b, *c], false),
        [a, b, c, mode @ 0..=1] => ([*a, *b, *c], *mode == 1),
        _ => return None,
    };
    levels
        .iter()
        .all(|&v| v < 5)
        .then_some((q, levels, gloves, bindings, spectator))
}
#[derive(Clone)]
pub struct Menu {
    pub motion: MotionOptions,
    saved_motion: MotionOptions,
    pub spectator: bool,
    saved_spectator: bool,
    pub frame: bool,
    pub bindings: Bindings,
    saved_bindings: Bindings,
    row_bindings: Bindings,
    page: Page,
    pub aiming: crate::aim::Settings,
    saved_aiming: crate::aim::Settings,
    pub comfort: Comfort,
    saved_comfort: Comfort,
    page_ready: bool,
    pub gloves: bool,
    saved_gloves: bool,
    pub levels: [u8; 3],
    saved_levels: [u8; 3],
    pub quality: Quality,
    pub open: bool,
    pub dirty: bool,
    saved: Quality,
    file: Option<PathBuf>,
    row: usize,
    neutral: bool,
    held: bool,
}
impl Menu {
    pub fn load(live: bool, preset: Option<String>) -> super::Result<Self> {
        let file = live
            .then(|| std::env::var_os("LOCALAPPDATA"))
            .flatten()
            .map(|dir| PathBuf::from(dir).join("Overslop/pcvr-v1.bin"));
        let ((stored, levels, gloves, bindings, spectator), motion, comfort, aiming) = file
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|d| {
                let old = 10 + ACTIONS.len() + 2 + comfort::LABELS.len();
                let (data, aiming) = crate::aim::Settings::unpack(&d, old)?;
                let (data, comfort) = Comfort::unpack(data)?;
                let (data, motion) = MotionOptions::unpack(data)?;
                Some((decode(data)?, motion, comfort, aiming))
            })
            .unwrap_or((
                (PRESETS[2], DEFAULT_MIX, false, Bindings::default(), false),
                MotionOptions::default(),
                Comfort::default(),
                crate::aim::Settings::default(),
            ));
        let quality = if let Some(name) = preset {
            PRESETS[NAMES
                .iter()
                .position(|p| name.eq_ignore_ascii_case(p))
                .ok_or("unknown preset; fix: choose performance, balanced, high or ultra")?]
        } else {
            stored
        };
        println!("PCVR graphics: {}", quality.name());
        Ok(Self {
            motion,
            saved_motion: motion,
            bindings,
            spectator,
            saved_spectator: spectator,
            saved_bindings: bindings,
            row_bindings: bindings,
            frame: true,
            page: Page::Settings,
            comfort,
            saved_comfort: comfort,
            aiming,
            saved_aiming: aiming,
            page_ready: false,
            quality,
            saved: quality,
            levels,
            saved_levels: levels,
            gloves,
            saved_gloves: gloves,
            file,
            open: false,
            dirty: false,
            row: 0,
            neutral: false,
            held: true,
        })
    }
    pub fn spectator_enabled(&self) -> bool {
        if self.open {
            self.saved_spectator
        } else {
            self.spectator
        }
    }
    pub fn close_spectator(&mut self) {
        self.spectator = false;
        self.saved_spectator = false;
        self.dirty = true;
    }
    pub fn begin(&mut self) {
        self.open = true;
        self.page = Page::Settings;
        self.saved_comfort = self.comfort;
        self.saved_aiming = self.aiming;
        self.row = 0;
        self.saved_motion = self.motion;
        self.saved = self.quality;
        self.saved_levels = self.levels;
        self.saved_gloves = self.gloves;
        self.saved_spectator = self.spectator;
        self.saved_bindings = self.bindings;
        self.row_bindings = self.bindings;
        self.page_ready = false;
        self.dirty = true;
        self.neutral = false;
        self.held = true;
    }
    pub fn update(&mut self, input: &XrInput, focused: bool) {
        let [l, r] = input.hands;
        if !focused || !input.head_tracked {
            self.held = true;
            self.neutral = false;
            self.page_ready = false;
            return;
        }
        let left = l.active && l.tracked;
        let right = r.active && r.tracked;
        let toggle = left && (l.down(Button::Primary) || l.down(Button::Menu));
        let save = right && r.down(Button::Primary);
        let undo = right && r.down(Button::Secondary);
        let press = (toggle || save || undo) && !self.held;
        self.held = toggle || save || undo;
        if press && self.open {
            if undo {
                self.comfort = self.saved_comfort;
                self.aiming = self.saved_aiming;
                self.motion = self.saved_motion;
                self.quality = self.saved;
                self.levels = self.saved_levels;
                self.gloves = self.saved_gloves;
                self.spectator = self.saved_spectator;
                self.bindings = self.saved_bindings;
            } else if let Some(path) = &self.file {
                if let Err(e) = std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| {
                    std::fs::write(
                        path,
                        [
                            &self.quality.0[..],
                            &self.levels,
                            &[u8::from(self.gloves)],
                            self.bindings.bytes(),
                            &[u8::from(self.spectator), self.motion.bits()],
                            self.comfort.bytes(),
                            self.aiming.bytes(),
                        ]
                        .concat(),
                    )
                }) {
                    eprintln!(
                        "Settings apply for this session only ({e}); fix: check write access to {}",
                        path.display()
                    );
                }
            }
            self.open = false;
        } else if press && toggle {
            self.begin();
        } else if self.open {
            let switch = right && self.page_ready && r.stick.x.abs() > 0.72;
            if !right || r.stick.x.abs() < 0.32 {
                self.page_ready = right;
            }
            if switch || (left && self.row == 0 && l.down(Button::DpadUp) && self.neutral) {
                self.page_ready = false;
                let backwards = switch && r.stick.x < 0.;
                self.page = match (self.page, backwards) {
                    (Page::Settings, false) | (Page::Comfort, true) => Page::Controls,
                    (Page::Controls, false) | (Page::Aim, true) => Page::Comfort,
                    (Page::Comfort, false) | (Page::Settings, true) => Page::Aim,
                    _ => Page::Settings,
                };
                self.row_bindings = self.bindings;
                self.row = 0;
                self.dirty = true;
                self.neutral = false;
                return;
            }
            if !left {
                self.neutral = false;
                return;
            }
            let (x, y) = (l.stick.x, l.stick.y);
            if x.abs().max(y.abs()) < 0.32 {
                self.neutral = true;
            }
            if self.neutral && x.abs().max(y.abs()) > 0.72 {
                self.neutral = false;
                self.dirty = true;
                if y.abs() > x.abs() {
                    self.row_bindings = self.bindings;
                    let rows = match self.page {
                        Page::Settings => MIX_START + MIX_LABELS.len(),
                        Page::Controls => ACTIONS.len() + 3,
                        Page::Comfort => comfort::LABELS.len(),
                        Page::Aim => crate::aim::LABELS.len(),
                    };
                    self.row =
                        (self.row as i32 - y.signum() as i32).rem_euclid(rows as i32) as usize;
                } else if self.page == Page::Aim {
                    self.aiming.change(self.row, x.signum() as i32);
                } else if self.page == Page::Comfort {
                    self.comfort.change(self.row, x.signum() as i32);
                } else if self.page == Page::Controls {
                    if self.row == ACTIONS.len() + 2 {
                        self.motion.melee = !self.motion.melee;
                    } else if self.row == ACTIONS.len() + 1 {
                        self.motion.smooth = !self.motion.smooth;
                    } else if self.row == ACTIONS.len() {
                        self.bindings = Bindings::default();
                    } else {
                        self.bindings
                            .change(self.row, x.signum() as i32, self.row_bindings);
                    }
                } else {
                    if self.row == SPECTATOR {
                        self.spectator = !self.spectator;
                    } else if self.row == HANDS {
                        self.gloves = !self.gloves;
                    } else if self.row < HANDS {
                        self.quality.change(self.row, x.signum() as i32);
                    } else {
                        let v = &mut self.levels[self.row - MIX_START];
                        *v = (i32::from(*v) + x.signum() as i32).clamp(0, 4) as u8;
                    }
                }
            }
        }
    }
    pub fn panel(&self) -> Vec<u8> {
        let mut canvas = Canvas([15, 22, 45, 255].repeat(1024 * 768));
        let gold = [255, 197, 63, 255];
        let green = [94, 237, 210, 255];
        let white = [246, 244, 223, 255];
        canvas.rect(0, 0, 1024, 10, gold);
        for (x, label, page) in [
            (40, "SETTINGS", Page::Settings),
            (256, "CONTROLS", Page::Controls),
            (479, "COMFORT", Page::Comfort),
            (682, "AIM", Page::Aim),
        ] {
            canvas.text(x, 15, label, if self.page == page { gold } else { white });
        }
        canvas.text(
            807,
            15,
            if self.frame && self.row == 0 {
                "UP / RS"
            } else {
                "RS L/R"
            },
            green,
        );
        let rows: Vec<_> = if self.page == Page::Aim {
            crate::aim::LABELS.to_vec()
        } else if self.page == Page::Comfort {
            comfort::LABELS.to_vec()
        } else if self.page == Page::Controls {
            ACTIONS
                .into_iter()
                .chain(["Reset bindings", "Motion smoothing", "Physical melee"])
                .collect()
        } else {
            LABELS
                .into_iter()
                .chain(["Hands", "Spectator"])
                .chain(MIX_LABELS)
                .collect()
        };
        for (i, label) in rows.into_iter().enumerate() {
            let y = if self.page == Page::Controls {
                62 + i * 44
            } else {
                66 + i * 50
            };
            let selected = i == self.row;
            let ink = [20, 26, 49, 255];
            canvas.rect(
                38,
                y,
                948,
                if self.page == Page::Controls { 42 } else { 48 },
                if selected { gold } else { [35, 47, 76, 255] },
            );
            canvas.text(64, y, label, if selected { ink } else { white });
            let value = if self.page == Page::Aim {
                self.aiming.value(i)
            } else if self.page == Page::Comfort {
                self.comfort.value(i)
            } else if self.page == Page::Controls {
                if i > ACTIONS.len() {
                    if [self.motion.smooth, self.motion.melee][i - ACTIONS.len() - 1] {
                        "On"
                    } else {
                        "Off"
                    }
                } else if i == ACTIONS.len() {
                    "Default"
                } else {
                    self.bindings.name(i, self.frame)
                }
            } else if i == 0 {
                self.quality.name()
            } else if i == SPECTATOR {
                if self.spectator {
                    "1440p 60"
                } else {
                    "Off"
                }
            } else if i == HANDS {
                if self.gloves {
                    "Gloves"
                } else {
                    "Equipment"
                }
            } else if i >= MIX_START {
                LEVELS[usize::from(self.levels[i - MIX_START])]
            } else {
                VALUES[i - 1][self.quality.0[i - 1] as usize]
            };
            canvas.text(
                548,
                y,
                &format!("< {value} >"),
                if selected { ink } else { green },
            );
        }
        if self.page == Page::Aim {
            canvas.rect(38, 428, 948, 3, [60, 80, 107, 255]);
            canvas.text(64, 445, crate::aim::HINTS[self.row], green);
            let hints = if self.row == 6 {
                match self.aiming.reload() {
                    crate::aim::Reload::Arcade => [
                        "AUTO WHEN EMPTY",
                        "TAP RELOAD TO TOP UP",
                        "HOLD D-PAD LEFT FOR WHEEL",
                    ],
                    crate::aim::Reload::Assisted => [
                        "AUTO EJECT WHEN EMPTY",
                        "REACH TO HIP WITH FREE HAND",
                        "LIFT CELL UNDER GUN",
                    ],
                    crate::aim::Reload::Manual => [
                        "TAP RELOAD TO EJECT",
                        "HOLD FREE GRIP AT HIP",
                        "LIFT CELL UNDER GUN",
                    ],
                }
            } else {
                [
                    "SIGHTS ZEROED AT 25 M",
                    "TAP D-PAD L/R FOR RANGE",
                    "HOLD D-PAD LEFT FOR WHEEL",
                ]
            };
            for (i, line) in hints.into_iter().enumerate() {
                canvas.text(64, 505 + i * 48, line, white);
            }
        } else if self.page == Page::Comfort {
            canvas.rect(38, 397, 948, 3, [60, 80, 107, 255]);
            canvas.text(64, 422, comfort::HINTS[self.row], green);
            canvas.text(
                64,
                505,
                if self.comfort.lefty() {
                    "LEFT TRIGGER   FIRE"
                } else {
                    "RIGHT TRIGGER   FIRE"
                },
                white,
            );
            canvas.text(
                64,
                553,
                if self.comfort.lefty() {
                    "RIGHT TRIGGER   GRAPPLE"
                } else {
                    "LEFT TRIGGER   GRAPPLE"
                },
                white,
            );
            canvas.text(64, 601, "RIGHT TRIGGER   MENU POINTER", white);
        } else if self.page == Page::Controls {
            canvas.text(
                55,
                510,
                if self.row == crate::controls::SPRINT {
                    "DOUBLE TAP FOR TACTICAL SPRINT"
                } else {
                    "USED BUTTONS SWAP ACTIONS"
                },
                green,
            );
            for (i, (label, value)) in [
                ("Start / Build", "A"),
                ("Cast power", if self.frame { "D-pad up" } else { "Left Y" }),
                ("Pause", if self.frame { "D-pad down" } else { "Left X" }),
            ]
            .into_iter()
            .enumerate()
            {
                canvas.text(64, 550 + 38 * i, label, white);
                canvas.text(548, 550 + 38 * i, value, green);
            }
        }
        canvas.rect(38, 668, 948, 3, [60, 80, 107, 255]);
        canvas.text(
            43,
            687,
            if self.frame {
                "STICK/D-PAD   EDIT    A   SAVE    X   CANCEL"
            } else {
                "L STICK   EDIT      A   SAVE      B   CANCEL"
            },
            white,
        );
        canvas.0
    }
}
struct Canvas(Vec<u8>);
impl Canvas {
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: [u8; 4]) {
        for row in y..y + h {
            let start = (row * 1024 + x) * 4;
            for px in self.0[start..start + w * 4].chunks_exact_mut(4) {
                px.copy_from_slice(&color);
            }
        }
    }
    fn text(&mut self, mut x: usize, y: usize, text: &str, color: [u8; 4]) {
        let font = include_bytes!("../../assets/letters.bin");
        for ch in text.to_ascii_uppercase().bytes() {
            let index = usize::from(ch - 32);
            for j in 0..56 {
                for i in 0..48 {
                    let v = font[96 + (index / 16 * 56 + j) * 768 + (index % 16) * 48 + i];
                    if x + i >= 1024 || v <= 112 {
                        continue;
                    }
                    let alpha = u32::from(v - 112).saturating_mul(8).min(255);
                    let k = ((y + j) * 1024 + x + i) * 4;
                    for (c, src) in self.0[k..k + 3].iter_mut().zip(color) {
                        *c = ((u32::from(*c) * (255 - alpha) + u32::from(src) * alpha) / 255) as u8;
                    }
                }
            }
            x += usize::from(font[index]) + 1;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spectator_waits_for_save_and_can_be_closed_independently() {
        let mut menu = Menu::load(false, None).unwrap();
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for hand in &mut input.hands {
            hand.active = true;
            hand.tracked = true;
        }
        for save in [false, true] {
            input.hands[1].buttons = 0;
            menu.update(&input, true);
            input.hands[0].buttons = Button::Primary.bit();
            menu.update(&input, true);
            input.hands[0].buttons = 0;
            for _ in menu.row..SPECTATOR {
                input.hands[0].stick.y = 0.;
                menu.update(&input, true);
                input.hands[0].stick.y = -1.;
                menu.update(&input, true);
            }
            input.hands[0].stick.y = 0.;
            menu.update(&input, true);
            input.hands[0].stick.x = 1.;
            menu.update(&input, true);
            input.hands[0].stick.x = 0.;
            assert!(menu.spectator && !menu.spectator_enabled());
            input.hands[1].buttons = if save {
                Button::Primary
            } else {
                Button::Secondary
            }
            .bit();
            menu.update(&input, true);
            assert!(!menu.open);
            assert_eq!(menu.spectator_enabled(), save);
        }
        menu.close_spectator();
        assert!(!menu.spectator_enabled());
    }

    #[test]
    fn equipment_is_default_and_switching_to_gloves_can_be_cancelled() {
        let mut menu = Menu::load(false, None).unwrap();
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for h in &mut input.hands {
            h.active = true;
            h.tracked = true;
        }
        menu.update(&input, true);
        input.hands[0].buttons = Button::Primary.bit();
        menu.update(&input, true);
        input.hands[0].buttons = 0;
        assert!(!menu.gloves);
        // Move to the first row after graphics.
        for _ in 0..LABELS.len() {
            input.hands[0].stick.y = 0.;
            menu.update(&input, true);
            input.hands[0].stick.y = -1.;
            menu.update(&input, true);
        }
        input.hands[0].stick.y = 0.;
        menu.update(&input, true);
        input.hands[0].stick.x = 1.;
        menu.update(&input, true);
        assert!(menu.gloves);
        assert_eq!(menu.levels, DEFAULT_MIX);
        assert_eq!(menu.quality, PRESETS[2]);
        input.hands[1].buttons = Button::Secondary.bit();
        menu.update(&input, true);
        assert!(!menu.open && !menu.gloves);
    }
    #[test]
    fn comfort_page_turns_only_after_save() {
        let mut menu = Menu::load(false, None).unwrap();
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for h in &mut input.hands {
            h.active = true;
            h.tracked = true;
        }
        for save in [false, true] {
            menu.begin();
            input.hands[1].buttons = 0;
            for _ in 0..2 {
                menu.update(&input, true);
                input.hands[0].buttons = Button::DpadUp.bit();
                menu.update(&input, true);
                input.hands[0].buttons = 0;
            }
            menu.update(&input, true);
            input.hands[0].stick.x = 1.;
            menu.update(&input, true);
            input.hands[0].stick.x = 0.;
            assert_eq!(
                menu.quality, PRESETS[2],
                "Comfort must not change the graphics preset"
            );
            input.hands[1].buttons = if save {
                Button::Primary
            } else {
                Button::Secondary
            }
            .bit();
            menu.update(&input, true);
            assert!(!menu.open);
            assert_eq!(menu.comfort.smooth(), save);
        }
    }
    #[test]
    fn controls_page_saves_or_cancels_motion_options_together() {
        let mut menu = Menu::load(false, None).unwrap();
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for h in &mut input.hands {
            h.active = true;
            h.tracked = true;
        }
        for save in [false, true] {
            menu.begin();
            input.hands[1].buttons = 0;
            menu.update(&input, true);
            input.hands[0].buttons = Button::DpadUp.bit();
            menu.update(&input, true);
            input.hands[0].buttons = 0;
            assert!(menu.page == Page::Controls);
            for _ in 0..2 {
                menu.update(&input, true);
                input.hands[0].stick.y = 1.;
                menu.update(&input, true);
                input.hands[0].stick.y = 0.;
                menu.update(&input, true);
                input.hands[0].stick.x = 1.;
                menu.update(&input, true);
                input.hands[0].stick.x = 0.;
            }
            assert_eq!(menu.motion.bits(), 0);
            input.hands[1].buttons = if save {
                Button::Primary
            } else {
                Button::Secondary
            }
            .bit();
            menu.update(&input, true);
            assert!(!menu.open);
            assert_eq!(menu.motion.bits(), if save { 0 } else { 3 });
        }
    }
    #[test]
    fn edit_once_per_deflection_and_cancel_after_focus_loss() {
        let mut menu = Menu::load(false, None).unwrap();
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for h in &mut input.hands {
            h.active = true;
            h.tracked = true;
        }
        menu.update(&input, true);
        input.hands[0].buttons = Button::Primary.bit();
        menu.update(&input, true);
        assert!(menu.open && menu.dirty);
        input.hands[0].buttons = 0;
        menu.update(&input, true);
        input.hands[0].stick.x = 1.;
        for _ in 0..12 {
            menu.update(&input, true);
        }
        assert_eq!(menu.quality, PRESETS[3]);
        menu.update(&input, false);
        input.hands[1].buttons = Button::Primary.bit();
        menu.update(&input, true);
        assert!(menu.open);
        input.hands[1].buttons = 0;
        menu.update(&input, true);
        input.hands[1].buttons = Button::Secondary.bit();
        menu.update(&input, true);
        assert!(!menu.open);
        assert_eq!(menu.quality, PRESETS[2]);
        input.hands[1].buttons = 0;
        input.hands[0].stick.x = 0.;
        menu.update(&input, true);
        input.hands[0].buttons = Button::Menu.bit();
        menu.update(&input, true);
        input.hands[0].buttons = 0;
        menu.update(&input, true);
        input.hands[0].stick.y = -1.;
        menu.update(&input, true);
        assert_eq!(menu.row, 1);
        input.hands[0].stick.y = 0.;
        menu.update(&input, true);
        input.hands[0].stick.x = -1.;
        menu.update(&input, true);
        input.hands[1].buttons = Button::Primary.bit();
        menu.update(&input, true);
        assert!(!menu.open);
        assert_eq!(menu.quality.0[0], 0);
        assert_eq!(menu.quality.name(), "custom");
    }
    #[test]
    fn motion_options_upgrade_existing_saves() {
        let old = [
            &PRESETS[3].0[..],
            &DEFAULT_MIX,
            &[1],
            Bindings::default().bytes(),
            &[1],
        ]
        .concat();
        assert_eq!(
            MotionOptions::unpack(&old),
            Some((old.as_slice(), MotionOptions::default()))
        );
        for bits in 0..=4 {
            let data = [old.as_slice(), &[bits]].concat();
            if bits == 4 {
                assert!(MotionOptions::unpack(&data).is_none());
                continue;
            }
            let (base, flags) = MotionOptions::unpack(&data).unwrap();
            assert_eq!(flags.bits(), bits);
            assert_eq!(decode(base), decode(&old));
        }
    }
    #[test]
    fn spectator_setting_keeps_previous_bindings() {
        let mut data = [
            &PRESETS[2].0[..],
            &DEFAULT_MIX,
            &[0],
            Bindings::default().bytes(),
        ]
        .concat();
        data.push(1);
        assert_eq!(
            decode(&data),
            Some((PRESETS[2], DEFAULT_MIX, false, Bindings::default(), true))
        );
        *data.last_mut().unwrap() = 2;
        assert!(decode(&data).is_none());
    }
    #[test]
    fn haptics_cancel_and_presets_are_independent() {
        let mut menu = Menu::load(false, None).unwrap();
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for h in &mut input.hands {
            h.active = true;
            h.tracked = true;
        }
        menu.update(&input, true);
        input.hands[0].buttons = Button::Primary.bit();
        menu.update(&input, true);
        input.hands[0].buttons = 0;
        menu.update(&input, true);
        input.hands[0].stick.y = 1.;
        menu.update(&input, true);
        input.hands[0].stick.y = 0.;
        menu.update(&input, true);
        input.hands[0].stick.x = -1.;
        menu.update(&input, true);
        assert_eq!(menu.levels, [3, 2, 2]);
        assert_eq!(menu.quality, PRESETS[2]);
        input.hands[1].buttons = Button::Secondary.bit();
        menu.update(&input, true);
        assert_eq!(menu.levels, DEFAULT_MIX);
    }
    #[test]
    fn preserves_old_files_and_validates_levels() {
        let old = PRESETS[3].0;
        let keys = Bindings::default();
        assert_eq!(
            decode(&old),
            Some((PRESETS[3], DEFAULT_MIX, false, keys, false))
        );
        let mut data = [&old[..], &[0, 2, 4]].concat();
        assert_eq!(
            decode(&data),
            Some((PRESETS[3], [0, 2, 4], false, keys, false))
        );
        data.push(1);
        assert_eq!(
            decode(&data),
            Some((PRESETS[3], [0, 2, 4], true, keys, false))
        );
        let legacy = Bindings::decode(&[6, 1, 2, 3, 4]).unwrap();
        assert_eq!(legacy.bytes(), &[6, 1, 2, 3, 4, 0, 5]);
        let mut edited = keys;
        edited.change(0, 1, keys);
        let mut extended = [data.as_slice(), edited.bytes()].concat();
        assert_eq!(
            decode(&extended),
            Some((PRESETS[3], [0, 2, 4], true, edited, false))
        );
        extended[10] = extended[11];
        assert!(decode(&extended).is_none());
        extended[10] = 255;
        assert!(decode(&extended).is_none());
        data[9] = 2;
        assert!(decode(&data).is_none());
        data[9] = 0;
        data[7] = 5;
        assert!(decode(&data).is_none());
    }
    #[test]
    fn bindings_swap_only_the_displayed_pair_and_cancel_cleanly() {
        let mut menu = Menu::load(false, None).unwrap();
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for h in &mut input.hands {
            h.active = true;
            h.tracked = true;
        }
        input.hands[0].buttons = Button::Stick.bit();
        menu.update(&input, true);
        menu.update(&input, true);
        assert!(!menu.open);
        input.hands[0].buttons = Button::Primary.bit();
        menu.update(&input, true);
        input.hands[0].buttons = 0;
        menu.update(&input, true);
        input.hands[1].stick.x = 1.;
        menu.update(&input, true);
        input.hands[1].stick.x = 0.;
        assert!(menu.page == Page::Controls && menu.open);
        for _ in 0..2 {
            input.hands[0].stick.x = 0.;
            menu.update(&input, true);
            input.hands[0].stick.x = 1.;
            menu.update(&input, true);
        }
        assert_eq!(menu.bindings.bytes(), &[2, 1, 0, 3, 4, 5, 6]);
        input.hands[1].buttons = Button::Secondary.bit();
        menu.update(&input, true);
        assert!(!menu.open && menu.bindings == Bindings::default());
    }
    #[test]
    fn bounds_and_presets() {
        assert_eq!(Quality::decode(&[1, 4, 0, 0, 0, 0]), None);
        assert_eq!(Quality::decode(&[1, 2]), None);
        for mut q in PRESETS {
            for row in 0..LABELS.len() {
                let saved = q;
                q.change(row, 1);
                assert_ne!(saved, q);
                assert_eq!(Quality::decode(&q.0), Some(q));
                q.change(row, -1);
                assert_eq!(q, saved);
            }
        }
    }
}
