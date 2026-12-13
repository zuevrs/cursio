//! The list that a plugin's question offers (`Palette::picking`, `ui.pick`, b2918): what a take of a row answers, how ticks work in a list of many, that the typed words stand in place of a
//! row only when the question allowed them, and that a list of the largest size is as easy to leave as a short one.
//!
//! The palette is a window of GPUI's test platform; keys are given to it as the window gives them, and what it tells the window is read from the events it emits.

use super::*;
use crate::plugin_proto::prompt::{PromptAnswer, PromptItem};
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

/// What a window that listens to the list hears, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Heard {
    Replied(PromptAnswer),
    Dismiss,
}

type Hearing = Rc<RefCell<Vec<Heard>>>;

fn item(id: &str, title: &str, subtitle: &str) -> PromptItem {
    PromptItem { id: id.into(), title: title.into(), subtitle: subtitle.into(), ..PromptItem::default() }
}

fn three() -> Vec<PromptItem> {
    vec![item("a", "Alpha", "the first one"), item("b", "Beta", "the second one"), item("c", "Gamma", "the third one")]
}

fn pick(items: Vec<PromptItem>, multiple: bool, allow_other: bool) -> Pick {
    Pick {
        question: "Which one?".into(),
        nothing: "Nothing to choose from".into(),
        items,
        multiple,
        allow_other,
        done: "Done".into(),
        typed: String::new(),
        icon_of: |_| assets::ZAP,
    }
}

fn open(cx: &mut TestAppContext, pick: Pick) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Palette>, Hearing) {
    let guard = crate::probe::lock_window();
    let (handle, palette) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| Palette::picking(pick, Theme::new(Appearance::Dark), window, cx))).expect("a window")
    });
    let heard: Hearing = Rc::new(RefCell::new(Vec::new()));
    let log = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&palette, move |_, event: &PaletteEvent, _| match event {
            PaletteEvent::Replied(answer) => log.borrow_mut().push(Heard::Replied(answer.clone())),
            PaletteEvent::Dismiss => log.borrow_mut().push(Heard::Dismiss),
            _ => panic!("a plugin's list said something that is not its own"),
        })
        .detach();
    });
    (guard, handle, palette, heard)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, palette: &Entity<Palette>, keys: &str) {
    for key in keys.split(' ') {
        let event = KeyDownEvent { keystroke: crate::testkit::keys::parse(key).expect("a key"), is_held: false, prefer_character_input: false };
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.key_down(&event, window, cx))).unwrap();
    }
}

fn type_words(cx: &mut TestAppContext, handle: AnyWindowHandle, palette: &Entity<Palette>, text: &str) {
    cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.type_text(text, window, cx))).unwrap();
}

/// The rows of the list as the palette has them now, by what they do.
fn choices(cx: &mut TestAppContext, palette: &Entity<Palette>) -> Vec<Choice> {
    cx.update(|cx| palette.read(cx).rows.iter().map(|row| row.entry.choice.clone()).collect())
}

fn told(cx: &mut TestAppContext, palette: &Entity<Palette>) -> String {
    cx.update(|cx| palette.read(cx).describe(cx))
}

fn picked(ids: &[&str], text: Option<&str>) -> Heard {
    Heard::Replied(PromptAnswer::Picked { ids: ids.iter().map(|id| id.to_string()).collect(), text: text.map(str::to_string) })
}

#[gpui_kit::test]
fn the_row_that_is_taken_in_a_list_of_one_is_the_answer_by_the_plugins_own_id(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, pick(three(), false, false));
    assert!(cx.update(|cx| palette.read(cx).is_picking()));
    assert!(told(cx, &palette).starts_with("palette: pick,"), "{}", told(cx, &palette));
    press(cx, handle, &palette, "down enter");
    assert_eq!(*heard.borrow(), [picked(&["b"], None)]);
}

#[gpui_kit::test]
fn typing_narrows_the_rows_by_the_title_the_quiet_line_and_the_id_and_the_best_match_is_the_lit_row(cx: &mut TestAppContext) {
    let items = vec![item("id-z9", "Alpha", "the first one"), item("b", "Beta", "the second one"), item("c", "Gamma", "the third one")];
    let (_guard, handle, palette, heard) = open(cx, pick(items, false, false));
    type_words(cx, handle, &palette, "gam");
    assert_eq!(choices(cx, &palette), [Choice::PromptItem(2)], "the title");
    // Clear what was typed (⌘⌫ is the field's), and look for a word of the quiet line, then for the id that the plugin gave.
    for (typed, expected) in [("second", 1_usize), ("z9", 0)] {
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.set_query("", window, cx))).unwrap();
        type_words(cx, handle, &palette, typed);
        assert_eq!(choices(cx, &palette), [Choice::PromptItem(expected)], "{typed}");
    }
    press(cx, handle, &palette, "enter");
    assert_eq!(*heard.borrow(), [picked(&["id-z9"], None)], "it is the id that the plugin gave that is answered, and not the title that was shown");
}

#[gpui_kit::test]
fn the_row_that_the_plugin_marked_is_the_one_the_keys_are_on_in_a_list_of_one(cx: &mut TestAppContext) {
    let mut items = three();
    items[1].selected = true;
    let (_guard, handle, palette, heard) = open(cx, pick(items, false, false));
    assert!(told(cx, &palette).contains("> Beta"), "{}", told(cx, &palette));
    press(cx, handle, &palette, "enter");
    assert_eq!(*heard.borrow(), [picked(&["b"], None)]);
}

#[gpui_kit::test]
fn in_a_list_of_many_a_take_ticks_and_unticks_and_the_list_stays_open(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, pick(three(), true, false));
    assert_eq!(choices(cx, &palette), [Choice::PromptItem(0), Choice::PromptItem(1), Choice::PromptItem(2)], "nothing is ticked, so no row ends the list yet");
    press(cx, handle, &palette, "enter");
    assert!(heard.borrow().is_empty(), "a tick is no answer");
    assert_eq!(cx.update(|cx| palette.read(cx).ticked_ids()), ["a"]);
    assert_eq!(choices(cx, &palette), [Choice::PromptItem(0), Choice::PromptItem(1), Choice::PromptItem(2), Choice::PromptDone], "the row that ends the list stands last");
    assert!(told(cx, &palette).contains("> Alpha  [a, ticked]"), "the keys stay on the row that was ticked: {}", told(cx, &palette));
    press(cx, handle, &palette, "enter");
    assert!(cx.update(|cx| palette.read(cx).ticked_ids()).is_empty(), "a second take unticks");
    assert_eq!(choices(cx, &palette).len(), 3, "and with nothing ticked the list has no ending row again");
    assert!(heard.borrow().is_empty());
}

#[gpui_kit::test]
fn the_answer_of_many_lists_the_ticked_rows_in_the_plugins_order_whatever_order_they_were_ticked_in(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, pick(three(), true, false));
    // Tick the third, then the first; the row that ends the list is the last row, one step back from the first and one on from the third.
    press(cx, handle, &palette, "down down enter");
    press(cx, handle, &palette, "up up enter");
    assert_eq!(cx.update(|cx| palette.read(cx).ticked_ids()), ["a", "c"]);
    press(cx, handle, &palette, "up enter");
    assert_eq!(*heard.borrow(), [picked(&["a", "c"], None)], "↑ from the first row is the row that ends the list");
}

#[gpui_kit::test]
fn the_second_way_of_taking_a_row_ends_a_list_of_many_with_what_is_ticked_or_the_lit_row_when_nothing_is(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, pick(three(), true, false));
    // Nothing is ticked: it answers with the row that it was pressed on.
    cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.run(1, true, false, window, cx))).unwrap();
    assert_eq!(*heard.borrow(), [picked(&["b"], None)]);
    heard.borrow_mut().clear();
    // Something is ticked: it answers with that, from any row.
    press(cx, handle, &palette, "enter");
    cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.run(2, true, false, window, cx))).unwrap();
    assert_eq!(*heard.borrow(), [picked(&["a"], None)]);
}

#[gpui_kit::test]
fn what_the_plugin_ticked_to_begin_with_is_ticked_in_a_list_of_many(cx: &mut TestAppContext) {
    let mut items = three();
    items[0].selected = true;
    items[2].selected = true;
    let (_guard, handle, palette, heard) = open(cx, pick(items, true, false));
    assert_eq!(cx.update(|cx| palette.read(cx).ticked_ids()), ["a", "c"]);
    assert_eq!(choices(cx, &palette).last(), Some(&Choice::PromptDone), "the row that ends the list is there from the start");
    press(cx, handle, &palette, "up enter");
    assert_eq!(*heard.borrow(), [picked(&["a", "c"], None)]);
}

#[gpui_kit::test]
fn words_that_are_typed_stand_last_and_answer_in_place_of_a_row_only_when_the_question_allows_them(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, pick(three(), false, true));
    assert_eq!(choices(cx, &palette).len(), 3, "nothing is typed, so there are no words to take");
    type_words(cx, handle, &palette, "zzz");
    assert_eq!(choices(cx, &palette), [Choice::PromptOther], "nothing is found, so the words are all there is, and the keys are on them");
    press(cx, handle, &palette, "enter");
    assert_eq!(*heard.borrow(), [picked(&[], Some("zzz"))]);

    // With rows found, the words stand after them and the best match is still the lit row.
    heard.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.set_query("", window, cx))).unwrap();
    type_words(cx, handle, &palette, "al");
    assert_eq!(choices(cx, &palette), [Choice::PromptItem(0), Choice::PromptOther]);
    press(cx, handle, &palette, "down enter");
    assert_eq!(*heard.borrow(), [picked(&[], Some("al"))]);
}

#[gpui_kit::test]
fn a_question_that_did_not_allow_words_of_the_persons_own_lists_none_whatever_is_typed(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, pick(three(), false, false));
    type_words(cx, handle, &palette, "zzz");
    assert!(choices(cx, &palette).is_empty(), "nothing is found and nothing else is offered");
    press(cx, handle, &palette, "enter");
    assert!(heard.borrow().is_empty(), "and Return on nothing answers nothing");
}

#[gpui_kit::test]
fn in_a_list_of_many_the_typed_words_are_answered_with_the_rows_that_are_ticked(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, pick(three(), true, true));
    press(cx, handle, &palette, "enter");
    type_words(cx, handle, &palette, "zzz");
    assert_eq!(choices(cx, &palette), [Choice::PromptOther, Choice::PromptDone], "the ticked rows are not found by the words, and what ends the list stands after the words");
    press(cx, handle, &palette, "enter");
    assert_eq!(*heard.borrow(), [picked(&["a"], Some("zzz"))]);
}

#[gpui_kit::test]
fn a_list_with_nothing_in_it_says_what_it_is_for_until_words_are_typed(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, pick(Vec::new(), false, true));
    assert!(told(cx, &palette).contains("nothing: Nothing to choose from"), "{}", told(cx, &palette));
    assert!(!cx.update(|cx| palette.read(cx).is_projects()), "it has a note, as the list of the projects has, and is not that list");
    type_words(cx, handle, &palette, "mine");
    press(cx, handle, &palette, "enter");
    assert_eq!(*heard.borrow(), [picked(&[], Some("mine"))]);
}

#[gpui_kit::test]
fn escape_is_the_usual_dismiss_and_answers_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, pick(three(), true, true));
    press(cx, handle, &palette, "enter escape");
    assert_eq!(*heard.borrow(), [Heard::Dismiss], "the window turns it into `cancelled`");
}

#[gpui_kit::test]
fn a_list_of_the_largest_size_narrows_and_the_row_that_ends_it_is_one_step_back_from_the_first(cx: &mut TestAppContext) {
    let items: Vec<PromptItem> = (0..2000).map(|at| item(&format!("id-{at}"), &format!("Item number {at}"), "")).collect();
    let (_guard, handle, palette, heard) = open(cx, pick(items, true, false));
    assert_eq!(choices(cx, &palette).len(), 2000);
    type_words(cx, handle, &palette, "number 1999");
    assert_eq!(choices(cx, &palette).first(), Some(&Choice::PromptItem(1999)));
    press(cx, handle, &palette, "enter");
    cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.set_query("", window, cx))).unwrap();
    assert_eq!(choices(cx, &palette).len(), 2001, "the 2000 rows and the one that ends the list");
    press(cx, handle, &palette, "up enter");
    assert_eq!(*heard.borrow(), [picked(&["id-1999"], None)]);
}

#[gpui_kit::test]
fn the_picture_the_plugin_named_is_the_rows_and_a_row_with_none_has_the_lists_own(cx: &mut TestAppContext) {
    let mut items = three();
    items[1].icon = "folder".into();
    let mut spec = pick(items, false, false);
    spec.icon_of = |name| if name == "folder" { assets::FOLDER } else { assets::ZAP };
    let (_guard, _handle, palette, _heard) = open(cx, spec);
    let icons: Vec<&'static str> = cx.update(|cx| palette.read(cx).rows.iter().map(|row| icon_of(&row.entry)).collect());
    assert_eq!(icons[1], assets::FOLDER, "the name that the plugin gave is the picture of that row");
    assert_eq!(icons[0], icon_for(&Choice::PromptItem(0)));
    assert_eq!(icons[2], icons[0]);
}

fn quiet(title: &str) -> PromptItem {
    PromptItem { id: "fact".into(), title: title.into(), quiet: true, ..PromptItem::default() }
}

/// The card of an Automation that an agent asks for, as the server sends it: the two rows that answer, then the lines that only say.
fn a_card() -> Vec<PromptItem> {
    vec![item("no", "Not now", "Nothing changes"), PromptItem { quick: true, ..item("yes", "Make it", "") }, quiet("It will start by itself"), quiet("When: every 20 minutes")]
}

#[gpui_kit::test]
fn lines_that_are_only_read_are_no_rows_and_the_rows_keep_the_places_of_their_items(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, pick(a_card(), false, false));
    assert_eq!(choices(cx, &palette), [Choice::PromptItem(0), Choice::PromptItem(1)], "a line that is only read is no row, so no key stops on it");
    let said = told(cx, &palette);
    assert!(said.contains("note: It will start by itself\n") && said.contains("note: When: every 20 minutes\n"), "{said}");
    // The keys begin on the first row, and what that takes is the answer by its own id.
    press(cx, handle, &palette, "enter");
    assert_eq!(*heard.borrow(), [picked(&["no"], None)]);
}

#[gpui_kit::test]
fn a_list_that_has_no_such_lines_and_no_quick_row_says_none_of_them(cx: &mut TestAppContext) {
    let (_guard, _handle, plain, _heard) = open(cx, pick(three(), false, false));
    let said = told(cx, &plain);
    assert!(!said.contains("note:") && !said.contains("keys:"), "{said}");
}

#[gpui_kit::test]
fn a_quick_row_means_nothing_in_a_list_of_many(cx: &mut TestAppContext) {
    let (_guard, _handle, many, _heard) = open(cx, pick(a_card(), true, false));
    assert!(!told(cx, &many).contains("keys:"));
}

#[gpui_kit::test]
fn the_quick_row_is_what_the_second_way_takes_from_any_row_and_the_line_under_the_rows_says_what_each_key_does(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, pick(a_card(), false, false));
    let said = told(cx, &palette);
    assert!(said.contains("keys: \u{21b5} not now \u{b7} ") && said.contains(" make it\n"), "on Not now: Enter is not now and the second key is the yes: {said}");
    // ⌘↵ on the lit row `Not now` is a yes: the one deliberate way to it that is not a move onto the row.
    cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.run(0, true, false, window, cx))).unwrap();
    assert_eq!(*heard.borrow(), [picked(&["yes"], None)]);
    heard.borrow_mut().clear();
    // On the yes itself the line says only what Enter does.
    press(cx, handle, &palette, "down");
    let said = told(cx, &palette);
    assert!(said.contains("keys: \u{21b5} make it\n") && !said.contains(" \u{b7} "), "{said}");
    press(cx, handle, &palette, "enter");
    assert_eq!(*heard.borrow(), [picked(&["yes"], None)]);
}
