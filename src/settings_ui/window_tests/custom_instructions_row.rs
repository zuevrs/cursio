//! Settings, Agents, the tab Workers & access, in its group Instructions: the block `Custom instructions` (b2751; the key `custom_instructions`): a text area, the count of how much of
//! the 4,000 letters is used, `Use` and `Reset`. What is typed is written trimmed when the keyboard leaves the text area or `Use` is pressed; Return is a new line there and never `Use`; an
//! empty text takes the key out; more than the most is cut; the count under the field says the limit; and the one search finds the block. The block is in no fold, so a text that is
//! set opens none.

use super::keyboard_page::touch;
use super::*;
use crate::config::CUSTOM_INSTRUCTIONS_MOST;

const WORDS: &str = "Answer in French.\nKeep replies short.";

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_custom_instructions(text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn held(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).instructions.read(cx).value().to_string())
}

fn count(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> usize {
    cx.update(|cx| view.read(cx).custom_instructions_used(cx))
}

/// The window of the Agents page with the tab Workers & access pressed, where the block stands.
fn workers_window(cx: &mut TestAppContext, config: &Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::Agents, config);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    (guard, handle, view)
}

fn with_text(text: &str) -> Config {
    Config { custom_instructions: text.to_string(), ..Config::default() }
}

#[gpui_kit::test]
fn the_block_is_on_the_tab_workers_after_what_agents_are_told_and_before_the_checkpoints_and_a_text_opens_no_fold(cx: &mut TestAppContext) {
    // Mended to the new fact (the tabs): the block holds for every agent, so it is on the tab Workers & access, under what agents are told, and in no fold. Nothing is set, and the block is drawn.
    {
        let (_guard, handle, view) = workers_window(cx, &Config::default());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("custom-instructions-field") && !boxes.has("settings-advanced-agents"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
        assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS)));
    }
    // A text that is set is in no fold, so it is no reason for one to be open.
    let (_guard, handle, view) = workers_window(cx, &with_text(WORDS));
    let boxes = drawn(cx, handle);
    assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS)), "a text that is set opens no fold: the block is not in one");
    for name in ["custom-instructions-field", "custom-instructions-count", "custom-instructions-use", "custom-instructions-clear", "settings-row-custom-instructions"] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    // MENDED to the new fact: the block is a row of the card now, its name over its text area, and the count is the one line under the name. No sentence stands under the title, the example in the
    // empty field says what the text is for.
    let (title, field, reset) = (boxes.at("settings-row-custom-instructions"), boxes.at("custom-instructions-field"), boxes.at("custom-instructions-clear"));
    assert!(title.bottom() <= field.y + 1.0, "the name, then the text area: {title:?} {field:?}");
    assert!(!boxes.has("settings-about-custom-instructions"), "and no line between them");
    // DELETED (a pin of look): that the count and `Use` and `Reset` stood in a row of their own under the text area, in that order. `Use` and `Reset` are inside the text area now, at the top right.
    assert!(field.h >= 5.0 * 18.0, "five lines of room to begin with: {field:?}");
    assert!(boxes.at("agents-may-start").y < title.y, "the block comes after what agents are told");
    let reset_bottom = field.bottom().max(reset.bottom());
    let boxes = drawn(cx, handle);
    assert!(reset_bottom < boxes.at("keep-checkpoints").y, "and before the checkpoints, which are in the group after it");
}

#[gpui_kit::test]
fn the_count_under_the_field_says_the_number_that_the_field_keeps(cx: &mut TestAppContext) {
    assert_eq!(CUSTOM_INSTRUCTIONS_MOST, 4_000);
    let (_guard, handle, view) = workers_window(cx, &with_text(WORDS));
    drawn(cx, handle);
    // The count under the field names the number, while there is a text and while there is nothing.
    let counted = cx.update(|cx| view.read(cx).custom_instructions_count_words(cx));
    assert_eq!(counted, format!("{} of 4,000", WORDS.chars().count()));
    type_in(cx, handle, &view, "");
    assert_eq!(cx.update(|cx| view.read(cx).custom_instructions_count_words(cx)), "0 of 4,000");
}

#[gpui_kit::test]
fn more_than_the_most_is_cut_where_it_is_typed_and_the_count_says_the_most_and_nothing_is_written_before_the_keyboard_goes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = workers_window(cx, &Config::default());
    let (picks, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, &"x".repeat(CUSTOM_INSTRUCTIONS_MOST + 700));
    assert_eq!(count(cx, &view), CUSTOM_INSTRUCTIONS_MOST, "cut at the most");
    assert_eq!(cx.update(|cx| view.read(cx).custom_instructions_count_words(cx)), "4,000 of 4,000");
    assert!(picks.borrow().is_empty(), "typing writes nothing: {:?}", picks.borrow());
    // A family of emoji is one letter to the eye, and the cut never splits it.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    type_in(cx, handle, &view, &format!("{}{family}{family}", "y".repeat(CUSTOM_INSTRUCTIONS_MOST - 3)));
    let kept = held(cx, &view);
    assert!(kept.chars().count() <= CUSTOM_INSTRUCTIONS_MOST && !kept.ends_with('\u{200D}'), "{}", kept.chars().count());
}

#[gpui_kit::test]
fn use_picks_what_was_typed_trimmed_and_keeps_its_lines(cx: &mut TestAppContext) {
    let (_guard, handle, view) = workers_window(cx, &Config::default());
    let (picks, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, &format!("  \n{WORDS}\n\n  "));
    touch(cx, handle, &view, "custom-instructions-use");
    assert_eq!(*picks.borrow(), [Pick::CustomInstructions(WORDS.to_string())], "trimmed at its ends, the line between its lines kept");
    // Nothing but spaces is no instructions: where the file has none, there is nothing to write.
    type_in(cx, handle, &view, "   \n \t ");
    touch(cx, handle, &view, "custom-instructions-use");
    assert_eq!(picks.borrow().len(), 1, "a text of nothing writes nothing where there is nothing: {:?}", picks.borrow());
}

#[gpui_kit::test]
fn a_text_of_only_spaces_takes_the_key_out_where_the_file_has_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = workers_window(cx, &with_text(WORDS));
    let (picks, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, "  \n  ");
    touch(cx, handle, &view, "custom-instructions-use");
    assert_eq!(*picks.borrow(), [Pick::CustomInstructions(String::new())]);
}

#[gpui_kit::test]
fn the_field_starts_with_what_the_file_says_and_reset_empties_it_and_takes_the_key_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = workers_window(cx, &with_text(WORDS));
    assert_eq!(held(cx, &view), WORDS);
    let (picks, _listening) = listen(cx, &view);
    // Mended to the NEW fact, not loosened: the first press of Reset only asks (`Sure? Reset it`), and the press after it does what Reset always did.
    touch(cx, handle, &view, "custom-instructions-clear");
    assert!(picks.borrow().is_empty() && held(cx, &view) == WORDS, "the first press asks and takes nothing");
    touch(cx, handle, &view, "custom-instructions-clear");
    assert_eq!(*picks.borrow(), [Pick::CustomInstructions(String::new())]);
    assert_eq!(held(cx, &view), "", "the field is empty");
    assert_eq!(count(cx, &view), 0);
}

#[gpui_kit::test]
fn the_keyboard_going_out_of_the_text_area_keeps_what_was_typed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = workers_window(cx, &Config::default());
    // The window is in front, as it is where a person types: GPUI tells a field that the keyboard left it only for a window that is the active one, and the
    // platform gives the front to the window in a task that the test lets run.
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
    let (picks, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, WORDS);
    touch(cx, handle, &view, "custom-instructions-field");
    // A frame is drawn with the keyboard in the text area: GPUI tells a field that the keyboard left it only after it has drawn it with the keyboard.
    drawn(cx, handle);
    assert!(picks.borrow().is_empty(), "pressing into the text area writes nothing");
    assert!(in_it(cx, handle, &view), "the keyboard is in it");
    // The keyboard goes to the page: that is leaving.
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
    assert_eq!(*picks.borrow(), [Pick::CustomInstructions(WORDS.to_string())]);
}

#[gpui_kit::test]
fn the_window_going_behind_another_program_keeps_what_was_typed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = workers_window(cx, &Config::default());
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
    let (picks, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, WORDS);
    touch(cx, handle, &view, "custom-instructions-field");
    drawn(cx, handle);
    assert!(picks.borrow().is_empty(), "pressing into the text area writes nothing");
    // The person goes to another program with the keyboard still in the text area.
    gpui_kit::VisualTestContext::from_window(handle, cx).deactivate_window();
    drawn(cx, handle);
    assert_eq!(*picks.borrow(), [Pick::CustomInstructions(WORDS.to_string())]);
}

fn in_it(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).in_custom_instructions(window, cx)).expect("the window is open")
}

#[gpui_kit::test]
fn the_keys_of_the_page_are_the_text_areas_own_while_it_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = workers_window(cx, &with_text("a"));
    let (picks, _listening) = listen(cx, &view);
    let closes = Rc::new(RefCell::new(0usize));
    let counted = closes.clone();
    let _closing = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::Close) {
                *counted.borrow_mut() += 1;
            }
        })
    });
    // What is typed is not what the file says, so a `Use` that Return made by mistake would be heard as a pick.
    type_in(cx, handle, &view, "bee");
    touch(cx, handle, &view, "custom-instructions-field");
    let key = |cx: &mut TestAppContext, name: &'static str| {
        cx.update_window(handle, move |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse(name).expect("a key"), cx)).expect("the window is open");
        drawn(cx, handle);
    };
    // A slash is a letter to type, and not the way to the search.
    key(cx, "/");
    let in_search = cx.update_window(handle, |_, window, cx| view.read(cx).search.read(cx).focus.is_focused(window)).expect("the window is open");
    assert!(!in_search && in_it(cx, handle, &view), "the slash did not take the keyboard to the search");
    // Return begins a new line and is not `Use`.
    key(cx, "enter");
    assert!(picks.borrow().is_empty(), "Return is not Use here: {:?}", picks.borrow());
    assert!(held(cx, &view).contains('\n'), "{:?}", held(cx, &view));
    assert!(in_it(cx, handle, &view), "and the keyboard stays");
    // Escape gives the keyboard back to the page and does not put the settings away.
    key(cx, "escape");
    assert!(!in_it(cx, handle, &view), "Escape leaves the text area");
    assert_eq!(*closes.borrow(), 0, "and the settings stay");
}

#[gpui_kit::test]
fn the_dump_for_scripts_says_how_long_the_text_is_and_never_what_it_says(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Agents, &with_text(WORDS));
    let told = said(cx, &view);
    assert!(told.contains(&format!("custom instructions: {} letters", WORDS.chars().count())), "{told}");
    assert!(!told.contains("Keep replies short"), "the words are not in a dump");
}

#[gpui_kit::test]
fn the_block_can_be_found_by_the_search_and_a_hit_opens_the_fold(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["custom instructions", "system prompt", "always answer", "reply tone"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Agents && *title == "Custom instructions"), "{query:?}: {found:?}");
    }
    // The hit goes to the block: the fold is open, with the text area drawn.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search("custom instructions", window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let at = cx
        .update(|cx| view.read(cx).results_shown.iter().position(|(page, title, ..)| *page == Page::Agents && *title == "Custom instructions"))
        .expect("the block is among the hits");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS)) && boxes.has("custom-instructions-field"), "the block is on the page, in no fold: {:?}", boxes.0.keys().collect::<Vec<_>>());
}
