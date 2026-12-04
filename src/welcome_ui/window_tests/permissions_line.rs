//! The line at the end of the body that says what macOS may ask for later and is the way to the page that has each of the four (`permissions_words`, `permissions_line`): it names what
//! that page lists, in its order, a press on it asks the window to open the page and leaves the card where it is, and a window without the room for one more line has none. Over the facts of
//! the card's own tests: nothing of this Mac is asked and no program is started.

use super::*;

/// A window with the room for the line: the first window of the app is 760 high.
const ROOMY: (f32, f32) = (900.0, 760.0);

#[gpui_kit::test]
fn the_line_names_what_the_page_lists_in_its_order_and_says_where_they_are_told(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], None, ROOMY);
    assert!(is_drawn(cx, handle, "welcome-permissions"), "{:?}", drawn(cx, handle));
    let said = describe(cx, &view);
    let line = said.lines().find_map(|line| line.strip_prefix("  permissions: ")).unwrap_or_else(|| panic!("no line about what macOS may ask for: {said}"));
    let (names, page) = crate::settings_ui::permission_words().expect("a Mac has the page");
    assert_eq!(names.len(), 4, "the page lists four: {names:?}");
    let at: Vec<usize> = names.iter().map(|name| line.find(name).unwrap_or_else(|| panic!("{name} is not in the line: {line}"))).collect();
    assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "the names come in the page's own order: {line}");
    assert!(line.contains(page), "the line says which page tells more: {line}");
}

#[gpui_kit::test]
fn a_press_on_the_line_asks_the_window_for_the_page_and_the_card_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], None, ROOMY);
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-permissions");
    assert_eq!(*heard.borrow(), [Heard::Permissions], "the page is asked for; nothing is continued, skipped or closed");
    assert!(is_drawn(cx, handle, "welcome-next") && is_drawn(cx, handle, "welcome-close"), "the card is still there");
}

#[gpui_kit::test]
fn a_window_without_the_room_for_one_more_line_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], None, LOW);
    assert!(!is_drawn(cx, handle, "welcome-permissions"), "{:?}", drawn(cx, handle));
    assert!(!describe(cx, &view).contains("  permissions:"), "{}", describe(cx, &view));
}
