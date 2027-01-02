//! Tests of how the widgets sit in the tree, which need the core's internals (feature `testing`).
#![allow(unused_imports)]
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};
use yoru_core::raw_elements::ElementKind;

use crate::widgets::{
    Button, Checkbox, Dropdown, DropdownStyle, Menu, Panel, PasswordInput, RadioGroup, ScrollArea,
    Tabs, Text, TextInput, Tooltip, VirtualList, tooltip::place,
};
use crate::{
    NodeId, Ui, WindowOptions,
    input::{MouseButton, MouseKind},
    layout::{Axis, StackLayout},
    mutable::{GeometryMut, StyleMut},
    raw_elements::{frame::Frame, text::RawText},
    utils::{Area, Bounds, Color, Direction, Size, Vec2},
};
use yoru_core::testing::{Element, Gpu, Interest, RenderTree, Target, Transform, tree_with_gpu};

const BLACK: Color = Color::rgb(0, 0, 0);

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
fn the_list_is_as_wide_as_the_button_a_layout_made() {
    let mut tree = RenderTree::new();
    let dropdown = Dropdown::new(["a", "b"], 100.0).build(&mut tree.ui());
    // a layout stretched it past the width it was made with
    tree.nodes
        .node_mut(dropdown.root.id)
        .element
        .geometry_mut()
        .size = Vec2::new(240.0, 32.0);
    dropdown.open(&mut tree.ui());

    let backdrop = *tree.nodes.roots.last().unwrap();
    let list = tree.nodes.node(backdrop).children[0];
    assert_eq!(
        tree.nodes.node(list).element.geometry().width,
        Size::Px(240.0)
    );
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
    tree.nodes
        .node_mut(button.root.id)
        .element
        .geometry_mut()
        .size = Vec2::splat(10.0);
    tree.scene.add_target(Target {
        id: button.root.id,
        layer: 0,
        clip: Bounds::EVERYTHING,
        transform: 0,
        area: tree
            .nodes
            .node(button.root.id)
            .element
            .geometry()
            .area()
            .bounds(),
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
    let _ = tree.ui().remove_element(target);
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
    let element = &tree.nodes.node(text.into()).element;
    assert!(element.focus_on_click() && element.listens(Interest::Focus));
    assert_eq!(element.escape(), Some(false));
    let plain = Button::new("p", 10.0, 10.0).build(&mut tree.ui()).root;

    for id in [panel, button] {
        let element = &tree.nodes.node(id.id).element;
        assert!(element.focus_on_click() && element.listens(Interest::Focus));
        assert_eq!(element.escape(), Some(false));
    }
    assert!(!tree.nodes.node(plain.id).element.focus_on_click());
}

#[test]
fn scroll_area_holds_its_children_in_a_scrolling_stack() {
    let mut tree = RenderTree::new();
    let child = || Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK);
    let size = Size::Px(100.0);
    let area = ScrollArea::new(size, size).build(&mut tree.ui(), |ui| {
        ui.frame(child());
    });
    area.add(&mut tree.ui(), |ui| {
        ui.frame(child());
    });
    assert_eq!(tree.nodes.node(area.root.id).children, [area.content]);
    assert_eq!(tree.nodes.node(area.content.id).children.len(), 2);

    let geometry = tree.nodes.node(area.root.id).element.geometry();
    assert!(geometry.scrollable && !geometry.scrollable_x);
    area.scroll_to(&mut tree.ui(), Vec2::new(0.0, 5.0));
    assert_eq!(area.scroll(&tree.ui()), Vec2::new(0.0, 5.0));
    area.clear(&mut tree.ui());
    assert!(tree.nodes.node(area.content.id).children.is_empty());

    let row = ScrollArea::new(size, size)
        .horizontal(true)
        .build(&mut tree.ui(), |_| {});
    let geometry = tree.nodes.node(row.root.id).element.geometry();
    assert!(geometry.scrollable_x && !geometry.scrollable);
}

#[test]
fn password_input_is_secret_and_keeps_its_placement() {
    let mut tree = RenderTree::new();
    let input = PasswordInput::new(200.0)
        .at(Vec2::new(3.0, 4.0))
        .build(&mut tree.ui());
    assert!(input.is_secret());
    let geometry = tree.nodes.node(input.root.id).element.geometry();
    assert_eq!(geometry.offset, Vec2::new(3.0, 4.0));
}

#[test]
fn adding_under_a_removed_node_does_nothing() {
    let mut tree = RenderTree::new();
    let parent = tree
        .ui()
        .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK));
    tree.remove_element(parent.into());
    let roots = tree.nodes.roots.len();

    let mut ui = tree.ui();
    let mut added = Vec::new();
    ui.child_of(parent, |ui| {
        added.push(
            ui.frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK))
                .id,
        );
        added.push(Text::new("lost").build(ui).id);
        // a widget builds many nodes under each other, and its handle goes on working
        let button = Button::new("lost", 80.0, 30.0).build(ui);
        button.set_text(ui, "still lost");
        assert!(ui.parent_area().is_none());
    });
    assert!(added.iter().all(|&id| ui.frame_mut(id).is_none()));
    assert!(added.iter().all(|&id| ui.text_mut(id).is_none()));
    assert_eq!(tree.nodes.roots.len(), roots);
}

#[test]
fn the_debug_reports_name_the_nodes_and_the_winner() {
    let Some(mut tree) = tree_with_gpu(120, 80) else {
        return;
    };
    let button = Button::new("Go", 60.0, 30.0)
        .at(Vec2::new(10.0, 10.0))
        .on_click(|_| {})
        .build(&mut tree.ui());
    tree.ui()
        .frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK).visible(false));
    tree.prepare();

    let report = tree.debug_tree();
    let root = format!("#{} Frame at (10, 10) size 60x30", button.root.id.index);
    assert!(report.contains(&root), "{report}");
    assert!(report.contains("HIDDEN"), "{report}");
    // children are indented under their parent
    assert!(
        report.lines().any(|line| line.starts_with("  #")),
        "{report}"
    );

    let report = tree.debug_at(Vec2::new(30.0, 20.0));
    let winner = format!("click -> #{} Frame", button.root.id.index);
    assert!(report.contains(&winner), "{report}");
    assert!(report.contains("cursor -> Click"), "{report}");
    let empty = tree.debug_at(Vec2::new(100.0, 70.0));
    assert!(empty.contains("click -> nothing"), "{empty}");
}

#[test]
fn text_measures_itself() {
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    let mut ui = tree.ui();
    let short = Text::new("Hi").width(Size::Auto).build(&mut ui);
    let long = Text::new("Hi there, longer")
        .width(Size::Auto)
        .build(&mut ui);
    let words = "a few words that wrap over several lines ".repeat(3);
    let wrapped = Text::new(&words)
        .width(Size::Px(120.0))
        .height(Size::Auto)
        .build(&mut ui);
    let short = ui.wanted_size(short).unwrap();
    let long = ui.wanted_size(long).unwrap();
    assert!(
        short.x() > 0.0 && long.x() > short.x(),
        "{short:?} {long:?}"
    );
    let wrapped = ui.wanted_size(wrapped).unwrap();
    assert_eq!(wrapped.x(), 120.0);
    assert!(wrapped.y() > 60.0, "{wrapped:?}");
}

#[test]
fn filling_text_wraps_to_the_width_it_is_given() {
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    let words = "a few words that wrap over several lines ".repeat(4);
    let (mut note, mut below) = (None, None);
    tree.ui()
        .stack(StackLayout::vertical(Size::Fill, Size::Auto), |ui| {
            note = Some(Text::new(&words).height(Size::Auto).build(ui));
            below = Some(ui.frame(Frame::new(Size::Px(10.0), Size::Px(10.0), BLACK)));
        });
    let (note, below) = (note.unwrap(), below.unwrap());
    let top = |tree: &RenderTree| tree.nodes.node(below.into()).element.geometry().pos.y();
    let height = |tree: &RenderTree| tree.nodes.node(note.into()).element.geometry().size.y();

    tree.prepare();
    let wide = height(&tree);
    assert!(wide > 20.0, "{wide}");
    assert_eq!(top(&tree), wide);

    tree.resize(150, 300);
    tree.prepare();
    let narrow = height(&tree);
    assert!(narrow > wide, "{narrow} {wide}");
    assert_eq!(top(&tree), narrow);
}

#[test]
fn a_filling_virtual_list_follows_the_size_of_its_parent() {
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let last = Rc::new(Cell::new(0));
    let seen = last.clone();
    let parent = tree
        .ui()
        .frame(Frame::new(Size::Px(200.0), Size::Px(100.0), BLACK));
    let mut list = None;
    tree.ui().child_of(parent, |ui| {
        let built = VirtualList::new(10.0, 10.0)
            .count(1000)
            .fill()
            .row(move |ui, i, _| {
                seen.set(seen.get().max(i));
                ui.frame(Frame::new(Size::Fill, Size::Px(20.0), BLACK));
            })
            .build(ui);
        list = Some(built.list);
    });
    let list = list.unwrap();
    tree.prepare();
    tree.prepare();
    assert_eq!(tree.ui().area(list).unwrap().size, Vec2::new(200.0, 100.0));
    let before = last.get();

    // only the parent changes, the window stays as it is
    tree.ui().frame_mut(parent).unwrap().geometry.height = Size::Px(500.0);
    tree.prepare();
    // the rows are there without anything else asking for a frame
    // 400px more, in rows of 20px with a gap of 8px
    assert!(last.get() >= before + 14, "{before} then {}", last.get());
    assert!(tree.nodes.is_dirty());

    // a removed list lets go of its hook
    let _ = tree.ui().remove_element(parent);
    tree.prepare();
}

#[test]
fn widget_labels_fill_the_line_made_for_them() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    Button::new("Go", 60.0, 30.0).build(&mut ui);
    Checkbox::new("check", 100.0).build(&mut ui);
    RadioGroup::new(["a", "b"], 100.0).build(&mut ui);
    Tabs::new(200.0, 100.0).tab("one", |_| {}).build(&mut ui);
    TextInput::new(100.0).build(&mut ui);
    Dropdown::new(["a"], 100.0).build(&mut ui).open(&mut ui);
    Menu::new(160.0)
        .item("a")
        .build()
        .open_at(&mut ui, Vec2::ZERO);

    let mut texts = 0;
    let mut left = tree.nodes.roots.clone();
    while let Some(id) = left.pop() {
        let node = tree.nodes.node(id);
        left.extend(&node.children);
        if let Element::Text(text) = &node.element {
            assert_eq!(text.style.line_height, 1.6, "{:?}", text.text);
            texts += 1;
        }
    }
    assert!(texts >= 9, "{texts}");
}

#[test]
fn the_scrollbar_color_can_be_changed() {
    let mut tree = RenderTree::new();
    let dark = Color::rgba(0, 0, 0, 90);
    tree.ui().set_scroll_bar_color(dark);
    assert_eq!(
        tree.scene.bar_color.map(|c| c.get_color()),
        Some(dark.get_color())
    );
    assert!(tree.nodes.is_dirty());
}

#[test]
fn the_caret_of_a_multiline_input_is_on_the_line_it_types_in() {
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    let input = TextInput::new(300.0).multiline(true).build(&mut tree.ui());
    input.set_text(&mut tree.ui(), "a\nb\nc\nd");
    tree.prepare();

    let (mut text, mut caret) = (None, None);
    let mut left = tree.nodes.roots.clone();
    while let Some(id) = left.pop() {
        let node = tree.nodes.node(id);
        left.extend(&node.children);
        match &node.element {
            Element::Text(t) if t.text.starts_with('a') => {
                text = Some((t.geometry.offset.y(), t.style.line_px()));
            }
            // the only part as thin as a caret
            Element::Frame(f) if f.geometry.width == Size::Px(1.5) => {
                caret = Some(f.geometry.offset.y() + 20.0 / 2.0);
            }
            _ => {}
        }
    }
    let ((top, line), caret) = (text.unwrap(), caret.unwrap());
    // the middle of the fourth line, as it is drawn
    let middle = top + 3.5 * line;
    assert!((caret - middle).abs() < 1.0, "caret {caret}, line {middle}");
}

#[test]
fn a_scroll_position_is_kept_within_the_content_of_the_same_layout() {
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    for axis in [None, Some(Axis::Vertical)] {
        let root = tree.ui().frame(Frame::new(Size::Fill, Size::Fill, BLACK));
        let (mut page, mut inner) = (NodeId::DEAD, NodeId::DEAD);
        tree.ui().child_of(root, |ui| {
            let size = Size::Px(100.0);
            page = match axis {
                Some(axis) => ui
                    .stack(StackLayout::new(axis, size, size).scrollable(true), |_| {})
                    .into(),
                None => ui
                    .frame(Frame::new(size, size, BLACK).scrollable(true))
                    .into(),
            };
            ui.child_of(page, |ui| {
                inner = ui
                    .frame(Frame::new(Size::Px(50.0), Size::Px(500.0), BLACK))
                    .into();
            });
        });
        let mut scroll = |height: f32, to: Option<f32>| {
            tree.ui().frame_mut(inner).unwrap().geometry.height = Size::Px(height);
            if let Some(to) = to {
                tree.ui().set_scroll(page, Vec2::new(0.0, to));
            }
            tree.prepare();
            assert!(!tree.nodes.is_dirty(), "took more than one frame");
            tree.ui().scroll_of(page).unwrap().y()
        };
        // before the first layout
        assert_eq!(scroll(500.0, Some(107.0)), 107.0);
        assert_eq!(scroll(500.0, Some(f32::MAX)), 400.0);
        // to an end that is only there since this frame
        assert_eq!(scroll(900.0, Some(f32::MAX)), 800.0);
        // content that shrinks takes the position with it
        assert_eq!(scroll(300.0, None), 200.0);
        assert_eq!(scroll(50.0, None), 0.0);
        let _ = tree.ui().remove_element(root);
    }
}

#[test]
fn a_dropdown_takes_a_new_style_and_opens_at_its_selection() {
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let options = (0..30).map(|i| i.to_string());
    let dropdown = Dropdown::new(options, 200.0)
        // the hover colors are checked at once
        .animated(None)
        .build(&mut tree.ui());
    dropdown.set_placeholder(&mut tree.ui(), "none");
    dropdown.open(&mut tree.ui());
    let style = DropdownStyle {
        background: Color::rgb(1, 1, 1),
        hover: Color::rgb(2, 2, 2),
        placeholder: Color::rgb(3, 3, 3),
        font_size: 20.0,
        height: 50.0,
        ..DropdownStyle::default()
    };
    dropdown.set_style(&mut tree.ui(), style);
    assert!(!dropdown.is_open());
    tree.prepare();

    let color = |tree: &mut RenderTree, id: NodeId| {
        tree.ui().frame_mut(id).unwrap().style.color.get_color()
    };
    let [label, chevron] = *tree.ui().children(dropdown.root) else {
        panic!("not a label and a chevron");
    };
    assert_eq!(tree.ui().area(dropdown.root).unwrap().size.y(), 50.0);
    assert_eq!(color(&mut tree, chevron), style.placeholder.get_color());
    {
        let mut ui = tree.ui();
        let text = ui.text_mut(label).unwrap();
        assert_eq!((text.text.as_str(), text.style.font_size), ("none", 20.0));
        assert_eq!(text.style.color.get_color(), style.placeholder.get_color());
        // centered in the new height
        assert_eq!(text.geometry.offset.y(), (50.0 - 20.0 * 1.6) / 2.0);
    }
    // the hover colors are those of the new style too
    tree.hover(Vec2::new(20.0, 20.0));
    assert_eq!(color(&mut tree, dropdown.root.id), style.hover.get_color());
    tree.hover(Vec2::new(390.0, 590.0));
    assert_eq!(
        color(&mut tree, dropdown.root.id),
        style.background.get_color()
    );

    // rows of 50px, 8 of 30 in view
    for (selected, scroll) in [(0, 0.0), (15, 11.0 * 50.0), (29, 22.0 * 50.0)] {
        dropdown.set_selected(&mut tree.ui(), Some(selected));
        dropdown.open(&mut tree.ui());
        tree.prepare();
        let backdrop = *tree.nodes.roots.last().unwrap();
        let list = tree.ui().children(backdrop)[0];
        assert_eq!(tree.ui().scroll_of(list).unwrap().y(), scroll);
        dropdown.close(&mut tree.ui());
    }
}

#[test]
fn a_dropdown_that_fits_does_not_shift_to_its_selection() {
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    // up to the most that show without scrolling
    for count in [6, 8] {
        let options = (0..count).map(|i| i.to_string());
        let dropdown = Dropdown::new(options, 200.0)
            .selected(count - 1)
            .build(&mut tree.ui());
        dropdown.open(&mut tree.ui());
        tree.prepare();
        let backdrop = *tree.nodes.roots.last().unwrap();
        let mut ui = tree.ui();
        let list = ui.children(backdrop)[0];
        let first = ui.children(list)[0];
        assert_eq!(ui.position_of(first), ui.position_of(list), "{count}");
        dropdown.close(&mut ui);
    }
}

#[test]
fn positions_can_be_written_as_pairs() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let button = Button::new("", 10.0, 10.0).at((3.0, 4.0)).build(&mut ui);
    let offset = |ui: &mut Ui| ui.frame_mut(button.root).unwrap().geometry.offset;
    assert_eq!(offset(&mut ui), Vec2::new(3.0, 4.0));
    button.set_at(&mut ui, (5.0, 6.0));
    assert_eq!(offset(&mut ui), Vec2::new(5.0, 6.0));
}

#[cfg(feature = "icons")]
#[test]
fn a_button_keeps_its_icon_and_its_text_apart() {
    use crate::utils::Icon;
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let button = Button::new("Save", 100.0, 30.0)
        .icon(Icon::Save)
        .build(&mut ui);
    let label = |ui: &mut Ui| {
        let id = ui.children(button.root)[0];
        ui.text_mut(id).unwrap().text.to_string()
    };
    let with = |icon: Icon, text: &str| format!("{}{text}", icon.char());

    assert_eq!(label(&mut ui), with(Icon::Save, "  Save"));
    button.set_text(&mut ui, "Saved");
    button.set_icon(&mut ui, Icon::Check);
    assert_eq!(label(&mut ui), with(Icon::Check, "  Saved"));
    button.set_text(&mut ui, "");
    assert_eq!(label(&mut ui), with(Icon::Check, ""));

    let plain = Button::new("Plain", 100.0, 30.0).build(&mut ui);
    plain.set_text(&mut ui, "Text");
    let id = ui.children(plain.root)[0];
    assert_eq!(ui.text_mut(id).unwrap().text.as_str(), "Text");
}

#[test]
fn virtual_rows_make_room_for_text_that_wraps() {
    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let words = "one two three four five six seven eight nine ten ".repeat(3);
    let rows = Rc::new(std::cell::RefCell::new(Vec::new()));
    let made = rows.clone();
    let parent = tree
        .ui()
        .frame(Frame::new(Size::Px(200.0), Size::Px(400.0), BLACK));
    tree.ui().child_of(parent, |ui| {
        VirtualList::new(200.0, 400.0)
            .count(50)
            .fill()
            .row(move |ui, i, _| {
                let text = Text::new(&words).width(Size::Fill).height(Size::Auto);
                made.borrow_mut().push((i, text.build(ui)));
            })
            .build(ui);
    });
    // as built, and then with the texts wrapped to another width
    let mut heights = Vec::new();
    for width in [200.0, 120.0] {
        tree.ui().frame_mut(parent).unwrap().geometry.width = Size::Px(width);
        for _ in 0..6 {
            tree.prepare();
        }
        assert!(!tree.nodes.is_dirty(), "it never settles");
        // where the list puts each row, as a row out of view keeps the position it was last drawn at
        let mut placed: Vec<(usize, f32, f32)> = rows
            .borrow()
            .iter()
            .filter_map(|&(i, text)| {
                let row = tree.nodes.get(tree.nodes.get(text.into())?.parent?)?;
                let geometry = row.element.geometry();
                Some((i, geometry.offset.y(), geometry.size.y()))
            })
            .collect();
        placed.sort_by_key(|row| row.0);
        assert!(placed.len() > 2);
        for pair in placed.windows(2) {
            let gap = pair[1].1 - (pair[0].1 + pair[0].2);
            assert!((gap - 8.0).abs() < 0.1, "a gap of {gap} at {width}");
        }
        heights.push(placed[0].2);
    }
    assert!(heights[0] > 40.0 && heights[1] > heights[0], "{heights:?}");
}

#[test]
fn closing_a_modal_from_its_field_takes_the_focus_out_of_it() {
    use crate::{
        input::{ElementState, Key, KeyCode, KeyEvent, NamedKey, PhysicalKey, TextEvent},
        widgets::Modal,
    };
    let mut tree = RenderTree::new();
    let modal = Modal::new(Size::Px(200.0), Size::Px(100.0))
        .open(true)
        .build(&mut tree.ui(), |_| {});
    let sent = Rc::new(Cell::new(0));
    let (count, to_close) = (sent.clone(), modal.clone());
    let mut input = None;
    tree.ui().child_of(modal.card, |ui| {
        let field = TextInput::new(100.0).on_submit(move |ui, _| {
            count.set(count.get() + 1);
            to_close.close(ui);
        });
        input = Some(field.build(ui));
    });
    let input = input.unwrap();
    assert!(input.focus(&mut tree.ui()).is_ok());

    let enter = KeyEvent {
        physical_key: PhysicalKey::Code(KeyCode::Enter),
        logical_key: Key::Named(NamedKey::Enter),
        text: None,
        location: crate::winit::keyboard::KeyLocation::Standard,
        state: ElementState::Pressed,
        repeat: false,
        text_with_all_modifiers: None,
        key_without_modifiers: Key::Named(NamedKey::Enter),
    };
    tree.key(&enter);
    tree.key(&enter);
    tree.text(&TextEvent::Commit("typed".into()));
    assert!(!modal.is_open());
    assert_eq!((sent.get(), input.text().as_str()), (1, ""));

    // focus outside of it is left alone
    let other = TextInput::new(100.0).build(&mut tree.ui());
    modal.open(&mut tree.ui());
    let _ = other.focus(&mut tree.ui());
    modal.close(&mut tree.ui());
    assert_eq!(tree.ui().focused(), Some(other.root.id));
}

#[test]
fn a_field_on_a_hidden_tab_takes_no_text() {
    use crate::input::TextEvent;
    let mut tree = RenderTree::new();
    let mut input = None;
    let tabs = Tabs::new(200.0, 100.0)
        .tab("a", |ui| input = Some(TextInput::new(100.0).build(ui)))
        .tab("b", |_| {})
        .build(&mut tree.ui());
    let input = input.unwrap();
    let _ = input.focus(&mut tree.ui());
    tree.text(&TextEvent::Commit("seen".into()));
    tabs.select(&mut tree.ui(), 1);
    tree.text(&TextEvent::Commit("unseen".into()));
    assert_eq!(input.text(), "seen");
    assert_eq!(tree.ui().focused(), None);
}

#[test]
fn a_row_can_change_its_list_while_it_is_built() {
    let mut tree = RenderTree::new();
    let built = Rc::new(Cell::new(0));
    let seen = built.clone();
    VirtualList::new(100.0, 100.0)
        .count(1)
        .row(move |ui, _, list| {
            seen.set(seen.get() + 1);
            if seen.get() == 1 {
                list.refresh(ui);
                list.set_count(ui, 3);
            }
        })
        .build(&mut tree.ui());
    assert_eq!(built.get(), 1);
    tree.run_tasks(Instant::now() + Duration::from_secs(1));
    // the one row again, and then all three
    assert_eq!(built.get(), 1 + 1 + 3);
}
