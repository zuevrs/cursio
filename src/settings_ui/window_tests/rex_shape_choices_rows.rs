//! The Settings side of three of his A1046 choices (`pack_rex_shape_choices_1121`): the third word `Hidden` of the row `Tab list` (A1046b), the switch `Resize the window with the tab list` (A1046a, key
//! `window_follows_list`, off until the file says it is on) and the switch `Only online` of the Computers page (A1046c, key `computers_only_online`, off until the file says it is on, drawn once there is a
//! computer in the list). What the window does with each is pinned beside the window (`workspace/tabs_hidden_tests.rs`, `workspace/sidebar_width_tests.rs`, `workspace/sidebar_only_online_tests.rs`); here the
//! page draws them where they belong and a press picks the key.

use super::cursor_rows::into_view;
use super::*;
use crate::config::{TabsHide, TabsPlace};

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// The third word of the row: its choice is drawn beside the other two, a press on it writes `hidden` and nothing else, and the line for a script reads the word back.
#[gpui_kit::test]
fn a_press_on_hidden_writes_its_word_and_the_line_for_a_script_reads_it_back(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "tabs-hide-hidden");
    for name in ["tabs-hide-always", "tabs-hide-on-hover", "tabs-hide-hidden"] {
        assert!(boxes.has(name), "{name} is a choice of the row Tab list; what is: {:?}", boxes.0.keys().filter(|name| name.starts_with("tabs-hide-")).collect::<Vec<_>>());
    }
    // The choices stand in the order the words are said, the new word last, as the enum has it.
    let (always, on_hover, hidden) = (boxes.at("tabs-hide-always"), boxes.at("tabs-hide-on-hover"), boxes.at("tabs-hide-hidden"));
    assert!(always.x < on_hover.x && on_hover.x < hidden.x, "Always, On hover, Hidden from the left: {always:?} {on_hover:?} {hidden:?}");
    click(cx, handle, "tabs-hide-hidden");
    assert_eq!(*picked.borrow(), [Pick::TabsHide(TabsHide::Hidden)], "a press on `Hidden` writes `hidden`, and nothing else");
    let written = crate::config_edit::apply("", &picked.borrow()[0].changes()).unwrap();
    assert!(written.contains("tabs_hide = \"hidden\""), "{written}");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let hidden_now = Config::parse("tabs = \"vertical\"\ntabs_hide = \"hidden\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &hidden_now);
    assert!(said(cx, &view).contains("tabs hide: hidden\n"), "the line for a script reads the third word back: {}", said(cx, &view));
}

/// The sentence under the row for `Hidden`: the pointer brings nothing then, so it says how the tabs come back (the command of the palette, and at the list the key that walks the areas), in the page's own words;
/// the other two choices have a sentence of their own (his A1212c): the three are one pattern at every place, what the tabs do and what their button or pin does.
#[gpui_kit::test]
fn the_sentence_for_hidden_says_how_the_tabs_come_back_and_the_other_two_have_their_own(cx: &mut TestAppContext) {
    use super::super::terminal_page::{always_words, hidden_words, on_hover_words, tab_list_sentence};
    let _ = cx;
    for place in [TabsPlace::Left, TabsPlace::Right, TabsPlace::Top, TabsPlace::Bottom] {
        let sentence = hidden_words(place);
        assert!(sentence.contains("Reveal the tabs"), "the line names the command of the palette that brings the tabs back, at every place: {sentence:?}");
        assert_eq!(tab_list_sentence(place, TabsHide::Hidden), sentence, "the row says it while the choice is `Hidden`");
        // MENDED to the new fact (his A1212c, rule 8): `Always` and `On hover` had the one sentence of the row (`tab_list_words`); each choice says what it does at the place the tabs stand now, and the twelve are
        // short lines with no full stop that are all different.
        assert_eq!(tab_list_sentence(place, TabsHide::Never), always_words(place), "`Always` has its own sentence");
        assert_eq!(tab_list_sentence(place, TabsHide::Auto), on_hover_words(place), "`On hover` has its own");
        let three = [always_words(place).to_string(), on_hover_words(place).to_string(), sentence];
        for line in &three {
            assert!(!line.ends_with('.'), "the page's sentences have no full stop: {line:?}");
            assert!(line.chars().count() <= 72, "a sentence that does not wrap in the page: {line:?}");
        }
        assert!(three[0] != three[1] && three[1] != three[2] && three[0] != three[2], "and each choice says another thing at {place:?}: {three:?}");
    }
}

/// The switch of the window's width: its row stands right after `Tab list`, it is off until the file says it is on, and a press picks the other end of the key. Mended to the new fact (his A1163d, rule 8): the row
/// `Bar when the list is away` that stood after it is gone, so the assertion that it comes after is out.
#[gpui_kit::test]
fn the_switch_of_the_windows_width_stands_after_the_tab_list_row_is_off_until_the_file_says_it_is_on_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "window-follows-list");
    assert!(boxes.has("settings-row-resize-the-window-with-the-tab-list"), "the row is named for the scripts: {:?}", boxes.0.keys().filter(|name| name.starts_with("settings-row-")).collect::<Vec<_>>());
    let (list, follows) = (boxes.at("settings-row-tab-list"), boxes.at("settings-row-resize-the-window-with-the-tab-list"));
    assert!(follows.y > list.bottom() - 1.0, "the row is under Tab list: {list:?} {follows:?}");
    // The file says nothing: the window keeps its width, so a press turns it on.
    click(cx, handle, "window-follows-list");
    assert_eq!(*picked.borrow(), [Pick::WindowFollowsList(true)]);
    let written = crate::config_edit::apply("", &picked.borrow()[0].changes()).unwrap();
    assert!(written.contains("window_follows_list = true"), "{written}");
    drop(_guard);
    // The file says it is on: a press turns it off.
    let on = Config::parse("tabs = \"vertical\"\nwindow_follows_list = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &on);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "window-follows-list");
    click(cx, handle, "window-follows-list");
    assert_eq!(*picked.borrow(), [Pick::WindowFollowsList(false)]);
}

/// The switch `Only online`: the page has it once there is a computer in the list (a page with none is as short as it was, `page_fits.rs`), the search has it under the same condition (`perf.rs` holds the two to each
/// other), it is off until the file says it is on, and a press picks the other end of the key.
#[gpui_kit::test]
fn the_computers_page_has_the_switch_only_online_once_there_is_a_computer_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("computers-only-online"), "with no computer in the list the page has no switch of it: {:?}", boxes.0.keys().filter(|name| name.contains("online")).collect::<Vec<_>>());
    let titles: Vec<&str> = cx.update(|cx| view.read(cx).searchable_of(Page::Computers)).into_iter().map(|(title, ..)| title).collect();
    assert!(!titles.contains(&"Only online"), "and the search does not find a row that is not drawn: {titles:?}");
    drop(_guard);

    let config = Config { machines: vec![machine("studio", "me@studio")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "computers-only-online");
    assert!(boxes.has("settings-row-only-online"), "the row is named for the scripts: {:?}", boxes.0.keys().filter(|name| name.starts_with("settings-row-")).collect::<Vec<_>>());
    let titles: Vec<&str> = cx.update(|cx| view.read(cx).searchable_of(Page::Computers)).into_iter().map(|(title, ..)| title).collect();
    // Mended to the NEW fact (the pack settings a, second part: the card `SSH agent`): the page ends with the block `SSH agent` under the switch, so the search has `Only online` and then `SSH agent`.
    assert_eq!(titles.iter().rev().take(2).copied().collect::<Vec<_>>(), ["SSH agent", "Only online"], "the search has the switch where the page has it, and the SSH agent card after it: {titles:?}");
    // The file says nothing: every computer is listed, so a press turns the switch on.
    click(cx, handle, "computers-only-online");
    assert_eq!(*picked.borrow(), [Pick::ComputersOnlyOnline(true)]);
    let written = crate::config_edit::apply("", &picked.borrow()[0].changes()).unwrap();
    assert!(written.contains("computers_only_online = true"), "{written}");
    drop(_guard);
    // The file says it is on: a press turns it off.
    let on = Config { machines: vec![machine("studio", "me@studio")], computers_only_online: true, ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &on);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "computers-only-online");
    click(cx, handle, "computers-only-online");
    assert_eq!(*picked.borrow(), [Pick::ComputersOnlyOnline(false)]);
}
