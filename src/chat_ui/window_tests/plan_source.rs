//! The plan of the card that asks to approve it, as the Markdown it was written in (b3657). Cursor's plan editor has two modes, `Preview` and `Markdown`, and a key (Shift-Command-V) that goes from one to
//! the other. The card sets a plan as rows or as words (`ask_card::plan_body`); the word in its head (`Markdown` while the plan is set, `Preview` while it is the source: `chat-ask-plan-mode-N`) and the
//! key, with the keyboard on the card, show the lines as they were written (`chat-ask-plan-source-N`), cut at the same first screenful as the plan is, with the same `show all`. No agent runs.

use super::permit_card::asked as permission_asked;
use super::*;

/// A plan that reads as steps, with a heading over them and a bullet after them, and one that is only words.
const STEPS: &str = "# Tidy the parser\n\n1. Read `src/parse.rs`\n2. Split `parse` in two\n3. Run the tests\n\n- keep the output stable";
const WORDS: &str = "I will read the file, change it, and run the tests.";

/// The permission of Claude Code's `ExitPlanMode`, with the plan as the engine tells it.
fn approve(plan: &str) -> Event {
    Event::Ask {
        id: 9,
        what: AskKind::Permission,
        title: "Approve Plan".into(),
        details: plan.lines().filter(|line| !line.trim().is_empty()).map(|line| chat::Detail::Output(line.to_string())).collect(),
        offers: vec!["Yes, and auto-accept edits".into(), "Yes, and manually approve edits".into(), "No, keep planning".into()],
        shape: chat::Shape { ways: vec!["allow_always".into(), "allow_once".into(), "reject_once".into()], plan: Some(plan.into()), ..Default::default() },
    }
}

/// A window whose card asks to approve `plan`, with no motion in the fold of the plan.
fn asked(cx: &mut TestAppContext, plan: &str) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    forget_told();
    let said = vec![Event::User { text: "plan it".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }, approve(plan)];
    let (guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.ask.motion = Some(false);
            view.ask_sync(window, cx)
        })
    })
    .unwrap();
    (guard, handle, view)
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap()
}

/// Whether the card sets the plan as the rows of its steps.
fn as_rows(boxes: &Boxes) -> bool {
    !names_with(boxes, "chat-ask-plan-step-9-").is_empty()
}

#[gpui_kit::test]
fn a_plan_that_reads_as_steps_is_set_as_rows_and_the_word_in_the_head_shows_its_markdown_and_back(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = asked(cx, STEPS);
    let set = drawn(cx, handle);
    assert!(as_rows(&set), "the steps are drawn as rows: {:?}", names_with(&set, "chat-ask-"));
    assert!(set.contains_key("chat-ask-plan-mode-9"), "the head has the word that goes to the Markdown: {:?}", names_with(&set, "chat-ask-"));
    assert!(!set.contains_key("chat-ask-plan-source-9"));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-ask-plan-mode-9")).unwrap();
    let source = drawn(cx, handle);
    assert!(!as_rows(&source), "no row of the steps is drawn now: {:?}", names_with(&source, "chat-ask-"));
    assert!(source.contains_key("chat-ask-plan-source-9"), "the lines as they were written are: {:?}", names_with(&source, "chat-ask-"));
    assert!(source.contains_key("chat-ask-9-plan"), "in the block that the plan is in: {:?}", names_with(&source, "chat-ask-"));
    assert!(source.contains_key("chat-ask-plan-mode-9"), "and the word is in the head still, going back");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-ask-plan-mode-9")).unwrap();
    let again = drawn(cx, handle);
    assert!(as_rows(&again) && !again.contains_key("chat-ask-plan-source-9"), "the steps are rows again: {:?}", names_with(&again, "chat-ask-"));
}

#[gpui_kit::test]
fn a_plan_that_is_only_words_has_its_markdown_too(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = asked(cx, WORDS);
    let set = drawn(cx, handle);
    assert!(set.contains_key("chat-ask-9-plan") && set.contains_key("chat-ask-plan-mode-9"), "the words are in their well, with the word in the head: {:?}", names_with(&set, "chat-ask-"));
    assert!(!set.contains_key("chat-ask-plan-source-9"));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-ask-plan-mode-9")).unwrap();
    let source = drawn(cx, handle);
    assert!(source.contains_key("chat-ask-plan-source-9") && source.contains_key("chat-ask-9-plan"), "{:?}", names_with(&source, "chat-ask-"));
}

#[gpui_kit::test]
fn shift_command_v_with_the_keyboard_on_the_card_goes_from_one_to_the_other_and_in_the_field_of_the_message_it_is_still_the_paste_of_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = asked(cx, STEPS);
    drawn(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| window.focus(&view.ask.focus, cx));
        window.press("cmd-shift-v", cx);
    })
    .unwrap();
    assert!(drawn(cx, handle).contains_key("chat-ask-plan-source-9"), "Shift-Command-V with the keyboard on the card shows the Markdown");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| window.focus(&view.ask.focus, cx));
        window.press("cmd-shift-v", cx);
    })
    .unwrap();
    let back = drawn(cx, handle);
    assert!(as_rows(&back) && !back.contains_key("chat-ask-plan-source-9"), "and the second press goes back to the steps");
    // With the keyboard in the field of the message the chord is the paste of words as they are, and the card has no part in it.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        window.press("cmd-shift-v", cx);
    })
    .unwrap();
    assert!(!drawn(cx, handle).contains_key("chat-ask-plan-source-9"), "the field's own chord is not the card's");
    assert!(said_so().is_empty(), "and the question was not answered: {:?}", said_so());
}

#[gpui_kit::test]
fn a_card_with_no_plan_has_no_word_for_it_and_the_key_is_nobodys(cx: &mut TestAppContext) {
    forget_told();
    let (_guard, handle, _terminal, view) = permission_asked(cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(names_with(&boxes, "chat-ask-plan-mode-").is_empty(), "a permission with no plan has no word for it: {:?}", names_with(&boxes, "chat-ask-"));
        view.update(cx, |view, cx| window.focus(&view.ask.focus, cx));
        window.press("cmd-shift-v", cx);
        let boxes = drawn_at(window, cx, 860.0);
        assert!(names_with(&boxes, "chat-ask-plan-source-").is_empty(), "the key found no plan to show: {:?}", names_with(&boxes, "chat-ask-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_markdown_of_a_long_plan_is_cut_where_the_plan_is_and_has_the_same_show_all(cx: &mut TestAppContext) {
    let long: String = (1..=60).map(|n| format!("{n}. {}", "x".repeat(40))).collect::<Vec<_>>().join("\n");
    let (_guard, handle, _view) = asked(cx, &long);
    let set = drawn(cx, handle);
    assert!(set.contains_key("chat-ask-9-plan-all"), "a plan of sixty lines has the button that shows all of it: {:?}", names_with(&set, "chat-ask-"));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-ask-plan-mode-9")).unwrap();
    let cut = drawn(cx, handle);
    assert!(cut.contains_key("chat-ask-plan-source-9"), "its Markdown is drawn: {:?}", names_with(&cut, "chat-ask-"));
    assert!(cut.contains_key("chat-ask-9-plan-all"), "and has the same `show all`: {:?}", names_with(&cut, "chat-ask-"));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-ask-9-plan-all")).unwrap();
    let whole = drawn(cx, handle);
    // The Markdown is cut at the first screenful, and the button opens the rest of it: the block is far taller than it was.
    assert!(whole["chat-ask-9-plan"].3 > cut["chat-ask-9-plan"].3 + 100.0, "{:?} against {:?}", whole["chat-ask-9-plan"], cut["chat-ask-9-plan"]);
    assert!(whole.contains_key("chat-ask-plan-source-9"), "the choice of the Markdown stays while the rest is opened");
}
