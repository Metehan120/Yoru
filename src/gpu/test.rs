use crate::{
    gpu::{Transform, image_pipeline::uv},
    utils::Vec2,
};

fn close(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

#[test]
fn rotation_turns_around_the_center() {
    let turned = Transform::IDENTITY.rotated(Vec2::new(10.0, 10.0), 90.0);
    let apply = |x, y| turned.apply(Vec2::new(x, y)).get();
    assert!(close(apply(10.0, 10.0), [10.0, 10.0]));
    assert!(close(apply(20.0, 10.0), [10.0, 20.0]));
    assert!(close(
        turned.invert(Vec2::new(10.0, 20.0)).get(),
        [20.0, 10.0]
    ));
}

#[test]
fn smoothing_stays_half_a_texel_inside_the_source() {
    let (pos, size) = uv([1.0, 1.0], [2.0, 0.0, 4.0, 4.0], false);
    assert!(close([pos[0] * 4096.0, pos[1] * 4096.0], [3.5, 1.5]));
    assert!(close([size[0] * 4096.0, size[1] * 4096.0], [3.0, 3.0]));

    let (pos, size) = uv([1.0, 1.0], [2.0, 0.0, 4.0, 4.0], true);
    assert!(close([pos[0] * 4096.0, pos[1] * 4096.0], [3.0, 1.0]));
    assert!(close([size[0] * 4096.0, size[1] * 4096.0], [3.99, 3.99]));
}
