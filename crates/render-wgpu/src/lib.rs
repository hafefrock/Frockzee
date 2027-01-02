//! Backend `wgpu` tanpa jendela: menggambar display list ke gambar RGBA.
//!
//! Baru persegi panjang (latar dan border). Teks dilewati.

use frockzee_engine_core::display_list::DisplayItem;
use wgpu::util::DeviceExt;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const MAX_SIZE: u32 = 8192;
const INSTANCE_BYTES: u64 = 32;

/// Data instance: sudut kiri-atas, kanan-bawah, lalu warna.
fn instances(items: &[DisplayItem], width: u32, height: u32) -> Vec<u8> {
    let x_clip = |x: f64| (x / f64::from(width) * 2.0 - 1.0) as f32;
    let y_clip = |y: f64| (1.0 - y / f64::from(height) * 2.0) as f32;
    let mut bytes = Vec::new();

    for item in items {
        let DisplayItem::Rect {
            x,
            y,
            width: w,
            height: h,
            color,
        } = item
        else {
            continue;
        };
        let channel = |value: u8| f32::from(value) / 255.0;
        let values = [
            x_clip(*x),
            y_clip(*y),
            x_clip(x + w),
            y_clip(y + h),
            channel(color.r),
            channel(color.g),
            channel(color.b),
            channel(color.a),
        ];
        bytes.extend(values.iter().flat_map(|value| value.to_ne_bytes()));
    }

    bytes
}

/// Menggambar di atas latar putih dan mengembalikan piksel RGBA baris demi baris.
pub fn render(items: &[DisplayItem], width: u32, height: u32) -> Result<Vec<u8>, String> {
    if !(1..=MAX_SIZE).contains(&width) || !(1..=MAX_SIZE).contains(&height) {
        return Err(format!("Ukuran gambar harus 1 sampai {MAX_SIZE} piksel"));
    }

    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .map_err(|error| format!("Tidak ada adapter grafis: {error}"))?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .map_err(|error| format!("Gagal membuka perangkat grafis: {error}"))?;

    let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: INSTANCE_BYTES,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
            }],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FORMAT,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview: None,
        cache: None,
    });

    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());

    // Salinan tekstur ke buffer mensyaratkan baris kelipatan 256 byte.
    let row = width * 4;
    let padded_row = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(padded_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let data = instances(items, width, height);
    let buffer = (!data.is_empty()).then(|| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: &data,
            usage: wgpu::BufferUsages::VERTEX,
        })
    });

    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        if let Some(buffer) = &buffer {
            let count = (data.len() as u64 / INSTANCE_BYTES) as u32;
            pass.set_pipeline(&pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..count);
        }
    }
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit([encoder.finish()]);

    let slice = readback.slice(..);
    let (sender, receiver) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| error.to_string())?;
    receiver
        .recv()
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;

    let mapped = slice.get_mapped_range();
    let pixels = mapped
        .chunks(padded_row as usize)
        .flat_map(|line| &line[..row as usize])
        .copied()
        .collect();
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use frockzee_engine_core::css::computed::Color;

    use super::*;

    #[test]
    fn draws_a_rectangle_at_its_position() {
        let red = Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };
        let items = [DisplayItem::Rect {
            x: 2.0,
            y: 1.0,
            width: 3.0,
            height: 2.0,
            color: red,
        }];
        let pixels = render(&items, 70, 10).unwrap();
        let at = |x: usize, y: usize| &pixels[(y * 70 + x) * 4..][..4];

        assert_eq!(pixels.len(), 70 * 10 * 4);
        assert_eq!(at(2, 1), [255, 0, 0, 255]);
        assert_eq!(at(4, 2), [255, 0, 0, 255]);
        assert_eq!(at(1, 1), [255, 255, 255, 255]);
        assert_eq!(at(5, 1), [255, 255, 255, 255]);
        assert_eq!(at(2, 3), [255, 255, 255, 255]);
    }
}
