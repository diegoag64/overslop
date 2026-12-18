//! Run menu. Keep it and its input edges out of the combat simulation.
use super::{settings::Menu, shop::Board};
use host::input::{XrButton as Button, XrInput};
use rogue_shooter_exact::vr::{PausePage as Page, PauseSheet};

#[derive(Default, Debug, PartialEq, Clone, Copy)]
pub enum Action {
    #[default]
    None,
    Navigate,
    Resume,
    Restart,
    End,
}

#[derive(Default)]
pub struct Pause {
    pub open: bool,
    pub board: Board,
    sheet: PauseSheet,
    space: Option<(u64, u32)>,
    menu_ready: bool,
    right_ready: bool,
    neutral: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stick_navigation_saves_options_without_resuming_and_back_cancels_restart() {
        let mut pause = Pause::default();
        let mut menu = Menu::load(false, None).unwrap();
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for h in &mut input.hands {
            h.active = true;
            h.tracked = true;
        }
        let mut step = |pause: &mut Pause, opts: &mut Menu, left, right, x, y| {
            input.hands[0].buttons = left;
            input.hands[1].buttons = right;
            input.hands[0].stick.x = x;
            input.hands[0].stick.y = y;
            pause.update(&input, true, 1, true, opts)
        };
        let a = Button::Primary.bit();
        let back = Button::Secondary.bit();
        let mut tap = |p: &mut Pause, m: &mut Menu, l, r, x, y| {
            step(p, m, 0, 0, 0., 0.);
            step(p, m, l, r, x, y)
        };
        tap(&mut pause, &mut menu, a, 0, 0., 0.);
        tap(&mut pause, &mut menu, 0, 0, 0., -1.);
        tap(&mut pause, &mut menu, 0, a, 0., 0.);
        assert!(menu.open && pause.open);
        let original = menu.quality;
        tap(&mut pause, &mut menu, 0, 0, 1., 0.);
        tap(&mut pause, &mut menu, 0, a, 0., 0.);
        assert!(!menu.open && pause.open);
        assert_ne!(menu.quality, original);
        for _ in 0..2 {
            tap(&mut pause, &mut menu, 0, 0, 0., -1.);
        }
        tap(&mut pause, &mut menu, 0, a, 0., 0.);
        assert_eq!(pause.sheet.page, Page::Restart);
        assert_eq!(pause.sheet.row, 0);
        tap(&mut pause, &mut menu, 0, 0, 1., 0.);
        assert_eq!(pause.sheet.row, 1);
        tap(&mut pause, &mut menu, 0, back, 0., 0.);
        assert_eq!(pause.sheet.page, Page::Run);
        assert!(pause.open);
        assert_eq!(tap(&mut pause, &mut menu, 0, back, 0., 0.), Action::Resume);
    }
}

impl Pause {
    fn page(&mut self, page: Page) {
        self.sheet.page = page;
        self.sheet.row = 0;
        self.neutral = false;
    }

    pub fn update(
        &mut self,
        input: &XrInput,
        focused: bool,
        epoch: u64,
        started: bool,
        options: &mut Menu,
    ) -> Action {
        let [left, right] = input.hands;
        let space = (epoch, input.recenters);
        if !focused || !input.head_tracked {
            self.space = None;
            self.menu_ready = false;
            self.right_ready = false;
            self.neutral = false;
            self.board.point(input, false);
            self.sheet.pointer = None;
            self.board.pause = self.open.then_some(self.sheet);
            if options.open {
                options.update(input, false);
            }
            return Action::None;
        }
        let changed = self.space.replace(space) != Some(space);
        let l = left.active && left.tracked;
        let r = right.active && right.tracked;
        let toggle = left.down(Button::Primary) || left.down(Button::Menu);
        let a = right.down(Button::Primary);
        let back = right.down(Button::Secondary);
        let menu = l && !changed && self.menu_ready && toggle;
        let press = r && !changed && self.right_ready && (a || back);
        self.menu_ready = l && !toggle;
        self.right_ready = r && !a && !back;
        let opening = !self.open;
        if opening {
            if !menu {
                return Action::None;
            }
            self.open = true;
            self.page(Page::Run);
            self.sheet.started = started;
            self.board.place(input);
        } else if changed {
            self.board.place(input);
            self.neutral = false;
        }
        let mut action = Action::None;
        if options.open {
            options.update(input, !changed);
            if options.open {
                return Action::None;
            }
            self.board.place(input);
            self.neutral = false;
            action = Action::Navigate;
        } else if opening {
            action = Action::Navigate;
        } else {
            let (xy, click) = self.board.point(input, r);
            let previous = self.sheet.hit();
            self.sheet.pointer = xy;
            let hit = self.sheet.hit();
            if let Some(row) = hit.filter(|_| hit != previous) {
                self.sheet.row = row;
            }
            let confirm = matches!(self.sheet.page, Page::Restart | Page::End);
            let sideways = confirm && left.stick.x.abs() > left.stick.y.abs();
            let y = if sideways {
                -left.stick.x
            } else {
                left.stick.y
            };
            if !l || y.abs() < 0.32 {
                self.neutral = l;
            } else if self.neutral && y.abs() > 0.72 {
                let count = self.sheet.labels().len();
                self.sheet.row = if sideways {
                    usize::from(y < 0.)
                } else {
                    (self.sheet.row + if y < 0. { 1 } else { count - 1 }) % count
                };
                self.neutral = false;
            }
            // If a stick and ray arrive together, always activate the pointed button.
            if let Some(row) = hit.filter(|_| click) {
                self.sheet.row = row;
            }
            if menu || (press && back) {
                if self.sheet.page == Page::Run {
                    action = Action::Resume;
                } else {
                    self.page(Page::Run);
                    action = Action::Navigate;
                }
            } else if (press && a) || (click && hit.is_some()) {
                action = Action::Navigate;
                match (self.sheet.page, self.sheet.row) {
                    (Page::Run, 0) => action = Action::Resume,
                    (Page::Run, 1) => {
                        options.begin();
                    }
                    (Page::Run, 2) => self.page(Page::Guide),
                    (Page::Run, 3) if !started => action = Action::Restart,
                    (Page::Run, 3) => self.page(Page::Restart),
                    (Page::Run, 4) => self.page(Page::End),
                    (Page::Restart, 1) => action = Action::Restart,
                    (Page::End, 1) => action = Action::End,
                    _ => self.page(Page::Run),
                }
            }
        }
        if matches!(action, Action::End | Action::Restart | Action::Resume) {
            self.open = false;
            self.board = Board::default();
            self.sheet.pointer = None;
        } else {
            self.sheet.frame = options.frame;
            self.sheet.keys = std::array::from_fn(|i| options.bindings.name(i, options.frame));
            if action == Action::Navigate {
                self.sheet.pointer = None;
                self.board.beam = None;
            }
            self.board.pause = Some(self.sheet);
        }
        action
    }
}
