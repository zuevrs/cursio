//! `/btw question` and `/side question` typed in the Thread's field (b2426). The card of the side opens with the words as its question, as the door of `Ask on the side` opens it, and the
//! question goes to the side when it is up; the words leave the Thread's field as a message that was sent does, and nothing of it is the Thread's (it has neither the question nor
//! the answer). Where no side can be asked of this Thread the Thread says why in one quiet line and the words stay in the field, since nothing was done with them.

use super::*;

const QUESTION: &str = "which file starts it?";

fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| write_and_send(view, text, window, cx)).expect("the window is open");
}

fn draft(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

fn side_is_open(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).side_is_open())
}

/// What the card's field holds, when a card is open.
fn card_field(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).side_field(cx).map(|field| field.read(cx).value().to_string()))
}

fn notes(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| quiet_notes(terminal, cx))
}

/// Types as the input method would, where the keyboard is: whether it was the card's field (the Thread's own field has what is not).
fn type_where_the_keyboard_is(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text(words, window, cx))).expect("the window is open");
}

/// The menu of `/` over a Thread that has no skills (the folders of the agents are read from the home of whoever runs the test), with `text` typed in the field.
fn menu_for(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) -> Option<Vec<String>> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| {
            view.mentions.skilling = false;
            view.mentions.skills = Some(Arc::new(Vec::new()));
        });
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        view.update(cx, |view, cx| view.add_text(text, window, cx));
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows))
}

#[gpui_kit::test]
fn a_typed_btw_opens_the_card_with_the_question_and_it_goes_to_the_side_when_the_side_is_up(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    let had = what_the_thread_has(cx, &terminal);
    forget_told();
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    assert!(side_is_open(cx, &view), "the card of the side is open");
    assert_eq!(phase(cx, &view), Some(("starting", None)));
    assert_eq!(card_field(cx, &view).as_deref(), Some(QUESTION), "the question is in the card's field, where it waits for the side");
    assert!(said_so().is_empty(), "nothing goes to a side that is not up, and nothing to the Thread: {:?}", said_so());
    assert_eq!(draft(cx, &view), "", "the words left the Thread's field, as a message that was sent does");
    // The side comes up: the question goes by itself, once.
    side_hears(cx, &standing, hello("s2"));
    assert_eq!(said_so(), [Input::Say { text: QUESTION.into(), files: Vec::new() }], "one thing was said, and it is the question");
    assert_eq!(what_the_thread_has(cx, &terminal), had, "the Thread has neither the question nor the answer");
}

#[gpui_kit::test]
fn a_bare_side_opens_the_card_for_a_question_and_the_keyboard_is_in_its_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    forget_told();
    send(cx, handle, &view, "/side");
    assert!(side_is_open(cx, &view));
    assert_eq!(draft(cx, &view), "");
    // What is typed next is the card's: the keyboard was taken to it and the Thread's field has none of it.
    type_where_the_keyboard_is(cx, handle, &view, QUESTION);
    assert_eq!(card_field(cx, &view).as_deref(), Some(QUESTION));
    assert_eq!(draft(cx, &view), "");
    side_hears(cx, &standing, hello("s2"));
    assert!(said_so().is_empty(), "nothing waits, so nothing goes by itself: {:?}", said_so());
}

#[gpui_kit::test]
fn a_typed_btw_over_a_side_that_is_up_asks_it_at_once_and_there_is_one_side_for_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    forget_told();
    send(cx, handle, &view, "/btw and the other one?");
    assert_eq!(said_so(), [Input::Say { text: "and the other one?".into(), files: Vec::new() }], "the question goes to the side that is up, at once");
    assert_eq!(standing.borrow().lines.len(), 1, "one pane was started for the one side");
    assert_eq!(draft(cx, &view), "");
}

#[gpui_kit::test]
fn where_no_side_can_be_asked_the_thread_says_why_in_one_quiet_line_and_the_words_stay_in_the_field(cx: &mut TestAppContext) {
    // The agent did not say that it can fork a session.
    let (_guard, handle, terminal, view, standing) = thread(cx, false);
    forget_told();
    let typed = format!("/btw {QUESTION}");
    send(cx, handle, &view, &typed);
    assert!(!side_is_open(cx, &view), "no card");
    assert!(standing.borrow().lines.is_empty(), "and no pane was started for it");
    assert!(said_so().is_empty(), "the words are not for the model: {:?}", said_so());
    assert_eq!(draft(cx, &view), typed, "nothing was done with the words: they stay");
    assert_eq!(notes(cx, &terminal), ["Ask on the side: Claude did not say it can fork a session."]);
    // Return over the same words does not fill the Thread with the same line again.
    send(cx, handle, &view, &typed);
    assert_eq!(notes(cx, &terminal).len(), 1);
    // `/side` is the same door, and is told in the same words.
    send(cx, handle, &view, "/side");
    assert_eq!(notes(cx, &terminal).len(), 1, "the same reason is said once in a row");
    assert!(said_so().is_empty());
}

#[gpui_kit::test]
fn a_thread_that_has_said_nothing_yet_has_no_side_and_says_so(cx: &mut TestAppContext) {
    let events = vec![Event::Hello { who: "Claude".into(), cwd: work_folder(), ready: true, session: Some("s1".into()) }, Event::Forkable { can: true }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    forget_told();
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    assert!(!side_is_open(cx, &view));
    assert_eq!(notes(cx, &terminal), ["Ask on the side: nothing has been said in this Thread yet."]);
    assert_eq!(draft(cx, &view), format!("/btw {QUESTION}"));
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn files_in_the_message_are_not_asked_beside_and_the_words_and_the_files_stay_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    let file = crate::testkit::scratch::dir("typed-btw-files").join("notes.txt");
    std::fs::write(&file, "notes").expect("a file of the test's own");
    cx.update(|cx| view.update(cx, |view, cx| view.attach(std::slice::from_ref(&file), cx)));
    forget_told();
    send(cx, handle, &view, "/btw what is in it?");
    assert!(!side_is_open(cx, &view), "the side takes words, not files");
    assert!(standing.borrow().lines.is_empty());
    assert!(said_so().is_empty(), "{:?}", said_so());
    assert_eq!(draft(cx, &view), "/btw what is in it?");
    assert_eq!(cx.update(|cx| view.read(cx).files.len()), 1, "the file is still attached");
    assert_eq!(notes(cx, &terminal), ["Ask on the side: it takes words, not files."]);
}

#[gpui_kit::test]
fn the_slash_menu_lists_btw_where_a_side_can_be_asked_and_the_row_opens_the_card_with_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = thread(cx, true);
    let rows = menu_for(cx, handle, &view, "/bt").expect("the menu is up");
    assert_eq!(rows, ["/btw"]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx))).expect("the window is open");
    assert!(side_is_open(cx, &view), "the row opened the card");
    assert_eq!(draft(cx, &view), "", "the field is spent as the other rows that run do");
    // The keyboard is in the card, which is where the question is typed: it was not taken back to the Thread's field.
    type_where_the_keyboard_is(cx, handle, &view, QUESTION);
    assert_eq!(card_field(cx, &view).as_deref(), Some(QUESTION));
    assert_eq!(draft(cx, &view), "");
}

#[gpui_kit::test]
fn the_slash_menu_of_a_thread_that_cannot_be_asked_beside_has_no_btw(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = thread(cx, false);
    let rows = menu_for(cx, handle, &view, "/bt");
    assert!(rows.is_none_or(|rows| !rows.contains(&"/btw".to_string())), "a door that would only refuse is not listed");
}

#[gpui_kit::test]
fn a_bare_slash_lists_btw_among_the_windows_own_where_a_side_can_be_asked(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = thread(cx, true);
    let all = menu_for(cx, handle, &view, "/").expect("the menu is up");
    assert!(all.contains(&"/btw".to_string()), "a bare slash lists it where a side can be asked: {all:?}");
}

/// MEASURED (b2591, the owner's call): `/btw question` typed in a Thread that is not up yet (its agent is being started, or its session is being told again) is refused in the one quiet line that
/// every other refusal has, and the words stay in the field. It is not held for the Thread to come up, as the question typed into the card of a side that is still opening is (`held_question`):
/// a Thread that has said nothing yet refuses it for that reason at once, so the refusal and the wait would only differ for a Thread that goes back to an earlier session.
#[gpui_kit::test]
fn a_typed_btw_in_a_thread_that_is_not_up_yet_is_refused_in_one_quiet_line_and_the_words_stay_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    let typed = format!("/btw {QUESTION}");
    for (why, told) in [
        ("its session is being told again", vec![Event::Loading { total: 40 }]),
        ("the agent is being started", vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: work_folder(), ready: false, session: Some("s1".into()) }]),
    ] {
        cx.update(|cx| {
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&told, cx);
                cx.notify();
            })
        });
        forget_told();
        send(cx, handle, &view, &typed);
        assert!(!side_is_open(cx, &view), "{why}: no card");
        assert!(standing.borrow().lines.is_empty(), "{why}: and no pane was started for it");
        assert!(said_so().is_empty(), "{why}: the words are not for the model: {:?}", said_so());
        assert_eq!(draft(cx, &view), typed, "{why}: nothing was done with the words: they stay");
        assert_eq!(notes(cx, &terminal).last().map(String::as_str), Some("Ask on the side: the Thread is still opening."), "{why}");
    }
}
