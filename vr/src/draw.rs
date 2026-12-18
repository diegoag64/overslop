//! Adapted from exact3-vr crates/blocks/src/draw.rs (see LICENSE-exact3-vr).
use super::layout;
use exact_gpu_device::*;
use Command::*;

// A depth-tested pulse along the bore. The shader places it at the active muzzle.
fn tracer(tag: f32) -> rogue_shooter_exact::vr::Mesh {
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
    let mut cube = tracer(tag);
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

// Mesh order in Scene::new. Six bot archetypes precede the special draws.
const BOLTS: usize = 6;
const SKY: usize = BOLTS + 1;
const PANEL: usize = SKY + 1;
const TERRAIN: usize = PANEL + 1;
const MAX_PLANTS: usize = 32768;
#[derive(Default)]
pub struct Scene {
    data: [Vec<u8>; 3],
    geometry_bytes: [u64; 2],
    maps: Vec<rogue_shooter_exact::vr::Map>,
    draws: Vec<(Span, Span)>,
    outlines: Vec<(usize, u32)>,
    meadow: Vec<u8>,
    plants: Vec<(usize, Span)>,
}
impl Scene {
    pub fn new(eye: [f32; 3]) -> Self {
        let mut scene = Self {
            maps: rogue_shooter_exact::vr::maps().into(),
            ..Self::default()
        };
        let [vertices, indices, instances] = &mut scene.data;
        let mut bolts = tracer(220.);
        bolts.instances = (0..super::combat::SLOTS)
            .map(|i| {
                let mut instance = bolts.instances[0];
                instance[7] += i as f32;
                instance
            })
            .collect();
        for mesh in rogue_shooter_exact::vr::enemies()
            .chain([bolts, backdrop(-5.), backdrop(-6.)])
            .chain(rogue_shooter_exact::vr::basin(eye))
            .chain(rogue_shooter_exact::vr::vegetation())
            .chain(rogue_shooter_exact::vr::weapons())
            .chain([tracer(-3.), tracer(-4.)])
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
            let ink = mesh.instances.first().is_some_and(|v| {
                matches!(v[7] as i32,
                    -2 | 0..=22 | 24..=29 | 32..=36 | 39..=41 | 48..=54 |
                    56..=58 | 60..=87 | 98..=156 | 159..=162 | 201..=209)
            });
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
            "Basin: {} meshes, {} instances",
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
        body: &rogue_shooter_exact::motion::Motion,
        origin: [f32; 4],
        eyes: &[host::EyeCamera; 2],
        quality: u8,
    ) {
        self.meadow.clear();
        self.plants.clear();
        if quality == 0 {
            return;
        }
        let [x, y, z, yaw] = origin;
        let (s, c) = yaw.sin_cos();
        let matrices = eyes.each_ref().map(|eye| eye.matrix());
        let first = self.draws.len() - 4 - rogue_shooter_exact::vr::PLANTS.len();
        rogue_shooter_exact::vr::plants(body, quality - 1, |group, v, radius| {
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
            let start = (self.meadow.len() / 44) as u32;
            assert!(
                (start as usize) < MAX_PLANTS,
                "meadow overflow; fix: raise MAX_PLANTS for the expanded window"
            );
            if self.plants.last().map(|p| p.0) != Some(first + group) {
                self.plants
                    .push((first + group, Span { start, end: start }));
            }
            self.plants.last_mut().unwrap().1.end += 1;
            self.meadow.extend(v.into_iter().flat_map(f32::to_le_bytes));
        });
    }
}
fn h<T>(index: u32) -> Handle<T> {
    Handle::new(index, 1)
}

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
            size: (MAX_PLANTS * 44) as u64,
            usage: BufferUsage::COPY_DST | BufferUsage::VERTEX,
        },
    ));
    let panel = ([1024, 768], vec![vec![0; 1024 * 768 * 4]]);
    for (i, ([w, hgt], mips)) in maps.iter().chain([&panel]).enumerate() {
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
        binding: 9,
        visibility: Stages::Fragment,
        kind: BindingKind::Sampler,
    });
    bindings.push(Binding {
        binding: 9,
        resource: BindingResource::Sampler(h(0)),
    });
    commands.extend([
        CreateBindGroupLayout(h(0), layout),
        CreateBindGroup(h(0), h(0), bindings),
        CreatePipelineLayout(h(0), vec![h(0)]),
        CreateBakedShaderModule(h(0), key, Capabilities::default()),
    ]);
    for id in 0..4 {
        let samples = if id % 2 == 1 {
            SampleCount::Four
        } else {
            SampleCount::One
        };
        commands.push(CreateRenderPipeline(
            h(id),
            PipelineDesc {
                layout: h(0),
                shader: h(0),
                vertex_entry: ByteRange {
                    offset: 0,
                    length: 2,
                },
                fragment_entry: Some(ByteRange {
                    offset: 2,
                    length: 2,
                }),
                vertices: layout::vertices(),
                targets: vec![ColorTarget {
                    format,
                    blend: None,
                    write_mask: 15,
                }],
                depth: Some(DepthState {
                    format: Format::Depth32Float,
                    write: true,
                    compare: Compare::Greater,
                    stencil: Default::default(),
                    bias_constant: 0,
                    bias_slope: Scalar::new(0.),
                }),
                topology: Topology::TriangleList,
                strip_index: None,
                samples,
                cull: if id >= 2 { Cull::Front } else { Cull::None },
                front: FrontFace::Ccw,
            },
        ));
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
    time: f32,
    first: bool,
    readback: bool,
    eye: u32,
) -> Frame {
    let [aa, _, shadows, reflections, ink, clouds] = menu.quality.0;
    let msaa = aa > 0;
    let length = 224 + super::combat::BYTES as u32;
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
        bytes.extend(b"vsfs");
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
        if !scene.meadow.is_empty() {
            commands.push(WriteBuffer {
                buffer: h(4),
                offset: 0,
                bytes: ByteRange {
                    offset: bytes.len() as u32,
                    length: scene.meadow.len() as u32,
                },
            });
            bytes.extend_from_slice(&scene.meadow);
        }
        if menu.dirty {
            let data = menu.panel();
            commands.push(WriteTexture(
                h(15),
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

    bytes.extend(
        camera
            .matrix()
            .iter()
            .chain(&view.origin)
            .chain(view.gun.iter().flatten())
            .flat_map(|n| n.to_le_bytes()),
    );
    bytes.extend_from_slice(combat.1);
    // Spare components of the head basis carry the actual eye for stereo
    // reflections. Keep the panel centred on the head, shared by both eyes.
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
    debug_assert_eq!(bytes.len() as u32 - offset, length);
    commands.push(WriteBuffer {
        buffer: h(1),
        offset: 0,
        bytes: ByteRange { offset, length },
    });
    commands.push(BeginRenderPass(PassDesc {
        pass: eye,
        reads: (8..=15).map(h).collect(),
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
        SetPipeline(h(aa as u32)),
        SetBindGroup(0, h(0)),
        SetVertexBuffer(0, h(0), 0, vertex_bytes),
        SetIndexBuffer(h(2), IndexFormat::Uint32, 0, index_bytes),
    ]);
    let weapons = scene.draws.len() - 4;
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
    if let Some(slot) = view.weapon {
        single(&mut commands, weapons + slot);
        if view.firing {
            single(&mut commands, weapons + 2);
        }
        single(&mut commands, weapons + 3);
    }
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
        if rogue_shooter_exact::vr::flight(b) >= 0. {
            draw(
                &mut commands,
                BOLTS,
                3,
                scene.draws[BOLTS].1.start + slot as u32,
                1,
            );
        }
    }
    for (i, (_, span)) in scene
        .draws
        .iter()
        .enumerate()
        .take(weapons)
        .skip(TERRAIN + 1)
    {
        if span.end > span.start {
            draw(&mut commands, i, 3, span.start, span.end - span.start);
        }
    }
    for (mesh, span) in &scene.plants {
        draw(&mut commands, *mesh, 4, span.start, span.end - span.start);
    }
    // Draw the expensive terrain after foreground occluders, then the sky.
    single(&mut commands, TERRAIN);
    single(&mut commands, SKY);
    if menu.open {
        single(&mut commands, PANEL);
    }
    if ink != 0 {
        commands.push(SetPipeline(h(2 + aa as u32)));
        for &(mesh, start) in &scene.outlines {
            if mesh < BOLTS {
                for (slot, b) in combat.0.horde.bots.iter().enumerate() {
                    if b.hp > 0 && b.kind as usize == mesh {
                        draw(&mut commands, mesh, 3, start + slot as u32, 1);
                    }
                }
            } else if mesh < weapons || view.weapon == Some(mesh - weapons) {
                let span = &scene.draws[mesh].1;
                draw(&mut commands, mesh, 3, start, span.end - span.start);
            }
        }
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
