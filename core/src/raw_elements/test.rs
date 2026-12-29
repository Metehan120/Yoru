use std::sync::Arc;

use crate::{
    raw_elements::{
        Geometry,
        frame::{Frame, Texture},
        layout::Axis,
    },
    utils::{Area, Color, Corners, Shape, Size, Vec2},
};

#[test]
fn only_rects_and_circles_round_their_texture() {
    let radius = |shape| {
        let mut frame = Frame::new(Size::Px(40.0), Size::Px(20.0), Color::rgb(0, 0, 0))
            .radius(6)
            .shape(shape);
        frame.geometry.size = Vec2::new(40.0, 20.0);
        frame.effective_radius()
    };
    assert_eq!(radius(Shape::Rect), Corners::all(6.0));
    assert_eq!(radius(Shape::Circle), Corners::all(10.0));
    assert_eq!(radius(Shape::Ellipse), Corners::ZERO);
}

#[test]
fn source_stays_inside_the_image() {
    let mut texture = Texture::new(Arc::new(vec![0; 8 * 4 * 4]), 8, 4).unwrap();
    assert_eq!(texture.region(), Area::from([0.0, 0.0, 8.0, 4.0]));
    texture.source = Some([6.0, -2.0, 8.0, 4.0]);
    assert_eq!(texture.region(), Area::from([6.0, 0.0, 2.0, 2.0]));
    texture.source = Some([20.0, 20.0, 4.0, 4.0]);
    assert_eq!(texture.region(), Area::from([8.0, 4.0, 0.0, 0.0]));
}

#[test]
fn thumb_and_scroll_are_inverses() {
    let mut g = Geometry::new(Size::Px(100.0), Size::Px(100.0));
    (g.size, g.content) = (Vec2::splat(100.0), Vec2::splat(400.0));
    (g.scrollable, g.scrollable_x) = (true, true);
    g.scroll = Vec2::new(60.0, 150.0);
    let thumb = |axis| g.thumb(axis).unwrap();
    let (across, down) = (thumb(Axis::Horizontal), thumb(Axis::Vertical));
    let x = g
        .scroll_for_thumb(Axis::Horizontal, across.pos.x())
        .unwrap();
    let y = g.scroll_for_thumb(Axis::Vertical, down.pos.y()).unwrap();
    assert!((x - 60.0).abs() < 1e-3 && (y - 150.0).abs() < 1e-3);
}

#[test]
fn thumbs_leave_the_corner_free() {
    let mut g = Geometry::new(Size::Px(100.0), Size::Px(100.0));
    (g.size, g.content) = (Vec2::splat(100.0), Vec2::splat(400.0));
    (g.scrollable, g.scrollable_x) = (true, true);
    g.scroll = g.max_scroll();
    let across = g.thumb(Axis::Horizontal).unwrap();
    let down = g.thumb(Axis::Vertical).unwrap();
    assert!(across.end().x() <= down.pos.x());
    assert!(down.end().y() <= across.pos.y());
}

#[test]
fn thumbs_stay_out_of_round_corners() {
    let mut g = Geometry::new(Size::Px(200.0), Size::Px(160.0));
    (g.size, g.content) = (Vec2::new(200.0, 160.0), Vec2::new(200.0, 900.0));
    g.scrollable = true;
    // the last is more than fits, so half the height
    let looks = [(8.0, 8.0), (26.0, 26.0), (999.0, 80.0)];
    for (border, (radius, real)) in [0.0, 5.0].into_iter().flat_map(|b| looks.map(|l| (b, l))) {
        g.border = border;
        g.round = Corners::all(radius - border);
        for (scroll, middle_y) in [(0.0, real), (740.0, 160.0 - real)] {
            g.scroll = Vec2::new(0.0, scroll);
            let thumb = g.thumb(Axis::Vertical).unwrap();
            // the middle of its round end, 3 pixels in, against the corner's circle
            let end = if scroll == 0.0 {
                thumb.pos.y() + 3.0
            } else {
                thumb.end().y() - 3.0
            };
            let out = if scroll == 0.0 {
                middle_y - end
            } else {
                end - middle_y
            };
            // further in than the middle of the circle nothing is cut
            let across = (thumb.center().x() - (200.0 - real)).max(0.0);
            let away = across.hypot(out.max(0.0));
            assert!(away + 3.0 <= real - border, "{radius} at {scroll}: {away}");
            let back = g.scroll_for_thumb(Axis::Vertical, thumb.pos.y()).unwrap();
            assert!((back - scroll).abs() < 1e-2);
        }
    }
}

#[test]
fn only_scrolling_axes_take_the_wheel() {
    let mut g = Geometry::new(Size::Px(100.0), Size::Px(100.0));
    (g.size, g.content) = (Vec2::splat(100.0), Vec2::new(150.0, 400.0));
    g.scrollable = true;
    let (scroll, left) = g.scroll_by(Vec2::new(30.0, 500.0));
    assert_eq!(scroll, Vec2::new(0.0, 300.0));
    assert_eq!(left, Vec2::new(30.0, 0.0));
    g.scrollable_x = true;
    let (scroll, left) = g.scroll_by(Vec2::new(80.0, -10.0));
    assert_eq!(scroll, Vec2::new(50.0, 0.0));
    assert_eq!(left, Vec2::ZERO);
}
