//! Each message replaces all edited Crosswind batches. Missing batches revert
//! to the bake and an empty batch removes its final placement.
use super::*;

pub(super) const TOPIC: &str = "studio.crosswind.placements";
#[cfg(not(target_arch = "wasm32"))]
pub(super) const INPUT: Publication<Placements> = Publication::named(TOPIC);

#[derive(Clone, Default, PartialEq, Data)]
pub(crate) struct Placements {
    #[data(owned)]
    pub groups: Vec<Group>,
}

#[derive(Clone, PartialEq, Data)]
pub(crate) struct Group {
    pub mesh: u32,
    #[data(owned)]
    pub sites: Vec<Site>,
    // Three (x, y, z, packed sRGB) vertices per triangle. The bridge
    // limits growing lists to 256 elements, so group triangles into pages.
    pub triangles: Option<data::Shared<Vec<Vec<[f32; 12]>>>>,
}

#[derive(Clone, Copy, PartialEq, Data)]
pub(crate) struct Site {
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    // Zero keeps the mesh paint. Otherwise one plus packed sRGB.
    pub tint: u32,
}

pub(crate) const MAX_TRIANGLES: usize = 1200;

impl Placements {
    pub(super) fn resolve(&mut self, previous: &Self) -> bool {
        let count = include_str!("../../assets/crosswind.names").lines().count();
        for group in &mut self.groups {
            if (group.mesh as usize) < count {
                if group.triangles.is_some() {
                    return false;
                }
                continue;
            }
            // A drag can reuse a previously uploaded model in this worker.
            if group.triangles.is_none() {
                group.triangles = previous
                    .groups
                    .iter()
                    .find(|g| g.mesh == group.mesh)
                    .and_then(|g| g.triangles.clone());
            }
            if group.triangles.is_none() {
                return false;
            }
        }
        self.valid()
    }

    pub(super) fn valid(&self) -> bool {
        let mut total = 0;
        for pages in self.groups.iter().filter_map(|g| g.triangles.as_ref()) {
            let n = pages.iter().map(Vec::len).sum::<usize>();
            total += n;
            if n == 0
                || total > MAX_TRIANGLES
                || !pages.iter().flatten().all(|triangle| {
                    triangle.chunks_exact(4).all(|v| {
                        v[..3].iter().all(|x| x.abs() <= 1e6) && (0.0..=16777215.).contains(&v[3])
                    })
                })
            {
                return false;
            }
        }
        self.groups.len() <= 256
            && self
                .groups
                .windows(2)
                .all(|pair| pair[0].mesh < pair[1].mesh)
            && self.groups.iter().map(|g| g.sites.len()).sum::<usize>() <= 2048
            && self.groups.iter().all(|g| {
                g.sites.len() <= 256
                    && g.sites.iter().all(|s| {
                        s.tint <= 0x1000000
                            && s.position.iter().all(|x| x.abs() <= 1e6)
                            && s.scale.iter().all(|x| (0.000001..=1e7).contains(x))
                            && (s.rotation.iter().map(|x| x * x).sum::<f32>() - 1.).abs() < 0.0001
                    })
            })
    }
}

#[test]
fn only_complete_valid_replacements_reach_the_view() {
    let mut sim = Sim::new::<Preview>(Args::default(), SEED, Preview::identity()).unwrap();
    let mut good = Placements {
        groups: vec![Group {
            mesh: 0,
            triangles: None,
            sites: vec![Site {
                position: [2., 3., 4.],
                rotation: [0., 0., 0., 1.],
                scale: [2., 1., 3.],
                tint: 1,
            }],
        }],
    };
    sim.send(TOPIC, good.clone()).unwrap();
    let mut bad = good.clone();
    bad.groups[0].sites[0].rotation[3] = f32::NAN;
    sim.send(TOPIC, bad).unwrap();
    let mut repeated = good.clone();
    repeated.groups.push(good.groups[0].clone());
    sim.send(TOPIC, repeated).unwrap();
    sim.step(1);
    assert!(*sim.world().resource::<Placements>() == good);
    good.groups[0].sites.clear();
    sim.send(TOPIC, good.clone()).unwrap();
    sim.step(1);
    assert!(*sim.world().resource::<Placements>() == good);
    sim.send(TOPIC, Placements::default()).unwrap();
    sim.step(1);
    assert!(sim.world().resource::<Placements>().groups.is_empty());
}

#[test]
fn a_drag_reuses_uploaded_faces_but_cannot_reference_missing_geometry() {
    let mut delta = Placements {
        groups: vec![Group {
            mesh: 200,
            sites: vec![],
            triangles: None,
        }],
    };
    assert!(!delta.resolve(&Placements::default()));
    let mut full = delta.clone();
    full.groups[0].triangles = Some(data::Shared::new(vec![vec![[1.; 12]; 32]]));
    assert!(full.resolve(&Placements::default()));
    assert!(delta.resolve(&full));
    assert!(delta == full);
    full.groups[0].triangles = Some(data::Shared::new(vec![vec![[1.; 12]; MAX_TRIANGLES + 1]]));
    assert!(!full.resolve(&delta));
    delta.groups[0].mesh = 0;
    assert!(!delta.resolve(&Placements::default()));
}
