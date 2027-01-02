use crate::input::{ElementState, Key, KeyCode, KeyEvent, NamedKey, PhysicalKey, TextEvent};
use crate::widgets::{
    Button, Collapsible, ColorPicker, ComboBox, ComboBoxStyle, Date, DatePicker, DatePickerStyle,
    Dropdown, DropdownStyle, HoverArea, Menu, MenuStyle, Modal, NumberInput, NumberInputStyle,
    PasswordInput, Popover, ProgressBar, RadioGroup, Slider, Spinner, Splitter, Table, TableSort,
    TableStyle, Tabs, Text, TextInput, TextInputStyle, Toast, Toggle, Tooltip, VirtualList, Widget,
    WidgetColor, WidgetTheme, color_picker::Hsv, menu::fit,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};
use yoru_core::__private::color_number;
use yoru_core::raw_elements::ElementKind;

use crate::{
    NodeId,
    raw_elements::frame::Frame,
    utils::{Backdrop, Bounds, Color, Size, Vec2},
};
use yoru_core::testing::{Element, RenderTree, Target, Transform, tree_with_gpu};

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
        children(tree, group.root.id)
            .into_iter()
            .map(|row| frame(tree, children(tree, row)[1]).visible)
            .collect()
    };
    assert_eq!(
        (group.selected(), dots(&tree)),
        (Some(1), vec![false, true, false])
    );

    clear(&mut tree);
    lay_out(&mut tree, group.root.id, Vec2::ZERO, WINDOW, 0);
    let rows = children(&tree, group.root.id);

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
    lay_out(&mut tree, group.root.id, Vec2::ZERO, WINDOW, 0);
    // one for each option, and one for the keys of the group, which lets clicks through
    assert_eq!(tree.scene.targets.len(), 3);
    assert!(!tree.nodes.node(group.root.id).element.blocks_under());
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
    assert!(!modal.is_open() && !frame(&tree, modal.root.id).visible);

    modal.open(&mut tree.ui());
    assert!(modal.is_open() && frame(&tree, modal.root.id).visible);
    assert_eq!(tree.globals.key_handlers(), handlers + 1);
    // opening twice does not add a second Escape
    modal.open(&mut tree.ui());
    assert_eq!(tree.globals.key_handlers(), handlers + 1);

    // the card is in the middle of the shade
    let (middle, card) = (Vec2::new(35.0, 35.0), Vec2::splat(30.0));
    clear(&mut tree);
    place(&mut tree, behind.into(), Vec2::ZERO, Vec2::splat(100.0), 0);
    place(
        &mut tree,
        modal.root.id,
        Vec2::ZERO,
        Vec2::splat(100.0),
        200,
    );
    place(&mut tree, modal.card.id, middle, card, 200);

    // a click on the card is not one outside it, and the button is not reached
    tree.click(Vec2::splat(50.0));
    assert_eq!((clicks.get(), closed.get(), modal.is_open()), (0, 0, true));

    // outside the card closes it, and that click does not go on to the button
    tree.click(Vec2::splat(5.0));
    assert_eq!((clicks.get(), closed.get(), modal.is_open()), (0, 1, false));
    assert!(!frame(&tree, modal.root.id).visible);
    assert_eq!(tree.globals.key_handlers(), handlers);

    // closed, it is out of the layout, and the button works again
    clear(&mut tree);
    lay_out(&mut tree, behind.into(), Vec2::ZERO, WINDOW, 0);
    lay_out(&mut tree, modal.root.id, Vec2::ZERO, WINDOW, 200);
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
    place(
        &mut tree,
        modal.root.id,
        Vec2::ZERO,
        Vec2::splat(100.0),
        200,
    );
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
        anchor.into(),
        Vec2::new(40.0, 50.0),
        Vec2::new(80.0, 30.0),
        0,
    );
    menu.open_below(&mut tree.ui(), anchor.into());
    let (_, list, _) = open_menu(&tree);
    // its top left corner is 4 below the node's bottom left corner
    assert_eq!(frame(&tree, list).geometry.offset, Vec2::new(40.0, 84.0));
}

/// A splitter of `Size` along its axis, with its divider where the first pane ends.
fn split(
    vertical: bool,
) -> (
    RenderTree,
    crate::widgets::SplitterHandle,
    Rc<RefCell<Vec<f32>>>,
) {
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
    tree.nodes
        .node_mut(split.root.id)
        .element
        .geometry_mut()
        .size = total;
    let (pos, size) = if vertical {
        (Vec2::new(0.0, 150.0), Vec2::new(100.0, 6.0))
    } else {
        (Vec2::new(150.0, 0.0), Vec2::new(6.0, 100.0))
    };
    clear(&mut tree);
    place(&mut tree, split.divider.id, pos, size, 0);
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
    assert_eq!(frame(&tree, split.first.id).geometry.width, Size::Px(200.0));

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
    assert_eq!(
        frame(&tree, split.first.id).geometry.height,
        Size::Px(200.0)
    );
    // sideways does nothing
    assert_eq!(frame(&tree, split.first.id).geometry.width, Size::Fill);
    tree.release();
}

#[test]
fn the_app_sets_the_size_of_a_splitter_without_a_report() {
    let (mut tree, split, sizes) = split(false);
    split.set_size(&mut tree.ui(), 100.0);
    assert_eq!(split.size(), 100.0);
    assert_eq!(frame(&tree, split.first.id).geometry.width, Size::Px(100.0));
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
    let _ = field.focus(&mut tree.ui());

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
        assert_eq!(tree.ui().focused(), Some(field.root.id));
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
    assert!(tree.ui().focus(dropdown.root).is_ok());
    keys(&mut tree, &[NamedKey::Enter]);
    assert!(dropdown.is_open());
    // Enter is still held
    press(&mut tree, Key::Named(NamedKey::Enter), true);
    assert!(dropdown.is_open());
    keys(&mut tree, &[NamedKey::ArrowDown, NamedKey::Enter]);
    assert_eq!((dropdown.is_open(), dropdown.selected()), (false, Some(1)));
    assert_eq!(tree.ui().focused(), Some(dropdown.root.id));

    // one without `focus_on_click` is still reached and opened by the keyboard
    let plain = Dropdown::new(["a"], 100.0).build(&mut tree.ui());
    assert!(tree.ui().focus(plain.root).is_ok());
    keys(&mut tree, &[NamedKey::Enter]);
    assert!(plain.is_open());
}

#[test]
fn a_long_dropdown_scrolls_to_the_option_the_keys_reach() {
    let mut tree = RenderTree::new();
    let options = (0..30).map(|i| i.to_string());
    let dropdown = Dropdown::new(options, 100.0)
        .selected(0)
        .build(&mut tree.ui());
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
    let _ = tree.ui().focus(slider.root);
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
    lay_out(&mut tree, group.root.id, Vec2::ZERO, WINDOW, 0);
    let first = children(&tree, group.root.id)[0];
    let at = center(&tree, first);
    tree.click(at);
    assert_eq!(tree.ui().focused(), Some(group.root.id));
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
    let content = children(&tree, section.body.id)[0];
    assert!(!section.is_open() && !tree.ui().is_shown(content));

    clear(&mut tree);
    place(
        &mut tree,
        section.header.id,
        Vec2::ZERO,
        Vec2::new(200.0, 36.0),
        0,
    );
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
    let mut spinner = parent.id;
    tree.ui()
        .child_of(parent, |ui| spinner = Spinner::new(20.0).build(ui).into());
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
    assert_eq!(children(&tree, toast.root.id), [first, second]);

    clear(&mut tree);
    place(&mut tree, first.id, Vec2::ZERO, Vec2::splat(20.0), 400);
    tree.click(Vec2::splat(10.0));
    assert_eq!(children(&tree, toast.root.id), [second]);

    tree.run_tasks(Instant::now() + Duration::from_secs(3));
    assert_eq!(children(&tree, toast.root.id), [second]);
    tree.run_tasks(Instant::now() + Duration::from_secs(5));
    assert!(children(&tree, toast.root.id).is_empty());

    toast.show(&mut tree.ui(), "three");
    toast.clear(&mut tree.ui());
    assert!(children(&tree, toast.root.id).is_empty());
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
    assert!(children(&tree, toast.root.id).is_empty());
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
fn picker(
    value: Color,
) -> (
    RenderTree,
    crate::widgets::ColorPickerHandle,
    Rc<RefCell<Vec<Color>>>,
) {
    let mut tree = RenderTree::new();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let report = seen.clone();
    let picker = ColorPicker::new(200.0)
        .value(value)
        .on_change(move |_, color| report.borrow_mut().push(color))
        .build(&mut tree.ui());
    clear(&mut tree);
    lay_out(&mut tree, picker.root.id, Vec2::ZERO, WINDOW, 0);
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
    assert_eq!(
        (picker.value(), seen.borrow().len()),
        (Color::hex(0x123456), calls)
    );
}

#[test]
fn a_color_picker_takes_a_whole_hex_code() {
    let (mut tree, picker, seen) = picker(Color::rgb(255, 0, 0));
    let field = *children(&tree, picker.root.id).last().unwrap();
    assert!(tree.ui().focus(field).is_ok());
    keys(&mut tree, &[NamedKey::Backspace; 7]);
    tree.text(&TextEvent::Commit("3e63d".into()));
    // not one yet
    assert!(seen.borrow().is_empty());
    tree.text(&TextEvent::Commit("d".into()));
    assert_eq!(*seen.borrow(), [Color::hex(0x3E63DD)]);
    assert_eq!(picker.value(), Color::hex(0x3E63DD));
}

#[test]
fn a_color_picker_with_alpha_takes_it_from_its_bar_and_field() {
    let mut tree = RenderTree::new();
    let picker = ColorPicker::new(200.0)
        .value(Color::rgba(255, 0, 0, 128))
        .alpha(true)
        .build(&mut tree.ui());
    clear(&mut tree);
    lay_out(&mut tree, picker.root.id, Vec2::ZERO, WINDOW, 0);
    assert_eq!(picker.value(), Color::rgba(255, 0, 0, 128));

    // the bar of alpha is under the one of hues
    tree.press(Vec2::new(0.0, 205.0));
    tree.release();
    assert_eq!(picker.value(), Color::rgba(255, 0, 0, 0));

    let field = *children(&tree, picker.root.id).last().unwrap();
    assert!(tree.ui().focus(field).is_ok());
    keys(&mut tree, &[NamedKey::Backspace; 9]);
    tree.text(&TextEvent::Commit("3e63dd40".into()));
    assert_eq!(picker.value(), Color::rgba(0x3E, 0x63, 0xDD, 0x40));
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
        ProgressBar::new(80.0).backdrop(glass).build(ui).bar.id,
        HoverArea::new(Size::Fill, Size::Fill)
            .backdrop(glass)
            .build(ui, |_| {})
            .into(),
        VirtualList::new(80.0, 80.0)
            .backdrop(glass)
            .build(ui)
            .list
            .id,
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
    assert_eq!(glass_in(&tree, slider.id), [children(&tree, slider.id)[0]]);
    assert_eq!(glass_in(&tree, tabs.id).len(), 2);
    assert!(!glass_in(&tree, tabs.id).contains(&tabs.id));
    assert_eq!(glass_in(&tree, section.root.id), [section.header]);
    assert_eq!(glass_in(&tree, modal.root.id), [modal.card]);
    assert_eq!(glass_in(&tree, popover.card.id), [popover.card]);
    assert_eq!(glass_in(&tree, toast.root.id), [message]);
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
    for id in [
        NodeId::from(button),
        hover.root.into(),
        list.list.into(),
        text.into(),
    ] {
        let _ = tree.ui().focus(id);
        keys(&mut tree, &[NamedKey::Enter]);
        assert_eq!(seen.take(), ["key"]);
    }
    for id in [
        NodeId::from(button),
        hover.root.into(),
        list.list.into(),
        bar.bar.into(),
        text.into(),
    ] {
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

#[test]
fn a_virtual_list_scrolls_to_a_row_it_has_not_built() {
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let rows = Rc::new(RefCell::new(std::collections::HashMap::new()));
    let made = rows.clone();
    let list = VirtualList::new(200.0, 300.0)
        .count(1000)
        .row(move |ui, i, _| {
            // the list guesses these until it has built them
            let height = Size::Px(20.0 + (i % 7) as f32 * 30.0);
            let row = ui.frame(Frame::new(Size::Fill, height, BLACK));
            made.borrow_mut().insert(i, row);
        })
        .build(&mut tree.ui());
    let mut show = |row: usize| {
        list.scroll_to_row(&mut tree.ui(), row);
        // there is none
        list.scroll_to_row(&mut tree.ui(), 1000);
        for _ in 0..6 {
            tree.run_updates();
            tree.prepare();
        }
        assert!(!tree.nodes.is_dirty(), "it never settles");
        let area = tree.ui().area(rows.borrow()[&row]).unwrap();
        (area.pos.y(), area.end().y())
    };
    for row in [500, 999, 3, 700, 0] {
        let (top, bottom) = show(row);
        assert!(top > -1.0 && bottom < 301.0, "{row}: {top} to {bottom}");
    }
    // at the top of the list, then no further than it takes, and not at all if it is in view
    let near = |a: f32, b: f32| (a - b).abs() < 1.0;
    let (top, _) = show(700);
    assert!(near(top, 0.0), "{top}");
    let (_, bottom) = show(704);
    assert!(near(bottom, 300.0), "{bottom}");
    let before = show(703);
    assert_eq!(show(704).1, bottom);
    assert_eq!(show(703), before);
}

#[test]
fn a_table_sorts_selects_and_resizes() {
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    let (sorts, picks) = (Rc::default(), Rc::default());
    let (sorted, picked): (Rc<RefCell<Vec<_>>>, Rc<RefCell<Vec<_>>>) = (sorts, picks);
    let (sort, pick) = (sorted.clone(), picked.clone());
    let cells = Rc::new(RefCell::new(std::collections::HashMap::new()));
    let made = cells.clone();
    let table = Table::new(Size::Px(300.0), Size::Px(200.0))
        .column("a", 100.0)
        .column("b", 100.0)
        .count(100_000)
        .cell(move |ui, row, column| {
            // a text can be selected, but here the click is for the row
            let id = Text::new("some text").build(ui);
            made.borrow_mut().insert((row, column), id);
        })
        .on_sort(move |_, by| sort.borrow_mut().push(by))
        .on_select(move |_, row| pick.borrow_mut().push(row))
        .build(&mut tree.ui());
    let settle = |tree: &mut RenderTree| {
        for _ in 0..6 {
            tree.run_updates();
            tree.prepare();
        }
        assert!(!tree.nodes.is_dirty(), "it never settles");
    };
    let x = |tree: &mut RenderTree, cell| {
        let id = cells.borrow()[&cell];
        tree.ui().area(id).unwrap().pos.x()
    };
    settle(&mut tree);
    assert!(cells.borrow().len() < 100, "only what can be seen");

    // the second row, and from there with the keys, which scroll
    tree.click(Vec2::new(50.0, 1.0 + 36.0 + 34.0 + 10.0));
    keys(&mut tree, &[NamedKey::ArrowDown, NamedKey::End]);
    settle(&mut tree);
    assert_eq!(*picked.borrow(), [1, 2, 99_999]);
    let last = cells.borrow()[&(99_999, 0)];
    let area = tree.ui().area(last).unwrap();
    assert!(area.pos.y() > 36.0 && area.end().y() < 200.0, "{area:?}");
    assert_eq!(table.selected(), Some(99_999));

    // a header, twice, which leaves nothing selected
    for _ in 0..2 {
        tree.click(Vec2::new(150.0, 15.0));
        settle(&mut tree);
    }
    let by = |ascending| TableSort {
        column: 1,
        ascending,
    };
    assert_eq!(*sorted.borrow(), [by(true), by(false)]);
    assert_eq!((table.selected(), table.sort()), (None, Some(by(false))));

    // the edge of the first column, which moves the second
    table.scroll_to_row(&mut tree.ui(), 0);
    settle(&mut tree);
    let before = x(&mut tree, (0, 1));
    tree.press(Vec2::new(97.0, 15.0));
    tree.drag(Vec2::new(197.0, 15.0));
    settle(&mut tree);
    assert_eq!(x(&mut tree, (0, 1)), before + 100.0);
    tree.drag(Vec2::new(297.0, 15.0));
    tree.release();
    settle(&mut tree);
    assert_eq!(table.column_width(0), Some(300.0));
    assert_eq!(sorted.borrow().len(), 2, "a drag is not a click");

    // now it is wider than the table, and the header scrolls along
    tree.scroll(Vec2::new(50.0, 100.0), Vec2::new(500.0, 0.0));
    settle(&mut tree);
    let moved = before + 200.0 - x(&mut tree, (0, 1));
    assert_eq!(moved, 400.0 - 298.0);
    tree.press(Vec2::new(297.0 - moved, 15.0));
    tree.drag(Vec2::new(-500.0, 15.0));
    assert_eq!(table.column_width(0), Some(40.0));
}

#[test]
fn a_number_input_steps_and_keeps_what_is_typed_in_its_range() {
    let mut tree = RenderTree::new();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let values = seen.clone();
    let number = NumberInput::new(120.0)
        .range(10.0, 50.0)
        .step(0.1)
        .value(20.0)
        .on_change(move |_, value| values.borrow_mut().push(value))
        .build(&mut tree.ui());
    let shown = |tree: &RenderTree| {
        let clip = children(tree, number.root.id)[0];
        match &tree.nodes.node(children(tree, clip)[1]).element {
            Element::Text(text) => text.text.to_string(),
            _ => panic!("not a text"),
        }
    };
    assert_eq!(shown(&tree), "20.0");
    let _ = number.focus(&mut tree.ui());
    // without the tail that adding 0.1 leaves
    keys(&mut tree, &[NamedKey::ArrowUp; 3]);
    assert_eq!((number.value(), shown(&tree)), (20.3, "20.3".into()));
    assert_eq!(seen.borrow().last(), Some(&20.3));

    let mut typed = |text: &str, value: f64, after: f64, end: &str| {
        keys(&mut tree, &[NamedKey::Home]);
        for _ in 0..8 {
            keys(&mut tree, &[NamedKey::Delete]);
        }
        tree.text(&TextEvent::Commit(text.into()));
        assert_eq!(number.value(), value, "while typing {text}");
        assert_eq!(shown(&tree), text);
        keys(&mut tree, &[NamedKey::Enter]);
        assert_eq!((number.value(), shown(&tree)), (after, end.into()));
    };
    typed("42,57", 42.6, 42.6, "42.6");
    // on the way to 15 it is out of the range
    typed("1", 42.6, 10.0, "10.0");
    typed("900", 10.0, 50.0, "50.0");
    typed("abc", 50.0, 50.0, "50.0");
    typed("nan", 50.0, 50.0, "50.0");
    typed("", 50.0, 50.0, "50.0");
    assert_eq!(seen.borrow()[3..], [42.6, 10.0, 50.0]);
    keys(&mut tree, &[NamedKey::ArrowUp]);
    assert_eq!(number.value(), 50.0);

    number.set_range(&mut tree.ui(), 0.0, 5.0);
    assert_eq!((number.value(), seen.borrow().len()), (5.0, 6));
    let whole = NumberInput::new(80.0).value(-0.2).build(&mut tree.ui());
    whole.commit(&mut tree.ui());
    assert_eq!(whole.value(), 0.0);
}

#[test]
fn a_combo_box_shows_what_fits_and_picks_from_it() {
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let picked = Rc::new(RefCell::new(Vec::new()));
    let seen = picked.clone();
    let options = (0..5_000).map(|i| format!("Option {i}"));
    let combo = ComboBox::new(options, 200.0)
        .selected(7)
        .on_change(move |_, index| seen.borrow_mut().push(index))
        .build(&mut tree.ui());
    let text = |tree: &RenderTree| {
        let clip = children(tree, combo.root.id)[0];
        match &tree.nodes.node(children(tree, clip)[1]).element {
            Element::Text(text) => text.text.to_string(),
            _ => panic!("not a text"),
        }
    };
    assert_eq!(text(&tree), "Option 7");
    // a window tells it about the focus, and there is none
    let open = |tree: &mut RenderTree| {
        let _ = combo.focus(&mut tree.ui());
        combo.focused(&mut tree.ui(), true);
        tree.prepare();
        tree.prepare();
        assert!(combo.is_open());
    };
    open(&mut tree);
    assert_eq!(text(&tree), "");
    let list = *tree.nodes.roots.last().unwrap();
    let height = |tree: &mut RenderTree| tree.ui().area(list).unwrap().size.y();
    assert_eq!(height(&mut tree), 8.0 * 36.0);

    // two fit: 4321 and 1432 do not, 3210 and 321 do
    tree.text(&TextEvent::Commit("oPTION 321".into()));
    tree.prepare();
    assert_eq!(height(&mut tree), 8.0 * 36.0);
    tree.text(&TextEvent::Commit("0".into()));
    tree.prepare();
    assert_eq!(height(&mut tree), 36.0);
    keys(&mut tree, &[NamedKey::Enter]);
    assert_eq!(*picked.borrow(), [3210]);
    assert_eq!(
        (text(&tree), combo.is_open()),
        ("Option 3210".into(), false)
    );
    assert_eq!((tree.nodes.roots.len(), tree.ui().focused()), (1, None));

    // the keys start from the selected one, and nothing fits without a list
    open(&mut tree);
    keys(&mut tree, &[NamedKey::ArrowDown; 2]);
    tree.text(&TextEvent::Commit("x".into()));
    assert!(!combo.is_open());
    keys(&mut tree, &[NamedKey::Backspace, NamedKey::ArrowDown]);
    keys(&mut tree, &[NamedKey::ArrowDown, NamedKey::Enter]);
    assert_eq!(*picked.borrow(), [3210, 3212]);

    // a click on a row, which takes the focus from the field first
    open(&mut tree);
    tree.text(&TextEvent::Commit("option 1".into()));
    tree.prepare();
    let at = Vec2::new(50.0, 36.0 + 4.0 + 36.0 + 10.0);
    tree.click(at);
    combo.focused(&mut tree.ui(), false);
    assert_eq!(*picked.borrow(), [3210, 3212, 10]);
    assert_eq!((text(&tree), combo.is_open()), ("Option 10".into(), false));

    // leaving it changes nothing
    open(&mut tree);
    tree.text(&TextEvent::Commit("99".into()));
    tree.ui().blur();
    combo.focused(&mut tree.ui(), false);
    tree.run_tasks(Instant::now() + Duration::from_secs(1));
    assert_eq!((text(&tree), combo.is_open()), ("Option 10".into(), false));
    assert_eq!(combo.selected(), Some(10));

    // and the list goes with the field
    open(&mut tree);
    let _ = tree.ui().remove_element(combo.root);
    tree.prepare();
    assert!(tree.nodes.roots.is_empty() && !combo.is_open());
}

#[test]
fn dates_follow_the_calendar() {
    let date = |y, m, d| Date::new(y, m, d).unwrap();
    // every day of 800 years, one after the other
    let (mut at, mut weekday) = (date(1600, 1, 1), 5);
    while at.year() < 2400 {
        assert_eq!(at.weekday(), weekday, "{at}");
        assert_eq!(Date::new(at.year(), at.month(), at.day()), Some(at));
        let next = at.add_days(1);
        assert!(next > at && next.add_days(-1) == at, "{at} then {next}");
        (at, weekday) = (next, (weekday + 1) % 7);
    }
    assert_eq!(at, date(2400, 1, 1));
    assert_eq!(date(1970, 1, 1).add_days(20_816), date(2026, 12, 29));
    assert_eq!(date(2024, 2, 28).add_days(1), date(2024, 2, 29));
    assert_eq!(date(2026, 1, 31).add_months(1), date(2026, 2, 28));
    assert_eq!(date(2026, 1, 31).add_months(-2), date(2025, 11, 30));
    for (y, m, d) in [
        (2026, 2, 29),
        (1900, 2, 29),
        (2026, 13, 1),
        (2026, 4, 31),
        (2026, 1, 0),
    ] {
        assert_eq!(Date::new(y, m, d), None);
    }
    // the ends hold
    let (first, last) = (date(0, 1, 1), date(9999, 12, 31));
    assert_eq!((first.add_days(-1), last.add_days(i64::MAX)), (first, last));
    assert_eq!(
        (first.add_months(-1), last.add_months(i32::MAX)),
        (first, last)
    );
}

#[test]
fn a_date_picker_picks_with_the_mouse_and_the_keys() {
    use NamedKey::{ArrowDown, ArrowLeft, Enter, PageDown};
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let date = |m, d| Date::new(2026, m, d).unwrap();
    let picked = Rc::new(RefCell::new(Vec::new()));
    let seen = picked.clone();
    let picker = DatePicker::new(200.0)
        .value(date(12, 29))
        .range(date(1, 1), Date::new(2027, 2, 10).unwrap())
        .on_change(move |_, date| seen.borrow_mut().push(date))
        .build(&mut tree.ui());
    let open = |tree: &mut RenderTree| {
        picker.open(&mut tree.ui());
        tree.prepare();
        tree.prepare();
    };
    // the calendar goes under where the button is
    tree.prepare();
    // December 2026 starts on a Tuesday, so the first cell is the last of November
    let cell = |i: usize| {
        let (x, y) = ((i % 7) as f32 * 36.0, (i / 7) as f32 * 32.0);
        Vec2::new(12.0 + x + 5.0, 36.0 + 4.0 + 12.0 + 32.0 + 28.0 + y + 5.0)
    };
    open(&mut tree);
    tree.click(cell(24));
    assert_eq!(
        (picker.value(), picker.is_open()),
        (Some(date(12, 24)), false)
    );
    assert_eq!(tree.nodes.roots.len(), 1, "the calendar is gone");
    open(&mut tree);
    tree.click(cell(0));
    assert_eq!(picker.value(), Some(date(11, 30)));

    open(&mut tree);
    keys(
        &mut tree,
        &[ArrowLeft, ArrowDown, PageDown, PageDown, Enter],
    );
    let february = Date::new(2027, 2, 6).unwrap();
    assert_eq!(picker.value(), Some(february));
    // past the range nothing is picked, and it stays open
    open(&mut tree);
    keys(&mut tree, &[ArrowDown, Enter]);
    assert!(picker.is_open());
    assert_eq!(
        *picked.borrow(),
        [date(12, 24), date(11, 30), february].map(Some)
    );
    // a click outside
    tree.click(Vec2::new(390.0, 590.0));
    assert!(!picker.is_open() && tree.nodes.roots.len() == 1);
    assert_eq!(picker.value(), Some(february));
}

#[test]
fn a_date_picker_takes_dates_as_people_type_them() {
    let mut tree = RenderTree::new();
    let changes = Rc::new(Cell::new(0));
    let mut check = |picker: DatePicker, cases: &[(&str, Option<(i32, u8, u8)>)]| {
        let seen = changes.clone();
        let picker = picker
            .today(Date::new(2026, 12, 9).unwrap())
            .on_change(move |_, _| seen.set(seen.get() + 1))
            .build(&mut tree.ui());
        for &(text, wanted) in cases {
            picker.set_value(&mut tree.ui(), None);
            let _ = picker.focus(&mut tree.ui());
            tree.text(&TextEvent::Commit(text.into()));
            let before = changes.get();
            keys(&mut tree, &[NamedKey::Enter]);
            picker.commit(&mut tree.ui());
            let wanted = wanted.map(|(y, m, d)| Date::new(y, m, d).unwrap());
            assert_eq!(picker.value(), wanted, "{text}");
            assert_eq!(
                changes.get() - before,
                i32::from(wanted.is_some()),
                "{text}"
            );
        }
        picker
    };
    let day = Some((2026, 12, 29));
    check(
        DatePicker::new(200.0),
        &[
            ("2026-12-29", day),
            (" 2026/12/29 ", day),
            ("20261229", day),
            ("29.12.2026", day),
            ("12/29/2026", day),
            ("26-12-29", day),
            ("12-29", day),
            ("29/12", day),
            ("29", day),
            ("29 dec", day),
            ("Dec 29th, 2026", day),
            ("29 December 26", day),
            ("29dec2026", day),
            ("Tuesday, 29 Dec 2026", day),
            ("5.12.2026", Some((2026, 12, 5))),
            ("85-3-1", Some((1985, 3, 1))),
            ("2026-13-01", None),
            ("2026-02-29", None),
            ("29 dex 2026", None),
            ("ju 3", None),
            ("2026", None),
            ("2026 12", None),
            ("1 2 3 4", None),
            ("99999999999999", None),
            ("soon", None),
            ("\u{663}\u{662}", None),
        ],
    );
    let numbers = |date: Date| format!("{}.{}.{:02}", date.day(), date.month(), date.year() % 100);
    let due = check(
        DatePicker::new(200.0).format(numbers),
        &[
            ("5.4.27", Some((2027, 4, 5))),
            ("5 4", Some((2026, 4, 5))),
            ("05042027", Some((2027, 4, 5))),
            ("2027-04-05", Some((2027, 4, 5))),
        ],
    );
    check(
        DatePicker::new(200.0).format(|d| format!("{}/{}/{}", d.month(), d.day(), d.year())),
        &[
            ("4/5/2027", Some((2027, 4, 5))),
            ("4/5", Some((2026, 4, 5))),
        ],
    );

    // what is no date, or not in the range, puts the last one back
    let ui = &mut tree.ui();
    let last = Date::new(2027, 4, 5);
    due.set_range(
        ui,
        Date::new(2027, 1, 1).unwrap(),
        Date::new(2027, 12, 31).unwrap(),
    );
    for text in ["soon", "1.1.2030"] {
        due.input.set_text(ui, text);
        due.commit(ui);
        assert_eq!(due.value(), last);
    }
    due.input.set_text(ui, "");
    due.commit(ui);
    assert_eq!(due.value(), None);
}

#[test]
fn a_calendar_goes_to_months_and_years() {
    use NamedKey::{ArrowDown, ArrowRight, Delete, End, Enter, Home};
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let date = |y, m, d| Date::new(y, m, d);
    let picked = Rc::new(RefCell::new(Vec::new()));
    let seen = picked.clone();
    let picker = DatePicker::new(200.0)
        .value(date(2026, 12, 29).unwrap())
        .today(date(2026, 12, 9).unwrap())
        .range(date(2020, 3, 5).unwrap(), date(2030, 1, 1).unwrap())
        .on_change(move |_, date| seen.borrow_mut().push(date))
        .build(&mut tree.ui());
    tree.prepare();
    let open = |tree: &mut RenderTree| {
        picker.open(&mut tree.ui());
        tree.prepare();
        tree.prepare();
    };
    let click = |tree: &mut RenderTree, x: f32, y: f32| {
        tree.click(Vec2::new(x, y));
        tree.prepare();
    };
    // the grid starts at 80, and its tiles are 84 by 55
    let tile = |i: usize| {
        (
            12.0 + (i % 3) as f32 * 84.0 + 20.0,
            84.0 + (i / 3) as f32 * 55.0 + 20.0,
        )
    };

    // the button in the field, then the title twice: the years from 2016
    click(&mut tree, 184.0, 18.0);
    tree.prepare();
    assert!(picker.is_open());
    click(&mut tree, 138.0, 66.0);
    click(&mut tree, 138.0, 66.0);
    // 2019 is before the range
    let (x, y) = tile(3);
    click(&mut tree, x, y);
    let (x, y) = tile(8);
    click(&mut tree, x, y);
    let (x, y) = tile(1);
    click(&mut tree, x, y);
    // the 29th of February 2024
    keys(&mut tree, &[Enter]);
    assert_eq!(picker.value(), date(2024, 2, 29));

    // three turns of the wheel, the last in two halves
    open(&mut tree);
    for dy in [40.0, 40.0, 20.0, 20.0] {
        tree.scroll(Vec2::new(100.0, 200.0), Vec2::new(0.0, dy));
    }
    keys(&mut tree, &[Home, End, ArrowRight, Enter]);
    assert_eq!(picker.value(), date(2024, 6, 3));

    // the buttons at the bottom
    let bottom = 40.0 + 12.0 + 32.0 + 28.0 + 192.0 + 20.0;
    open(&mut tree);
    click(&mut tree, 50.0, bottom);
    assert_eq!(
        (picker.value(), picker.is_open()),
        (date(2026, 12, 9), false)
    );
    open(&mut tree);
    click(&mut tree, 230.0, bottom);
    assert_eq!((picker.value(), picker.is_open()), (None, false));

    // down opens it from the field
    let _ = picker.focus(&mut tree.ui());
    keys(&mut tree, &[ArrowDown]);
    assert!(picker.is_open());
    keys(&mut tree, &[ArrowDown, Enter]);
    assert_eq!(picker.value(), date(2026, 12, 16));
    open(&mut tree);
    keys(&mut tree, &[Delete]);
    assert_eq!(
        *picked.borrow(),
        [
            date(2024, 2, 29),
            date(2024, 6, 3),
            date(2026, 12, 9),
            None,
            date(2026, 12, 16),
            None
        ]
    );
}

#[test]
fn a_style_can_change_after_building() {
    let Some(mut tree) = tree_with_gpu(700, 600) else {
        return;
    };
    let settle = |tree: &mut RenderTree| {
        for _ in 0..6 {
            tree.run_updates();
            tree.prepare();
        }
        assert!(!tree.nodes.is_dirty(), "it never settles");
    };
    let (ink, paper, blue) = (
        Color::hex(0x202020),
        Color::hex(0xF0F0F0),
        Color::hex(0x3060C0),
    );
    let light = DropdownStyle {
        background: paper,
        text: ink,
        selected: blue,
        height: 50.0,
        ..DropdownStyle::default()
    };
    let field = TextInputStyle::from(light);
    assert_eq!((field.caret, field.focus), (ink, blue));
    assert_eq!(field.selection, Color::rgba(0x30, 0x60, 0xC0, 90));

    let ui = &mut tree.ui();
    let number = NumberInput::new(100.0).build(ui);
    let combo = ComboBox::new(["a", "b", "c", "d"], 100.0)
        .at((150.0, 0.0))
        .build(ui);
    let picker = DatePicker::new(100.0).at((300.0, 0.0)).build(ui);
    let table = Table::new(Size::Px(200.0), Size::Px(200.0))
        .at((450.0, 0.0))
        .column("a", 100.0)
        .count(1_000)
        .build(ui);
    settle(&mut tree);

    let ui = &mut tree.ui();
    number.set_style(
        ui,
        NumberInputStyle {
            button_width: 40.0,
            ..field.into()
        },
    );
    number.set_width(ui, 140.0);
    combo.set_style(
        ui,
        ComboBoxStyle {
            visible_rows: 2,
            row_height: 20.0,
            ..light.into()
        },
    );
    combo.set_width(ui, 140.0);
    let cell = Vec2::new(20.0, 20.0);
    picker.set_style(
        ui,
        DatePickerStyle {
            cell,
            padding: 5.0,
            ..light.into()
        },
    );
    picker.set_width(ui, 140.0);
    table.set_style(
        ui,
        TableStyle {
            background: paper,
            header_height: 50.0,
            row_height: 50.0,
            ..TableStyle::default()
        },
    );
    settle(&mut tree);
    for id in [number.root, combo.root, picker.root] {
        assert_eq!(tree.ui().area(id).unwrap().size, Vec2::new(140.0, 50.0));
        assert_eq!(frame(&tree, id.id).style.color, paper);
    }
    assert_eq!(frame(&tree, table.root.id).style.color, paper);
    // 150 px for the rows, and 160 more are built
    let rows = [0, 1, 0]
        .iter()
        .fold(table.root.id, |id, &at| tree.ui().children(id)[at]);
    assert!((6..=8).contains(&tree.ui().children(rows).len()));

    // the buttons are where the new widths have them
    tree.click(Vec2::new(100.0, 15.0));
    assert_eq!(number.value(), 1.0);
    number.set_style(
        &mut tree.ui(),
        NumberInputStyle {
            button_width: 0.0,
            ..field.into()
        },
    );
    settle(&mut tree);
    tree.click(Vec2::new(120.0, 15.0));
    assert_eq!(number.value(), 1.0);

    combo.focused(&mut tree.ui(), true);
    settle(&mut tree);
    let list = tree.nodes.roots[tree.nodes.roots.len() - 1];
    assert_eq!(tree.ui().area(list).unwrap().size, Vec2::new(140.0, 40.0));
    // a new style closes the list
    combo.set_style(&mut tree.ui(), light);
    assert!(!combo.is_open());

    tree.click(Vec2::new(425.0, 25.0));
    settle(&mut tree);
    assert!(picker.is_open());
    // 20 for each of the header, six weeks and the buttons, 18 for the weekdays, and 18 around
    let calendar = picker.calendar().unwrap();
    assert_eq!(
        tree.ui().area(calendar).unwrap().size,
        Vec2::new(150.0, 196.0)
    );
    picker.set_style(&mut tree.ui(), DatePickerStyle::default());
    assert!(!picker.is_open());
}

/// Draws until nothing is left to do.
fn settle(tree: &mut RenderTree) {
    for _ in 0..4 {
        tree.prepare();
    }
    assert!(!tree.nodes.is_dirty(), "it never settles");
}

#[test]
fn a_removed_color_picker_is_freed() {
    let alive = Rc::new(());
    let mut tree = RenderTree::new();
    let held = alive.clone();
    let root = ColorPicker::new(200.0)
        .on_change(move |_, _| drop(held.clone()))
        .build(&mut tree.ui())
        .root;
    assert_eq!(Rc::strong_count(&alive), 2);
    let _ = tree.ui().remove_element(root);
    assert_eq!(Rc::strong_count(&alive), 1);
}

#[test]
fn a_toggle_changed_while_it_slides_ends_as_it_was_set() {
    let mut tree = RenderTree::new();
    let toggle = Toggle::new()
        .animated(Duration::from_secs(1))
        .build(&mut tree.ui());
    toggle.set_on(&mut tree.ui(), true);
    toggle.set_animated(None);
    toggle.set_on(&mut tree.ui(), false);
    let color = frame(&tree, toggle.root.id).style.color;
    let start = Instant::now();
    tree.run_animations(start);
    tree.run_animations(start + Duration::from_secs(2));
    assert_eq!(frame(&tree, toggle.root.id).style.color, color);
}

#[test]
fn a_combo_box_list_follows_its_field() {
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let combo = ComboBox::new(["a", "b"], 100.0).build(&mut tree.ui());
    tree.prepare();
    let _ = combo.focus(&mut tree.ui());
    combo.focused(&mut tree.ui(), true);
    settle(&mut tree);
    let list = *tree.nodes.roots.last().unwrap();
    let before = tree.ui().position_of(list).unwrap();
    combo.set_at(&mut tree.ui(), (30.0, 50.0));
    settle(&mut tree);
    assert!(combo.is_open());
    assert_eq!(
        tree.ui().position_of(list).unwrap(),
        before + Vec2::new(30.0, 50.0)
    );
}

#[test]
fn a_splitter_keeps_the_least_room_when_it_shrinks() {
    let Some(mut tree) = tree_with_gpu(800, 200) else {
        return;
    };
    let around = Frame::new(Size::Px(500.0), Size::Px(100.0), BLACK);
    let around = tree.ui().frame(around);
    let mut split = None;
    tree.ui().child_of(around, |ui| {
        let it = Splitter::horizontal(Size::Fill, Size::Fill).first_size(300.0);
        split = Some(it.build(ui, |_| {}, |_| {}));
    });
    let split = split.unwrap();
    settle(&mut tree);
    assert_eq!(split.size(), 300.0);

    let resize = |tree: &mut RenderTree, width: f32| {
        tree.ui().frame_mut(around).unwrap().geometry.width = Size::Px(width);
        settle(tree);
    };
    resize(&mut tree, 250.0);
    assert_eq!(tree.ui().area(split.second).unwrap().size.x(), 80.0);
    // and it has its size again with the room for it
    resize(&mut tree, 500.0);
    assert_eq!(split.size(), 300.0);
}

#[test]
fn default_styles_follow_the_accent_of_the_window() {
    use crate::widgets::{DropdownStyle, Toggle, Widget, WidgetColor};

    let accent = Widget::Toggle.accent();
    let mut tree = RenderTree::new();
    let toggle = Toggle::new().build(&mut tree.ui());
    let blue = Color::rgb(0, 0, 255);
    let _ = tree.ui().set_color(WidgetColor::Accent, blue);

    // halfway it is between what is drawn, and at the end it is the variable again
    let off = tree.ui().frame_mut(toggle.root).unwrap().style.color;
    toggle.set_on(&mut tree.ui(), true);
    let color = |tree: &mut RenderTree| tree.ui().frame_mut(toggle.root).unwrap().style.color;
    assert_eq!(color(&mut tree), accent);
    let half = tree.ui().mix(off, accent, 0.5);
    assert_eq!(half, off.lerp(blue, 0.5));
    assert_eq!(tree.ui().mix(off, accent, 1.0), accent);
    assert_eq!(tree.ui().color(accent), blue);

    // a color made from it keeps following
    let field: crate::widgets::TextInputStyle = DropdownStyle::default().into();
    assert_eq!(tree.ui().color(field.selection), blue.alpha(90));
}

#[test]
fn a_color_of_one_kind_of_widget_goes_over_the_one_of_all() {
    use crate::widgets::{
        ButtonStyle, ComboBoxStyle, DropdownStyle, NumberInputStyle, SliderStyle, TextInputStyle,
        Widget, WidgetColor,
    };

    let mut tree = RenderTree::new();
    let [blue, green, gray] = [0x4C8DFF, 0x40C878, 0xEEEEF2].map(Color::hex);
    let mut ui = tree.ui();
    let (button, slider) = (ButtonStyle::default(), SliderStyle::default());
    assert_eq!(ui.color(button.background), Color::hex(0xFFB454));

    let _ = ui.set_color(WidgetColor::Accent, blue);
    let _ = ui.set_color(WidgetColor::Accent.on(Widget::Slider), green);
    assert_eq!(
        [ui.color(button.background), ui.color(slider.fill)],
        [blue, green]
    );
    let _ = ui.set_color(WidgetColor::Accent.on(Widget::Slider), None);
    assert_eq!(ui.color(slider.fill), blue);

    // one that looks like another widget still has its own, its field included
    let _ = ui.set_color(WidgetColor::Surface.on(Widget::ComboBox), gray);
    let combo = ComboBoxStyle::default();
    assert_eq!(ui.color(combo.field.background), gray);
    for other in [
        DropdownStyle::default().background,
        TextInputStyle::default().background,
    ] {
        assert_eq!(ui.color(other), Color::hex(0x22242C));
    }
    // a color made of others does not stay behind
    let _ = ui.set_color(WidgetColor::SurfaceHover, gray);
    assert_eq!(ui.color(NumberInputStyle::default().button_hover), gray);
    // and a style of your own is left as it is
    let own = TextInputStyle {
        background: Color::BLACK,
        text: Color::WHITE,
        ..TextInputStyle::default()
    };
    let hover = NumberInputStyle::from(own).button_hover;
    assert_eq!(hover, Color::BLACK.lerp(Color::WHITE, 0.11));
}

#[test]
fn every_color_of_every_widget_has_an_id_of_its_own() {
    use crate::widgets::{Widget, WidgetColor};
    use std::collections::HashSet;

    let number = |id: crate::utils::ColorId| color_number(id.color()).unwrap();
    let mut ids = HashSet::new();
    for color in [WidgetColor::Accent, WidgetColor::Highlight] {
        assert!(ids.insert(number(color.into())));
        for widget in [Widget::Button, Widget::Checkbox, Widget::Tooltip] {
            assert!(ids.insert(number(color.on(widget))));
        }
    }
}

#[test]
fn the_light_theme_has_every_color_but_the_accent() {
    use crate::utils::{ColorId, WindowColor};
    use crate::widgets::{WidgetColor::*, WidgetTheme};

    let theme = WidgetTheme::light();
    let has = |id: ColorId| theme.colors.iter().any(|&(has, _)| has == id);
    let all = [
        Text,
        Faint,
        Disabled,
        Link,
        Surface,
        SurfaceHover,
        Card,
        Stripe,
        Selected,
        Border,
        Track,
        Knob,
        Highlight,
    ];
    assert!(all.into_iter().all(|color| has(color.into())));
    // glass is blue and yoru is amber, which one theme color would make the same
    assert!(
        ![Accent, AccentHover, OnAccent]
            .into_iter()
            .any(|color| has(color.into()))
    );
    assert!(has(WindowColor::Background.into()) && has(WindowColor::ScrollBar.into()));
}

#[test]
fn tab_presses_buttons_and_can_be_turned_off() {
    let mut tree = RenderTree::new();
    let clicks = Rc::new(Cell::new(0));
    let count = clicks.clone();
    let button = Button::new("Go", 100.0, 40.0)
        .on_click(move |_| count.set(count.get() + 1))
        .build(&mut tree.ui());
    let dropdown = Dropdown::new(["a"], 100.0).build(&mut tree.ui());
    keys(&mut tree, &[NamedKey::Tab]);
    let first = tree.ui().focused();
    keys(&mut tree, &[NamedKey::Enter]);
    assert_eq!((first, clicks.get()), (Some(button.root.id), 1));
    keys(&mut tree, &[NamedKey::Tab]);
    assert_eq!(tree.ui().focused(), Some(dropdown.root.id));

    tree.ui().set_tab_focus(false);
    keys(&mut tree, &[NamedKey::Tab]);
    assert_eq!(tree.ui().focused(), Some(dropdown.root.id));
}

/// Escape as the window sends it, to the window's handlers.
fn escape(tree: &mut RenderTree) {
    let key = Key::Named(NamedKey::Escape);
    tree.global_key(&KeyEvent {
        physical_key: PhysicalKey::Code(KeyCode::Escape),
        logical_key: key.clone(),
        text: None,
        location: crate::winit::keyboard::KeyLocation::Standard,
        state: ElementState::Pressed,
        repeat: false,
        text_with_all_modifiers: None,
        key_without_modifiers: key,
    });
}

#[test]
fn escape_closes_only_what_was_opened_last() {
    let mut tree = RenderTree::new();
    let below = Modal::new(Size::Px(30.0), Size::Px(30.0)).build(&mut tree.ui(), |_| {});
    let above = Modal::new(Size::Px(20.0), Size::Px(20.0)).build(&mut tree.ui(), |_| {});
    below.open(&mut tree.ui());
    above.open(&mut tree.ui());

    escape(&mut tree);
    assert!(below.is_open() && !above.is_open());
    escape(&mut tree);
    assert!(!below.is_open());
}

#[test]
fn tab_passes_the_rows_of_a_table() {
    let mut tree = RenderTree::new();
    let table = Table::new(Size::Px(100.0), Size::Px(100.0))
        .column("a", 100.0)
        .count(3)
        .on_select(|_, _| {})
        .build(&mut tree.ui());
    keys(&mut tree, &[NamedKey::Tab]);
    let list = tree.ui().focused();
    assert!(list.is_some() && list != Some(table.root.id));
    // there is nothing else for Tab to go to
    keys(&mut tree, &[NamedKey::Tab]);
    assert_eq!(tree.ui().focused(), list);
}

#[test]
fn change_all_goes_over_the_colors_of_single_widgets() {
    let green = Color::rgb(0, 255, 0);
    let theme = WidgetTheme::light().change_all(WidgetColor::Accent, green);
    let markdown = WidgetColor::Accent.on(Widget::Markdown);
    let last = theme.colors.iter().rev().find(|(id, _)| *id == markdown);
    assert!(last.is_some_and(|&(_, color)| color == green));
}

#[test]
fn tabs_without_a_tab_can_be_restyled() {
    let mut tree = RenderTree::new();
    let tabs = Tabs::new(100.0, 100.0).build(&mut tree.ui());
    tabs.set_style(&mut tree.ui(), Default::default());
}

#[test]
fn a_title_bar_has_the_buttons_asked_for() {
    let mut tree = crate::testing::RenderTree::new();
    let mut ui = tree.ui();
    let all = crate::widgets::TitleBar::new("a").build(&mut ui);
    assert_eq!(all.buttons().count(), 3);
    let close = crate::widgets::TitleBar::new("b")
        .minimize(false)
        .maximize(false)
        .build(&mut ui);
    assert_eq!(close.buttons().count(), 1);
}

#[test]
fn a_progress_bar_is_set_at_once_and_eases_up_to_it() {
    let mut tree = RenderTree::new();
    let bar = ProgressBar::new(200.0).build(&mut tree.ui());
    let fill = children(&tree, bar.bar.id)[0];
    let width = |tree: &RenderTree| frame(tree, fill).geometry.width;

    bar.set(&mut tree.ui(), 0.5);
    assert!(matches!(width(&tree), Size::Px(w) if w == 100.0));

    let start = Instant::now();
    tree.run_animations(start);
    assert!(matches!(width(&tree), Size::Px(w) if w == 0.0));
    tree.run_animations(start + Duration::from_secs(1));
    assert!(matches!(width(&tree), Size::Px(w) if w == 100.0));
}

#[test]
fn of_two_fades_on_a_toggle_the_later_one_wins() {
    let mut tree = RenderTree::new();
    let toggle = Toggle::new().build(&mut tree.ui());
    let off = frame(&tree, toggle.root.id).style.color;

    toggle.set_on(&mut tree.ui(), true);
    toggle.set_on(&mut tree.ui(), false);
    let start = Instant::now();
    tree.run_animations(start);
    tree.run_animations(start + Duration::from_secs(1));
    assert_eq!(frame(&tree, toggle.root.id).style.color, off);
}

#[test]
fn a_widget_told_not_to_animate_does_not() {
    let mut tree = RenderTree::new();
    let bar = ProgressBar::new(200.0).animated(None).build(&mut tree.ui());
    let fill = children(&tree, bar.bar.id)[0];

    bar.set(&mut tree.ui(), 0.5);
    tree.run_animations(Instant::now());
    assert!(matches!(frame(&tree, fill).geometry.width, Size::Px(w) if w == 100.0));
}

#[test]
fn a_menu_bar_runs_shortcuts_until_it_is_removed() {
    use crate::{input::Shortcut, widgets::MenuBar};

    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let picked = Rc::new(Cell::new(None));
    let own = picked.clone();
    let file = Menu::new(160.0)
        .item("New")
        .separator()
        .item("Save")
        .shortcut(Shortcut::cmd('s'))
        .on_select(move |_, index| own.set(Some(index)));
    let bar = MenuBar::new().menu("File", file).build(&mut ui);

    let control = match cfg!(target_os = "macos") {
        true => crate::input::ModifiersState::META,
        false => crate::input::ModifiersState::CONTROL,
    };
    tree.input.modifiers = control;
    let save = Key::Character("s".into());
    let event = KeyEvent {
        physical_key: PhysicalKey::Code(KeyCode::KeyS),
        logical_key: save.clone(),
        text: None,
        location: crate::winit::keyboard::KeyLocation::Standard,
        state: ElementState::Pressed,
        repeat: false,
        text_with_all_modifiers: None,
        key_without_modifiers: save,
    };
    tree.keyboard(&event);
    // separators are not counted
    assert_eq!(picked.take(), Some(1));

    let mut ui = tree.ui();
    bar.open(&mut ui, 0);
    assert!(bar.menu(0).unwrap().is_open());
    bar.close(&mut ui);
    assert!(!bar.menu(0).unwrap().is_open());

    let _ = bar.root.remove(&mut ui);
    tree.run_hooks(|hooks| &hooks.layout);
    tree.keyboard(&event);
    assert_eq!(picked.take(), None);

    // and its menus are freed, with what their handlers hold
    drop(bar);
    assert_eq!(Rc::strong_count(&picked), 1);
}

#[test]
fn a_tree_view_keeps_what_was_open_inside_a_closed_node() {
    use crate::widgets::TreeView;

    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let built = Rc::new(RefCell::new(Vec::new()));
    let own = built.clone();
    let view = TreeView::new(200.0, 400.0)
        .roots([1, 2])
        .children(|node| match node {
            1 => vec![10, 11],
            10 => vec![100],
            _ => Vec::new(),
        })
        .row(move |_, node| own.borrow_mut().push(node))
        .build(&mut ui);
    let shown = |ui: &mut crate::Ui| {
        built.borrow_mut().clear();
        view.refresh(ui);
        let mut nodes = built.borrow().clone();
        nodes.sort_unstable();
        nodes
    };
    assert_eq!(shown(&mut ui), [1, 2]);
    view.set_open(&mut ui, 10, true);
    view.set_open(&mut ui, 1, true);
    assert_eq!(shown(&mut ui), [1, 2, 10, 11, 100]);
    view.set_open(&mut ui, 1, false);
    assert_eq!(shown(&mut ui), [1, 2]);
    view.set_open(&mut ui, 1, true);
    assert_eq!(shown(&mut ui), [1, 2, 10, 11, 100]);
}

#[cfg(feature = "headless")]
#[test]
fn a_tree_view_selects_and_opens_without_building_rows_for_a_selection() {
    use crate::widgets::TreeView;

    let mut headless = crate::Headless::new(300.0, 300.0, 1.0).unwrap();
    let built = Rc::new(RefCell::new(0));
    let (own, view) = (built.clone(), Rc::new(RefCell::new(None)));
    let out = view.clone();
    headless.setup(move |ui| {
        let tree = TreeView::new(200.0, 300.0)
            .roots([1, 2])
            .children(|node| if node == 1 { vec![10, 11] } else { Vec::new() })
            .row(move |ui, node| {
                *own.borrow_mut() += 1;
                crate::widgets::Text::new(&format!("node {node}")).build(ui);
            })
            .build(ui);
        *out.borrow_mut() = Some(tree);
    });
    let view = view.borrow().clone().unwrap();

    // on the text of the second row, which is the row's click too
    headless.click(40.0, 42.0);
    assert_eq!(view.selected(), Some(2));
    assert_eq!(*built.borrow(), 2);

    // the arrow of the first row opens it and selects nothing
    headless.click(10.0, 14.0);
    assert!(view.is_open(1));
    assert_eq!(view.selected(), Some(2));

    headless.click(60.0, 42.0);
    assert_eq!(view.selected(), Some(10));
    headless.click(10.0, 14.0);
    assert_eq!(view.selected(), Some(1));

    // a double click on a row opens it, and the next one closes it
    for open in [true, false] {
        headless.advance(Duration::from_secs(1));
        headless.click(60.0, 14.0);
        headless.click(60.0, 14.0);
        assert_eq!(view.is_open(1), open);
    }
}

#[cfg(feature = "svg")]
#[test]
fn an_svg_is_drawn_at_the_scale_and_tinted() {
    let data = br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"/></svg>"#;
    let (pixels, size, _) =
        crate::widgets::svg::render(data, None, 2.0, Some(Color::rgb(255, 0, 0))).unwrap();
    assert_eq!(size, (8, 8));
    assert_eq!(&pixels[..4], [255, 0, 0, 255]);
}

#[cfg(feature = "svg")]
#[test]
fn an_svg_is_drawn_again_when_the_scale_changes() {
    let Some(mut tree) = tree_with_gpu(100, 100) else {
        return;
    };
    let data = br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"/></svg>"#;
    let icon = crate::widgets::Svg::new(data).build(&mut tree.ui());
    tree.prepare();
    tree.rescale(2.0);
    tree.prepare();
    let texture = frame(&tree, icon.id).texture.as_ref().unwrap();
    assert_eq!(texture.size, Vec2::new(8.0, 8.0));
}

#[test]
fn widgets_attached_to_a_shared_look_are_restyled() {
    use crate::widgets::{Button, ButtonStyle};

    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let button = Button::new("a", 80.0, 30.0).build(&mut ui);
    let shared = ui.create_shared();
    shared.attach_widget(&mut ui, &button).unwrap();

    let color = Color::hex(0x123456);
    let style = ButtonStyle {
        background: color,
        ..ButtonStyle::default()
    };
    shared.set_value(&mut ui, style).unwrap();
    assert_eq!(ui.frame_mut(button.root).unwrap().style.color, color);
}

#[test]
fn a_removed_widget_frees_what_its_handlers_hold() {
    use crate::widgets::{
        Checkbox, Collapsible, ColorPicker, ComboBox, DatePicker, Dropdown, Modal, NumberInput,
        PasswordInput, Popover, RadioGroup, Slider, Splitter, Table, Tabs, TextInput, Toggle,
        TreeView,
    };

    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let mut leaked = Vec::new();
    // what a handler holds, and the count of those that hold it
    macro_rules! check {
        ($name:literal, |$ui:ident, $held:ident| $build:expr) => {{
            let marker = Rc::new(());
            {
                let $held = marker.clone();
                let mut ui = tree.ui();
                let $ui = &mut ui;
                let root = $build;
                let _ = root.remove($ui);
            }
            tree.prepare();
            if Rc::strong_count(&marker) != 1 {
                leaked.push($name);
            }
        }};
    }
    macro_rules! hold {
        ($held:ident, $($arg:tt),*) => {
            move |_, $($arg),*| {
                let _ = &$held;
            }
        };
    }

    check!("Checkbox", |ui, held| Checkbox::new("a", 100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("Toggle", |ui, held| Toggle::new()
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("RadioGroup", |ui, held| RadioGroup::new(["a"], 100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("Slider", |ui, held| Slider::new(100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("TextInput", |ui, held| TextInput::new(100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("PasswordInput", |ui, held| PasswordInput::new(100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("NumberInput", |ui, held| NumberInput::new(100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("Dropdown", |ui, held| Dropdown::new(["a"], 100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("ComboBox", |ui, held| ComboBox::new(["a"], 100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("DatePicker", |ui, held| DatePicker::new(100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("ColorPicker", |ui, held| ColorPicker::new(100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("Tabs", |ui, held| Tabs::new(100.0, 100.0)
        .tab("a", |_| {})
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("Collapsible", |ui, held| Collapsible::new(
        "a",
        Size::Px(100.0)
    )
    .on_change(hold!(held, _))
    .build(ui, |_| {})
    .root);
    check!("Splitter", |ui, held| Splitter::horizontal(
        Size::Px(100.0),
        Size::Px(100.0)
    )
    .on_resize(hold!(held, _))
    .build(ui, |_| {}, |_| {})
    .root);
    check!("Table", |ui, held| Table::new(
        Size::Px(100.0),
        Size::Px(100.0)
    )
    .column("a", 50.0)
    .count(1)
    .on_select(hold!(held, _))
    .build(ui)
    .root);
    check!("TreeView", |ui, held| TreeView::new(100.0, 100.0)
        .roots([1])
        .on_select(hold!(held, _))
        .build(ui)
        .root);
    check!("Modal", |ui, held| Modal::new(
        Size::Px(100.0),
        Size::Px(100.0)
    )
    .on_close(hold!(held,))
    .build(ui, |_| {})
    .root);
    check!("Popover", |ui, held| {
        let popover = Popover::new(Size::Px(100.0), Size::Px(100.0))
            .on_close(hold!(held,))
            .build(ui, |_| {});
        // the card is not all of it
        popover.remove(ui);
        popover.card
    });

    assert_eq!(leaked, Vec::<&str>::new());
}

#[test]
fn an_indeterminate_bar_runs_until_it_is_set() {
    use crate::widgets::ProgressBar;
    let Ok(mut app) = crate::Headless::new(300.0, 100.0, 1.0) else {
        return;
    };
    let mut bar = None;
    app.setup(|ui| bar = Some(ProgressBar::new(200.0).indeterminate(true).build(ui)));
    let bar = bar.unwrap();
    // where the fill is, from its left to its right end
    let fill = |app: &mut crate::Headless| {
        let mut at = [0.0; 2];
        app.setup(|ui| {
            let fill = ui.children(bar.bar)[0];
            let geometry = ui.frame_mut(fill).unwrap().geometry;
            let Size::Px(width) = geometry.width else {
                panic!("it has a fixed width");
            };
            at = [geometry.offset.x(), geometry.offset.x() + width];
        });
        at
    };
    let mut seen = Vec::new();
    for _ in 0..40 {
        app.advance(Duration::from_millis(100));
        seen.push(fill(&mut app));
    }
    assert!(
        seen.iter()
            .all(|at| at[1] <= 200.0 && at[1] - at[0] <= 70.01),
        "{seen:?}"
    );
    // three times across in four seconds
    let back = seen.windows(2).filter(|at| at[1][0] < at[0][0]).count();
    assert!((2..=4).contains(&back), "{seen:?}");

    app.setup(|ui| bar.set(ui, 0.5));
    app.advance(Duration::from_millis(3000));
    assert_eq!(fill(&mut app), [0.0, 100.0]);
    app.setup(|ui| bar.set_indeterminate(ui));
    app.advance(Duration::from_millis(500));
    assert_ne!(fill(&mut app), [0.0, 100.0]);
}

#[test]
fn a_button_has_another_border_under_the_mouse() {
    use crate::widgets::ButtonStyle;
    let Ok(mut app) = crate::Headless::new(200.0, 100.0, 1.0) else {
        return;
    };
    let style = ButtonStyle {
        border_width: 1.0,
        border_color: Color::BLACK,
        ..ButtonStyle::default()
    };
    let mut button = None;
    app.setup(|ui| {
        let new = Button::new("", 100.0, 40.0).style(style);
        button = Some(new.hover_border(Color::WHITE).build(ui));
    });
    let button = button.unwrap();
    let border = |app: &mut crate::Headless| {
        app.advance(Duration::from_millis(300));
        let mut color = Color::TRANSPARENT;
        app.setup(|ui| color = button.root.get_mut(ui).unwrap().style.border_color);
        color
    };
    for _ in 0..2 {
        app.move_to(50.0, 20.0);
        assert_eq!(border(&mut app), Color::WHITE);
        app.move_to(150.0, 80.0);
        assert_eq!(border(&mut app), Color::BLACK);
        // it outlasts a new style
        app.setup(|ui| button.set_style(ui, style));
    }
}

#[test]
fn a_headless_waker_wakes_a_task() {
    let Ok(mut app) = crate::Headless::new(50.0, 50.0, 1.0) else {
        return;
    };
    let got = Rc::new(Cell::new(0));
    let (seen, mut task) = (got.clone(), None);
    app.setup(|ui| {
        let mail = ui.on_message(move |_, n: i32| seen.set(seen.get() + n));
        task = Some(mail);
    });
    let (waker, mail) = (app.waker(), task.unwrap());
    std::thread::spawn(move || {
        mail.send(3).unwrap();
        waker.wake_task(mail.task());
        waker.request_redraw();
    })
    .join()
    .unwrap();
    app.advance(Duration::from_millis(16));
    assert_eq!(got.get(), 3);
}
