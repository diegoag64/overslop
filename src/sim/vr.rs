//! Base-tier arsenal for the standalone stereo preview.
use super::*;

pub struct Arsenal(Box<State>);

impl Default for Arsenal {
    fn default() -> Self {
        let mut state = Box::<State>::default();
        state.tier = [1; 8];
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
        if self.reload() != 0 || id == self.id() || id >= STOCK.len() {
            return false;
        }
        self.0.equip(id);
        true
    }
    pub fn tick(&mut self, fire: bool, reload: bool) -> bool {
        let s = &mut self.0;
        s.flash = s.flash.saturating_add(1);
        s.cooldown = s.cooldown.saturating_sub(1);
        s.weapon_tick(fire, reload, false, false)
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
        let s = &mut self.0;
        s.body = body;
        use crate::arsenal::Impact;
        let mut trace = Trace::default();
        std::mem::swap(&mut s.horde, horde);
        s.attack_from(at, dir, |_, event| match event {
            Impact::Direct(slot, pos, _) => trace.impacts.push((slot, pos)),
            Impact::Wall(pos) => trace.wall = Some(pos),
            Impact::Blast(pos, radius) => trace.blast = Some((pos, radius)),
        });
        std::mem::swap(&mut s.horde, horde);
        trace.chain = s.arc;
        trace
    }
}
