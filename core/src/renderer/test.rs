use crate::UiError;
use crate::raw_elements::ElementKind;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use winit::event::{MouseButton, TouchPhase};

use crate::{
    Ui,
    gpu::{Gpu, Transform},
    mutable::{ElementMut, GeometryMut, StyleMut},
    raw_elements::{
        Element, NodeId, TouchpadKind,
        events::Interest,
        frame::Frame,
        layout::{Axis, GridLayout, StackLayout},
        text::RawText,
    },
    renderer::{
        layout::Share,
        paint::{Fitted, fit_image, frame_rect, push_rect, shadow_rect},
        render_tree::RenderTree,
        scene::{Context, Scene, Target},
    },
    utils::{Area, Bounds, Color, Ease, Fit, Shape, Size, Vec2},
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
            children.push(ui.frame(Frame::new(Size::Px(10.0), height, BLACK)).id);
        }
    });
    (root.into(), children)
}

#[test]
fn percent_does_not_count_towards_auto() {
    let mut tree = RenderTree::new();
    let (root, _) = column(&mut tree, &[Size::Px(30.0), Size::Percent(50.0)]);
    assert_eq!(tree.nodes.wanted_size(root, None).get(), [10.0, 30.0]);
}

#[test]
fn hidden_children_take_no_room_or_gap() {
    let mut tree = RenderTree::new();
    let layout = StackLayout::vertical(Size::Auto, Size::Auto).gap(10.0);
    let mut middle = None;
    let root = tree.ui().stack(layout, |ui| {
        ui.frame(Frame::new(Size::Px(10.0), Size::Px(20.0), BLACK));
        middle = Some(ui.frame(Frame::new(Size::Px(10.0), Size::Px(20.0), BLACK)));
        ui.frame(Frame::new(Size::Px(10.0), Size::Px(20.0), BLACK));
    });
    assert_eq!(
        tree.nodes.wanted_size(root.into(), None).get(),
        [10.0, 80.0]
    );
    tree.ui().frame_mut(middle.unwrap()).unwrap().visible = false;
    assert_eq!(
        tree.nodes.wanted_size(root.into(), None).get(),
        [10.0, 50.0]
    );

    let children = tree.nodes.node(root.into()).children.clone();
    let size = Vec2::new(10.0, 100.0);
    let share = tree.nodes.share(
        &tree.nodes.shown(&children),
        Axis::Vertical,
        10.0,
        size,
        None,
    );
    assert_eq!(share.spare, 50.0);
}

#[test]
fn the_window_size_is_the_asked_one_before_the_window_exists() {
    let mut tree = RenderTree::new();
    assert_eq!(tree.ui().window_size(), WindowOptions::DEFAULT_SIZE);
    let mut seen = None;
    let options = WindowOptions::new("second").size(300.0, 200.0);
    tree.ui()
        .open_window(options, |ui| seen = Some(ui.window_size()));
    assert_eq!(seen, Some(Vec2::new(300.0, 200.0)));
}

#[test]
fn fill_takes_what_percent_leaves() {
    let mut tree = RenderTree::new();
    let heights = [Size::Percent(25.0), Size::Fill, Size::Fill, Size::Px(50.0)];
    let (_, children) = column(&mut tree, &heights);
    let size = Vec2::new(100.0, 200.0);
    let share = tree.nodes.share(&children, Axis::Vertical, 0.0, size, None);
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
    assert!(other.nodes.contains(there.into()) && !other.nodes.contains(here.into()));
    assert!(!main.nodes.contains(there.into()));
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
        tree.nodes.node_mut(id.into()).element.geometry_mut().size = Vec2::splat(10.0);
        tree.scene.add_target(Target {
            id: id.into(),
            layer: 0,
            clip: Bounds::EVERYTHING,
            transform: 0,
            area: tree
                .nodes
                .node(id.into())
                .element
                .geometry()
                .area()
                .bounds(),
        });
    }

    assert!(!tree.click(Vec2::splat(5.0)));
    // laid out again without the blocker
    tree.scene.targets.clear();
    tree.scene.add_target(Target {
        id: behind.into(),
        layer: 0,
        clip: Bounds::EVERYTHING,
        transform: 0,
        area: tree
            .nodes
            .node(behind.into())
            .element
            .geometry()
            .area()
            .bounds(),
    });
    assert!(tree.click(Vec2::splat(5.0)));
}

/// Gives each node a 10 by 10 hit target at the origin, in the order given.
fn targets(tree: &mut RenderTree, ids: &[NodeId]) {
    tree.scene.targets.clear();
    tree.scene.transforms.clear();
    tree.scene.transforms.push(Transform::IDENTITY);
    for &id in ids {
        tree.nodes.node_mut(id).element.geometry_mut().size = Vec2::splat(10.0);
        tree.scene.add_target(Target {
            id,
            layer: 0,
            clip: Bounds::EVERYTHING,
            transform: 0,
            area: tree.nodes.node(id).element.geometry().area().bounds(),
        });
    }
}

fn frame_of(tree: &mut RenderTree, id: NodeId) -> &mut Frame {
    match &mut tree.nodes.node_mut(id).element {
        Element::Frame(frame) => frame,
        _ => unreachable!(),
    }
}

fn clickable() -> Frame {
    let mut frame = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    frame.set_on_click(|_, _| {});
    frame
}

#[test]
fn what_overlaps_blocks_under_unless_told_not_to() {
    let mut tree = RenderTree::new();
    let behind = tree.ui().frame(clickable());
    let mut cover = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    cover.set_on_hover(|_, _| {});
    let cover = tree.ui().frame(cover);
    targets(&mut tree, &[behind.into(), cover.into()]);

    assert_eq!(tree.top(Vec2::splat(5.0), Interest::Click), None);
    assert_eq!(tree.top(Vec2::splat(5.0), Interest::Hover), Some(cover.id));

    frame_of(&mut tree, cover.into()).block_under = false;
    assert_eq!(tree.top(Vec2::splat(5.0), Interest::Click), Some(behind.id));
}

#[test]
fn a_child_blocks_its_parent_unless_told_not_to() {
    let mut tree = RenderTree::new();
    let parent = tree.ui().frame(clickable());
    let mut child = None;
    tree.ui().child_of(parent, |ui| {
        let mut frame = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
        frame.set_on_hover(|_, _| {});
        child = Some(ui.frame(frame));
    });
    let child = child.unwrap();
    targets(&mut tree, &[parent.into(), child.into()]);
    assert_eq!(tree.top(Vec2::splat(5.0), Interest::Click), None);

    frame_of(&mut tree, child.into()).block_under = false;
    assert_eq!(tree.top(Vec2::splat(5.0), Interest::Click), Some(parent.id));
}

#[test]
fn a_click_focuses_only_what_asks_for_it() {
    let mut tree = RenderTree::new();
    let mut frame = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    frame.set_on_key(|_, _, _| {});
    let id = tree.ui().frame(frame);
    tree.scene.transforms.push(Transform::IDENTITY);
    tree.nodes.node_mut(id.into()).element.geometry_mut().size = Vec2::splat(10.0);
    tree.scene.add_target(Target {
        id: id.into(),
        layer: 0,
        clip: Bounds::EVERYTHING,
        transform: 0,
        area: tree
            .nodes
            .node(id.into())
            .element
            .geometry()
            .area()
            .bounds(),
    });
    let click = |tree: &mut RenderTree| {
        tree.click(Vec2::splat(5.0));
        tree.ui().focused()
    };

    assert_eq!(click(&mut tree), None);
    assert!(tree.ui().focus(id).is_ok());
    assert_eq!(click(&mut tree), Some(id.id));
    tree.ui().blur();
    tree.ui().frame_mut(id).unwrap().focus_on_click = true;
    assert_eq!(click(&mut tree), Some(id.id));
}

#[test]
fn gradient_stops_are_listed_in_order() {
    let white = Color::rgb(255, 255, 255);
    let frame = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK)
        .gradient(BLACK, 90.0)
        .gradient_stop(0.75, BLACK)
        .gradient_stop(0.25, white)
        .gradient_stop(0.25, BLACK);
    let (mut rects, mut stops) = (Vec::new(), Vec::new());
    push_rect(&mut rects, &mut stops, &Default::default(), &frame, CONTEXT);
    push_rect(&mut rects, &mut stops, &Default::default(), &frame, CONTEXT);

    assert_eq!([rects[0].stops, rects[1].stops], [3, 3 << 8 | 3]);
    let places: Vec<_> = stops[..3].iter().map(|s| s.at).collect();
    assert_eq!(places, [0.25, 0.25, 0.75]);
    assert_eq!(stops[0].color, [1.0; 4]);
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
    assert!(tree.ui().cancel(cancelled).is_ok());
    tree.ui().animate(id, duration, Ease::Out, step(&seen));
    let _ = tree.ui().remove_element(id);
    assert!(tree.animations.is_empty());
}

#[test]
fn easing_starts_and_ends_in_place() {
    for ease in [Ease::Linear, Ease::In, Ease::Out, Ease::InOut, Ease::Back] {
        assert!(ease.apply(0.0).abs() < 1e-5);
        assert!((ease.apply(1.0) - 1.0).abs() < 1e-5);
    }
}

#[cfg(feature = "profile")]
#[test]
fn profile_averages_over_the_frames_that_reached_a_stage() {
    use crate::renderer::profile::{Stage, Stats};

    let ms = Duration::from_millis;
    let mut stats = Stats::default();
    stats.add(Stage::Frame, ms(4));
    stats.add(Stage::Layout, ms(1));
    stats.add(Stage::Layout, ms(1));
    stats.end_frame();
    stats.add(Stage::Frame, ms(2));
    stats.end_frame();

    let report = stats.report(ms(1000));
    let row = |name: &str| -> Vec<&str> {
        let line = report.lines().find(|l| l.trim().starts_with(name));
        line.unwrap().split_whitespace().skip(1).collect()
    };
    assert!(report.starts_with("2 frames"));
    assert_eq!(row("frame "), ["3.000", "4.000", "4.000", "2"]);
    assert_eq!(row("layout"), ["2.000", "2.000", "2.000", "1"]);
    assert!(!report.contains("present"));
}

#[cfg(feature = "profile")]
#[test]
fn profile_one_percent_low_averages_the_slowest_frames() {
    use crate::renderer::profile::{Stage, Stats};

    let mut stats = Stats::default();
    for i in 0..200 {
        let time = match i {
            50 => 5,
            120 => 7,
            _ => 1,
        };
        stats.add(Stage::Frame, Duration::from_millis(time));
        stats.end_frame();
    }

    let report = stats.report(Duration::from_secs(1));
    let row = report.lines().find(|l| l.starts_with("frame ")).unwrap();
    let values: Vec<&str> = row.split_whitespace().skip(1).collect();
    assert_eq!(values, ["1.050", "6.000", "7.000", "200"]);
}

#[test]
fn edits_to_live_nodes_mark_the_tree() {
    let mut tree = RenderTree::new();
    let (root, children) = column(&mut tree, &[Size::Px(1.0)]);
    tree.nodes.wanted_size(root, None);
    tree.nodes.dirty = false;
    let sizes = tree.nodes.sizes;
    tree.nodes.relayout(children[0]);
    assert!(tree.nodes.is_dirty());
    assert_ne!(tree.nodes.sizes, sizes);

    tree.remove_element(children[0]);
    tree.nodes.dirty = false;
    tree.nodes.repaint(children[0]);
    assert!(!tree.nodes.is_dirty());
}

#[test]
fn nodes_know_their_root() {
    let mut tree = RenderTree::new();
    let (root, children) = column(&mut tree, &[Size::Px(1.0)]);
    assert_eq!(tree.nodes.root_of(root), Some(root));
    assert_eq!(tree.nodes.root_of(children[0]), Some(root));

    tree.remove_element(root);
    assert_eq!(tree.nodes.root_of(children[0]), None);
}

#[test]
fn only_writes_through_an_element_mark_the_tree() {
    let mut tree = RenderTree::new();
    let id = tree
        .ui()
        .frame(Frame::new(Size::Px(1.0), Size::Px(1.0), BLACK));

    tree.nodes.dirty = false;
    assert!(tree.ui().frame_mut(id).unwrap().visible);
    assert!(!tree.nodes.is_dirty());

    tree.ui().frame_mut(id).unwrap().visible = false;
    assert!(tree.nodes.is_dirty());
}

/// For Miri: marking between writes must not borrow the node.
#[test]
fn an_element_stays_writable_after_marking() {
    let mut tree = RenderTree::new();
    let id = tree
        .ui()
        .frame(Frame::new(Size::Px(1.0), Size::Px(1.0), BLACK));
    let mut ui = tree.ui();
    let mut frame = ui.frame_mut(id).unwrap();

    frame.visible = false;
    frame.relayout();
    frame.visible = true;
    assert!(frame.visible);
}

#[test]
fn the_ui_can_ask_for_a_layout() {
    let mut tree = RenderTree::new();
    tree.nodes.dirty = false;
    tree.ui().relayout();
    assert!(tree.nodes.is_dirty());
}

/// Clicks a frame whose handler is `f`, and returns whether the tree was marked and whether the
/// cached sizes were dropped.
fn click_with(
    f: impl FnMut(
        &mut Ui,
        (
            StyleMut<'_, crate::raw_elements::frame::Style>,
            GeometryMut<'_>,
        ),
    ) + 'static,
) -> (bool, bool) {
    let mut tree = RenderTree::new();
    let mut button = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    button.set_on_click(f);
    let id = tree.ui().frame(button);
    tree.scene.transforms.push(Transform::IDENTITY);
    tree.nodes.node_mut(id.into()).element.geometry_mut().size = Vec2::splat(10.0);
    tree.scene.add_target(Target {
        id: id.into(),
        layer: 0,
        clip: Bounds::EVERYTHING,
        transform: 0,
        area: tree
            .nodes
            .node(id.into())
            .element
            .geometry()
            .area()
            .bounds(),
    });

    tree.nodes.dirty = false;
    let sizes = tree.nodes.sizes;
    assert!(tree.click(Vec2::splat(5.0)));
    (tree.nodes.is_dirty(), tree.nodes.sizes != sizes)
}

#[test]
fn a_handler_marks_the_tree_by_what_it_writes() {
    let read = click_with(|_, (style, geometry)| {
        let _ = (style.radius, geometry.size);
    });
    assert_eq!(read, (false, false));

    let paint = click_with(|_, (mut style, _)| style.radius = 3.0.into());
    assert_eq!(paint, (true, false));

    let layout = click_with(|_, (_, mut geometry)| geometry.offset = Vec2::splat(1.0));
    assert_eq!(layout, (true, true));
}

#[test]
fn there_is_no_raw_window_before_the_window_exists() {
    let mut tree = RenderTree::new();
    // SAFETY: nothing is done with the result
    assert!(unsafe { tree.ui().raw_window() }.is_none());
}

#[test]
fn a_task_of_no_node_runs_and_outlives_nodes() {
    use std::time::{Duration, Instant};

    let mut tree = RenderTree::new();
    let runs = Rc::new(std::cell::Cell::new(0));
    let (once, again) = (runs.clone(), runs.clone());
    let mut ui = tree.ui();
    ui.timeout(Duration::ZERO, move |_| once.set(once.get() + 1));
    let repeating = ui.interval(Duration::ZERO, move |_| again.set(again.get() + 10));

    // removing nodes drops only what belongs to them
    tree.tasks.drop_orphans(&tree.nodes);
    let later = Instant::now() + Duration::from_secs(1);
    assert!(tree.run_tasks(later));
    assert_eq!(runs.get(), 11);

    assert!(tree.ui().cancel(repeating).is_ok());
    assert!(!tree.run_tasks(later + Duration::from_secs(1)));
}

#[test]
fn a_message_handler_runs_only_when_woken_and_in_order() {
    use std::time::Instant;

    let mut tree = RenderTree::new();
    let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = seen.clone();
    let mailbox = tree
        .ui()
        .on_message(move |_, message: u32| sink.borrow_mut().push(message));

    // sent from another thread, which only queues them
    let sender = mailbox.clone();
    std::thread::spawn(move || {
        for message in [1, 2, 3] {
            sender.send(message).unwrap();
        }
    })
    .join()
    .unwrap();
    let now = Instant::now() + std::time::Duration::from_secs(1);
    assert!(!tree.run_tasks(now));
    assert!(seen.borrow().is_empty());

    // what the event loop does when the waker says so
    assert!(tree.tasks.wake(mailbox.task(), Instant::now()));
    assert!(tree.run_tasks(now));
    assert_eq!(*seen.borrow(), [1, 2, 3]);

    // the handler stays, and is idle until the next wake
    assert!(!tree.run_tasks(now));
    mailbox.send(4).unwrap();
    assert!(tree.tasks.wake(mailbox.task(), Instant::now()));
    assert!(tree.run_tasks(now));
    assert_eq!(*seen.borrow(), [1, 2, 3, 4]);
}

#[test]
fn a_message_handler_that_was_cancelled_hands_the_message_back() {
    let mut tree = RenderTree::new();
    let mailbox = tree.ui().on_message(|_, _: String| {});
    assert!(tree.ui().cancel(mailbox.task()).is_ok());
    assert!(!tree.tasks.wake(mailbox.task(), Instant::now()));
    assert_eq!(mailbox.send("late".to_string()), Err("late".to_string()));
}

#[test]
fn a_task_that_waits_to_be_woken_does_not_set_a_deadline() {
    let mut tree = RenderTree::new();
    tree.ui().on_message(|_, _: u8| {});
    assert!(tree.tasks.next_deadline().is_none());
}

#[test]
fn a_scrollbar_is_over_its_content_and_under_popups() {
    let mut tree = RenderTree::new();
    let mut clickable = || {
        let mut frame = Frame::new(Size::Px(100.0), Size::Px(100.0), BLACK);
        frame.set_on_click(|_, _| {});
        tree.ui().frame(frame)
    };
    // a list, an item of it a layer up, and a popup
    let (list, item, popup) = (clickable(), clickable(), clickable());
    for id in [list, item, popup] {
        tree.nodes.node_mut(id.into()).element.geometry_mut().size = Vec2::splat(100.0);
    }
    let geometry = tree.nodes.node_mut(list.into()).element.geometry_mut();
    geometry.scrollable = true;
    geometry.content = Vec2::new(100.0, 400.0);
    let geometry = *geometry;
    let thumb = geometry.thumb(Axis::Vertical).unwrap().center();

    tree.scene.begin(Vec2::ZERO);
    for (id, layer) in [(list, 0), (item, 1)] {
        tree.scene.add_target(Target {
            id: id.into(),
            layer,
            clip: Bounds::EVERYTHING,
            transform: 0,
            area: tree
                .nodes
                .node(id.into())
                .element
                .geometry()
                .area()
                .bounds(),
        });
    }
    // the item is the highest thing inside the list
    let over = Context {
        clip: Bounds::EVERYTHING,
        layer: 1,
        transform: 0,
    };
    tree.scene.push_thumb(list.into(), &geometry, over);
    tree.scene.finish();
    let drawn: Vec<usize> = tree.scene.layers.iter().map(|l| l.rects.len()).collect();
    assert_eq!(drawn, [0, 0, 0, 1]);

    tree.press(thumb);
    assert!(tree.input.dragging.is_some());

    tree.input.dragging = None;
    tree.scene.add_target(Target {
        id: popup.into(),
        layer: 256,
        clip: Bounds::EVERYTHING,
        transform: 0,
        area: tree
            .nodes
            .node(popup.into())
            .element
            .geometry()
            .area()
            .bounds(),
    });
    tree.press(thumb);
    assert!(tree.input.dragging.is_none());
}

#[test]
fn removing_the_focused_node_drops_what_pointed_at_it() {
    let mut tree = RenderTree::new();
    let node = tree
        .ui()
        .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
    tree.set_focus(Some(node.into()));
    tree.input.selection = vec![node.into()];
    tree.input.captured = Some(node.into());
    tree.input.hovered = Some(node.into());

    tree.remove_element(node.into());
    assert!(tree.input.focused.is_none());
    assert!(tree.input.selection.is_empty());
    assert!(tree.input.captured.is_none());
    assert!(tree.input.hovered.is_none());
}

/// Run with `cargo test --release --lib bench_selecting_across -- --ignored --nocapture`.
#[test]
#[ignore = "a benchmark, not a check"]
fn bench_selecting_across() {
    use std::hint::black_box;

    // 200k nodes before the rows, so a walk from the root would pay for them
    const FILLER: usize = 200_000;
    const ROWS: usize = 50_000;
    let mut tree = RenderTree::new();
    let mut texts = Vec::new();
    tree.ui()
        .stack(StackLayout::vertical(Size::Fill, Size::Fill), |ui| {
            ui.stack(StackLayout::vertical(Size::Fill, Size::Fill), |ui| {
                for _ in 0..FILLER {
                    ui.frame(Frame::new(Size::Px(1.0), Size::Px(1.0), BLACK));
                }
            });
            ui.stack(StackLayout::vertical(Size::Fill, Size::Fill), |ui| {
                for _ in 0..ROWS {
                    ui.stack(StackLayout::horizontal(Size::Fill, Size::Px(10.0)), |ui| {
                        texts.push(
                            ui.text(
                                RawText::new("row".into(), Size::Fill, Size::Px(10.0), 10.0, BLACK)
                                    .selectable(true),
                            ),
                        );
                    });
                }
            });
        });

    println!(
        "{:>9} {:>12} {:>12}",
        "texts", "total (us)", "per text (ns)"
    );
    for span in [1usize, 10, 100, 1_000, 10_000, ROWS - 1] {
        let (from, to) = (texts[0], texts[span]);
        let runs = if span >= 10_000 { 20 } else { 2_000 };
        let start = Instant::now();
        for _ in 0..runs {
            black_box(tree.texts_between(black_box(from.into()), black_box(to.into())));
        }
        let each = start.elapsed() / runs;
        println!(
            "{:>9} {:>12.1} {:>12.1}",
            span + 1,
            each.as_secs_f64() * 1e6,
            each.as_secs_f64() * 1e9 / (span + 1) as f64
        );
    }
}

/// Run with `cargo test --release --lib bench_hit_testing -- --ignored --nocapture`.
#[test]
#[ignore = "a benchmark, not a check"]
fn bench_hit_testing() {
    use std::hint::black_box;

    println!(
        "{:>9} {:>14} {:>14} {:>14}",
        "targets", "move (ns)", "press (ns)", "filing (ns/t)"
    );
    for count in [100usize, 1_000, 10_000, 100_000] {
        let mut tree = RenderTree::new();
        let columns = (count as f32).sqrt().ceil() as usize;
        tree.scene.begin(Vec2::splat(columns as f32 * 10.0));
        for i in 0..count {
            let mut frame = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
            frame.set_on_click(|_, _| {});
            frame.set_on_hover(|_, _| {});
            frame.set_on_leave(|_, _| {});
            let id = tree.ui().frame(frame);
            let g = tree.nodes.node_mut(id.into()).element.geometry_mut();
            g.pos = Vec2::new((i % columns) as f32 * 10.0, (i / columns) as f32 * 10.0);
            g.size = Vec2::splat(10.0);
            tree.scene.add_target(Target {
                id: id.into(),
                layer: 0,
                clip: Bounds::EVERYTHING,
                transform: 0,
                area: tree
                    .nodes
                    .node(id.into())
                    .element
                    .geometry()
                    .area()
                    .bounds(),
            });
        }
        // two cells far apart, so every move leaves one node and enters the other
        let a = Vec2::new(5.0, 5.0);
        let b = Vec2::new(columns as f32 * 10.0 - 5.0, columns as f32 * 10.0 - 5.0);

        let rounds = (2_000_000 / count).max(20);
        let time = |mut each: Box<dyn FnMut(&mut RenderTree, Vec2)>, tree: &mut RenderTree| {
            for _ in 0..rounds / 10 + 1 {
                each(tree, a);
                each(tree, b);
            }
            let start = Instant::now();
            for _ in 0..rounds {
                each(tree, black_box(a));
                each(tree, black_box(b));
            }
            start.elapsed().as_nanos() as f64 / (rounds * 2) as f64
        };
        let moved = time(
            Box::new(|tree, at| {
                black_box(tree.hover(at));
                tree.update_cursor(at);
            }),
            &mut tree,
        );
        let pressed = time(
            Box::new(|tree, at| {
                black_box(tree.press(at));
                black_box(tree.release());
            }),
            &mut tree,
        );
        // what filing the targets costs a layout, per target
        let filed: Vec<Target> = std::mem::take(&mut tree.scene.targets);
        let window = Vec2::splat(columns as f32 * 10.0);
        let start = Instant::now();
        let layouts = (200_000 / count).max(3);
        for _ in 0..layouts {
            tree.scene.begin(black_box(window));
            for target in &filed {
                tree.scene.add_target(Target {
                    id: target.id,
                    layer: target.layer,
                    clip: target.clip,
                    transform: target.transform,
                    area: target.area,
                });
            }
        }
        let filing = start.elapsed().as_nanos() as f64 / (layouts * count) as f64;
        println!("{count:>9} {moved:>14.0} {pressed:>14.0} {filing:>14.1}");
    }
}

/// The cells only narrow the targets down, so what they leave out must never be a hit.
#[test]
fn the_cell_grid_finds_what_a_scan_finds() {
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut random = move |range: f32| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 40) as f32 / (1u64 << 24) as f32 * range
    };
    let window = Vec2::new(640.0, 480.0);
    let mut tree = RenderTree::new();
    let mut scene = Scene::default();
    scene.begin(window);
    for i in 0..400 {
        let id = tree
            .ui()
            .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
        let area = Area::new(
            Vec2::new(random(700.0) - 30.0, random(520.0) - 30.0),
            Vec2::new(random(200.0), random(120.0)),
        );
        let mut transform = 0;
        if i % 4 == 0 {
            let mut turned = Transform::IDENTITY.rotated(area.center(), random(360.0));
            // as `Scene::rotate` makes it, so nothing outside the window is hit
            turned.clip = Bounds::new(Vec2::ZERO, window);
            turned.whole = turned.clip;
            transform = scene.transforms.len() as u32;
            scene.transforms.push(turned);
        }
        let clip = if i % 3 == 0 {
            Bounds::new(Vec2::new(100.0, 80.0), Vec2::new(400.0, 300.0))
        } else {
            Bounds::new(Vec2::ZERO, window)
        };
        scene.add_target(Target {
            id: id.into(),
            layer: 0,
            clip,
            transform,
            area: area.bounds(),
        });
    }
    for _ in 0..4000 {
        let cursor = Vec2::new(random(760.0) - 60.0, random(580.0) - 60.0);
        let by_scan: Vec<NodeId> = scene
            .targets
            .iter()
            .filter(|target| scene.hit(target, cursor))
            .map(|target| target.id)
            .collect();
        let by_cell: Vec<NodeId> = scene
            .candidates(cursor)
            .filter(|target| scene.hit(target, cursor))
            .map(|target| target.id)
            .collect();
        assert_eq!(by_cell, by_scan, "at {:?}", cursor.get());
        // and each is found again by its id
        assert!(by_scan.iter().all(|&id| scene.target(id).is_some()));
    }
}

#[test]
fn a_layer_is_kept_as_given_and_counted_from_the_parent_in_layout() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let at = |layer| {
        let mut frame = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
        frame.geometry.layer = layer;
        frame
    };
    let parent = ui.frame(at(3));
    let mut child = None;
    ui.child_of(parent, |ui| child = Some(ui.frame(at(1))));
    // nothing of the parent is baked in, so raising the parent later carries the child
    let layer = |ui: &mut Ui, id| ui.frame_mut(id).map(|f| f.geometry.layer);
    assert_eq!(layer(&mut ui, parent), Some(3));
    assert_eq!(layer(&mut ui, child.unwrap()), Some(1));
}

/// A tree with a GPU but no window, which lays out with text shaped. `None` where there is no
/// GPU to test on.
fn tree_with_gpu(width: u32, height: u32) -> Option<RenderTree> {
    let mut tree = RenderTree::new();
    tree.gpu = Some(Gpu::offscreen(width, height, 1.0).ok()?);
    tree.window.physical = [width, height];
    tree.apply_fonts();
    Some(tree)
}

#[test]
fn layout_hooks_see_fresh_positions_and_defer_edits() {
    let Some(mut tree) = tree_with_gpu(120, 80) else {
        return;
    };
    let first = Vec2::new(10.0, 20.0);
    let next = Vec2::new(30.0, 40.0);
    let node = tree
        .ui()
        .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK).at(first));
    let calls = Rc::new(Cell::new(0));
    let hook = tree.ui().add_on_layout({
        let calls = calls.clone();
        move |ui| {
            let call = calls.get();
            calls.set(call + 1);
            assert_eq!(
                ui.position_of(node),
                Some(if call == 0 { first } else { next })
            );
            if call == 0 {
                ui.frame_mut(node).unwrap().geometry.offset = next;
            }
        }
    });

    assert!(tree.prepare());
    assert_eq!(calls.get(), 1);
    assert_eq!(tree.ui().position_of(node), Some(first));
    assert!(tree.nodes.is_dirty());

    assert!(tree.prepare());
    assert_eq!(calls.get(), 2);
    assert!(!tree.nodes.is_dirty());
    assert!(tree.prepare());
    assert_eq!(calls.get(), 2);

    tree.ui().remove_on_layout(hook);
    tree.ui().relayout();
    assert!(tree.prepare());
    assert_eq!(calls.get(), 2);
}

#[test]
fn a_selection_runs_across_the_texts_between_press_and_cursor() {
    let Some(mut tree) = tree_with_gpu(200, 200) else {
        return;
    };
    let mut ids = Vec::new();
    tree.ui()
        .stack(StackLayout::vertical(Size::Fill, Size::Fill), |ui| {
            for word in ["alpha", "beta", "gamma"] {
                let text = RawText::new(word.into(), Size::Fill, Size::Px(40.0), 20.0, BLACK)
                    .selectable(true);
                ids.push(ui.text(text));
            }
        });
    tree.prepare();

    // from the start of the first to the end of the last
    tree.press(Vec2::new(1.0, 20.0));
    tree.drag(Vec2::new(190.0, 100.0));
    assert_eq!(tree.input.selection, ids);
    assert_eq!(tree.selected_text().as_deref(), Some("alpha\nbeta\ngamma"));

    // back up to the middle one
    tree.drag(Vec2::new(190.0, 60.0));
    assert_eq!(tree.selected_text().as_deref(), Some("alpha\nbeta"));

    // and a new press starts over
    tree.release();
    tree.press(Vec2::new(1.0, 100.0));
    assert_eq!(tree.input.selection, vec![ids[2]]);
}

#[test]
fn a_double_click_selection_grows_by_words_across_texts() {
    let Some(mut tree) = tree_with_gpu(200, 200) else {
        return;
    };
    let mut ids = Vec::new();
    tree.ui()
        .stack(StackLayout::vertical(Size::Fill, Size::Fill), |ui| {
            for text in ["one two", "three four"] {
                let text = RawText::new(text.into(), Size::Fill, Size::Px(40.0), 20.0, BLACK)
                    .selectable(true);
                ids.push(ui.text(text));
            }
        });
    tree.prepare();

    // a double click on "two", dragged into the middle of "three"
    tree.press(Vec2::new(60.0, 20.0));
    tree.release();
    tree.press(Vec2::new(60.0, 20.0));
    assert_eq!(tree.input.clicks, 2);
    tree.drag(Vec2::new(30.0, 60.0));
    assert_eq!(tree.selected_text().as_deref(), Some("two\nthree"));

    // and back up in front of the first text, which keeps the clicked word
    tree.drag(Vec2::new(1.0, 20.0));
    assert_eq!(tree.selected_text().as_deref(), Some("one two"));
}

#[test]
fn a_selection_stays_in_its_text_when_global_select_is_disabled() {
    let Some(mut tree) = tree_with_gpu(200, 200) else {
        return;
    };
    let mut ids = Vec::new();
    tree.ui()
        .stack(StackLayout::vertical(Size::Fill, Size::Fill), |ui| {
            for word in ["alpha", "beta"] {
                let text = RawText::new(word.into(), Size::Fill, Size::Px(40.0), 20.0, BLACK)
                    .selectable(true);
                ids.push(ui.text(text));
            }
        });
    tree.prepare();
    tree.ui().set_global_select(false);

    tree.press(Vec2::new(1.0, 20.0));
    tree.drag(Vec2::new(190.0, 60.0));
    assert_eq!(tree.input.selection, vec![ids[0]]);
    assert_eq!(tree.selected_text().as_deref(), Some("alpha"));
}

#[test]
fn a_selection_across_texts_skips_the_ones_excluded_from_it() {
    let Some(mut tree) = tree_with_gpu(200, 200) else {
        return;
    };
    let mut ids = Vec::new();
    tree.ui()
        .stack(StackLayout::vertical(Size::Fill, Size::Fill), |ui| {
            for (word, out) in [("alpha", false), ("beta", true), ("gamma", false)] {
                let text = RawText::new(word.into(), Size::Fill, Size::Px(40.0), 20.0, BLACK)
                    .selectable(true)
                    .exclude_from_global(out);
                ids.push(ui.text(text));
            }
        });
    tree.prepare();

    tree.press(Vec2::new(1.0, 20.0));
    tree.drag(Vec2::new(190.0, 100.0));
    assert_eq!(tree.input.selection, vec![ids[0], ids[2]]);
    assert_eq!(tree.selected_text().as_deref(), Some("alpha\ngamma"));

    // over the excluded one the selection stays, and a press in it selects only it
    tree.drag(Vec2::new(190.0, 60.0));
    assert_eq!(tree.selected_text().as_deref(), Some("alpha\ngamma"));
    tree.release();
    tree.press(Vec2::new(1.0, 60.0));
    tree.drag(Vec2::new(190.0, 100.0));
    assert_eq!(tree.input.selection, vec![ids[1]]);
}

#[test]
fn the_overlay_outlines_every_visible_node_and_labels_the_pointer() {
    let Some(mut tree) = tree_with_gpu(120, 80) else {
        return;
    };
    let mut hidden = None;
    tree.ui()
        .stack(StackLayout::vertical(Size::Fill, Size::Fill), |ui| {
            ui.frame(Frame::new(Size::Px(40.0), Size::Px(40.0), BLACK));
            hidden = Some(ui.frame(Frame::new(Size::Px(40.0), Size::Px(40.0), BLACK)));
        });
    tree.ui().frame_mut(hidden.unwrap()).unwrap().visible = false;
    tree.prepare();

    // the stack and the frame, and not what is hidden
    let layer = tree.debug_layer(Vec2::splat(-1.0));
    assert_eq!((layer.rects.len(), layer.texts.len()), (2, 0));
    // over the frame: its fill, then the label's background and text
    let layer = tree.debug_layer(Vec2::new(20.0, 20.0));
    assert_eq!((layer.rects.len(), layer.texts.len()), (4, 1));
}

#[test]
fn block_under_stops_clicks_and_hover_from_reaching_what_is_behind() {
    let mut tree = RenderTree::new();
    let (clicks, hovers) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let mut frame = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    let count = clicks.clone();
    frame.set_on_click(move |_, _| count.set(count.get() + 1));
    let count = hovers.clone();
    frame.set_on_hover(move |_, _| count.set(count.get() + 1));
    let behind = tree.ui().frame(frame);
    // takes the cursor only, so neither a click nor hover
    let mut cover = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    cover.cursor = Some(crate::utils::Cursor::Click);
    let cover = tree.ui().frame(cover);
    let selectable =
        RawText::new("text".into(), Size::Px(10.0), Size::Px(10.0), 10.0, BLACK).selectable(true);
    let text = tree.ui().text(selectable);
    let at = Vec2::splat(5.0);

    // a frame on top blocks by default
    targets(&mut tree, &[behind.into(), cover.into()]);
    assert!(!tree.click(at) && !tree.hover(at));
    assert_eq!((clicks.get(), hovers.get()), (0, 0));

    // and so does selectable text
    targets(&mut tree, &[behind.into(), text.into()]);
    assert!(!tree.click(at) && !tree.hover(at));
    assert_eq!((clicks.get(), hovers.get()), (0, 0));

    // with it off, both reach the frame behind
    frame_of(&mut tree, cover.into()).block_under = false;
    targets(&mut tree, &[behind.into(), cover.into()]);
    assert!(tree.click(at) && tree.hover(at));
    assert_eq!((clicks.get(), hovers.get()), (1, 1));
}

#[test]
fn a_wrapper_marks_by_the_part_it_borrows() {
    let mut tree = RenderTree::new();
    let frame = tree
        .ui()
        .frame(Frame::new(Size::Px(1.0), Size::Px(1.0), BLACK));
    let text = tree.ui().text(crate::raw_elements::text::RawText::new(
        String::new(),
        Size::Px(1.0),
        Size::Px(1.0),
        16.0,
        BLACK,
    ));
    let (dirty, sizes) = (
        |tree: &RenderTree| tree.nodes.is_dirty(),
        |tree: &RenderTree| tree.nodes.sizes,
    );

    tree.nodes.dirty = false;
    let before = sizes(&tree);
    tree.ui()
        .frame_mut(frame)
        .unwrap()
        .borrow_mut_style()
        .radius = 2.0.into();
    assert!(dirty(&tree) && sizes(&tree) == before);

    // a geometry write after a style write still asks for the layout
    {
        let mut ui = tree.ui();
        let mut wrapper = ui.frame_mut(frame).unwrap();
        wrapper.borrow_mut_style().radius = 3.0.into();
        wrapper.borrow_mut_geometry().offset = Vec2::splat(1.0);
    }
    assert!(sizes(&tree) > before);

    tree.nodes.dirty = false;
    let before = sizes(&tree);
    tree.ui()
        .text_mut(text)
        .unwrap()
        .borrow_mut_style()
        .font_size = 20.0;
    assert!(dirty(&tree) && sizes(&tree) > before);
}

#[test]
fn a_scale_set_by_the_user_wins_over_the_display_until_reset() {
    let mut tree = RenderTree::new();
    tree.window.physical = [800, 600];
    tree.rescale(2.0);
    assert_eq!(
        (tree.ui().scale_factor(), tree.window.size()),
        (2.0, Vec2::new(400.0, 300.0))
    );

    tree.ui().set_scale_factor(4.0);
    assert_eq!(
        (tree.ui().scale_factor(), tree.window.size()),
        (4.0, Vec2::new(200.0, 150.0))
    );
    assert_eq!(tree.ui().display_scale_factor(), 2.0);

    // moving to another display does not undo it
    tree.rescale(1.0);
    assert_eq!(tree.ui().scale_factor(), 4.0);

    // nonsense is ignored
    for bad in [0.0, -1.0, f32::NAN, f32::INFINITY, 0.1, 9.0] {
        tree.ui().set_scale_factor(bad);
    }
    assert_eq!(tree.ui().scale_factor(), 4.0);

    tree.nodes.dirty = false;
    tree.ui().reset_scale_factor();
    assert_eq!(
        (tree.ui().scale_factor(), tree.window.size()),
        (1.0, Vec2::new(800.0, 600.0))
    );
    assert!(tree.nodes.dirty, "the window is drawn again");
}

#[test]
fn children_can_be_changed_by_index_whatever_they_are() {
    let mut tree = RenderTree::new();
    let row = StackLayout::horizontal(Size::Auto, Size::Auto);
    let (mut frame, mut text) = (NodeId::DEAD, NodeId::DEAD);
    let root = tree.ui().stack(row, |ui| {
        frame = ui
            .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK))
            .into();
        let size = Size::Px(10.0);
        text = ui
            .text(RawText::new("a".to_string(), size, size, 14.0, BLACK))
            .into();
        ui.stack(StackLayout::vertical(Size::Auto, Size::Auto), |_| {});
    });
    let mut ui = tree.ui();
    assert_eq!(ui.children(root)[..2], [frame, text]);
    assert_eq!(ui.children(root).len(), 3);
    assert!(ui.child_mut(root, 3).is_none());
    assert!(ui.children(NodeId::DEAD).is_empty() && ui.child_mut(NodeId::DEAD, 0).is_none());

    // reading marks nothing
    tree.nodes.dirty = false;
    let mut ui = tree.ui();
    let Some(ElementMut::Frame(read)) = ui.child_mut(root, 0) else {
        panic!("not a frame");
    };
    assert_eq!(read.geometry.width, Size::Px(10.0));
    assert!(!tree.nodes.is_dirty());

    let mut ui = tree.ui();
    for i in 0..ui.children(root).len() {
        match ui.child_mut(root, i) {
            Some(ElementMut::Frame(mut f)) => f.geometry.width = Size::Px(20.0),
            Some(ElementMut::Text(mut t)) => t.style.font_size = 20.0,
            Some(ElementMut::Stack(mut s)) => s.gap = 5.0,
            _ => panic!("no such child was added"),
        }
    }
    assert!(tree.nodes.is_dirty());
    let mut ui = tree.ui();
    assert_eq!(ui.frame_mut(frame).unwrap().geometry.width, Size::Px(20.0));
    assert_eq!(ui.text_mut(text).unwrap().style.font_size, 20.0);
}

#[test]
fn every_live_element_is_visited_once() {
    let mut tree = RenderTree::new();
    let (root, children) = column(&mut tree, &[Size::Px(1.0), Size::Px(2.0), Size::Px(3.0)]);
    let popup = tree
        .ui()
        .frame(Frame::new(Size::Fill, Size::Fill, BLACK).visible(false));
    // a slot left empty, and one used again
    let _ = tree.ui().remove_element(children[0]);
    let _ = tree.ui().remove_element(children[1]);
    let size = Size::Px(10.0);
    let text = RawText::new("a".to_string(), size, size, 14.0, BLACK);
    let text = tree.ui().text(text);

    // reading marks nothing
    tree.nodes.dirty = false;
    let mut seen = Vec::new();
    tree.ui().all_elements_mut(|id, _| seen.push(id));
    assert!(!tree.nodes.is_dirty());
    assert_eq!(seen.len(), 4);
    assert!(
        [root, children[2], popup.into(), text.into()]
            .iter()
            .all(|id| seen.contains(id))
    );

    tree.ui().all_elements_mut(|_, element| match element {
        ElementMut::Frame(mut f) => f.geometry.width = Size::Px(7.0),
        ElementMut::Text(mut t) => t.style.font_size = 20.0,
        _ => {}
    });
    assert!(tree.nodes.is_dirty());
    let mut ui = tree.ui();
    for id in [children[2], popup.into()] {
        assert_eq!(ui.frame_mut(id).unwrap().geometry.width, Size::Px(7.0));
    }
    assert_eq!(ui.text_mut(text).unwrap().style.font_size, 20.0);
}

#[test]
fn a_message_handler_made_with_its_window_can_be_woken() {
    let mut tree = RenderTree::new();
    let (waker, woken) = crate::app::Waker::detached();
    tree.waker = waker;
    let got = Rc::new(Cell::new(0));
    let seen = got.clone();
    let mut mailbox = None;
    tree.ui().open_window(WindowOptions::default(), |ui| {
        mailbox = Some(ui.on_message(move |_, message| seen.set(message)));
    });
    let mailbox = mailbox.unwrap();
    mailbox.send(7).unwrap();
    assert_eq!(woken.try_recv(), Ok(mailbox.task()));

    // the event loop read that before the window was there, so opening it wakes everything
    let Some(Request::Open(mut child, _)) = tree.requests.pop() else {
        panic!("no window asked for");
    };
    child.tasks.wake_all(Instant::now());
    child.run_tasks(Instant::now());
    assert_eq!(got.get(), 7);
}

#[test]
fn a_drag_ends_when_its_release_will_not_arrive() {
    use crate::raw_elements::events::DragPhase;
    let mut tree = RenderTree::new();
    let last = Rc::new(Cell::new(None));
    let seen = last.clone();
    let mut frame = Frame::new(Size::Px(100.0), Size::Px(100.0), BLACK);
    frame.set_on_drag(move |_, _, drag| seen.set(Some(drag.phase)));
    let id = tree.ui().frame(frame);
    targets(&mut tree, &[id.into()]);

    tree.press(Vec2::splat(5.0));
    tree.drop_mouse();
    assert!(matches!(last.take(), Some(DragPhase::End)));
    assert!(!tree.drag(Vec2::splat(50.0)));
    assert!(last.take().is_none());
}

#[test]
fn scrolling_to_the_end_counts_wrapped_texts_never_seen() {
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let words = "one two three four five six seven eight nine ten ".repeat(4);
    let text = || RawText::new(words.clone(), Size::Fill, Size::Auto, 14.0, BLACK);
    let page = StackLayout::vertical(Size::Px(150.0), Size::Px(200.0)).scrollable(true);
    let mut rows = Vec::new();
    let page = tree.ui().stack(page, |ui| {
        for i in 0..40 {
            // on its own, and inside a row of its own
            rows.push(if i % 2 == 0 {
                ui.text(text()).id
            } else {
                ui.stack(StackLayout::vertical(Size::Fill, Size::Auto), |ui| {
                    ui.text(text());
                })
                .id
            });
        }
    });
    tree.ui().set_scroll(page, (0.0, f32::MAX));
    tree.prepare();
    assert!(!tree.nodes.is_dirty(), "took more than one frame");

    let bottom = |tree: &mut RenderTree| {
        let last = tree.ui().area(rows[39]).unwrap();
        assert!(last.size.y() > 60.0, "not wrapped: {last:?}");
        last.end().y()
    };
    assert_eq!(bottom(&mut tree), 200.0);

    // narrower, so every text gets higher, the ones out of view too
    tree.ui().stack_mut(page).unwrap().geometry.width = Size::Px(100.0);
    tree.ui().set_scroll(page, (0.0, f32::MAX));
    tree.prepare();
    assert!(!tree.nodes.is_dirty(), "took more than one frame");
    assert_eq!(bottom(&mut tree), 200.0);
}

#[test]
fn a_node_is_scrolled_into_view_wherever_it_is() {
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let square = |side: f32| Frame::new(Size::Px(side), Size::Px(side), BLACK);
    let list = |height| StackLayout::vertical(Size::Px(100.0), Size::Px(height)).scrollable(true);
    // twenty lists of ten rows, in a list of their own
    let (mut lists, mut rows) = (Vec::new(), Vec::new());
    let page = tree.ui().stack(list(200.0), |ui| {
        for _ in 0..20 {
            lists.push(ui.stack(list(60.0), |ui| {
                rows.extend((0..10).map(|_| ui.frame(square(20.0))));
            }));
        }
    });
    let settle = |tree: &mut RenderTree| {
        tree.prepare();
        assert!(!tree.nodes.is_dirty(), "took more than one frame");
        assert!(tree.nodes.reveal.is_none());
    };
    let scroll = |tree: &mut RenderTree, id| tree.ui().scroll_of(id).unwrap().get();

    // never seen: both lists scroll, each no further than it has to
    assert!(tree.ui().scroll_to(rows[107]).is_ok());
    settle(&mut tree);
    assert_eq!(scroll(&mut tree, lists[10]), [0.0, 100.0]);
    assert_eq!(scroll(&mut tree, page), [0.0, 10.0 * 60.0 + 60.0 - 200.0]);
    assert_eq!(tree.ui().area(rows[107]).unwrap().end().y(), 200.0);
    // what can be seen already stays where it is
    let _ = tree.ui().scroll_to(rows[106]);
    settle(&mut tree);
    assert_eq!(scroll(&mut tree, lists[10]), [0.0, 100.0]);
    // back up
    let _ = tree.ui().scroll_to(rows[0]);
    settle(&mut tree);
    assert_eq!(scroll(&mut tree, page), [0.0, 0.0]);

    // just added, and larger than the list: from its start
    let mut large = NodeId::DEAD;
    tree.ui()
        .child_of(page, |ui| large = ui.frame(square(500.0)).into());
    let _ = tree.ui().scroll_to(large);
    settle(&mut tree);
    assert_eq!(tree.ui().area(large).unwrap().pos.y(), 0.0);
    // only down, as the list does not scroll sideways
    assert_eq!(scroll(&mut tree, page), [0.0, 1200.0]);

    // the wheel is free again afterwards
    tree.ui().set_scroll(page, (0.0, 30.0));
    settle(&mut tree);
    assert_eq!(scroll(&mut tree, page), [0.0, 30.0]);

    // hidden, or gone
    tree.ui().frame_mut(large).unwrap().visible = false;
    let _ = tree.ui().scroll_to(large);
    settle(&mut tree);
    assert_eq!(scroll(&mut tree, page), [0.0, 30.0]);
    let _ = tree.ui().remove_element(large);
    assert!(tree.ui().scroll_to(large).is_err());
}

#[test]
fn the_scroll_to_a_node_is_known_without_scrolling() {
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    assert_eq!(RenderTree::new().ui().scroll_offset_at(NodeId::DEAD), None);
    let words = "one two three four five six seven eight nine ten ".repeat(4);
    let mut rows = Vec::new();
    let page = StackLayout::vertical(Size::Px(150.0), Size::Px(200.0)).scrollable(true);
    let page = tree.ui().stack(page, |ui| {
        for _ in 0..40 {
            // wrapped, and in a row of its own
            ui.stack(StackLayout::vertical(Size::Fill, Size::Auto), |ui| {
                let text = RawText::new(words.clone(), Size::Fill, Size::Auto, 14.0, BLACK);
                rows.push(ui.text(text));
            });
        }
    });
    tree.prepare();

    // the answer is where `scroll_to` ends up, from anywhere, and asking moves nothing
    for row in [30, 5, 39, 38, 0] {
        let before = tree.ui().scroll_of(page).unwrap();
        let shown = tree.ui().area(rows[0]).unwrap();
        let to = tree.ui().scroll_offset_at(rows[row]).unwrap();
        assert_eq!(tree.ui().scroll_offset_at(rows[row]), Some(to));
        assert_eq!(tree.ui().scroll_of(page), Some(before));
        assert!(!tree.nodes.is_dirty());
        if row != 0 {
            assert_eq!(tree.ui().area(rows[0]), Some(shown));
        }

        let _ = tree.ui().scroll_to(rows[row]);
        while tree.nodes.is_dirty() {
            tree.prepare();
        }
        assert_eq!(tree.ui().scroll_of(page), Some(to), "row {row}");
        assert_eq!(tree.ui().scroll_offset_at(rows[row]), Some(to));
    }

    // one that was only just added
    let mut added = NodeId::DEAD;
    tree.ui().child_of(page, |ui| {
        added = ui
            .frame(Frame::new(Size::Px(10.0), Size::Px(50.0), BLACK))
            .into();
    });
    let to = tree.ui().scroll_offset_at(added);
    let _ = tree.ui().scroll_to(added);
    tree.prepare();
    assert_eq!(tree.ui().scroll_of(page), to);

    // nothing around it scrolls, or it is not there
    assert_eq!(tree.ui().scroll_offset_at(page), None);
    tree.ui().frame_mut(added).unwrap().visible = false;
    assert_eq!(tree.ui().scroll_offset_at(added), None);
}

#[test]
fn a_section_is_scrolled_to_the_top() {
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let mut rows = Vec::new();
    let page = StackLayout::vertical(Size::Px(100.0), Size::Px(200.0)).scrollable(true);
    let page = tree.ui().stack(page, |ui| {
        let row = || Frame::new(Size::Px(20.0), Size::Px(50.0), BLACK);
        rows.extend((0..20).map(|_| ui.frame(row())));
    });
    tree.prepare();
    // one in view already, one further down, and one too close to the end
    for (row, to) in [(2, 100.0), (10, 500.0), (19, 800.0)] {
        let offset = tree.ui().scroll_offset_at_top(rows[row]);
        assert!(tree.ui().scroll_to_top(rows[row]).is_ok());
        tree.prepare();
        assert!(!tree.nodes.is_dirty());
        assert_eq!(tree.ui().scroll_of(page).unwrap().get(), [0.0, to]);
        assert_eq!(offset, tree.ui().scroll_of(page));
    }
}

#[test]
fn a_wrapped_text_is_scrolled_to_where_it_ends_up() {
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let words = "one two three four five six seven eight nine ten ".repeat(4);
    let mut rows = Vec::new();
    let page = StackLayout::vertical(Size::Px(150.0), Size::Px(200.0)).scrollable(true);
    tree.ui().stack(page, |ui| {
        rows.extend((0..40).map(|_| {
            let text = RawText::new(words.clone(), Size::Fill, Size::Auto, 14.0, BLACK);
            ui.text(text)
        }));
    });
    let _ = tree.ui().scroll_to(rows[30]);
    for _ in 0..3 {
        tree.prepare();
    }
    assert!(!tree.nodes.is_dirty());
    let area = tree.ui().area(rows[30]).unwrap();
    assert!(area.size.y() > 60.0, "not wrapped: {area:?}");
    assert!((area.end().y() - 200.0).abs() < 0.5, "{area:?}");
}

#[test]
fn the_system_theme_is_told_once_and_when_it_changes() {
    use crate::Theme;

    let mut tree = RenderTree::new();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    tree.ui()
        .on_system_theme(move |_, theme| log.borrow_mut().push(theme));
    // `None` where the system does not tell
    let (dark, light) = (Some(Theme::Dark), Some(Theme::Light));
    for theme in [None, dark, dark, light] {
        tree.window.theme = theme;
        assert_eq!(tree.ui().system_theme(), theme);
        tree.run_hooks(|hooks| &hooks.draw);
    }
    assert_eq!(*seen.borrow(), [Theme::Dark, Theme::Light]);
}

#[test]
fn the_wheel_goes_to_the_highest_layer_first() {
    let mut tree = RenderTree::new();
    // the higher one was added, and so painted, first
    let (above, below) = (
        tree.ui()
            .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK)),
        tree.ui()
            .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK)),
    );
    targets(&mut tree, &[above.into(), below.into()]);
    tree.scene.targets.clear();
    for (id, layer) in [(above, 5), (below, 0)] {
        let geometry = tree.nodes.node_mut(id.into()).element.geometry_mut();
        geometry.scrollable = true;
        geometry.content = Vec2::splat(500.0);
        let area = geometry.area().bounds();
        tree.scene.add_target(Target {
            id: id.into(),
            layer,
            clip: Bounds::EVERYTHING,
            transform: 0,
            area,
        });
    }
    let scrolls =
        |tree: &mut RenderTree| [above, below].map(|id| tree.ui().scroll_of(id).unwrap().y());
    tree.scroll(Vec2::splat(5.0), Vec2::new(0.0, 30.0));
    assert_eq!(scrolls(&mut tree), [30.0, 0.0]);

    // one that does not scroll, but blocks, keeps it from what is behind
    let frame = frame_of(&mut tree, above.into());
    frame.geometry.scrollable = false;
    frame.blocks_input = true;
    tree.scroll(Vec2::splat(5.0), Vec2::new(0.0, 30.0));
    assert_eq!(scrolls(&mut tree), [30.0, 0.0]);
}

#[test]
fn a_frame_can_have_several_updates() {
    let mut tree = RenderTree::new();
    let (_, frames) = column(&mut tree, &[Size::Px(10.0); 2]);
    let log = Rc::new(Cell::new(0));
    // each run adds its digit, so the log shows the order as well
    let digit = |digit: u32| {
        let log = log.clone();
        move |_: &mut Ui, _: NodeId| log.set(log.get() * 10 + digit)
    };
    let mut ui = tree.ui();
    let first = ui.on_update(frames[0], digit(1)).unwrap();
    // removes one that already ran, which must not skip the next
    ui.on_update(frames[0], move |ui, _| ui.remove_on_update(first))
        .unwrap();
    ui.on_update(frames[0], digit(2)).unwrap();
    ui.on_update(frames[1], digit(3)).unwrap();
    tree.run_updates();
    assert_eq!(log.replace(0), 123);
    tree.run_updates();
    assert_eq!(log.replace(0), 23);

    // a node removed by an earlier handler does not run, and its handlers are freed
    let other = frames[1];
    tree.ui().on_update(frames[0], digit(4)).unwrap();
    tree.ui()
        .on_update(frames[0], move |ui, _| {
            let _ = ui.remove_element(other);
        })
        .unwrap();
    tree.ui().on_update(other, digit(5)).unwrap();
    tree.run_updates();
    let ran = log.replace(0);
    tree.run_updates();
    assert_eq!((ran, log.replace(0)), (234, 24));
    assert!(tree.ui().on_update(other, digit(6)).is_none());
}

#[test]
fn every_kind_of_node_has_updates() {
    let mut tree = RenderTree::new();
    let (width, height) = (Size::Px(80.0), Size::Px(24.0));
    let mut ui = tree.ui();
    let nodes = [
        ui.frame(Frame::new(width, height, BLACK)).id,
        ui.text(RawText::new("0".into(), width, height, 16.0, BLACK))
            .id,
        ui.stack(StackLayout::vertical(width, height), |_| {}).id,
        ui.grid(GridLayout::new(width, height), |_| {}).id,
    ];
    let ran = Rc::new(RefCell::new(Vec::new()));
    for id in nodes {
        let ran = ran.clone();
        ui.on_update(id, move |_, id| ran.borrow_mut().push(id));
    }
    tree.run_updates();
    assert!(*ran.borrow() == nodes);
}

#[test]
fn an_id_is_stale_once_its_node_is_gone() {
    let mut tree = RenderTree::new();
    let (root, frames) = column(&mut tree, &[Size::Px(10.0); 2]);
    frame_of(&mut tree, frames[1]).visible = false;
    let mut ui = tree.ui();
    assert!(!ui.is_stale(root) && !ui.is_stale(frames[0]) && !ui.is_stale(frames[1]));
    assert!(ui.is_stale(NodeId::DEAD));

    let _ = ui.remove_element(frames[0]);
    assert!(ui.is_stale(frames[0]) && !ui.is_stale(frames[1]));
    // a new node in the same slot does not bring the id back
    let next = ui.frame(clickable());
    assert_eq!(next.id.index, frames[0].index);
    assert!(ui.is_stale(frames[0]) && !ui.is_stale(next));
    // what was under a removed node goes too
    let _ = ui.remove_element(root);
    assert!(ui.is_stale(root) && ui.is_stale(frames[1]));
}

#[test]
fn an_update_can_remove_itself() {
    let mut tree = RenderTree::new();
    let (_, frames) = column(&mut tree, &[Size::Px(10.0)]);
    let runs = Rc::new(Cell::new(0));
    let hook = Rc::new(Cell::new(None));
    let (count, own) = (runs.clone(), hook.clone());
    let id = tree.ui().on_update(frames[0], move |ui, _| {
        count.set(count.get() + 1);
        ui.remove_on_update(own.get().unwrap());
    });
    hook.set(id);
    tree.run_updates();
    tree.run_updates();
    assert_eq!(runs.get(), 1);
    // the handler is freed too
    assert_eq!(Rc::strong_count(&runs), 1);
}

/// A scrolling frame of 10 by 10 with 5000 of content, under `Vec2::splat(5.0)`.
fn scroller(tree: &mut RenderTree) -> NodeId {
    let id = tree
        .ui()
        .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
    targets(tree, &[id.into()]);
    let geometry = tree.nodes.node_mut(id.into()).element.geometry_mut();
    geometry.scrollable = true;
    geometry.content = Vec2::new(10.0, 5000.0);
    id.into()
}

/// Ten moves of `by`, 10 ms apart, and the fingers lifted `wait` after the last.
fn flick(tree: &mut RenderTree, by: f32, start: Instant, wait: Duration) -> Instant {
    let (at, wheel) = (Vec2::splat(5.0), Vec2::new(0.0, by));
    let mut now = start;
    for i in 0..10 {
        now = start + Duration::from_millis(10 * i);
        let phase = if i == 0 {
            TouchPhase::Started
        } else {
            TouchPhase::Moved
        };
        tree.scroll(at, wheel);
        tree.finger_scroll(phase, at, wheel, now);
    }
    now += wait;
    tree.finger_scroll(TouchPhase::Ended, at, Vec2::ZERO, now);
    now
}

/// Runs the glide to its end, a frame every `frame`, and returns where it stopped.
fn settle(tree: &mut RenderTree, id: NodeId, mut now: Instant, frame: Duration) -> f32 {
    for _ in 0..2000 {
        now += frame;
        tree.glide(now);
        if !tree.input.touchpad.gliding() {
            return tree.ui().scroll_of(id).unwrap().y();
        }
    }
    panic!("the glide never ended");
}

#[test]
fn a_finger_scroll_glides_the_same_way_at_any_frame_rate() {
    let ends = [4, 16].map(|frame| {
        let mut tree = RenderTree::new();
        let id = scroller(&mut tree);
        let now = flick(&mut tree, 10.0, Instant::now(), Duration::from_millis(8));
        assert_eq!(tree.ui().scroll_of(id).unwrap().y(), 100.0);
        settle(&mut tree, id, now, Duration::from_millis(frame))
    });
    // 1000 pixels a second for 0.325 seconds, less the slow end that is cut off
    assert!(
        ends.iter().all(|end| (410.0..=425.0).contains(end)),
        "{ends:?}"
    );
    assert!((ends[0] - ends[1]).abs() < 1.0, "{ends:?}");
}

#[test]
fn a_smooth_wheel_arrives_where_its_notches_add_up_to() {
    let mut tree = RenderTree::new();
    let id = scroller(&mut tree);
    let now = Instant::now();
    let (at, notch) = (Vec2::splat(5.0), Vec2::new(0.0, 40.0));
    assert!(tree.smooth_scroll(at, notch, now));
    assert!(tree.smooth_scroll(at, notch, now));
    assert_eq!(tree.ui().scroll_of(id).unwrap().y(), 0.0);
    let end = settle(&mut tree, id, now, Duration::from_millis(16));
    assert!((end - 80.0).abs() < 0.01, "{end}");
}

#[test]
fn a_glide_needs_moving_fingers_and_ends_at_the_end() {
    let mut tree = RenderTree::new();
    let id = scroller(&mut tree);
    let start = Instant::now();
    flick(&mut tree, 10.0, start, Duration::from_millis(80));
    assert!(!tree.input.touchpad.gliding(), "the fingers were still");

    let now = flick(&mut tree, 10.0, start, Duration::from_millis(8));
    // the other axis ends on its own
    tree.finger_scroll(TouchPhase::Ended, Vec2::splat(5.0), Vec2::ZERO, now);
    assert!(tree.input.touchpad.gliding());
    // and fingers that scroll again take over
    tree.finger_scroll(TouchPhase::Started, Vec2::splat(5.0), Vec2::ZERO, now);
    assert!(!tree.input.touchpad.gliding());

    // up to the top, where the first frame that moves nothing ends it
    let now = flick(&mut tree, -25.0, start, Duration::from_millis(8));
    let frame = Duration::from_millis(16);
    assert!(!tree.glide(now + frame));
    assert!(!tree.input.touchpad.gliding());
    assert_eq!(tree.ui().scroll_of(id).unwrap().y(), 0.0);
}

#[test]
fn a_glide_stays_with_what_was_scrolled() {
    let mut tree = RenderTree::new();
    let id = scroller(&mut tree);
    let now = flick(&mut tree, 10.0, Instant::now(), Duration::from_millis(8));
    // something else comes under the pointer
    let other = scroller(&mut tree);
    assert!(tree.glide(now + Duration::from_millis(16)));
    assert!(tree.ui().scroll_of(id).unwrap().y() > 100.0);
    assert_eq!(tree.ui().scroll_of(other).unwrap().y(), 0.0);

    // and it ends with its node
    let _ = tree.ui().remove_element(id);
    assert!(!tree.glide(now + Duration::from_millis(32)));
    assert!(!tree.input.touchpad.gliding());
}

/// A `scroller` that can be dragged, full of a row that counts its clicks.
fn draggable(tree: &mut RenderTree) -> (NodeId, Rc<Cell<i32>>) {
    let id = scroller(tree);
    let clicks = Rc::new(Cell::new(0));
    let count = clicks.clone();
    let mut row = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    row.set_on_click(move |_, _| count.set(count.get() + 1));
    let mut row_id = None;
    let _ = tree.ui().child_of(id, |ui| row_id = Some(ui.frame(row).id));
    targets(tree, &[id, row_id.unwrap()]);
    let geometry = tree.nodes.node_mut(id).element.geometry_mut();
    geometry.drag_scroll = true;
    // it would be under the pointer
    geometry.scroll_bar = false;
    tree.clock.held = Some(Instant::now());
    (id, clicks)
}

fn wait(tree: &mut RenderTree, millis: u64) -> Instant {
    let now = tree.clock.now() + Duration::from_millis(millis);
    tree.clock.held = Some(now);
    now
}

#[test]
fn a_drag_scrolls_and_a_press_that_stays_clicks() {
    let mut tree = RenderTree::new();
    let (id, clicks) = draggable(&mut tree);
    let (at, left) = (Vec2::splat(5.0), MouseButton::Left);
    tree.button(left, true, at);
    assert_eq!(clicks.get(), 0);
    tree.pointer_moved(at + Vec2::new(0.0, 2.0));
    tree.button(left, false, at);
    assert_eq!(clicks.get(), 1);
    assert_eq!(tree.ui().scroll_of(id).unwrap().y(), 0.0);

    tree.button(left, true, at);
    for i in 1..=5 {
        wait(&mut tree, 10);
        tree.pointer_moved(at - Vec2::new(0.0, 10.0 * i as f32));
    }
    assert_eq!(tree.ui().scroll_of(id).unwrap().y(), 50.0);
    tree.button(left, false, at);
    assert_eq!(clicks.get(), 1);
    let now = wait(&mut tree, 16);
    assert!(tree.glide(now), "it goes on");

    // catching it is not a click, and neither is a release that never came
    tree.button(left, true, at);
    tree.button(left, false, at);
    assert!(!tree.input.touchpad.gliding());
    tree.button(left, true, at);
    tree.drop_mouse();
    assert_eq!(clicks.get(), 1);
}

#[test]
fn the_glide_after_a_drag_lasts_as_long_as_set() {
    let ends = [(0, None), (500, None), (1000, None), (0, Some(1000))].map(|(millis, own)| {
        let mut tree = RenderTree::new();
        let (id, _) = draggable(&mut tree);
        tree.ui()
            .set_drag_scroll_time(Duration::from_millis(millis));
        let geometry = tree.nodes.node_mut(id).element.geometry_mut();
        geometry.drag_scroll_time = own.map(Duration::from_millis);
        let at = Vec2::splat(5.0);
        tree.button(MouseButton::Left, true, at);
        for i in 1..=5 {
            wait(&mut tree, 10);
            tree.pointer_moved(at - Vec2::new(0.0, 10.0 * i as f32));
        }
        tree.button(MouseButton::Left, false, at);
        let now = tree.clock.now();
        settle(&mut tree, id, now, Duration::from_millis(16))
    });
    assert_eq!(ends[0], 50.0, "zero stops at once");
    assert_eq!(ends[3], ends[2], "its own time goes before the window's");
    // twice the time goes twice as far
    let ratio = (ends[2] - 50.0) / (ends[1] - 50.0);
    assert!((ratio - 2.0).abs() < 0.1, "{ends:?}");
}

#[test]
fn an_inner_drag_is_kept_from_the_scrolling() {
    let mut tree = RenderTree::new();
    let (id, _) = draggable(&mut tree);
    let row = tree.nodes.node(id).children[0];
    let drags = Rc::new(Cell::new(0));
    let count = drags.clone();
    frame_of(&mut tree, row).set_on_drag(move |_, _, _| count.set(count.get() + 1));
    let at = Vec2::splat(5.0);
    tree.button(MouseButton::Left, true, at);
    tree.pointer_moved(at - Vec2::new(0.0, 50.0));
    assert_eq!(tree.ui().scroll_of(id).unwrap().y(), 0.0);
    assert_eq!(drags.get(), 2, "its start and its move");
}

#[test]
fn the_middle_button_scrolls_faster_further_away() {
    let mut tree = RenderTree::new();
    let (id, clicks) = draggable(&mut tree);
    let (at, middle) = (Vec2::splat(5.0), MouseButton::Middle);
    let scroll = |tree: &mut RenderTree| tree.ui().scroll_of(id).unwrap().y();
    tree.button(middle, true, at);
    assert!(!tree.input.touchpad.autoscrolling(), "it is off");
    tree.button(middle, false, at);

    // a click keeps it going, 50 px past the dead zone for 0.1 seconds
    tree.ui().set_autoscroll(true);
    tree.button(middle, true, at);
    tree.button(middle, false, at);
    assert!(!tree.input.touchpad.gliding(), "no frames while it stands");
    tree.pointer_moved(at + Vec2::new(0.0, 60.0));
    let now = wait(&mut tree, 100);
    assert!(tree.glide(now));
    assert!((scroll(&mut tree) - 50.0).abs() < 0.01);

    // the press that ends it clicks nothing
    tree.button(MouseButton::Left, true, at);
    tree.button(MouseButton::Left, false, at);
    assert!(!tree.input.touchpad.autoscrolling());
    assert_eq!(clicks.get(), 0);

    // held, it ends with the button, also at the end of the content
    tree.button(middle, true, at);
    let up = at - Vec2::new(0.0, 500.0);
    tree.pointer_moved(up);
    for _ in 0..2 {
        let now = wait(&mut tree, 1000);
        tree.glide(now);
    }
    assert_eq!(scroll(&mut tree), 0.0);
    assert!(!tree.input.touchpad.gliding());
    tree.button(middle, false, up);
    assert!(!tree.input.touchpad.autoscrolling());
}

#[test]
fn a_pinch_goes_down_until_it_is_used() {
    let mut tree = RenderTree::new();
    let zoom = Rc::new(Cell::new(1.0));
    let ids = [true, false].map(|used| {
        let mut frame = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
        let zoom = zoom.clone();
        frame.set_on_pinch(move |_, _, pinch| {
            assert_eq!(pinch.local.get(), [5.0, 5.0]);
            if used {
                zoom.set(zoom.get() * pinch.scale);
            }
            used
        });
        tree.ui().frame(frame).id
    });
    targets(&mut tree, &ids);
    let at = Vec2::splat(5.0);

    // the system adds up what the handler multiplies
    tree.start_pinch(at);
    for added in [0.5, 0.5, f32::NAN, 1.0] {
        tree.move_pinch(added, at);
    }
    assert!((zoom.get() - 3.0).abs() < 1e-5, "{}", zoom.get());
}

#[test]
fn a_touchpad_gesture_stays_with_the_node_it_started_on() {
    let mut tree = RenderTree::new();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let ids = [0, 1].map(|i| {
        let mut frame = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
        let seen = seen.clone();
        frame.set_on_touchpad(move |_, _, event| {
            seen.borrow_mut().push((i, event.phase, event.kind));
        });
        tree.ui().frame(frame).id
    });
    let at = Vec2::splat(5.0);
    let rotate = TouchpadKind::Rotate { degrees: 5.0 };

    targets(&mut tree, &ids[..1]);
    assert!(tree.start_pinch(at));
    // the other comes on top, and gets the next gesture only
    targets(&mut tree, &ids);
    assert!(tree.move_pinch(0.5, at));
    assert!(tree.touchpad(rotate, TouchPhase::Ended, at));
    assert!(tree.touchpad(TouchpadKind::Hold, TouchPhase::Started, at));
    let pinch = |scale| TouchpadKind::Pinch { scale };
    assert_eq!(
        *seen.borrow(),
        [
            (0, TouchPhase::Started, pinch(1.0)),
            (0, TouchPhase::Moved, pinch(1.5)),
            (0, TouchPhase::Ended, rotate),
            (1, TouchPhase::Started, TouchpadKind::Hold),
        ]
    );

    // away from both nothing gets it, and neither does a removed node
    assert!(!tree.touchpad(rotate, TouchPhase::Started, Vec2::splat(50.0)));
    assert!(!tree.touchpad(rotate, TouchPhase::Moved, at));
    assert!(tree.touchpad(rotate, TouchPhase::Started, at));
    let _ = tree.ui().remove_element(ids[1]);
    assert!(!tree.touchpad(rotate, TouchPhase::Moved, at));
}

#[test]
fn a_corner_that_is_cut_off_gets_no_input() {
    let side = Size::Px(100.0);
    let panel = || Frame::new(side, side, Color::BLACK).round_clip(true);
    // a square one in a round one, and the other way around
    for (outer, inner) in [(40, 0), (0, 40)] {
        let Some(mut tree) = tree_with_gpu(200, 200) else {
            return;
        };
        let outer = tree.ui().frame(panel().radius(outer));
        let mut button = None;
        tree.ui().child_of(outer, |ui| {
            let inner = ui.frame(panel().radius(inner));
            ui.child_of(inner, |ui| {
                let mut frame = Frame::new(side, side, Color::WHITE);
                frame.set_on_click(|_, _| {});
                button = Some(ui.frame(frame).id);
            });
        });
        tree.prepare();
        let at = |x, y| tree.top(Vec2::new(x, y), Interest::Click);
        assert_eq!([at(3.0, 3.0), at(97.0, 97.0)], [None, None]);
        assert_eq!([at(50.0, 3.0), at(14.0, 14.0)], [button, button]);
    }
}

#[test]
fn a_round_clip_keeps_its_border_free() {
    let Some(mut tree) = tree_with_gpu(200, 200) else {
        return;
    };
    let side = Size::Px(100.0);
    let panel = Frame::new(side, side, Color::BLACK).radius(20);
    let panel = tree
        .ui()
        .frame(panel.border(8.0, Color::WHITE).round_clip(true));
    let mut button = None;
    tree.ui().child_of(panel, |ui| {
        let mut frame = Frame::new(side, side, Color::WHITE);
        frame.set_on_click(|_, _| {});
        button = Some(ui.frame(frame).id);
    });
    tree.prepare();
    let at = |x, y| tree.top(Vec2::new(x, y), Interest::Click);
    // on the border, and in the corner of what is inside of it
    assert_eq!([at(50.0, 4.0), at(96.0, 50.0), at(10.0, 10.0)], [None; 3]);
    assert_eq!([at(50.0, 10.0), at(90.0, 50.0)], [button; 2]);
}

#[test]
fn every_color_of_an_element_follows_its_variable() {
    let Some(mut tree) = tree_with_gpu(200, 200) else {
        return;
    };
    let old = Color::rgb(10, 20, 30);
    let new = Color::rgb(200, 100, 50);
    let color = Color::builtin(7, old);
    let mut ui = tree.ui();
    ui.set_scroll_bar_color(color);
    let mut frame = Frame::new(Size::Px(100.0), Size::Px(50.0), color)
        .border(2.0, color)
        .gradient(color, 90.0)
        .gradient_stop(0.5, color)
        .shadow((0.0, 4.0), 6.0, color)
        .scrollable(true);
    frame.texture =
        crate::raw_elements::frame::Texture::new(vec![255; 4].into(), 1, 1).map(Box::new);
    frame.texture.as_mut().unwrap().tint = color;
    let frame = ui.frame(frame);
    ui.child_of(frame, |ui| {
        ui.frame(Frame::new(Size::Px(10.0), Size::Px(500.0), color));
    });
    let words = [
        crate::utils::Span::new("plain "),
        crate::utils::Span::new("both")
            .color(color)
            .background(color),
    ];
    let mut text = RawText::new(String::new(), Size::Px(100.0), Size::Px(30.0), 14.0, color)
        .outline(1.0, color)
        .rich(words);
    text.selection = Some((0, 3));
    text.selection_color = color;
    ui.text(text);

    let bytes = |color: Color| color.get_color().map(|part| (part * 255.0).round() as u8);
    let mut spans = Vec::new();
    // a color for it, the same one again, and none
    for (set, shown) in [(None, old), (Some(new), new), (Some(new), new), (None, old)] {
        let _ = tree.ui().set_color(crate::utils::ColorId::builtin(7), set);
        assert!(tree.prepare());
        assert_eq!(tree.ui().color(color), shown);

        let scene = &tree.scene;
        let layers = &scene.layers;
        let rects: Vec<_> = layers.iter().flat_map(|layer| &layer.rects).collect();
        // the shadow, the frame, what is in it, the thumb and the selection
        assert_eq!(rects.len(), 5);
        for rect in rects {
            assert_eq!([rect.color, rect.color2, rect.border_color], [shown; 3]);
        }
        assert_eq!(scene.stops, [crate::gpu::GradientStop::new(0.5, shown)]);
        let image = layers
            .iter()
            .find_map(|layer| layer.images.first())
            .unwrap();
        assert_eq!(image.tint, shown);
        let text = layers.iter().find_map(|layer| layer.texts.first()).unwrap();
        assert_eq!([text.style.color, text.style.outline_color], [shown; 2]);
        let own = text.spans.clone().unwrap();
        assert_eq!((own.runs[0].color, own.runs[0].background), (None, None));
        assert_eq!(own.runs[1].color, Some(bytes(shown)));
        assert_eq!(own.runs[1].background, Some(bytes(shown)));
        spans.push(own);
    }
    // spans are shaped again only when a color of theirs is another one
    assert!(std::sync::Arc::ptr_eq(&spans[1], &spans[2]));
    assert!(!std::sync::Arc::ptr_eq(&spans[0], &spans[1]));
}

// the only test that gives global colors, as they are the same for every test
#[test]
fn global_colors_are_under_those_of_a_window() {
    use crate::utils::{Color, ColorId, ColorLayer, set_global_colors};

    let [red, green, blue] = [0xFF0000, 0x00FF00, 0x0000FF].map(Color::hex);
    let (first, second) = (ColorId::builtin(101), ColorId::builtin(102));
    let all = Color::builtin(101, red);
    let kind = Color::builtin(102, all);
    let mut tree = RenderTree::new();
    assert_eq!(tree.ui().color(kind), red);

    set_global_colors(ColorLayer::Widgets, [(first, green)]);
    assert!(tree.follow_global_colors());
    assert!(!tree.follow_global_colors());
    assert_eq!(tree.ui().color(kind), green);
    let _ = tree.ui().set_color(first, blue);
    assert_eq!(tree.ui().color(kind), blue);
    // one kind goes over all of them, wherever it was given
    set_global_colors(ColorLayer::Widgets, [(second, green)]);
    assert_eq!(tree.ui().color(kind), green);

    // one of an app, made without a window, in two windows
    let own = ColorId::new(red);
    let mut other = RenderTree::new();
    assert_eq!(tree.ui().color(own.color()), red);
    set_global_colors(ColorLayer::App, [(own, green)]);
    // a theme does not take it away
    set_global_colors(ColorLayer::Widgets, [(second, green)]);
    assert_eq!(tree.ui().color(own.color()), green);
    assert_eq!(other.ui().color(own.color()), green);
    assert!(other.ui().set_color(own, blue).is_ok());
    assert_eq!(other.ui().color(own.color()), blue);
    assert_eq!(tree.ui().color(own.color()), green);
    assert_eq!(tree.ui().color(ColorId::new(red).color()), red);
    set_global_colors(ColorLayer::App, []);
    assert_eq!(tree.ui().color(own.color()), red);

    set_global_colors(ColorLayer::Widgets, []);
    assert!(tree.follow_global_colors());
    let _ = tree.ui().set_color(first, None);
    assert_eq!(tree.ui().color(kind), red);
}

#[test]
fn a_color_change_paints_again_without_measuring_again() {
    let mut tree = RenderTree::new();
    let sizes = tree.nodes.sizes;
    let painted_only = |tree: &mut RenderTree| {
        let marked = (tree.nodes.is_dirty(), tree.nodes.sizes != sizes);
        tree.nodes.dirty = false;
        marked == (true, false)
    };

    tree.nodes.dirty = false;
    let _ = tree
        .ui()
        .set_color(crate::utils::ColorId::builtin(1), BLACK);
    assert!(painted_only(&mut tree));
    // nothing is drawn with it yet
    let added = tree.ui().add_color(BLACK);
    assert!(!painted_only(&mut tree));
    let _ = tree.ui().remove_color(added);
    assert!(painted_only(&mut tree));
}

/// Puts a node where the layout would, and makes it a target.
fn place(tree: &mut RenderTree, id: NodeId, pos: Vec2, size: Vec2, layer: u16) {
    if tree.scene.transforms.is_empty() {
        tree.scene.transforms.push(Transform::IDENTITY);
    }
    let geometry = tree.nodes.node_mut(id).element.geometry_mut();
    (geometry.pos, geometry.size) = (pos, size);
    let area = geometry.area().bounds();
    tree.scene.add_target(Target {
        id,
        layer,
        clip: Bounds::EVERYTHING,
        transform: 0,
        area,
    });
}

#[test]
fn what_is_carried_reaches_the_target_under_the_pointer() {
    use crate::raw_elements::DropPhase;

    let mut tree = RenderTree::new();
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut card = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    card.set_on_drag(|ui, _, drag| {
        if drag.phase == crate::raw_elements::DragPhase::Start {
            let _ = ui.set_drag_data(7_usize);
        }
    });
    let card = tree.ui().frame(card);
    let bin = tree
        .ui()
        .frame(Frame::new(Size::Px(50.0), Size::Px(50.0), BLACK));
    let seen = log.clone();
    assert!(
        tree.ui()
            .on_drop(bin, move |_, _, event| {
                seen.borrow_mut()
                    .push((event.phase, event.data::<usize>().copied()));
            })
            .is_ok()
    );
    // what lies on the target blocks what is under it, but drops still reach the target
    let label = tree
        .ui()
        .frame(Frame::new(Size::Px(50.0), Size::Px(50.0), BLACK));
    place(&mut tree, card.into(), Vec2::ZERO, Vec2::splat(10.0), 0);
    place(
        &mut tree,
        bin.into(),
        Vec2::splat(100.0),
        Vec2::splat(50.0),
        0,
    );
    tree.nodes.node_mut(label.into()).parent = Some(bin.into());
    place(
        &mut tree,
        label.into(),
        Vec2::splat(100.0),
        Vec2::splat(50.0),
        1,
    );

    let take = || std::mem::take(&mut *log.borrow_mut());
    tree.press(Vec2::splat(5.0));
    tree.drag(Vec2::splat(120.0));
    assert_eq!(
        take(),
        [(DropPhase::Enter, Some(7)), (DropPhase::Over, Some(7))]
    );
    tree.drag(Vec2::splat(60.0));
    assert_eq!(take(), [(DropPhase::Leave, Some(7))]);
    tree.drag(Vec2::splat(120.0));
    take();
    tree.release();
    assert_eq!(
        take(),
        [(DropPhase::Over, Some(7)), (DropPhase::Drop, Some(7))]
    );
    assert!(tree.input.carried.is_none());

    // a release that never came is not a drop
    tree.press(Vec2::splat(5.0));
    tree.drag(Vec2::splat(120.0));
    take();
    tree.drop_mouse();
    assert_eq!(take(), [(DropPhase::Leave, Some(7))]);
}

fn takes_keys(tree: &mut RenderTree) -> NodeId {
    let mut frame = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    frame.set_on_key(|_, _, _| {});
    tree.ui().frame(frame).into()
}

#[test]
fn tab_goes_through_what_takes_keys_or_is_clicked_and_stays_in_a_modal() {
    let mut tree = RenderTree::new();
    let first = takes_keys(&mut tree);
    tree.ui()
        .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
    let clicks = Rc::new(Cell::new(0));
    let count = clicks.clone();
    let mut button = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    button.set_on_click(move |_, _| count.set(count.get() + 1));
    let button = tree.ui().frame(button);
    let hidden = takes_keys(&mut tree);
    tree.ui().frame_mut(hidden).unwrap().visible = false;
    let skipped = takes_keys(&mut tree);
    assert!(tree.ui().set_tab_stop(skipped, false).is_ok());
    let size = tree.window.size();
    for id in [first, button.into()] {
        tree.nodes.node_mut(id).element.geometry_mut().size = size - Vec2::splat(1.0);
    }
    assert_eq!(tree.focus_order(), [first, button.into()]);

    for expected in [first, button.into(), first] {
        assert!(tree.focus_step(false));
        assert_eq!(tree.input.focused, Some(expected));
        assert_eq!(tree.nodes.ring, Some(expected));
    }
    // a key handler has Enter and Space to itself, a click has none
    assert!(!tree.activate());
    assert!(tree.focus_step(true));
    assert!(tree.activate());
    assert_eq!((tree.input.focused, clicks.get()), (Some(button.id), 1));

    // a modal over everything, with what closes it
    let mut backdrop = Frame::new(Size::Fill, Size::Fill, BLACK).block_input(true);
    backdrop.geometry.layer = 10;
    backdrop.set_on_click(|_, _| {});
    let backdrop = tree.ui().frame(backdrop);
    let mut inside = None;
    tree.ui().child_of(backdrop, |ui| {
        let mut close = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
        close.set_on_click(|_, _| {});
        inside = Some(ui.frame(close));
    });
    tree.nodes
        .node_mut(backdrop.into())
        .element
        .geometry_mut()
        .size = size;
    assert_eq!(tree.focus_order(), [inside.unwrap()]);
    // what had the focus is behind it now
    assert!(!tree.activate());
}

#[test]
fn a_focus_ring_color_reaches_what_is_inside() {
    let mut tree = RenderTree::new();
    let outer = tree
        .ui()
        .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
    let mut inner = None;
    tree.ui().child_of(outer, |ui| {
        inner = Some(ui.frame(Frame::new(Size::Px(5.0), Size::Px(5.0), BLACK)));
    });
    let inner = inner.unwrap();
    assert_eq!(tree.nodes.ring_color(inner.into()), None);
    assert!(tree.ui().set_focus_ring(outer, Color::WHITE).is_ok());
    assert_eq!(tree.nodes.ring_color(inner.into()), Some(Color::WHITE));
    assert!(tree.ui().set_focus_ring(inner, BLACK).is_ok());
    assert_eq!(tree.nodes.ring_color(inner.into()), Some(BLACK));
    assert!(tree.ui().set_focus_ring(inner, None).is_ok());
    assert_eq!(tree.nodes.ring_color(inner.into()), Some(Color::WHITE));
}

#[test]
fn moves_wait_for_the_frame_that_is_on_its_way() {
    let mut tree = RenderTree::new();
    let moves = Rc::new(Cell::new(0));
    let count = moves.clone();
    let mut card = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    card.set_on_move(move |_, _, _| count.set(count.get() + 1));
    let raw = Rc::new(Cell::new(0));
    let count = raw.clone();
    card.set_on_mouse(move |_, _, _| count.set(count.get() + 1));
    let card = tree.ui().frame(card);
    place(&mut tree, card.into(), Vec2::ZERO, Vec2::splat(10.0), 0);

    tree.pointer_moved(Vec2::splat(1.0));
    assert_eq!(moves.get(), 1);

    tree.input.frame_due = true;
    for at in 2..6 {
        assert!(!tree.pointer_moved(Vec2::splat(at as f32)));
    }
    assert_eq!(moves.get(), 1);
    tree.catch_up();
    tree.catch_up();
    assert_eq!((moves.get(), raw.get()), (2, 2));

    tree.window.occluded = true;
    tree.pointer_moved(Vec2::splat(7.0));
    assert_eq!(moves.get(), 3);

    tree.window.occluded = false;
    tree.ui().set_move_coalescing(false);
    tree.pointer_moved(Vec2::splat(8.0));
    assert_eq!((moves.get(), raw.get()), (4, 4));
}

#[cfg(all(
    feature = "accessibility",
    any(target_os = "linux", windows, target_os = "macos")
))]
#[test]
fn a_screen_reader_is_told_the_tree_you_built_and_then_what_changed() {
    use crate::access::{Access, Role};
    use accesskit::{Action, ActionRequest, TreeId};

    let mut tree = RenderTree::new();
    let clicks = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = clicks.clone();
    let frame = || Frame::new(Size::Px(10.0), Size::Px(10.0), Color::WHITE);
    let mut ui = tree.ui();
    let panel = ui.frame(frame());
    let mut button = frame();
    button.set_on_click(move |_, _| counted.set(counted.get() + 1));
    let button = ui.frame(button);
    let other = ui.frame(frame());
    ui.access(button, Access::new(Role::Button).label("Save"));
    ui.access(other, Access::new("color wheel").value("orange"));
    // a loop and a node twice are told once
    ui.access(
        panel,
        Access::new(Role::Group).children([button, other, button, panel]),
    );
    ui.access_root([panel]);

    let mut told = Default::default();
    let update = tree.access_update(&mut told);
    assert_eq!(update.nodes.len(), 4);
    assert!(update.tree.is_some());
    let node = |label: &str| update.nodes.iter().find(|(_, n)| n.label() == Some(label));
    let (save, _) = node("Save").expect("the button");
    let custom = update
        .nodes
        .iter()
        .find(|(_, n)| n.role_description() == Some("color wheel"));
    assert_eq!(custom.expect("the custom one").1.value(), Some("orange"));

    assert!(tree.access_update(&mut told).nodes.is_empty());

    tree.ui()
        .access(button, Access::new(Role::Button).label("Saved"));
    let update = tree.access_update(&mut told);
    assert_eq!(update.nodes.len(), 1);
    assert!(update.tree.is_none());

    // a removed node leaves its parent, which is all that is sent
    let _ = tree.ui().remove_element(other);
    let update = tree.access_update(&mut told);
    assert_eq!(update.nodes.len(), 1);
    assert_eq!(update.nodes[0].1.children().len(), 1);

    let click = ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: *save,
        data: None,
    };
    assert!(tree.access_action(&click));
    assert_eq!(clicks.get(), 1);

    // focusing scrolls to it, as Tab does
    let focus = ActionRequest {
        action: Action::Focus,
        ..click
    };
    assert!(tree.access_action(&focus));
    assert_eq!(tree.nodes.reveal, Some((button.id, false)));
    assert_eq!(tree.nodes.ring, Some(button.id));

    // a label with a value reads both
    let total = Access::new(Role::Label).label("Total").value("42");
    tree.ui().access(panel, total);
    let update = tree.access_update(&mut told);
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, n)| n.value() == Some("Total 42"))
    );
}

#[cfg(feature = "headless")]
#[test]
fn a_screenshot_has_what_was_built() {
    let Ok(mut app) = crate::Headless::new(70.0, 20.0, 1.0) else {
        return;
    };
    app.setup(|ui| {
        let red = Color::hex(0xFF0000);
        ui.frame(Frame::new(Size::Px(10.0), Size::Px(10.0), red).at(Vec2::new(5.0, 5.0)));
    });
    // 70 pixels are not a multiple of 256 bytes, so the rows of the copy have padding
    let shot = app.screenshot().unwrap();
    assert_eq!(shot.rgba.len(), 70 * 20 * 4);
    assert_eq!(shot.pixel(10, 10), Some([255, 0, 0, 255]));
    assert_ne!(shot.pixel(40, 10), shot.pixel(10, 10));
    assert_eq!(shot.pixel(70, 0), None);
}

#[cfg(feature = "headless")]
#[test]
fn a_headless_ui_takes_input_and_time_passes_when_told() {
    use std::time::Duration;
    let Ok(mut app) = crate::Headless::new(100.0, 100.0, 1.0) else {
        return;
    };
    let fired = Rc::new(Cell::new(0));
    let counter = fired.clone();
    app.setup(|ui| {
        ui.timeout(Duration::from_millis(100), move |_| {
            counter.set(counter.get() + 1)
        });
    });
    app.advance(Duration::from_millis(99));
    assert_eq!(fired.get(), 0);
    app.advance(Duration::from_millis(1));
    assert_eq!(fired.get(), 1);
}

#[test]
fn the_debug_tree_says_what_is_cut_off() {
    let Some(mut tree) = tree_with_gpu(100, 100) else {
        return;
    };
    let mut ui = tree.ui();
    let square = |x| Frame::new(Size::Px(20.0), Size::Px(20.0), BLACK).at(Vec2::new(x, 10.0));
    ui.frame(square(10.0));
    ui.frame(square(90.0));
    ui.frame(square(200.0));
    assert!(tree.prepare());
    let out = tree.debug_tree();
    let lines: Vec<&str> = out.lines().collect();
    assert!(!lines[0].ends_with("CUT") && !lines[0].ends_with("OUTSIDE"));
    assert!(lines[1].ends_with("CUT"));
    assert!(lines[2].ends_with("OUTSIDE"));
}

#[test]
fn a_handle_reads_changes_and_goes_stale_with_its_node() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let frame = ui.frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
    assert_eq!(NodeId::from(frame), frame.id);
    assert!(frame == frame.id && frame.id == frame);

    frame.get_mut(&mut ui).unwrap().visible = false;
    assert!(!ui.is_shown(frame.id));

    assert!(ui.remove_element(frame).is_ok());
    assert!(frame.get_mut(&mut ui).is_none());
}

#[test]
fn a_handle_adds_hides_clears_and_removes() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let frame = ui.frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
    let mut child = None;
    frame.add(&mut ui, |ui| {
        child = Some(ui.frame(Frame::new(Size::Px(5.0), Size::Px(5.0), BLACK)));
    });
    let child = child.unwrap();
    assert_eq!(frame.children(&ui), [child.id]);

    frame.get_mut(&mut ui).unwrap().visible = false;
    assert!(!child.is_shown(&ui));

    assert!(frame.clear(&mut ui).is_ok());
    assert!(child.is_stale(&ui) && frame.children(&ui).is_empty());

    assert!(frame.remove(&mut ui).is_ok());
    assert!(frame.is_stale(&ui) && frame.remove(&mut ui).is_err());
}

#[test]
fn set_handlers_sets_several_and_is_none_once_removed() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let frame = ui.frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
    assert_eq!(frame.focus(&mut ui), Err(UiError::NotFocusable));

    frame
        .set_handlers(&mut ui)
        .unwrap()
        .on_click(|_, _, _| {})
        .on_key(|_, _, _| {});
    assert_eq!(frame.focus(&mut ui), Ok(()));

    let _ = frame.remove(&mut ui);
    assert!(frame.set_handlers(&mut ui).is_none());
}

#[test]
fn a_handle_gives_the_geometry_and_the_style() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let frame = ui.frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));

    frame.get_geometry(&mut ui).unwrap().offset = Vec2::new(3.0, 4.0);
    frame.get_style(&mut ui).unwrap().border = 2.0;
    let element = frame.get_mut(&mut ui).unwrap();
    assert_eq!(element.geometry.offset.get(), [3.0, 4.0]);
    assert_eq!(element.style.border, 2.0);

    let _ = frame.remove(&mut ui);
    assert!(frame.get_geometry(&mut ui).is_none() && frame.get_style(&mut ui).is_none());
}

#[test]
fn what_cannot_be_done_says_why() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let frame = ui.frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
    assert_eq!(frame.focus(&mut ui), Err(UiError::NotFocusable));
    assert_eq!(frame.set_tab_stop(&mut ui, false), Err(UiError::NoHandlers));
    assert_eq!(
        ui.load_texture(frame, vec![0; 3], 1, 1),
        Err(UiError::ImageSize {
            width: 1,
            height: 1
        })
    );

    let _ = frame.remove(&mut ui);
    assert_eq!(frame.focus(&mut ui), Err(UiError::NoNode));
    assert_eq!(frame.scroll_to(&mut ui), Err(UiError::NoNode));
}

#[test]
fn a_shortcut_matches_its_keys_and_no_more() {
    use crate::input::{Key, ModifiersState, NamedKey, Shortcut};

    let command = match cfg!(target_os = "macos") {
        true => ModifiersState::META,
        false => ModifiersState::CONTROL,
    };
    let key = |text: &str| Key::Character(text.into());
    let save = Shortcut::cmd('s');
    assert!(save.matches(&key("s"), command));
    assert!(!save.matches(&key("s"), ModifiersState::empty()));
    assert!(!save.matches(&key("s"), command | ModifiersState::SHIFT));
    // shift gives the other case
    let redo = Shortcut::cmd('z').shift();
    assert!(redo.matches(&key("Z"), command | ModifiersState::SHIFT));
    // a plus takes shift on most layouts
    assert!(Shortcut::cmd('+').matches(&key("+"), command | ModifiersState::SHIFT));
    let refresh = Shortcut::named(NamedKey::F5);
    assert!(refresh.matches(&Key::Named(NamedKey::F5), ModifiersState::empty()));

    // what a field edits with is left to it
    assert!(Shortcut::cmd('z').edits_text() && !save.edits_text());
    assert!(Shortcut::named(NamedKey::Delete).edits_text() && !refresh.edits_text());
}

#[test]
fn a_window_is_hidden_and_shown_by_asking() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    assert!(ui.window_visible());
    ui.set_window_visible(false);
    assert!(!ui.window_visible());
    ui.set_window_visible(true);
    assert!(ui.window_visible());
}

#[cfg(feature = "tray")]
#[test]
fn a_tray_icon_needs_pixels_for_its_size() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let wrong = crate::Tray::new(vec![0; 4], 2, 2);
    assert!(matches!(
        ui.set_tray(wrong),
        Err(crate::UiError::ImageSize { .. })
    ));
    assert!(ui.set_tray(crate::Tray::new(vec![0; 16], 2, 2)).is_ok());
}

#[cfg(feature = "tray")]
#[test]
fn a_window_that_runs_in_the_background_hides_when_closed() {
    let mut tree = RenderTree::new();
    tree.window.run_in_background = true;
    tree.close_asked();
    assert!(!tree.quit && !tree.ui().window_visible());

    tree.window.run_in_background = false;
    tree.close_asked();
    assert!(tree.quit);
}

#[test]
fn focus_moves_are_told_while_the_window_is_hidden() {
    let mut tree = RenderTree::new();
    // there was a window and it is gone, as when hidden to the tray
    tree.window.opened = true;
    let told = Rc::new(Cell::new((0, 0)));
    let mut first = Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    let (focus, blur) = (told.clone(), told.clone());
    first.set_on_focus(move |_, _| focus.set((focus.get().0 + 1, focus.get().1)));
    first.set_on_blur(move |_, _| blur.set((blur.get().0, blur.get().1 + 1)));
    let first = tree.ui().frame(first);
    let second = tree
        .ui()
        .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));

    tree.set_focus(Some(first.into()));
    tree.set_focus(Some(second.into()));
    assert_eq!(told.get(), (1, 1));
}

#[test]
fn a_removed_color_is_an_error_to_set_or_remove() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();

    let color = ui.add_color(BLACK);
    // one set to `None` is still there to remove
    assert_eq!(ui.set_color(color, None), Ok(()));
    assert_eq!(ui.remove_color(color), Ok(()));
    assert_eq!(ui.remove_color(color), Err(UiError::NoColor));
    assert_eq!(ui.set_color(color, BLACK), Err(UiError::NoColor));
}

#[test]
fn what_is_attached_to_a_shared_look_follows_it() {
    use crate::utils::Backdrop;

    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let shared = ui.create_shared();
    shared.set_backdrop(&mut ui, Backdrop::blur(4.0)).unwrap();

    let frame = || Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    let (first, second) = (ui.frame(frame()), ui.frame(frame()));
    let blur = |ui: &mut Ui, id| ui.frame_mut(id).unwrap().backdrop.as_deref().copied();
    shared.attach(&mut ui, first).unwrap();
    shared.attach(&mut ui, second).unwrap();
    assert_eq!(blur(&mut ui, second), Some(Backdrop::blur(4.0)));

    shared.detach(&mut ui, second).unwrap();
    shared.set_backdrop(&mut ui, Backdrop::blur(8.0)).unwrap();
    assert_eq!(blur(&mut ui, first), Some(Backdrop::blur(8.0)));
    assert_eq!(blur(&mut ui, second), Some(Backdrop::blur(4.0)));

    let seen = Rc::new(Cell::new(0));
    let own = seen.clone();
    shared.set_value(&mut ui, 1u32).unwrap();
    shared
        .attach_with(&mut ui, first, move |_, &value: &u32| own.set(value))
        .unwrap();
    assert_eq!(seen.get(), 1);
    shared.set_value(&mut ui, 2u32).unwrap();
    shared.set_value(&mut ui, "not a number").unwrap();
    assert_eq!(seen.get(), 2);

    let _ = first.remove(&mut ui);
    assert_eq!(shared.attach(&mut ui, first), Err(UiError::NoNode));
    shared.set_value(&mut ui, 3u32).unwrap();
    assert_eq!(seen.get(), 2);

    ui.remove_shared(shared).unwrap();
    assert_eq!(shared.attach(&mut ui, second), Err(UiError::NoShared));
    assert_ne!(ui.create_shared(), shared);
}

#[test]
fn closing_a_window_that_runs_in_the_background_only_hides_it() {
    let mut tree = RenderTree::new();
    // SAFETY: there is no process to leave behind
    unsafe { tree.ui().set_run_in_background(true) };
    tree.close_asked();
    assert!(!tree.quit && !tree.ui().window_visible());

    // SAFETY: as above
    unsafe { tree.ui().set_run_in_background(false) };
    tree.close_asked();
    assert!(tree.quit);
}

#[test]
fn what_is_not_there_to_remove_is_an_error_that_says_why() {
    use crate::UiError;

    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let frame = ui.frame(Frame::new(Size::Px(1.0), Size::Px(1.0), BLACK));
    assert_eq!(ui.unload_texture(frame), Ok(()));
    assert_eq!(ui.remove_element(frame), Ok(()));
    assert_eq!(ui.remove_element(frame), Err(UiError::NoNode));
    assert_eq!(ui.clear_children(frame), Err(UiError::NoNode));
    assert_eq!(ui.unload_texture(frame), Err(UiError::NoNode));

    let task = ui.timeout(std::time::Duration::from_secs(1), |_| {});
    assert_eq!(ui.cancel(task), Ok(()));
    assert_eq!(ui.cancel(task), Err(UiError::NoTask));
    let event = ui.on_keyboard_event(|_, _| {});
    assert_eq!(ui.remove_event(event), Ok(()));
    assert_eq!(ui.remove_event(event), Err(UiError::NoEvent));
    let state = ui.add_state(0).id;
    assert_eq!(ui.remove_state(state), Ok(()));
    assert_eq!(ui.remove_state(state), Err(UiError::NoState));

    assert_eq!(ui.load_font(vec![0; 16]), Err(UiError::BadFont));
}

#[test]
fn window_settings_asked_for_before_there_is_a_window_are_kept() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    assert!(!ui.is_fullscreen() && !ui.is_maximized());
    ui.set_fullscreen(true);
    ui.set_maximized(true);
    ui.set_title("x");
    ui.set_window_level(crate::WindowLevel::AlwaysOnTop);
    ui.set_min_window_size(Some(Vec2::splat(10.0)));
    ui.set_max_window_size(None);
    // these two need the window itself
    ui.request_window_size(Vec2::splat(100.0));
    ui.focus_window();
    assert!(ui.drag_window().is_err());
    assert!(ui.is_fullscreen() && ui.is_maximized());

    let wanted = &tree.window.wanted;
    assert_eq!(wanted.title.as_deref(), Some("x"));
    assert_eq!(wanted.min_size, Some(Some(Vec2::splat(10.0))));
    assert_eq!(wanted.max_size, Some(None));
    assert!(wanted.resizable.is_none());
}
