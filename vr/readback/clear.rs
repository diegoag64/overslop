//! Copy to vr/examples/clear.rs in the upstream trial before applying cached.patch.
use exact_gpu_device::{Command::*, *};
use exact_gpu_vulkan::VulkanDevice;
use std::time::Instant;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const SIZE: [u32; 2] = [2560, 1440];
#[path = "../src/spectator/target.rs"]
mod target;

fn main() -> Result<()> {
    for mode in ["A", "D", "C", "B"] {
        let mut gpu = if mode == "C" {
            VulkanDevice::for_readback(Default::default())?
        } else {
            VulkanDevice::new(Default::default())?
        };
        // SAFETY: the private target goes out of scope before its device.
        let mut target = if matches!(mode, "A" | "D") {
            Some(unsafe { target::Target::new(&gpu, SIZE)? })
        } else {
            None
        };
        let h = Handle::new(0, 1);
        let [width, height] = SIZE;
        let mut commands = vec![
            CreateTexture(
                h,
                TextureDesc {
                    size: Size { width, height },
                    format: if target.is_some() {
                        Format::Rgba8UnormSrgb
                    } else {
                        Format::Bgra8UnormSrgb
                    },
                    usage: TextureUsage::RENDER_ATTACHMENT
                        | TextureUsage::COPY_SRC
                        | TextureUsage::TEXTURE_BINDING,
                    samples: SampleCount::One,
                    layers: 0,
                },
            ),
            CreateTextureView(Handle::new(0, 1), h),
            BeginRenderPass(PassDesc {
                colors: vec![ColorAttachment {
                    view: Handle::new(0, 1),
                    resolve: None,
                    store: Store::Store,
                    load: ColorLoad::Clear([1., 0., 0., 1.].map(Scalar::new)),
                }],
                depth: None,
                reads: vec![],
                pass: 0,
            }),
            EndRenderPass,
        ];
        if target.is_none() {
            commands.push(ReadTexture {
                texture: h,
                into: 0,
            });
        }
        commands.push(Present {
            target: PresentTarget::SharedTexture(h),
        });
        let mut frame = Frame {
            commands,
            bytes: vec![],
        };
        let mut last = Vec::new();
        let mut timings = Vec::new();
        let n = if mode == "B" { 30 } else { 300 };
        for i in 1..=n + 10 {
            let id = SubmissionId(i);
            let start = Instant::now();
            let mut got = false;
            if let Some(t) = &mut target {
                let pixels = t.render(&mut gpu, id, &frame)?;
                if mode == "D" {
                    last = pixels.to_vec();
                } else {
                    last.clear();
                    last.extend_from_slice(pixels);
                }
                got = true;
            } else {
                gpu.submit(id, &frame);
                gpu.drain_images()?;
            }
            for r in gpu.poll() {
                match r.body {
                    ReplyBody::Readback { bytes, .. } => {
                        last = bytes;
                        got = true;
                    }
                    ReplyBody::Refused(r) => return Err(r.reason.into()),
                    ReplyBody::Fault { reason, .. } => return Err(reason.into()),
                    _ => {}
                }
            }
            if i > 10 {
                timings.push(start.elapsed().as_micros());
            }
            assert!(got);
            assert_eq!(last.len(), 14745600);
            assert_eq!(&std::hint::black_box(&last)[..4], &[0, 0, 255, 255]);
            if i == 1 {
                frame.commands.drain(..2);
            }
        }
        timings.sort_unstable();
        println!(
            "{mode} n={n} median={} p95={} us",
            timings[timings.len() / 2 - 1],
            timings[(95 * timings.len()).div_ceil(100) - 1]
        );
        drop(target);
        gpu.close_with_validation_messages()?;
    }
    Ok(())
}
