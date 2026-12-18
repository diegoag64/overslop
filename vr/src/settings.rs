//! PCVR presentation preferences. Never enter the game's saved state.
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

pub struct Menu {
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
        let quality = if let Some(name) = preset {
            PRESETS[NAMES
                .iter()
                .position(|p| name.eq_ignore_ascii_case(p))
                .ok_or("unknown preset; fix: choose performance, balanced, high or ultra")?]
        } else {
            file.as_ref()
                .and_then(|p| std::fs::read(p).ok())
                .and_then(|d| Quality::decode(&d))
                .unwrap_or(PRESETS[2])
        };
        println!("PCVR graphics: {}", quality.name());
        Ok(Self {
            quality,
            saved: quality,
            file,
            open: false,
            dirty: false,
            row: 0,
            neutral: false,
            held: true,
        })
    }
    pub fn update(&mut self, input: &XrInput, focused: bool) {
        self.dirty = false;
        let [l, r] = input.hands;
        if !focused || !input.head_tracked {
            self.held = true;
            self.neutral = false;
            return;
        }
        let left = l.active && l.tracked;
        let right = r.active && r.tracked;
        let toggle = left && (l.down(Button::Primary) || l.down(Button::Stick));
        let save = right && r.down(Button::Primary);
        let undo = right && r.down(Button::Secondary);
        let press = (toggle || save || undo) && !self.held;
        self.held = toggle || save || undo;
        if press && self.open {
            if undo {
                self.quality = self.saved;
            } else if let Some(path) = &self.file {
                if let Err(e) = std::fs::create_dir_all(path.parent().unwrap())
                    .and_then(|_| std::fs::write(path, self.quality.0))
                {
                    eprintln!(
                        "Graphics apply for this session only ({e}); fix: check write access to {}",
                        path.display()
                    );
                }
            }
            self.open = false;
        } else if press && toggle {
            self.open = true;
            self.saved = self.quality;
            self.dirty = true;
            self.neutral = false;
        } else if self.open && left {
            let (x, y) = (l.stick.x, l.stick.y);
            if x.abs().max(y.abs()) < 0.32 {
                self.neutral = true;
            }
            if self.neutral && x.abs().max(y.abs()) > 0.72 {
                self.neutral = false;
                self.dirty = true;
                if y.abs() > x.abs() {
                    self.row = (self.row as i32 - y.signum() as i32).rem_euclid(LABELS.len() as i32)
                        as usize;
                } else {
                    self.quality.change(self.row, x.signum() as i32);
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
        canvas.text(44, 31, "OVERSLOP   /   PC VR", green);
        canvas.text(44, 90, "GRAPHICS", white);
        for (i, label) in LABELS.iter().enumerate() {
            let y = 156 + i * 71;
            let selected = i == self.row;
            let ink = [20, 26, 49, 255];
            canvas.rect(
                38,
                y,
                948,
                64,
                if selected { gold } else { [35, 47, 76, 255] },
            );
            canvas.text(64, y + 4, label, if selected { ink } else { white });
            let value = if i == 0 {
                self.quality.name()
            } else {
                VALUES[i - 1][self.quality.0[i - 1] as usize]
            };
            canvas.text(
                548,
                y + 4,
                &format!("< {value} >"),
                if selected { ink } else { green },
            );
        }
        canvas.rect(38, 668, 948, 3, [60, 80, 107, 255]);
        canvas.text(
            43,
            687,
            "L STICK   EDIT      A   SAVE      B   CANCEL",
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
        input.hands[0].buttons = Button::Stick.bit();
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
