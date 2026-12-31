use super::{Area, BUILTIN_IDS, Bounds, Color, ColorId, Vec2};
use crate::renderer::colors::Colors;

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

#[test]
fn a_variable_is_its_fallback_until_a_window_has_a_color_for_it() {
    let (red, blue) = (Color::rgba(200, 10, 3, 77), Color::rgb(0, 0, 255));
    for id in [0, 500, 704] {
        let variable = Color::builtin(id, red);
        assert_eq!((variable.id(), red.id()), (Some(id), None));
        assert_eq!(variable.get_color(), red.get_color());

        let mut colors = Colors::default();
        assert_eq!(colors.get(variable), red);
        colors.set(id, Some(blue));
        assert_eq!(colors.get(variable), blue);
        assert_eq!(colors.get(red), red);
        // its own alpha goes over that of both, and it is still the same variable
        for alpha in [0, 90, 255] {
            let clear = variable.alpha(alpha);
            assert_eq!(clear.id(), Some(id));
            assert_eq!(clear.get_color(), red.alpha(alpha).get_color());
            assert_eq!(colors.get(clear), blue.alpha(alpha));
        }
        colors.set(id, None);
        assert_eq!(colors.get(variable), red);
    }
}

#[test]
fn a_blend_ends_on_the_variable_itself() {
    let variable = Color::builtin(3, Color::WHITE);
    assert_eq!(Color::BLACK.lerp(variable, 1.0), variable);
    assert_eq!(variable.lerp(Color::BLACK, 0.0), variable);
    assert_eq!(
        Color::BLACK.lerp(variable, 0.5),
        Color::BLACK.lerp(Color::WHITE, 0.5)
    );
}

#[test]
fn a_variable_can_fall_back_to_another_one() {
    let [red, green, blue] = [0xFF0000, 0x00FF00, 0x0000FF].map(Color::hex);
    for (own, all) in [(1, 2), (704, 703), (0, 500)] {
        let shared = Color::builtin(all, red);
        let one = Color::builtin(own, shared);
        let mut colors = Colors::default();
        assert_eq!(colors.get(one), red);

        colors.set(all, Some(green));
        assert_eq!([colors.get(shared), colors.get(one)], [green; 2]);
        assert_eq!(colors.get(one.alpha(10)), green.alpha(10));

        // its own goes over the other
        colors.set(own, Some(blue));
        assert_eq!([colors.get(shared), colors.get(one)], [green, blue]);
        colors.set(own, None);
        assert_eq!(colors.get(one), green);
    }
}

#[test]
fn a_variable_set_to_another_one_follows_it() {
    let (red, blue) = (Color::hex(0xFF0000), Color::hex(0x0000FF));
    let (first, brand) = (Color::builtin(1, Color::BLACK), Color::builtin(2, red));
    let mut colors = Colors::default();
    colors.set(1, Some(brand));
    assert_eq!(colors.get(first), red);
    colors.set(1, Some(brand.alpha(90)));
    colors.set(2, Some(blue));
    assert_eq!(colors.get(first), blue.alpha(90));
    // in a circle it ends on some color
    colors.set(2, Some(first));
    assert_eq!(colors.get(first).id(), None);
}

#[test]
fn a_lightened_variable_is_still_a_variable() {
    let variable = Color::builtin(3, Color::hex(0x204060)).alpha(100);
    let lit = variable.lighten(0.5);
    assert_eq!(lit.id(), Some(3));

    let near = |a: Color, b: Color| {
        let (a, b) = (a.get_color(), b.get_color());
        // the steps of `lighten` are 1/63
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.02)
    };
    let mut colors = Colors::default();
    assert!(near(
        colors.get(lit),
        colors.get(variable).lerp(Color::WHITE, 0.5)
    ));
    colors.set(3, Some(Color::hex(0x800000)));
    assert!(near(
        colors.get(lit),
        colors.get(variable).lerp(Color::WHITE, 0.5)
    ));
    // and twice is as one over the other
    let twice = variable.lighten(0.5).lighten(0.5);
    assert!(near(
        colors.get(twice),
        colors.get(variable).lerp(Color::WHITE, 0.75)
    ));
}

#[test]
fn a_removed_color_is_not_found_in_its_reused_slot() {
    let [red, green, blue] = [0xFF0000, 0x00FF00, 0x0000FF].map(Color::hex);
    let mut colors = Colors::default();

    let first = colors.add(red);
    colors.set(first.number(), Some(green));
    assert_eq!(colors.get(first.color()), green);
    assert!(colors.remove(first) && !colors.remove(first));

    let second = colors.add(blue);
    colors.set(first.number(), Some(green));
    assert_eq!(colors.get(second.color()), blue);
    assert_eq!(colors.get(first.color()), red);
}

#[test]
fn added_colors_come_after_the_built_in_ones() {
    let mut colors = Colors::starting_at(5);
    let added = colors.add(Color::BLACK);
    assert_eq!((added.index, added.generation), (BUILTIN_IDS, 5));

    // a built-in one is not removed, and another window's is not found
    colors.set(0, Some(Color::WHITE));
    assert!(!colors.remove(ColorId::builtin(0)));
    let other = Colors::starting_at(9).add(Color::WHITE);
    assert!(!colors.remove(other));
    assert_eq!(colors.get(other.color()), Color::WHITE);
}
