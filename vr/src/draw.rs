//! Adapted from exact3-vr crates/blocks/src/draw.rs (see LICENSE-exact3-vr).
use super::layout;
use exact_gpu_device::*;
use Command::*;

// Unit geometry for the health strip, sky and billboard batches.
fn box_mesh(tag: f32) -> rogue_shooter_exact::vr::Mesh {
    let mut vertices = Vec::new();
    for y in [0f32, 24.] {
        for (x, z) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            vertices.extend(
                [x * 0.004, y, z * 0.004]
                    .into_iter()
                    .flat_map(f32::to_le_bytes),
            );
            vertices.extend([0, 0, 127, 0, 255, 220, 72, 0, 0, 0, 0, 0]);
        }
    }
    let mut indices = vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];
    for i in 0..4 {
        let j = (i + 1) % 4;
        indices.extend([i, j, j + 4, i, j + 4, i + 4]);
    }
    rogue_shooter_exact::vr::Mesh {
        vertices,
        indices,
        instances: vec![[0., 0., 0., 0., 1., 1., 1., tag, 0., 0., 0.]],
    }
}

fn backdrop(tag: f32) -> rogue_shooter_exact::vr::Mesh {
    let mut cube = box_mesh(tag);
    for (i, v) in cube.vertices.chunks_exact_mut(24).enumerate() {
        let (x, z) = [(-1f32, -1f32), (1., -1.), (1., 1.), (-1., 1.)][i % 4];
        let y = if i < 4 { -1. } else { 1. };
        for (chunk, n) in v.chunks_exact_mut(4).zip([x, y, z]) {
            chunk.copy_from_slice(&n.to_le_bytes());
        }
    }
    if tag == -6. {
        cube.indices.truncate(6);
    }
    cube
}

// Mesh order in Scene::new. All bot archetypes precede the special draws.
const EFFECTS: usize = 15;
const SKY: usize = EFFECTS + 1;
const PANEL: usize = SKY + 1;
const TERRAIN: usize = PANEL + 1;
fn outlined(id: i32) -> bool {
    matches!(id, -11 | -10 | -8 | -7 | -2 | 0..=22 | 24..=29 | 32..=36 | 39..=41 | 48..=54 |
                    56..=58 | 60..=87 | 98..=156 | 159..=162 | 201..=224)
}
const MAX_INSTANCES: usize = 65536;
#[derive(Default)]
pub struct Scene {
    harbor: Vec<(usize, Vec<[f32; 11]>)>,
    quay: Vec<(usize, Span)>,
    data: [Vec<u8>; 3],
    geometry_bytes: [u64; 2],
    pub fx: Vec<u8>,
    wake: [f32; 2],
    pub shadows: Vec<[f32; 11]>,
    maps: Vec<rogue_shooter_exact::vr::Map>,
    draws: Vec<(Span, Span)>,
    outlines: Vec<(usize, u32)>,
    visible: Vec<u8>,
    visible_ink: Vec<(usize, Span)>,
    opaque: Vec<(usize, Span)>,
    cutouts: Vec<(usize, Span)>,
}
impl Scene {
    pub fn new() -> Self {
        let mut scene = Self {
            maps: rogue_shooter_exact::vr::maps().into(),
            ..Self::default()
        };
        let [vertices, indices, instances] = &mut scene.data;
        let mut quad = backdrop(-6.);
        quad.instances.clear();
        for mut mesh in rogue_shooter_exact::vr::enemies()
            .chain([quad, backdrop(-5.), backdrop(-6.)])
            .chain(rogue_shooter_exact::vr::basin())
            .chain(rogue_shooter_exact::vr::harbor())
            .chain(rogue_shooter_exact::vr::couriers())
            .chain(rogue_shooter_exact::vr::dynamic_meshes())
            .chain(
                rogue_shooter_exact::vr::weapons()
                    .enumerate()
                    .map(super::launcher::with_optic),
            )
            .chain([box_mesh(-4.)])
            .chain(rogue_shooter_exact::vr::gloves())
            .chain([super::launcher::mesh(), super::launcher::magazine()])
        {
            let base = (vertices.len() / 24) as u32;
            let start = (indices.len() / 4) as u32;
            let first = (instances.len() / 44) as u32;
            vertices.extend(mesh.vertices);
            indices.extend(
                mesh.indices
                    .into_iter()
                    .flat_map(|i| (i + base).to_le_bytes()),
            );
            // Closed surfaces use an inverted hull. Thin sheets carry edge
            // distances instead, and water and effects keep their own edges.
            if mesh.instances.first().is_some_and(|v| v[7] == 300.) {
                scene
                    .harbor
                    .push((scene.draws.len(), std::mem::take(&mut mesh.instances)));
            }
            let ink = mesh
                .instances
                .first()
                .is_some_and(|v| outlined(v[7] as i32));
            if ink {
                scene.outlines.push((scene.draws.len(), first));
                for mut item in mesh.instances.iter().copied() {
                    item[7] += 512.;
                    instances.extend(item.into_iter().flat_map(f32::to_le_bytes));
                }
            }
            let first = (instances.len() / 44) as u32;
            instances.extend(
                mesh.instances
                    .into_iter()
                    .flatten()
                    .flat_map(f32::to_le_bytes),
            );
            scene.draws.push((
                Span {
                    start,
                    end: (indices.len() / 4) as u32,
                },
                Span {
                    start: first,
                    end: (instances.len() / 44) as u32,
                },
            ));
        }
        scene.geometry_bytes = [vertices.len() as u64, indices.len() as u64];
        println!(
            "PCVR: {} meshes, {} fixed instances",
            scene.draws.len(),
            instances.len() / 44
        );
        scene
    }
    pub fn uploaded(&mut self) {
        self.maps.clear();
        self.data = Default::default();
    }
    // Cull once against the union of both frusta. Keep crossing blades and
    // crowns in both views, including those straddling the near plane.
    pub fn populate(
        &mut self,
        arena: Option<&rogue_shooter_exact::crosswind::Match>,
        tick: u32,
        body: &rogue_shooter_exact::motion::Motion,
        origin: [f32; 4],
        eyes: &[host::EyeCamera; 2],
        quality: u8,
        time: f32,
    ) {
        self.wake = [body.speed(), body.wet as u8 as f32];
        self.visible.clear();
        self.shadows.clear();
        self.opaque.clear();
        self.quay.clear();
        self.cutouts.clear();
        let [x, y, z, yaw] = origin;
        let (s, c) = yaw.sin_cos();
        let matrices = eyes.each_ref().map(|eye| eye.matrix());
        let first = self.draws.len() - HELD - rogue_shooter_exact::vr::DYNAMIC.len();
        let mut add = |mesh: usize, v: [f32; 11], radius: f32| {
            let dx = v[0] - x;
            let dy = v[1] - y;
            let p = [c * dx - s * dy, v[2] - z, -s * dx - c * dy];
            if !matrices.iter().any(|m| {
                let row = |i: usize| m[i] * p[0] + m[i + 4] * p[1] + m[i + 8] * p[2] + m[i + 12];
                let extent = row(3) + radius * 3.;
                row(0).abs().max(row(1).abs()) <= extent
            }) {
                return;
            }
            let start = (self.visible.len() / 44) as u32;
            assert!(
                (start as usize) < MAX_INSTANCES,
                "instance buffer overflow; fix: raise MAX_INSTANCES for the expanded window"
            );
            // Keep discard out of the opaque fragment path. Water sheets,
            // fronds and the weir need coverage tests in the cutout pass.
            let batches = if v[7] == 300. {
                &mut self.quay
            } else if matches!(v[7] as i32, 30 | 90..=93 | 145) {
                &mut self.cutouts
            } else {
                &mut self.opaque
            };
            if batches.last().map(|p| p.0) != Some(mesh) {
                batches.push((mesh, Span { start, end: start }));
            }
            batches.last_mut().unwrap().1.end += 1;
            self.visible
                .extend(v.into_iter().flat_map(f32::to_le_bytes));
        };
        if let Some(m) = arena {
            for (mesh, sites) in &self.harbor {
                for &site in sites {
                    add(*mesh, site, site[8]);
                }
            }
            for (i, p) in m.roster().iter().enumerate().skip(1) {
                if p.active() || p.hurt < 36 {
                    let pos = p.pawn.pos;
                    add(
                        first - rogue_shooter_exact::crosswind::MAX + i,
                        [
                            pos.x,
                            pos.y,
                            pos.z,
                            p.pawn.yaw,
                            1.,
                            1.,
                            1.,
                            201. + i as f32,
                            0.,
                            0.,
                            0.,
                        ],
                        2.6,
                    );
                }
            }
        } else {
            rogue_shooter_exact::vr::scenery_instances(body, tick, |i, v, r| {
                add(TERRAIN + 1 + i, v, r)
            });
            rogue_shooter_exact::vr::dynamic_instances(
                body,
                quality,
                time,
                |group, v, radius| add(first + group, v, radius),
                |t| self.shadows.push(t),
            );
        }
        self.visible_ink.clear();
        for (mesh, span) in self.opaque.iter().chain(&self.cutouts) {
            let mut start = None;
            for i in span.start..span.end {
                let offset = i as usize * 44;
                let mut data: [u8; 44] = self.visible[offset..offset + 44].try_into().unwrap();
                let tag = f32::from_le_bytes(data[28..32].try_into().unwrap());
                if !outlined(tag as i32) {
                    break;
                }
                start.get_or_insert((self.visible.len() / 44) as u32);
                data[28..32].copy_from_slice(&(tag + 512.).to_le_bytes());
                self.visible.extend(data);
            }
            if let Some(start) = start {
                self.visible_ink.push((
                    *mesh,
                    Span {
                        start,
                        end: (self.visible.len() / 44) as u32,
                    },
                ));
            }
        }
        assert!(
            self.visible.len() <= MAX_INSTANCES * 44,
            "instance overflow; fix: resize the shared scene buffer"
        );
    }
}
fn h<T>(index: u32) -> Handle<T> {
    Handle::new(index, 1)
}

// Each pass owns two consecutive pipelines, single-sample then 4x MSAA.
// Entry names are two bytes apiece, stored in the first frame's upload.
#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Gear,
    GearInk,
    Effects,
    Scenery,
    Ink,
    Ground,
    Cutouts,
    Quay,
    MirroredGearInk,
}
const PASSES: [(Pass, &[u8; 4]); 9] = [
    (Pass::Gear, b"vsfs"),
    (Pass::GearInk, b"vsfs"),
    (Pass::Effects, b"evef"),
    (Pass::Scenery, b"svsf"),
    (Pass::Ink, b"svsi"),
    (Pass::Ground, b"svsg"),
    (Pass::Cutouts, b"svsc"),
    (Pass::Quay, b"qvqf"),
    (Pass::MirroredGearInk, b"vsfs"),
];

fn setup(
    commands: &mut Vec<Command>,
    key: ShaderKey,
    uniform_size: u64,
    format: Format,
    bytes: &mut Vec<u8>,
    maps: &[rogue_shooter_exact::vr::Map],
) {
    let mut layout = vec![BindingLayout {
        binding: 0,
        visibility: Stages::VertexFragment,
        kind: BindingKind::Uniform,
    }];
    let mut bindings = vec![Binding {
        binding: 0,
        resource: BindingResource::Buffer(h(1), 0, uniform_size),
    }];
    commands.push(CreateBuffer(
        h(1),
        BufferDesc {
            size: uniform_size,
            usage: BufferUsage::COPY_DST | BufferUsage::UNIFORM,
        },
    ));
    commands.push(CreateBuffer(
        h(4),
        BufferDesc {
            size: (MAX_INSTANCES * 44) as u64,
            usage: BufferUsage::COPY_DST | BufferUsage::VERTEX,
        },
    ));
    commands.push(CreateBuffer(
        h(5),
        BufferDesc {
            size: (super::effects::CAPACITY * 44) as u64,
            usage: BufferUsage::COPY_DST | BufferUsage::VERTEX,
        },
    ));
    let font = (
        [768, 336],
        vec![include_bytes!("../../assets/letters.bin")[96..]
            .iter()
            .flat_map(|&v| [v, 0, 0, v])
            .collect()],
    );
    let panel = ([1024, 768], vec![vec![0; 1024 * 768 * 4]]);
    let store = (
        [1152, 384],
        vec![include_bytes!("../../assets/store.rgba").to_vec()],
    );
    let arsenal = (
        [1536, 384],
        vec![include_bytes!("../../assets/arsenal.rgba").to_vec()],
    );
    let fossil = (
        [256, 128],
        vec![include_bytes!("../../assets/reef.rgba").to_vec()],
    );
    let logo = include_bytes!("../assets/wordmark.png");
    let mut reader = png::Decoder::new(std::io::Cursor::new(logo))
        .read_info()
        .expect("fix: regenerate the wordmark with bun --install=force vr/wordmark.mjs");
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader
        .next_frame(&mut pixels)
        .expect("fix: check vr/assets/wordmark.png");
    let wordmark = ([info.width, info.height], vec![pixels]);
    for (i, ([w, hgt], mips)) in maps
        .iter()
        .chain([&font, &panel, &store, &arsenal, &fossil, &wordmark])
        .chain(rogue_shooter_exact::vr::harbor_maps().iter())
        .enumerate()
    {
        let id = i as u32 + 8;
        let (mut width, mut height) = (*w, *hgt);
        let desc = TextureDesc {
            size: Size { width, height },
            format: Format::Rgba8Unorm,
            usage: TextureUsage::TEXTURE_BINDING | TextureUsage::COPY_DST,
            samples: SampleCount::One,
            layers: 0,
        };
        let levels = mips.len() as u32;
        commands.push(if levels > 1 {
            CreateMipTexture(h(id), desc, levels)
        } else {
            CreateTexture(h(id), desc)
        });
        for (mip, data) in mips.iter().enumerate() {
            let range = ByteRange {
                offset: bytes.len() as u32,
                length: data.len() as u32,
            };
            let region = Rect {
                x: 0,
                y: 0,
                width,
                height,
            };
            commands.push(if levels > 1 {
                WriteTextureMip(h(id), region, range, width * 4, 0, mip as u32)
            } else {
                WriteTexture(h(id), region, range, width * 4, 0)
            });
            bytes.extend_from_slice(data);
            width /= 2;
            height /= 2;
        }
        commands.push(CreateTextureView(h(id), h(id)));
        let binding = i as u32 + 1;
        layout.push(BindingLayout {
            binding,
            visibility: Stages::Fragment,
            kind: BindingKind::Texture,
        });
        bindings.push(Binding {
            binding,
            resource: BindingResource::Texture(h(id)),
        });
    }
    commands.push(CreateSampler(
        h(0),
        SamplerDesc {
            address: AddressMode::Repeat,
            mag: Filter::Linear,
            min: Filter::Linear,
            mipmap: Filter::Linear,
            compare: None,
        },
    ));
    layout.push(BindingLayout {
        binding: 17,
        visibility: Stages::Fragment,
        kind: BindingKind::Sampler,
    });
    bindings.push(Binding {
        binding: 17,
        resource: BindingResource::Sampler(h(0)),
    });
    commands.extend([
        CreateBindGroupLayout(h(0), layout),
        CreateBindGroup(h(0), h(0), bindings),
        CreatePipelineLayout(h(0), vec![h(0)]),
        CreateBakedShaderModule(h(0), key, Capabilities::default()),
    ]);
    for (pass, names) in PASSES {
        let entry = bytes.len() as u32;
        bytes.extend_from_slice(names);
        let transparent = pass == Pass::Effects;
        for (aa, samples) in [SampleCount::One, SampleCount::Four]
            .into_iter()
            .enumerate()
        {
            let id = pass as u32 * 2 + aa as u32;
            commands.push(CreateRenderPipeline(
                h(id),
                PipelineDesc {
                    layout: h(0),
                    shader: h(0),
                    vertex_entry: ByteRange {
                        offset: entry,
                        length: 2,
                    },
                    fragment_entry: Some(ByteRange {
                        offset: entry + 2,
                        length: 2,
                    }),
                    vertices: layout::vertices(),
                    targets: vec![ColorTarget {
                        format,
                        blend: transparent.then(|| BlendState {
                            color: BlendComponent {
                                src: BlendFactor::SrcAlpha,
                                dst: BlendFactor::OneMinusSrcAlpha,
                                operation: BlendOp::Add,
                            },
                            alpha: BlendComponent {
                                src: BlendFactor::One,
                                dst: BlendFactor::OneMinusSrcAlpha,
                                operation: BlendOp::Add,
                            },
                        }),
                        write_mask: 15,
                    }],
                    depth: Some(DepthState {
                        format: Format::Depth32Float,
                        write: !transparent,
                        compare: Compare::Greater,
                        stencil: Default::default(),
                        bias_constant: 0,
                        bias_slope: Scalar::new(0.),
                    }),
                    topology: Topology::TriangleList,
                    strip_index: None,
                    samples,
                    cull: if matches!(pass, Pass::GearInk | Pass::Ink) {
                        Cull::Front
                    } else if pass == Pass::MirroredGearInk {
                        Cull::Back
                    } else {
                        Cull::None
                    },
                    front: FrontFace::Ccw,
                },
            ));
        }
    }
}

pub fn frame(
    scene: &Scene,
    key: ShaderKey,
    camera: host::EyeCamera,
    view: &super::player::View,
    combat: (&super::combat::Combat, &[u8]),
    menu: &super::settings::Menu,
    mut head: [[f32; 4]; 4],
    vignette: f32,
    time: f32,
    first: bool,
    readback: bool,
    eye: u32,
) -> Frame {
    let [aa, _, shadows, reflections, ink, clouds] = menu.quality.0;
    let pipeline = |pass: Pass| SetPipeline(h(pass as u32 * 2 + aa as u32));
    let msaa = aa > 0;
    let length = 224 + super::combat::BYTES as u32 + 64 + 35 * 48 + 7 * 16;
    debug_assert!(length <= 65536);
    let color = eye * 3;
    let depth = color + 1;
    let [width, height] = camera.size();
    let mut commands = Vec::new();
    let mut bytes = Vec::new();
    let attachment = TextureUsage::RENDER_ATTACHMENT;
    let mut usage = attachment | TextureUsage::TEXTURE_BINDING;
    if readback {
        usage = usage | TextureUsage::COPY_SRC;
    }
    let format = Format::Rgba8UnormSrgb;
    if first && eye == 0 {
        setup(
            &mut commands,
            key,
            length as u64,
            format,
            &mut bytes,
            &scene.maps,
        );
        for (id, data) in [0, 2, 3].into_iter().zip(&scene.data) {
            let usage = if id == 2 {
                BufferUsage::INDEX
            } else {
                BufferUsage::VERTEX
            };
            commands.push(CreateBuffer(
                h(id),
                BufferDesc {
                    size: data.len() as u64,
                    usage: usage | BufferUsage::COPY_DST,
                },
            ));
            commands.push(WriteBuffer {
                buffer: h(id),
                offset: 0,
                bytes: ByteRange {
                    offset: bytes.len() as u32,
                    length: data.len() as u32,
                },
            });
            bytes.extend_from_slice(data);
        }
    }
    if eye == 0 {
        if !scene.fx.is_empty() {
            commands.push(WriteBuffer {
                buffer: h(5),
                offset: 0,
                bytes: ByteRange {
                    offset: bytes.len() as u32,
                    length: scene.fx.len() as u32,
                },
            });
            bytes.extend_from_slice(&scene.fx);
        }
        if !scene.visible.is_empty() {
            commands.push(WriteBuffer {
                buffer: h(4),
                offset: 0,
                bytes: ByteRange {
                    offset: bytes.len() as u32,
                    length: scene.visible.len() as u32,
                },
            });
            bytes.extend_from_slice(&scene.visible);
        }
        if menu.dirty {
            let data = menu.panel();
            commands.push(WriteTexture(
                h(16),
                Rect {
                    x: 0,
                    y: 0,
                    width: 1024,
                    height: 768,
                },
                ByteRange {
                    offset: bytes.len() as u32,
                    length: data.len() as u32,
                },
                4096,
                0,
            ));
            bytes.extend(data);
        }
    }
    let mut declare = |id, format, usage, samples| {
        commands.push(CreateTexture(
            h(id),
            TextureDesc {
                size: Size { width, height },
                format,
                usage,
                samples,
                layers: 0,
            },
        ));
        commands.push(CreateTextureView(h(id), h(id)));
    };
    if first {
        declare(color, format, usage, SampleCount::One);
        declare(depth, Format::Depth32Float, attachment, SampleCount::One);
        declare(color + 2, format, attachment, SampleCount::Four);
        declare(6 + eye, Format::Depth32Float, attachment, SampleCount::Four);
    }
    let offset = bytes.len() as u32;

    // Reflect the local X axis of the authored models only. The pointing
    // rays, physical poses and the lettering on the wrist remain unchanged.
    let mirror = menu.comfort.lefty();
    let mut gun = view.gun;
    let mut offhand = view
        .magazine
        .map(|m| m.axes)
        .or(view.left)
        .unwrap_or_default();
    if mirror {
        for axis in [&mut gun[0], &mut offhand[0]] {
            for n in &mut axis[..3] {
                *n = -*n;
            }
        }
    }
    bytes.extend(
        camera
            .matrix()
            .iter()
            .chain(&view.origin)
            .chain(gun.iter().flatten())
            .flat_map(|n| n.to_le_bytes()),
    );
    bytes.extend_from_slice(combat.1);
    // Spare components of the head basis carry the actual eye for stereo
    // reflections, independently of the fixed menu board.
    let eye_pose = camera.frustum_parts().0.translation;
    head[0][3] = eye_pose.x;
    head[1][3] = eye_pose.y;
    head[2][3] = eye_pose.z;
    head[3][3] = ink as f32;
    bytes.extend(
        [time, clouds as f32, shadows as f32, reflections as f32]
            .into_iter()
            .chain(head.into_iter().flatten())
            .flat_map(f32::to_le_bytes),
    );

    if let Some(hook) = &view.hook {
        offhand[0][3] = if hook.attached {
            2.
        } else if hook.extension == 0. {
            1.
        } else {
            0.
        };
        // Gear down the drum to one radian per metre of visible cable.
        // It reverses as the player approaches the grip and stops at rest.
        let [x, y, z] = std::array::from_fn(|i| hook.end[i] - hook.start[i]);
        offhand[1][3] = -hook.extension.powi(2) * x.hypot(y).hypot(z);
    }
    // The empty component stores the optic axis in model centimetres.
    if menu.aiming.holo() {
        if let Some(id) = view.weapon {
            offhand[3][3] = (crate::aim::mount(id, true).sight - crate::aim::BASE) * 100.;
        }
    }
    if let Some(m) = view.magazine {
        offhand[0][3] = -m.socket;
        offhand[1][3] = m.drop_time;
    }
    if let Some(wheel) = view.wheel {
        offhand = wheel.axes;
    }
    // All menus stow the launcher and use its transform for the board.
    if let Some(board) = view.board {
        offhand = board.axes;
    }
    offhand[2][3] = vignette;
    bytes.extend(offhand.into_iter().flatten().flat_map(f32::to_le_bytes));
    let gun = &combat.0.arsenal;
    bytes.extend_from_slice(rogue_shooter_exact::vr::vr_grip(
        gun.id(),
        gun.flash(),
        gun.reload(),
    ));
    bytes.extend(
        gun.fields()
            .into_iter()
            .flatten()
            .flat_map(f32::to_le_bytes),
    );
    // Physical pixel footprint for decals on tilted surfaces in each eye.
    let [_, _, down, up] = camera.frustum_parts().1;
    let run = combat.0;
    let court = run.in_court() || run.gate >= 22;
    let arrival = if run.in_court() || run.gate != 0 {
        24
    } else {
        run.round_age.min(24)
    };
    bytes.extend(
        [
            2. * height as f32 / (up - down),
            scene.wake[0],
            scene.wake[1],
            arrival as f32,
            gun.flash() as f32,
            run.tier[gun.id()] as f32,
            run.gate as f32,
            court as u8 as f32,
        ]
        .into_iter()
        .flat_map(f32::to_le_bytes),
    );
    bytes.extend(
        view.magazine
            .map_or([0.; 4], |m| m.spent)
            .into_iter()
            .flat_map(f32::to_le_bytes),
    );
    debug_assert_eq!(bytes.len() as u32 - offset, length);
    commands.push(WriteBuffer {
        buffer: h(1),
        offset: 0,
        bytes: ByteRange { offset, length },
    });
    commands.push(BeginRenderPass(PassDesc {
        pass: eye,
        reads: (8..=23).map(h).collect(),
        colors: vec![ColorAttachment {
            view: h(if msaa { color + 2 } else { color }),
            resolve: msaa.then(|| h(color)),
            store: if msaa { Store::Discard } else { Store::Store },
            load: ColorLoad::Clear([0.56, 0.79, 0.91, 1.].map(Scalar::new)),
        }],
        depth: Some(DepthAttachment {
            view: h(if msaa { 6 + eye } else { depth }),
            load: DepthLoad::Clear(Scalar::new(0.)),
            store: Store::Discard,
        }),
    }));

    let [vertex_bytes, index_bytes] = scene.geometry_bytes;
    commands.extend([
        pipeline(Pass::Gear),
        SetBindGroup(0, h(0)),
        SetVertexBuffer(0, h(0), 0, vertex_bytes),
        SetIndexBuffer(h(2), IndexFormat::Uint32, 0, index_bytes),
    ]);
    let weapons = scene.draws.len() - HELD;
    let draw = |cmd: &mut Vec<Command>, mesh: usize, buffer: u32, start: u32, count: u32| {
        let indices = &scene.draws[mesh].0;
        cmd.push(SetVertexBuffer(
            1,
            h(buffer),
            u64::from(start) * 44,
            u64::from(count) * 44,
        ));
        cmd.push(DrawIndexed(
            indices.clone(),
            0,
            Span {
                start: 0,
                end: count,
            },
        ));
    };
    let single = |cmd: &mut Vec<Command>, i: usize| draw(cmd, i, 3, scene.draws[i].1.start, 1);
    let held = |i| {
        !menu.open
            && view.board.is_none()
            && match i {
                0..=7 => view.weapon == Some(i),
                8 => view.weapon.is_some(),
                9 => menu.gloves && view.weapon.is_some(),
                10 => menu.gloves && view.left.is_some(),
                11 => !menu.gloves && view.left.is_some(),
                12 => view.magazine.is_some(),
                _ => unreachable!(),
            }
    };
    for i in 0..HELD {
        if held(i) {
            single(&mut commands, weapons + i);
        }
    }
    commands.push(pipeline(Pass::Cutouts));
    for (slot, b) in combat.0.horde.bots.iter().enumerate() {
        if b.hp == 0 {
            continue;
        }
        let mesh = b.kind as usize;
        draw(
            &mut commands,
            mesh,
            3,
            scene.draws[mesh].1.start + slot as u32,
            1,
        );
    }
    for (mesh, span) in &scene.cutouts {
        draw(&mut commands, *mesh, 4, span.start, span.end - span.start);
    }
    commands.push(pipeline(Pass::Scenery));
    for (mesh, span) in &scene.opaque {
        draw(&mut commands, *mesh, 4, span.start, span.end - span.start);
    }
    // Draw the expensive terrain after foreground occluders, then the sky.
    if combat.0.practice.is_some() {
        commands.push(pipeline(Pass::Quay));
        for (mesh, span) in &scene.quay {
            draw(&mut commands, *mesh, 4, span.start, span.end - span.start);
        }
    } else {
        commands.push(pipeline(Pass::Ground));
        single(&mut commands, TERRAIN);
    }
    commands.push(pipeline(Pass::Gear));
    single(&mut commands, SKY);
    if menu.open {
        single(&mut commands, PANEL);
    }
    if ink != 0 {
        commands.push(pipeline(Pass::Ink));
        for (mesh, span) in &scene.visible_ink {
            draw(&mut commands, *mesh, 4, span.start, span.end - span.start);
        }
        for &(mesh, start) in &scene.outlines {
            if mesh < EFFECTS {
                for (slot, b) in combat.0.horde.bots.iter().enumerate() {
                    if b.hp > 0 && b.kind as usize == mesh {
                        draw(&mut commands, mesh, 3, start + slot as u32, 1);
                    }
                }
            } else if mesh < weapons || held(mesh - weapons) {
                commands.push(pipeline(if mirror && mesh >= weapons {
                    Pass::MirroredGearInk
                } else {
                    Pass::GearInk
                }));
                let span = &scene.draws[mesh].1;
                draw(&mut commands, mesh, 3, start, span.end - span.start);
            }
        }
    }
    if !scene.fx.is_empty() {
        commands.push(pipeline(Pass::Effects));
        draw(&mut commands, EFFECTS, 5, 0, (scene.fx.len() / 44) as u32);
    }
    commands.push(EndRenderPass);
    if readback {
        commands.push(ReadTexture {
            texture: h(color),
            into: u64::from(eye),
        });
    }
    commands.push(Present {
        target: PresentTarget::SharedTexture(h(color)),
    });
    Frame { commands, bytes }
}
const HELD: usize = 8 + 5; // arsenal, health strip, both gloves, launcher and cell
