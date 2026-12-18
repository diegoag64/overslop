//! Adapted from exact3-vr crates/blocks/src/draw.rs (see LICENSE-exact3-vr).
use super::layout;
use exact_gpu_device::*;
use Command::*;

// A depth-tested pulse along the bore. The shader places it at the active muzzle.
fn tracer() -> rogue_shooter_exact::vr::Mesh {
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
    let mut indices = Vec::new();
    for i in 0..4 {
        let j = (i + 1) % 4;
        indices.extend([i, j, j + 4, i, j + 4, i + 4]);
    }
    rogue_shooter_exact::vr::Mesh {
        vertices,
        indices,
        instances: vec![[0., 0., 0., 0., 1., 1., 1., -3., 0., 0., 0.]],
    }
}

#[derive(Default)]
pub struct Scene {
    data: [Vec<u8>; 3],
    draws: Vec<(Span, Span)>,
}
impl Scene {
    pub fn new(eye: [f32; 3]) -> Self {
        let mut scene = Self::default();
        let [vertices, indices, instances] = &mut scene.data;
        for mesh in rogue_shooter_exact::vr::basin(eye)
            .chain(rogue_shooter_exact::vr::weapons())
            .chain([tracer()])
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
        println!(
            "Basin: {} meshes, {} instances",
            scene.draws.len(),
            instances.len() / 44
        );
        scene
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
    samples: SampleCount,
) {
    commands.extend([
        CreateBuffer(
            h(1),
            BufferDesc {
                size: uniform_size,
                usage: BufferUsage::COPY_DST | BufferUsage::UNIFORM,
            },
        ),
        CreateBindGroupLayout(
            h(0),
            vec![BindingLayout {
                binding: 0,
                visibility: Stages::Vertex,
                kind: BindingKind::Uniform,
            }],
        ),
        CreateBindGroup(
            h(0),
            h(0),
            vec![Binding {
                binding: 0,
                resource: BindingResource::Buffer(h(1), 0, uniform_size),
            }],
        ),
        CreatePipelineLayout(h(0), vec![h(0)]),
        CreateBakedShaderModule(h(0), key, Capabilities::default()),
        CreateRenderPipeline(
            h(0),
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
                cull: Cull::None,
                front: FrontFace::Ccw,
            },
        ),
    ]);
}

pub fn frame(
    scene: &Scene,
    key: ShaderKey,
    camera: host::EyeCamera,
    view: &super::player::View,
    first: bool,
    readback: bool,
    eye: u32,
) -> Frame {
    let length = 144;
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
        setup(&mut commands, key, length as u64, format, SampleCount::One);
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
    commands.push(WriteBuffer {
        buffer: h(1),
        offset: 0,
        bytes: ByteRange { offset, length },
    });
    commands.push(BeginRenderPass(PassDesc {
        pass: eye,
        reads: vec![],
        colors: vec![ColorAttachment {
            view: h(color),
            resolve: None,
            store: Store::Store,
            load: ColorLoad::Clear([0.56, 0.79, 0.91, 1.].map(Scalar::new)),
        }],
        depth: Some(DepthAttachment {
            view: h(depth),
            load: DepthLoad::Clear(Scalar::new(0.)),
            store: Store::Discard,
        }),
    }));

    let [vertices, indices, _] = &scene.data;
    commands.extend([
        SetPipeline(h(0)),
        SetBindGroup(0, h(0)),
        SetVertexBuffer(0, h(0), 0, vertices.len() as u64),
        SetIndexBuffer(h(2), IndexFormat::Uint32, 0, indices.len() as u64),
    ]);
    let weapons = scene.draws.len() - 3;
    for (i, (indices, instances)) in scene.draws.iter().enumerate() {
        if i >= weapons && !(view.weapon == Some(i - weapons) || (i == weapons + 2 && view.firing))
        {
            continue;
        }
        let count = instances.end - instances.start;
        commands.push(SetVertexBuffer(
            1,
            h(3),
            u64::from(instances.start) * 44,
            u64::from(count) * 44,
        ));
        commands.push(DrawIndexed(
            indices.clone(),
            0,
            Span {
                start: 0,
                end: count,
            },
        ));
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
