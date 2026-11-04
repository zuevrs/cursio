//! Settings, Computers: the block `Name this Mac` (`build132_rex_small_parity` t2, b649; the key `this_mac_name`): a field, `Use` and `Reset`, and one line
//! that says what this Mac is called now. What is typed is written trimmed and empty is `This Mac`; Return in the field is `Use`; the page's own line for
//! this Mac takes the name while its probe names stay; the computers that were added keep theirs.

use super::keyboard_page::touch;
use super::*;

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_this_mac_name(text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn line(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).this_mac_name_words())
}

fn is_set(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    let config = Config { this_mac_name: name.to_string(), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_block_is_on_the_computers_page_with_a_field_and_two_buttons_and_says_this_mac_while_it_is_empty(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    touch(cx, handle, &view, "this-mac-name-field");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("this-mac-name-field") && boxes.has("this-mac-name-use") && boxes.has("this-mac-name-clear"));
    let (field, used, reset) = (boxes.at("this-mac-name-field"), boxes.at("this-mac-name-use"), boxes.at("this-mac-name-clear"));
    assert!(field.x < used.x && used.x < reset.x && same(field.y, used.y) && same(used.y, reset.y), "the field, then Use, then Reset, on one line: {field:?} {used:?} {reset:?}");
    assert!(boxes.at("machine-row-this-mac").y < field.y, "the block is under the list of the computers: nothing above it moves");
    assert_eq!(line(cx, &view), "Empty: it is called This Mac.");
    assert!(said(cx, &view).contains("this mac name: \"\" (shown as This Mac)"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn use_picks_what_was_typed_trimmed_and_return_in_the_field_does_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    let (picks, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, "  Studio  ");
    touch(cx, handle, &view, "this-mac-name-use");
    assert_eq!(*picks.borrow(), [Pick::ThisMacName("Studio".to_string())]);
    // Return, with the keyboard in the field.
    type_in(cx, handle, &view, "Mac mini");
    touch(cx, handle, &view, "this-mac-name-field");
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(picks.borrow().last(), Some(&Pick::ThisMacName("Mac mini".to_string())));
    assert_eq!(picks.borrow().len(), 2);
    // Only spaces is no name: the text is empty once trimmed.
    type_in(cx, handle, &view, "     ");
    touch(cx, handle, &view, "this-mac-name-use");
    assert_eq!(picks.borrow().last(), Some(&Pick::ThisMacName(String::new())));
}

#[gpui_kit::test]
fn reset_puts_this_mac_back_and_empties_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config { this_mac_name: "Studio".to_string(), ..Config::default() });
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "this-mac-name-clear");
    assert_eq!(*picks.borrow(), [Pick::ThisMacName(String::new())]);
    let typed = cx.update(|cx| view.read(cx).this_mac_name.read(cx).text().to_string());
    assert_eq!(typed, "", "the field is empty");
}

#[gpui_kit::test]
fn the_field_starts_with_what_the_file_says(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Computers, &Config { this_mac_name: "Studio".to_string(), ..Config::default() });
    let typed = cx.update(|cx| view.read(cx).this_mac_name.read(cx).text().to_string());
    assert_eq!(typed, "Studio");
}

#[gpui_kit::test]
fn the_line_says_what_this_mac_is_called_as_the_list_shows_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    is_set(cx, handle, &view, "Studio");
    assert_eq!(line(cx, &view), "It is called Studio.");
    is_set(cx, handle, &view, "   ");
    assert_eq!(line(cx, &view), "Empty: it is called This Mac.");
    // A very long name is cut as the list cuts it, and the line stays one short line.
    is_set(cx, handle, &view, &"n".repeat(3000));
    let shown = line(cx, &view);
    assert!(shown.chars().count() < 80 && shown.ends_with('.'), "{shown}");
}

#[gpui_kit::test]
fn the_pages_own_line_for_this_mac_takes_the_name_its_probes_stay_and_a_computer_that_was_added_keeps_its_own(cx: &mut TestAppContext) {
    let config = Config {
        this_mac_name: "Studio".to_string(),
        machines: vec![config::MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false }],
        ..Config::default()
    };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    let boxes = drawn(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).this_mac_shown()), "Studio", "the line of this Mac is drawn with its name");
    assert!(boxes.has("machine-row-this-mac"), "a script finds the line by the name it had: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let told = said(cx, &view);
    assert!(told.contains("meters This Mac (computer-meters-this-mac)"), "the meter line keeps its probe: {told}");
    assert!(told.contains("meters devbox (computer-meters-devbox)"), "the computer that was added is there under its own name: {told}");
    assert!(told.contains("this mac name: \"Studio\" (shown as Studio)"), "{told}");
}

#[gpui_kit::test]
fn the_block_can_be_found_by_the_search(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["name this mac", "rename", "computer called", "mac mini"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Computers && *title == "Name this Mac"), "{query:?}: {found:?}");
    }
}
