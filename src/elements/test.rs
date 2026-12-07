use std::sync::Arc;

use crate::{
    elements::{
        Geometry,
        frame::{Frame, Shape, Texture},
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
    (g.size, g.content) = (Vec2::splat(100.0), 400.0);
    (g.scrollable, g.scroll) = (true, 150.0);
    let top = g.thumb().unwrap().pos.y();
    assert!((g.scroll_for_thumb(top).unwrap() - 150.0).abs() < 1e-3);
}
