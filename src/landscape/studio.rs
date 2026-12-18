//! Export the placements and terrain used by the renderer before culling.
//! Build the navigation snapshot on the host in previews and tests.
mod exl;
use self::exl::{Level, Role, Shape, Vertex};
use super::*;
use exact_game_core::math::{Pose, Quat};
use std::{collections::HashMap, io, path::Path};

const DISTRICTS: [&str; 4] = ["Oasis Falls", "Cloud-Reach", "Rust Ridge", "Titan Gate"];

fn up([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, z, -y)
}
fn xyz(bytes: &[u8]) -> [f32; 3] {
    [0, 4, 8].map(|i| f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()))
}
fn paint(rgb: [u8; 3]) -> [u8; 4] {
    let [r, g, b] = rgb.map(|c| (255. * (c as f32 / 255.).powf(2.2)).round() as u8);
    [r, g, b, 255]
}

fn terrain(atlas: &[u8]) -> (Shape, Vec<[f32; 3]>) {
    let (data, source) = terrain_data();
    // Overslop evaluates the road warp and district boundaries on the
    // original lattice. Interpolate the same survey over the new edges.
    let mut survey: Vec<_> = data.chunks_exact(48).map(|v| xyz(&v[32..])).collect();
    // Bake a simplified version of the district, road and paving shader.
    let sample = |p: Vec3, normal: Vec3| {
        let (x, y) = (p.x, -p.z);
        let area = sector(x, y);
        let rgb = if !(-500. ..=500.).contains(&x) || !(-140. ..=860.).contains(&y) {
            [174, 124, 95]
        } else {
            let u = ((x + 500.) * 1.536) as usize;
            let v = ((y + 140.) * 1.536) as usize;
            let pixel = &atlas[(u.min(1535) + v.min(1535) * 1536) * 4..];
            let base = if pixel[0] < 174 {
                [
                    [193, 156, 123],
                    [185, 162, 132],
                    [151, 119, 99],
                    [120, 103, 143],
                ][area]
            } else if path(x, y) < 0.35 {
                [
                    [233, 176, 108],
                    [219, 163, 109],
                    [192, 99, 53],
                    [153, 122, 153],
                ][area]
            } else {
                [
                    [121, 169, 67],
                    [110, 162, 118],
                    [193, 123, 50],
                    [110, 82, 146],
                ][area]
            };
            let light =
                (0.94 + 0.06 * (x * 0.17).sin() * (y * 0.21).cos()) * pixel[3] as f32 / 255.;
            base.map(|c| (c as f32 * light) as u8)
        };
        Vertex {
            position: p,
            normal,
            colour: paint(rgb),
        }
    };
    let mut vertices: Vec<_> = data
        .chunks_exact(48)
        .map(|v| sample(up(xyz(v)), up(xyz(&v[16..]))))
        .collect();
    // Split each original land triangle in four for the narrower tracks.
    // Interpolation leaves the walk surface and its diagonals unchanged.
    let mut edges = HashMap::new();
    let mut middle = |a: u32, b: u32| {
        *edges.entry((a.min(b), a.max(b))).or_insert_with(|| {
            let i = vertices.len() as u32;
            let (u, v) = (survey[a as usize], survey[b as usize]);
            survey.push(std::array::from_fn(|k| (u[k] + v[k]) * 0.5));
            let (a, b) = (vertices[a as usize], vertices[b as usize]);
            vertices.push(sample(
                (a.position + b.position) * 0.5,
                (a.normal + b.normal).normalize_or_zero(),
            ));
            i
        })
    };
    let mut indices = Vec::new();
    for &[a, b, c] in source.as_chunks::<3>().0 {
        let (u, v, w) = (middle(a, b), middle(b, c), middle(c, a));
        indices.extend([a, u, w, u, b, v, w, v, c, u, v, w]);
    }
    (Shape { vertices, indices }, survey)
}

fn kit_shape(id: usize, flat: bool, model: &archive::Model) -> Shape {
    let mut faces = model.faces();
    // Transparent leaf cards depend on a texture cutout. Keep the actual
    // branches and crown underneath instead of opaque rectangles.
    if (90..=93).contains(&id) {
        faces = faces
            .chunks_exact(10)
            .filter(|f| f[9] != 5)
            .flatten()
            .copied()
            .collect();
    }
    let (data, indices) = model_data(&model.points(), &faces, id, false);
    let vertices = data
        .chunks_exact(24)
        .map(|v| {
            let [x, y, z] = xyz(v);
            let mut p = up([x, y, z]);
            let mut n = up([12, 13, 14].map(|i| v[i] as i8 as f32)).normalize_or_zero();
            let mut rgb = [v[16], v[17], v[18]];
            if id == 30 {
                rgb = if flat {
                    [29, 162, 185]
                } else {
                    [110, 222, 238]
                };
                if flat {
                    p = up([x, z - 0.5, 0.]);
                    n = Vec3::Y;
                }
            }
            Vertex {
                position: p,
                normal: n,
                colour: paint(rgb),
            }
        })
        .collect();
    Shape { vertices, indices }
}

fn placement(item: Item) -> Pose {
    let (id, at, [w, d, h], yaw) = item.placement();
    let mut pose = Pose {
        translation: up(at),
        rotation: Quat::from_axis_angle(Vec3::Y, -yaw),
        scale: Vec3::new(w, h, d),
    };
    if id == 31 {
        // The cable shader stores its far endpoint in the scale slot.
        let end = up([w, d, h]);
        let delta = end - pose.translation;
        let forward = delta.normalize_or_zero();
        let axis = forward
            .cross(if forward.y.abs() > 0.98 {
                Vec3::X
            } else {
                Vec3::Y
            })
            .normalize_or_zero();
        pose.translation = (pose.translation + end) * 0.5;
        pose.rotation = Quat::from_columns(axis, forward.cross(axis), -forward);
        pose.scale = Vec3::new(item.style(), item.style(), delta.length());
    } else if matches!(id,15|35|51..=53|88|118..=121|135|136|152..=156|158|159) {
        // EXL1 has rigid poses and scale. Approximate the shader's ground
        // shear with a tilt, preserving the span along the local X axis.
        let [gx, gy] = item.grade();
        let normal = up([-gx, -gy, 1.]).normalize_or_zero();
        let mut along = pose.rotation.rotate(Vec3::X);
        along.y = gx * along.x - gy * along.z;
        pose.scale.x *= along.length();
        let x = along.normalize_or_zero();
        pose.rotation = Quat::from_columns(x, normal, x.cross(normal)).normalize();
    }
    pose
}

fn label(id: usize) -> &'static str {
    match id {
        15 => "Launch pad",
        19 => "Depot wall",
        20 => "Freight",
        21 => "Eclipse pylon",
        23 => "Aloe",
        27 => "Derrick",
        28 => "Furnace light",
        29 => "Dispatch booth",
        30 => "Waterfall",
        31 => "Cable",
        35 => "Cable bridge",
        36 => "Route board",
        37 => "Wind tower",
        38 => "Liana",
        39 => "Oasis pump",
        40 => "Wall guides",
        44 => "Swordleaf",
        47 => "Brush",
        48 => "Limestone crown",
        49 => "Split sandstone",
        50 => "Wind-cut ledge",
        51 => "Shale",
        52 => "Lantern line",
        53 => "Sluice fence",
        54 => "Gantry",
        55 => "Whitewater",
        57 => "Cable trestle",
        58 => "Camp",
        59 => "Weather mast",
        61 => "Last Seal",
        62 | 128 => "Rampart",
        63 => "Sentinel",
        64 => "Keystone",
        65 | 82 => "Orrery",
        67 => "Provisioner",
        68 => "Wind pump",
        69 => "Ore skip",
        70 => "Votive",
        71 => "Tide mill",
        72 => "Canal Exchange",
        73 => "Wellhead",
        74 => "Windfish",
        75 => "Mooring beacon",
        76 => "Storm tent",
        77 => "Excavator",
        78 => "Steam battery",
        79 => "Cableway",
        80 => "Ore hopper",
        81 => "Threshold",
        83 => "Reliquary",
        84 => "Night glass",
        85 => "Shutters",
        86 => "Pressure duct",
        87 => "Condenser",
        88 => "Pennants",
        90..=93 => "Tree",
        94 => "Torch pear",
        95 => "Singing gills",
        96 => "Rushes",
        97 => "Sunburst",
        98..=100 => "Rock formation",
        101 => "River punt",
        102..=117 => "Frontage",
        118..=121 => "Passage",
        122..=127 => "Skyline",
        129 => "Court lintel",
        130 => "Fountain",
        131 => "Citrus",
        132 => "Freight shutter",
        133 => "Service door",
        134 => "Cooler",
        135 => "Timber",
        136 => "Slate",
        137..=140 => "Pressure lift",
        141..=144 => "Headgate",
        145..=151 => "Sluice",
        152..=156 => "Street sign",
        157..=159 => "Waterline",
        160..=163 => "Overhead line",
        _ => "Field mesh",
    }
}

pub fn export_basin() -> io::Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/levels/basin.exactlevel");
    exl::publish(&path, &basin_bytes()?)
}

fn basin_bytes() -> io::Result<Vec<u8>> {
    let mut level = Level::default();
    let material = level.material(
        "Basin paint",
        exl::Material {
            base: [1.; 4],
            metallic: 0.,
            roughness: 0.88,
            emissive: [0.; 3],
            alpha: exl::AlphaMode::Opaque,
            opacity: 1.,
            double_sided: true,
            casts: true,
            receives: true,
        },
    );
    assert_eq!(
        archive::field().count(),
        DISTANT_WALL,
        "unexpected field library. fix: check the Overslop model order against studio.rs"
    );
    let atlas = shade();
    let (land, survey) = terrain(&atlas);
    let ground = level.shape("Terrain", land);
    level.place("The Basin", ground, material, Pose::IDENTITY, Role::Solid);
    let mut meshes = vec![Vec::new(); DISTANT_WALL];
    for d in scenery() {
        meshes[d.id].push(d.item);
    }
    // Snapshot the court with the seal open, before the battle begins.
    let mut state = crate::State {
        gate: 225,
        ..Default::default()
    };
    state.body.y = 752.;
    crate::court::fill(&state, &mut meshes);
    for (id, model) in archive::field().enumerate() {
        // Omit the transient embers.
        if meshes[id].is_empty() || id == 66 {
            continue;
        }
        let role = match id {
            23
            | 30
            | 31
            | 38
            | 44
            | 47
            | 52
            | 55
            | 64
            | 65
            | 88
            | 94..=97
            | 122..=127
            | 135
            | 136
            | 157..=163 => Role::Scenery,
            _ => Role::Solid,
        };
        let shape = level.shape(
            format!("{} · {id}", label(id)),
            kit_shape(id, false, &model),
        );
        let pool = (id == 30).then(|| level.shape("Reservoir", kit_shape(id, true, &model)));
        for (i, &item) in meshes[id].iter().enumerate() {
            let pose = placement(item);
            let (x, y) = (pose.translation.x, -pose.translation.z);
            let district = DISTRICTS[sector(x, y)];
            let place = if (x.abs() <= 70.) && (684. ..=820.).contains(&y) {
                "Hollow Court"
            } else {
                wards::NEIGHBORHOODS[wards::neighborhood(x, y)].name
            };
            let mesh = if id == 30 && item.style() == 3. {
                pool.unwrap()
            } else {
                shape
            };
            level.place(
                format!("{district} · {place} · {}", i + 1),
                mesh,
                material,
                pose,
                role,
            );
        }
    }
    let mut spawns = Vec::new();
    let mut view = |name: String, at, pitch| {
        spawns.push((
            name,
            Pose {
                translation: up(at),
                rotation: Quat::from_axis_angle(Vec3::X, pitch),
                ..Pose::IDENTITY
            },
        ))
    };
    view("Basin overlook".into(), [-14., -44., 41.], -0.41);
    for [x, y] in STARTS {
        view(
            format!(
                "{} · {}",
                DISTRICTS[sector(x, y)],
                wards::NEIGHBORHOODS[wards::neighborhood(x, y)].name
            ),
            [x, y, floor(x, y) + 1.65],
            0.,
        );
    }
    view(
        "Hollow Court".into(),
        [0., 704., floor(0., 704.) + 1.65],
        0.18,
    );
    // Finish the full EXL1 + BSN1 file before exposing it to live reload.
    let mut bytes = level.encode(None, &[], &spawns)?;
    drop(level);
    bytes.extend(b"BSN1");
    bytes.extend(ground.to_le_bytes());
    bytes.extend((survey.len() as u32).to_le_bytes());
    for p in survey {
        for f in p {
            bytes.extend(f.to_le_bytes());
        }
    }
    let surfaces = include_bytes!("../../assets/surfaces.rgba");
    let glaze = include_bytes!("../../assets/glaze.rgba");
    let lamps = lamps::texture();
    assert_eq!(
        (
            surfaces.len(),
            glaze.len(),
            atlas.len(),
            light::SIDE,
            lamps.len()
        ),
        (
            512 * 512 * 4,
            256 * 256 * 4,
            1536 * 1536 * 4,
            2048,
            1536 * 256 * 4
        ),
        "Basin texture layout changed. fix: update the BSN1 writer and reader together"
    );
    bytes.extend_from_slice(surfaces);
    bytes.extend_from_slice(glaze);
    bytes.extend(atlas);
    // The other two channels encode water reflections.
    for pixel in light::texture().chunks_exact(4) {
        bytes.extend_from_slice(&pixel[..2]);
    }
    bytes.extend(lamps);
    Ok(bytes)
}

#[test]
fn preview_exports_basin_geometry_spawns_and_terrain() {
    // Keep the live snapshot untouched while exercising the real world builder.
    let bytes = basin_bytes().unwrap();
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    assert_eq!(&bytes[..4], b"EXL1");
    assert!(word(4) > 1 && word(12) > 0);
    assert_eq!(word(8), 1);
    assert_eq!(word(20), STARTS.len() + 2);
    assert!(bytes.len() <= 64 * 1024 * 1024);
    // First mesh is the terrain. Its vertex count determines the survey size.
    let vertices = word(32 + word(28));
    let maps = (512 * 512 + 256 * 256 + 1536 * 1536 + 1536 * 256) * 4 + 2048 * 2048 * 2;
    let trailer = bytes.len() - maps - vertices * 12 - 12;
    assert_eq!(&bytes[trailer..trailer + 4], b"BSN1");
    assert_eq!(word(trailer + 4), 0);
    assert_eq!(word(trailer + 8), vertices);
}
