//! Settings, Terminal, the row of the line round the pane in front: the list of `Highlight active pane` (`Off` and the colours) and the arrows of its opacity. A press on the list picks the line off or
//! on in a colour, an arrow picks the tenth it goes to (from the tenth that the file's number is nearest to) and none at the end of the range, the readout says the percent that the window
//! draws with, the controls of what the line is made of are not drawn while it is off (`hung.rs`), and the search finds the row. (It was two rows and a switch until the pack of fewer rows.)

use super::keyboard_page::touch;
use super::*;
use crate::config::FocusBorderColor;

#[gpui_kit::test]
fn the_list_picks_the_line_off_or_on_and_an_arrow_picks_the_tenth_it_goes_to(cx: &mut TestAppContext) {
    // One window at a time: a window holds the lock of the test windows until it is dropped, so the first is closed before the second opens.
    {
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
        let boxes = drawn(cx, handle);
        for name in ["select-focus-border-colour", "focus-border-opacity-down", "focus-border-opacity-up"] {
            assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("focus-border") || name.contains("highlight")).collect::<Vec<_>>());
        }
        let (picked, _listening) = listen(cx, &view);
        touch(cx, handle, &view, "select-focus-border-colour");
        click(cx, handle, "focus-border-colour-off");
        touch(cx, handle, &view, "focus-border-opacity-down");
        touch(cx, handle, &view, "focus-border-opacity-up");
        assert_eq!(*picked.borrow(), [Pick::FocusLine(None), Pick::FocusBorderOpacity(0.9)], "at all of the colour the arrow up has nowhere to go and picks nothing");
    }
    // Mended to the new fact (a control that waits on a line that is off is not drawn): with the line off the controls of what it is made of are not drawn, so the list is the one press of this window, and
    // a colour of it turns the line on in that colour; the arrows are tried with the line on and the number that the file has.
    {
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config { focus_border: false, focus_border_opacity: 0.73, ..Config::default() });
        let (picked, _listening) = listen(cx, &view);
        touch(cx, handle, &view, "select-focus-border-colour");
        // The entry of the open list is pressed where it stands (a press that scrolled the page to it would put the list away), so it is one of the first of the list, which the list shows whole.
        click(cx, handle, "focus-border-colour-accent");
        assert_eq!(*picked.borrow(), [Pick::FocusLine(Some(FocusBorderColor::Accent))], "the line is off, so a colour turns it on in that colour");
        let boxes = drawn(cx, handle);
        assert!(boxes.has("select-focus-border-colour") && !boxes.has("focus-border-opacity-up") && !boxes.has("focus-border-animation-none"), "and what it is made of is not drawn while it is off: {:?}", boxes.0.keys().filter(|name| name.contains("focus-border")).collect::<Vec<_>>());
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
fn the_search_finds_the_one_row_by_what_a_person_who_wants_the_line_off_or_fainter_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for (query, title) in [
        ("highlight active pane edges", "Highlight active pane"),
        ("focus border off", "Highlight active pane"),
        ("highlight opacity", "Highlight active pane"),
        ("transparency", "Highlight active pane"),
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
