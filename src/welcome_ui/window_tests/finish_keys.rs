//! The line at the end of the first card that names three keys worth knowing (b5212, `finish_keys`): on a card that serves an agent, in a window with the room for it, one line of the person's own keys;
//! none on a card with a long list of agents or a list of keys that came along, and none in a window lower than the first window of the app.

use super::*;
use crate::keymap::keys_apply::Moved;

/// The first window of the app is 760 high.
const FIRST: (f32, f32) = (900.0, 760.0);

fn line_of(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> Option<String> {
    describe(cx, view).lines().find_map(|line| line.strip_prefix("  worth knowing: ")).map(str::to_string)
}

#[gpui_kit::test]
fn a_card_that_serves_an_agent_names_three_keys_of_the_persons_own_keymap_in_the_first_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], None, FIRST);
    assert!(is_drawn(cx, handle, "welcome-finish-keys"), "{:?}", drawn(cx, handle));
    let named: Vec<String> = drawn(cx, handle).into_iter().filter(|name| name.starts_with("welcome-finish-key-")).collect();
    assert_eq!(named, ["welcome-finish-key-0", "welcome-finish-key-1", "welcome-finish-key-2"]);
    let line = line_of(cx, &view).unwrap_or_else(|| panic!("no line of keys: {}", describe(cx, &view)));
    let expected: Vec<String> = WelcomeView::finish_keys_now().iter().map(|key| format!("{} {}", key.what, key.keys)).collect();
    assert_eq!(line, expected.join("; "), "the description says what is drawn, in the order it is drawn");
    assert!(line.contains(&crate::keymap::live::shown("command-palette").to_string()), "the palette's key is the one the menus show: {line}");
    assert!(is_drawn(cx, handle, "welcome-next") && is_drawn(cx, handle, "welcome-permissions"), "the choice and the line about macOS are still there");
    let at = spots(cx, handle);
    let [_, keys_y, _, _] = at["welcome-finish-keys"];
    let [_, permissions_y, _, _] = at["welcome-permissions"];
    assert!(keys_y < permissions_y, "the keys stand above the quiet line about macOS, which stays the last of the body: {keys_y} and {permissions_y}");
}

#[gpui_kit::test]
fn a_window_lower_than_the_first_window_has_no_line_of_keys(cx: &mut TestAppContext) {
    for size in [WIDE, LOW] {
        let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], None, size);
        assert!(!is_drawn(cx, handle, "welcome-finish-keys"), "{size:?}: {:?}", drawn(cx, handle));
        assert_eq!(line_of(cx, &view), None, "{size:?}");
    }
}

#[gpui_kit::test]
fn a_card_with_a_step_or_two_has_the_line_and_one_with_a_long_list_or_a_list_of_keys_that_came_along_has_none(cx: &mut TestAppContext) {
    // An agent that is here and that nothing says anything of carries a step on its own row: the line is still the end of the body.
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), row(Agent::Pi, true, None)], None, FIRST);
    assert!(is_drawn(cx, handle, "welcome-finish-keys"), "{:?}", drawn(cx, handle));
    assert!(line_of(cx, &view).is_some());
    drop(view);

    // Every agent here, and every one of them with a step: the list is too long to leave the room (`LONG_LIST`).
    let long: Vec<Row> = Agent::all().iter().copied().map(|agent| row(agent, true, None)).collect();
    assert!(long.len() >= LONG_LIST, "the list of the test is a long one");
    let (handle, view) = open_welcome_window(cx, long, None, FIRST);
    assert!(!is_drawn(cx, handle, "welcome-finish-keys"), "{:?}", drawn(cx, handle));
    assert_eq!(line_of(cx, &view), None);
    drop(view);

    let (handle, view) = open_welcome_window(cx, vec![ready(Agent::Claude)], None, FIRST);
    assert!(is_drawn(cx, handle, "welcome-finish-keys"), "the same window with a short list has it");
    let moved = vec![Moved { theirs: "C-a c".to_string(), command: "New tab".to_string(), glyphs: "\u{2303}A C".to_string() }];
    cx.update(|cx| view.update(cx, |view, cx| view.set_moved(moved, cx)));
    assert!(!is_drawn(cx, handle, "welcome-finish-keys"), "one list of keys is enough: {:?}", drawn(cx, handle));
    assert_eq!(line_of(cx, &view), None);
    cx.update(|cx| view.update(cx, |view, cx| view.set_moved(Vec::new(), cx)));
    assert!(is_drawn(cx, handle, "welcome-finish-keys"), "and it is back when that list goes");
}
