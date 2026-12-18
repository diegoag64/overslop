//! Static basin geometry shared with the independent Windows stereo client.
use super::*;
pub use crate::render::enemy_palette;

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

/// Packed position, signed normal, RGB paint and hull (track distance on terrain).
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
        let [b, g, r, _] = (f(28) as u32).to_le_bytes();
        vertices.extend([r, g, b, 0]);
        vertices.extend(crate::world::path(f(0), f(4)).to_le_bytes());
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
        if distance > d.distance + d.radius + RANGE + 3. {
            continue;
        }
        // Cables and projected decals need their own procedural shaders.
        if matches!(id, 31 | 157 | 158) {
            continue;
        }
        // Only the slope-aware meshes in ink.wgsl use these fields as a grade.
        let style = d.item.style();
        let [u, v] = match id {
            15 | 24 | 35 | 51..=53 | 88 | 118..=121 | 135 | 136 | 152..=156 | 159 => d.item.grade(),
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
            let mut faces = model.faces();
            if (90..=93).contains(&id) {
                // Omit alpha-cut leaf cards, keeping the solid tree crowns.
                faces = faces
                    .chunks_exact(10)
                    .filter(|f| f[9] != 5)
                    .flatten()
                    .copied()
                    .collect();
            }
            let (vertices, indices) = model_data(&model.points(), &faces, id, false);
            Some(Mesh {
                vertices,
                indices,
                instances,
            })
        },
    ))
}
