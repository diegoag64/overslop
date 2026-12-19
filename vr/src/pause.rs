//! Run menu. Keep it and its input edges out of the combat simulation.
use super::{settings::Menu, shop::Board};
use host::input::{XrButton as Button, XrInput};
use rogue_shooter_exact::crosswind::{Difficulty, Mode};
use rogue_shooter_exact::vr::{MapTarget, PausePage as Page, PauseSheet};

#[derive(Default, Debug, PartialEq, Clone, Copy)]
pub enum Action {
    #[default]
    None,
    Navigate,
    Waypoint,
    Resume,
    Play,
    Practice,
    Roam,
    Restart,
    End,
}

#[derive(Default)]
pub struct Pause {
    pub open: bool,
    pub board: Board,
    sheet: PauseSheet,
    root: Page,
    wrist_arm: bool,
    roll_start: Option<(i64, i64)>,
    wrist_request: bool,
    from_wrist: bool,
    map_cursor: Option<[f32; 2]>,
    space: Option<(u64, u32)>,
    menu_ready: bool,
    right_ready: bool,
    neutral: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use exact_game_core::math::{Quat, Vec3};

    #[test]
    fn title_uses_eye_height_and_heading_only() {
        let mut pause = Pause::home();
        let mut options = Menu::load(false, None).unwrap();
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        input.head.position = Vec3::new(0.4, 1.6, -0.2);
        for pitch in [0.35, std::f32::consts::FRAC_PI_2] {
            input.recenters += 1;
            input.head.rotation = Quat::from_axis_angle(Vec3::Y, std::f32::consts::FRAC_PI_2)
                * Quat::from_axis_angle(Vec3::X, pitch)
                * Quat::from_axis_angle(Vec3::Z, if pitch < 1. { 0.4 } else { 0. });
            pause.update(&input, true, 1, false, &mut options);
            let [right, up, forward, centre] = pause.board.axes;
            assert_eq!(up, [0., 1., 0., 0.]);
            assert!((right[2] + 1.).abs() < 0.001);
            assert!((forward[0] + 1.).abs() < 0.001);
            assert!((centre[0] + 1.05).abs() < 0.001);
            assert!((centre[1] - 1.6).abs() < 0.001);
            assert!((centre[2] + 0.2).abs() < 0.001);
        }
    }

    #[test]
    fn options_keeps_the_title_anchor_through_cancel_and_save() {
        let mut pause = Pause::home();
        let mut options = Menu::load(false, None).unwrap();
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        input.hands[1].active = true;
        input.hands[1].tracked = true;
        pause.update(&input, true, 1, false, &mut options);
        let anchor = pause.board.axes;
        for button in [Button::Secondary, Button::Primary] {
            options.begin();
            input.head.position.x += 0.22;
            input.head.rotation = Quat::from_axis_angle(Vec3::Y, 0.6);
            input.hands[1].buttons = 0;
            pause.update(&input, true, 1, false, &mut options);
            assert_eq!(pause.board.axes, anchor);
            input.hands[1].buttons = button.bit();
            pause.update(&input, true, 1, false, &mut options);
            assert!(!options.open && pause.at_home());
            assert_eq!(pause.board.axes, anchor);
        }
    }

    #[test]
    fn title_stick_opens_controls_and_options_and_never_resumes_a_run() {
        let mut pause = Pause::home();
        let mut options = Menu::load(false, None).unwrap();
        let mut input = XrInput {
            head_tracked: true,
            ..Default::default()
        };
        for h in &mut input.hands {
            h.active = true;
            h.tracked = true;
        }
        let mut tap = |pause: &mut Pause, options: &mut Menu, x, y, buttons| {
            input.hands[0].stick.x = 0.;
            input.hands[0].stick.y = 0.;
            input.hands[1].buttons = 0;
            pause.update(&input, true, 1, false, options);
            input.hands[0].stick.x = x;
            input.hands[0].stick.y = y;
            input.hands[1].buttons = buttons;
            pause.update(&input, true, 1, false, options)
        };
        let a = Button::Primary.bit();
        let back = Button::Secondary.bit();
        tap(&mut pause, &mut options, 0., -1., a);
        assert_eq!(pause.sheet.page, Page::Guide);
        tap(&mut pause, &mut options, 0., 0., back);
        assert!(pause.at_home());
        tap(&mut pause, &mut options, 1., 0., 0);
        tap(&mut pause, &mut options, 0., -1., a);
        assert!(options.open);
        tap(&mut pause, &mut options, 0., 0., back);
        assert!(!options.open && pause.at_home());
        tap(&mut pause, &mut options, 0., 0., back);
        assert!(pause.at_home());
    }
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
        for _ in 0..3 {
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
    pub fn home() -> Self {
        let mut menu = Self {
            open: true,
            root: Page::Home,
            ..Self::default()
        };
        menu.page(Page::Home);
        menu
    }
    pub fn at_home(&self) -> bool {
        self.open && self.sheet.page == Page::Home
    }
    pub fn results(&mut self, elapsed: i64) {
        if !self.open || self.sheet.page != Page::Results {
            *self = Self {
                open: true,
                ..Self::default()
            };
            self.page(Page::Results);
        } else {
            self.sheet.reveal += elapsed as f32 * 60. / 1_000_000_000.;
        }
    }
    pub fn practice(&self) -> Option<(Mode, Difficulty)> {
        self.sheet.mode.map(|mode| (mode, self.sheet.difficulty))
    }
    pub fn finish(&mut self) {
        if self.sheet.page != Page::Finish {
            self.page(Page::Finish);
            self.open = true;
            self.space = None;
            self.board = Board::default();
        }
    }
    pub fn waypoint(&self) -> Option<[f32; 2]> {
        self.sheet.waypoint
    }

    // Local +X points out of the left palm and into the right. Require a
    // deliberate roll near the head and a neutral wrist before rearming.
    pub fn wrist(
        &mut self,
        pair: &host::StereoFrame,
        comfort: crate::settings::Comfort,
        available: bool,
    ) {
        self.wrist_request = false;
        let input = &pair.input;
        let [left, right] = comfort.hands(input);
        if self.open
            || !available
            || !pair.focused
            || !input.head_tracked
            || !left.tracked
            || !left.active
        {
            self.roll_start = None;
            self.wrist_arm = false;
            return;
        }
        if self.space != Some((pair.focus_epoch, input.recenters)) {
            self.roll_start = None;
            self.wrist_arm = false;
        }
        let roll = left.aim.right().y * if comfort.lefty() { -1. } else { 1. };
        if roll < 0.38 {
            self.wrist_arm = true;
        }
        let delta = left.grip.position - input.head.position;
        let ahead = delta.dot(input.head.forward());
        if !self.wrist_arm
            || roll < 0.74
            || !(0.2..0.82).contains(&ahead)
            || !(-0.39..0.16).contains(&delta.y)
            || delta.dot(input.head.right()).abs() > 0.5
            || left.down(Button::Trigger)
            || right.down(Button::Trigger)
            || input.hands[1].down(Button::Primary)
        {
            self.roll_start = None;
            return;
        }
        let now = pair.time.as_nanos();
        let (start, last) = self.roll_start.get_or_insert((now, now));
        if !(0..=100_000_000).contains(&now.saturating_sub(*last)) {
            *start = now;
        }
        *last = now;
        if now.saturating_sub(*start) >= 350_000_000 {
            self.wrist_request = true;
            self.wrist_arm = false;
            self.roll_start = None;
        }
    }

    fn page(&mut self, page: Page) {
        self.map_cursor = None;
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
            let scores = self.sheet.mode.is_some() && press && a;
            if !menu && !self.wrist_request && !scores {
                return Action::None;
            }
            self.open = true;
            self.root = Page::Run;
            self.from_wrist = self.wrist_request && !menu;
            self.page(if scores {
                Page::Standings
            } else if self.from_wrist {
                Page::Map
            } else {
                Page::Run
            });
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
            // Re-arm the trigger without moving the parent page under the ray.
            self.board.point(input, false);
            self.neutral = false;
            action = Action::Navigate;
        } else if opening {
            action = Action::Navigate;
        } else if matches!(self.sheet.page, Page::Standings | Page::Finish) {
            self.board.beam = None;
            if press || menu {
                action = if self.sheet.page == Page::Standings {
                    Action::Resume
                } else if press && a {
                    Action::Restart
                } else {
                    Action::End
                };
            }
        } else if !self.sheet.ready() {
            // Consume held controls during the results reveal.
            self.board.point(input, r);
            self.board.beam = None;
        } else if self.sheet.page == Page::Map {
            let (xy, click) = self.board.point(input, r);
            if let Some(step) = super::controls::direction(input) {
                self.map_cursor = Some(MapTarget::step(self.map_cursor, step));
            } else if !self.board.using_pad() {
                self.map_cursor = None;
            }
            let xy = self.map_cursor.or(xy);
            self.sheet.pointer = xy;
            let target = xy.and_then(MapTarget::at);
            if menu || (press && back) || (click && target == Some(MapTarget::Close)) {
                if self.from_wrist {
                    action = Action::Resume;
                } else {
                    self.page(Page::Run);
                    action = Action::Navigate;
                }
            } else if (press && a) || (click && target == Some(MapTarget::Clear)) {
                if self.sheet.waypoint.take().is_some() {
                    action = Action::Waypoint;
                }
            } else if let Some(MapTarget::Place(point)) = target.filter(|_| click) {
                self.sheet.waypoint = Some(point);
                action = Action::Waypoint;
            }
        } else {
            let (xy, click) = self.board.point(input, r);
            let previous = self.sheet.hit();
            self.sheet.pointer = xy;
            let hit = self.sheet.hit();
            if let Some(row) = hit.filter(|_| hit != previous) {
                self.sheet.row = row;
            }
            let confirm = matches!(self.sheet.page, Page::Restart | Page::End | Page::Results);
            let home = self.sheet.page == Page::Home;
            let sideways = (confirm || home) && left.stick.x.abs() > left.stick.y.abs();
            let y = if sideways {
                -left.stick.x
            } else {
                left.stick.y
            };
            if !l || y.abs() < 0.32 {
                self.neutral = l;
            } else if self.neutral && y.abs() > 0.72 {
                let count = self.sheet.labels().len();
                self.sheet.row = if home {
                    if self.sheet.row == 4 {
                        if y > 0. && !sideways {
                            2
                        } else {
                            4
                        }
                    } else if !sideways && y < 0. && self.sheet.row >= 2 {
                        4
                    } else if sideways {
                        self.sheet.row / 2 * 2 + usize::from(y < 0.)
                    } else {
                        self.sheet.row % 2 + 2 * usize::from(y < 0.)
                    }
                } else if sideways {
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
                match self.sheet.page {
                    Page::Run => action = Action::Resume,
                    Page::Results => action = Action::End,
                    Page::Home => {}
                    _ => {
                        self.page(self.root);
                        action = Action::Navigate;
                    }
                }
            } else if (press && a) || (click && (hit.is_some() || self.board.using_pad())) {
                action = Action::Navigate;
                match (self.sheet.page, self.sheet.row) {
                    (Page::Home, 0) | (Page::Results, 0) => action = Action::Play,
                    (Page::Home, 1) => action = Action::Roam,
                    (Page::Home, 2) => self.page(Page::Guide),
                    (Page::Home, 3) => options.begin(),
                    (Page::Home, 4) => self.page(Page::Practice),
                    (Page::Practice, 0 | 1) => {
                        self.sheet.mode = Some(if self.sheet.row == 0 {
                            Mode::Teams
                        } else {
                            Mode::FreeForAll
                        });
                        action = Action::Practice;
                    }
                    (Page::Practice, 2) => {
                        self.sheet.difficulty = match self.sheet.difficulty {
                            Difficulty::Standard => Difficulty::Veteran,
                            Difficulty::Veteran => Difficulty::Relaxed,
                            Difficulty::Relaxed => Difficulty::Standard,
                        }
                    }
                    (Page::Run, 2) if self.sheet.mode.is_some() => self.page(Page::Standings),
                    (Page::Run, 3) if self.sheet.mode.is_some() => self.page(Page::Restart),
                    (Page::Run, 4) if self.sheet.mode.is_some() => self.page(Page::End),
                    (Page::Results, 1) => action = Action::End,
                    (Page::Run, 0) => action = Action::Resume,
                    (Page::Run, 1) => {
                        options.begin();
                    }
                    (Page::Run, 2) => self.page(Page::Guide),
                    (Page::Run, 3) => self.page(Page::Map),
                    (Page::Run, 4) if !started => action = Action::Restart,
                    (Page::Run, 4) => self.page(Page::Restart),
                    (Page::Run, 5) if !started => action = Action::End,
                    (Page::Run, 5) => self.page(Page::End),
                    (Page::Restart, 1) => action = Action::Restart,
                    (Page::End, 1) => action = Action::End,
                    _ => self.page(self.root),
                }
            }
        }
        if action == Action::End {
            *self = Self::home();
            self.board.place(input);
            self.board.pause = Some(self.sheet);
        } else if matches!(
            action,
            Action::Practice | Action::Play | Action::Roam | Action::Restart | Action::Resume
        ) {
            if action != Action::Resume {
                self.sheet.waypoint = None;
            }
            self.page(Page::Run);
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
