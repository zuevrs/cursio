//! The short list of keys that came along (t4 of `build103_rex_p3a_moving_in_keys_and_agent`): up to five of the person's own keys, each beside the command it
//! runs in Cursio, on this card only, and nothing at all for a person who moved no key. It is a list, not a control.

use super::*;
use crate::keymap::keys_apply::Moved;
use crate::welcome_ui::moved_keys::{NOTE, TITLE};

fn key(theirs: &str, command: &str, glyphs: &str) -> Moved {
    Moved { theirs: theirs.to_string(), command: command.to_string(), glyphs: glyphs.to_string() }
}

fn some(count: usize) -> Vec<Moved> {
    (0..count).map(|ix| key(&format!("C-a {ix}"), &format!("Command {ix}"), &format!("\u{2303}A {ix}"))).collect()
}

fn give(cx: &mut TestAppContext, view: &Entity<WelcomeView>, moved: Vec<Moved>) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_moved(moved, cx)));
}

fn rows_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    drawn(cx, handle).into_iter().filter(|name| name.starts_with("welcome-key-")).collect()
}

#[gpui_kit::test]
fn a_person_who_moved_no_key_sees_nothing_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], None, WIDE);
    assert!(!is_drawn(cx, handle, "welcome-keys"));
    assert!(rows_drawn(cx, handle).is_empty());
    let said = describe(cx, &view);
    assert!(!said.contains("keys:") && !said.contains(TITLE), "{said}");
    // A list that is given and taken away again leaves the card as it was.
    give(cx, &view, some(2));
    assert!(is_drawn(cx, handle, "welcome-keys"));
    give(cx, &view, Vec::new());
    assert!(!is_drawn(cx, handle, "welcome-keys"));
}

#[gpui_kit::test]
fn one_key_is_listed_beside_its_command_and_the_card_says_where_the_rest_are(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], None, WIDE);
    give(cx, &view, vec![key("C-a c", "New tab", "\u{2303}A C")]);
    assert!(is_drawn(cx, handle, "welcome-keys"));
    assert_eq!(rows_drawn(cx, handle), ["welcome-key-0"]);
    let said = describe(cx, &view);
    assert!(said.contains(&format!("  keys: {}\n", TITLE)), "{said}");
    assert!(said.contains("    C-a c -> New tab (\u{2303}A C)\n"), "{said}");
    assert!(said.contains(&format!("    {}\n", NOTE)), "{said}");
    assert_eq!(NOTE, "The rest are in Settings, Keyboard.");
    assert_eq!(TITLE, "Keys you brought along");
}

#[gpui_kit::test]
fn five_are_listed_and_a_sixth_is_never_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], None, WIDE);
    give(cx, &view, some(9));
    assert_eq!(rows_drawn(cx, handle), ["welcome-key-0", "welcome-key-1", "welcome-key-2", "welcome-key-3", "welcome-key-4"]);
    let said = describe(cx, &view);
    assert_eq!(said.matches(" -> Command ").count(), 5, "{said}");
    assert!(!said.contains("Command 5"), "{said}");
}

#[gpui_kit::test]
fn the_rows_stand_in_the_order_given_one_under_the_other_inside_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], None, WIDE);
    give(cx, &view, some(5));
    let spots = spots(cx, handle);
    let list = spots["welcome-keys"];
    let mut top = f32::MIN;
    for ix in 0..5 {
        let [x, y, w, h] = spots[&format!("welcome-key-{ix}")];
        assert!(y > top, "row {ix} is under the one before it");
        top = y + h - 0.5;
        assert!(x >= list[0] - 0.5 && x + w <= list[0] + list[2] + 0.5, "row {ix} is inside the list: {x} {w} in {list:?}");
    }
    assert!(list[1] + list[3] + 0.5 >= top, "the list holds its rows");
}

#[gpui_kit::test]
fn a_long_word_of_their_file_stays_inside_its_row_and_the_list_in_a_low_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], None, LOW);
    let long = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} \u{05D0}\u{05D1}\u{05D2}-\u{05D3} ctrl+alt+shift+super+hyper+meta+f12 and then some more words".to_string();
    give(cx, &view, vec![key(&long, "New tab", "\u{2303}\u{2325}\u{21E7}F12"), key("C-a x", "A command with a rather long name that does not fit a line", "\u{2318}\u{21E7}\u{2325}\u{2303}F12")]);
    bring_into_view(cx, handle, &view, "welcome-keys");
    let spots = spots(cx, handle);
    let list = spots["welcome-keys"];
    for name in ["welcome-key-0", "welcome-key-1"] {
        let [x, _, w, _] = spots[name];
        assert!(x + w <= list[0] + list[2] + 0.5, "{name} stays inside the list: {:?} in {list:?}", spots[name]);
    }
}

#[gpui_kit::test]
fn the_list_follows_the_theme_and_is_not_a_control(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], None, WIDE);
    give(cx, &view, some(2));
    let (heard, _listening) = listen(cx, &view);
    cx.update(|cx| view.update(cx, |view, cx| view.set_theme(Theme::new(Appearance::Light), cx)));
    assert!(is_drawn(cx, handle, "welcome-keys"));
    // A press on a row asks nothing of the window and changes nothing of the card.
    let before = describe(cx, &view);
    press_where_it_is(cx, handle, "welcome-key-1", 1);
    assert_eq!(describe(cx, &view), before);
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
}

#[gpui_kit::test]
fn the_list_is_there_with_no_agent_ready_and_while_the_agents_are_still_asked_it_waits(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, none_found(), None, WIDE);
    give(cx, &view, some(1));
    assert!(is_drawn(cx, handle, "welcome-keys"), "the keys do not depend on an agent");
    cx.update(|cx| view.update(cx, |view, cx| {
        view.asking = true;
        cx.notify();
    }));
    assert!(!is_drawn(cx, handle, "welcome-keys"), "nothing of the card but the marks and the look is shown while the programs are asked");
    cx.update(|cx| view.update(cx, |view, cx| view.heard(Found::Done, cx)));
    assert!(is_drawn(cx, handle, "welcome-keys"));
}
