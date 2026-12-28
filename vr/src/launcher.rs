//! Left controller winch. Build once in millimetres, +Y along the cast.
use rogue_shooter_exact::vr::Mesh;
use std::f32::consts::TAU;

pub const PORT: [f32; 2] = [55., 27.];
const INK: u32 = 0x192039;
const STEEL: u32 = 0x435272;
const BLUE: u32 = 0x247093;
const BRASS: u32 = 0xffac26;
const IVORY: u32 = 0xffedbd;
const LIGHT: u32 = 0x45faff;
const REEL: u8 = 1;
const LAMP: u8 = 2;

struct Builder(Mesh);

impl Builder {
    fn vertex(&mut self, p: [f32; 3], face: [f32; 3], edge: [f32; 3], color: u32, part: u8) -> u32 {
        let v = &mut self.0.vertices;
        let index = (v.len() / 24) as u32;
        let packed = |normal: [f32; 3]| normal.map(|x| (x * 127.).round() as i8 as u8);
        v.extend(p.into_iter().flat_map(f32::to_le_bytes));
        v.extend(packed(face));
        v.push(0);
        v.extend(&color.to_be_bytes()[1..]);
        v.push(part);
        v.extend(packed(edge));
        v.push(0);
        index
    }

    // Extrude a faceted section along the axle (X) or the barrel (Y).
    // Radii follow the other two axes in cyclic order. Separate cap normals
    // keep the paint faceted while the outline expands across seams.
    fn prism(
        &mut self,
        axis: usize,
        center: [f32; 3],
        radii: [f32; 3],
        sides: u32,
        color: u32,
        part: u8,
    ) {
        let radial = |i: f32| {
            let (s, c) = (TAU * i / sides as f32).sin_cos();
            let mut n = [0.; 3];
            n[(axis + 1) % 3] = c;
            n[(axis + 2) % 3] = s;
            n
        };
        let point = |n: [f32; 3]| std::array::from_fn(|i| center[i] + radii[i] * n[i]);
        for i in 0..sides {
            let mid = radial(i as f32);
            let mut face: [f32; 3] = std::array::from_fn(|j| mid[j] / radii[j]);
            let len = face[0].hypot(face[1]).hypot(face[2]);
            face = face.map(|v| v / len);
            let mut row = [0; 4];
            for (k, angle) in [-0.5, 0.5].into_iter().enumerate() {
                for (j, sign) in [-1., 1.].into_iter().enumerate() {
                    let mut n = radial(i as f32 + angle);
                    n[axis] = sign;
                    row[2 * k + j] = self.vertex(point(n), face, n.map(|v| v * 0.707), color, part);
                }
            }
            let [a, b, c, d] = row;
            self.0.indices.extend([a, c, d, a, d, b]);
        }
        for sign in [-1., 1.] {
            let mut normal = [0.; 3];
            normal[axis] = sign;
            let start = (self.0.vertices.len() / 24) as u32;
            for i in 0..sides {
                let mut n = radial(sign * (i as f32 + 0.5));
                n[axis] = sign;
                self.vertex(point(n), normal, n.map(|v| v * 0.707), color, part);
            }
            for i in 2..sides {
                self.0.indices.extend([start, start + i - 1, start + i]);
            }
        }
    }
}

// Add a rail and enamel hood to the four guns without an authored optic.
// Their vertices use centimetres. Part 3 follows the receiver joint and
// disappears together with the lens when Original sights are selected.
pub fn with_optic((id, mesh): (usize, Mesh)) -> Mesh {
    if !matches!(id, 0 | 2 | 4 | 5) {
        return mesh;
    }
    let m = crate::aim::mount(id, true);
    let mut b = Builder(mesh);
    let y = (m.rail - 0.01) * 100.;
    let h = (m.sight - crate::aim::BASE) * 100.;
    let r = m.radius * 100.;
    let mut plate = |x, z, w: f32, d: f32, t: f32, color| {
        // A four-sided prism has corners at 45 degrees.
        let half = std::f32::consts::FRAC_1_SQRT_2;
        b.prism(1, [x, y, z], [w * half, d * 0.5, t * half], 4, color, 3);
    };
    plate(0., h - r - 1.23, 2. * r + 1.1, 3.65, 2.5, INK);
    plate(0., h - r - 0.52, 2. * r + 1.28, 3.79, 0.42, m.accent);
    for sign in [-1., 1.] {
        plate(sign * (r + 0.25), h, 0.50, 1.72, 2. * r + 0.5, INK);
        plate(sign * (r + 0.28), h + 0.5, 0.25, 1.85, r, m.accent);
        plate(sign * (r + 0.28), h - 0.58, 0.26, 1.86, 0.29, LIGHT);
    }
    plate(0., h + r + 0.23, 2. * r + 0.96, 1.72, 0.46, INK);
    plate(0., h + r + 0.27, r * 1.62, 1.83, 0.21, STEEL);
    b.0
}

// The spare, spent cell and receiver guide use one outlined mesh.
// The shader places each independently in controller space.
pub fn magazine() -> Mesh {
    let mut b = Builder(Mesh {
        vertices: vec![],
        indices: vec![],
        instances: vec![[0., 0., 0., 0., 1., 1., 1., -11., 0., 0., 0.]],
    });
    for part in [0, 3] {
        for (z, half, w, d, tint) in [
            (20., 62., 30., 39., INK),
            (21., 43., 31., 40., STEEL),
            (-37., 9., 33., 42., INK),
            (-34., 4., 34., 43., BRASS),
            (71., 8., 32., 41., BLUE),
            (77., 3., 32., 41., LIGHT),
            (89., 7., 21., 28., BRASS),
            (96., 2., 17., 23., IVORY),
        ] {
            b.prism(2, [0., 0., z], [w, d, half], 8, tint, part);
        }
        for side in [-1., 1.] {
            for i in 0..4 {
                b.prism(
                    1,
                    [0., side * 37., i as f32 * 15. - 4.],
                    [19., 1.5, 5.],
                    4,
                    if part == 0 { LIGHT } else { INK },
                    part,
                );
            }
        }
    }
    for side in [-1., 1.] {
        b.prism(2, [side * 35., 0., 0.], [6., 52., 7.], 4, INK, 1);
        b.prism(2, [side * 35., 0., -6.], [6., 49., 3.], 4, LIGHT, 2);
        b.prism(2, [0., side * 39., 0.], [52., 6., 5.], 4, LIGHT, 2);
    }
    b.0
}

pub fn mesh() -> Mesh {
    let mut b = Builder(Mesh {
        vertices: vec![],
        indices: vec![],
        instances: vec![[0., 0., 0., 0., 1., 1., 1., -10., 0., 0., 0.]],
    });
    let [tip, z] = PORT;
    // Enamel receiver, brass muzzle collar and recessed guide.
    for (y, len, r, color) in [
        (-5., 33., 22., INK),
        (2., 21., 24., BLUE),
        (19., 3., 25., IVORY),
        (29., 6., 20., STEEL),
        (36., 3., 21., LIGHT),
        (44., 6., 23., BRASS),
        (51., 2., 19., INK),
        (tip - 1., 1., 12., LIGHT),
        (tip - 0.5, 0.6, 8., INK),
    ] {
        b.prism(
            1,
            [0., y, z],
            [r, len, r],
            8,
            color,
            if color == LIGHT { LAMP } else { 0 },
        );
    }
    // Striped guide rails and a recessed light along the top of the receiver.
    b.prism(1, [0., 1., 49.], [9., 20., 3.], 8, INK, 0);
    b.prism(1, [0., 2., 52.], [3., 14., 1.5], 6, LIGHT, LAMP);
    for side in [-1., 1.] {
        b.prism(1, [side * 24., 19., 33.], [6., 26., 9.], 8, INK, 0);
        b.prism(1, [side * 24., 21., 36.], [5., 21., 8.], 8, BRASS, 0);
        b.prism(1, [side * 24., 30., 36.], [5.5, 3., 9.], 8, IVORY, 0);
    }
    // Exposed drum. Rotation is local to the axle, independent
    // of the weapon's recoil and reload bones.
    b.prism(0, [0., -32., -10.], [37., 33., 33.], 20, INK, REEL);
    for i in -4..=4 {
        let color = if i == 0 {
            LIGHT
        } else if i % 2 == 0 {
            BLUE
        } else {
            STEEL
        };
        b.prism(
            0,
            [i as f32 * 6., -32., -10.],
            [2.6, 34.5, 34.5],
            20,
            color,
            REEL,
        );
    }
    for side in [-1., 1.] {
        b.prism(1, [side * 26., -8., 7.], [9., 32., 24.], 8, INK, 0);
        b.prism(1, [side * 26., 3., 8.], [10., 17., 21.], 8, BRASS, 0);
        for (x, half, r, color) in [
            (32., 4., 42., INK),
            (35., 3., 39., BRASS),
            (38., 2., 33., INK),
            (40., 1., 29., BLUE),
            (41., 1., 19., LIGHT),
            (43., 2., 15., INK),
            (45., 2., 10., IVORY),
        ] {
            b.prism(
                0,
                [side * x, -32., -10.],
                [half, r, r],
                if color == IVORY { 6 } else { 16 },
                color,
                REEL,
            );
        }
        for i in 0..5 {
            let (s, c) = (TAU * i as f32 / 5.).sin_cos();
            b.prism(
                0,
                [side * 42., -32. + c * 24., -10. + s * 24.],
                [1.5, 3.2, 3.2],
                6,
                IVORY,
                REEL,
            );
        }
    }
    // Raised rear sight and illuminated winding gauge facing the player.
    b.prism(1, [0., -25., z], [24., 17., 21.], 8, BRASS, 0);
    b.prism(1, [0., -44., z], [20., 3., 17.], 8, INK, 0);
    for i in -1..=1 {
        b.prism(1, [i as f32 * 8., -48., z], [3.6, 2., 8.], 4, LIGHT, LAMP);
    }
    b.0
}
