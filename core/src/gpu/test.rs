use crate::{
    gpu::{
        Bound, Gpu, Layer, RectInstance, Transform,
        backdrop::reach,
        image_pipeline::{ATLAS_FORMAT, ImageItem, ImagePipeline},
        pipeline::Globals,
    },
    gpu_config::ImageMemory,
    raw_elements::frame::Frame,
    renderer::{
        paint::{backdrop_rect, frame_rect, shadow_rect},
        render_tree::RenderTree,
        scene::Context,
    },
    utils::{Backdrop, Bounds, Color, Corners, Size, Vec2},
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
    let mut encoder = gpu.encode(&target, &layers, &[Transform::IDENTITY], &[], true);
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

    let globals = Globals::new(&device);
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &globals);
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
            texture: &atlas,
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
    let globals = Globals::new(&device);
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &globals);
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
    let mut globals = Globals::new(&device);
    // the target is 64 wide, as rows of a buffer copy are 256 bytes
    globals.set_screen(&queue, 64, 4, 1.0);
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &globals);
    let stripes: Vec<u8> = (0..16 * 4)
        .flat_map(|i| {
            let v = if i % 2 == 0 { 255 } else { 0 };
            [v, v, v, 255]
        })
        .collect();
    assert!(images.load(&device, &queue, 1, &stripes, 16, 4));

    globals.upload(&device, &queue, &[Transform::IDENTITY], &[]);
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
        pass.set_bind_group(0, &globals.bind, &[]);
        images.draw(&mut pass, 0, &mut Bound::Nothing);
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
    let globals = Globals::new(&device);
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &globals);
    let most = images.max_image();
    let row = vec![0; (most as usize + 1) * 4];
    assert!(!images.load(&device, &queue, 1, &row, most + 1, 1));
    assert!(images.load(&device, &queue, 2, &row[4..], most, 1));
}

#[test]
fn pages_come_with_the_images_and_go_a_while_after_them() {
    let Some((device, queue)) = headless() else {
        return;
    };
    let globals = Globals::new(&device);
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &globals);
    let side = 3000;
    let pixels = vec![0; side as usize * side as usize * 4];
    // two of these do not fit one page, so the second one makes another
    assert!(images.load(
        &device,
        &queue,
        1,
        &pixels[..side as usize * (side as usize - 2) * 4],
        side,
        side - 2
    ));
    assert!(images.load(
        &device,
        &queue,
        2,
        &pixels[..side as usize * (side as usize - 2) * 4],
        side,
        side - 2
    ));
    assert_eq!(images.page_count(), 2);
    // a small one takes the room that is left in the first
    assert!(images.load(&device, &queue, 3, &pixels[..8 * 8 * 4], 8, 8));
    assert_eq!(images.page_count(), 2);
    // an image bigger than a page gets one of its own
    let big = images.max_image();
    assert!(images.load(&device, &queue, 4, &vec![0; big as usize * 4], big, 1));
    assert_eq!(images.page_count(), 3);
    assert!(!images.load(
        &device,
        &queue,
        5,
        &vec![0; (big as usize + 1) * 4],
        big + 1,
        1
    ));
    for id in 1..=4 {
        images.unload(id);
    }
    // they are kept for a while, and `shrink` does not wait
    assert_eq!(images.page_count(), 3);
    assert!(images.shrink() > 0);
    assert_eq!(images.page_count(), 0);
    assert!(images.load(&device, &queue, 6, &pixels[..8 * 8 * 4], 8, 8));
    assert_eq!(images.page_count(), 1);
}

#[test]
fn every_pipeline_builds() {
    use super::{frame_pipeline::RectPipeline, text_pipeline::TextPipeline};

    let Some((device, _)) = headless() else {
        return;
    };
    let globals = Globals::new(&device);
    // the shaders are only checked when a pipeline is made, and a mistake panics
    RectPipeline::new(&device, ATLAS_FORMAT, &globals);
    ImagePipeline::new(&device, ATLAS_FORMAT, &globals);
    TextPipeline::new(&device, ATLAS_FORMAT, &globals);
}

/// What a layer of text looks like on black, `width` by `height` at most 64 wide, rows 256
/// bytes apart. `None` where there is no GPU.
fn render_text(layer: Layer, width: u32, height: u32) -> Option<Vec<u8>> {
    render_texts(vec![layer], width, height)?.pop()
}

/// `render_text` for frames one after the other on the same pipeline, which can take over what
/// the one before built.
fn render_texts(frames: Vec<Layer>, width: u32, height: u32) -> Option<Vec<Vec<u8>>> {
    use super::text_pipeline::TextPipeline;

    let (device, queue) = headless()?;
    let mut globals = Globals::new(&device);
    globals.set_screen(&queue, width, height, 1.0);
    let mut text = TextPipeline::new(&device, ATLAS_FORMAT, &globals);
    globals.upload(&device, &queue, &[Transform::IDENTITY], &[]);

    let mut shown = Vec::new();
    for layer in frames {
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
            pass.set_bind_group(0, &globals.bind, &[]);
            text.draw(&mut pass, 0, &mut Bound::Nothing);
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
        shown.push(data.to_vec());
    }
    Some(shown)
}

#[test]
fn span_backgrounds_and_underlines_are_drawn() {
    use super::TextItem;
    use crate::{
        raw_elements::text::Style,
        utils::{Span, Spans, TextAlign},
    };
    use std::sync::Arc;

    let (width, height) = (64u32, 24u32);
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
    let Some(data) = render_text(layer, 64, 24) else {
        return;
    };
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

#[test]
fn an_outline_surrounds_the_glyphs_and_stays_under_them() {
    use super::TextItem;
    use crate::{raw_elements::text::Style, utils::TextAlign};

    let draw = |outline: f32| {
        let mut style = Style::new(20.0, Color::rgb(255, 255, 255));
        style.outline = outline;
        style.outline_color = Color::rgb(255, 0, 0);
        let layer = Layer {
            texts: vec![TextItem {
                text: std::sync::Arc::new("I".into()),
                // away from the edges, so there is room around the glyph
                pos: [10.0, 4.0],
                size: [40.0, 30.0],
                style,
                spans: None,
                clip: Bounds::EVERYTHING,
                align: TextAlign::Left,
                transform: 0,
            }],
            ..Layer::default()
        };
        let data = render_text(layer, 64, 40)?;
        let pixels: Vec<[u8; 3]> = (0..40)
            .flat_map(|y| (0..64).map(move |x| y * 256 + x * 4))
            .map(|at| [data[at], data[at + 1], data[at + 2]])
            .collect();
        Some(pixels)
    };
    let (Some(plain), Some(outlined)) = (draw(0.0), draw(2.0)) else {
        return;
    };

    // red only around the outlined one, and what was white stays white
    assert!(plain.iter().all(|p| p[0] == p[1]));
    assert!(outlined.iter().any(|p| p[0] > 200 && p[1] < 50));
    for (before, after) in plain.iter().zip(&outlined) {
        if *before == [255; 3] {
            assert_eq!(*after, [255; 3]);
        }
    }
}

/// Run with `cargo test --release -p yoru-core --lib bench_outline -- --ignored --nocapture`.
#[test]
#[ignore = "a benchmark, not a check"]
fn bench_outline() {
    use super::{TextItem, text_pipeline::TextPipeline};
    use crate::{raw_elements::text::Style, utils::TextAlign};
    use std::time::Instant;

    let Some((device, queue)) = headless() else {
        return;
    };
    let globals = Globals::new(&device);
    let line: std::sync::Arc<String> =
        std::sync::Arc::new("The quick brown fox jumps over the lazy dog".into());
    let frames = |style: Style, change: &dyn Fn(usize, usize) -> f32| -> Vec<[Layer; 1]> {
        (0..200)
            .map(|frame| {
                [Layer {
                    texts: (0..500)
                        .map(|i| TextItem {
                            text: line.clone(),
                            pos: [10.0 + change(frame, i), 10.0 + i as f32 * 20.0],
                            size: [600.0, 20.0],
                            style,
                            spans: None,
                            clip: Bounds::EVERYTHING,
                            align: TextAlign::Left,
                            transform: 0,
                        })
                        .collect(),
                    ..Layer::default()
                }]
            })
            .collect()
    };
    // what a frame changes: nothing, one text, or all of them
    let modes: [(&str, &dyn Fn(usize, usize) -> f32); 3] = [
        ("nothing changed", &|_, _| 0.0),
        ("one text changed", &|frame, i| {
            if i == 0 { (frame % 2) as f32 } else { 0.0 }
        }),
        ("every text changed", &|frame, _| (frame % 2) as f32),
    ];
    for width in [0.0, 2.0] {
        let mut style = Style::new(16.0, Color::rgb(255, 255, 255));
        style.outline = width;
        for (name, change) in modes {
            let layers = frames(style, change);
            let mut text = TextPipeline::new(&device, ATLAS_FORMAT, &globals);
            text.prepare(&device, &queue, 1000, 11_000, 1.0, &layers[0]);
            let start = Instant::now();
            for layer in &layers {
                text.prepare(&device, &queue, 1000, 11_000, 1.0, layer);
                queue.submit([]);
                device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            }
            println!(
                "outline {width}, {name}: {:.3} ms a frame",
                start.elapsed().as_secs_f64() * 1e3 / layers.len() as f64
            );
        }
    }
}

#[test]
fn a_text_taken_over_from_the_last_frame_looks_the_same() {
    use super::TextItem;
    use crate::{raw_elements::text::Style, utils::TextAlign};

    let layer = |second: &str| Layer {
        texts: [("a", 2.0), (second, 34.0)]
            .map(|(word, x)| TextItem {
                text: std::sync::Arc::new(word.into()),
                pos: [x, 4.0],
                size: [28.0, 30.0],
                style: Style::new(20.0, Color::rgb(255, 255, 255)),
                spans: None,
                clip: Bounds::EVERYTHING,
                align: TextAlign::Left,
                transform: 0,
            })
            .into(),
        ..Layer::default()
    };
    let Some(frames) = render_texts(vec![layer("b"), layer("b"), layer("c")], 64, 40) else {
        return;
    };
    // the same texts again draw the same
    assert_eq!(frames[0], frames[1]);
    // one changed: its half differs, the other half is as it was, and all of it is what a
    // pipeline with nothing to take over draws
    let half = |data: &[u8], right: bool| -> Vec<u8> {
        (0..40)
            .flat_map(|y| (0..32).map(move |x| y * 256 + (x + if right { 32 } else { 0 }) * 4))
            .flat_map(|at| data[at..at + 4].to_vec())
            .collect()
    };
    assert_eq!(half(&frames[2], false), half(&frames[1], false));
    assert_ne!(half(&frames[2], true), half(&frames[1], true));
    assert_eq!(Some(frames[2].clone()), render_text(layer("c"), 64, 40));
}

#[test]
fn whatever_changed_a_frame_looks_as_if_built_anew() {
    use super::TextItem;
    use crate::{raw_elements::text::Style, utils::TextAlign};

    let layer = |words: &[&str]| Layer {
        texts: (words.iter().enumerate())
            .map(|(i, &word)| TextItem {
                text: std::sync::Arc::new(word.into()),
                pos: [2.0 + 20.0 * i as f32, 4.0],
                size: [20.0, 30.0],
                style: Style::new(18.0, Color::rgb(255, 255, 255)),
                spans: None,
                clip: Bounds::EVERYTHING,
                align: TextAlign::Left,
                transform: 0,
            })
            .collect(),
        ..Layer::default()
    };
    // unchanged, then the first, middle and last one changed, removed, added, none and all back
    let steps: [&[&str]; 10] = [
        &["a", "b", "c"],
        &["a", "b", "c"],
        &["ll", "b", "c"],
        &["ll", "", "c"],
        &["ll", "", "d"],
        &["ll", ""],
        &["ll", ""],
        &["ll", "", "e"],
        &[],
        &["a", "b", "c"],
    ];
    let frames = steps.iter().map(|words| layer(words)).collect();
    let Some(frames) = render_texts(frames, 64, 40) else {
        return;
    };
    for (words, frame) in steps.iter().zip(frames) {
        let anew = render_text(layer(words), 64, 40);
        assert!(Some(frame) == anew, "{words:?}");
    }
}

#[test]
fn a_kept_page_stays_when_it_is_empty() {
    let Some((device, queue)) = headless() else {
        return;
    };
    let globals = Globals::new(&device);
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &globals);
    images.configure(&device, ImageMemory::DEFAULT.with_pages(1));
    assert_eq!(images.page_count(), 1);
    assert!(images.load(&device, &queue, 1, &[0; 4], 1, 1));
    assert_eq!(images.page_count(), 1);
    images.unload(1);
    assert_eq!(images.shrink(), 0);
    assert_eq!(images.page_count(), 1);
}

#[test]
fn no_page_is_made_past_the_limit() {
    let Some((device, queue)) = headless() else {
        return;
    };
    let globals = Globals::new(&device);
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &globals);
    // room for one page of 64 MiB, and not for a second
    images.configure(&device, ImageMemory::DEFAULT.with_limit(100 << 20));
    let full = vec![0; 4094 * 4094 * 4];
    assert!(images.load(&device, &queue, 1, &full, 4094, 4094));
    assert!(!images.load(&device, &queue, 2, &full, 4094, 4094));
    assert_eq!(images.page_count(), 1);
    images.configure(&device, ImageMemory::DEFAULT);
    assert!(images.load(&device, &queue, 2, &full, 4094, 4094));
    assert_eq!(images.page_count(), 2);
}

#[test]
fn an_empty_page_makes_way_when_the_limit_is_reached() {
    let Some((device, queue)) = headless() else {
        return;
    };
    let globals = Globals::new(&device);
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &globals);
    // room for one page of 512 by 512, and not for one more
    let memory = ImageMemory::DEFAULT.with_page(512).with_limit(3 << 19);
    images.configure(&device, memory);
    assert!(images.load(&device, &queue, 1, &[0; 4], 1, 1));
    images.unload(1);
    // too big for the empty page, which is still within `keep`
    let big = vec![0; 600 * 600 * 4];
    assert!(images.load(&device, &queue, 2, &big, 600, 600));
    assert_eq!(images.page_count(), 1);
}

#[test]
fn an_empty_page_goes_after_the_time_it_is_kept() {
    let Some((device, queue)) = headless() else {
        return;
    };
    let globals = Globals::new(&device);
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &globals);
    let keep = std::time::Duration::ZERO;
    images.configure(&device, ImageMemory::DEFAULT.with_keep(keep).with_page(512));
    assert!(images.load(&device, &queue, 1, &[0; 4], 1, 1));
    images.unload(1);
    // the next frame that is built frees it
    images.prepare(&device, &queue, &[]);
    assert_eq!(images.page_count(), 0);
}

#[test]
fn shared_pixels_are_there_once_the_images_are_idle() {
    let Some((device, queue)) = headless() else {
        return;
    };
    let globals = Globals::new(&device);
    let mut images = ImagePipeline::new(&device, ATLAS_FORMAT, &globals);
    let red = std::sync::Arc::new([255, 0, 0, 255].repeat(4));
    assert!(images.load_shared(&device, &queue, 1, &red, 2, 2));
    images.idle();
    let (atlas, [x, y]) = images.placed(1).unwrap();

    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &atlas,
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
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    out.slice(..).map_async(wgpu::MapMode::Read, |_| ());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let view = out.slice(..).get_mapped_range().unwrap();
    assert_eq!(view[..4], [255, 0, 0, 255]);
}

#[cfg(feature = "icons")]
#[test]
fn every_icon_is_drawn_and_a_square_sits_in_the_middle() {
    use super::TextItem;
    use crate::{
        raw_elements::text::Style,
        utils::{Icon, Span, Spans, TextAlign},
    };
    use std::sync::Arc;

    let layer = |icon: Icon| {
        let spans = Arc::new(Spans::new([Span::icon(icon)]));
        let mut style = Style::new(40.0 / Icon::SCALE, Color::WHITE);
        style.line_height = Icon::SCALE;
        Layer {
            texts: vec![TextItem {
                text: spans.text.clone(),
                pos: [0.0; 2],
                size: [40.0; 2],
                style,
                spans: Some(spans),
                clip: Bounds::EVERYTHING,
                align: TextAlign::Left,
                transform: 0,
            }],
            ..Layer::default()
        }
    };
    let layers = Icon::ALL.iter().map(|&icon| layer(icon)).collect();
    let Some(frames) = render_texts(layers, 64, 40) else {
        return;
    };
    // the box of what is drawn, as left, top, right and bottom
    let ink = |data: &[u8]| {
        let lit = (0..40)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .filter(|(x, y)| data[y * 256 + x * 4] > 60);
        lit.fold(None, |seen: Option<[usize; 4]>, (x, y)| {
            let [l, t, r, b] = seen.unwrap_or([x, y, x, y]);
            Some([l.min(x), t.min(y), r.max(x), b.max(y)])
        })
    };
    for (icon, data) in Icon::ALL.iter().zip(&frames) {
        let [_, _, right, _] = ink(data).unwrap_or_else(|| panic!("{icon:?} is empty"));
        assert!(right < 40, "{icon:?} is wider than its box");
        assert_eq!(Icon::from_char(icon.char()), Some(*icon));
    }
    let square = Icon::ALL.iter().position(|&i| i == Icon::Square).unwrap();
    let [left, top, right, bottom] = ink(&frames[square]).unwrap();
    assert!(left.abs_diff(39 - right) <= 1 && top.abs_diff(39 - bottom) <= 1);
}

/// Draws layers as the window would, with nothing kept from the frame before, and returns its pixels, or `None` without a GPU.
fn shown(gpu: &mut Gpu, layers: &[Layer], transforms: &[Transform]) -> Vec<[u8; 4]> {
    // like a window's on most systems, it cannot be read by a shader
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    shown_on(gpu, usage, layers, transforms)
}

fn shown_on(
    gpu: &mut Gpu,
    usage: wgpu::TextureUsages,
    layers: &[Layer],
    transforms: &[Transform],
) -> Vec<[u8; 4]> {
    gpu.forget_backdrops();
    shown_next(gpu, usage, layers, transforms)
}

/// `shown_on` for a frame that can take over what glass saw in the last one.
fn shown_next(
    gpu: &mut Gpu,
    usage: wgpu::TextureUsages,
    layers: &[Layer],
    transforms: &[Transform],
) -> Vec<[u8; 4]> {
    let (device, queue) = gpu.device();
    let size = wgpu::Extent3d {
        width: gpu.config.width,
        height: gpu.config.height,
        depth_or_array_layers: 1,
    };
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: gpu.config.format,
        usage,
        view_formats: &[],
    });
    let row = size.width * 4;
    assert_eq!(row % 256, 0, "copies need rows of 256 bytes");
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * size.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.encode(&target, layers, transforms, &[], true);
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &out,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit([encoder.finish()]);
    out.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = out.slice(..).get_mapped_range().unwrap();
    bytemuck::cast_slice(&bytes).to_vec()
}

#[test]
fn a_backdrop_shows_the_layers_below_it() {
    let Ok(mut gpu) = Gpu::offscreen(64, 64, 1.0) else {
        return;
    };
    let context = Context {
        clip: Bounds::EVERYTHING,
        layer: 0,
        transform: 0,
    };
    let (red, blue) = (Color::rgb(255, 0, 0), Color::rgb(0, 0, 255));
    let place = |mut frame: Frame, x: f32, y: f32, w: f32, h: f32| {
        frame.geometry.pos = Vec2::new(x, y);
        frame.geometry.size = Vec2::new(w, h);
        frame
    };
    let plain = |color| Frame::new(Size::Fill, Size::Fill, color);
    // the left half is red and the right one blue, with glass of 32 by 32 in the middle
    let mut draw = |glass: Frame, transforms: &[Transform], transform: u32| {
        let glass = place(glass, 16.0, 16.0, 32.0, 32.0);
        let mut layers = [Layer::default(), Layer::default()];
        for (x, color) in [(0.0, red), (32.0, blue)] {
            let half = place(plain(color), x, 0.0, 32.0, 64.0);
            layers[0].rects.push(frame_rect(&half, context));
        }
        let above = &mut layers[1];
        above.rects.extend(shadow_rect(&glass, context));
        if let Some(backdrop) = &glass.backdrop {
            let turned = Context {
                transform,
                ..context
            };
            above.backdrops.push(above.rects.len());
            above.rects.push(backdrop_rect(&glass, backdrop, turned));
        }
        above.rects.push(frame_rect(&glass, context));
        let pixels = shown(&mut gpu, &layers, transforms);
        let used = gpu.backdrops.as_ref().is_some_and(|b| b.canvas().is_some());
        assert_eq!(used, glass.backdrop.is_some(), "textures only while used");
        move |x: usize, y: usize| pixels[y * 64 + x]
    };
    let still = [Transform::IDENTITY];
    let clear = Color::TRANSPARENT;
    let (r, b) = ([255, 0, 0, 255], [0, 0, 255, 255]);

    // clear glass changes nothing, and covers its own shadow
    let shadow = |frame: Frame| frame.shadow((0.0, 0.0), 6.0, Color::BLACK);
    let glass = shadow(plain(clear)).backdrop(Backdrop::CLEAR);
    let at = draw(glass, &still, 0);
    assert_eq!(
        [at(18, 32), at(31, 32), at(32, 32), at(46, 32)],
        [r, r, b, b]
    );
    assert!(
        at(14, 32)[0] < 240,
        "the shadow is still outside: {:?}",
        at(14, 32)
    );
    let without = draw(shadow(plain(clear)), &still, 0);
    assert!(without(20, 32)[0] < 60, "and would be inside without it");

    // blur mixes the two near the middle, and leaves what is outside alone
    let at = draw(plain(clear).backdrop(Backdrop::blur(8.0)), &still, 0);
    let mixed = at(31, 32);
    assert!(mixed[0] > 100 && mixed[2] > 100, "{mixed:?}");
    assert!(
        at(17, 32)[0] > 250 && at(17, 32)[2] < 60,
        "{:?}",
        at(17, 32)
    );
    assert_eq!([at(31, 8), at(32, 8)], [r, b]);

    // the color of the frame goes over it
    let green = Color::rgba(0, 255, 0, 128);
    let at = draw(plain(green).backdrop(Backdrop::CLEAR), &still, 0);
    assert!(
        at(20, 32)[0] > 150 && at(20, 32)[1] > 150,
        "{:?}",
        at(20, 32)
    );

    // around its middle, a zoom leaves the line between them where it is, only softer
    let at = draw(plain(clear).backdrop(Backdrop::CLEAR.zoom(2.0)), &still, 0);
    assert_eq!([at(30, 32), at(33, 32)], [r, b]);

    // a round one shows only inside the circle, bent or not, and also when it is turned
    let turned = [
        Transform::IDENTITY,
        Transform::IDENTITY.rotated(Vec2::splat(32.0), 90.0),
    ];
    for transform in [0, 1] {
        let glass = plain(clear).circle().backdrop(Backdrop::CLEAR.bend(1.0));
        let at = draw(glass, &turned, transform);
        assert_eq!([at(17, 17), at(46, 17)], [r, b], "{transform}");
        assert_eq!([at(20, 32), at(43, 32)], [r, b], "{transform}");
    }
}

#[test]
fn the_edge_of_a_backdrop_shows_what_is_further_in() {
    let Ok(mut gpu) = Gpu::offscreen(64, 64, 1.0) else {
        return;
    };
    let context = Context {
        clip: Bounds::EVERYTHING,
        layer: 0,
        transform: 0,
    };
    let place = |color, x: f32, w: f32| {
        let mut frame = Frame::new(Size::Fill, Size::Fill, color);
        frame.geometry.pos = Vec2::new(x, 0.0);
        frame.geometry.size = Vec2::new(w, 64.0);
        frame
    };
    // a white stripe 10 to 20 pixels in from the left edge of the glass
    let mut layers = [Layer::default(), Layer::default()];
    layers[0]
        .rects
        .push(frame_rect(&place(Color::BLACK, 0.0, 64.0), context));
    layers[0]
        .rects
        .push(frame_rect(&place(Color::WHITE, 10.0, 10.0), context));
    let glass = place(Color::TRANSPARENT, 0.0, 64.0);
    for (bend, edge) in [(0.0, 0), (1.0, 0), (0.55, 255)] {
        let backdrop = Backdrop::CLEAR.bend(bend);
        layers[1].rects = vec![backdrop_rect(&glass, &backdrop, context)];
        layers[1].backdrops = vec![0];
        let pixels = shown(&mut gpu, &layers, &[Transform::IDENTITY]);
        // half way down, where only the left edge is near
        let row = &pixels[32 * 64..33 * 64];
        assert_eq!(row[0][0], edge, "{bend}: {row:?}");
        assert_eq!(row[31][0], 0, "flat in the middle");
    }
}

#[test]
fn a_blur_stays_in_place_at_any_window_size() {
    let context = Context {
        clip: Bounds::EVERYTHING,
        layer: 0,
        transform: 0,
    };
    // sizes that are odd, or become so when they are halved
    for height in [64, 95, 1023, 1080] {
        let Ok(mut gpu) = Gpu::offscreen(64, height, 1.0) else {
            return;
        };
        let place = |color, y: f32| {
            let mut frame = Frame::new(Size::Fill, Size::Fill, color);
            frame.geometry.pos = Vec2::new(0.0, y);
            frame.geometry.size = Vec2::new(64.0, height as f32 - y);
            frame
        };
        // white below an edge near the bottom, which is where it would be off the most
        let edge = height as usize - 24;
        for blur in [4.0, 20.0, 32.0] {
            let mut layers = [Layer::default(), Layer::default()];
            for (color, y) in [(Color::BLACK, 0.0), (Color::WHITE, edge as f32)] {
                layers[0].rects.push(frame_rect(&place(color, y), context));
            }
            let glass = place(Color::TRANSPARENT, 0.0);
            layers[1].rects = vec![backdrop_rect(&glass, &Backdrop::blur(blur), context)];
            layers[1].backdrops = vec![0];
            let pixels = shown(&mut gpu, &layers, &[Transform::IDENTITY]);
            // half of the light is 188 in sRGB
            let middle = (0..height as usize).find(|y| pixels[y * 64 + 32][0] >= 188);
            assert!(
                middle.is_some_and(|y| y.abs_diff(edge) <= 1),
                "{height}, {blur}: {middle:?} is not {edge}"
            );
        }
    }
}

#[test]
fn a_backdrop_only_reaches_around_its_glass() {
    let glass = |x: f32, backdrop: Backdrop| {
        let mut frame = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT);
        frame.geometry.pos = Vec2::new(x, 500.0);
        frame.geometry.size = Vec2::new(40.0, 20.0);
        let context = Context {
            clip: Bounds::EVERYTHING,
            layer: 0,
            transform: 0,
        };
        let mut layer = Layer::default();
        layer.rects.push(backdrop_rect(&frame, &backdrop, context));
        layer.backdrops.push(0);
        layer
    };
    let of = |layer| reach(&layer, &[Transform::IDENTITY], 1.0, (1920, 1080));

    let near = of(glass(500.0, Backdrop::blur(16.0))).unwrap();
    assert_eq!((near.levels, near.first), (3, 2));
    assert_eq!(of(glass(500.0, Backdrop::blur(6.0))).unwrap().first, 1);
    assert_eq!(near.areas(), [[450, 450, 590, 570]]);
    // a sharp one reads the window as it is
    assert_eq!(of(glass(500.0, Backdrop::CLEAR)).unwrap().first, 0);
    // kept inside the window, and nothing for one that is far outside
    assert_eq!(
        of(glass(0.0, Backdrop::blur(16.0))).unwrap().areas()[0][0],
        0
    );
    assert_eq!(of(glass(5000.0, Backdrop::blur(16.0))), None);
    // nor for one with no size, or with all of it clipped away
    let mut empty = glass(500.0, Backdrop::blur(16.0));
    empty.rects[0].size = Vec2::new(0.0, 20.0);
    assert_eq!(of(empty), None);
    let mut clipped = glass(500.0, Backdrop::blur(16.0));
    clipped.rects[0].clip = Bounds::new(Vec2::ZERO, Vec2::splat(100.0));
    assert_eq!(of(clipped), None);

    // glass far apart is looked behind apart, up to a limit
    let row = |at: &[f32]| {
        let mut layer = glass(at[0], Backdrop::blur(16.0));
        for &x in &at[1..] {
            layer.rects.extend(glass(x, Backdrop::blur(16.0)).rects);
            layer.backdrops.push(layer.rects.len() - 1);
        }
        of(layer).unwrap()
    };
    assert_eq!(row(&[100.0, 150.0]).areas().len(), 1);
    assert_eq!(row(&[100.0, 900.0]).areas().len(), 2);
    assert_eq!(
        row(&[0.0, 300.0, 600.0, 900.0, 1200.0, 1500.0])
            .areas()
            .len(),
        4
    );
}

#[test]
fn a_small_backdrop_looks_the_same_as_in_a_whole_window_of_it() {
    const WIDTH: usize = 256;
    const HEIGHT: usize = 201;
    let Ok(mut gpu) = Gpu::offscreen(WIDTH as u32, HEIGHT as u32, 1.0) else {
        return;
    };
    let context = Context {
        clip: Bounds::EVERYTHING,
        layer: 0,
        transform: 0,
    };
    let place = |color, x: f32, y: f32, w: f32, h: f32| {
        let mut frame = Frame::new(Size::Fill, Size::Fill, color);
        frame.geometry.pos = Vec2::new(x, y);
        frame.geometry.size = Vec2::new(w, h);
        frame
    };
    // stripes of many colors, so that reading one pixel off shows
    let stripes: Vec<_> = (0..64u8)
        .map(|i| {
            let color = Color::rgb(i.wrapping_mul(67), i.wrapping_mul(29), i.wrapping_mul(131));
            let at = f32::from(i) * 4.0;
            frame_rect(&place(color, at, at / 3.0, 4.0, 201.0), context)
        })
        .collect();
    let turned = [
        Transform::IDENTITY,
        Transform::IDENTITY.rotated(Vec2::new(120.0, 90.0), 30.0),
    ];
    let glass = place(Color::TRANSPARENT, 90.0, 70.0, 60.0, 40.0);
    for (blur, zoom, transform) in [
        (3.0, 1.0, 0),
        (4.0, 1.0, 0),
        (14.0, 0.7, 0),
        (14.0, 1.0, 1),
        (6.0, 1.0, 0),
        (8.0, 1.0, 0),
        (40.0, 2.0, 0),
    ] {
        let mut draw = |whole: bool| {
            let mut layers = [Layer::default(), Layer::default()];
            layers[0].rects = stripes.clone();
            let above = &mut layers[1];
            let backdrop = Backdrop::blur(blur).bend(1.0).zoom(zoom);
            let turned_context = Context {
                transform,
                ..context
            };
            above
                .rects
                .push(backdrop_rect(&glass, &backdrop, turned_context));
            above.backdrops.push(0);
            // sharp specks in two corners, so all of the window is copied and shrunk
            if whole {
                for (x, y) in [(0.0, 0.0), (255.0, 200.0)] {
                    let speck = place(Color::TRANSPARENT, x, y, 1.0, 1.0);
                    above.backdrops.push(above.rects.len());
                    above
                        .rects
                        .push(backdrop_rect(&speck, &Backdrop::CLEAR, context));
                }
            }
            shown(&mut gpu, &layers, &turned)
        };
        let (all, part) = (draw(true), draw(false));
        // the whole window is shrunk by halves, and wide blurs alone by four at once, which rounds
        // to 8 bits once less
        let most = if blur < 8.0 { 0 } else { 2 };
        let off = (WIDTH + 1..WIDTH * HEIGHT - WIDTH - 1)
            .map(|i| (0..4).map(|c| all[i][c].abs_diff(part[i][c])).max())
            .max()
            .flatten();
        assert!(off <= Some(most), "{blur} {zoom} {transform}: {off:?}");
    }
}

#[cfg(feature = "profile")]
#[test]
fn the_gpu_time_of_a_frame_and_its_backdrops_is_recorded() {
    let Ok(mut gpu) = Gpu::offscreen(64, 64, 1.0) else {
        return;
    };
    if gpu.timer.is_none() {
        return;
    }
    let mut glass = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT);
    glass.geometry.size = Vec2::new(32.0, 32.0);
    let context = Context {
        clip: Bounds::EVERYTHING,
        layer: 0,
        transform: 0,
    };
    let mut layers = [Layer::default(), Layer::default()];
    layers[1].rects = vec![backdrop_rect(&glass, &Backdrop::blur(14.0), context)];
    layers[1].backdrops = vec![0];

    let (device, _) = gpu.device();
    // `shown` submits it, then the second frame brings the first one's times back
    shown(&mut gpu, &layers, &[Transform::IDENTITY]);
    gpu.timer.as_mut().unwrap().submitted();
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    gpu.timer.as_mut().unwrap().collect(&device);

    let names: Vec<_> = crate::renderer::profile::recordings()
        .iter()
        .map(|recording| recording.name)
        .collect();
    assert!(names.contains(&"gpu frame"), "{names:?}");
    assert!(names.contains(&"gpu backdrops"), "{names:?}");
}

#[test]
fn a_window_that_can_be_read_looks_the_same_without_a_canvas() {
    let Ok(mut gpu) = Gpu::offscreen(64, 64, 1.0) else {
        return;
    };
    let context = Context {
        clip: Bounds::EVERYTHING,
        layer: 0,
        transform: 0,
    };
    let place = |color, x: f32, y: f32, w: f32, h: f32| {
        let mut frame = Frame::new(Size::Fill, Size::Fill, color);
        frame.geometry.pos = Vec2::new(x, y);
        frame.geometry.size = Vec2::new(w, h);
        frame
    };
    let readable = wgpu::TextureUsages::RENDER_ATTACHMENT | crate::gpu::backdrop::READABLE;
    // sharp glass copies, blurred glass reads it as it is, and glass over glass does it twice
    for blur in [0.0, 6.0, 14.0] {
        let mut layers = [Layer::default(), Layer::default(), Layer::default()];
        let half = place(Color::rgb(255, 0, 0), 0.0, 0.0, 30.0, 64.0);
        layers[0].rects.push(frame_rect(&half, context));
        for (at, x) in [(1, 8.0), (2, 20.0)] {
            let glass = place(Color::TRANSPARENT, x, 16.0, 32.0, 32.0);
            let backdrop = Backdrop::blur(blur).bend(1.0);
            layers[at]
                .rects
                .push(backdrop_rect(&glass, &backdrop, context));
            layers[at].backdrops.push(0);
        }
        let own = shown(&mut gpu, &layers, &[Transform::IDENTITY]);
        assert!(gpu.backdrops.as_ref().unwrap().canvas().is_some());
        let direct = shown_on(&mut gpu, readable, &layers, &[Transform::IDENTITY]);
        assert!(gpu.backdrops.as_ref().unwrap().canvas().is_none());
        assert!(own == direct, "{blur}");
    }
}

#[test]
fn a_round_clip_cuts_what_is_inside_and_shows_what_is_behind() {
    use crate::raw_elements::{frame::Texture, text::RawText};

    let draw = |build: &dyn Fn(&mut crate::Ui)| {
        let mut tree = RenderTree::new();
        tree.gpu = Some(Gpu::offscreen(64, 64, 1.0).ok()?);
        tree.window.physical = [64, 64];
        let mut ui = tree.ui();
        let blue = Color::rgb(0, 0, 255);
        let back = ui.frame(Frame::new(Size::Fill, Size::Fill, blue));
        ui.child_of(back, |ui| build(ui));
        tree.prepare();
        let scene = &tree.scene;
        Some(shown(tree.gpu.as_mut()?, &scene.layers, &scene.transforms))
    };
    let panel = |color, turn| {
        let side = Size::Px(48.0);
        let panel = Frame::new(side, side, color).corners(20, 0, 6, 12);
        panel.at((8.0, 8.0)).rotation(turn)
    };
    let big = |color| {
        let side = Size::Px(128.0);
        Frame::new(side, side, color).at((-40.0, -40.0))
    };
    let fill: [(&str, &dyn Fn(&mut crate::Ui)); 6] = [
        ("rect", &|ui| {
            ui.frame(big(Color::WHITE).radius(9).border(5.0, Color::WHITE));
        }),
        ("rotated", &|ui| {
            ui.frame(big(Color::WHITE).rotation(45.0));
        }),
        ("image", &|ui| {
            let mut frame = big(Color::TRANSPARENT);
            frame.texture = Texture::new(vec![255; 4].into(), 1, 1).map(Box::new);
            ui.frame(frame);
        }),
        ("text", &|ui| {
            let (w, h) = (Size::Px(200.0), Size::Px(100.0));
            let mut text = RawText::new(String::new(), w, h, 70.0, Color::WHITE);
            let blank = crate::utils::Span::new(" ".repeat(20));
            text.set_spans([blank.background(Color::WHITE)]);
            text.style.wrap = crate::utils::Wrap::None;
            // its own edges are not smooth, so they are outside
            ui.text(text.at((-10.0, -10.0)));
        }),
        ("letters", &|ui| {
            let (w, h) = (Size::Px(60.0), Size::Px(60.0));
            let words = "MMMMMMMM ".repeat(9);
            ui.text(RawText::new(words, w, h, 14.0, Color::WHITE));
        }),
        ("nested", &|ui| {
            let own = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT);
            let own = ui.frame(own.corners(4, 0, 4, 4).round_clip(true));
            ui.child_of(own, |ui| {
                ui.frame(big(Color::WHITE));
            });
        }),
    ];
    for turn in [0.0, 90.0, 30.0] {
        let Some(plain) = draw(&|ui| {
            ui.frame(panel(Color::WHITE, turn));
        }) else {
            return;
        };
        for (name, fill) in fill {
            let clipped = |round: bool| {
                draw(&|ui| {
                    let own = panel(Color::TRANSPARENT, turn).clip(true);
                    let own = ui.frame(own.round_clip(round));
                    ui.child_of(own, |ui| fill(ui));
                })
                .unwrap()
            };
            if turn == 0.0 && name == "rect" {
                assert_eq!(clipped(false)[8 * 64 + 8], [255; 4], "square unless asked");
            }
            let square = clipped(false);
            for (at, (a, b)) in clipped(true).iter().zip(&plain).enumerate() {
                // letters are not white all over, so inside they are as without the round clip, and
                // the straight sides of a square clip are not smooth
                let b = match (name, b[0]) {
                    ("letters", 255) => &square[at],
                    ("letters", 1..) => continue,
                    _ => b,
                };
                // both the inner and the outer one fade the pixels of an edge they share
                let limit = match (name, turn) {
                    ("nested", 30.0) => 40,
                    (_, 30.0) => 8,
                    _ => 3,
                };
                let near = a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= limit);
                let (x, y) = (at % 64, at / 64);
                assert!(near, "{name}, {turn}: {x}, {y}: {a:?} {b:?}");
            }
        }
    }
}

#[test]
fn glass_keeps_what_it_saw_until_something_below_it_changes() {
    use crate::gpu::backdrop::Below;

    let Ok(mut gpu) = Gpu::offscreen(64, 64, 1.0) else {
        return;
    };
    let place = |color, x: f32, w: f32, transform: u32| {
        let mut frame = Frame::new(Size::Fill, Size::Fill, color);
        frame.geometry.pos = Vec2::new(x, 8.0);
        frame.geometry.size = Vec2::new(w, 48.0);
        let context = Context {
            clip: Bounds::EVERYTHING,
            layer: 0,
            transform,
        };
        (frame, context)
    };
    let turned = |degrees| {
        let turned = Transform::IDENTITY.rotated(Vec2::splat(32.0), degrees);
        [Transform::IDENTITY, turned]
    };
    // red, glass over a part of it, glass over that, and a turned mark on top
    let scene = |red: f32, lower: f32, mark: f32| {
        let mut layers: [Layer; 4] = std::array::from_fn(|_| Layer::default());
        let (frame, context) = place(Color::rgb(255, 0, 0), 0.0, red, 0);
        layers[0].rects.push(frame_rect(&frame, context));
        for (at, x, w) in [(1, 8.0, lower), (2, 30.0, 26.0)] {
            let (frame, context) = place(Color::rgba(0, 0, 255, 60), x, w, 0);
            let backdrop = Backdrop::blur(10.0).bend(0.5);
            layers[at].backdrops.push(0);
            layers[at].rects = vec![
                backdrop_rect(&frame, &backdrop, context),
                frame_rect(&frame, context),
            ];
        }
        let (frame, context) = place(Color::WHITE, 28.0, mark, 1);
        layers[3].rects.push(frame_rect(&frame, context));
        layers
    };
    let window = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    let readable = wgpu::TextureUsages::RENDER_ATTACHMENT | crate::gpu::backdrop::READABLE;

    // each frame after the last one: what of the two is looked at again
    let frames = [
        ("first", scene(30.0, 30.0, 4.0), 0.0, [true, true]),
        ("the same", scene(30.0, 30.0, 4.0), 0.0, [false, false]),
        ("only above", scene(30.0, 30.0, 9.0), 40.0, [false, false]),
        ("smaller glass", scene(30.0, 20.0, 9.0), 40.0, [false, true]),
        ("below both", scene(12.0, 20.0, 9.0), 40.0, [true, true]),
        ("wider glass", scene(12.0, 50.0, 9.0), 40.0, [false, true]),
    ];
    for usage in [window, readable] {
        gpu.forget_backdrops();
        for (name, layers, degrees, looks) in &frames {
            let transforms = turned(*degrees);
            if let Some(backdrops) = &gpu.backdrops
                && *name != "first"
            {
                for (n, at) in [(0, 1), (1, 2)] {
                    let reach = reach(&layers[at], &transforms, 1.0, (64, 64)).unwrap();
                    let below = Below {
                        layers: &layers[..at],
                        transforms: &transforms,
                        stops: &[],
                    };
                    assert_eq!(!backdrops.holds(n, &reach, below), looks[n], "{name}, {n}");
                }
            }
            let kept = shown_next(&mut gpu, usage, layers, &transforms);
            let mut fresh = Gpu::offscreen(64, 64, 1.0).unwrap();
            let fresh = shown_on(&mut fresh, usage, layers, &transforms);
            assert!(kept == fresh, "{name}");
        }

        // what is under all of it, and the lower glass going, which moves the upper one up
        let mut layers = scene(12.0, 50.0, 9.0);
        let transforms = turned(40.0);
        let green = Some(Color::rgb(0, 255, 0));
        gpu.set_clear(green);
        for name in ["another background", "lower glass gone"] {
            let kept = shown_next(&mut gpu, usage, &layers, &transforms);
            let mut fresh = Gpu::offscreen(64, 64, 1.0).unwrap();
            fresh.set_clear(green);
            let fresh = shown_on(&mut fresh, usage, &layers, &transforms);
            assert!(kept == fresh, "{name}");
            layers[1].clear();
        }
        gpu.set_clear(None);
    }
}

#[test]
fn glass_does_not_keep_an_image_that_can_change() {
    let Ok(mut gpu) = Gpu::offscreen(64, 64, 1.0) else {
        return;
    };
    let (device, queue) = gpu.device();
    let source = texture(
        &device,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    let fill = |color: [u8; 4]| {
        queue.write_texture(
            source.as_image_copy(),
            &color.repeat(4),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(8),
                rows_per_image: None,
            },
            source.size(),
        );
    };
    let own = gpu.load_gpu_image_in_place(source.clone(), 2, 2).unwrap();
    let mut layers = [Layer::default(), Layer::default()];
    layers[0].images.push(ImageItem {
        id: own.id.0,
        pos: [0.0; 2],
        size: [64.0; 2],
        radius: Corners::ZERO,
        clip: Bounds::EVERYTHING,
        transform: 0,
        source: [0.0, 0.0, 2.0, 2.0],
        tint: Color::WHITE,
        pixelated: true,
    });
    let mut glass = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT);
    glass.geometry.size = Vec2::splat(64.0);
    let context = Context {
        clip: Bounds::EVERYTHING,
        layer: 0,
        transform: 0,
    };
    layers[1].rects = vec![backdrop_rect(&glass, &Backdrop::blur(14.0), context)];
    layers[1].backdrops = vec![0];
    let window = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    for color in [[255, 0, 0, 255], [0, 255, 0, 255]] {
        fill(color);
        let pixels = shown_next(&mut gpu, window, &layers, &[Transform::IDENTITY]);
        assert_eq!(pixels[32 * 64 + 32], color);
    }
}

/// How long a frame with glass takes to record, and `finish` for the driver to get it. Run with
/// `cargo test -p yoru-core bench_glass -- --ignored --nocapture`.
#[test]
#[ignore]
fn bench_glass() {
    use std::time::{Duration, Instant};

    let Ok(mut gpu) = Gpu::offscreen(1080, 900, 1.0) else {
        return;
    };
    let context = Context {
        clip: Bounds::EVERYTHING,
        layer: 0,
        transform: 0,
    };
    let place = |color, x: f32, y: f32, w: f32, h: f32| {
        let mut frame = Frame::new(Size::Fill, Size::Fill, color);
        frame.geometry.pos = Vec2::new(x, y);
        frame.geometry.size = Vec2::new(w, h);
        frame
    };
    // some circles, 20 glass widgets over them, and what is on those
    let scene = |moved: f32, pressed: u8| {
        let mut layers: [Layer; 5] = std::array::from_fn(|_| Layer::default());
        for i in 0..5 {
            let circle = place(
                Color::hex(0x4C8DFF),
                i as f32 * 200.0 + moved,
                100.0,
                280.0,
                280.0,
            );
            layers[0].rects.push(frame_rect(&circle.circle(), context));
        }
        for i in 0..20 {
            let (x, y) = ((i % 4) as f32 * 260.0, (i / 4) as f32 * 170.0);
            let glass = place(Color::rgba(pressed, 20, 30, 70), x, y, 240.0, 150.0)
                .radius(16)
                .shadow((0.0, 4.0), 12.0, Color::BLACK);
            let own = &mut layers[2];
            own.rects.extend(shadow_rect(&glass, context));
            own.backdrops.push(own.rects.len());
            own.rects.push(backdrop_rect(
                &glass,
                &Backdrop::blur(14.0).bend(0.8),
                context,
            ));
            own.rects.push(frame_rect(&glass, context));
            let mark = place(Color::WHITE, x + 20.0, y + 20.0, 40.0, 20.0);
            layers[4].rects.push(frame_rect(&mark, context));
        }
        layers
    };
    let (device, queue) = gpu.device();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 1080,
            height: 900,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: gpu.config.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | crate::gpu::backdrop::READABLE,
        view_formats: &[],
    });
    for (name, moves) in [("still below", false), ("moving below", true)] {
        let (mut encode, mut finish) = (Duration::ZERO, Duration::ZERO);
        const FRAMES: u32 = 500;
        for frame in 0..FRAMES + 50 {
            let moved = if moves { frame as f32 * 0.5 } else { 0.0 };
            let layers = scene(moved, frame as u8);
            let start = Instant::now();
            let encoder = gpu.encode(&target, &layers, &[Transform::IDENTITY], &[], true);
            let recorded = Instant::now();
            let commands = encoder.finish();
            let done = Instant::now();
            queue.submit([commands]);
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            if frame >= 50 {
                encode += recorded - start;
                finish += done - recorded;
            }
        }
        println!(
            "{name}: encode {:.1} us, finish {:.1} us",
            encode.as_secs_f64() * 1e6 / f64::from(FRAMES),
            finish.as_secs_f64() * 1e6 / f64::from(FRAMES)
        );
    }
}

#[test]
fn only_a_see_through_window_keeps_the_alpha_of_its_background() {
    use crate::gpu::{CLEAR, clear_color};
    let half = Some(crate::utils::Color::rgba(255, 255, 255, 0));
    assert_eq!(clear_color(half, false).a, 1.0);
    assert_eq!(clear_color(half, true), wgpu::Color::TRANSPARENT);
    assert_eq!(clear_color(None, true), wgpu::Color::TRANSPARENT);
    assert_eq!(clear_color(None, false), CLEAR);
}
