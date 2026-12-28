//! Tracking-space version of the solo pause sheet. Picking and painting
//! share the same slanted button edges and 1280 × 900 coordinates as Build.
pub use super::map::MapTarget;
use super::*;
use crate::crosswind::{Difficulty, Mode};

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum PausePage {
    #[default]
    Run,
    Home,
    Practice,
    Standings,
    Finish,
    Results,
    Guide,
    Map,
    Restart,
    End,
}

#[derive(Default, Clone, Copy)]
pub struct PauseSheet {
    pub mode: Option<Mode>,
    pub difficulty: Difficulty,
    pub page: PausePage,
    pub row: usize,
    pub pointer: Option<[f32; 2]>,
    pub keys: [&'static str; 7],
    pub frame: bool,
    pub started: bool,
    pub reveal: f32,
    pub runner: [f32; 3],
    pub waypoint: Option<[f32; 2]>,
}

impl PauseSheet {
    pub fn labels(&self) -> &'static [&'static str] {
        match self.page {
            PausePage::Home => &[
                "PLAY",
                "FREE ROAM",
                "CONTROLS",
                "OPTIONS",
                "CROSSWIND PRACTICE",
            ],
            PausePage::Practice => match self.difficulty {
                Difficulty::Relaxed => &[
                    "TEAM DEATHMATCH",
                    "FREE FOR ALL",
                    "BOTS   /   RELAXED",
                    "BACK",
                ],
                Difficulty::Standard => &[
                    "TEAM DEATHMATCH",
                    "FREE FOR ALL",
                    "BOTS   /   STANDARD",
                    "BACK",
                ],
                Difficulty::Veteran => &[
                    "TEAM DEATHMATCH",
                    "FREE FOR ALL",
                    "BOTS   /   VETERAN",
                    "BACK",
                ],
            },
            PausePage::Standings | PausePage::Finish => &[],
            PausePage::Run if self.mode.is_some() => &[
                "RESUME",
                "OPTIONS",
                "STANDINGS",
                "RESTART MATCH",
                "LEAVE MATCH",
            ],
            PausePage::Restart if self.mode.is_some() => &["CANCEL", "RESTART MATCH"],
            PausePage::End if self.mode.is_some() => &["CANCEL", "LEAVE MATCH"],
            PausePage::Results => &["NEW RUN", "MAIN MENU"],
            PausePage::Run if self.started => &[
                "RESUME",
                "OPTIONS",
                "CONTROLS",
                "BASIN MAP",
                "RESTART RUN",
                "END RUN",
            ],
            PausePage::Run => &[
                "RESUME",
                "OPTIONS",
                "CONTROLS",
                "BASIN MAP",
                "START PRACTICE",
                "MAIN MENU",
            ],
            PausePage::Guide => &["BACK"],
            PausePage::Map => &[],
            PausePage::Restart => &["CANCEL", "RESTART RUN"],
            PausePage::End => &["CANCEL", "END RUN"],
        }
    }
    fn button(&self, row: usize) -> [f32; 4] {
        match self.page {
            PausePage::Home if row < 2 => [230. + row as f32 * 420., 510., 400., 100.],
            PausePage::Home if row == 4 => [326., 725., 628., 60.],
            PausePage::Practice => [350., 270. + row as f32 * 92., 580., 68.],
            PausePage::Home => [326. + (row - 2) as f32 * 320., 650., 308., 61.],
            PausePage::Results => [242. + row as f32 * 414., 622., 382., 78.],
            PausePage::Run => [179., 270. + row as f32 * 71., 396., 57.],
            PausePage::Guide => [474., 700., 332., 56.],
            _ => [242. + row as f32 * 414., 534., 382., 74.],
        }
    }
    pub fn hit(&self) -> Option<usize> {
        if !self.ready() {
            return None;
        }
        let [x, y] = self.pointer?;
        (0..self.labels().len()).find(|&row| {
            let s = Slab::within(self.button(row));
            let dy = y - s.y;
            let dx = x - s.left_at(dy);
            (0.0..=s.h).contains(&dy) && (0.0..=s.w).contains(&dx)
        })
    }
    pub fn ready(&self) -> bool {
        self.page != PausePage::Results || self.reveal >= RETRY_DELAY as f32
    }

    fn home(&self, hud: &mut Hud<'_>) {
        // The original SVG wordmark and gold plates float over the live falls.
        hud.shape([207., 68., 866., 187.2], WHITE, 1., 900, -0.05236);
        hud.slab(442., 255., 402., 50., GOLD);
        hud.slab(438., 250., 402., 50., INK);
        hud.centered(640., 260., 28., WHITE, "ENDLESS ARENA");
        for (i, label) in self.labels().iter().enumerate() {
            let face = Slab::within(self.button(i));
            let hot = self.row == i;
            let major = i < 2;
            let accent = if hot { GOLD } else { STEEL };
            hud.paint(face.part(3., 7., face.w, face.h), INK, 1.);
            hud.paint(face, INK, 1.);
            let x = face.left_at(face.h * 0.5) + face.w * 0.5;
            if major {
                let fill = face.part(5., 5., face.w - 10., face.h - 10.);
                hud.shape(
                    [fill.x, fill.y, fill.w, fill.h],
                    if hot { GOLD } else { NAVY },
                    1.,
                    901,
                    SLANT,
                );
                let ink = if hot { INK } else { WHITE };
                let size = 46_f32.min((face.w - 106.) / width(1., label));
                hud.centered(x - 30., face.y + (face.h - size) * 0.5, size, ink, label);
                let start = x - 30. + width(size, label) * 0.5 + 24.;
                for dx in [0., 17.] {
                    let u = start + dx;
                    let v = face.y + 50.;
                    hud.line([u, v - 16.], [u + 11., v + 1.], 8., ink);
                    hud.line([u + 11., v - 1.], [u - 3., v + 16.], 8., ink);
                }
            } else {
                hud.paint(face.part(0., face.h - 4., face.w, 4.), accent, 1.);
                hud.centered(x, face.y + 14., 29., if hot { GOLD } else { WHITE }, label);
            }
        }
        let hint = match self.row {
            0 => "SOLO   /   YELLOWJACKET   /   100 CR",
            1 => "EXPLORE THE BASIN   /   ALL WEAPONS",
            2 => "MOVEMENT   /   COMBAT   /   GRAPPLE",
            4 => "CROSSWIND   /   7 BOTS   /   2 MODES",
            _ => "GRAPHICS   /   AUDIO   /   BINDINGS",
        };
        hud.paint(Slab::within([302., 425., 676., 53.]), INK, 0.92);
        hud.centered(640., 439., 25., WHITE, hint);
        hud.paint(Slab::within([249., 801., 782., 50.]), INK, 0.92);
        hud.fit(
            640.,
            815.,
            21.,
            740.,
            COOL,
            if self.frame {
                "R TRIGGER   SELECT     L STICK / D-PAD   MOVE     A   ACCEPT"
            } else {
                "R TRIGGER   SELECT       L STICK   MOVE       A   ACCEPT"
            },
        );
    }

    pub fn overlay(&self, s: &State) -> Vec<[f32; 8]> {
        let mut items = Vec::with_capacity(560);
        let mut hud = Hud {
            team: None,
            items: &mut items,
            scale: 1.,
            origin: [0.; 2],
            w: 1280.,
            h: 900.,
        };
        if self.page == PausePage::Map {
            hud.vr_chart(s, self);
            return items.into_iter().map(Item::vr_sprite).collect();
        }
        if self.page == PausePage::Home {
            self.home(&mut hud);
            self.cursor(&mut hud);
            return items.into_iter().map(Item::vr_sprite).collect();
        }
        hud.shape([102., 35., 1076., 822.], INK, 0.96, 0, 0.);
        hud.shape([102., 35., 1076., 9.], GOLD, 1., 0, 0.);
        hud.shape([160., 772., 960., 3.], STEEL, 1., 0, 0.);
        let back = if self.frame { "X" } else { "B" };
        match self.page {
            PausePage::Home => unreachable!(),
            PausePage::Results => {
                hud.ending_at(s, self.reveal, false);
                if !self.ready() {
                    return items.into_iter().map(Item::vr_sprite).collect();
                }
            }
            PausePage::Standings | PausePage::Finish => unreachable!(),
            PausePage::Practice => {
                hud.title(
                    66.,
                    "LOCAL PRACTICE",
                    "CROSSWIND",
                    "SEVEN BOTS    /    SIX MINUTES",
                    GOLD,
                );
                hud.fit(
                    640.,
                    670.,
                    25.,
                    920.,
                    CYAN,
                    "4 VS 4   /   FIRST TO 40        FREE FOR ALL   /   FIRST TO 20",
                );
                hud.fit(
                    640.,
                    716.,
                    21.,
                    920.,
                    WHITE,
                    "YELLOWJACKET + ARC COMET    /    A   STANDINGS",
                );
            }
            PausePage::Run if self.mode.is_some() => {
                let mode = self.mode.unwrap();
                hud.title(66., "CROSSWIND", "PAUSED", mode.label(), GOLD);
                hud.shape([599., 270., 510., 341.], NAVY, 1., 0, 0.);
                hud.shape([599., 270., 8., 341.], CYAN, 1., 0, 0.);
                hud.fit(
                    854.,
                    308.,
                    32.,
                    450.,
                    GOLD,
                    &format!("FIRST TO {}", mode.goal()),
                );
                hud.fit(
                    854.,
                    374.,
                    25.,
                    445.,
                    WHITE,
                    &format!("{} HP    /    {} TAGS", s.health, s.kills),
                );
                hud.slab(660., 434., 388., 3., STEEL);
                hud.fit(854., 472., 24., 440., CYAN, "LOCAL PRACTICE");
                hud.fit(
                    854.,
                    522.,
                    24.,
                    440.,
                    WHITE,
                    &format!("7 BOTS    /    {:?}", self.difficulty).to_uppercase(),
                );
                hud.fit(
                    640.,
                    701.,
                    23.,
                    910.,
                    GOLD,
                    "A   STANDINGS      /      L TRIGGER   GRAPPLE      /      R TRIGGER   FIRE",
                );
            }
            PausePage::Run => {
                hud.title(
                    66.,
                    "OVERSLOP",
                    "PAUSED",
                    if s.in_court() {
                        "HOLLOW COURT"
                    } else {
                        "ENDLESS ARENA"
                    },
                    GOLD,
                );
                hud.shape([599., 270., 510., 412.], NAVY, 1., 0, 0.);
                hud.shape([599., 270., 8., 412.], CYAN, 1., 0, 0.);
                let x = 854.;
                let round = if self.started {
                    format!("ROUND {}   /   {} KOS", s.wave, s.kills)
                } else {
                    "FREE ROAM".into()
                };
                hud.fit(x, 300., 34., 449., GOLD, &round);
                hud.fit(
                    x,
                    353.,
                    24.,
                    410.,
                    WHITE,
                    &format!(
                        "{} HP     {} SHIELD     {} CR",
                        s.health, s.barrier, s.credits
                    ),
                );
                hud.slab(660., 408., 388., 3., STEEL);
                hud.centered(x, 441., 19., CYAN, "WEAPON    /    POWER");
                hud.fit(
                    x,
                    477.,
                    24.,
                    404.,
                    WHITE,
                    &format!(
                        "{}   /   {}",
                        NAMES[s.weapon as usize], POWERS[s.power as usize]
                    ),
                );
                hud.centered(x, 546., 19., CYAN, "MODS    /    DEFENSE");
                let build = perks(s)
                    .chain(
                        s.defense
                            .active()
                            .map(|i| crate::build::defense::MODULES[i].name),
                    )
                    .collect::<Vec<_>>();
                if build.is_empty() {
                    hud.centered(x, 587., 22., COOL, "NONE EQUIPPED");
                } else {
                    for (i, line) in build.chunks(build.len().div_ceil(3)).enumerate() {
                        hud.fit(
                            x,
                            575. + 27. * i as f32,
                            20.,
                            413.,
                            WHITE,
                            &line.join("   /   "),
                        );
                    }
                }
                hud.fit(
                    640.,
                    719.,
                    22.,
                    930.,
                    GOLD,
                    "LINK 3 DIFFERENT MOVES FOR OVERSLOP. KOS TRIGGER SHOCKWAVES.",
                );
            }
            PausePage::Map => unreachable!(),
            PausePage::Guide => {
                hud.title(
                    66.,
                    if self.started {
                        "RUN PAUSED"
                    } else {
                        "OVERSLOP"
                    },
                    "CONTROLS",
                    "JUMP ALONG A WALL TO RUN. PUSH FORWARD AND HOLD JUMP TO CLIMB.",
                    CYAN,
                );
                let [jump, sprint, next, prev, reload, slide, dodge] = self.keys;
                for (i, (key, label)) in [
                    ("L STICK", "MOVE"),
                    (sprint, "SPRINT / 2X TACTICAL"),
                    (jump, "JUMP / MANTLE"),
                    (slide, "SLIDE"),
                    (dodge, "DODGE"),
                    ("L TRIGGER", "GRAPPLE"),
                    ("R STICK L/R", "SNAP TURN"),
                    ("RAISE LEFT", "RADAR"),
                    ("R TRIGGER", "FIRE"),
                    (reload, "RELOAD"),
                    (next, "NEXT WEAPON"),
                    (prev, "PREV WEAPON"),
                    (if self.frame { "D-PAD UP" } else { "LEFT Y" }, "CAST POWER"),
                    ("A", "START / BUILD"),
                    ("R TRIGGER", "BUY IN BUILD"),
                    (if self.frame { "D-PAD DOWN" } else { "LEFT X" }, "PAUSE"),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = 170. + (i / 8) as f32 * 486.;
                    let y = 273. + (i % 8) as f32 * 47.;
                    hud.slab(x, y, 178., 37., NAVY);
                    hud.fit(x + 89., y + 7., 21., 159., CYAN, &key.to_ascii_uppercase());
                    hud.label(x + 193., y + 7., 21., WHITE, label);
                }
                hud.fit(
                    640.,
                    662.,
                    21.,
                    930.,
                    GOLD,
                    "HOLD THE GRAPPLE TO SWING. RELEASE TO COAST OR JUMP TO LAUNCH.",
                );
            }
            PausePage::Restart | PausePage::End if self.mode.is_some() => {
                hud.title(
                    202.,
                    "CROSSWIND",
                    if self.page == PausePage::Restart {
                        "RESTART MATCH?"
                    } else {
                        "LEAVE MATCH?"
                    },
                    "CURRENT SCORES WILL BE LOST.",
                    RED,
                );
            }
            PausePage::Restart | PausePage::End => {
                let restart = self.page == PausePage::Restart;
                hud.title(
                    202.,
                    "RUN PAUSED",
                    if restart { "RESTART RUN?" } else { "END RUN?" },
                    if restart {
                        "RETURN TO SPAWN AND START ROUND 1."
                    } else {
                        "RETURN TO THE MAIN MENU."
                    },
                    RED,
                );
                hud.fit(
                    640.,
                    427.,
                    24.,
                    924.,
                    GOLD,
                    "CURRENT PROGRESS, CREDITS AND UPGRADES WILL BE LOST.",
                );
            }
        }
        for (i, label) in self.labels().iter().enumerate() {
            let [x, y, w, h] = self.button(i);
            let selected = self.row == i;
            let danger = matches!(self.page, PausePage::Restart | PausePage::End) && i == 1;
            let accent = if danger { RED } else { GOLD };
            hud.slab(
                x - 4.,
                y + 6.,
                w,
                h,
                if selected { 0xA62630 } else { STEEL },
            );
            hud.slab(x, y, w, h, if selected { accent } else { NAVY });
            hud.centered(
                x + w * 0.5,
                y + h * 0.5 - 14.,
                28.,
                if selected { INK } else { WHITE },
                label,
            );
        }
        let move_input = if self.frame {
            "L STICK / D-PAD"
        } else {
            "L STICK"
        };
        hud.fit(
            640.,
            795.,
            20.,
            940.,
            COOL,
            &format!("R TRIGGER   SELECT     {move_input}   MOVE     A   ACCEPT     {back}   BACK"),
        );
        self.cursor(&mut hud);
        items.into_iter().map(Item::vr_sprite).collect()
    }
    fn cursor(&self, hud: &mut Hud<'_>) {
        if let Some([x, y]) = self.pointer {
            hud.mark(x, y, 24., INK, 1);
            hud.mark(x, y, 18., CYAN, 1);
            hud.mark(x, y, 9., WHITE, 1);
        }
    }
}
