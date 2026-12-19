use yoru_core::raw_elements::ElementKind;
use crate::widgets::{Menu, Modal, RadioGroup, Splitter, menu::fit};
use std::{cell::Cell, cell::RefCell, rc::Rc};

use yoru_core::testing::{Element, RenderTree, Target, Transform};
use crate::{
    NodeId,
    raw_elements::frame::Frame,
    utils::{Bounds, Color, Size, Vec2},
};

const BLACK: Color = Color::rgb(0, 0, 0);
const WINDOW: Vec2 = Vec2::new(800.0, 600.0);

fn frame(tree: &RenderTree, id: NodeId) -> &Frame {
    match &tree.nodes.node(id).element {
        Element::Frame(frame) => frame,
        _ => panic!("not a frame"),
    }
}

/// Forgets every hit target, like a layout starting over.
fn clear(tree: &mut RenderTree) {
    tree.scene.targets.clear();
    tree.scene.transforms.clear();
    tree.scene.transforms.push(Transform::IDENTITY);
}

/// Puts a node somewhere, and makes it a hit target if it takes input. Layout needs a GPU, so
/// these tests do what it would.
fn place(tree: &mut RenderTree, id: NodeId, pos: Vec2, size: Vec2, layer: u16) {
    let element = &mut tree.nodes.node_mut(id).element;
    let g = element.geometry_mut();
    (g.pos, g.size) = (pos, size);
    let area = g.area().bounds();
    if element.interactive() {
        tree.scene.add_target(Target {
            id,
            layer,
            clip: Bounds::EVERYTHING,
            transform: 0,
            area,
        });
    }
}

/// `place` for a tree of frames, each where its offset and size put it inside its parent, in
/// paint order. What is hidden is left out.
fn lay_out(tree: &mut RenderTree, id: NodeId, origin: Vec2, parent: Vec2, layer: u16) {
    let node = tree.nodes.node(id);
    if !node.element.visible() {
        return;
    }
    let g = node.element.geometry();
    let px = |size: Size, fill: f32| match size {
        Size::Px(v) => v,
        Size::Fill => fill,
        _ => 0.0,
    };
    let size = Vec2::new(px(g.width, parent.x()), px(g.height, parent.y()));
    let (pos, layer) = (origin + g.offset, layer + g.layer);
    let children = node.children.clone();
    place(tree, id, pos, size, layer);
    for child in children {
        lay_out(tree, child, pos, size, layer);
    }
}

fn center(tree: &RenderTree, id: NodeId) -> Vec2 {
    let g = tree.nodes.node(id).element.geometry();
    g.pos + g.size / 2.0
}

fn children(tree: &RenderTree, id: NodeId) -> Vec<NodeId> {
    tree.nodes.node(id).children.clone()
}

fn counter() -> (Rc<Cell<u32>>, Rc<Cell<u32>>) {
    let count = Rc::new(Cell::new(0));
    (count.clone(), count)
}

#[test]
fn a_radio_group_chooses_one_option_at_a_time() {
    let mut tree = RenderTree::new();
    let picked = Rc::new(Cell::new(None));
    let (calls, count) = counter();
    let seen = picked.clone();
    let group = RadioGroup::new(["a", "b", "c"], 100.0)
        .selected(1)
        .on_change(move |_, index| {
            seen.set(Some(index));
            count.set(count.get() + 1);
        })
        .build(&mut tree.ui());
    // the dot of each option, which only the chosen one shows
    let dots = |tree: &RenderTree| -> Vec<bool> {
        children(tree, group.root)
            .into_iter()
            .map(|row| frame(tree, children(tree, row)[1]).visible)
            .collect()
    };
    assert_eq!(
        (group.selected(), dots(&tree)),
        (Some(1), vec![false, true, false])
    );

    clear(&mut tree);
    lay_out(&mut tree, group.root, Vec2::ZERO, WINDOW, 0);
    let rows = children(&tree, group.root);

    // a click chooses it and says so, choosing the same one again says nothing
    assert!(tree.click(center(&tree, rows[0])));
    assert_eq!(
        (picked.get(), calls.get(), group.selected()),
        (Some(0), 1, Some(0))
    );
    assert_eq!(dots(&tree), [true, false, false]);
    tree.click(center(&tree, rows[0]));
    assert_eq!(calls.get(), 1);

    // the app choosing is not a change
    group.set_selected(&mut tree.ui(), Some(2));
    assert_eq!((group.selected(), calls.get()), (Some(2), 1));
    assert_eq!(dots(&tree), [false, false, true]);
    group.set_selected(&mut tree.ui(), Some(9));
    assert_eq!(group.selected(), None);
    assert_eq!(dots(&tree), [false, false, false]);
}

#[test]
fn the_room_between_radio_options_is_not_a_target() {
    let mut tree = RenderTree::new();
    let group = RadioGroup::new(["a", "b"], 100.0).build(&mut tree.ui());
    clear(&mut tree);
    lay_out(&mut tree, group.root, Vec2::ZERO, WINDOW, 0);
    // one target for each option, and none for the group
    assert_eq!(tree.scene.targets.len(), 2);
}

#[test]
fn a_modal_is_hidden_until_opened_and_takes_all_input_meanwhile() {
    let mut tree = RenderTree::new();
    let (clicks, count) = counter();
    let mut button = Frame::new(Size::Px(100.0), Size::Px(100.0), BLACK);
    button.set_on_click(move |_, _| count.set(count.get() + 1));
    let behind = tree.ui().frame(button);
    let (closed, count) = counter();
    let modal = Modal::new(Size::Px(30.0), Size::Px(30.0))
        .on_close(move |_| count.set(count.get() + 1))
        .build(&mut tree.ui(), |_| {});
    let handlers = tree.globals.key_handlers();
    assert!(!modal.is_open() && !frame(&tree, modal.root).visible);

    modal.open(&mut tree.ui());
    assert!(modal.is_open() && frame(&tree, modal.root).visible);
    assert_eq!(tree.globals.key_handlers(), handlers + 1);
    // opening twice does not add a second Escape
    modal.open(&mut tree.ui());
    assert_eq!(tree.globals.key_handlers(), handlers + 1);

    // the card is in the middle of the shade
    let (middle, card) = (Vec2::new(35.0, 35.0), Vec2::splat(30.0));
    clear(&mut tree);
    place(&mut tree, behind, Vec2::ZERO, Vec2::splat(100.0), 0);
    place(&mut tree, modal.root, Vec2::ZERO, Vec2::splat(100.0), 200);
    place(&mut tree, modal.card, middle, card, 200);

    // a click on the card is not one outside it, and the button is not reached
    tree.click(Vec2::splat(50.0));
    assert_eq!((clicks.get(), closed.get(), modal.is_open()), (0, 0, true));

    // outside the card closes it, and that click does not go on to the button
    tree.click(Vec2::splat(5.0));
    assert_eq!((clicks.get(), closed.get(), modal.is_open()), (0, 1, false));
    assert!(!frame(&tree, modal.root).visible);
    assert_eq!(tree.globals.key_handlers(), handlers);

    // closed, it is out of the layout, and the button works again
    clear(&mut tree);
    lay_out(&mut tree, behind, Vec2::ZERO, WINDOW, 0);
    lay_out(&mut tree, modal.root, Vec2::ZERO, WINDOW, 200);
    tree.click(Vec2::splat(5.0));
    assert_eq!(clicks.get(), 1);
}

#[test]
fn a_modal_can_ignore_clicks_outside_and_be_closed_by_the_app() {
    let mut tree = RenderTree::new();
    let (closed, count) = counter();
    let modal = Modal::new(Size::Px(30.0), Size::Px(30.0))
        .close_on_backdrop(false)
        .close_on_escape(false)
        .open(true)
        .on_close(move |_| count.set(count.get() + 1))
        .build(&mut tree.ui(), |_| {});
    assert!(modal.is_open());
    // Escape was turned off, so there is no handler for it
    assert_eq!(tree.globals.key_handlers(), 0);

    clear(&mut tree);
    place(&mut tree, modal.root, Vec2::ZERO, Vec2::splat(100.0), 200);
    tree.click(Vec2::splat(5.0));
    assert!(modal.is_open());

    // `close` is the app's, and the handler is only for the user
    modal.toggle(&mut tree.ui());
    assert_eq!((modal.is_open(), closed.get()), (false, 0));
    modal.toggle(&mut tree.ui());
    assert!(modal.is_open());
    modal.remove(&mut tree.ui());
    assert!(tree.nodes.roots.is_empty());
}

#[test]
fn a_modal_removed_while_open_takes_its_escape_along() {
    let mut tree = RenderTree::new();
    let modal = Modal::new(Size::Px(30.0), Size::Px(30.0))
        .open(true)
        .build(&mut tree.ui(), |_| {});
    assert_eq!(tree.globals.key_handlers(), 1);
    modal.remove(&mut tree.ui());
    assert_eq!(tree.globals.key_handlers(), 0);
}

#[test]
fn a_menu_stays_inside_the_window() {
    let window = Vec2::new(100.0, 100.0);
    let size = Vec2::new(50.0, 40.0);
    assert_eq!(
        fit(Vec2::new(10.0, 20.0), size, window),
        Vec2::new(10.0, 20.0)
    );
    assert_eq!(
        fit(Vec2::new(90.0, 90.0), size, window),
        Vec2::new(50.0, 60.0)
    );
    assert_eq!(fit(Vec2::new(-5.0, -5.0), size, window), Vec2::ZERO);
    // bigger than the window: the top left corner stays visible
    assert_eq!(
        fit(Vec2::new(30.0, 30.0), Vec2::splat(200.0), window),
        Vec2::ZERO
    );
}

fn menu() -> (crate::widgets::MenuHandle, Rc<Cell<Option<usize>>>) {
    let picked = Rc::new(Cell::new(None));
    let seen = picked.clone();
    let menu = Menu::new(160.0)
        .item("Cut")
        .separator()
        .disabled_item("Copy")
        .item("Paste")
        .on_select(move |_, index| seen.set(Some(index)))
        .build();
    (menu, picked)
}

/// The backdrop of the open menu, which is the last root, its list and the rows of the list.
fn open_menu(tree: &RenderTree) -> (NodeId, NodeId, Vec<NodeId>) {
    let backdrop = *tree.nodes.roots.last().unwrap();
    let list = children(tree, backdrop)[0];
    (backdrop, list, children(tree, list))
}

#[test]
fn a_menu_picks_an_item_by_its_number_without_counting_separators() {
    let mut tree = RenderTree::new();
    let (menu, picked) = menu();
    // nothing is in the window until it is opened
    assert!(tree.nodes.roots.is_empty() && !menu.is_open());

    menu.open_at(&mut tree.ui(), Vec2::new(20.0, 20.0));
    assert!(menu.is_open());
    let (backdrop, list, rows) = open_menu(&tree);
    // a row each for the items and the separator
    assert_eq!(rows.len(), 4);
    clear(&mut tree);
    lay_out(&mut tree, backdrop, Vec2::ZERO, WINDOW, 0);
    assert_eq!(frame(&tree, list).geometry.pos, Vec2::new(20.0, 20.0));

    // a disabled item takes the click and does nothing
    tree.click(center(&tree, rows[2]));
    assert!(menu.is_open() && picked.get().is_none());

    // Paste is the third item, the separator not being counted, and picking closes the menu
    tree.click(center(&tree, rows[3]));
    assert_eq!(picked.get(), Some(2));
    assert!(!menu.is_open() && tree.nodes.roots.is_empty());
}

#[test]
fn a_click_outside_closes_a_menu_without_picking() {
    let mut tree = RenderTree::new();
    let (menu, picked) = menu();
    menu.open_at(&mut tree.ui(), Vec2::new(20.0, 20.0));
    let (backdrop, ..) = open_menu(&tree);
    let handlers = tree.globals.key_handlers();
    assert_eq!(handlers, 1);

    clear(&mut tree);
    lay_out(&mut tree, backdrop, Vec2::ZERO, WINDOW, 0);
    tree.click(Vec2::new(700.0, 500.0));
    assert!(!menu.is_open() && picked.get().is_none());
    assert!(tree.nodes.roots.is_empty());
    // and the Escape handler went with it
    assert_eq!(tree.globals.key_handlers(), 0);
}

#[test]
fn a_menu_opened_at_the_edge_is_moved_inside() {
    let mut tree = RenderTree::new();
    let (menu, _) = menu();
    menu.open_at(&mut tree.ui(), Vec2::new(790.0, 590.0));
    let (_, list, _) = open_menu(&tree);
    // 160 wide, and 32 + 9 + 32 + 32 high with 4 above and below
    assert_eq!(frame(&tree, list).geometry.offset, Vec2::new(640.0, 487.0));
    // opening it again changes nothing
    menu.open_at(&mut tree.ui(), Vec2::ZERO);
    assert_eq!(tree.nodes.roots.len(), 1);
}

#[test]
fn a_menu_without_items_does_not_open() {
    let mut tree = RenderTree::new();
    let menu = Menu::new(100.0).separator().build();
    menu.open_at(&mut tree.ui(), Vec2::ZERO);
    assert!(!menu.is_open() && tree.nodes.roots.is_empty());
}

#[test]
fn a_menu_opens_under_its_node() {
    let mut tree = RenderTree::new();
    let (menu, _) = menu();
    let anchor = tree
        .ui()
        .frame(Frame::new(Size::Px(80.0), Size::Px(30.0), BLACK));
    place(
        &mut tree,
        anchor,
        Vec2::new(40.0, 50.0),
        Vec2::new(80.0, 30.0),
        0,
    );
    menu.open_below(&mut tree.ui(), anchor);
    let (_, list, _) = open_menu(&tree);
    // its top left corner is 4 below the node's bottom left corner
    assert_eq!(frame(&tree, list).geometry.offset, Vec2::new(40.0, 84.0));
}

/// A splitter of `Size` along its axis, with its divider where the first pane ends.
fn split(vertical: bool) -> (RenderTree, crate::widgets::SplitterHandle, Rc<RefCell<Vec<f32>>>) {
    let mut tree = RenderTree::new();
    let sizes = Rc::new(RefCell::new(Vec::new()));
    let seen = sizes.clone();
    let (width, height) = if vertical {
        (Size::Px(100.0), Size::Px(400.0))
    } else {
        (Size::Px(400.0), Size::Px(100.0))
    };
    let splitter = if vertical {
        Splitter::vertical(width, height)
    } else {
        Splitter::horizontal(width, height)
    };
    let split = splitter
        .first_size(150.0)
        .min_sizes(50.0, 50.0)
        .on_resize(move |_, size| seen.borrow_mut().push(size))
        .build(&mut tree.ui(), |_| {}, |_| {});
    let total = if vertical {
        Vec2::new(100.0, 400.0)
    } else {
        Vec2::new(400.0, 100.0)
    };
    tree.nodes.node_mut(split.root).element.geometry_mut().size = total;
    let (pos, size) = if vertical {
        (Vec2::new(0.0, 150.0), Vec2::new(100.0, 6.0))
    } else {
        (Vec2::new(150.0, 0.0), Vec2::new(6.0, 100.0))
    };
    clear(&mut tree);
    place(&mut tree, split.divider, pos, size, 0);
    (tree, split, sizes)
}

#[test]
fn dragging_the_divider_resizes_the_first_pane_inside_the_minimums() {
    let (mut tree, split, sizes) = split(false);
    assert_eq!(split.size(), 150.0);

    // the divider is 6 wide at 150, and the drag begins on it
    tree.press(Vec2::new(152.0, 50.0));
    tree.drag(Vec2::new(202.0, 50.0));
    assert_eq!(split.size(), 200.0);
    assert_eq!(frame(&tree, split.first).geometry.width, Size::Px(200.0));

    // the second pane keeps 50, with the divider between
    tree.drag(Vec2::new(700.0, 50.0));
    assert_eq!(split.size(), 344.0);
    // and when the pointer comes back it is measured from where the drag began, not stuck
    tree.drag(Vec2::new(302.0, 50.0));
    assert_eq!(split.size(), 300.0);
    tree.drag(Vec2::new(-500.0, 50.0));
    assert_eq!(split.size(), 50.0);
    tree.release();

    // only changes are reported, in order
    assert_eq!(*sizes.borrow(), [200.0, 344.0, 300.0, 50.0]);
}

#[test]
fn a_vertical_splitter_follows_the_pointer_up_and_down() {
    let (mut tree, split, _) = split(true);
    tree.press(Vec2::new(50.0, 152.0));
    tree.drag(Vec2::new(500.0, 202.0));
    assert_eq!(split.size(), 200.0);
    assert_eq!(frame(&tree, split.first).geometry.height, Size::Px(200.0));
    // sideways does nothing
    assert_eq!(frame(&tree, split.first).geometry.width, Size::Fill);
    tree.release();
}

#[test]
fn the_app_sets_the_size_of_a_splitter_without_a_report() {
    let (mut tree, split, sizes) = split(false);
    split.set_size(&mut tree.ui(), 100.0);
    assert_eq!(split.size(), 100.0);
    assert_eq!(frame(&tree, split.first).geometry.width, Size::Px(100.0));
    // kept inside the minimums
    split.set_size(&mut tree.ui(), 10.0);
    assert_eq!(split.size(), 50.0);
    split.set_size(&mut tree.ui(), 1000.0);
    assert_eq!(split.size(), 344.0);
    assert!(sizes.borrow().is_empty());
}

#[test]
fn a_splitter_can_be_sized_before_its_first_layout() {
    let mut tree = RenderTree::new();
    let split = Splitter::horizontal(Size::Fill, Size::Fill)
        .min_sizes(50.0, 50.0)
        .build(&mut tree.ui(), |_| {}, |_| {});
    // no layout yet, so nothing is known of the room, and the size is not cut down for it
    split.set_size(&mut tree.ui(), 300.0);
    assert_eq!(split.size(), 300.0);
    split.set_size(&mut tree.ui(), 10.0);
    assert_eq!(split.size(), 50.0);
}
