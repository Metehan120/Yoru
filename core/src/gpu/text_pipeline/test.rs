use cosmic_text::FontSystem;

use super::layout::layout_text;
use crate::{
    raw_elements::text::Style,
    utils::{Color, Font, TextAlign, Weight},
};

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

    let item = |text: &str, align: TextAlign, height: f32, max_lines: u16| TextItem {
        text: Arc::new(text.into()),
        pos: [0.0, 0.0],
        size: [120.0, height],
        style: Style {
            max_lines,
            ..Style::new(14.0, Color::hex(0xFFFFFF))
        },
        spans: None,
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
    // a box with room for everything, one that shows two lines, and a limit of two lines
    for (align, height, max_lines) in [
        (TextAlign::Left, 400.0, 0),
        (TextAlign::Center, 400.0, 0),
        (TextAlign::Left, 36.0, 0),
        (TextAlign::Left, 400.0, 2),
    ] {
        let first = item(steps[0], align, height, max_lines);
        let mut buffer = shape(&mut fonts, &first, Font::Default);
        for step in &steps[1..] {
            let next = item(step, align, height, max_lines);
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
        style: Style {
            font,
            weight: if bold { Weight::BOLD } else { Weight::NORMAL },
            ..Style::new(13.0, Color::hex(0xFFFFFF))
        },
        spans: None,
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

/// A text shaped in a box, with its style changed by `with`.
fn shaped(
    text: &str,
    size: [f32; 2],
    align: TextAlign,
    spans: Option<Vec<crate::utils::Span>>,
    with: impl FnOnce(&mut Style),
) -> cosmic_text::Buffer {
    use super::{TextItem, layout::shape};
    use crate::utils::{Bounds, Spans};
    use std::sync::Arc;

    let mut style = Style::new(14.0, Color::hex(0xFFFFFF));
    with(&mut style);
    let spans = spans.map(|spans| Arc::new(Spans::new(spans)));
    let item = TextItem {
        text: spans
            .as_ref()
            .map_or_else(|| Arc::new(text.into()), |s| s.text.clone()),
        pos: [0.0, 0.0],
        size,
        style,
        spans,
        clip: Bounds::EVERYTHING,
        align,
        transform: 0,
    };
    let mut fonts = FontSystem::new();
    shape(&mut fonts, &item, Font::Default)
}

const LONG: &str = "the quick brown fox jumps over the lazy dog again and again";

#[test]
fn line_height_spacing_and_weight_reach_the_shaping() {
    let plain = shaped("wide", [500.0, 100.0], TextAlign::Left, None, |_| {});
    let styled = shaped("wide", [500.0, 100.0], TextAlign::Left, None, |s| {
        s.line_height = 2.0;
        s.letter_spacing = 3.0;
        s.weight = Weight::SEMIBOLD;
    });
    let (plain, styled) = (
        plain.layout_runs().next().unwrap(),
        styled.layout_runs().next().unwrap(),
    );
    assert_eq!(styled.line_height, 28.0);
    // three pixels after each of the four letters
    assert!(
        (styled.line_w - plain.line_w - 12.0).abs() < 2.0,
        "{} {}",
        plain.line_w,
        styled.line_w
    );
    assert!(styled.glyphs.iter().all(|g| g.font_weight.0 == 600));
}

#[test]
fn wrapping_follows_the_style() {
    let lines = |wrap| {
        shaped(LONG, [100.0, 500.0], TextAlign::Left, None, |s| {
            s.wrap = wrap
        })
        .layout_runs()
        .count()
    };
    use crate::utils::Wrap;
    assert_eq!(lines(Wrap::None), 1);
    let (words, glyphs) = (lines(Wrap::Word), lines(Wrap::Glyph));
    assert!(
        words > 1 && glyphs > 1 && glyphs <= words,
        "{words} {glyphs}"
    );
}

#[test]
fn max_lines_and_ellipsis_cut_with_an_ellipsis() {
    let dots = shaped("…", [100.0, 60.0], TextAlign::Left, None, |_| {});
    let dots = dots.layout_runs().next().unwrap().glyphs[0].glyph_id;
    // the lines drawn, and whether the last ends in an ellipsis
    let cut = |text: &str, height: f32, limit: usize, with: fn(&mut Style)| {
        let buffer = shaped(text, [100.0, height], TextAlign::Left, None, with);
        let runs: Vec<_> = buffer.layout_runs().take(limit).collect();
        let last = runs.last().unwrap().glyphs.last().unwrap().glyph_id;
        (runs.len(), last == dots)
    };
    assert_eq!(cut(LONG, 500.0, 2, |s| s.max_lines = 2), (2, true));
    // three lines of 17.5 pixels fit in 60
    assert_eq!(cut(LONG, 60.0, 3, |s| s.ellipsis = true), (3, true));
    assert_eq!(cut("fits", 60.0, 2, |s| s.max_lines = 2), (1, false));
    // the limit is for the whole text, not each paragraph
    let two = format!("first\n{LONG}");
    assert_eq!(cut(&two, 500.0, 2, |s| s.max_lines = 2), (2, true));
}

#[test]
fn justified_lines_reach_the_right_edge_but_the_last() {
    let buffer = shaped(LONG, [150.0, 500.0], TextAlign::Justify, None, |_| {});
    let rights: Vec<f32> = buffer
        .layout_runs()
        .map(|run| run.glyphs.iter().map(|g| g.x + g.w).fold(0.0, f32::max))
        .collect();
    let (last, full) = rights.split_last().unwrap();
    assert!(full.iter().all(|&r| r > 140.0), "{rights:?}");
    assert!(*last < 140.0, "{rights:?}");
}

#[test]
fn spans_carry_size_decorations_and_their_index() {
    use crate::utils::Span;
    let buffer = shaped(
        "",
        [500.0, 100.0],
        TextAlign::Left,
        Some(vec![
            Span::new("plain "),
            Span::new("big").font_size(28.0).underline(),
            Span::new(" gone")
                .strikethrough()
                .background(Color::hex(0x333333)),
        ]),
        |_| {},
    );
    let run = buffer.layout_runs().next().unwrap();
    let sizes: Vec<(usize, f32)> = run
        .glyphs
        .iter()
        .map(|g| (g.metadata, g.font_size))
        .collect();
    assert!(
        sizes
            .iter()
            .all(|&(span, size)| (span == 2) == (size == 28.0)),
        "{sizes:?}"
    );
    assert_eq!(sizes.first().map(|s| s.0), Some(1));
    assert_eq!(sizes.last().map(|s| s.0), Some(3));
    let lines: Vec<(bool, bool)> = run
        .decorations
        .iter()
        .map(|d| {
            let d = &d.data.text_decoration;
            (
                d.underline != cosmic_text::UnderlineStyle::None,
                d.strikethrough,
            )
        })
        .collect();
    assert_eq!(lines, [(true, false), (false, true)]);
}

#[test]
fn a_font_size_or_line_height_of_zero_is_shaped_without_a_panic() {
    for size in [0.0, -1.0, f32::NAN] {
        shaped(LONG, [100.0, 500.0], TextAlign::Left, None, |s| {
            s.font_size = size;
            s.letter_spacing = 1.0;
        });
    }
    shaped(LONG, [100.0, 500.0], TextAlign::Left, None, |s| {
        s.line_height = 0.0
    });
}
