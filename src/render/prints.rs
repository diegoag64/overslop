//! Contact patches share the same geometry on the desktop and in stereo.
use super::{world, Item};
pub(super) const PROPS: &[usize] = &[
    14, 22, 24, 45, 47, 51, 71, 72, 73, 75, 76, 77, 78, 79, 81, 82, 83, 84, 87, 90, 91, 92, 93, 98,
    59, 130, 131,
];

pub(crate) fn stamp(id: usize, t: &Item, items: &mut Vec<Item>) {
    let [x, y] = [t.0[0], t.0[1]];
    if matches!(id, 59 | 130 | 131) {
        // One print per assembly. The fragment coordinates carry
        // all feet, including the separate stays on a weather mast.
        let (w, d, shape) = match id {
            59 => (2.56, 1.96, 10.),
            131 => (4.56, 2.64, 11.),
            _ => (3.38, 3.38, 4.),
        };
        let mut z = t.0[2];
        let mut slope = [0.; 2];
        if id == 59 && z < world::ground(x, y) {
            z = world::ground(x, y);
            slope = [
                world::ground(x + 0.5, y) - world::ground(x - 0.5, y),
                world::ground(x, y + 0.5) - world::ground(x, y - 0.5),
            ];
        }
        items.push(
            Item::place(
                30,
                [x, y, z + 0.025],
                [w * t.0[4], d * t.0[5], 1.],
                t.0[3],
                shape,
            )
            .slope(slope[0], slope[1]),
        );
        return;
    }
    let k = match id {
        22 | 45 | 90..=93 => 4.,
        71 | 77 | 82 => 9.,
        72 | 75 | 76 | 79 | 81 | 87 | 98 => 5.1,
        73 | 78 | 83 | 84 => 3.45,
        47 | 51 => 2.4,
        24 => 1.6,
        14 => 2.,
        _ => 1.1,
    } * t.0[4];
    if (71..=87).contains(&id) || id == 98 {
        // A plinth can sit above a deck, a roof or a reservoir.
        // Pin the shadow to the actual foot, never the valley below.
        let base = t.0[2];
        let z = world::water(x, y)
            .filter(|h| (*h - base).abs() < 0.16)
            .unwrap_or(base);
        items.push(Item::place(
            30,
            [x, y, z + 0.039],
            [k, k * 0.76, 1.],
            t.0[3],
            4.,
        ));
        return;
    }
    if matches!(id, 45 | 90..=93) {
        let (u, v) = (x + 0.64 * k, y + 0.47 * k);
        let slope_x = (world::ground(u + 1., v) - world::ground(u - 1., v)) * 0.5;
        let slope_y = (world::ground(u, v + 1.) - world::ground(u, v - 1.)) * 0.5;
        items.push(
            Item::place(
                30,
                [u, v, world::ground(u, v) + 0.043],
                [1.54 * k, 1.32 * k, 1.],
                0.,
                9.,
            )
            .slope(slope_x, slope_y),
        );
    }
    let (floor, [sx, sy]) = if matches!(id, 24 | 51) {
        (world::ground(x, y), t.grade())
    } else {
        (world::floor(x, y), [0.; 2])
    };
    items.push(Item::place(30, [x, y, floor + 0.035], [k, k, 1.], 0., 4.).slope(sx, sy));
}

#[cfg(feature = "vr")]
pub(crate) fn patch(t: Item) -> [f32; 11] {
    let [x, y, z, yaw, w, d, _, _, shape, sx, sy, alpha] = t.0;
    [x, y, z, shape, w, d, yaw, 311., sx, sy, alpha]
}

#[cfg(feature = "vr")]
pub fn atmosphere(eye: [f32; 3], mut emit: impl FnMut([f32; 11])) {
    use super::{air, landscape};
    use std::sync::OnceLock;
    static PATCHES: OnceLock<Vec<Item>> = OnceLock::new();
    static SOURCES: OnceLock<Vec<air::Source>> = OnceLock::new();
    let patches = PATCHES.get_or_init(|| {
        let mut patches = Vec::new();
        for d in landscape::scenery() {
            let (id, [x, y, _], _, _) = d.item.placement();
            if PROPS.contains(&id) && x.hypot(y) < 110. {
                stamp(id, &d.item, &mut patches);
            }
        }
        patches
    });
    for &t in patches {
        if (t.0[0] - eye[0]).hypot(t.0[1] - eye[1]) < 65. {
            emit(patch(t));
        }
    }
    let mut plumes = Vec::new();
    air::fill(
        SOURCES.get_or_init(air::survey),
        eye,
        |_, _| true,
        &mut plumes,
    );
    for t in plumes {
        let [x, y, z, phase, width, alpha, _, kind, ..] = t.0;
        emit([x, y, z, phase, width, alpha, kind, 312., 0., 0., 0.]);
    }
}
