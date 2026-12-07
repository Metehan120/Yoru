use crate::{
    elements::{
        NodeId,
        frame::{Fit, Frame, Shape},
        layout::{Axis, StackLayout},
    },
    renderer::{
        layout::Share,
        paint::{Context, Fitted, fit_image, frame_rect, shadow_rect},
        render_tree::RenderTree,
    },
    utils::{Area, Bounds, Color, Size, Vec2},
};

const BLACK: Color = Color::rgb(0, 0, 0);
const CONTEXT: Context = Context {
    clip: Bounds::ZERO,
    layer: 0,
    transform: 0,
};

fn column(tree: &mut RenderTree, heights: &[Size]) -> (NodeId, Vec<NodeId>) {
    let mut children = Vec::new();
    let layout = StackLayout::vertical(Size::Auto, Size::Auto);
    let root = tree.ui().stack(layout, |ui| {
        for &height in heights {
            children.push(ui.frame(Frame::new(Size::Px(10.0), height, BLACK)));
        }
    });
    (root, children)
}

#[test]
fn percent_does_not_count_towards_auto() {
    let mut tree = RenderTree::new();
    let (root, _) = column(&mut tree, &[Size::Px(30.0), Size::Percent(50.0)]);
    assert_eq!(tree.nodes.wanted_size(root).get(), [10.0, 30.0]);
}

#[test]
fn fill_takes_what_percent_leaves() {
    let mut tree = RenderTree::new();
    let heights = [Size::Percent(25.0), Size::Fill, Size::Fill, Size::Px(50.0)];
    let (_, children) = column(&mut tree, &heights);
    let size = Vec2::new(100.0, 200.0);
    let share = tree.nodes.share(&children, Axis::Vertical, 0.0, size);
    assert_eq!(
        share,
        Share {
            per_fill: 50.0,
            spare: 0.0
        }
    );
}

#[test]
fn removed_nodes_take_their_tasks_along() {
    let mut tree = RenderTree::new();
    let (root, children) = column(&mut tree, &[Size::Px(1.0)]);
    tree.ui()
        .after(children[0], std::time::Duration::ZERO, |_, _| {});
    assert!(tree.tasks.next_deadline().is_some());
    tree.remove_element(root);
    assert!(!tree.nodes.contains(children[0]));
    assert!(tree.tasks.next_deadline().is_none());
}

#[test]
fn shape_settings_travel_as_the_radius() {
    let frame = |shape| Frame::new(Size::Px(40.0), Size::Px(20.0), BLACK).shape(shape);
    let polygon = frame_rect(&frame(Shape::Polygon(1)), CONTEXT);
    assert_eq!((polygon.shape, polygon.radius.top_left), (6.0, 3.0));

    let arc = Shape::Arc {
        start: 90.0,
        sweep: -90.0,
        thickness: 4.0,
    };
    let arc = frame_rect(&frame(arc), CONTEXT);
    assert_eq!(arc.shape, 8.0);
    assert!((arc.radius.top_left - 45f32.to_radians()).abs() < 1e-6);
    assert!((arc.radius.top_right - 45f32.to_radians()).abs() < 1e-6);
    assert_eq!(arc.radius.bottom_right, 4.0);

    let shadowed = frame(Shape::Ellipse).shadow(Vec2::new(1.0, 2.0), 3.0, BLACK);
    let shadow = shadow_rect(&shadowed, CONTEXT).unwrap();
    assert_eq!((shadow.shape, shadow.border), (-6.0, 3.0));
}

#[test]
fn images_fit_their_box() {
    let region = Area::from([0.0, 0.0, 200.0, 100.0]);
    let square = Vec2::new(100.0, 100.0);
    let whole = Area::new(Vec2::ZERO, square);

    let Fitted { shown, source } = fit_image(Fit::Stretch, square, region);
    assert_eq!((shown, source), (whole, region));

    let Fitted { shown, source } = fit_image(Fit::Contain, square, region);
    assert_eq!(
        (shown, source),
        (Area::from([0.0, 25.0, 100.0, 50.0]), region)
    );

    let Fitted { shown, source } = fit_image(Fit::Cover, square, region);
    assert_eq!(shown, whole);
    assert_eq!(source, Area::from([50.0, 0.0, 100.0, 100.0]));
}
