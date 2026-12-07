use std::sync::Arc;

use crate::{
    elements::frame::{Frame, Shape, Texture},
    utils::{Color, Corners, Size, Vec2},
};

fn frame(shape: Shape) -> Frame {
    let mut frame = Frame::new(Size::Px(40.0), Size::Px(20.0), Color::rgb(0, 0, 0))
        .radius(6)
        .shape(shape);
    frame.geometry.size = Vec2::new(40.0, 20.0);
    frame
}

#[test]
fn only_rects_and_circles_round_their_texture() {
    assert_eq!(frame(Shape::Rect).effective_radius(), Corners::all(6.0));
    assert_eq!(frame(Shape::Circle).effective_radius(), Corners::all(10.0));
    assert_eq!(frame(Shape::Ellipse).effective_radius(), Corners::ZERO);
}

#[test]
fn shape_settings_travel_as_the_radius() {
    let polygon = frame(Shape::Polygon(1)).to_rect();
    assert_eq!((polygon.shape, polygon.radius.top_left), (6.0, 3.0));

    let arc = frame(Shape::Arc {
        start: 90.0,
        sweep: -90.0,
        thickness: 4.0,
    })
    .to_rect();
    assert_eq!(arc.shape, 8.0);
    assert!((arc.radius.top_left - 45f32.to_radians()).abs() < 1e-6);
    assert!((arc.radius.top_right - 45f32.to_radians()).abs() < 1e-6);
    assert_eq!(arc.radius.bottom_right, 4.0);
}

#[test]
fn shadows_keep_the_shape() {
    let shadow = frame(Shape::Ellipse)
        .shadow(Vec2::new(1.0, 2.0), 3.0, Color::rgb(0, 0, 0))
        .to_shadow()
        .unwrap();
    assert_eq!((shadow.shape, shadow.border), (-6.0, 3.0));
}

#[test]
fn source_stays_inside_the_image() {
    let mut texture = Texture::new(Arc::new(vec![0; 8 * 4 * 4]), 8, 4).unwrap();
    assert_eq!(texture.region(), [0.0, 0.0, 8.0, 4.0]);
    texture.source = Some([6.0, -2.0, 8.0, 4.0]);
    assert_eq!(texture.region(), [6.0, 0.0, 2.0, 2.0]);
    texture.source = Some([20.0, 20.0, 4.0, 4.0]);
    assert_eq!(texture.region(), [8.0, 4.0, 0.0, 0.0]);
}
