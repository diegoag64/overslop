//! Static basin geometry shared with the independent Windows stereo client.
use super::*;
pub use crate::grapple::vr_grip;
pub use crate::hud::pause::{MapTarget, PausePage, PauseSheet};
pub use crate::hud::vr_drive;
pub use crate::hud::{arena_overlay, shop_step, visible_head};
pub use crate::punch::{Contact as PunchContact, Strike};
pub use crate::render::prints::atmosphere;
pub use crate::render::{courier_pose, harbor, harbor_pickups};
pub use crate::render::{enemy_palette, gloves};
pub fn harbor_maps() -> [Map; 3] {
    crate::render::harbor_maps()
}

pub fn couriers() -> impl Iterator<Item = Mesh> {
    archive::couriers().enumerate().map(|(i, m)| {
        let (vertices, indices) = model_data(&m.points(), &m.faces(), COURIER + i, false);
        Mesh {
            vertices,
            indices,
            instances: vec![],
        }
    })
}
pub use crate::sim::vr::{Arsenal, Trace};
use crate::world;

/// Same linear masks, depth survey and contact atlas as the window and web.
pub type Map = ([u32; 2], Vec<Vec<u8>>);
pub fn maps() -> [Map; 7] {
    use crate::render::vr_mips;
    [
        ([light::SIDE as u32; 2], vec![light::texture()]),
        ([1536; 2], vec![shade()]),
        (
            [512; 2],
            vr_mips(512, include_bytes!("../../assets/surfaces.rgba")),
        ),
        (
            [256; 2],
            vr_mips(256, include_bytes!("../../assets/glaze.rgba")),
        ),
        (
            [256; 2],
            vr_mips(256, include_bytes!("../../assets/leaves.rgba")),
        ),
        (
            [256; 2],
            vr_mips(256, include_bytes!("../../assets/prints.rgba")),
        ),
        (
            [(lamps::SIDE * lamps::PER) as u32, lamps::SIDE as u32],
            vec![lamps::texture()],
        ),
    ]
}

pub const DYNAMIC: [usize; 9] = [24, 42, 43, 44, 46, 47, SWIFT, 94, 95];
pub fn dynamic_meshes() -> impl Iterator<Item = Mesh> {
    DYNAMIC
        .map(|id| {
            let m = archive::field().nth(id).unwrap();
            let (vertices, indices) = model_data(&m.points(), &m.faces(), id, false);
            Mesh {
                vertices,
                indices,
                instances: vec![],
            }
        })
        .into_iter()
}

pub fn dynamic_instances(
    body: &crate::motion::Motion,
    detail: u8,
    time: f32,
    mut add: impl FnMut(usize, [f32; 11], f32),
    mut shadow: impl FnMut([f32; 11]),
) {
    let mut patches = Vec::new();
    let mut sorted: [Vec<Item>; 96] = std::array::from_fn(|_| Vec::new());
    if detail > 0 {
        crate::meadow::fill(body, detail - 1, 1., &mut sorted);
    }
    swifts::fill_at(
        [body.x, body.y, body.eye()],
        detail.saturating_sub(1),
        time,
        &mut sorted[SWIFT],
        &|_, _| true,
    );
    // The collision survey supplies full-size trees even at low quality.
    // Only their contact shadows come from the local meadow tiles.
    for id in [24, 45, 47, 90, 91, 92, 93] {
        for &item in &sorted[id] {
            let [x, y, _] = item.placement().1;
            if (x - body.x).hypot(y - body.y) < 65. {
                crate::render::prints::stamp(id, &item, &mut patches);
            }
        }
    }
    for (group, id) in DYNAMIC.into_iter().enumerate() {
        for &item in &sorted[id] {
            let (_, [x, y, z], [w, d, h], yaw) = item.placement();
            let [u, v] = item.grade();
            let h = if id == SWIFT {
                h
            } else {
                h * item.vr_coverage().sqrt()
            };
            add(
                group,
                [x, y, z, yaw, w, d, h, id as f32, u, v, item.style()],
                radius(id, [w, d, h]),
            );
        }
    }
    for t in patches {
        shadow(crate::render::prints::patch(t));
    }
}

/// Find the first visible water plane before the solid impact.
pub fn splash(start: [f32; 3], dir: [f32; 3], stop: [f32; 3]) -> Option<[f32; 3]> {
    if dir[2] >= -0.001 {
        return None;
    }
    (0..world::FALLS.len())
        .filter_map(|i| {
            let h = world::pool(i).level;
            if h <= stop[2] || h >= start[2] {
                return None;
            }
            let t = (h - start[2]) / dir[2];
            let p = [start[0] + t * dir[0], start[1] + t * dir[1], h];
            (world::water(p[0], p[1]) == Some(h)).then_some(p)
        })
        .max_by(|a, b| a[2].total_cmp(&b[2]))
}

/// Use the same warning window and cooldown as the flatscreen game.
pub fn incoming(
    horde: &mut crate::enemies::Horde,
    body: &crate::motion::Motion,
) -> Option<[f32; 3]> {
    if horde.alert(body) {
        horde.incoming(body).map(|bot| bot.center())
    } else {
        None
    }
}

pub fn tick_in_view(
    horde: &mut crate::enemies::Horde,
    body: &crate::motion::Motion,
    tick: u32,
    head: [f32; 3],
    forward: [f32; 3],
) -> u32 {
    horde.tick_in_view(
        [body.x, body.y, body.z],
        tick,
        head,
        forward,
        [body.vx, body.vy],
    )
}

/// Use the shared cast trajectories, terrain samples and boss warning footprints.
pub fn attacks(s: &crate::State, mut emit: impl FnMut([f32; 3], [f32; 3], f32, f32, [f32; 2])) {
    let mut sorted: [Vec<Item>; 32] = std::array::from_fn(|_| Vec::new());
    if s.cast.kind != 0 || s.horde.bots[0].kind >= 12 {
        crate::powers::draw(s, &mut sorted);
        crate::enemies::draw_attacks(s, &mut sorted);
    }
    crate::render::reactions::rings(s, &mut sorted[30]);
    for item in sorted[30..].iter().flatten() {
        let (model, at, size, angle) = item.placement();
        emit(
            at,
            size,
            angle,
            if model == 31 { 0. } else { item.style() },
            if model == 31 {
                [item.style(), item.grade()[0]]
            } else {
                item.grade()
            },
        );
    }
}

pub fn strike(
    head: [f32; 3],
    bot: &crate::enemies::Bot,
    socket: [f32; 3],
    mut emit: impl FnMut(usize, [f32; 3], [f32; 3], f32, [f32; 2]),
) {
    let mut sorted: [Vec<Item>; 32] = std::array::from_fn(|_| Vec::new());
    crate::enemies::strike_at(
        head,
        bot,
        Vec3::new(socket[0], socket[1], socket[2]),
        &mut sorted,
    );
    for group in &sorted[30..] {
        for &item in group {
            let (id, at, size, _) = item.placement();
            emit(id, at, size, item.style(), item.grade());
        }
    }
}

pub fn flight(bot: &crate::enemies::Bot) -> f32 {
    let travel = bot.flight_ticks();
    if bot.charge == 0 || bot.charge > travel {
        return -1.;
    }
    1. - bot.charge as f32 / travel as f32
}

// All regulars, bosses and the Court rig. The instance tag selects a slot in the shared pose table.
pub fn enemies() -> impl Iterator<Item = Mesh> {
    archive::field()
        .enumerate()
        .filter(|(id, _)| *id < 14 || *id == 60)
        .map(|(id, model)| {
            let (vertices, indices) = model_data(&model.points(), &model.faces(), id, false);
            let instances = (0..crate::enemies::CAPACITY)
                .map(|i| [0., 0., 0., 0., 1., 1., 1., 201. + i as f32, 0., 0., 0.])
                .collect();
            Mesh {
                vertices,
                indices,
                instances,
            }
        })
}

/// Match the simulation slots. The starter has its own rig archive.
pub fn weapons() -> impl Iterator<Item = Mesh> {
    std::iter::once(crate::render::starter()).chain(archive::loadouts().enumerate().map(
        |(index, model)| {
            let (vertices, indices) = model_data(&model.points(), &model.faces(), index, true);
            Mesh {
                vertices,
                indices,
                instances: vec![[0., 0., 0., 0., 1., 1., 1., -2., 0., 0., 0.]],
            }
        },
    ))
}

/// Packed position, signed normal, RGB paint and hull (road survey on terrain).
/// Each instance carries translation/yaw, scale/model and terrain grade.
pub struct Mesh {
    pub vertices: Vec<u8>,
    pub indices: Vec<u32>,
    pub instances: Vec<[f32; 11]>,
}

pub fn basin() -> impl Iterator<Item = Mesh> {
    let (ground, indices) = terrain_data();
    let mut vertices = Vec::with_capacity(ground.len() / 2);
    for v in ground.chunks_exact(48) {
        let f = |i| f32::from_le_bytes(v[i..i + 4].try_into().unwrap());
        vertices.extend_from_slice(&v[..12]);
        vertices.extend([16, 20, 24].map(|i| (f(i) * 127.).round() as i8 as u8));
        vertices.push(0);
        // Preserve the browser's warped road coordinates. Sample distance
        // after interpolation so a narrow track survives the 4 m lattice.
        vertices.extend_from_slice(&v[32..40]);
    }
    let terrain = Mesh {
        vertices,
        indices,
        instances: vec![[0., 0., 0., 0., 1., 1., 1., -1., 0., 0., 0.]],
    };
    std::iter::once(terrain).chain(archive::field().zip(groups()).enumerate().filter_map(
        |(id, (model, items))| {
            if items.is_empty() {
                return None;
            }
            let (vertices, indices) = model_data(&model.points(), &model.faces(), id, false);
            Some(Mesh {
                vertices,
                indices,
                instances: vec![],
            })
        },
    ))
}

// Keep the mesh order stable for the lifetime of the Vulkan buffers. Index
// every placement once, including the surfaces in the grapple survey which
// aren't in the ordinary scenery list.
fn groups() -> &'static [Vec<Decor>] {
    static GROUPS: std::sync::OnceLock<Vec<Vec<Decor>>> = std::sync::OnceLock::new();
    GROUPS.get_or_init(|| {
        let mut groups: Vec<Vec<Decor>> = archive::field().map(|_| Vec::new()).collect();
        for d in scenery() {
            groups[d.id].push(Decor {
                id: d.id,
                item: d.item,
                distance: d.distance,
                radius: d.radius,
            });
        }
        let mut add = |item: Item, distance| {
            let (id, _, size, _) = item.placement();
            groups[id].push(Decor {
                id,
                item,
                distance,
                radius: radius(id, size),
            });
        };
        crate::court::walls(0., |_, item| add(item, 500.));
        crate::meadow::trees(|item| add(item, 110.));
        groups
    })
}

/// Draw ranges move with the player. Submit both eyes from the same list.
/// Keep even small grips in range of a full cast plus room-scale movement.
pub fn scenery_instances(
    body: &crate::motion::Motion,
    tick: u32,
    mut add: impl FnMut(usize, [f32; 11], f32),
) {
    for (group, items) in groups().iter().filter(|g| !g.is_empty()).enumerate() {
        for decor in items {
            let item = decor.item;
            let (id, [x, y, z], [w, l, h], yaw) = item.placement();
            let reach = (decor.distance * 1.48).max(world::GRAPPLE_RANGE + 4.) + decor.radius;
            if (x - body.x).powi(2) + (y - body.y).powi(2) > reach * reach {
                continue;
            }
            let style = item.style();
            // The two auxiliary values also carry rig data, e.g. a cable's
            // rise and the bank of a bird. Preserve the desktop instance layout.
            let [mut u, v] = item.grade();
            if matches!(id, 27 | 74) {
                u = world::sway(item, tick);
            }
            add(
                group,
                [x, y, z, yaw, w, l, h, id as f32, u, v, style],
                decor.radius,
            );
        }
    }
}
