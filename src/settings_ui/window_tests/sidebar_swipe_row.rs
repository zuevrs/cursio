//! The row `Sidebar swipe` on the Appearance page (`sidebar_swipe`, build118 t4): three choices (Off, Option, Always) that write the word of the file and
//! nothing else, the sentence under the title that says what the gesture does, and says instead that it does nothing while the tabs are along the top, the
//! line `describe` gives a script, the place of the row (after Tab details, in the group of the tabs) and a search that finds it by the words a person has.
//! Since fix434 the row also says, under its sentence and while the swipe is heard, what the last gesture came to (the readout, `swipe_heard_words`), and the
//! page looks at it twice a second only while it is on the screen.

use super::cursor_rows::into_view;
use super::*;
use crate::config::SidebarSwipe;
use crate::workspace::sidebar_swipe::{Heard, Verdict, forget_heard, hear_for_test};

#[gpui_kit::test]
fn the_appearance_page_has_a_row_for_the_swipe_and_a_press_on_a_choice_writes_that_word(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("sidebar swipe: off"), "it is off until it is turned on: {line}");
    let boxes = drawn(cx, handle);
    for name in ["sidebar-swipe-off", "sidebar-swipe-option", "sidebar-swipe-always", "settings-row-sidebar-swipe"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("swipe")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "sidebar-swipe-always");
    click(cx, handle, "sidebar-swipe-always");
    into_view(cx, handle, &view, "sidebar-swipe-option");
    click(cx, handle, "sidebar-swipe-option");
    assert_eq!(
        *picked.borrow(),
        [Pick::SidebarSwipe(SidebarSwipe::Always), Pick::SidebarSwipe(SidebarSwipe::WithOption)],
        "a press on a choice writes the word of that choice, and nothing else"
    );
}

#[gpui_kit::test]
fn the_line_for_a_script_says_the_word_and_that_there_is_no_list_with_the_tabs_along_the_top(cx: &mut TestAppContext) {
    let always = Config::parse("tabs = \"vertical\"\nsidebar_swipe = \"always\"\n").unwrap();
    let (guard, _handle, view) = settings_window(cx, Page::Appearance, &always);
    let line = said(cx, &view);
    assert!(line.contains("sidebar swipe: always\n"), "{line}");
    drop(guard);
    let top = Config::parse("tabs = \"horizontal\"\nsidebar_swipe = \"option\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &top);
    let line = said(cx, &view);
    assert!(line.contains("sidebar swipe: option (the tabs are along the top: no list to swipe)"), "{line}");
}

#[gpui_kit::test]
fn the_row_stands_right_after_tab_details_in_the_group_of_the_tabs(cx: &mut TestAppContext) {
    // Mended to the new fact (build242, item 3): `New tab opens` (build115), which stood between Tab details and the gesture of the list (build118), is a row
    // of General now, so the gesture follows Tab details with nothing between.
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let boxes = into_view(cx, handle, &view, "sidebar-swipe-always");
    assert!(!boxes.has("settings-row-new-tab-opens"), "New tab opens is a row of General, not of this page");
    let (details, swipe) = (boxes.at("settings-row-tab-details"), boxes.at("settings-row-sidebar-swipe"));
    // `settings-row-*` is the title of a row (one line in a row that is taller), so the titles of two rows that follow one another are a row apart.
    assert!(swipe.y > details.bottom() - 1.0, "the row is under Tab details: {details:?} {swipe:?}");
    assert!(swipe.y - details.y < 80.0, "and the next row of the group, with nothing between: {details:?} {swipe:?}");
}

#[gpui_kit::test]
fn the_sentence_says_what_the_fingers_do_and_that_a_wheel_does_nothing_and_changes_with_the_layout(cx: &mut TestAppContext) {
    use super::super::terminal_page::{sidebar_swipe_words, sidebar_swipe_words_for};
    use crate::config::TabsSide::{Left, Right};
    let _ = cx;
    let (with_list, without) = (sidebar_swipe_words(true), sidebar_swipe_words(false));
    // Mended to the new fact (fix434): the row was one short line, `Swipe from the left edge ...`, that did not say how many fingers, on what, or that a mouse wheel does nothing (A914f:
    // "I did not understand whether the sidebar swipe works"); it is two sentences now, so they wrap in the page and the 72 letters of one line are asked of the horizontal sentence only.
    // The page's rule of no full stop at the end stays.
    assert_eq!(
        with_list,
        "Two fingers on the trackpad: swipe right with the pointer at the left edge to show the list, left over the list to hide it. A mouse wheel does nothing"
    );
    assert_eq!(
        sidebar_swipe_words_for(true, Right, SidebarSwipe::Always),
        "Two fingers on the trackpad: swipe left with the pointer at the right edge to show the list, right over the list to hide it. A mouse wheel does nothing",
        "a list at the right is shown by the fingers going the other way, and the sentence says so"
    );
    assert_eq!(sidebar_swipe_words_for(true, Left, SidebarSwipe::Off), with_list, "Off says what the swipe does when it is on, as the two choices that are on do");
    // Option says the key is held, in the word of the system for it (`Option` on a Mac, `Alt` on a PC).
    let key = crate::os_words::alt_key();
    assert_eq!(
        sidebar_swipe_words_for(true, Left, SidebarSwipe::WithOption),
        format!("Two fingers on the trackpad while {key} is held: swipe right with the pointer at the left edge to show the list, left over the list to hide it. A mouse wheel does nothing")
    );
    assert!(sidebar_swipe_words_for(true, Right, SidebarSwipe::WithOption).contains(&format!("while {key} is held: swipe left with the pointer at the right edge")));
    for sentence in [with_list.as_str(), without.as_str()] {
        assert!(!sentence.ends_with('.'), "the page's sentences have no full stop: {sentence:?}");
    }
    assert!(without.chars().count() <= 72, "a sentence that does not wrap in the page: {without:?}");
    assert!(without.contains("Horizontal") && without.contains("no list"), "the row says why it does nothing: {without:?}");
    assert_ne!(with_list, without);
}

/// The readout's words for every thing that can become of a gesture, and for none heard yet: the lines the owner asked for and the ones that follow them.
#[gpui_kit::test]
fn the_readout_says_when_how_far_where_and_what_became_of_the_last_gesture(cx: &mut TestAppContext) {
    use super::super::terminal_page::swipe_heard_words;
    use crate::config::TabsSide::{Left, Right};
    use crate::sidebar::swipe::EDGE;
    use std::time::Duration;
    let _ = cx;
    let at = std::time::Instant::now();
    let gesture = |verdict, along: f32, from: f32, shown: bool, within: f32| Heard { at, verdict, along, from, shown, within };
    let said = |heard: Heard, secs: u64, side, mode| swipe_heard_words(Some(heard), at + Duration::from_secs(secs), side, mode);
    let always = SidebarSwipe::Always;
    let key = crate::os_words::alt_key();

    assert_eq!(said(gesture(Verdict::Shown, 84.0, 12.0, false, EDGE), 2, Left, always), "Heard 2s ago: 84 pt to the right at 12 pt from the edge: the list was shown");
    assert_eq!(said(gesture(Verdict::PutAway, -90.0, 120.0, true, 260.0), 3, Left, always), "Heard 3s ago: 90 pt to the left at 120 pt from the edge: the list was put away");
    assert_eq!(said(gesture(Verdict::TooShort, 31.0, 6.0, false, EDGE), 5, Left, always), "Heard 5s ago: 31 pt, too short (60 needed)");
    assert_eq!(
        said(gesture(Verdict::FarFromEdge, 90.0, 340.0, false, EDGE), 5, Left, always),
        "Heard 5s ago: the pointer was 340 pt from the edge, and a swipe must begin within 28 pt of it"
    );
    assert_eq!(said(gesture(Verdict::NotLevel, 80.0, 6.0, false, EDGE), 5, Left, always), "Heard 5s ago: 80 pt, but too much up or down: keep the fingers level");
    assert_eq!(
        said(gesture(Verdict::WrongWay, -90.0, 6.0, false, EDGE), 5, Left, always),
        "Heard 5s ago: 90 pt to the left, the wrong way: swipe to the right to show the list"
    );
    assert_eq!(
        said(gesture(Verdict::WrongWay, 90.0, 120.0, true, 260.0), 5, Left, always),
        "Heard 5s ago: 90 pt to the right, the wrong way: swipe to the left to put the list away"
    );
    // A list at the right is a mirror: it is shown by the fingers going left, and the line says the way the fingers had to go.
    assert_eq!(
        said(gesture(Verdict::WrongWay, 90.0, 6.0, false, EDGE), 5, Right, always),
        "Heard 5s ago: 90 pt to the right, the wrong way: swipe to the left to show the list"
    );
    assert_eq!(said(gesture(Verdict::NoOption, 90.0, 6.0, false, EDGE), 5, Left, SidebarSwipe::WithOption), format!("Heard 5s ago: 90 pt, but {key} was not held"));
    assert_eq!(
        said(gesture(Verdict::InTheWay, 90.0, 6.0, false, EDGE), 5, Left, always),
        "Heard 5s ago: 90 pt, but a sheet, a menu or a program that has the mouse was in the way"
    );
    assert_eq!(said(gesture(Verdict::TooNarrow, 90.0, 6.0, false, 0.0), 5, Left, always), "Heard 5s ago: 90 pt, but the window is too narrow for the list");
    assert_eq!(said(gesture(Verdict::Wheel, 0.0, 6.0, false, EDGE), 5, Left, always), "Heard 5s ago: a mouse wheel, which never swipes");

    // How long ago: the window's own ladder (`elapsed`), and a gesture that is just over is `just now`.
    let shown = gesture(Verdict::Shown, 84.0, 12.0, false, EDGE);
    for (secs, age) in [(0, "just now"), (1, "1s ago"), (59, "59s ago"), (60, "1m ago"), (3_600, "1h ago")] {
        assert!(said(shown, secs, Left, always).starts_with(&format!("Heard {age}: ")), "{secs} s: {}", said(shown, secs, Left, always));
    }
    // With none heard yet it says where to put the pointer, at the edge the list stands at and with the key the choice asks for.
    assert_eq!(swipe_heard_words(None, at, Left, always), "No swipe heard yet: put the pointer at the left edge and swipe with two fingers");
    assert_eq!(swipe_heard_words(None, at, Right, always), "No swipe heard yet: put the pointer at the right edge and swipe with two fingers");
    assert_eq!(
        swipe_heard_words(None, at, Left, SidebarSwipe::WithOption),
        format!("No swipe heard yet: hold {key}, put the pointer at the left edge and swipe with two fingers")
    );
}

/// The row's second line is there only where a gesture is heard: the swipe is on and the tabs are in the list. The dump a script reads has it as one line.
#[gpui_kit::test]
fn the_row_has_the_readout_only_while_the_swipe_is_on_and_the_tabs_are_in_the_list(cx: &mut TestAppContext) {
    for (file, heard) in [
        ("tabs = \"vertical\"\nsidebar_swipe = \"always\"\n", true),
        ("tabs = \"vertical\"\nsidebar_swipe = \"option\"\n", true),
        ("tabs = \"vertical\"\nsidebar_swipe = \"off\"\n", false),
        ("tabs = \"horizontal\"\nsidebar_swipe = \"always\"\n", false),
    ] {
        let config = Config::parse(file).unwrap();
        // One window at a time: the lock of the first is let go before the second is opened. The record outlives a window, so each says it has heard nothing first.
        let (guard, _handle, view) = settings_window(cx, Page::Appearance, &config);
        forget_heard();
        let line = said(cx, &view);
        assert_eq!(line.contains("sidebar swipe heard: "), heard, "{file:?}: {line}");
        if heard {
            // With Option the line also says to hold the key (`swipe_heard_words` pins both), so the two ends are read and not the whole.
            assert!(line.contains("sidebar swipe heard: No swipe heard yet: "), "with none heard it says so: {line}");
            assert!(line.contains("put the pointer at the left edge and swipe with two fingers"), "and where to begin: {line}");
        }
        drop(guard);
    }
}

/// A gesture that the window beside this one heard comes into the line by the page's own timer, while the page is on the screen and not otherwise.
#[gpui_kit::test]
fn the_page_looks_at_the_readout_twice_a_second_only_while_it_is_on_the_screen(cx: &mut TestAppContext) {
    use crate::sidebar::swipe::EDGE;
    use std::time::Duration;
    let config = Config::parse("tabs = \"vertical\"\nsidebar_swipe = \"always\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    // The motion clock stands still until a test moves it, so that the age in the line is the one the test says.
    let _clock = crate::widgets::step_clock_in_test();
    forget_heard();
    let (armed, seen) = (|cx: &mut TestAppContext| cx.update(|cx| view.read(cx).swipe_tick.is_some()), |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).swipe_seen.clone()));
    drawn(cx, handle);
    assert!(armed(cx), "the readout is on the screen, so the page looks at it");
    // A task that was only spawned has not run: let it begin, so that its timer is set before the clock is moved past it.
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    assert!(armed(cx), "and goes on looking");
    assert!(seen(cx).starts_with("No swipe heard yet"), "{}", seen(cx));
    // A gesture is heard: the next look draws it, with no press and no frame asked by anything else.
    hear_for_test(Heard { at: crate::widgets::now(), verdict: Verdict::Shown, along: 84.0, from: 12.0, shown: false, within: EDGE });
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    assert_eq!(seen(cx), "Heard just now: 84 pt to the right at 12 pt from the edge: the list was shown");
    // Its age moves a second at a time.
    crate::widgets::advance_clock(Duration::from_secs(3));
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    assert_eq!(seen(cx), "Heard 3s ago: 84 pt to the right at 12 pt from the edge: the list was shown");
    // A search over the page takes the row away, and the timer ends by itself at its next look.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_search("density", window, cx))).expect("the window is open");
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    assert!(!armed(cx), "a search is over the page: nothing is looked at");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.search.update(cx, |field, cx| field.clear(window, cx)))).expect("the window is open");
    drawn(cx, handle);
    assert!(armed(cx), "the search is gone and the row is back, so the page looks again");
    // Another page, and the same.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Terminal, window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(!armed(cx), "the readout is not on the screen: no timer");
    // The swipe turned off in the file: the page that is back on the screen has no readout and so no timer.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.go(Page::Appearance, window, cx);
            view.config.sidebar_swipe = SidebarSwipe::Off;
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    assert!(!armed(cx), "with the swipe off there is nothing to listen to");
}

#[gpui_kit::test]
fn a_search_for_the_gesture_finds_the_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["sidebar swipe", "two fingers", "trackpad", "gesture", "swipe"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(
            hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Sidebar swipe"),
            "searching for {query:?} finds the row on Appearance: {hits:?}"
        );
    }
}
