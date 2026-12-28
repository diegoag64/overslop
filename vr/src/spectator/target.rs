//! Use the same borrowed color attachment interface as the XR runtime.
//! Exact's general staging belt is optimized for CPU writes. Reading back
//! 14 MiB every frame needs a persistent, host-cached allocation instead.
use super::Result;
use ash::{vk, Device, Entry};
use exact_gpu_device::{Frame, Size, SubmissionId};
use exact_gpu_vulkan::VulkanDevice;

const FORMAT: vk::Format = vk::Format::B8G8R8A8_SRGB;

// Private to Renderer. The owning Exact device must outlive all these resources.
pub(super) struct Target {
    pub(super) size: [u32; 2],
    device: Device,
    queue: vk::Queue,
    image: vk::Image,
    local: vk::DeviceMemory,
    buffer: vk::Buffer,
    host: vk::DeviceMemory,
    pool: vk::CommandPool,
    copy: vk::CommandBuffer,
    fence: vk::Fence,
    mapped: *const u8,
    _loader: Entry,
}

impl Target {
    // SAFETY: caller keeps gpu live on this thread until after dropping Target.
    pub(super) unsafe fn new(gpu: &VulkanDevice, size: [u32; 2]) -> Result<Self> {
        let binding = gpu.binding()?;
        let loader = Entry::load()?;
        let instance = ash::Instance::load(loader.static_fn(), binding.instance);
        let device = Device::load(instance.fp_v1_0(), binding.device);
        let family = binding.queue_family_index;
        let queue = device.get_device_queue(family, binding.queue_index);
        let memory = instance.get_physical_device_memory_properties(binding.physical_device);
        let mut t = Self {
            size,
            device,
            queue,
            image: vk::Image::null(),
            local: vk::DeviceMemory::null(),
            buffer: vk::Buffer::null(),
            host: vk::DeviceMemory::null(),
            pool: vk::CommandPool::null(),
            copy: vk::CommandBuffer::null(),
            fence: vk::Fence::null(),
            mapped: std::ptr::null(),
            _loader: loader,
        };
        let d = &t.device;
        let allocate = |req: vk::MemoryRequirements,
                        flags: vk::MemoryPropertyFlags|
         -> Result<vk::DeviceMemory> {
            let index = (0..memory.memory_type_count)
                .find(|&i| {
                    req.memory_type_bits & (1 << i) != 0
                        && memory.memory_types[i as usize].property_flags.contains(flags)
                })
                .ok_or("missing spectator memory type; fix: use a Vulkan adapter with cached readback memory")?;
            Ok(d.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(index),
                None,
            )?)
        };
        let [width, height] = size;
        let bytes = u64::from(width) * u64::from(height) * 4;
        let extent = vk::Extent3D {
            width,
            height,
            depth: 1,
        };
        t.image = d.create_image(
            &vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(FORMAT)
                .extent(extent)
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC),
            None,
        )?;
        use vk::MemoryPropertyFlags as Memory;
        t.local = allocate(
            d.get_image_memory_requirements(t.image),
            Memory::DEVICE_LOCAL,
        )?;
        d.bind_image_memory(t.image, t.local, 0)?;
        t.buffer = d.create_buffer(
            &vk::BufferCreateInfo::default()
                .size(bytes)
                .usage(vk::BufferUsageFlags::TRANSFER_DST),
            None,
        )?;
        t.host = allocate(
            d.get_buffer_memory_requirements(t.buffer),
            Memory::HOST_VISIBLE | Memory::HOST_COHERENT | Memory::HOST_CACHED,
        )?;
        d.bind_buffer_memory(t.buffer, t.host, 0)?;
        t.mapped = d
            .map_memory(t.host, 0, bytes, vk::MemoryMapFlags::empty())?
            .cast();
        t.pool = d.create_command_pool(
            &vk::CommandPoolCreateInfo::default().queue_family_index(family),
            None,
        )?;
        t.fence = d.create_fence(&vk::FenceCreateInfo::default(), None)?;
        let cmd = d.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(t.pool)
                .command_buffer_count(1),
        )?[0];
        t.copy = cmd;
        // Reuse a single copy on the same queue after each Exact draw.
        use vk::{AccessFlags as Access, PipelineStageFlags as Stage};
        d.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default())?;
        let barrier = vk::ImageMemoryBarrier::default()
            .image(t.image)
            .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            .src_access_mask(Access::COLOR_ATTACHMENT_WRITE)
            .dst_access_mask(Access::TRANSFER_READ)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .subresource_range(
                vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .level_count(1)
                    .layer_count(1),
            );
        d.cmd_pipeline_barrier(
            cmd,
            Stage::COLOR_ATTACHMENT_OUTPUT,
            Stage::TRANSFER,
            Default::default(),
            &[],
            &[],
            &[barrier],
        );
        let region = vk::BufferImageCopy::default()
            .image_extent(extent)
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            );
        d.cmd_copy_image_to_buffer(
            cmd,
            t.image,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            t.buffer,
            &[region],
        );
        let visible = vk::MemoryBarrier::default()
            .src_access_mask(Access::TRANSFER_WRITE)
            .dst_access_mask(Access::HOST_READ);
        d.cmd_pipeline_barrier(
            cmd,
            Stage::TRANSFER,
            Stage::HOST,
            Default::default(),
            &[visible],
            &[],
            &[],
        );
        d.end_command_buffer(cmd)?;
        Ok(t)
    }

    pub(super) fn render(
        &mut self,
        gpu: &mut VulkanDevice,
        id: SubmissionId,
        frame: &Frame,
    ) -> Result<&[u8]> {
        let [width, height] = self.size;
        if gpu.binding()?.device != self.device.handle() {
            return Err("spectator device changed; fix: recreate the capture target".into());
        }
        // SAFETY: this thread owns the target and serializes all submissions.
        // Exact discards the old image and leaves it in COLOR_ATTACHMENT_OPTIMAL.
        // The fence covers both the draw and copy. Only the desktop worker waits.
        unsafe {
            gpu.submit_to_image(id, frame, self.image, FORMAT, Size { width, height })?;
            let commands = [self.copy];
            let submit = vk::SubmitInfo::default().command_buffers(&commands);
            self.device
                .queue_submit(self.queue, &[submit], self.fence)?;
            self.device.wait_for_fences(&[self.fence], true, u64::MAX)?;
            self.device.reset_fences(&[self.fence])?;
            gpu.drain_images()?;
            let bytes = width as usize * height as usize * 4;
            Ok(std::slice::from_raw_parts(self.mapped, bytes))
        }
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        // SAFETY: release only our own resources. Null handles are valid for
        // destroy/free during partial construction. The device is still live.
        unsafe {
            let d = &self.device;
            let _ = d.queue_wait_idle(self.queue);
            d.destroy_fence(self.fence, None);
            d.destroy_command_pool(self.pool, None);
            d.destroy_buffer(self.buffer, None);
            d.destroy_image(self.image, None);
            if !self.mapped.is_null() {
                d.unmap_memory(self.host);
            }
            d.free_memory(self.host, None);
            d.free_memory(self.local, None);
        }
    }
}
