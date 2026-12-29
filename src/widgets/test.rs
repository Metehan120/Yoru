use yoru_core::raw_elements::ElementKind;
use crate::input::{ElementState, Key, KeyCode, KeyEvent, NamedKey, PhysicalKey};
use crate::widgets::{
    Button, Collapsible, ColorPicker, Dropdown, HoverArea, Menu, MenuStyle, Modal, PasswordInput,
    Popover, ProgressBar, RadioGroup, Slider, Spinner, Splitter, Tabs, Text, TextInput, Toast,
    Toggle, Tooltip, VirtualList, color_picker::Hsv, menu::fit,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use yoru_core::testing::{Element, RenderTree, Target, Transform, tree_with_gpu};
use crate::{
    NodeId,
    raw_elements::frame::Frame,
    utils::{Backdrop, Bounds, Color, Size, Vec2},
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

fn press(tree: &mut RenderTree, key: Key, repeat: bool) {
    tree.key(&KeyEvent {
        // only the logical key is looked at
        physical_key: PhysicalKey::Code(KeyCode::Enter),
        logical_key: key.clone(),
        text: None,
        location: crate::winit::keyboard::KeyLocation::Standard,
        state: ElementState::Pressed,
        repeat,
        text_with_all_modifiers: None,
        key_without_modifiers: key,
    });
}

fn keys(tree: &mut RenderTree, keys: &[NamedKey]) {
    for &key in keys {
        press(tree, Key::Named(key), false);
    }
}

#[test]
fn an_open_dropdown_is_used_with_the_keys_and_gives_the_focus_back() {
    use NamedKey::{ArrowDown, ArrowUp, End, Enter, Home};
    let mut tree = RenderTree::new();
    let picked = Rc::new(RefCell::new(Vec::new()));
    let seen = picked.clone();
    let dropdown = Dropdown::new(["a", "b", "c"], 100.0)
        .selected(1)
        .on_change(move |_, index| seen.borrow_mut().push(index))
        .build(&mut tree.ui());
    let submits = Rc::new(Cell::new(0));
    let count = submits.clone();
    let field = TextInput::new(100.0)
        .on_submit(move |_, _| count.set(count.get() + 1))
        .build(&mut tree.ui());
    field.focus(&mut tree.ui());

    // from the selected option, and picking it again is not a change
    dropdown.open(&mut tree.ui());
    keys(&mut tree, &[Enter]);
    assert!(!dropdown.is_open() && picked.borrow().is_empty());

    for (moves, expected) in [
        (vec![ArrowDown], 2),
        // around the end
        (vec![ArrowDown], 0),
        (vec![ArrowUp], 2),
        (vec![Home], 0),
        (vec![End, ArrowUp], 1),
    ] {
        dropdown.open(&mut tree.ui());
        keys(&mut tree, &moves);
        press(&mut tree, Key::Character(" ".into()), false);
        assert_eq!(dropdown.selected(), Some(expected));
        assert!(!dropdown.is_open());
        assert_eq!(tree.ui().focused(), Some(field.root));
    }
    assert_eq!(*picked.borrow(), [2, 0, 2, 0, 1]);
    // the field behind the list saw none of it
    assert_eq!((submits.get(), field.text().as_str()), (0, ""));
}

#[test]
fn a_focused_dropdown_opens_with_a_key_that_does_not_also_pick() {
    let mut tree = RenderTree::new();
    let dropdown = Dropdown::new(["a", "b"], 100.0)
        .selected(0)
        .focus_on_click(true)
        .build(&mut tree.ui());
    assert!(tree.ui().focus(dropdown.root));
    keys(&mut tree, &[NamedKey::Enter]);
    assert!(dropdown.is_open());
    // Enter is still held
    press(&mut tree, Key::Named(NamedKey::Enter), true);
    assert!(dropdown.is_open());
    keys(&mut tree, &[NamedKey::ArrowDown, NamedKey::Enter]);
    assert_eq!((dropdown.is_open(), dropdown.selected()), (false, Some(1)));
    assert_eq!(tree.ui().focused(), Some(dropdown.root));

    // one that was not asked to takes no focus
    let plain = Dropdown::new(["a"], 100.0).build(&mut tree.ui());
    assert!(!tree.ui().focus(plain.root));
}

#[test]
fn a_long_dropdown_scrolls_to_the_option_the_keys_reach() {
    let mut tree = RenderTree::new();
    let options = (0..30).map(|i| i.to_string());
    let dropdown = Dropdown::new(options, 100.0).selected(0).build(&mut tree.ui());
    dropdown.open(&mut tree.ui());
    let list = open_menu(&tree).1;
    assert!(tree.ui().frame_mut(list).unwrap().round_clip);
    let scroll = |tree: &mut RenderTree| tree.ui().scroll_of(list).unwrap().y() / 36.0;
    // eight show, so the eighth needs no scrolling
    keys(&mut tree, &[NamedKey::ArrowDown; 7]);
    assert_eq!(scroll(&mut tree), 0.0);
    keys(&mut tree, &[NamedKey::ArrowDown]);
    assert_eq!(scroll(&mut tree), 1.0);
    keys(&mut tree, &[NamedKey::End]);
    assert_eq!(scroll(&mut tree), 22.0);
    keys(&mut tree, &[NamedKey::Home]);
    assert_eq!(scroll(&mut tree), 0.0);
}

#[test]
fn a_hover_area_clips_round_only_if_asked() {
    let mut tree = RenderTree::new();
    let area = || HoverArea::new(Size::Fill, Size::Fill);
    for (area, round) in [(area(), false), (area().round_clip(true), true)] {
        let id = area.build(&mut tree.ui(), |_| {});
        let mut ui = tree.ui();
        let frame = ui.frame_mut(id).unwrap();
        assert_eq!((frame.geometry.clip, frame.round_clip), (true, round));
    }
}

#[test]
fn the_keys_of_a_menu_skip_what_cannot_be_picked() {
    use NamedKey::{ArrowDown, ArrowUp, Enter};
    let mut tree = RenderTree::new();
    let (menu, picked) = menu();
    menu.open_at(&mut tree.ui(), Vec2::ZERO);
    // nothing is highlighted yet
    keys(&mut tree, &[Enter]);
    assert!(menu.is_open() && picked.get().is_none());
    // Cut, then past the disabled Copy to Paste
    keys(&mut tree, &[ArrowDown, ArrowDown, Enter]);
    assert_eq!((menu.is_open(), picked.get()), (false, Some(2)));

    menu.open_at(&mut tree.ui(), Vec2::ZERO);
    keys(&mut tree, &[ArrowUp, ArrowUp, Enter]);
    assert_eq!(picked.get(), Some(0));
}

#[test]
fn the_pointer_and_the_keys_share_one_highlight() {
    let mut tree = RenderTree::new();
    let (menu, _) = menu();
    menu.open_at(&mut tree.ui(), Vec2::ZERO);
    let (backdrop, _, rows) = open_menu(&tree);
    let rest = frame(&tree, rows[0]).style.color.get_color();
    clear(&mut tree);
    lay_out(&mut tree, backdrop, Vec2::ZERO, WINDOW, 0);
    let lit = |tree: &RenderTree| -> Vec<bool> {
        [rows[0], rows[3]]
            .iter()
            .map(|&row| frame(tree, row).style.color.get_color() != rest)
            .collect()
    };
    let over = center(&tree, rows[0]);
    tree.hover(over);
    assert_eq!(lit(&tree), [true, false]);
    keys(&mut tree, &[NamedKey::ArrowDown]);
    assert_eq!(lit(&tree), [false, true]);
    // leaving the row the keys moved on from changes nothing
    tree.hover(Vec2::new(700.0, 500.0));
    assert_eq!(lit(&tree), [false, true]);
}

#[test]
fn a_focused_slider_moves_with_the_keys() {
    use NamedKey::{ArrowLeft, ArrowUp, End, Home};
    let mut tree = RenderTree::new();
    let (calls, count) = counter();
    let slider = Slider::new(100.0)
        .value(0.5)
        .focus_on_click(true)
        .on_change(move |_, _| count.set(count.get() + 1))
        .build(&mut tree.ui());
    tree.ui().focus(slider.root);
    keys(&mut tree, &[ArrowLeft]);
    assert!((slider.value() - 0.45).abs() < 1e-5);
    keys(&mut tree, &[Home]);
    assert_eq!((slider.value(), calls.get()), (0.0, 2));
    // already there
    keys(&mut tree, &[ArrowLeft]);
    assert_eq!(calls.get(), 2);
    keys(&mut tree, &[End, ArrowUp]);
    assert_eq!((slider.value(), calls.get()), (1.0, 3));
}

#[test]
fn clicking_an_option_lets_the_keys_choose_the_others() {
    let mut tree = RenderTree::new();
    let group = RadioGroup::new(["a", "b", "c"], 100.0)
        .focus_on_click(true)
        .build(&mut tree.ui());
    clear(&mut tree);
    lay_out(&mut tree, group.root, Vec2::ZERO, WINDOW, 0);
    let first = children(&tree, group.root)[0];
    let at = center(&tree, first);
    tree.click(at);
    assert_eq!(tree.ui().focused(), Some(group.root));
    keys(&mut tree, &[NamedKey::ArrowUp]);
    assert_eq!(group.selected(), Some(2));
}

#[test]
fn a_collapsible_shows_its_content_on_a_click() {
    let mut tree = RenderTree::new();
    let (calls, count) = counter();
    let section = Collapsible::new("More", Size::Px(200.0))
        .on_change(move |_, _| count.set(count.get() + 1))
        .build(&mut tree.ui(), |ui| {
            Text::new("content").build(ui);
        });
    let content = children(&tree, section.body)[0];
    assert!(!section.is_open() && !tree.ui().is_shown(content));

    clear(&mut tree);
    place(&mut tree, section.header, Vec2::ZERO, Vec2::new(200.0, 36.0), 0);
    tree.click(Vec2::splat(10.0));
    assert!(section.is_open() && tree.ui().is_shown(content));
    assert_eq!(calls.get(), 1);
    // the app closing it is not reported
    section.toggle(&mut tree.ui());
    assert!(!tree.ui().is_shown(content));
    assert_eq!(calls.get(), 1);
}

#[test]
fn a_collapsible_is_as_high_as_what_it_shows() {
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let section = Collapsible::new("More", Size::Px(200.0)).build(&mut tree.ui(), |ui| {
        ui.frame(Frame::new(Size::Px(50.0), Size::Px(40.0), BLACK));
    });
    for (open, height) in [(false, 36.0), (true, 36.0 + 40.0 + 24.0), (false, 36.0)] {
        section.set_open(&mut tree.ui(), open);
        tree.prepare();
        let area = tree.ui().area(section.root).unwrap();
        assert_eq!(area.size.get(), Vec2::new(200.0, height).get());
    }
}

#[test]
fn a_spinner_turns_only_while_it_is_shown() {
    let mut tree = RenderTree::new();
    let parent = tree.ui().frame(Frame::new(Size::Fill, Size::Fill, BLACK));
    let mut spinner = parent;
    tree.ui().child_of(parent, |ui| spinner = Spinner::new(20.0).build(ui));
    assert!(tree.animations.is_empty());
    tree.run_updates();
    tree.run_updates();
    assert!(!tree.animations.is_empty());

    // a turn that ends is followed by another
    let start = Instant::now();
    let turn = Duration::from_secs(10);
    tree.run_animations(start);
    tree.run_animations(start + turn);
    assert!(tree.animations.is_empty());
    tree.run_updates();
    assert!(!tree.animations.is_empty());

    // but not under a hidden parent
    tree.ui().frame_mut(parent).unwrap().visible = false;
    tree.run_animations(start + turn);
    tree.run_animations(start + turn * 2);
    tree.run_updates();
    assert!(tree.animations.is_empty());
    tree.ui().frame_mut(parent).unwrap().visible = true;
    tree.run_updates();
    assert!(!tree.animations.is_empty());
}

#[test]
fn toasts_stack_up_and_go_by_themselves_or_with_a_click() {
    let mut tree = RenderTree::new();
    let toast = Toast::new()
        .duration(Duration::from_secs(4))
        .build(&mut tree.ui());
    let first = toast.show(&mut tree.ui(), "one");
    let second = toast.show(&mut tree.ui(), "two");
    assert_eq!(children(&tree, toast.root), [first, second]);

    clear(&mut tree);
    place(&mut tree, first, Vec2::ZERO, Vec2::splat(20.0), 400);
    tree.click(Vec2::splat(10.0));
    assert_eq!(children(&tree, toast.root), [second]);

    tree.run_tasks(Instant::now() + Duration::from_secs(3));
    assert_eq!(children(&tree, toast.root), [second]);
    tree.run_tasks(Instant::now() + Duration::from_secs(5));
    assert!(children(&tree, toast.root).is_empty());

    toast.show(&mut tree.ui(), "three");
    toast.clear(&mut tree.ui());
    assert!(children(&tree, toast.root).is_empty());
}

#[test]
fn a_toast_leaves_the_window_around_it_alone() {
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    let (clicks, count) = counter();
    let mut button = Frame::new(Size::Fill, Size::Fill, BLACK);
    button.set_on_click(move |_, _| count.set(count.get() + 1));
    tree.ui().frame(button);
    let toast = Toast::new().build(&mut tree.ui());
    let id = toast.show(&mut tree.ui(), "Saved");
    tree.prepare();
    // at the bottom right, 16 from the edges
    let area = tree.ui().area(id).unwrap();
    let end = area.pos + area.size;
    assert_eq!(end.get(), Vec2::new(384.0, 284.0).get());

    tree.click(Vec2::splat(20.0));
    assert_eq!(clicks.get(), 1);
    // and a click on it does not go through
    tree.click(end - Vec2::splat(5.0));
    assert_eq!(clicks.get(), 1);
    assert!(children(&tree, toast.root).is_empty());
}

#[test]
fn colors_survive_the_way_through_hue_and_back() {
    let none = Hsv(0.0, 0.0, 0.0);
    let steps = || (0..=255).step_by(15).chain([1, 127, 254]);
    for r in steps() {
        for g in steps() {
            for b in steps() {
                let (r, g, b) = (r as u8, g as u8, b as u8);
                let hsv = Hsv::from_color(Color::rgb(r, g, b), none);
                assert_eq!(hsv.bytes(), [r, g, b], "{hsv:?}");
            }
        }
    }
    // both ends of the bar are red
    assert_eq!(Hsv(1.0, 1.0, 1.0).bytes(), [255, 0, 0]);
}

/// A picker 200 wide, laid out at the corner of the window, with the colors it reports.
fn picker(value: Color) -> (RenderTree, crate::widgets::ColorPickerHandle, Rc<RefCell<Vec<Color>>>) {
    let mut tree = RenderTree::new();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let report = seen.clone();
    let picker = ColorPicker::new(200.0)
        .value(value)
        .on_change(move |_, color| report.borrow_mut().push(color))
        .build(&mut tree.ui());
    clear(&mut tree);
    lay_out(&mut tree, picker.root, Vec2::ZERO, WINDOW, 0);
    (tree, picker, seen)
}

#[test]
fn a_color_picker_keeps_its_hue_through_black() {
    let (mut tree, picker, seen) = picker(Color::rgb(0, 0, 255));
    // the bottom right corner of the square is black, and the top right the hue itself
    tree.press(Vec2::new(199.9, 159.9));
    tree.drag(Vec2::new(300.0, 300.0));
    assert_eq!(picker.value(), Color::BLACK);
    tree.drag(Vec2::new(300.0, -50.0));
    tree.release();
    assert_eq!(picker.value(), Color::rgb(0, 0, 255));
    assert_eq!(seen.borrow().last(), Some(&Color::rgb(0, 0, 255)));

    // a third along the bar, which starts 12 under the square, is green
    tree.press(Vec2::new(200.0 / 3.0, 179.0));
    tree.release();
    assert_eq!(picker.value(), Color::rgb(0, 255, 0));

    // the app setting it is not a change
    let calls = seen.borrow().len();
    picker.set_value(&mut tree.ui(), Color::hex(0x123456));
    assert_eq!((picker.value(), seen.borrow().len()), (Color::hex(0x123456), calls));
}

#[test]
fn a_color_picker_takes_a_whole_hex_code() {
    use crate::input::TextEvent;
    let (mut tree, picker, seen) = picker(Color::rgb(255, 0, 0));
    let field = *children(&tree, picker.root).last().unwrap();
    assert!(tree.ui().focus(field));
    keys(&mut tree, &[NamedKey::Backspace; 7]);
    tree.text(&TextEvent::Commit("3e63d".into()));
    // not one yet
    assert!(seen.borrow().is_empty());
    tree.text(&TextEvent::Commit("d".into()));
    assert_eq!(*seen.borrow(), [Color::hex(0x3E63DD)]);
    assert_eq!(picker.value(), Color::hex(0x3E63DD));
}

#[test]
fn a_popover_opens_next_to_its_button_and_closes_outside() {
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    let (closed, count) = counter();
    let popover = Popover::new(Size::Px(120.0), Size::Auto)
        .on_close(move |_| count.set(count.get() + 1))
        .build(&mut tree.ui(), |ui| {
            ui.frame(Frame::new(Size::Px(50.0), Size::Px(80.0), BLACK));
        });
    let mut anchor = |at: Vec2| {
        let button = Frame::new(Size::Px(60.0), Size::Px(30.0), BLACK).at(at);
        tree.ui().frame(button)
    };
    let cases = [
        // under it, 4 below
        (anchor(Vec2::new(20.0, 10.0)), Vec2::new(20.0, 44.0)),
        // above it, and moved in from the right edge
        (anchor(Vec2::new(330.0, 260.0)), Vec2::new(280.0, 176.0)),
    ];
    tree.prepare();
    for (button, expected) in cases {
        popover.open_below(&mut tree.ui(), button);
        tree.prepare();
        let area = tree.ui().area(popover.card).unwrap();
        assert_eq!(area.pos.get(), expected.get());
        assert_eq!(area.size.get(), Vec2::new(120.0, 80.0).get());
        // on it, and then outside
        tree.click(expected + Vec2::splat(5.0));
        assert!(popover.is_open());
        tree.click(Vec2::new(200.0, 150.0));
        assert!(!popover.is_open());
        tree.prepare();
    }
    assert_eq!(closed.get(), 2);
}

/// The frames under `id`, itself included, that have a backdrop.
fn glass_in(tree: &RenderTree, id: NodeId) -> Vec<NodeId> {
    let node = tree.nodes.node(id);
    let own = match &node.element {
        Element::Frame(frame) => frame.backdrop.is_some(),
        _ => false,
    };
    let below = children(tree, id);
    let below = below.into_iter().flat_map(|child| glass_in(tree, child));
    own.then_some(id).into_iter().chain(below).collect()
}

#[test]
fn a_backdrop_is_on_the_surface_of_a_widget() {
    let mut tree = RenderTree::new();
    let glass = Backdrop::blur(8.0);
    let ui = &mut tree.ui();
    let on_root: [NodeId; 8] = [
        Button::new("a", 80.0, 30.0)
            .backdrop(glass)
            .build(ui)
            .into(),
        TextInput::new(80.0).backdrop(glass).build(ui).into(),
        PasswordInput::new(80.0).backdrop(glass).build(ui).into(),
        Toggle::new().backdrop(glass).build(ui).into(),
        Dropdown::new(["a"], 80.0).backdrop(glass).build(ui).into(),
        ProgressBar::new(80.0).backdrop(glass).build(ui).bar,
        HoverArea::new(Size::Fill, Size::Fill)
            .backdrop(glass)
            .build(ui, |_| {}),
        VirtualList::new(80.0, 80.0).backdrop(glass).build(ui).list,
    ];
    // the parts of these that have a color, and not the room around them
    let slider = Slider::new(80.0).backdrop(glass).build(ui).root;
    let tabs = Tabs::new(80.0, 80.0)
        .tab("a", |_| {})
        .tab("b", |_| {})
        .backdrop(glass)
        .build(ui)
        .root;
    let section = Collapsible::new("a", Size::Fill)
        .backdrop(glass)
        .build(ui, |_| {});
    let modal = Modal::new(Size::Auto, Size::Auto)
        .backdrop(glass)
        .build(ui, |_| {});
    let popover = Popover::new(Size::Auto, Size::Auto)
        .backdrop(glass)
        .build(ui, |_| {});
    let toast = Toast::new().backdrop(glass).build(ui);
    let message = toast.show(ui, "a");

    for id in on_root {
        assert_eq!(glass_in(&tree, id), [id]);
    }
    assert_eq!(glass_in(&tree, slider), [children(&tree, slider)[0]]);
    assert_eq!(glass_in(&tree, tabs).len(), 2);
    assert!(!glass_in(&tree, tabs).contains(&tabs));
    assert_eq!(glass_in(&tree, section.root), [section.header]);
    assert_eq!(glass_in(&tree, modal.root), [modal.card]);
    assert_eq!(glass_in(&tree, popover.card), [popover.card]);
    assert_eq!(glass_in(&tree, toast.root), [message]);
}

#[test]
fn an_open_list_of_glass_has_its_color_once() {
    let mut tree = RenderTree::new();
    let color = Color::rgba(20, 20, 30, 90);
    for glass in [false, true] {
        let style = MenuStyle {
            background: color,
            ..MenuStyle::default()
        };
        let mut menu = Menu::new(100.0).item("a").item("b").style(style);
        if glass {
            menu = menu.backdrop(Backdrop::blur(8.0));
        }
        let menu = menu.build();
        menu.open_at(&mut tree.ui(), Vec2::ZERO);
        let (_, list, rows) = open_menu(&tree);
        assert_eq!(frame(&tree, list).backdrop.is_some(), glass);
        assert_eq!(frame(&tree, list).style.color, color);
        let rest = if glass { Color::TRANSPARENT } else { color };
        for row in &rows {
            assert_eq!(frame(&tree, *row).style.color, rest);
        }
        menu.close(&mut tree.ui());
    }
}

#[test]
fn the_list_of_a_glass_dropdown_and_a_tooltip_are_glass() {
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    let glass = Backdrop::blur(8.0);
    let ui = &mut tree.ui();
    let dropdown = Dropdown::new(["a", "b"], 80.0).backdrop(glass).build(ui);
    let button = Button::new("a", 80.0, 30.0).at((0.0, 100.0)).build(ui);
    let tip = Tooltip::new("a").backdrop(glass).attach(ui, button);
    tree.prepare();
    dropdown.open(&mut tree.ui());
    let (_, list, _) = open_menu(&tree);
    assert_eq!(glass_in(&tree, list), [list]);
    dropdown.close(&mut tree.ui());

    tip.enter(&mut tree.ui());
    tree.run_tasks(Instant::now() + Duration::from_secs(1));
    assert!(tip.is_shown());
    let shown = *tree.nodes.roots.last().unwrap();
    assert_eq!(glass_in(&tree, shown), [shown]);
}

#[test]
fn every_handler_of_a_widget_runs() {
    use crate::input::{MouseKind, TouchPhase, TouchpadKind};

    let mut tree = RenderTree::new();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = |name: &'static str| {
        let seen = seen.clone();
        move || seen.borrow_mut().push(name)
    };
    let (key, mouse) = (log("key"), log("mouse"));
    let (on_key, on_mouse) = (move || key.clone(), move || mouse.clone());
    let ui = &mut tree.ui();
    let area = Size::Px(80.0);

    let (k, m) = (on_key(), on_mouse());
    let button = Button::new("a", 80.0, 30.0)
        .on_key(move |_, _, _| k())
        .on_mouse(move |_, _, _| m())
        .build(ui);
    let (k, m) = (on_key(), on_mouse());
    let hover = HoverArea::new(area, area)
        .on_key(move |_, _, _| k())
        .on_mouse(move |_, _, _| m())
        .build(ui, |_| {});
    let (k, m) = (on_key(), on_mouse());
    let list = VirtualList::new(80.0, 80.0)
        .on_key(move |_, _, _| k())
        .on_mouse(move |_, _, _| m())
        .build(ui);
    let m = on_mouse();
    let bar = ProgressBar::new(80.0)
        .on_mouse(move |_, _, _| m())
        .build(ui);
    let (k, m) = (on_key(), on_mouse());
    let (click, over, leave) = (log("click"), log("hover"), log("leave"));
    let (moved, drag, wheel) = (log("move"), log("drag"), log("wheel"));
    let (pinch, touchpad) = (log("pinch"), log("touchpad"));
    let text = Text::new("a")
        .selectable(false)
        .on_key(move |_, _, _| k())
        .on_mouse(move |_, _, _| m())
        .on_click(move |_| click())
        .on_hover(move |_| over())
        .on_leave(move |_| leave())
        .on_move(move |_, _| moved())
        .on_drag(move |_, _| drag())
        .on_wheel(move |_, _| {
            wheel();
            true
        })
        .on_pinch(move |_, _, _| {
            pinch();
            true
        })
        .on_touchpad(move |_, _, _| touchpad())
        .build(ui);

    let at = Vec2::splat(5.0);
    let size = Vec2::splat(20.0);
    for id in [button.into(), hover, list.list, text] {
        tree.ui().focus(id);
        keys(&mut tree, &[NamedKey::Enter]);
        assert_eq!(seen.take(), ["key"]);
    }
    for id in [button.into(), hover, list.list, bar.bar, text] {
        clear(&mut tree);
        place(&mut tree, id, Vec2::ZERO, size, 0);
        tree.mouse(MouseKind::Move, at);
        assert_eq!(seen.take(), ["mouse"]);
    }

    // the text is still the one under the cursor
    tree.hover(at);
    assert_eq!(seen.take(), ["hover", "move"]);
    tree.press(at);
    tree.drag(at + Vec2::splat(8.0));
    tree.release();
    let dragged = seen.take();
    assert!(dragged.contains(&"drag"), "{dragged:?}");
    tree.click(at);
    assert_eq!(seen.take(), ["click"]);
    tree.scroll(at, Vec2::new(0.0, 5.0));
    assert_eq!(seen.take(), ["wheel"]);
    tree.start_pinch(at);
    tree.move_pinch(0.5, at);
    assert!(seen.take().contains(&"pinch"));
    tree.touchpad(TouchpadKind::Hold, TouchPhase::Started, at);
    assert_eq!(seen.take(), ["touchpad"]);
    tree.hover(Vec2::splat(500.0));
    assert_eq!(seen.take(), ["leave"]);
}
