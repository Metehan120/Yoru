use cosmic_text::FontSystem;

use super::layout::layout_text;
use crate::utils::{Font, TextAlign};

#[test]
fn offsets_hold_after_any_line_break() {
    let mut fonts = FontSystem::new();
    for text in ["ab\r▋▋▋ x", "a\r\n▋▋\n\n▋\r", "▋\n\r▋▋"] {
        let layout = layout_text(
            &mut fonts,
            text,
            14.0,
            500.0,
            TextAlign::Left,
            Font::Monospace.into(),
            Font::Default,
        );
        for line in &layout.lines {
            let inside = line.xs.iter().all(|x| text.is_char_boundary(x.0));
            assert!(inside, "{text:?} {:?}", line.xs);
        }
        let ends: Vec<usize> = layout.lines.iter().map(|l| l.end).collect();
        assert!(ends.is_sorted_by(|a, b| a < b), "{text:?} {ends:?}");
        assert_eq!(ends.last(), Some(&text.len()), "{text:?}");
    }
}

#[test]
fn a_reused_buffer_shapes_like_a_new_one() {
    use super::{
        TextItem,
        layout::{reshape, shape},
    };
    use crate::utils::Bounds;
    use std::sync::Arc;

    let item = |text: &str, align: TextAlign, height: f32| TextItem {
        text: Arc::new(text.into()),
        pos: [0.0, 0.0],
        size: [120.0, height],
        font_size: 14.0,
        font: Font::Default,
        bold: false,
        italic: false,
        spans: None,
        color: [1.0; 4],
        clip: Bounds::EVERYTHING,
        align,
        transform: 0,
    };
    // the lines, and every glyph with where it is
    let glyphs = |buffer: &cosmic_text::Buffer| {
        buffer
            .layout_runs()
            .map(|run| {
                let glyphs: Vec<_> = run
                    .glyphs
                    .iter()
                    .map(|g| (g.glyph_id, g.x.to_bits(), g.w.to_bits()))
                    .collect();
                (
                    run.line_i,
                    run.line_y.to_bits(),
                    run.text.to_string(),
                    glyphs,
                )
            })
            .collect::<Vec<_>>()
    };

    let mut fonts = FontSystem::new();
    let steps = [
        "one\ntwo\nthree",
        "one\ntwo!\nthree",
        "zero\none\ntwo!\nthree",
        "zero\none\nthree",
        "zero\none\nthree\n",
        "a line long enough that it wraps in the box, more than once, twice",
        "a line long enough that it wraps in the box\r\nand more",
        "",
        "\n\n",
        "x",
    ];
    // a box with room for everything, and one that shows two lines
    for (align, height) in [
        (TextAlign::Left, 400.0),
        (TextAlign::Center, 400.0),
        (TextAlign::Left, 36.0),
    ] {
        let mut buffer = shape(&mut fonts, &item(steps[0], align, height), Font::Default);
        for step in &steps[1..] {
            let next = item(step, align, height);
            reshape(&mut fonts, &mut buffer, &next, Font::Default);
            let fresh = shape(&mut fonts, &next, Font::Default);
            assert_eq!(glyphs(&buffer), glyphs(&fresh), "{step:?}");
            assert_eq!(buffer.lines.len(), fresh.lines.len(), "{step:?}");
        }
    }
}

/// `cargo test --profile perf_test --lib bench_text -- --ignored --nocapture`
#[test]
#[ignore]
fn bench_text() {
    use super::{TextItem, TextPipeline};
    use crate::{
        gpu::Layer,
        utils::{Bounds, Vec2},
    };
    use std::{sync::Arc, time::Instant};

    let instance = wgpu::Instance::default();
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let screen = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    let item = |text: String, y: f32, size: [f32; 2], font: Font, bold: bool| TextItem {
        text: Arc::new(text),
        pos: [10.0, y],
        size,
        font_size: 13.0,
        font,
        bold,
        italic: false,
        spans: None,
        color: [1.0; 4],
        clip: Bounds::new(Vec2::ZERO, Vec2::new(1920.0, 1080.0)),
        align: TextAlign::Left,
        transform: 0,
    };
    let frame = |text: &mut TextPipeline, items: Vec<TextItem>| {
        let layers = vec![Layer {
            texts: items,
            ..Default::default()
        }];
        let t = Instant::now();
        text.prepare(&device, &queue, 1920, 1080, 1.0, &layers);
        t.elapsed()
    };

    let t = Instant::now();
    let mut text = TextPipeline::new(&device, wgpu::TextureFormat::Bgra8UnormSrgb, &screen);
    eprintln!("new pipeline                     {:>10.3?}", t.elapsed());
    let first = frame(
        &mut text,
        (0..40)
            .map(|i| {
                item(
                    format!("Label {i}"),
                    i as f32 * 20.0,
                    [300.0, 20.0],
                    Font::Default,
                    i % 4 == 0,
                )
            })
            .collect(),
    );
    eprintln!("first frame, 40 labels, bold too {first:>10.3?}");
    let bold = frame(
        &mut text,
        vec![item(
            "Your turn".into(),
            0.0,
            [300.0, 20.0],
            Font::Default,
            true,
        )],
    );
    eprintln!("first bold text after that       {bold:>10.3?}");

    // 10k one-line texts that all change every frame
    let rows = |n: usize| {
        (0..10_000)
            .map(|i| {
                item(
                    format!("row {i} frame {n}"),
                    i as f32 * 0.1,
                    [300.0, 20.0],
                    Font::Default,
                    false,
                )
            })
            .collect::<Vec<_>>()
    };
    frame(&mut text, rows(0));
    let runs = 10;
    let total: std::time::Duration = (1..=runs).map(|n| frame(&mut text, rows(n))).sum();
    eprintln!(
        "10k changing rows, per frame     {:>10.3?}",
        total / runs as u32
    );

    let file = std::fs::read_to_string("src/ui.rs").unwrap();
    for (name, size) in [
        ("window-sized box", [1800.0, 1000.0]),
        ("box as tall as the file", [1800.0, 40_000.0]),
    ] {
        let mono = |s: &str| vec![item(s.into(), 0.0, size, Font::Monospace, false)];
        frame(&mut text, mono(&file));
        let mut typed = file.clone();
        typed.insert(500, 'x');
        let one = frame(&mut text, mono(&typed));
        let mut entered = typed.clone();
        entered.insert(400, '\n');
        let enter = frame(&mut text, mono(&entered));
        eprintln!("ui.rs, {name:<24} char typed {one:>10.3?}, enter {enter:>10.3?}");
    }
}
