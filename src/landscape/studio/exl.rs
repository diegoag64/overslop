//! VFX Studio's EXL1 writer. Requires only exact-game-core.
//! Maintain in Studio (tools/vfx-editor/levels/exl.rs). Use sync-exl.mjs for Overslop.
use exact_game_core::math::{Pose, Vec3};
use std::{fs, io, path::Path};

#[derive(Clone, Copy)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub colour: [u8; 4],
}

pub struct Shape {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

pub struct Material {
    pub base: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub alpha: AlphaMode,
    pub opacity: f32,
    pub double_sided: bool,
    pub casts: bool,
    pub receives: bool,
}

#[allow(dead_code)]
pub enum AlphaMode {
    Opaque,
    Blended,
    CutOut(f32),
}

pub struct Sun {
    pub direction: Vec3,
    pub colour: [f32; 3],
    pub illuminance: f32,
    pub shadows: bool,
}

pub struct Light {
    pub pose: Pose,
    pub colour: [f32; 3],
    pub intensity: f32,
    pub range: f32,
    pub angles: [f32; 2],
}

#[allow(dead_code)]
#[derive(Clone, Copy)]
#[repr(u32)]
pub enum Role {
    Scenery = 1,
    Collider = 2,
    Solid = 3,
}

#[derive(Default)]
pub struct Level {
    shapes: Vec<(String, Shape)>,
    materials: Vec<(String, Material)>,
    instances: Vec<(String, u32, u32, Pose, Role)>,
}

impl Level {
    pub fn shape(&mut self, name: impl Into<String>, shape: Shape) -> u32 {
        let id = self.shapes.len() as u32;
        self.shapes.push((name.into(), shape));
        id
    }

    pub fn material(&mut self, name: impl Into<String>, material: Material) -> u32 {
        let id = self.materials.len() as u32;
        self.materials.push((name.into(), material));
        id
    }

    pub fn place(
        &mut self,
        name: impl Into<String>,
        shape: u32,
        material: u32,
        pose: Pose,
        role: Role,
    ) {
        self.instances
            .push((name.into(), shape, material, pose, role));
    }

    pub fn encode(
        &self,
        sun: Option<Sun>,
        lights: &[Light],
        spawns: &[(String, Pose)],
    ) -> io::Result<Vec<u8>> {
        let mut out = Writer(b"EXL1".to_vec());
        out.count(self.shapes.len(), 16_384)?;
        out.count(self.materials.len(), 16_384)?;
        out.count(self.instances.len(), 100_000)?;
        out.count(lights.len(), 32)?;
        out.count(spawns.len(), 1024)?;
        out.word(sun.is_some() as u32);
        if let Some(sun) = &sun {
            out.vector(sun.direction)?;
            out.floats(sun.colour)?;
            out.floats([sun.illuminance])?;
            out.word(sun.shadows as u32);
        }
        let mut unique = 0;
        for (name, shape) in &self.shapes {
            unique += shape.indices.len() / 3;
            if unique > 2_000_000 {
                return Err(invalid("too many unique triangles"));
            }
            out.name(name)?;
            out.count(shape.vertices.len(), 6_000_000)?;
            out.count(shape.indices.len(), 6_000_000)?;
            if shape.indices.is_empty()
                || shape.indices.len() % 3 != 0
                || shape
                    .indices
                    .iter()
                    .any(|&i| i as usize >= shape.vertices.len())
            {
                return Err(invalid("invalid triangles"));
            }
            for vertex in &shape.vertices {
                out.vector(vertex.position)?;
                out.vector(vertex.normal)?;
                out.0.extend(vertex.colour);
            }
            for &index in &shape.indices {
                out.word(index);
            }
        }
        for (name, material) in &self.materials {
            out.name(name)?;
            out.floats(material.base)?;
            out.floats([material.metallic, material.roughness])?;
            out.floats(material.emissive)?;
            let alpha = match material.alpha {
                AlphaMode::Opaque => -1.,
                AlphaMode::Blended => -2.,
                AlphaMode::CutOut(t) => t,
            };
            out.floats([alpha, material.opacity])?;
            out.word(
                material.double_sided as u32
                    | (material.casts as u32) << 1
                    | (material.receives as u32) << 2,
            );
        }
        let mut triangles = 0;
        for (name, shape, material, pose, role) in &self.instances {
            let (_, mesh) = self
                .shapes
                .get(*shape as usize)
                .ok_or_else(|| invalid("unknown shape"))?;
            if *material as usize >= self.materials.len() {
                return Err(invalid("unknown material"));
            }
            triangles += mesh.indices.len() / 3;
            if triangles > 16_000_000 {
                return Err(invalid("too many triangles"));
            }
            out.name(name)?;
            out.word(*shape);
            out.word(*material);
            out.word(*role as u32);
            out.pose(*pose)?;
        }
        for light in lights {
            out.pose(light.pose)?;
            out.floats(light.colour)?;
            out.floats([light.intensity, light.range])?;
            out.floats(light.angles)?;
        }
        for (name, pose) in spawns {
            out.name(name)?;
            out.pose(*pose)?;
        }
        if triangles == 0 || out.0.len() > MAX_BYTES {
            return Err(invalid("empty or oversized level"));
        }
        Ok(out.0)
    }
}

const MAX_BYTES: usize = 64 * 1024 * 1024;

/// Publish the complete level, including any game-specific trailer, in one rename.
pub fn publish(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if bytes.len() > MAX_BYTES {
        return Err(invalid("oversized level"));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("exactlevel.{}.tmp", std::process::id()));
    let result = fs::write(&tmp, bytes).and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

struct Writer(Vec<u8>);
fn invalid(reason: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("{reason}. fix: check the level data and preview limits before exporting"),
    )
}
impl Writer {
    fn word(&mut self, n: u32) {
        self.0.extend(n.to_le_bytes());
    }
    fn count(&mut self, n: usize, limit: usize) -> io::Result<()> {
        if n > limit {
            return Err(invalid("count exceeds level limit"));
        }
        self.word(n as u32);
        Ok(())
    }
    fn name(&mut self, name: &str) -> io::Result<()> {
        if name.trim().is_empty() {
            return Err(invalid("missing name"));
        }
        self.count(name.len(), 1024)?;
        self.0.extend(name.as_bytes());
        Ok(())
    }
    fn floats<const N: usize>(&mut self, values: [f32; N]) -> io::Result<()> {
        for f in values {
            if !f.is_finite() {
                return Err(invalid("non-finite value"));
            }
            self.word(f.to_bits());
        }
        Ok(())
    }
    fn vector(&mut self, v: Vec3) -> io::Result<()> {
        self.floats([v.x, v.y, v.z])
    }
    fn pose(&mut self, pose: Pose) -> io::Result<()> {
        let q = pose.rotation;
        if (q.dot(q) - 1.).abs() >= 0.01
            || pose.scale.x <= 0.
            || pose.scale.y <= 0.
            || pose.scale.z <= 0.
        {
            return Err(invalid("expected a unit rotation and positive scale"));
        }
        self.vector(pose.translation)?;
        self.floats([q.x, q.y, q.z, q.w])?;
        self.vector(pose.scale)
    }
}
