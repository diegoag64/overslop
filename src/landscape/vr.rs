//! Static basin geometry shared with the independent Windows stereo client.
use super::*;
pub use crate::render::enemy_palette;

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

pub const PLANTS: [usize; 13] = [24, 42, 43, 44, 45, 46, 47, 90, 91, 92, 93, 94, 95];
pub fn vegetation() -> impl Iterator<Item = Mesh> {
    PLANTS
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

pub fn plants(
    body: &crate::motion::Motion,
    detail: u8,
    mut add: impl FnMut(usize, [f32; 11], f32),
) {
    let mut sorted: [Vec<Item>; 96] = std::array::from_fn(|_| Vec::new());
    crate::meadow::fill(body, detail, 1., &mut sorted);
    for (group, id) in PLANTS.into_iter().enumerate() {
        for &item in &sorted[id] {
            let (_, [x, y, z], [w, d, h], yaw) = item.placement();
            let [u, v] = item.grade();
            let h = h * item.vr_coverage().sqrt();
            add(
                group,
                [x, y, z, yaw, w, d, h, id as f32, u, v, item.style()],
                radius(id, [w, d, h]),
            );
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

// First-wave roster. The instance tag selects a slot in the shared pose table.
pub fn enemies() -> impl Iterator<Item = Mesh> {
    archive::field().take(6).enumerate().map(|(id, model)| {
        let (vertices, indices) = model_data(&model.points(), &model.faces(), id, false);
        let instances = (0..9)
            .map(|i| [0., 0., 0., 0., 1., 1., 1., 201. + i as f32, 0., 0., 0.])
            .collect();
        Mesh {
            vertices,
            indices,
            instances,
        }
    })
}

/// Walking radius covered by the static VR scene, in metres.
pub const RANGE: f32 = 35.;

/// Sidewinder and Arc Comet in their authored +Y-forward rest pose.
pub fn weapons() -> impl Iterator<Item = Mesh> {
    [3, 0].into_iter().map(|index| {
        let model = archive::loadouts().nth(index).unwrap();
        let (vertices, indices) = model_data(&model.points(), &model.faces(), index, true);
        Mesh {
            vertices,
            indices,
            instances: vec![[0., 0., 0., 0., 1., 1., 1., -2., 0., 0., 0.]],
        }
    })
}

/// Packed position, signed normal, RGB paint and hull (road survey on terrain).
/// Each instance carries translation/yaw, scale/model and terrain grade.
pub struct Mesh {
    pub vertices: Vec<u8>,
    pub indices: Vec<u32>,
    pub instances: Vec<[f32; 11]>,
}

pub fn basin(eye: [f32; 3]) -> impl Iterator<Item = Mesh> {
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
    let mut groups = vec![Vec::new(); archive::field().count()];
    for d in scenery() {
        let (id, [x, y, z], [w, l, h], yaw) = d.item.placement();
        // Cover the walking range plus physical head movement.
        let distance = (x - eye[0]).hypot(y - eye[1]).hypot(z - eye[2]);
        if distance > d.distance * 1.48 + d.radius + RANGE + 3. {
            continue;
        }
        if matches!(id, 157 | 158) {
            continue;
        }
        // Only the slope-aware meshes in ink.wgsl use these fields as a grade.
        let style = d.item.style();
        if id == 31 {
            let [tint, _] = d.item.grade();
            groups[id].push([x, y, z, yaw, w, l, h, 31., tint, 0., style]);
            continue;
        }
        let [u, v] = match id {
            15 | 19 | 24 | 35 | 51..=53 | 88 | 118..=121 | 135 | 136 | 152..=156 | 159 => {
                d.item.grade()
            }
            30 if matches!(style, 4. | 5. | 9. | 10.) => d.item.grade(),
            _ => [0.; 2],
        };
        groups[id].push([x, y, z, yaw, w, l, h, id as f32, u, v, style]);
    }
    std::iter::once(terrain).chain(archive::field().zip(groups).enumerate().filter_map(
        |(id, (model, instances))| {
            if instances.is_empty() {
                return None;
            }
            let faces = model.faces();
            let (vertices, indices) = model_data(&model.points(), &faces, id, false);
            Some(Mesh {
                vertices,
                indices,
                instances,
            })
        },
    ))
}
