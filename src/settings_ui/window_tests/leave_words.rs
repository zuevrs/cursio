//! The keys and buttons of Settings that put typed words away. Cancel, Escape and the ways out of the window over the form of an Automation that holds words no Save has kept ask `Discard what you
//! typed?` (Discard, or Keep editing) and put nothing away until it is answered; a form that still says what it said when it opened goes at once. Escape in a field with words in it empties the
//! field, and Command Z brings the words back. `Reset` of a text area of a person's own words asks first, and the press after it does the work.

use super::keyboard_page::touch;
use super::*;

fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str) {
    cx.update_window(handle, move |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse(name).expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
}

/// The form of a new Automation is open, with the keyboard in its name.
fn new_form(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    drawn(cx, handle);
}

fn asking(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    said(cx, view).contains("asks: Discard what you typed?")
}

/// How many times the window was asked to go, as the shell hears it.
fn count_closes(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<usize>>, gpui_kit::Subscription) {
    let closes = Rc::new(RefCell::new(0usize));
    let counted = closes.clone();
    let heard = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::Close) {
                *counted.borrow_mut() += 1;
            }
        })
    });
    (closes, heard)
}

#[gpui_kit::test]
fn cancel_puts_a_form_that_says_what_it_said_away_at_once_and_asks_when_words_were_typed_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    new_form(cx, handle);
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed"), "nothing was typed: the form goes at once");

    new_form(cx, handle);
    type_schedule(cx, handle, &view, "name", "tidy");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-cancel");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && told.contains("name \"tidy\""), "the form stays with its words: {told}");
    assert!(asking(cx, &view), "{told}");
    let asked = drawn(cx, handle);
    assert!(asked.has("schedule-form-discard") && asked.has("schedule-form-keep"), "the two answers are there");
    assert!(!asked.has("schedule-form-save") && !asked.has("schedule-form-cancel"), "and the buttons of a form that is not asking are not");

    click(cx, handle, "schedule-form-keep");
    let told = said(cx, &view);
    assert!(told.contains("name \"tidy\"") && !asking(cx, &view), "Keep editing: the form is as it was: {told}");
    let back = drawn(cx, handle);
    assert!(back.has("schedule-form-save") && back.has("schedule-form-cancel"), "with its own buttons again");

    click(cx, handle, "schedule-form-cancel");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-discard");
    assert!(said(cx, &view).contains("schedule form: closed"), "Discard puts the form away");
    new_form(cx, handle);
    assert!(said(cx, &view).contains("name \"\""), "and the words that were discarded are not in the next form");
}

#[gpui_kit::test]
fn a_form_that_was_typed_in_and_put_back_as_it_was_has_nothing_to_lose_and_typing_answers_the_question(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    new_form(cx, handle);
    type_schedule(cx, handle, &view, "name", "tidy");
    type_schedule(cx, handle, &view, "name", "");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed"), "what is typed out again is not words to keep");

    new_form(cx, handle);
    type_schedule(cx, handle, &view, "name", "tidy");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-cancel");
    assert!(asking(cx, &view));
    type_schedule(cx, handle, &view, "project", "~/app");
    assert!(!asking(cx, &view), "a person who types again has answered Keep editing");
}

#[gpui_kit::test]
fn the_edit_of_another_row_does_not_write_over_a_form_that_holds_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    new_form(cx, handle);
    type_schedule(cx, handle, &view, "name", "tidy");
    // The list is under the form, and a press on a row is made where the page is scrolled to show it.
    touch(cx, handle, &view, "schedule-row-1");
    touch(cx, handle, &view, "schedule-edit-nightly");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && told.contains("name \"tidy\"") && asking(cx, &view), "the words stand and the form asks: {told}");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-discard");
    // The row is still open, and with nothing in the form to lose its Edit opens it.
    touch(cx, handle, &view, "schedule-edit-nightly");
    assert!(said(cx, &view).contains("schedule form: changing nightly"), "with nothing to lose, Edit opens the row: {}", said(cx, &view));
}

#[gpui_kit::test]
fn escape_in_an_empty_field_asks_over_typed_words_and_on_the_question_it_is_keep_editing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (closes, _heard) = count_closes(cx, &view);
    new_form(cx, handle);
    // The words are in the folder; the keyboard is in the name, which is empty.
    type_schedule(cx, handle, &view, "project", "~/app");
    key(cx, handle, "escape");
    assert!(asking(cx, &view), "{}", said(cx, &view));
    key(cx, handle, "escape");
    let told = said(cx, &view);
    assert!(!asking(cx, &view) && told.contains("schedule form: new") && told.contains("project \"~/app\""), "Escape on the question keeps editing: {told}");
    key(cx, handle, "escape");
    assert!(asking(cx, &view), "and the next one asks again");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-discard");
    assert!(said(cx, &view).contains("schedule form: closed"));
    assert_eq!(*closes.borrow(), 0, "the settings stayed all the while");
}

#[gpui_kit::test]
fn escape_in_a_field_with_words_empties_it_and_command_z_brings_them_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    new_form(cx, handle);
    type_schedule(cx, handle, &view, "name", "tidy");
    key(cx, handle, "escape");
    let told = said(cx, &view);
    assert!(told.contains("name \"\"") && !asking(cx, &view), "the field is emptied and nothing asks: {told}");
    key(cx, handle, if cfg!(target_os = "macos") { "cmd-z" } else { "ctrl-z" });
    assert!(said(cx, &view).contains("name \"tidy\""), "Undo takes the words back: {}", said(cx, &view));
}

#[gpui_kit::test]
fn the_ways_out_of_the_window_ask_while_the_form_holds_words_and_the_same_way_again_is_the_yes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (closes, _heard) = count_closes(cx, &view);
    // A form with nothing typed in it does not stand in the way of the window.
    new_form(cx, handle);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.schedule_way_out(false, cx))).expect("the window is open");
    assert_eq!(*closes.borrow(), 1, "nothing to lose: the window goes");

    type_schedule(cx, handle, &view, "name", "tidy");
    // The keyboard is on the page and in no field: Escape is the page's own.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).expect("the window is open");
    drawn(cx, handle);
    key(cx, handle, "escape");
    assert!(asking(cx, &view) && *closes.borrow() == 1, "Escape asks, and the window stays");
    key(cx, handle, "escape");
    assert!(!asking(cx, &view) && *closes.borrow() == 1, "Escape on the question keeps editing");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.schedule_way_out(false, cx))).expect("the window is open");
    assert!(asking(cx, &view) && *closes.borrow() == 1, "Command W asks");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.schedule_way_out(false, cx))).expect("the window is open");
    assert_eq!(*closes.borrow(), 2, "and pressed again it goes");
}

fn reset_asked(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<&'static str> {
    cx.update(|cx| view.read(cx).reset_asked)
}

#[gpui_kit::test]
fn reset_of_the_custom_instructions_asks_first_and_the_second_press_takes_the_words_out(cx: &mut TestAppContext) {
    let words = "Answer in French.";
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config { custom_instructions: words.to_string(), ..Config::default() });
    let (picks, _listening) = listen(cx, &view);
    // The row is on the tab Workers & access (the tabs of the Agents page), which is shown as a person shows it.
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    touch(cx, handle, &view, "custom-instructions-clear");
    assert!(picks.borrow().is_empty(), "the first press only asks: {:?}", picks.borrow());
    assert_eq!(cx.update(|cx| view.read(cx).instructions.read(cx).value().to_string()), words, "and nothing is gone");
    assert_eq!(reset_asked(cx, &view), Some("custom-instructions-clear"));
    touch(cx, handle, &view, "custom-instructions-clear");
    assert_eq!(*picks.borrow(), [Pick::CustomInstructions(String::new())], "the press after the question does it");
    assert_eq!(reset_asked(cx, &view), None);
}

#[gpui_kit::test]
fn typing_or_use_answers_the_question_of_a_reset_keep(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config { custom_instructions: "Answer in French.".to_string(), ..Config::default() });
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    touch(cx, handle, &view, "custom-instructions-clear");
    assert_eq!(reset_asked(cx, &view), Some("custom-instructions-clear"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_custom_instructions("Answer in German.", window, cx))).expect("the window is open");
    assert_eq!(reset_asked(cx, &view), None, "what is typed after the question is the answer Keep");
    touch(cx, handle, &view, "custom-instructions-clear");
    assert_eq!(reset_asked(cx, &view), Some("custom-instructions-clear"));
    touch(cx, handle, &view, "custom-instructions-use");
    assert_eq!(reset_asked(cx, &view), None, "and so is Use");
}
