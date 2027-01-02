use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use yoru_core::{
    NodeId,
    input::{ElementState, Key, KeyCode, KeyEvent, NamedKey, PhysicalKey, TextEvent},
    testing::{RenderTree, tree_with_gpu},
    utils::{Size, Vec2},
};

use crate::GlassNumberInput;
use crate::spinner::arc as spinner_arc;
use crate::{
    GlassButton, GlassCheckbox, GlassCollapsible, GlassDropdown, GlassLoupe, GlassMenu, GlassModal,
    GlassPanel, GlassPopover, GlassProgressBar, GlassRadioGroup, GlassSlider, GlassTabBar,
    GlassTabs, GlassToasts, GlassToggle, GlassTooltip, dropdown::below, tab_bar::lens,
};
use crate::{GlassScrollArea, GlassVirtualList};

fn center(tree: &mut RenderTree, id: NodeId) -> Vec2 {
    let area = tree.ui().area(id).unwrap();
    area.center()
}

#[test]
fn a_panel_is_glass_a_layer_up_with_its_children() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let panel = GlassPanel::new(Size::Px(100.0), Size::Px(50.0)).build(&mut ui, |ui| {
        GlassToggle::new().build(ui);
    });
    assert_eq!(ui.children(panel).len(), 1);
    let frame = ui.frame_mut(panel).unwrap();
    assert!(frame.backdrop.is_some());
    assert_eq!(frame.geometry.layer, 1);
}

#[test]
fn a_toggle_is_set_without_a_click() {
    let mut tree = RenderTree::new();
    let toggle = GlassToggle::new().on(true).build(&mut tree.ui());
    assert!(toggle.is_on());
    toggle.set_on(&mut tree.ui(), false);
    assert!(!toggle.is_on());
}

#[test]
fn clicks_reach_the_button_and_the_toggle() {
    // layout measures text, which needs a GPU
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    let clicks = Rc::new(Cell::new(0));
    let seen = Rc::new(Cell::new(None));
    let (count, state) = (clicks.clone(), seen.clone());
    let button = GlassButton::new("Play", 120.0, 40.0)
        .on_click(move |_| count.set(count.get() + 1))
        .build(&mut tree.ui());
    let toggle = GlassToggle::new()
        .at(Vec2::new(0.0, 100.0))
        .on_change(move |_, on| state.set(Some(on)))
        .build(&mut tree.ui());
    tree.prepare();

    let at = center(&mut tree, button.root.id);
    tree.click(at);
    assert_eq!(clicks.get(), 1);

    // the knob is inside the track, and a press on it has to count too
    let at = center(&mut tree, toggle.knob.id);
    tree.click(at);
    assert_eq!(seen.get(), Some(true));
    assert!(toggle.is_on());
}

#[test]
fn the_tab_lens_stretches_on_the_way_and_stays_in_the_bar() {
    let (tab, bar) = (100.0, 310.0);
    let from = (55.0, tab);
    assert_eq!(lens(from, 255.0, tab, bar, 0.0), (5.0, tab));
    assert!(lens(from, 255.0, tab, bar, 0.5).1 > tab);
    for step in 0..=20 {
        let (left, width) = lens(from, 255.0, tab, bar, step as f32 / 20.0);
        assert!(left >= 5.0 && left + width <= bar - 5.0 + 0.001);
    }
}

#[test]
fn clicks_set_the_slider_and_choose_a_tab() {
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    let value = Rc::new(Cell::new(0.0));
    let tab = Rc::new(Cell::new(0));
    let (seen, chosen) = (value.clone(), tab.clone());
    let slider = GlassSlider::new(200.0)
        .on_change(move |_, v| seen.set(v))
        .build(&mut tree.ui());
    let tabs = GlassTabBar::new(["a", "b", "c"], 80.0)
        .at(Vec2::new(0.0, 100.0))
        .on_change(move |_, i| chosen.set(i))
        .build(&mut tree.ui());
    tree.prepare();

    let at = center(&mut tree, slider.root.id);
    tree.press(at);
    assert!((slider.value() - 0.5).abs() < 0.01);
    assert_eq!(value.get(), slider.value());

    let at = center(&mut tree, tabs.tabs[2].id);
    tree.click(at);
    assert_eq!((tabs.selected(), tab.get()), (2, 2));
}

#[test]
fn a_list_goes_above_its_button_when_there_is_no_room_under_it() {
    let (list, window) = (Vec2::new(100.0, 200.0), Vec2::new(400.0, 300.0));
    let under = below(Vec2::new(10.0, 20.0), 40.0, list, window);
    assert_eq!(under, Vec2::new(10.0, 66.0));
    let over = below(Vec2::new(350.0, 250.0), 40.0, list, window);
    assert_eq!(over, Vec2::new(300.0, 44.0));
}

/// Where a row of the open list is.
fn row(tree: &mut RenderTree, backdrop: NodeId, index: usize) -> Vec2 {
    let ui = tree.ui();
    let list = ui.children(backdrop)[0];
    let row = ui.children(list)[index];
    center(tree, row)
}

#[test]
fn a_dropdown_and_a_menu_pick_the_clicked_row_and_close() {
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let picked = Rc::new(Cell::new(None));
    let chosen = picked.clone();
    let dropdown = GlassDropdown::new(["a", "b", "c"], 160.0)
        .on_change(move |_, i| chosen.set(Some(i)))
        .build(&mut tree.ui());
    tree.prepare();

    let at = center(&mut tree, dropdown.root.id);
    tree.click(at);
    assert!(dropdown.is_open());
    tree.prepare();
    let (backdrop, _) = dropdown.popup.0.get().unwrap();
    let at = row(&mut tree, backdrop.id, 1);
    tree.click(at);
    assert_eq!((dropdown.selected(), picked.get()), (Some(1), Some(1)));
    assert!(!dropdown.is_open());
    // it goes once it has shrunk away
    tree.run_tasks(Instant::now() + Duration::from_secs(1));
    assert!(tree.ui().is_stale(backdrop));

    let item = Rc::new(Cell::new(None));
    let seen = item.clone();
    let menu = GlassMenu::new(160.0)
        .item("x")
        .item("y")
        .on_select(move |_, i| seen.set(Some(i)))
        .build();
    menu.open_at(&mut tree.ui(), Vec2::new(200.0, 200.0));
    tree.prepare();
    let (backdrop, _) = menu.popup.0.get().unwrap();
    let at = row(&mut tree, backdrop.id, 0);
    tree.click(at);
    assert_eq!(item.get(), Some(0));
    assert!(!menu.is_open());

    // by a button with no room under it: the list ends just above the button
    let button = GlassButton::new("Menu", 100.0, 40.0)
        .at(Vec2::new(0.0, 350.0))
        .build(&mut tree.ui());
    tree.prepare();
    menu.open_below(&mut tree.ui(), button.root.id);
    tree.run_animations(Instant::now());
    tree.run_animations(Instant::now() + Duration::from_secs(1));
    tree.prepare();
    let (backdrop, _) = menu.popup.0.get().unwrap();
    let list = tree.ui().children(backdrop)[0];
    let end = tree.ui().area(list).unwrap().end();
    assert!((end.y() - (350.0 - 6.0)).abs() < 0.01);
}

#[test]
fn a_loupe_follows_a_drag() {
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let loupe = GlassLoupe::new(100.0).build(&mut tree.ui());
    tree.prepare();
    let from = center(&mut tree, loupe.id);
    tree.press(from);
    tree.drag(from + Vec2::new(30.0, 20.0));
    tree.prepare();
    assert_eq!(center(&mut tree, loupe.id), from + Vec2::new(30.0, 20.0));
}

#[test]
fn a_checkbox_and_a_radio_group_are_chosen_by_clicks() {
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let checked = GlassCheckbox::new("a", 160.0).build(&mut tree.ui());
    let radio = GlassRadioGroup::new(["x", "y"], 160.0)
        .at(Vec2::new(0.0, 100.0))
        .build(&mut tree.ui());
    tree.prepare();

    let at = center(&mut tree, checked.root.id);
    tree.click(at);
    assert!(checked.is_checked());
    let at = center(&mut tree, radio.rows[1].id);
    tree.click(at);
    assert_eq!(radio.selected(), Some(1));
}

#[test]
fn a_progress_bar_moves_to_its_value() {
    let mut tree = RenderTree::new();
    let bar = GlassProgressBar::new(106.0).build(&mut tree.ui());
    bar.set(&mut tree.ui(), 2.0);
    assert_eq!(bar.value(), 1.0);
    tree.run_animations(Instant::now());
    tree.run_animations(Instant::now() + Duration::from_secs(1));
    let fill = tree.ui().frame_mut(bar.fill).unwrap().geometry.width;
    assert_eq!(fill, Size::Px(100.0));
}

#[test]
fn a_modal_stays_open_for_a_click_on_it_and_closes_for_one_outside() {
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let modal = GlassModal::new(200.0, 100.0).build(&mut tree.ui(), |_| {});
    modal.open(&mut tree.ui());
    tree.prepare();
    let at = center(&mut tree, modal.card.id);
    assert!((at - Vec2::new(200.0, 200.0)).x().abs() < 1.0);
    tree.click(at);
    assert!(modal.is_open());
    tree.click(Vec2::new(5.0, 5.0));
    assert!(!modal.is_open());
}

#[test]
fn a_toast_goes_away_by_itself() {
    let mut tree = RenderTree::new();
    let toasts = GlassToasts::new();
    toasts.show(&mut tree.ui(), "one");
    toasts.show(&mut tree.ui(), "two");
    let stack = toasts.stack.get().unwrap();
    assert_eq!(tree.ui().children(stack).len(), 2);
    tree.run_tasks(Instant::now() + Duration::from_secs(4));
    assert!(tree.ui().children(stack).is_empty());
}

#[test]
fn a_tooltip_shows_after_a_moment_and_goes_when_the_mouse_leaves() {
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let button = GlassButton::new("Save", 100.0, 40.0).build(&mut tree.ui());
    GlassTooltip::new("tip").attach(&mut tree.ui(), button.root);
    tree.prepare();
    let roots = tree.nodes.roots.len();

    let at = center(&mut tree, button.root.id);
    tree.hover(at);
    tree.run_tasks(Instant::now() + Duration::from_secs(1));
    assert_eq!(tree.nodes.roots.len(), roots + 1);

    tree.prepare();
    tree.hover(Vec2::new(300.0, 300.0));
    assert_eq!(tree.nodes.roots.len(), roots);
}

#[test]
fn a_slider_knob_is_only_glass_while_it_is_held() {
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    let slider = GlassSlider::new(200.0).build(&mut tree.ui());
    tree.prepare();
    let glass =
        |tree: &mut RenderTree| tree.ui().frame_mut(slider.knob).unwrap().backdrop.is_some();
    assert!(!glass(&mut tree));

    let at = center(&mut tree, slider.root.id);
    tree.press(at);
    tree.run_animations(Instant::now());
    tree.run_animations(Instant::now() + Duration::from_secs(1));
    assert!(glass(&mut tree));
}

#[test]
fn only_what_is_not_on_glass_already_has_a_backdrop() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let alone = GlassButton::new("a", 80.0, 30.0).build(&mut ui);
    let (mut inside, mut loupe) = (alone.root, alone.root);
    GlassPanel::new(Size::Px(200.0), Size::Px(100.0)).build(&mut ui, |ui| {
        inside = GlassButton::new("b", 80.0, 30.0).build(ui).root;
        loupe = GlassLoupe::new(50.0).build(ui);
    });
    let mut glass = |id| ui.frame_mut(id).unwrap().backdrop.is_some();
    assert!(glass(alone.root));
    assert!(!glass(inside));
    assert!(glass(loupe));
}

#[test]
fn a_collapsible_is_opened_and_closed_by_its_title() {
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let section = GlassCollapsible::new("a", 200.0, 100.0).build(&mut tree.ui(), |_| {});
    let height = |tree: &mut RenderTree| {
        for _ in 0..3 {
            tree.prepare();
        }
        tree.ui().area(section.root).unwrap().size.y()
    };
    assert_eq!(height(&mut tree), 40.0);
    let at = center(&mut tree, section.header.id);
    tree.click(at);
    assert!(section.is_open());
    finish(&mut tree);
    assert_eq!(height(&mut tree), 140.0);
}

#[test]
fn a_popover_opens_by_its_anchor_and_closes_for_a_click_outside() {
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let popover = GlassPopover::new(100.0, 60.0).build(&mut tree.ui(), |_| {});
    let button = GlassButton::new("a", 80.0, 30.0).build(&mut tree.ui());
    tree.prepare();
    popover.open_below(&mut tree.ui(), button.root.id);
    finish(&mut tree);
    let card = tree.ui().area(popover.card).unwrap();
    assert_eq!(card.pos, Vec2::new(0.0, 36.0));

    tree.click(card.center());
    assert!(popover.is_open());
    tree.click(Vec2::new(300.0, 300.0));
    assert!(!popover.is_open());
}

/// Lets everything that moves get where it is going.
fn finish(tree: &mut RenderTree) {
    let now = Instant::now();
    tree.run_animations(now);
    tree.run_animations(now + Duration::from_secs(1));
    tree.run_tasks(now + Duration::from_secs(1));
    for _ in 0..3 {
        tree.prepare();
    }
}

#[test]
fn a_combo_box_lists_what_fits_and_picks_it() {
    use crate::{GlassComboBox, combo_box::matching};

    let options = ["Apple", "Banana", "Grape"].map(String::from);
    assert_eq!(matching(&options, "AP"), [0, 2]);
    assert_eq!(matching(&options, ""), [0, 1, 2]);

    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let combo = GlassComboBox::new(options, 200.0).build(&mut tree.ui());
    tree.prepare();
    combo.show(&mut tree.ui(), "ap");
    finish(&mut tree);
    let (backdrop, _) = combo.popup.0.get().unwrap();
    let at = row(&mut tree, backdrop.id, 1);
    tree.click(at);
    assert_eq!(combo.selected(), Some(2));
    assert!(!combo.popup.is_open());
}

#[test]
fn a_number_is_kept_in_its_range_and_a_month_starts_on_a_monday() {
    use crate::{GlassNumberInput, date_picker::first_shown};
    use yoru::widgets::Date;

    let mut tree = RenderTree::new();
    let number = GlassNumberInput::new(200.0)
        .range(0.0, 10.0)
        .value(40.0)
        .build(&mut tree.ui());
    assert_eq!(number.value(), 10.0);

    let first = first_shown(Date::new(2026, 12, 30).unwrap(), false);
    assert_eq!(first, Date::new(2026, 11, 30).unwrap());
    let sunday = first_shown(Date::new(2026, 12, 30).unwrap(), true);
    assert_eq!(sunday, Date::new(2026, 11, 29).unwrap());
}

#[test]
fn a_removed_combo_box_is_freed() {
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let alive = Rc::new(());
    let held = alive.clone();
    let combo = crate::GlassComboBox::new(["a"], 200.0)
        .on_change(move |_, _| {
            let _ = &held;
        })
        .build(&mut tree.ui());
    tree.prepare();
    let root = combo.root;
    drop(combo);
    let _ = tree.ui().remove_element(root);
    tree.prepare();
    assert_eq!(Rc::strong_count(&alive), 1);
}

#[test]
fn a_collapsible_cuts_its_content_while_it_slides() {
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let section = GlassCollapsible::new("a", 200.0, 100.0)
        .open(true)
        .build(&mut tree.ui(), |ui| {
            GlassCheckbox::new("b", 100.0).build(ui);
        });
    tree.prepare();
    let stack = tree.ui().children(section.root)[0];
    let body = tree.ui().children(stack)[1];
    assert!(tree.ui().frame_mut(body).unwrap().geometry.clip);
}

/// Every layer with glass costs passes of its own, so what sits side by side has to share one.
#[test]
fn widgets_on_the_window_share_one_layer_of_glass() {
    use crate::{GlassComboBox, GlassDatePicker, GlassNumberInput};

    let Some(mut tree) = tree_with_gpu(400, 600) else {
        return;
    };
    let mut ui = tree.ui();
    GlassButton::new("a", 80.0, 30.0).build(&mut ui);
    GlassComboBox::new(["a"], 200.0)
        .at((0.0, 50.0))
        .build(&mut ui);
    GlassNumberInput::new(200.0).at((0.0, 100.0)).build(&mut ui);
    GlassDatePicker::new(200.0).at((0.0, 150.0)).build(&mut ui);
    GlassPanel::new(Size::Px(200.0), Size::Px(100.0))
        .at((0.0, 200.0))
        .build(&mut ui, |ui| {
            GlassNumberInput::new(180.0).build(ui);
        });
    tree.prepare();
    let glass: Vec<usize> = (0..tree.scene.layers.len())
        .filter(|&at| !tree.scene.layers[at].backdrops.is_empty())
        .collect();
    assert_eq!(glass.len(), 1, "{glass:?}");
}

#[test]
fn a_typed_date_is_taken_if_it_is_in_the_range() {
    use crate::GlassDatePicker;
    use yoru::widgets::Date;

    let day = |month, day| Date::new(2026, month, day).unwrap();
    let mut tree = RenderTree::new();
    let changes = Rc::new(Cell::new(0));
    let count = changes.clone();
    let picker = GlassDatePicker::new(200.0)
        .today(day(12, 30))
        .range(day(12, 1), day(12, 31))
        .on_change(move |_, _| count.set(count.get() + 1))
        .build(&mut tree.ui());
    let mut typed = |text: &str| {
        let mut ui = tree.ui();
        picker.input.set_text(&mut ui, text);
        picker.commit(&mut ui);
        (picker.value(), picker.input.text())
    };
    assert_eq!(typed("24 dec"), (Some(day(12, 24)), "2026-12-24".into()));
    // out of the range, and not a date
    assert_eq!(typed("2026-11-02").0, Some(day(12, 24)));
    assert_eq!(typed("soon"), (Some(day(12, 24)), "2026-12-24".into()));
    assert_eq!(typed(""), (None, String::new()));
    assert_eq!(changes.get(), 2);
}

#[test]
fn the_calendar_picks_a_day_zooms_out_and_is_freed() {
    use crate::{GlassDatePicker, date_picker::View};
    use yoru::widgets::Date;

    let Some(mut tree) = tree_with_gpu(400, 500) else {
        return;
    };
    let today = Date::new(2026, 12, 30).unwrap();
    let alive = Rc::new(());
    let held = alive.clone();
    let picker = GlassDatePicker::new(200.0)
        .today(today)
        .on_change(move |_, _| {
            let _ = &held;
        })
        .build(&mut tree.ui());
    tree.prepare();
    picker.open(&mut tree.ui());
    assert!(picker.is_open());
    assert_eq!(picker.view(), View::Days);
    tree.prepare();

    let title = picker.title();
    // the card is still growing
    tree.run_animations(Instant::now());
    tree.run_animations(Instant::now() + Duration::from_secs(1));
    tree.prepare();
    // the 29th is the second day of the fifth week
    let card = picker.card();
    let corner = tree.ui().area(card).unwrap().pos;
    tree.click(corner + Vec2::new(60.0, 214.0));
    assert_eq!(picker.value(), Date::new(2026, 12, 29));
    assert!(!picker.is_open());

    picker.open(&mut tree.ui());
    tree.run_animations(Instant::now());
    tree.run_animations(Instant::now() + Duration::from_secs(1));
    tree.prepare();
    let at = center(&mut tree, title);
    tree.click(at);
    assert_eq!(picker.view(), View::Months);
    picker.close(&mut tree.ui());
    assert!(!picker.is_open());

    let root = picker.root;
    drop(picker);
    let _ = tree.ui().remove_element(root);
    tree.prepare();
    assert_eq!(Rc::strong_count(&alive), 1);
}

// the only test that gives a global theme, as it is the same for every test
#[test]
fn glass_has_a_theme_of_its_own() {
    use crate::{GlassColor, GlassTheme, GlobalGlassTheme};
    use yoru::widgets::{GlobalWidgetTheme, Widget, WidgetTheme};
    use yoru_core::utils::Color;

    let mut tree = RenderTree::new();
    let button = GlassButton::new("Play", 120.0, 40.0).build(&mut tree.ui());
    let label = tree.ui().children(button.root)[0];
    let colors = |tree: &mut RenderTree| {
        let glass = tree.ui().frame_mut(button.root).unwrap().style.color;
        let text = tree.ui().text_mut(label).unwrap().style.color;
        [glass, text].map(|color| tree.ui().color(color).get_color())
    };
    let dark = colors(&mut tree);

    // the theme of `yoru` is not for glass
    GlobalWidgetTheme::set_theme(WidgetTheme::light());
    assert_eq!(colors(&mut tree), dark);
    GlobalWidgetTheme::set_theme(None);

    // what is already built changes, and stays see-through
    GlobalGlassTheme::set_theme(GlassTheme::light());
    let [glass, text] = colors(&mut tree);
    assert!(glass[0] > 0.9 && glass[3] < 0.5 && text[0] < 0.2);

    GlobalGlassTheme::set_theme(GlassTheme::frosted());
    assert_eq!(colors(&mut tree), dark);
    let panel = GlassPanel::new(Size::Px(100.0), Size::Px(50.0)).build(&mut tree.ui(), |_| {});
    let backdrop = tree
        .ui()
        .frame_mut(panel)
        .unwrap()
        .backdrop
        .as_deref()
        .copied();
    assert!(backdrop == Some(GlassTheme::frosted().backdrop));
    GlobalGlassTheme::set_theme(None);

    // and one kind of widget, for one window
    let _ = tree
        .ui()
        .set_color(GlassColor::Text.on(Widget::Button), Color::hex(0xFF0000));
    let [_, [r, g, ..]] = colors(&mut tree);
    assert!(r > 0.9 && g < 0.1);
}

#[test]
fn glass_is_light_unless_asked_to_be_dark() {
    use crate::GlassTheme;
    use yoru_core::utils::WindowColor;

    let window = yoru_core::utils::ColorId::from(WindowColor::Background);
    let has = |theme: GlassTheme| theme.colors.iter().any(|&(id, _)| id == window);
    assert!(has(GlassTheme::default()) && has(GlassTheme::frosted()));
    assert!(!has(GlassTheme::dark()));
}

#[test]
fn glass_widgets_take_the_basics_of_those_of_yoru() {
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let toggle = GlassToggle::new()
        .at((10.0, 20.0))
        .visible(false)
        .build(&mut ui);
    let frame = ui.frame_mut(toggle.root).unwrap();
    assert_eq!(frame.geometry.offset, Vec2::new(10.0, 20.0));
    assert!(!frame.visible);
    toggle.set_at(&mut ui, (1.0, 2.0));
    toggle.set_visible(&mut ui, true);
    let frame = ui.frame_mut(toggle.root).unwrap();
    assert_eq!(frame.geometry.offset, Vec2::new(1.0, 2.0));
    assert!(frame.visible);
    assert_eq!(NodeId::from(toggle.clone()), toggle.root);

    let radio = GlassRadioGroup::new(["Small", "Large"], 160.0).build(&mut ui);
    radio.set_selected(&mut ui, None);
    assert_eq!(radio.selected(), None);
}

#[test]
fn glass_tabs_show_the_page_of_the_selected_tab() {
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let picked = Rc::new(Cell::new(None));
    let seen = picked.clone();
    let tabs = GlassTabs::new(300.0, 200.0)
        .tab("a", |_| {})
        .tab("b", |_| {})
        .on_change(move |_, i| seen.set(Some(i)))
        .build(&mut tree.ui());
    tree.prepare();
    let (first, second) = (tabs.page(0).unwrap(), tabs.page(1).unwrap());
    assert!(tree.ui().is_shown(first) && !tree.ui().is_shown(second));

    let at = center(&mut tree, tabs.bar.tabs[1].id);
    tree.click(at);
    tree.prepare();
    assert_eq!((tabs.selected(), picked.get()), (1, Some(1)));
    assert!(!tree.ui().is_shown(first) && tree.ui().is_shown(second));

    tabs.select(&mut tree.ui(), 0);
    tree.prepare();
    assert!(tree.ui().is_shown(first));
    assert_eq!(picked.get(), Some(1));

    // removed, nothing holds the handlers any more
    let root = tabs.root;
    let _ = root.remove(&mut tree.ui());
    tree.prepare();
    drop(tabs);
    assert_eq!(Rc::strong_count(&picked), 1);
}

#[test]
fn a_menu_does_not_count_separators_and_cannot_pick_a_disabled_item() {
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let item = Rc::new(Cell::new(None));
    let seen = item.clone();
    let menu = GlassMenu::new(160.0)
        .disabled_item("a")
        .separator()
        .item("b")
        .on_select(move |_, i| seen.set(Some(i)))
        .build();
    menu.open_at(&mut tree.ui(), Vec2::new(100.0, 100.0));
    tree.run_animations(Instant::now());
    tree.run_animations(Instant::now() + Duration::from_secs(1));
    tree.prepare();
    let (backdrop, _) = menu.popup.0.get().unwrap();
    let list = tree.ui().children(backdrop)[0];
    // the two items and the line between them
    let rows = tree.ui().children(list).to_vec();
    assert_eq!(rows.len(), 3);
    let at = center(&mut tree, rows[0]);
    tree.click(at);
    assert!(menu.is_open() && item.get().is_none());
    let at = center(&mut tree, rows[2]);
    tree.click(at);
    assert_eq!(item.get(), Some(1));
}

#[test]
fn what_a_glass_widget_was_built_with_can_be_changed() {
    let mut tree = RenderTree::new();
    let ui = &mut tree.ui();
    let number = GlassNumberInput::new(200.0).decimals(2).build(ui);
    number.set_value(ui, 1.005_1);
    assert_eq!(number.value(), 1.01);
    number.set_range(ui, 2.0, 3.0);
    assert_eq!(number.value(), 2.0);

    let dropdown = GlassDropdown::new(["a", "b"], 100.0).selected(1).build(ui);
    dropdown.set_options(ui, ["c"]);
    assert_eq!(dropdown.selected(), None);
    dropdown.set_selected(ui, Some(1));
    assert_eq!(dropdown.selected(), None);

    let modal = GlassModal::new(100.0, 100.0).open(true).build(ui, |_| {});
    assert!(modal.is_open());
    modal.toggle(ui);
    assert!(!modal.is_open());
    modal.remove(ui);
    assert!(ui.is_stale(modal.root));

    let toasts = GlassToasts::new();
    let toast = toasts.show(ui, "one");
    toasts.clear(ui);
    assert!(ui.is_stale(toast));
}

#[test]
fn text_and_lists_are_built_on_glass() {
    let mut tree = RenderTree::new();
    let ui = &mut tree.ui();
    let area = GlassScrollArea::new(Size::Px(100.0), Size::Px(100.0)).build(ui, |ui| {
        GlassButton::new("on it", 80.0, 30.0).build(ui);
    });
    // the area is the glass, and what is in it shows none of its own
    assert!(ui.frame_mut(area.root).unwrap().backdrop.is_some());
    let button = ui.children(area.content)[0];
    assert!(ui.frame_mut(button).unwrap().backdrop.is_none());

    let list = GlassVirtualList::new(100.0, 100.0).build(ui);
    assert!(ui.frame_mut(list.list).unwrap().backdrop.is_some());
}

#[test]
fn a_spinner_cycle_ends_where_the_next_one_starts() {
    let (start, sweep) = spinner_arc(10.0, 0.0);
    assert_eq!((start, sweep), (10.0, 24.0));
    assert!((spinner_arc(10.0, 0.5).1 - 270.0).abs() < 0.01);
    let (end, short) = spinner_arc(10.0, 1.0);
    let next = spinner_arc(10.0 + 360.0 + 246.0, 0.0);
    assert!((end - next.0).abs() < 0.01 && (short - next.1).abs() < 0.01);
}

fn press(tree: &mut RenderTree, key: NamedKey) {
    let key = Key::Named(key);
    tree.key(&KeyEvent {
        // only the logical key is looked at
        physical_key: PhysicalKey::Code(KeyCode::Enter),
        logical_key: key.clone(),
        text: None,
        location: yoru_core::winit::keyboard::KeyLocation::Standard,
        state: ElementState::Pressed,
        repeat: false,
        text_with_all_modifiers: None,
        key_without_modifiers: key,
    });
}

#[test]
fn a_dropdown_and_a_menu_are_used_with_the_keys() {
    use NamedKey::{ArrowDown, ArrowUp, End, Enter};
    let mut tree = RenderTree::new();
    let dropdown = GlassDropdown::new(["a", "b", "c"], 100.0)
        .selected(1)
        .build(&mut tree.ui());
    assert!(tree.ui().focus(dropdown.root).is_ok());
    press(&mut tree, ArrowDown);
    assert!(dropdown.is_open());
    press(&mut tree, ArrowDown);
    press(&mut tree, Enter);
    assert_eq!((dropdown.is_open(), dropdown.selected()), (false, Some(2)));
    assert_eq!(tree.ui().focused(), Some(dropdown.root.id));

    let picked = Rc::new(Cell::new(None));
    let seen = picked.clone();
    let menu = GlassMenu::new(100.0)
        .item("Cut")
        .separator()
        .disabled_item("Copy")
        .item("Paste")
        .on_select(move |_, i| seen.set(Some(i)))
        .build();
    menu.open_at(&mut tree.ui(), Vec2::ZERO);
    // nothing is highlighted yet
    press(&mut tree, Enter);
    assert!(menu.is_open());
    press(&mut tree, ArrowUp);
    press(&mut tree, ArrowUp);
    press(&mut tree, Enter);
    assert_eq!((menu.is_open(), picked.get()), (false, Some(0)));
    menu.open_at(&mut tree.ui(), Vec2::ZERO);
    press(&mut tree, End);
    press(&mut tree, Enter);
    assert_eq!(picked.get(), Some(2));
}

#[test]
fn a_slider_a_radio_group_and_a_number_move_with_the_keys() {
    use NamedKey::{ArrowDown, ArrowUp, End};
    let mut tree = RenderTree::new();
    let slider = GlassSlider::new(100.0).value(0.5).build(&mut tree.ui());
    assert!(tree.ui().focus(slider.root).is_ok());
    press(&mut tree, ArrowUp);
    assert!((slider.value() - 0.55).abs() < 1e-5);
    press(&mut tree, End);
    assert_eq!(slider.value(), 1.0);

    let group = GlassRadioGroup::new(["a", "b", "c"], 100.0).build(&mut tree.ui());
    assert!(tree.ui().focus(group.root).is_ok());
    press(&mut tree, ArrowUp);
    assert_eq!(group.selected(), Some(2));
    press(&mut tree, ArrowDown);
    assert_eq!(group.selected(), Some(0));

    let number = GlassNumberInput::new(160.0).step(2.0).build(&mut tree.ui());
    assert!(number.focus(&mut tree.ui()).is_ok());
    press(&mut tree, ArrowUp);
    press(&mut tree, ArrowUp);
    press(&mut tree, ArrowDown);
    assert_eq!(number.value(), 2.0);
}

#[test]
fn a_combo_box_is_opened_and_picked_from_with_the_keys() {
    use NamedKey::{ArrowDown, Enter};
    // showing the list needs the field to be laid out
    let Some(mut tree) = tree_with_gpu(400, 400) else {
        return;
    };
    let combo = crate::GlassComboBox::new(["a", "b"], 200.0).build(&mut tree.ui());
    tree.prepare();
    assert!(combo.focus(&mut tree.ui()).is_ok());
    press(&mut tree, ArrowDown);
    assert!(combo.is_open());
    press(&mut tree, ArrowDown);
    press(&mut tree, ArrowDown);
    press(&mut tree, Enter);
    assert_eq!((combo.is_open(), combo.selected()), (false, Some(1)));
}

#[test]
fn a_resized_pill_stays_a_pill_and_a_panel_can_be_left_uncut() {
    let mut tree = RenderTree::new();
    let button = GlassButton::new("Play", 100.0, 40.0).build(&mut tree.ui());
    button.set_size(&mut tree.ui(), 100.0, 60.0);
    assert_eq!(
        tree.ui().frame_mut(button.root).unwrap().style.radius,
        30_u32.into()
    );

    let mut ui = tree.ui();
    let cut = GlassPanel::new(Size::Px(10.0), Size::Px(10.0)).build(&mut ui, |_| {});
    let uncut = GlassPanel::new(Size::Px(10.0), Size::Px(10.0))
        .round_clip(false)
        .build(&mut ui, |_| {});
    assert!(ui.frame_mut(cut).unwrap().round_clip);
    assert!(!ui.frame_mut(uncut).unwrap().round_clip);
}

#[test]
fn a_built_widget_takes_another_look() {
    use crate::{GlassSlider, GlassStyle};
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let look = GlassStyle {
        radius: 3,
        ..GlassStyle::default()
    };

    let toggle = GlassToggle::new().on(true).build(&mut ui);
    toggle.set_style(&mut ui, look);
    assert_eq!(
        ui.frame_mut(toggle.root).unwrap().style.radius,
        3_u32.into()
    );

    let slider = GlassSlider::new(100.0).build(&mut ui);
    slider.set_style(&mut ui, look);
    // solid at rest, and it stays that
    assert!(ui.frame_mut(slider.knob).unwrap().backdrop.is_none());

    // inside a panel it had no backdrop, and gets none
    let mut inside = None;
    GlassPanel::new(Size::Px(100.0), Size::Px(100.0)).build(&mut ui, |ui| {
        inside = Some(GlassProgressBar::new(50.0).build(ui));
    });
    let bar = inside.unwrap();
    bar.set_style(&mut ui, look);
    assert!(ui.frame_mut(bar.root).unwrap().backdrop.is_none());
}

#[test]
fn a_title_bar_has_the_buttons_asked_for() {
    use crate::GlassTitleBar;
    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let all = GlassTitleBar::new("a").build(&mut ui);
    assert_eq!(all.buttons().len(), 3);
    let close = GlassTitleBar::new("b")
        .minimize(false)
        .maximize(false)
        .build(&mut ui);
    assert_eq!(close.buttons().len(), 1);
}

#[test]
fn a_style_colors_the_parts_of_a_widget() {
    use yoru_core::utils::Color;

    let mut tree = RenderTree::new();
    let mut ui = tree.ui();
    let red = Color::rgb(255, 0, 0);
    let style = crate::GlassStyle {
        text: Some(red),
        accent: Some(red),
        track: Some(red),
        ..crate::GlassStyle::default()
    };
    // one built with it, and one given it later
    let built = GlassButton::new("a", 100.0, 40.0)
        .style(style)
        .build(&mut ui);
    let later = GlassButton::new("b", 100.0, 40.0).build(&mut ui);
    later.set_style(&mut ui, style);
    let slider = GlassSlider::new(200.0).value(0.5).build(&mut ui);
    slider.set_style(&mut ui, style);
    let checkbox = GlassCheckbox::new("c", 100.0).checked(true).build(&mut ui);
    checkbox.set_style(&mut ui, style);

    let mut reds = 0;
    for root in [built.root, later.root, slider.root, checkbox.root] {
        let mut left = ui.children(root).to_vec();
        while let Some(id) = left.pop() {
            left.extend(ui.children(id).to_vec());
            if ui.frame_mut(id).is_some_and(|f| f.style.color == red)
                || ui.text_mut(id).is_some_and(|t| t.style.color == red)
            {
                reds += 1;
            }
        }
    }
    // two labels, the rail and fill of the slider, the dot and label of the box
    assert_eq!(reds, 6);
}

#[test]
fn leaving_a_field_puts_back_what_was_taken() {
    let mut tree = RenderTree::new();
    // focus handlers only run once there has been a window
    tree.window.opened = true;
    let number = GlassNumberInput::new(200.0)
        .range(0.0, 10.0)
        .build(&mut tree.ui());
    let combo = crate::GlassComboBox::new(["Apple"], 200.0)
        .selected(0)
        .build(&mut tree.ui());

    assert!(number.focus(&mut tree.ui()).is_ok());
    number.input.set_text(&mut tree.ui(), "");
    tree.text(&TextEvent::Commit("99".into()));
    assert!(combo.focus(&mut tree.ui()).is_ok());
    assert_eq!(number.input.text(), "10");

    combo.input.set_text(&mut tree.ui(), "Ap");
    assert!(number.focus(&mut tree.ui()).is_ok());
    assert_eq!(combo.input.text(), "Apple");
}

#[test]
fn a_menu_bar_goes_between_its_menus_and_is_freed() {
    use crate::{GlassMenu, GlassMenuBar};
    use std::rc::Rc;

    let mut tree = RenderTree::new();
    let alive = Rc::new(());
    let held = alive.clone();
    let file = GlassMenu::new(160.0)
        .item("Open")
        .on_select(move |_, _| drop(held.clone()));
    let bar = GlassMenuBar::new()
        .menu("File", file)
        .menu("Help", GlassMenu::new(160.0).item("About"))
        .build(&mut tree.ui());
    let open = |bar: &crate::GlassMenuBarHandle| {
        [0, 1].map(|at| bar.menu(at).is_some_and(|menu| menu.is_open()))
    };

    // without a layout the titles have no area to open under
    if let Some(mut tree) = tree_with_gpu(400, 300) {
        let bar = GlassMenuBar::new()
            .menu("File", GlassMenu::new(160.0).item("Open"))
            .menu("Help", GlassMenu::new(160.0).item("About"))
            .build(&mut tree.ui());
        tree.prepare();
        bar.open(&mut tree.ui(), 0);
        tree.prepare();
        assert_eq!(open(&bar), [true, false]);
        press(&mut tree, NamedKey::ArrowRight);
        assert_eq!(open(&bar), [false, true]);
    }

    // the menus are told of the bar, which must not keep them for good
    let root = bar.root;
    drop(bar);
    let _ = root.remove(&mut tree.ui());
    tree.prepare();
    assert_eq!(Rc::strong_count(&alive), 1);
}

#[test]
fn glass_takes_its_own_animation_time() {
    let mut tree = RenderTree::new();
    let toggle = GlassToggle::new().animated(None).build(&mut tree.ui());
    let at_rest = tree.ui().frame_mut(toggle.knob).unwrap().geometry.offset;
    toggle.set_on(&mut tree.ui(), true);
    tree.run_animations(Instant::now());
    let moved = tree.ui().frame_mut(toggle.knob).unwrap().geometry.offset;
    assert!(moved.x() > at_rest.x());
}

#[test]
fn a_removed_glass_widget_frees_what_its_handlers_hold() {
    use crate::{GlassComboBox, GlassDatePicker, GlassTextInput};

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

    check!("Button", |ui, held| GlassButton::new("a", 100.0, 40.0)
        .on_click(hold!(held,))
        .build(ui)
        .root);
    check!("Checkbox", |ui, held| GlassCheckbox::new("a", 100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("Toggle", |ui, held| GlassToggle::new()
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("RadioGroup", |ui, held| GlassRadioGroup::new(["a"], 100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("Slider", |ui, held| GlassSlider::new(100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("TextInput", |ui, held| GlassTextInput::new(100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("NumberInput", |ui, held| GlassNumberInput::new(100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("Dropdown", |ui, held| GlassDropdown::new(["a"], 100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("ComboBox", |ui, held| GlassComboBox::new(["a"], 100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("DatePicker", |ui, held| GlassDatePicker::new(100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("TabBar", |ui, held| GlassTabBar::new(["a"], 100.0)
        .on_change(hold!(held, _))
        .build(ui)
        .root);
    check!("Collapsible", |ui, held| GlassCollapsible::new(
        "a", 100.0, 100.0
    )
    .on_change(hold!(held, _))
    .build(ui, |_| {})
    .root);
    check!("Modal", |ui, held| {
        let modal = GlassModal::new(100.0, 100.0)
            .on_close(hold!(held,))
            .build(ui, |_| {});
        modal.remove(ui);
        modal.root
    });
    check!("Popover", |ui, held| {
        let popover = GlassPopover::new(100.0, 100.0)
            .on_close(hold!(held,))
            .build(ui, |_| {});
        popover.remove(ui);
        popover.card
    });

    assert_eq!(leaked, Vec::<&str>::new());
}
