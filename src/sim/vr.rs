//! Stereo input adapter. The run, shop and weapon rules belong to the shared simulation.
use super::*;

#[derive(Clone)]
pub struct Arsenal(Box<State>);

impl Default for Arsenal {
    fn default() -> Self {
        let mut state = Box::<State>::default();
        state.tier = [1; 8];
        state.inventory = 0xff;
        // Activate adds the wave number. Keep the preview's first spawn seed (1).
        state.seed = 0;
        state.wait = 0;
        state.restock();
        state.equip(4);
        Self(state)
    }
}

#[derive(Default)]
pub struct Trace {
    pub chain: [Option<[f32; 3]>; 3],
    pub impacts: Vec<(usize, [f32; 3])>,
    pub wall: Option<[f32; 3]>,
    pub blast: Option<([f32; 3], u32)>,
}

impl Arsenal {
    /// Probe the same nearest contact as a single direct shot. Damage and
    /// hit reactions are confined to the scratch copy of the roster.
    pub fn sight(&self, start: [f32; 3], dir: [f32; 3]) -> Option<[f32; 3]> {
        let mut probe = self.0.horde;
        probe
            .shoot(start, dir, 1, 0)
            .map(|hit| hit.pos)
            .or_else(|| crate::arsenal::wall(start, dir))
    }
    pub fn solo(seed: u32, entry: u32) -> Self {
        Self(Box::new(State::run(seed, entry)))
    }
    pub fn state(&self) -> &State {
        &self.0
    }
    pub fn state_mut(&mut self) -> &mut State {
        &mut self.0
    }

    pub fn exit_court(&mut self) -> Motion {
        self.0.leave_court();
        self.0.body
    }
    pub fn begin(&mut self, body: Motion) {
        self.0.body = body;
        self.0.activate(&[[body.x, body.y, body.z]]);
    }

    pub fn browse(&mut self, toggle: bool, pointer: Option<[f32; 2]>, click: bool) {
        let s = &mut self.0;
        s.shop.pointer = pointer.is_some();
        if let Some(xy) = pointer {
            s.shop.cursor = xy;
        }
        let mut pad = Pad::default().pack();
        pad.pressed = if toggle {
            crate::controls::button("build")
        } else if click {
            crate::controls::button("fire")
        } else {
            0
        };
        s.shop_input(Pad::unpack(pad));
    }
    pub fn overlay(&self, dpad: bool) -> Vec<[f32; 8]> {
        crate::hud::vr_overlay(&self.0, dpad)
    }

    // Keep head and controller tracking live through a Court transfer. Never
    // drive the headset along the cinematic camera path.
    pub fn advance(
        &mut self,
        body: Motion,
        look: [f32; 3],
        cast: bool,
        launch: ([f32; 3], [f32; 3]),
    ) -> Option<Motion> {
        let s = &mut self.0;
        let prev = s.body;
        s.body = body;
        s.yaw = look[0].atan2(look[1]);
        s.pitch = look[2].clamp(-1., 1.).asin();
        s.time = s.time.wrapping_add(1);
        s.round_age = s.round_age.saturating_add(1);
        s.events = 0;
        s.motion_events(prev);
        crate::powers::tick_from(s, cast, Some(launch));
        s.advance_defense([prev.x, prev.y]);
        s.apply_mods(prev.mode() == "WALL RUN");
        if s.wait > 0 {
            s.wait -= 1;
            if s.wait == 65 && arena::royal(s.wave) {
                s.leave_court();
                return Some(s.body);
            }
            if s.wait == 0 {
                s.activate(&[[body.x, body.y, body.z]]);
                if s.gate != 0 {
                    while s.gate != 0 {
                        s.cross_gate();
                    }
                    return Some(s.body);
                }
            }
        }
        None
    }
    pub fn fields(&self) -> [[f32; 4]; 4] {
        let [titan, sweep] = self.0.horde.imprint();
        let drive = if self.0.health > 0 && self.0.drive.active > 0 {
            crate::render::momentum(&self.0)
        } else {
            [0.; 4]
        };
        [crate::powers::uniform(&self.0), titan, sweep, drive]
    }
    pub fn finish(&mut self, before: &Horde, damage: u32) -> bool {
        let s = &mut self.0;
        s.take_damage(damage);
        if s.horde.remaining() < before.remaining() {
            s.settle(before);
            if s.horde.remaining() == 0 && s.health > 0 {
                s.clear_round();
                return true;
            }
        }
        false
    }
    pub fn id(&self) -> usize {
        self.0.weapon as usize
    }
    pub fn ammo(&self) -> u32 {
        self.0.ammo
    }
    pub fn reload(&self) -> u32 {
        self.0.reload
    }
    pub fn flash(&self) -> u32 {
        self.0.flash
    }
    pub fn stop_flash(&mut self) {
        self.0.flash = NEVER;
    }
    pub fn select(&mut self, id: usize) -> bool {
        if self.reload() != 0
            || id == self.id()
            || id >= STOCK.len()
            || self.0.inventory & (1 << id) == 0
        {
            return false;
        }
        self.0.equip(id);
        true
    }
    pub fn cycle(&mut self, forward: bool) -> bool {
        // Keep the VR order in Free Roam. Filter it by purchases during a run.
        const ORDER: [usize; 8] = [4, 1, 2, 3, 5, 6, 7, 0];
        let index = ORDER.iter().position(|&id| id == self.id()).unwrap();
        let stride = if forward { 1 } else { ORDER.len() - 1 };
        (1..ORDER.len()).any(|i| self.select(ORDER[(index + stride * i) % ORDER.len()]))
    }
    pub fn tick(&mut self, fire: bool, reload: bool) -> bool {
        let s = &mut self.0;
        s.age();
        s.weapon_tick(fire, reload, false, false)
    }

    // In physical mode an empty chamber waits for a tracked insertion.
    // Age the action and cooldown even while the support hand is busy.
    pub fn physical_tick(&mut self, fire: bool) -> bool {
        if self.reload() == 0 && self.ammo() == 0 && self.id() != crate::arsenal::FANG {
            self.0.age();
            return false;
        }
        self.tick(fire, false)
    }

    pub fn insert_magazine(&mut self) {
        let s = &mut self.0;
        // The next weapon tick crosses the shared frame 72 refill event.
        s.reload_ticks = (71 * (s.reload_duration() - 1)).div_ceil(103);
        s.reload = 71;
    }

    // Swap ownership for the duration of the attack. The actual hit tests,
    // damage, status effects and pierce/chain selection stay in arsenal.rs.
    pub fn resolve(
        &mut self,
        horde: &mut Horde,
        body: Motion,
        at: [f32; 3],
        dir: [f32; 3],
    ) -> Trace {
        std::mem::swap(&mut self.0.horde, horde);
        let result = self.shoot(body, at, dir);
        std::mem::swap(&mut self.0.horde, horde);
        result
    }
    pub fn shoot(&mut self, body: Motion, at: [f32; 3], dir: [f32; 3]) -> Trace {
        let s = &mut self.0;
        s.body = body;
        use crate::arsenal::Impact;
        let mut trace = Trace::default();
        s.attack_from(at, dir, |_, event| match event {
            Impact::Direct(slot, pos, _) => trace.impacts.push((slot, pos)),
            Impact::Wall(pos) => trace.wall = Some(pos),
            Impact::Blast(pos, radius) => trace.blast = Some((pos, radius)),
        });
        trace.chain = s.arc;
        trace
    }
}
