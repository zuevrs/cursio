//! The swipe under the row `Tab list` on the Appearance page: what the line that the page tells a person who swipes says (fix434) and when it stands there, and the search that finds the row by the
//! words of the swipe. MENDED to the new fact (his A980b, the form answer `tab_rows` = C): this file was the tests of the row `Sidebar swipe` (build118 t4), three choices (Off, Option, Always) that wrote the
//! key `sidebar_swipe`; the row is gone, the choice `Hidden at the edge` of the one row `Tab list` turns the swipe on whatever that key says (`workspace::sidebar_swipe_tests` pins that half, and `tab_list_row.rs`
//! pins that the page has no row for the swipe), so what is pinned here is the readout and the words. The tests of the three choices, of their `describe` line, of their place on the page and of their sentences
//! went with the row (the place and the sentence of the new one are in `tabs_hide_row.rs`).

use super::*;
use crate::workspace::sidebar_swipe::{Heard, Verdict, forget_heard, hear_for_test};

/// The readout's words for every thing that can become of a gesture: the lines the owner asked for and the ones that follow them. MENDED (his A980b): the row says nothing until a swipe was heard, so the
/// line that said `No swipe heard yet` and where to put the pointer is gone with the choice that asked for Option; `swipe_heard_words` takes the gesture and not the mode.
#[gpui_kit::test]
fn the_readout_says_when_how_far_where_and_what_became_of_the_last_gesture(cx: &mut TestAppContext) {
    use super::super::terminal_page::swipe_heard_words;
    use crate::config::TabsSide::{Left, Right};
    use crate::sidebar::swipe::EDGE;
    use std::time::Duration;
    let _ = cx;
    let at = std::time::Instant::now();
    let gesture = |verdict, along: f32, from: f32, shown: bool, within: f32| Heard { at, verdict, along, from, shown, within };
    let said = |heard: Heard, secs: u64, side| swipe_heard_words(heard, at + Duration::from_secs(secs), side);
    let key = crate::os_words::alt_key();

    assert_eq!(said(gesture(Verdict::Shown, 84.0, 12.0, false, EDGE), 2, Left), "Heard 2s ago: 84 pt to the right at 12 pt from the edge: the list was shown");
    assert_eq!(said(gesture(Verdict::PutAway, -90.0, 120.0, true, 260.0), 3, Left), "Heard 3s ago: 90 pt to the left at 120 pt from the edge: the list was put away");
    assert_eq!(said(gesture(Verdict::TooShort, 31.0, 6.0, false, EDGE), 5, Left), "Heard 5s ago: 31 pt, too short (60 needed)");
    assert_eq!(
        said(gesture(Verdict::FarFromEdge, 90.0, 340.0, false, EDGE), 5, Left),
        "Heard 5s ago: the pointer was 340 pt from the edge, and a swipe must begin within 28 pt of it"
    );
    assert_eq!(said(gesture(Verdict::NotLevel, 80.0, 6.0, false, EDGE), 5, Left), "Heard 5s ago: 80 pt, but too much up or down: keep the fingers level");
    assert_eq!(said(gesture(Verdict::WrongWay, -90.0, 6.0, false, EDGE), 5, Left), "Heard 5s ago: 90 pt to the left, the wrong way: swipe to the right to show the list");
    assert_eq!(said(gesture(Verdict::WrongWay, 90.0, 120.0, true, 260.0), 5, Left), "Heard 5s ago: 90 pt to the right, the wrong way: swipe to the left to put the list away");
    // A list at the right is a mirror: it is shown by the fingers going left, and the line says the way the fingers had to go.
    assert_eq!(said(gesture(Verdict::WrongWay, 90.0, 6.0, false, EDGE), 5, Right), "Heard 5s ago: 90 pt to the right, the wrong way: swipe to the left to show the list");
    assert_eq!(said(gesture(Verdict::NoOption, 90.0, 6.0, false, EDGE), 5, Left), format!("Heard 5s ago: 90 pt, but {key} was not held"));
    assert_eq!(
        said(gesture(Verdict::InTheWay, 90.0, 6.0, false, EDGE), 5, Left),
        "Heard 5s ago: 90 pt, but a sheet, a menu or a program that has the mouse was in the way"
    );
    assert_eq!(said(gesture(Verdict::TooNarrow, 90.0, 6.0, false, 0.0), 5, Left), "Heard 5s ago: 90 pt, but the window is too narrow for the list");
    assert_eq!(said(gesture(Verdict::Wheel, 0.0, 6.0, false, EDGE), 5, Left), "Heard 5s ago: a mouse wheel, which never swipes");

    // How long ago: the window's own ladder (`elapsed`), and a gesture that is just over is `just now`.
    let shown = gesture(Verdict::Shown, 84.0, 12.0, false, EDGE);
    for (secs, age) in [(0, "just now"), (1, "1s ago"), (59, "59s ago"), (60, "1m ago"), (3_600, "1h ago")] {
        assert!(said(shown, secs, Left).starts_with(&format!("Heard {age}: ")), "{secs} s: {}", said(shown, secs, Left));
    }
}

/// The row's second line is there only where a gesture is heard and was heard: the list is hidden at the edge (where the swipe is on whatever the key says), the tabs are in the list, and a swipe came. The dump a
/// script reads has it as one line, `tabs hide heard: ...`.
#[gpui_kit::test]
fn the_row_has_the_readout_only_while_the_list_is_hidden_at_the_edge_and_once_a_swipe_was_heard(cx: &mut TestAppContext) {
    use crate::sidebar::swipe::EDGE;
    let (heard, none) = (Some(Heard { at: crate::widgets::now(), verdict: Verdict::Shown, along: 84.0, from: 12.0, shown: false, within: EDGE }), None);
    let refused = Some(Heard { at: crate::widgets::now(), verdict: Verdict::NoOption, along: 90.0, from: 6.0, shown: false, within: EDGE });
    for (file, record, line) in [
        ("tabs = \"vertical\"\ntabs_hide = \"auto\"\n", heard, true),
        // The key of the gesture has no say: the swipe is on at the edge with it off, and with it on.
        ("tabs = \"vertical\"\ntabs_hide = \"auto\"\nsidebar_swipe = \"off\"\n", heard, true),
        ("tabs = \"vertical\"\ntabs_hide = \"auto\"\nsidebar_swipe = \"option\"\n", heard, true),
        // With none heard there is no line at all: no `No swipe heard yet`.
        ("tabs = \"vertical\"\ntabs_hide = \"auto\"\n", none, false),
        // A gesture that was refused for want of Option was heard under the old key, which this choice does not ask: it is not told.
        ("tabs = \"vertical\"\ntabs_hide = \"auto\"\n", refused, false),
        // The list always shown: this row has nothing to listen for, whatever a file says of the gesture.
        ("tabs = \"vertical\"\ntabs_hide = \"never\"\n", heard, false),
        ("tabs = \"vertical\"\nsidebar_swipe = \"always\"\n", heard, false),
        // The tabs along the top: there is no list to swipe.
        ("tabs = \"horizontal\"\ntabs_hide = \"auto\"\n", heard, false),
    ] {
        let config = Config::parse(file).unwrap();
        // One window at a time: the lock of the first is let go before the second is opened. The record outlives a window, so each says what it has heard first.
        let (guard, _handle, view) = settings_window(cx, Page::Appearance, &config);
        forget_heard();
        if let Some(record) = record {
            hear_for_test(record);
        }
        let dump = said(cx, &view);
        assert_eq!(dump.contains("tabs hide heard: "), line, "{file:?}: {dump}");
        assert!(!dump.contains("No swipe heard yet"), "the line that told a person to try is gone with the choice that asked for a key: {dump}");
        if line {
            // How long ago is the clock's word and a loaded machine may let a second pass, so the age is not read here (the test of the timer, which stops the clock, reads it).
            assert!(dump.contains("tabs hide heard: Heard "), "{dump}");
            assert!(dump.contains(": 84 pt to the right at 12 pt from the edge: the list was shown"), "{dump}");
        }
        drop(guard);
    }
}

/// A gesture that the window beside this one heard comes into the line by the page's own timer, while the page is on the screen and not otherwise.
#[gpui_kit::test]
fn the_page_looks_at_the_readout_twice_a_second_only_while_it_is_on_the_screen(cx: &mut TestAppContext) {
    use crate::sidebar::swipe::EDGE;
    use std::time::Duration;
    let config = Config::parse("tabs = \"vertical\"\ntabs_hide = \"auto\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    // The motion clock stands still until a test moves it, so that the age in the line is the one the test says.
    let _clock = crate::widgets::step_clock_in_test();
    forget_heard();
    let (armed, seen) = (|cx: &mut TestAppContext| cx.update(|cx| view.read(cx).swipe_tick.is_some()), |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).swipe_seen.clone()));
    drawn(cx, handle);
    // MENDED (his A980b): the row has no line until a swipe is heard, but the page looks from the first frame, so that a gesture of the window beside this one comes into it.
    assert!(armed(cx), "the row listens for the swipe, so the page looks at it");
    // A task that was only spawned has not run: let it begin, so that its timer is set before the clock is moved past it.
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    assert!(armed(cx), "and goes on looking");
    assert_eq!(seen(cx), "", "with none heard there is nothing to draw");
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
    // The list always shown in the file: the page that is back on the screen has no readout and so no timer.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.go(Page::Appearance, window, cx);
            view.config.tabs_hide = crate::config::TabsHide::Never;
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    assert!(!armed(cx), "with the list always shown there is nothing to listen to");
}

/// The words of the two rows this one replaced, as they stood in `terminal_page.rs` before his A980b (`SIDEBAR_SWIPE_WORDS` and `TABS_HIDE_WORDS`): the row is found by each of them still.
const SIDEBAR_SWIPE_WORDS_BEFORE: &str = "sidebar swipe gesture two fingers trackpad horizontal scroll left right edge tab list vertical tabs show hide put away bring back open close toggle option alt always off natural scrolling direction heard last swipe works";
const TABS_HIDE_WORDS_BEFORE: &str = "hide the tab list auto-hide autohide auto hide sidebar side column vertical tabs left edge hot edge drawer hover pointer mouse reveal show comes back slide away room space panes wide never bar names front tab";

#[gpui_kit::test]
fn the_words_of_the_row_hold_every_word_of_the_two_rows_it_replaced_and_its_own(cx: &mut TestAppContext) {
    use super::super::terminal_page::TAB_LIST_WORDS;
    let _ = cx;
    let have: Vec<&str> = TAB_LIST_WORDS.split_whitespace().collect();
    for word in SIDEBAR_SWIPE_WORDS_BEFORE.split_whitespace().chain(TABS_HIDE_WORDS_BEFORE.split_whitespace()) {
        assert!(have.contains(&word), "`{word}` found a row before his A980b and finds none now: {TAB_LIST_WORDS}");
    }
    // The old sentence said the Dock, and a person who types it looked for the hiding; the choices have their own words too.
    for word in ["dock", "taskbar", "always", "shown", "hidden", "tab", "list"] {
        assert!(have.contains(&word), "`{word}` is not among the words of the row: {TAB_LIST_WORDS}");
    }
}

#[gpui_kit::test]
fn a_search_for_the_gesture_finds_the_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    // MENDED (his A980b): the row that these words find is `Tab list`, and no row is called `Sidebar swipe` any more.
    for query in ["sidebar swipe", "two fingers", "trackpad", "gesture", "swipe", "natural scrolling", "option"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Tab list"), "searching for {query:?} finds the row on Appearance: {hits:?}");
        assert!(!hits.iter().any(|(_, found, _)| *found == "Sidebar swipe"), "and no row is called Sidebar swipe: {hits:?}");
    }
}
