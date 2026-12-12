//! Settings, Terminal, the rows of the line round the pane in front: the switch `Highlight the pane in front` and the arrows of `Opacity of the line`. A press on the switch picks the other state, an
//! arrow picks the tenth it goes to (from the tenth that the file's number is nearest to) and none at the end of the range, the readout says the percent that the window draws with, the rows
//! of what the line is made of are not drawn while it is off (`hung.rs`), and the search finds both rows.

use super::keyboard_page::touch;
use super::*;

#[gpui_kit::test]
fn the_switch_picks_the_other_state_and_an_arrow_picks_the_tenth_it_goes_to(cx: &mut TestAppContext) {
    // One window at a time: a window holds the lock of the test windows until it is dropped, so the first is closed before the second opens.
    {
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
        let boxes = drawn(cx, handle);
        for name in ["focus-border", "focus-border-opacity-down", "focus-border-opacity-up"] {
            assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("focus-border") || name.contains("highlight")).collect::<Vec<_>>());
        }
        let (picked, _listening) = listen(cx, &view);
        touch(cx, handle, &view, "focus-border");
        touch(cx, handle, &view, "focus-border-opacity-down");
        touch(cx, handle, &view, "focus-border-opacity-up");
        assert_eq!(*picked.borrow(), [Pick::FocusBorder(false), Pick::FocusBorderOpacity(0.9)], "at all of the colour the arrow up has nowhere to go and picks nothing");
    }
    // Mended to the new fact (a row that waits on a switch that is off is not drawn): with the line off the rows of what it is made of are not drawn, so the switch is the one press of this window, and the
    // arrows are tried with the line on and the number that the file has.
    {
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config { focus_border: false, focus_border_opacity: 0.73, ..Config::default() });
        let (picked, _listening) = listen(cx, &view);
        touch(cx, handle, &view, "focus-border");
        assert_eq!(*picked.borrow(), [Pick::FocusBorder(true)], "the line is off, so the switch turns it on");
        let titles = super::hung_rows::row_titles(cx, handle, &view, Page::Terminal);
        assert!(titles.contains(&"Highlight the pane in front") && !titles.contains(&"Opacity of the line"), "and the row of the opacity is not drawn while it is off: {titles:?}");
    }
    {
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config { focus_border_opacity: 0.73, ..Config::default() });
        let (picked, _listening) = listen(cx, &view);
        touch(cx, handle, &view, "focus-border-opacity-up");
        touch(cx, handle, &view, "focus-border-opacity-down");
        assert_eq!(*picked.borrow(), [Pick::FocusBorderOpacity(0.8), Pick::FocusBorderOpacity(0.6)], "0.73 is nearest to 0.7, a tenth above and below it");
    }
}

#[gpui_kit::test]
fn an_arrow_at_the_end_of_the_range_picks_nothing_and_the_other_one_goes_back(cx: &mut TestAppContext) {
    for (end, back, arrow) in [(1.0, 0.9, "down"), (0.1, 0.2, "up")] {
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config { focus_border_opacity: end, ..Config::default() });
        let (picked, _listening) = listen(cx, &view);
        touch(cx, handle, &view, "focus-border-opacity-up");
        touch(cx, handle, &view, "focus-border-opacity-down");
        assert_eq!(*picked.borrow(), [Pick::FocusBorderOpacity(back)], "at {end} only the arrow {arrow} picks");
    }
}

#[gpui_kit::test]
fn the_readout_says_the_percent_the_window_draws_with_and_the_dump_says_whether_the_line_is_on(cx: &mut TestAppContext) {
    // A number outside the range is read as the window reads it: the readout says what is drawn.
    for (value, shown) in [(1.0, "100%"), (0.5, "50%"), (0.1, "10%"), (7.0, "100%"), (0.0, "10%"), (f32::NAN, "100%")] {
        let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config { focus_border_opacity: value, ..Config::default() });
        assert!(said(cx, &view).contains(&format!("focus line: on, opacity {shown}\n")), "{value}: {}", said(cx, &view));
    }
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config { focus_border: false, ..Config::default() });
    assert!(said(cx, &view).contains("focus line: off, opacity 100%\n"), "{}", said(cx, &view));
    // The other words of the panes' line are as they were: a script reads them by their order.
    assert!(said(cx, &view).contains("window off, line default "), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_search_finds_both_new_rows_by_what_a_person_who_wants_the_line_off_or_fainter_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for (query, title) in [
        ("highlight active pane edges", "Highlight the pane in front"),
        ("focus border off", "Highlight the pane in front"),
        ("highlight opacity", "Opacity of the line"),
        ("transparency", "Opacity of the line"),
    ] {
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
        assert!(found.iter().any(|(page, found_title, ..)| *page == Page::Terminal && *found_title == title), "{query:?}: {found:?}");
    }
}
