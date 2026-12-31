use cosmic_text::FontSystem;

use super::layout::layout_text;
use crate::{
    raw_elements::text::{RawText, Style},
    utils::{Color, Font, Size, TextAlign, Weight},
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
    let cut = item(
        "a line long enough that it wraps in the box, more than once, twice",
        TextAlign::Left,
        400.0,
        2,
    );
    let whole = shape(&mut fonts, &cut, Font::Default).lines[0]
        .text()
        .to_string();
    assert!(whole.ends_with('…'));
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
        "a line long enough that it wraps in the box, more than once, twice",
        // what that one was cut to, which now is the whole text
        &whole,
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
            let cut = |buffer: &cosmic_text::Buffer| buffer.lines[0].metadata();
            assert_eq!(cut(&buffer), cut(&fresh), "{step:?}");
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
    let globals = crate::gpu::pipeline::Globals::new(&device);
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
    let mut text = TextPipeline::new(&device, wgpu::TextureFormat::Bgra8UnormSrgb, &globals);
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

/// The lines drawn, as text.
fn drawn(buffer: &cosmic_text::Buffer) -> Vec<String> {
    let line = |run: cosmic_text::LayoutRun| {
        let from = run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
        let to = run.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
        run.text[from..to].to_string()
    };
    buffer.layout_runs().map(line).collect()
}

#[test]
fn a_cut_text_ends_neatly() {
    use crate::utils::Wrap;
    let cut = |text: &str, lines: u16, wrap: Wrap| {
        let buffer = shaped(text, [100.0, 500.0], TextAlign::Left, None, |s| {
            s.max_lines = lines;
            s.wrap = wrap;
        });
        assert!(buffer.layout_runs().all(|run| run.line_w <= 100.1));
        drawn(&buffer)
    };
    // a line does not start with the space it wrapped at, nor is there one before the ellipsis
    for lines in 1..4 {
        let cut = cut(LONG, lines, Wrap::Word);
        assert_eq!(cut.len(), lines as usize);
        assert!(cut.iter().all(|line| !line.starts_with(' ')), "{cut:?}");
        let last = cut.last().unwrap();
        assert!(last.ends_with('…') && !last.ends_with(" …"), "{cut:?}");
    }
    // what comes after the limit can be another paragraph, but an empty one is nothing to miss
    assert_eq!(cut("a\nb\nc", 2, Wrap::Word), ["a", "b…"]);
    assert_eq!(cut("a\n\nc", 2, Wrap::Word), ["a", "…"]);
    assert_eq!(cut("a\nb\n\n", 2, Wrap::Word), ["a", "b"]);
    // without wrapping, each paragraph that is too wide is cut
    let wide = cut(&format!("{LONG}\nshort\n{LONG}"), 3, Wrap::None);
    assert!(wide[0].ends_with('…') && wide[1] == "short" && wide[2] == wide[0]);
    // a family is one grapheme, and is not cut in two
    let family = "👨‍👩‍👧‍👦";
    let families = cut(&family.repeat(20), 1, Wrap::Word);
    let kept = families[0].strip_suffix('…').unwrap();
    assert!(!kept.is_empty() && kept.replace(family, "").is_empty());
}

#[test]
fn an_ellipsis_looks_like_the_letter_before_it() {
    use crate::utils::Span;
    let spans = vec![Span::new("Big ").font_size(28.0), Span::new(LONG)];
    let buffer = shaped("", [100.0, 500.0], TextAlign::Left, Some(spans), |s| {
        s.max_lines = 2
    });
    let run = buffer.layout_runs().last().unwrap();
    let last = run.glyphs.last().unwrap();
    assert_eq!((last.font_size, last.metadata), (14.0, 2));
}

#[test]
fn a_box_too_narrow_for_an_ellipsis_is_no_problem() {
    for width in [0.0, 1.0, 5.0, 12.0] {
        for lines in 1..3 {
            let buffer = shaped(LONG, [width, 500.0], TextAlign::Left, None, |s| {
                s.max_lines = lines
            });
            assert!(buffer.layout_runs().count() <= lines as usize);
        }
    }
}

#[test]
fn positions_in_a_cut_text_stay_inside_of_it() {
    use super::layout::lines_of;
    use crate::utils::Wrap;
    let hebrew = "שלום עולם זה טקסט ארוך מאוד שלא נכנס בשורה אחת";
    for text in [
        LONG.to_string(),
        hebrew.to_string(),
        format!("é\r\n{LONG}"),
        // several cut paragraphs, so those after one have to be found
        format!("{LONG}\n{hebrew}\r\nend"),
    ] {
        for wrap in [Wrap::Word, Wrap::None] {
            let buffer = shaped(&text, [100.0, 500.0], TextAlign::Left, None, |s| {
                s.max_lines = 3;
                s.wrap = wrap;
            });
            let layout = lines_of(&buffer, &text, 100.0, TextAlign::Left);
            for (line, drawn) in layout.lines.iter().zip(drawn(&buffer)) {
                assert!(line.xs.iter().all(|x| text.is_char_boundary(x.0)));
                assert_eq!(&text[line.start..line.end], drawn.trim_end_matches('…'));
            }
        }
    }
}

#[test]
fn the_size_of_a_text_is_that_of_its_layout() {
    use super::TextPipeline;
    let Ok(gpu) = crate::gpu::Gpu::offscreen(64, 64, 1.0) else {
        return;
    };
    let (device, _) = gpu.device();
    let globals = crate::gpu::pipeline::Globals::new(&device);
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut pipeline = TextPipeline::new(&device, format, &globals);
    for text in [
        "",
        "one line",
        "ends in spaces   ",
        "two\nlines, the second longer",
        "\n\n",
        "שלום עולם",
        "mixed שלום text",
        "e\u{301}\u{301} 👨‍👩‍👧 fi",
        "a line long enough that it wraps in a narrow box, more than once",
    ] {
        for (width, align) in [
            (f32::MAX, TextAlign::Left),
            (120.0, TextAlign::Left),
            (120.0, TextAlign::Center),
            (120.0, TextAlign::Right),
            (120.0, TextAlign::Justify),
        ] {
            let item = crate::gpu::TextItem {
                size: [width, f32::MAX],
                align,
                ..RawText::new(text.into(), Size::Auto, Size::Auto, 15.0, Color::WHITE).to_item()
            };
            let layout = pipeline.layout_of(&item);
            let size = pipeline.size_of(&item);
            let expected = [layout.width(), layout.height()];
            assert_eq!(size, expected, "{text:?} {align:?} in {width}");
        }
    }
}

#[test]
fn a_layout_is_worked_out_again_only_when_something_changed() {
    let mut fonts = cosmic_text::FontSystem::new();
    let mut last = None;
    let mut lines = |text: &str, width: f32, empty: bool| {
        let layout = super::layout::layout_again(
            &mut last,
            &mut fonts,
            text,
            14.0,
            width,
            TextAlign::Left,
            crate::utils::Font::Default.into(),
            crate::utils::Font::Default,
        );
        // what is kept is emptied, to tell it from a new one
        if empty {
            last.as_mut().unwrap().forget_lines();
        }
        layout.lines.len()
    };

    assert_eq!(lines("one", 500.0, true), 1);
    assert_eq!(lines("one", 500.0, false), 0);
    assert_eq!(lines("two", 500.0, true), 1);
    assert_eq!(lines("two", 400.0, false), 1);
}
