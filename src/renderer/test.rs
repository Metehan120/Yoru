use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use crate::{
    Ui,
    gpu::Transform,
    input::{MouseButton, MouseKind},
    raw_elements::{
        NodeId,
        events::Interest,
        frame::Frame,
        layout::{Axis, StackLayout},
    },
    renderer::{
        layout::Share,
        paint::{Context, Fitted, Target, fit_image, frame_rect, push_rects, shadow_rect},
        render_tree::RenderTree,
    },
    utils::{Area, Bounds, Color, Direction, Ease, Fit, Shape, Size, Vec2},
    widgets::{Button, Dropdown, Panel, Text, Tooltip, tooltip::place},
    window::{Request, WindowOptions},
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

#[test]
fn a_new_window_is_built_at_once_and_its_ids_stay_its_own() {
    let mut main = RenderTree::new();
    let frame = || Frame::new(Size::Fill, Size::Fill, Color::rgb(0, 0, 0));
    let here = main.ui().frame(frame());
    let mut there = None;
    let id = main.ui().open_window(WindowOptions::new("other"), |ui| {
        there = Some(ui.frame(frame()))
    });

    let Some(Request::Open(other, _)) = main.requests.pop() else {
        panic!("no window was asked for");
    };
    let there = there.unwrap();
    assert_eq!(other.id, id);
    assert!(other.nodes.contains(there) && !other.nodes.contains(here));
    assert!(!main.nodes.contains(there));
}

#[test]
fn a_blocker_hides_what_is_behind_it() {
    let mut tree = RenderTree::new();
    let mut button = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    button.set_on_click(|_, _| {});
    let behind = tree.ui().frame(button);
    let blocker = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK).block_input(true);
    let blocker = tree.ui().frame(blocker);
    tree.scene.transforms.push(Transform::IDENTITY);
    for id in [behind, blocker] {
        tree.nodes.node_mut(id).element.geometry_mut().size = Vec2::splat(10.0);
        tree.scene.targets.push(Target {
            id,
            layer: 0,
            clip: Bounds::EVERYTHING,
            transform: 0,
        });
    }

    assert!(!tree.click(Vec2::splat(5.0)));
    tree.scene.targets.pop();
    assert!(tree.click(Vec2::splat(5.0)));
}

#[test]
fn a_dropdown_adds_and_removes_its_list() {
    let mut tree = RenderTree::new();
    let dropdown = Dropdown::new(["a", "b"], 100.0).build(&mut tree.ui());
    dropdown.open(&mut tree.ui());
    assert!(dropdown.is_open() && tree.nodes.roots.len() == 2);
    dropdown.close(&mut tree.ui());
    assert!(!dropdown.is_open() && tree.nodes.roots.len() == 1);
}

#[test]
fn a_click_focuses_only_what_asks_for_it() {
    let mut tree = RenderTree::new();
    let mut frame = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    frame.set_on_key(|_, _, _| {});
    let id = tree.ui().frame(frame);
    tree.scene.transforms.push(Transform::IDENTITY);
    tree.nodes.node_mut(id).element.geometry_mut().size = Vec2::splat(10.0);
    tree.scene.targets.push(Target {
        id,
        layer: 0,
        clip: Bounds::EVERYTHING,
        transform: 0,
    });
    let click = |tree: &mut RenderTree| {
        tree.click(Vec2::splat(5.0));
        tree.ui().focused()
    };

    assert_eq!(click(&mut tree), None);
    assert!(tree.ui().focus(id));
    assert_eq!(click(&mut tree), Some(id));
    tree.ui().blur();
    tree.ui().frame_mut(id).unwrap().focus_on_click = true;
    assert_eq!(click(&mut tree), Some(id));
}

#[test]
fn a_hover_color_and_a_hover_handler_both_run() {
    let mut tree = RenderTree::new();
    let ran = Rc::new(Cell::new(false));
    let seen = ran.clone();
    let id = Panel::new(Size::Px(10.0), Size::Px(10.0), BLACK)
        .on_hover(move |_| seen.set(true))
        .hover(Color::rgb(255, 0, 0))
        .build(&mut tree.ui(), |_| {});
    tree.scene.transforms.push(Transform::IDENTITY);
    tree.nodes.node_mut(id).element.geometry_mut().size = Vec2::splat(10.0);
    tree.scene.targets.push(Target {
        id,
        layer: 0,
        clip: Bounds::EVERYTHING,
        transform: 0,
    });

    tree.hover(Vec2::splat(5.0));
    let color = tree.ui().frame_mut(id).unwrap().style.color;
    assert!(ran.get() && color.get_color() == [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn widgets_pass_on_raw_mouse_events() {
    let mut tree = RenderTree::new();
    let seen = Rc::new(Cell::new(false));
    let ran = seen.clone();
    let button = Button::new("ok", 10.0, 10.0)
        .on_mouse(move |_, _, _| ran.set(true))
        .build(&mut tree.ui());
    tree.scene.transforms.push(Transform::IDENTITY);
    tree.nodes.node_mut(button.root).element.geometry_mut().size = Vec2::splat(10.0);
    tree.scene.targets.push(Target {
        id: button.root,
        layer: 0,
        clip: Bounds::EVERYTHING,
        transform: 0,
    });

    tree.mouse(MouseKind::Press(MouseButton::Right), Vec2::splat(5.0));
    assert!(seen.get());
}

#[test]
fn a_tooltip_waits_then_shows_until_hidden() {
    let mut tree = RenderTree::new();
    let target = tree
        .ui()
        .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
    let tooltip = Tooltip::new("help").attach(&mut tree.ui(), target);
    let later = || Instant::now() + Duration::from_secs(1);

    tooltip.enter(&mut tree.ui());
    tree.run_tasks(Instant::now());
    assert!(!tooltip.is_shown());
    tree.run_tasks(later());
    assert!(tooltip.is_shown() && tree.nodes.roots.len() == 2);
    tooltip.hide(&mut tree.ui());
    assert!(!tooltip.is_shown() && tree.nodes.roots.len() == 1);

    // leaving before the delay is over
    tooltip.enter(&mut tree.ui());
    tooltip.hide(&mut tree.ui());
    tree.run_tasks(later());
    assert!(!tooltip.is_shown());
}

#[test]
fn a_tooltip_goes_with_its_target() {
    let mut tree = RenderTree::new();
    let target = tree
        .ui()
        .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
    let tooltip = Tooltip::new("help")
        .delay(Duration::ZERO)
        .attach(&mut tree.ui(), target);
    tooltip.enter(&mut tree.ui());
    tree.run_tasks(Instant::now());
    tree.ui().remove_element(target);
    tree.run_updates();
    assert!(!tooltip.is_shown() && tree.nodes.roots.is_empty());
}

#[test]
fn a_tooltip_takes_the_side_asked_for_when_it_fits() {
    let window = Vec2::new(300.0, 200.0);
    let (size, tip) = (Vec2::new(20.0, 20.0), Vec2::new(80.0, 24.0));
    let at = |side, x, y| place(side, Vec2::new(x, y), size, tip, window, 6.0).get();

    assert_eq!(at(Direction::Up, 100.0, 60.0), [70.0, 30.0]);
    assert_eq!(at(Direction::Down, 100.0, 60.0), [70.0, 86.0]);
    assert_eq!(at(Direction::Left, 100.0, 60.0), [14.0, 58.0]);
    assert_eq!(at(Direction::Right, 100.0, 60.0), [126.0, 58.0]);
    // no room, so the other side
    assert_eq!(at(Direction::Up, 100.0, 0.0), [70.0, 26.0]);
    assert_eq!(at(Direction::Down, 100.0, 180.0), [70.0, 150.0]);
    assert_eq!(at(Direction::Left, 0.0, 60.0), [26.0, 58.0]);
    assert_eq!(at(Direction::Right, 280.0, 60.0), [194.0, 58.0]);
    // and kept inside along the other axis
    assert_eq!(at(Direction::Up, 280.0, 60.0), [220.0, 30.0]);
}

#[test]
fn widgets_can_focus_on_click_and_take_keys() {
    let mut tree = RenderTree::new();
    let panel = Panel::new(Size::Px(10.0), Size::Px(10.0), BLACK)
        .focus_on_click(true)
        .stay_focused_on_escape(true)
        .on_key(|_, _, _| {})
        .build(&mut tree.ui(), |_| {});
    let button = Button::new("b", 10.0, 10.0)
        .focus_on_click(true)
        .stay_focused_on_escape(true)
        .on_key(|_, _, _| {})
        .build(&mut tree.ui())
        .root;
    let text = Text::new("t")
        .focus_on_click(true)
        .stay_focused_on_escape(true)
        .on_key(|_, _, _| {})
        .build(&mut tree.ui());
    let element = &tree.nodes.node(text).element;
    assert!(element.focus_on_click() && element.listens(Interest::Focus));
    assert_eq!(element.escape(), Some(false));
    let plain = Button::new("p", 10.0, 10.0).build(&mut tree.ui()).root;

    for id in [panel, button] {
        let element = &tree.nodes.node(id).element;
        assert!(element.focus_on_click() && element.listens(Interest::Focus));
        assert_eq!(element.escape(), Some(false));
    }
    assert!(!tree.nodes.node(plain).element.focus_on_click());
}

#[test]
fn gradient_stops_split_into_stretches_in_order() {
    let white = Color::rgb(255, 255, 255);
    let frame = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK)
        .gradient(BLACK, 90.0)
        .gradient_stop(0.75, BLACK)
        .gradient_stop(0.25, white)
        .gradient_stop(0.25, BLACK);
    let mut rects = Vec::new();
    push_rects(&mut rects, &frame, CONTEXT);

    let ranges: Vec<_> = rects.iter().map(|r| r.grad_range.get()).collect();
    assert_eq!(ranges, [[0.0, 0.25], [0.25, 0.75], [0.75, 1.0]]);
    assert_eq!(
        bytemuck::bytes_of(&rects[0].color2),
        bytemuck::bytes_of(&white)
    );
    assert_eq!(
        bytemuck::bytes_of(&rects[1].color),
        bytemuck::bytes_of(&BLACK)
    );
}

#[test]
fn rounded_clip_cuts_the_corners_for_input() {
    let rounded = Transform::IDENTITY.rounded(
        Bounds::new(Vec2::ZERO, Vec2::new(100.0, 100.0)),
        crate::utils::Corners::all(20.0),
    );
    assert!(!rounded.inside_round(Vec2::new(2.0, 2.0)));
    assert!(rounded.inside_round(Vec2::new(10.0, 10.0)));
    assert!(rounded.inside_round(Vec2::new(50.0, 1.0)));
    assert!(!rounded.inside_round(Vec2::new(99.0, 99.0)));
}

#[test]
fn animations_run_to_the_end_and_go_with_their_node() {
    let mut tree = RenderTree::new();
    let id = tree
        .ui()
        .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
    let seen = Rc::new(Cell::new(-1.0));
    let step = |seen: &Rc<Cell<f32>>| {
        let seen = seen.clone();
        move |_: &mut Ui, _: NodeId, t: f32| seen.set(t)
    };
    let duration = Duration::from_millis(100);
    tree.ui().animate(id, duration, Ease::Linear, step(&seen));

    let start = Instant::now();
    tree.run_animations(start);
    assert_eq!(seen.get(), 0.0);
    tree.run_animations(start + duration / 2);
    assert!((seen.get() - 0.5).abs() < 1e-3);
    tree.run_animations(start + duration * 2);
    assert_eq!(seen.get(), 1.0);
    assert!(tree.animations.is_empty());

    let cancelled = tree.ui().animate(id, duration, Ease::Out, step(&seen));
    assert!(tree.ui().cancel(cancelled));
    tree.ui().animate(id, duration, Ease::Out, step(&seen));
    tree.ui().remove_element(id);
    assert!(tree.animations.is_empty());
}

#[test]
fn easing_starts_and_ends_in_place() {
    for ease in [Ease::Linear, Ease::In, Ease::Out, Ease::InOut, Ease::Back] {
        assert!(ease.apply(0.0).abs() < 1e-5);
        assert!((ease.apply(1.0) - 1.0).abs() < 1e-5);
    }
}
