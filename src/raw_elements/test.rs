use std::sync::Arc;

use crate::{
    raw_elements::{
        Geometry,
        frame::{Frame, Shape, Texture},
        layout::Axis,
    },
    utils::{Area, Color, Corners, Size, Vec2},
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
