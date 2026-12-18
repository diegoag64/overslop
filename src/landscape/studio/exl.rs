//! Studio's EXL1 subset for the Basin. One vertex-coloured material, no
//! light records (the BSN1 trailer carries the baked lighting).
use exact_game_core::math::{Pose, Vec3};

#[derive(Clone, Copy)]
pub(super) struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub colour: [u8; 4],
}

pub(super) struct Shape {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Copy)]
pub(super) enum Role {
    Scenery = 1,
    Solid = 3,
}

#[derive(Default)]
pub(super) struct Level {
    shapes: Vec<(String, Shape)>,
    instances: Vec<(String, u32, Pose, Role)>,
    pub spawns: Vec<(String, Pose)>,
}

impl Level {
    pub fn shape(&mut self, name: impl Into<String>, shape: Shape) -> u32 {
        let index = self.shapes.len() as u32;
        self.shapes.push((name.into(), shape));
        index
    }

    pub fn place(&mut self, name: impl Into<String>, mesh: u32, pose: Pose, role: Role) {
        self.instances.push((name.into(), mesh, pose, role));
    }

    pub fn encode(self) -> Vec<u8> {
        let mut out = Writer(b"EXL1".to_vec());
        out.words([
            self.shapes.len() as u32,
            1,
            self.instances.len() as u32,
            0,
            self.spawns.len() as u32,
            0,
        ]);
        for (name, mesh) in self.shapes {
            out.name(&name);
            out.words([mesh.vertices.len() as u32, mesh.indices.len() as u32]);
            for v in mesh.vertices {
                out.vector(v.position);
                out.vector(v.normal);
                out.0.extend(v.colour);
            }
            out.words(mesh.indices);
        }
        out.name("Basin paint");
        // White base, non-metallic, rough, no emission, opaque. Both
        // faces are visible and the surface casts and receives shadows.
        out.floats([1., 1., 1., 1., 0., 0.88, 0., 0., 0., -1., 1.]);
        out.words([7]);
        for (name, mesh, pose, role) in self.instances {
            out.name(&name);
            out.words([mesh, 0, role as u32]);
            out.pose(pose);
        }
        for (name, pose) in self.spawns {
            out.name(&name);
            out.pose(pose);
        }
        out.0
    }
}

struct Writer(Vec<u8>);

impl Writer {
    fn words(&mut self, words: impl IntoIterator<Item = u32>) {
        self.0.extend(words.into_iter().flat_map(u32::to_le_bytes));
    }
    fn name(&mut self, name: &str) {
        self.words([name.len() as u32]);
        self.0.extend_from_slice(name.as_bytes());
    }
    fn floats<const N: usize>(&mut self, values: [f32; N]) {
        assert!(
            values.iter().all(|v| v.is_finite()),
            "non-finite value. fix: check the Basin geometry and transforms"
        );
        self.words(values.map(f32::to_bits));
    }
    fn vector(&mut self, v: Vec3) {
        self.floats([v.x, v.y, v.z]);
    }
    fn pose(&mut self, pose: Pose) {
        self.vector(pose.translation);
        let q = pose.rotation;
        self.floats([q.x, q.y, q.z, q.w]);
        self.vector(pose.scale);
    }
}
