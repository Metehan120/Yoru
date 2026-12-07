use yoru::{
    raw_elements::layout::{GridLayout, Padding},
    utils::{Corners, Size},
};

#[test]
fn sizes_resolve_against_the_parent() {
    assert_eq!(Size::Px(30.0).resolve(200.0, 50.0), 30.0);
    assert_eq!(Size::Fill.resolve(200.0, 50.0), 200.0);
    assert_eq!(Size::Auto.resolve(200.0, 50.0), 50.0);
    assert_eq!(Size::Percent(25.0).resolve(200.0, 50.0), 50.0);
    assert_eq!(Size::Percent(-10.0).resolve(200.0, 50.0), 0.0);
}

#[test]
fn corners_go_clockwise_from_the_top_left() {
    let corners = Corners::new(1.0, 2.0, 3.0, 4.0);
    assert_eq!(corners.top_left, 1.0);
    assert_eq!(corners.top_right, 2.0);
    assert_eq!(corners.bottom_right, 3.0);
    assert_eq!(corners.bottom_left, 4.0);
    assert_eq!(Corners::from(5.0), Corners::all(5.0));
}

#[test]
fn grid_columns_leave_room_for_padding() {
    let grid = GridLayout::new(Size::Fill, Size::Auto)
        .min_cell(100.0)
        .gap(10.0);
    assert_eq!(grid.columns_for(320.0), 3);
    assert_eq!(grid.padding(Padding::all(20.0)).columns_for(320.0), 2);
}
