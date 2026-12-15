use crate::{
    gpu::{
        Bound, Gpu, Layer, RectInstance, Transform,
        image_pipeline::{ATLAS_FORMAT, ATLAS_MAX, ImageItem, ImagePipeline},
    },
    utils::{Bounds, Color, Corners, Vec2},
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

/// A device without a window, or `None` where there is no GPU to test on.
fn headless() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
    pollster::block_on(adapter.request_device(&Default::default())).ok()
}

#[test]
fn batched_instances_keep_layer_order() {
    let Ok(mut gpu) = Gpu::offscreen(8, 4, 1.0) else {
        eprintln!("Skipping layered readback: no WGPU adapter");
        return;
    };
    let (device, queue) = gpu.device();
    eprintln!(
        "Layered readback adapter: {}",
        gpu.shared.adapter.get_info().name
    );
    let blue = gpu.load_image(&[0, 0, 255, 255], 1, 1).unwrap();
    let yellow = gpu.load_image(&[255, 255, 0, 255], 1, 1).unwrap();
    let rect = |x: f32, color| RectInstance {
        pos: Vec2::new(x, 0.0),
        size: Vec2::new(8.0 - x, 4.0),
        color,
        clip: Bounds::EVERYTHING,
        ..bytemuck::Zeroable::zeroed()
    };
    let image = |x: f32, id: super::ImageId| ImageItem {
        id: id.0,
        pos: [x, 0.0],
        size: [8.0 - x, 4.0],
        radius: Corners::ZERO,
        clip: Bounds::EVERYTHING,
        transform: 0,
        source: [0.0, 0.0, 1.0, 1.0],
        tint: Color::rgb(255, 255, 255),
        pixelated: true,
    };
    let mut layers: [Layer; 5] = std::array::from_fn(|_| Layer::default());
    layers[0].rects.push(rect(0.0, Color::rgb(255, 0, 0)));
    layers[2].images.push(image(2.0, blue.id));
    layers[3].rects.push(rect(4.0, Color::rgb(0, 255, 0)));
    layers[4].images.push(image(6.0, yellow.id));

    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 8,
            height: 4,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ATLAS_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 8 * 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let view = target.create_view(&Default::default());
    let mut encoder = gpu.encode(&view, &layers, &[Transform::IDENTITY], &[], true);
    let mut source = target.as_image_copy();
    source.origin.y = 2;
    encoder.copy_texture_to_buffer(
        source,
        wgpu::TexelCopyBufferInfo {
            buffer: &out,
            layout: wgpu::TexelCopyBufferLayout::default(),
        },
        wgpu::Extent3d {
            width: 8,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    out.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let row = out.slice(..).get_mapped_range().unwrap();
    assert_eq!(&row[4..8], &[255, 0, 0, 255]);
    assert_eq!(&row[12..16], &[0, 0, 255, 255]);
    assert_eq!(&row[20..24], &[0, 255, 0, 255]);
    assert_eq!(&row[28..32], &[255, 255, 0, 255]);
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

/// Draws `source` of an image of black and white columns into a box `width` by 4 at the left of
/// a target, and returns what a row of it came out as.
fn striped_row(source: [f32; 4], width: u32, pixelated: bool) -> Option<Vec<u8>> {
    let (device, queue) = headless()?;
    let screen = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    // the target is 64 wide, as rows of a buffer copy are 256 bytes
    queue.write_buffer(&screen, 0, bytemuck::cast_slice(&[64.0f32, 4.0, 1.0, 0.0]));
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &screen);
    let stripes: Vec<u8> = (0..16 * 4)
        .flat_map(|i| {
            let v = if i % 2 == 0 { 255 } else { 0 };
            [v, v, v, 255]
        })
        .collect();
    assert!(images.load(&device, &queue, 1, &stripes, 16, 4));

    let transforms = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: size_of::<Transform>() as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&transforms, 0, bytemuck::cast_slice(&[Transform::IDENTITY]));
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &images.transforms,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: transforms.as_entire_binding(),
        }],
    });
    let layer = Layer {
        images: vec![ImageItem {
            id: 1,
            pos: [0.0; 2],
            size: [width as f32, 4.0],
            radius: Corners::ZERO,
            clip: Bounds::EVERYTHING,
            transform: 0,
            source,
            tint: Color::rgb(255, 255, 255),
            pixelated,
        }],
        ..Layer::default()
    };
    images.prepare(&device, &queue, &[layer]);

    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 64,
            height: 4,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ATLAS_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        images.draw(&mut pass, 0, &mut Bound::Nothing, &bind);
    }
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256 * 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &out,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: None,
            },
        },
        target.size(),
    );
    queue.submit([encoder.finish()]);
    out.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = out.slice(..).get_mapped_range().unwrap();
    Some((0..width as usize).map(|x| data[256 + x * 4]).collect())
}

#[test]
fn an_image_at_its_own_size_is_sharp() {
    let stripes: Vec<u8> = (0..16).map(|i| if i % 2 == 0 { 255 } else { 0 }).collect();
    for pixelated in [false, true] {
        if let Some(row) = striped_row([0.0, 0.0, 16.0, 4.0], 16, pixelated) {
            assert_eq!(row, stripes);
        }
    }
}

#[test]
fn a_stretched_source_takes_nothing_from_around_it() {
    // one white column, with a black one on each side
    for pixelated in [false, true] {
        if let Some(row) = striped_row([2.0, 0.0, 1.0, 4.0], 32, pixelated) {
            assert_eq!(row, [255; 32]);
        }
    }
}

#[test]
fn the_longest_image_the_atlas_takes_leaves_room_for_its_border() {
    let Some((device, queue)) = headless() else {
        return;
    };
    let screen = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &screen);
    let row = vec![0; (ATLAS_MAX as usize + 1) * 4];
    assert!(!images.load(&device, &queue, 1, &row, ATLAS_MAX + 1, 1));
    assert!(images.load(&device, &queue, 2, &row[4..], ATLAS_MAX, 1));
}

#[test]
fn every_pipeline_builds() {
    use super::{frame_pipeline::RectPipeline, text_pipeline::TextPipeline};

    let Some((device, _)) = headless() else {
        return;
    };
    let screen = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    // the shaders are only checked when a pipeline is made, and a mistake panics
    RectPipeline::new(&device, ATLAS_FORMAT, &screen);
    ImagePipeline::new(&device, ATLAS_FORMAT, &screen);
    TextPipeline::new(&device, ATLAS_FORMAT, &screen);
}

#[test]
fn span_backgrounds_and_underlines_are_drawn() {
    use super::{TextItem, text_pipeline::TextPipeline};
    use crate::{
        raw_elements::text::Style,
        utils::{Span, Spans, TextAlign},
    };
    use std::sync::Arc;

    let Some((device, queue)) = headless() else {
        return;
    };
    let (width, height) = (64u32, 24u32);
    let screen = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let size = [width as f32, height as f32, 1.0, 0.0];
    queue.write_buffer(&screen, 0, bytemuck::cast_slice(&size));
    let mut text = TextPipeline::new(&device, ATLAS_FORMAT, &screen);
    let transforms = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: size_of::<Transform>() as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&transforms, 0, bytemuck::cast_slice(&[Transform::IDENTITY]));
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: text.transforms(),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: transforms.as_entire_binding(),
        }],
    });

    // spaces have width but nothing to draw, so all that shows is what the spans add
    let spans = Arc::new(Spans::new([
        Span::new("    ").background(Color::rgb(255, 0, 0)),
        Span::new("    ").underline(),
    ]));
    let layer = Layer {
        texts: vec![TextItem {
            text: spans.text.clone(),
            pos: [0.0; 2],
            size: [width as f32, height as f32],
            style: Style::new(14.0, Color::rgb(255, 255, 255)),
            spans: Some(spans),
            clip: Bounds::EVERYTHING,
            align: TextAlign::Left,
            transform: 0,
        }],
        ..Layer::default()
    };
    text.prepare(&device, &queue, width, height, 1.0, &[layer]);

    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ATLAS_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        text.draw(&mut pass, 0, &mut Bound::Nothing, &bind);
    }
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256 * height as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &out,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: None,
            },
        },
        target.size(),
    );
    queue.submit([encoder.finish()]);
    out.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = out.slice(..).get_mapped_range().unwrap();
    let pixel = |x: usize, y: usize| &data[y * 256 + x * 4..][..3];

    // the first four spaces are filled red on the whole line, the rest of the box is not
    assert_eq!(pixel(2, 8), [255, 0, 0]);
    assert_eq!(pixel(2, 20), [0, 0, 0]);
    // the last four, about 16 to 32 pixels in, have a white line under them and nothing else
    let underline = (0..height as usize)
        .filter(|&y| pixel(24, y) == [255, 255, 255])
        .count();
    assert!((1..=2).contains(&underline), "{underline} rows");
    assert_eq!(pixel(24, 3), [0, 0, 0]);
}
