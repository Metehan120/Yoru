use std::sync::Arc;

use yoru::{
    raw_elements::frame::{Frame, Texture},
    utils::{Color, Corners, Direction, Fit, Shape, Size},
};

fn frame() -> Frame {
    Frame::new(Size::Px(10.0), Size::Px(10.0), Color::rgb(0, 0, 0))
}

#[test]
fn builders_set_the_shape() {
    assert_eq!(frame().style.shape, Shape::Rect);
    assert_eq!(frame().circle().style.shape, Shape::Circle);
    assert_eq!(
        frame().triangle(Direction::Left).style.shape,
        Shape::Triangle(Direction::Left)
    );
}

#[test]
fn corners_can_differ() {
    assert_eq!(frame().radius(4).style.radius, Corners::all(4.0));
    assert_eq!(
        frame().corners(1, 2, 3, 4).style.radius,
        Corners::new(1.0, 2.0, 3.0, 4.0)
    );
}

#[test]
fn textures_need_matching_pixels() {
    let pixels = Arc::new(vec![0; 2 * 3 * 4]);
    assert!(Texture::new(pixels.clone(), 3, 3).is_none());
    assert!(Texture::new(pixels.clone(), 0, 6).is_none());
    let texture = Texture::new(pixels, 2, 3).unwrap();
    assert_eq!(texture.fit, Fit::Stretch);
    assert_eq!(texture.source, None);
    assert!(!texture.pixelated);
}
