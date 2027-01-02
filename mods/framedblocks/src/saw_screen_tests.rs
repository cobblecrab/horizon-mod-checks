use super::*;

#[test]
fn the_bar_goes_from_the_first_row_to_the_last() {
    let mut list = List::new(217);
    assert_eq!((list.hidden_rows(), list.scrolls()), (22, true));
    list.drag(-50.0);
    assert_eq!((list.scroll, list.first), (0.0, 0));
    list.drag(500.0);
    assert_eq!((list.scroll, list.first), (1.0, 176));
    // One step of the wheel is one row.
    list.wheel(1.0);
    assert_eq!(list.first, 168);
    assert_eq!(list.shown().count(), 48);
    list.wheel(-1.0);
    assert_eq!(list.shown().count(), 41);
}

#[test]
fn a_short_list_stays_where_it_is() {
    let mut list = List::new(48);
    list.wheel(-1.0);
    assert_eq!((list.scroll, list.first, list.scrolls()), (0.0, 0, false));
}

#[test]
fn what_is_chosen_comes_into_view() {
    let mut list = List::new(217);
    list.show(Some(47));
    assert_eq!(list.first, 0);
    list.show(Some(100));
    // Row 12, two rows down.
    assert_eq!(list.first, 80);
    list.find(vec![3, 100, 150], 100);
    assert_eq!((list.first, list.found.len()), (0, 3));
    list.find((0..217).collect(), 216);
    assert_eq!(list.first, 176);
    list.find(vec![5], 216);
    assert_eq!((list.first, list.scroll), (0, 0.0));
}

#[test]
fn a_recipe_is_where_it_is_drawn() {
    let mut list = List::new(217);
    list.drag(500.0);
    assert_eq!(list.under([48.0, 22.0]), Some(176));
    assert_eq!(list.under([48.0 + 17.9, 22.0]), Some(176));
    assert_eq!(list.under([48.0 + 18.0, 22.0 + 18.0]), Some(185));
    assert_eq!(list.under([47.9, 22.0]), None);
    // The last row has only one.
    assert_eq!(list.under([49.0, 22.0 + 91.0]), Some(216));
    assert_eq!(list.under([70.0, 22.0 + 91.0]), None);
}

#[test]
fn a_buttons_tooltip_stays_off_it() {
    // The camo button of the saw in a window of 427 by 240: below it there's no room for two lines.
    let button = [87 + 19, 3 + 113, 18, 18];
    assert_eq!(beside([427, 240], button, [115, 125], [130, 20]), [127, 128 + 8]);
    // Close to the bottom it goes over the button, and close to the right side left of the mouse.
    assert_eq!(beside([427, 240], [380, 200, 18, 18], [390, 209], [130, 20]), [390 - 12 - 130, 212 - 26 - 12]);
}
