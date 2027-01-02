use std::time::{Duration, Instant};

use yoru::{
    Ui,
    input::{MouseButton, MouseKind},
    utils::Vec2,
};
use yoru_core::testing::{RenderTree, tree_with_gpu};

use super::{
    Glasses, Shared, build,
    scene::{PAGE, PAGES},
    spring::Spring,
    tab_center,
};

/// Runs the springs like the app does, until they rest.
fn settle(ui: &mut Ui, glasses: &Shared) {
    let mut own = glasses.borrow_mut();
    let mut now = own.last;
    for _ in 0..1000 {
        now += Duration::from_millis(16);
        let moves = own.step(now);
        own.place(ui);
        if !moves {
            return;
        }
    }
    panic!("it never came to rest");
}

fn click(tree: &mut RenderTree, at: Vec2) {
    tree.mouse(MouseKind::Press(MouseButton::Left), at);
    tree.mouse(MouseKind::Release(MouseButton::Left), at);
}

#[test]
fn springs_rest_where_they_are_sent_at_any_frame_rate() {
    for frame in [0.004, 0.016, 0.05] {
        let mut spring = Spring::bouncy(0.0);
        spring.to = 100.0;
        let mut furthest: f32 = 0.0;
        while spring.step(frame) {
            furthest = furthest.max(spring.at);
        }
        assert_eq!(spring.at, 100.0);
        assert!((102.0..130.0).contains(&furthest), "{furthest}");
    }
}

#[test]
fn the_window_never_shows_past_the_pages() {
    let mut tree = RenderTree::new();
    let glasses = build(&mut tree.ui());
    let mut own = glasses.borrow_mut();
    let sizes = [
        (560.0, 420.0),
        (1000.0, 720.0),
        (2560.0, 1440.0),
        (600.0, 1600.0),
    ];
    for window in sizes.map(Vec2::from) {
        own.window = window;
        own.scroll = 0.0;
        own.scroll_by(f32::MAX);
        // the page spring swings past both ends
        for page in [-0.1, 0.0, 1.5, 3.0, 3.1] {
            own.page.at = page;
            let start = own.pages_at();
            let size = Vec2::new(PAGE.x() * PAGES as f32, PAGE.y()) / own.picture_scale();
            let end = start + size - window;
            assert!(start.max_element() < 0.1, "{window:?} {page}: {start:?}");
            assert!(end.min_element() > -0.1, "{window:?} {page}: {end:?}");
        }
    }
}

#[test]
fn it_can_be_used_with_the_mouse() {
    let Some(mut tree) = tree_with_gpu(1000, 720) else {
        return;
    };
    let glasses = build(&mut tree.ui());
    tree.prepare();
    glasses.borrow_mut().last = Instant::now();
    let dock = |glasses: &Glasses, x: f32| Vec2::new(glasses.dock_left() + x, glasses.dock_y());

    // the lens is dragged from the first tab to near the third, and goes to its middle
    let (from, to) = {
        let own = glasses.borrow();
        (dock(&own, tab_center(0)), dock(&own, tab_center(2) + 20.0))
    };
    tree.mouse(MouseKind::Press(MouseButton::Left), from);
    tree.mouse(MouseKind::Move, to);
    tree.mouse(MouseKind::Release(MouseButton::Left), to);
    settle(&mut tree.ui(), &glasses);
    {
        let own = glasses.borrow();
        assert_eq!((own.tab, own.page.at, own.lens.at), (2, 2.0, tab_center(2)));
    }

    // the menu opens, and a row does something and closes it
    let (button, row) = {
        let own = glasses.borrow();
        (own.menu_shape().center, own.row_center(1))
    };
    click(&mut tree, button);
    settle(&mut tree.ui(), &glasses);
    assert_eq!(glasses.borrow().menu.at, 1.0);
    click(&mut tree, row);
    assert!(glasses.borrow().slow);
    glasses.borrow_mut().slow = false;
    settle(&mut tree.ui(), &glasses);
    assert_eq!(glasses.borrow().menu.at, 0.0);

    // the search opens with the focus in it, finds a page, and the small bar closes it
    let search = glasses.borrow().search_shape().center;
    click(&mut tree, search);
    let input = glasses.borrow().view.input.clone();
    assert!(tree.ui().focused() == Some(input.root.into()));
    settle(&mut tree.ui(), &glasses);
    let bar = glasses.borrow().bar_shape().center;
    click(&mut tree, bar);
    assert!(tree.ui().focused().is_none());
    settle(&mut tree.ui(), &glasses);
    assert_eq!(glasses.borrow().search.at, 0.0);

    // at rest it stops asking for frames, and moving the pointer starts it again
    tree.prepare();
    assert!(tree.animations.is_empty());
    tree.mouse(MouseKind::Move, Vec2::new(900.0, 600.0));
    assert!(!tree.animations.is_empty());
}
