use exact_gpu_device::*;
pub fn vertices() -> Vec<VertexLayout> {
    use VertexFormat::*;
    let attr = |location, offset, format| VertexAttribute {
        location,
        offset,
        format,
    };
    vec![
        VertexLayout {
            stride: 24,
            step: VertexStep::Vertex,
            attributes: vec![
                attr(0, 0, Float32x3),
                attr(1, 12, Uint32),
                attr(2, 16, Uint32),
                attr(6, 20, Uint32),
            ],
        },
        VertexLayout {
            stride: 44,
            step: VertexStep::Instance,
            attributes: vec![
                attr(3, 0, Float32x4),
                attr(4, 16, Float32x4),
                attr(5, 32, Float32x3),
            ],
        },
    ]
}
