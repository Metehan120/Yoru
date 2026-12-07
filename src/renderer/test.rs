use crate::{
    Ui,
    elements::{
        NodeId,
        frame::{Fit, Frame},
        layout::VerticalLayout,
    },
    renderer::{draw::fit_image, render_tree::RenderTree},
    utils::{Color, Size, Vec2},
};

fn column(tree: &mut RenderTree, heights: &[Size]) -> (NodeId, Vec<NodeId>) {
    let mut ui = Ui { tree, parent: None };
    let mut children = Vec::new();
    let root = ui.vertical(VerticalLayout::new(Size::Auto, Size::Auto), |ui| {
        for &height in heights {
            let frame = Frame::new(Size::Px(10.0), height, Color::rgb(0, 0, 0));
            children.push(ui.frame(frame));
        }
    });
    (root, children)
}

#[test]
fn percent_does_not_count_towards_auto() {
    let mut tree = RenderTree::new();
    let (root, _) = column(&mut tree, &[Size::Px(30.0), Size::Percent(50.0)]);
    assert_eq!(tree.want(root), (10.0, 30.0));
}

#[test]
fn fill_takes_what_percent_leaves() {
    let mut tree = RenderTree::new();
    let heights = [Size::Percent(25.0), Size::Fill, Size::Fill, Size::Px(50.0)];
    let (_, children) = column(&mut tree, &heights);
    let size = Vec2::new(100.0, 200.0);
    assert_eq!(tree.share(&children, true, 0.0, size), (50.0, 0.0));
}

#[test]
fn images_fit_their_box() {
    let region = [0.0, 0.0, 200.0, 100.0];
    let square = Vec2::new(100.0, 100.0);

    let (offset, size, source) = fit_image(Fit::Stretch, square, region);
    assert_eq!((offset.get(), size.get()), ([0.0, 0.0], [100.0, 100.0]));
    assert_eq!(source, region);

    let (offset, size, source) = fit_image(Fit::Contain, square, region);
    assert_eq!((offset.get(), size.get()), ([0.0, 25.0], [100.0, 50.0]));
    assert_eq!(source, region);

    let (offset, size, source) = fit_image(Fit::Cover, square, region);
    assert_eq!((offset.get(), size.get()), ([0.0, 0.0], [100.0, 100.0]));
    assert_eq!(source, [50.0, 0.0, 100.0, 100.0]);
}
