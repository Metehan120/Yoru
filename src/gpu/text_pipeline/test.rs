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
