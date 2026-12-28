//! Preview-only dressing for Crosswind. The game mesh library stays immutable.
use super::*;
use crate::studio::Winter;

pub(super) struct Art {
    pub(super) window: GeometryId,
    pub(super) solid: PipelineId,
    pub(super) detail: PipelineId,
    lantern: Batch,
    sky: Batch,
    flakes: Batch,
    post: Batch,
    sill: Batch,
}

pub(super) fn upload(w: Winter, out: &mut FrameData<'_>) {
    let words = [
        w.twilight,
        w.fog,
        w.snow,
        w.cover,
        w.glow,
        w.rows as f32,
        0.,
        0.,
    ];
    out.write(22, 0, words.map(f32::to_le_bytes).as_flattened());
}

pub(super) fn register(r: &mut Registrar<'_>, screen: GeometryId, parts: &[festival::Part]) -> Art {
    let names = include_str!("../../assets/crosswind.names");
    assert_eq!(
        names.lines().count(),
        parts.len(),
        "stale mesh names. fix: run python3 art/crosswind/bake.py"
    );
    let geometry = |name| {
        let slot = names.lines().position(|n| n == name).unwrap_or_else(|| {
            panic!("missing {name}. fix: restore the mesh and rebake Crosswind")
        });
        parts[slot].batch.geometry
    };
    r.frame_buffer(22, 32, Stages::Fragment);
    let uv = [VertexFormat::Float32x2];
    let sky = r.pipeline(Pipeline::new(Role::Color, "fullscreen", &uv).fragment("winterSky"));
    let flakes = r.pipeline(
        Pipeline::new(Role::Color, "snowfall", &uv)
            .fragment("snowCrystal")
            .blend(Blend::Alpha)
            .depth_write(false),
    );
    // One immutable quad per flake. The vertex index identifies its world cell.
    let quad = [-1f32, -1., 1., -1., 1., 1., -1., -1., 1., 1., -1., 1.];
    let field = r.geometry(
        &uv,
        quad.map(f32::to_le_bytes)
            .as_flattened()
            .repeat(32 * 32 * 16),
        None,
    );
    let layout = [VertexFormat::Uint32; 3];
    let solid =
        r.pipeline(Pipeline::new(Role::Color, "winterVertex", &layout).fragment("winterPaint"));
    let detail =
        r.pipeline(Pipeline::new(Role::Color, "winterVertex", &layout).fragment("winterOrnament"));
    // Sweep elliptical rings in the same packed local coordinate system as XW01.
    let mut turn = |rings: &[[f32; 3]], offset: f32, snow: bool| {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for (i, &[z, w, d]) in rings.iter().enumerate() {
            for j in 0..16 {
                let (s, c) = (j as f32 * std::f32::consts::TAU / 16.).sin_cos();
                for v in [w * c, offset + d * s, z] {
                    vertices.extend_from_slice(&((v * 128.).round() as i16).to_le_bytes());
                }
                vertices.extend_from_slice(&[if snow { 28 } else { 4 }, 0]);
                let color: u32 = if snow {
                    0xddeeff
                } else if i % 3 == 0 {
                    0xd59c51
                } else {
                    0x244466
                };
                vertices.extend_from_slice(&color.to_le_bytes());
                if i > 0 {
                    let a = (i as u32 - 1) * 16 + j;
                    let b = (i as u32 - 1) * 16 + (j + 1) % 16;
                    indices.extend([a, b, b + 16, a, b + 16, a + 16]);
                }
            }
        }
        Batch::new(solid, r.geometry(&layout, vertices, Some(indices)))
    };
    let post = turn(
        &[
            [-3.6, 0.22, 0.22],
            [-3.42, 0.22, 0.22],
            [-3.37, 0.15, 0.15],
            [-3.2, 0.15, 0.15],
            [-3.12, 0.08, 0.08],
            [-0.35, 0.06, 0.06],
            [-0.26, 0.1, 0.1],
            [0.32, 0.085, 0.085],
            [0.4, 0.13, 0.13],
            [0.58, 0., 0.],
        ],
        0.,
        false,
    );
    let sill = turn(
        &[
            [0.055, 0.79, 0.24],
            [0.12, 0.82, 0.25],
            [0.17, 0.72, 0.21],
            [0.21, 0., 0.],
        ],
        -0.14,
        true,
    );
    Art {
        window: geometry("Arcaded shutter"),
        lantern: Batch::new(detail, geometry("Lantern • pierced copper")),
        solid,
        detail,
        sky: Batch::new(sky, screen).keys(0..1),
        flakes: Batch::new(flakes, field).keys(0..1),
        post,
        sill,
    }
}

// Stable under culling. Changing the threshold never reshuffles the remaining panes.
fn lit(site: Item, w: Winter) -> bool {
    let mut h = w.seed;
    for v in &site.0[..3] {
        h = (h ^ v.to_bits()).wrapping_mul(0x9e3779b1);
        h ^= h >> 16;
    }
    ((h >> 8) as f32) < w.lit * 16777216.
}

impl Art {
    pub(super) fn windows(
        &self,
        w: Winter,
        items: &mut [Item],
        batches: &mut Vec<Batch>,
        start: usize,
    ) {
        // Both near and distant instances share the original pose and pattern.
        for site in &mut items[start..] {
            // Fractional cover shares the window marker. params.y carries tint.
            site.0[8] = (if lit(*site, w) { 2. } else { 1. }) + w.cover * 0.5;
        }
        if w.cover > 0. {
            append(batches, &self.sill, start, items.len());
        }
    }

    pub(super) fn draw(
        &self,
        w: Winter,
        items: &mut Vec<Item>,
        batches: &mut Vec<Batch>,
        visible: impl Fn(Item, f32) -> bool,
    ) {
        // Two clear promenades outside the bridge stairs, lamps facing inwards.
        let start = items.len();
        for i in 0..w.rows {
            let y = 13.5 + i as f32 * 14. / (w.rows.max(2) - 1) as f32;
            for side in [-1., 1.] {
                for bank in [-1., 1.] {
                    let lamp = Item::place(
                        0,
                        [3.65 * side, y * bank, 3.6],
                        [1.; 3],
                        -side * std::f32::consts::FRAC_PI_2,
                        0.,
                    );
                    if visible(lamp, 3.7) {
                        items.push(lamp);
                    }
                }
            }
        }
        append(batches, &self.post, start, items.len());
        append(batches, &self.lantern, start, items.len());
        batches.push(self.sky.clone());
        if w.snow > 0. {
            batches.push(self.flakes.clone());
        }
    }
}

#[test]
fn winter_window_pattern_is_stable_and_monotone() {
    let mut w = Winter {
        seed: 317,
        ..Winter::default()
    };
    let sites: Vec<_> = (0..80)
        .map(|x| Item::place(0, [x as f32, 6., 1.], [1.; 3], 0., 0.))
        .collect();
    let pattern = |w| sites.iter().map(|&site| lit(site, w)).collect::<Vec<_>>();
    assert!(pattern(w).iter().all(|&v| !v));
    w.lit = 0.5;
    let first = pattern(w);
    assert_eq!(first, pattern(w));
    assert_ne!(first, pattern(Winter { seed: 318, ..w }));
    w.lit = 0.75;
    assert!(first.iter().zip(pattern(w)).all(|(&a, b)| !a || b));
    w.lit = 1.;
    assert!(pattern(w).iter().all(|&v| v));
}
