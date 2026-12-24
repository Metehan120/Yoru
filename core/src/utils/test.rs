use super::{Area, Bounds, Color, Vec2};

#[test]
fn vec2_operators_are_component_wise() {
    let (a, b) = (Vec2::new(6.0, 8.0), Vec2::new(2.0, 4.0));
    assert_eq!(a + b, Vec2::new(8.0, 12.0));
    assert_eq!(a - b, Vec2::new(4.0, 4.0));
    assert_eq!(a * b, Vec2::new(12.0, 32.0));
    assert_eq!(a / b, Vec2::new(3.0, 2.0));
    assert_eq!(a * 2.0, 2.0 * a);
    assert_eq!(a / 2.0, Vec2::new(3.0, 4.0));
    assert_eq!(-a, Vec2::new(-6.0, -8.0));

    let mut c = a;
    c += b;
    c -= 1.0;
    c *= 2.0;
    c /= b;
    assert_eq!(c, Vec2::new(7.0, 5.5));
}

#[test]
fn area_geometry() {
    let area = Area::from([10.0, 20.0, 30.0, 40.0]);
    assert_eq!(area.center(), Vec2::new(25.0, 40.0));
    assert_eq!(area.expand(5.0), Area::from([5.0, 15.0, 40.0, 50.0]));
    let moved = area.translate(Vec2::new(20.0, -10.0));
    assert_eq!(area.union(moved), Area::from([10.0, 10.0, 50.0, 50.0]));
}

#[test]
fn bounds_clip_and_hit() {
    let a = Area::from([0.0, 0.0, 10.0, 10.0]).bounds();
    let b = Area::from([5.0, 5.0, 10.0, 10.0]).bounds();
    assert_eq!(
        a.intersect(b),
        Bounds::new(Vec2::splat(5.0), Vec2::splat(10.0))
    );
    assert!(a.overlaps(b));
    assert!(a.contains(Vec2::ZERO) && !a.contains(Vec2::splat(10.0)));
}

#[test]
fn only_a_hidden_cursor_has_no_icon() {
    use super::Cursor;
    assert!(Cursor::Hidden.icon().is_none());
    assert!(Cursor::Normal.icon().is_some() && Cursor::ResizeNwse.icon().is_some());
    assert_ne!(
        Cursor::ResizeHorizontal.icon(),
        Cursor::ResizeVertical.icon()
    );
}

#[test]
fn a_point_finds_its_grapheme_and_span() {
    use super::{Span, Spans, TextLayout, TextLine};

    let line = TextLine {
        top: 0.0,
        height: 20.0,
        start: 0,
        end: 3,
        xs: vec![(0, 0.0), (1, 10.0), (2, 20.0), (3, 30.0)],
        cells: Vec::new(),
        rtl: false,
    };
    let layout = TextLayout { lines: vec![line] };
    assert_eq!(layout.grapheme_at(15.0, 5.0), Some(1));
    assert_eq!(layout.grapheme_at(0.0, 5.0), Some(0));
    assert_eq!(layout.grapheme_at(30.0, 5.0), None);
    assert_eq!(layout.grapheme_at(15.0, 25.0), None);

    let spans = Spans::new([Span::new("a"), Span::new("bc").link("x"), Span::new("d")]);
    let link = |at| spans.run_at(at).and_then(|r| r.link.as_deref());
    assert_eq!(
        [link(0), link(1), link(2), link(3)],
        [None, Some("x"), Some("x"), None]
    );
    assert!(spans.run_at(4).is_none());
}

#[test]
fn named_colors_are_what_they_say() {
    assert_eq!(Color::WHITE, Color::hex(0xFFFFFF));
    assert_eq!(Color::BLACK, Color::hex(0x000000));
    assert_eq!(Color::TRANSPARENT.get_color(), [0.0; 4]);
}
