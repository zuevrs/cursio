//! A rule that the reader of the config refused has a row like every other (P3-10 of the third audit): an arrow that opens it to Edit
//! and Delete, with the sentence of what is wrong still in view. Until then it was a red line, and mending a time that "is not a time"
//! meant opening the config file by hand.

use super::*;

#[gpui_kit::test]
fn a_rule_that_could_not_be_read_has_an_arrow_and_opens_to_edit_and_delete(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let (picked, _listening) = listen(cx, &view);
    let shut = drawn(cx, handle);
    assert!(shut.has("schedule-refused-row-1"), "the refused rule has a row to press, as the others have");
    assert!(shut.has("schedule-refused-1"), "and its sentence is in view with the row shut");
    assert!(!shut.has("schedule-edit-bad") && !shut.has("schedule-delete-bad"), "Edit and Delete are under the arrow");
    assert!(said(cx, &view).contains("refused: bad | Not read: \"sometimes\" is not a time. Try every 30m or weekdays 09:00. | opens"));

    click(cx, handle, "schedule-refused-row-1");
    let open = drawn(cx, handle);
    assert!(open.has("schedule-edit-bad") && open.has("schedule-delete-bad"), "the arrow opens Edit and Delete");
    assert!(open.has("schedule-refused-1"), "the sentence stays");
    assert!(said(cx, &view).contains("| open (Edit, Delete)"));

    // Delete asks first, as it does on every row, and its second press is a pick of the window.
    click(cx, handle, "schedule-delete-bad");
    let asked = drawn(cx, handle);
    assert!(asked.has("schedule-delete-sure-bad") && asked.has("schedule-keep-3"), "the row asks, and offers the way back");
    assert!(picked.borrow().is_empty(), "nothing is taken out by the first press");
    click(cx, handle, "schedule-delete-sure-bad");
    assert!(matches!(picked.borrow().as_slice(), [Pick::ForgetSchedule(name)] if name == "bad"), "{:?}", picked.borrow());

    // Edit opens the form with the name and the words that could not be read, to be put right.
    click(cx, handle, "schedule-edit-bad");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: changing bad"), "{told}");
    assert!(told.contains("name \"bad\" | when \"sometimes\""), "the form has the bad words in its field: {told}");
    assert!(told.contains("when is wrong: \"sometimes\" is not a time"), "and says what is wrong with them: {told}");
}

#[gpui_kit::test]
fn the_row_of_a_refused_rule_is_a_stop_of_the_tab_key_and_has_no_arrow_when_it_has_nothing_to_be_mended_by(cx: &mut TestAppContext) {
    // A rule of a name that a kept one has (Delete would take the kept one out), and a rule with no name at all: a line and a sentence.
    let config = Config::parse(concat!(
        "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\n",
        "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 04:00\"\ncommand = \"make\"\n",
        "[[schedule]]\nwhen = \"daily 05:00\"\ncommand = \"make\"\n",
        "[[schedule]]\nname = \"bad\"\nwhen = \"sometimes\"\ncommand = \"make\"\n",
    ))
    .unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &config);
    let page = drawn(cx, handle);
    assert_eq!(said(cx, &view).matches("refused:").count(), 3, "three were refused");
    for sentence in ["schedule-refused-1", "schedule-refused-2", "schedule-refused-3"] {
        assert!(page.has(sentence), "{sentence} is in view");
    }
    assert!(!page.has("schedule-refused-row-1") && !page.has("schedule-refused-row-2"), "no handle: no arrow");
    assert!(page.has("schedule-refused-row-3"), "the one with a name of its own has the arrow");

    // The arrow row is reached with the Tab key and the ring is drawn on it (P3-1).
    let found = (0..80).any(|_| {
        cx.update_window(handle, |_, window, cx| {
            let keystroke = gpui_kit::Keystroke::parse("tab").expect("a keystroke");
            window.dispatch_event(
                gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }),
                cx,
            );
            window.dispatch_event(gpui_kit::PlatformInput::KeyUp(gpui_kit::KeyUpEvent { keystroke }), cx);
        })
        .expect("the window is open");
        drawn(cx, handle);
        said(cx, &view).lines().any(|line| line.trim() == "keyboard: schedule-refused-row-3 (ring)")
    });
    assert!(found, "Tab comes to the refused rule's row, with its ring");
}

#[gpui_kit::test]
fn a_rule_that_has_a_kept_ones_name_with_a_letter_written_the_other_way_has_no_arrow_either(cx: &mut TestAppContext) {
    // The accent of `Café` as one character and as a letter and its mark: one name to the reader, which keeps the first and leaves the second out. An Edit or a Delete of the second would
    // find the first by that name, so it has nothing to be mended or taken out by, as a second `nightly` has not.
    let config = Config::parse(concat!(
        "[[schedule]]\nname = \"Caf\u{e9}\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\n",
        "[[schedule]]\nname = \"Cafe\u{301}\"\nwhen = \"daily 04:00\"\ncommand = \"make\"\n",
    ))
    .unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &config);
    let page = drawn(cx, handle);
    assert_eq!(said(cx, &view).matches("refused:").count(), 1, "the second was refused");
    assert!(page.has("schedule-refused-1"), "its sentence is in view");
    assert!(!page.has("schedule-refused-row-1"), "no handle: no arrow");
}
