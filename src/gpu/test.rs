use crate::{
    gpu::{
        Transform,
        image_pipeline::{ATLAS_FORMAT, ImagePipeline, uv},
    },
    utils::Vec2,
};

fn close(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

#[test]
fn rotation_turns_around_the_center() {
    let turned = Transform::IDENTITY.rotated(Vec2::new(10.0, 10.0), 90.0);
    let apply = |x, y| turned.apply(Vec2::new(x, y)).get();
    assert!(close(apply(10.0, 10.0), [10.0, 10.0]));
    assert!(close(apply(20.0, 10.0), [10.0, 20.0]));
    assert!(close(
        turned.invert(Vec2::new(10.0, 20.0)).get(),
        [20.0, 10.0]
    ));
}

#[test]
fn smoothing_stays_half_a_texel_inside_the_source() {
    let (pos, size) = uv([1.0, 1.0], [2.0, 0.0, 4.0, 4.0], false, [4096.0; 2]);
    assert!(close([pos[0] * 4096.0, pos[1] * 4096.0], [3.5, 1.5]));
    assert!(close([size[0] * 4096.0, size[1] * 4096.0], [3.0, 3.0]));

    let (pos, size) = uv([1.0, 1.0], [2.0, 0.0, 4.0, 4.0], true, [4096.0; 2]);
    assert!(close([pos[0] * 4096.0, pos[1] * 4096.0], [3.0, 1.0]));
    assert!(close([size[0] * 4096.0, size[1] * 4096.0], [3.99, 3.99]));
}

/// A device without a window, or `None` where there is no GPU to test on.
fn headless() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
    pollster::block_on(adapter.request_device(&Default::default())).ok()
}

fn texture(device: &wgpu::Device, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 2,
            height: 2,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ATLAS_FORMAT,
        usage,
        view_formats: &[],
    })
}

#[test]
fn a_gpu_texture_lands_in_the_atlas_unchanged() {
    let Some((device, queue)) = headless() else {
        return;
    };
    let pixels: Vec<u8> = (0..16).map(|i| i * 10).collect();
    let source = texture(
        &device,
        wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
    );
    queue.write_texture(
        source.as_image_copy(),
        &pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8),
            rows_per_image: None,
        },
        source.size(),
    );

    let screen = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &screen);
    let mut encoder = device.create_command_encoder(&Default::default());
    assert!(images.load_gpu(&device, &mut encoder, 7, &source, 2, 2));
    let (atlas, [x, y]) = images.placed(7).unwrap();

    // rows of a buffer copy start at multiples of 256 bytes
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 512,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: atlas,
            mip_level: 0,
            origin: wgpu::Origin3d { x, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &out,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: None,
            },
        },
        source.size(),
    );
    queue.submit([encoder.finish()]);
    out.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();

    let data = out.slice(..).get_mapped_range().unwrap();
    assert_eq!(data[..8], pixels[..8]);
    assert_eq!(data[256..264], pixels[8..]);
}

#[test]
fn an_image_drawn_in_place_takes_no_room_in_the_atlas() {
    use super::{Layer, image_pipeline::ImageItem};
    use crate::utils::{Bounds, Color, Corners};

    let Some((device, queue)) = headless() else {
        return;
    };
    let source = texture(&device, wgpu::TextureUsages::TEXTURE_BINDING);
    let screen = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &screen);
    images.load_in_place(&device, 3, source);
    assert!(images.placed(3).is_none());

    let item = |id| ImageItem {
        id,
        pos: [0.0; 2],
        size: [2.0; 2],
        radius: Corners::ZERO,
        clip: Bounds::EVERYTHING,
        transform: 0,
        source: [0.0, 0.0, 2.0, 2.0],
        tint: Color::rgb(255, 255, 255),
        pixelated: false,
    };
    let layer = Layer {
        images: vec![item(3), item(4)],
        ..Layer::default()
    };
    // 4 was never loaded
    images.prepare(&device, &queue, &[layer]);
    assert_eq!(images.counts(), (1, 0));

    images.unload(3);
    let layer = Layer {
        images: vec![item(3)],
        ..Layer::default()
    };
    images.prepare(&device, &queue, &[layer]);
    assert_eq!(images.counts(), (0, 0));
}
