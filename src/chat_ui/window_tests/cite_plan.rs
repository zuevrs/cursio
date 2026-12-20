//! The citations (`view_cite`) at the size of the example that they were asked for: the agent proposed a plan of ten steps, and the person agrees but for the second and the eighth. Both places are
//! selected and each gets a comment of its own, and everything goes in ONE message; the chip of each goes back to its own step, from the field and from the message that was sent; the chips and their places
//! survive a draft that is put aside and a message that is taken into its box and let go; and a chip whose step is not in the Thread any more says so, takes the list nowhere and leaves the field as it was.
//! No agent runs: the Thread is told by hand, and what the window says to the agent is read with `said_so`.

use super::at_citations::{back_in_the_field, chips, comment, made_of, place_of, quote};
use super::at_passages::{STEPS, plan_said, plan_step};
use super::draft_stash::{field, thread_of, write};
use super::*;
use crate::chat_ui::thread_refs::passages::Place;
use crate::cited::Whose;

/// What the Thread said: the person asked for a plan and the agent proposed it, and its turn is over.
fn plan_events() -> Vec<Event> {
    vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "Plan the move of the loader.".into(), queued: false, files: Vec::new() },
        Event::Said { text: plan_said(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The Thread with the plan, with the keyboard in the field, in a window tall enough to hold the whole plan: a selection is made and its bar drawn over words that are in sight.
fn plan_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let made = thread_of(cx, plan_events(), true);
    cx.update_window(made.1, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(1900.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    made
}

/// The step `number` as the window draws it, which is what a selection of it holds.
fn seen(number: usize) -> String {
    crate::chat_msgs::plain_seen(&plan_step(number))
}

/// The words that the list is taken to a step by: the first six of it, as the Thread draws them.
fn lead(number: usize) -> String {
    STEPS[number - 1].split_whitespace().take(6).collect::<Vec<_>>().join(" ")
}

/// The second and the eighth step are selected, in that order, and each gets its own comment.
fn two_commented_steps(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Vec<String> {
    quote(cx, handle, view, &seen(2), 0.2);
    quote(cx, handle, view, &seen(8), 0.8);
    comment(cx, handle, 0, "drop this step");
    comment(cx, handle, 1, "do this one last");
    chips(cx, view)
}

/// The message that the person's words and `files` make once the agent has told it back, and where it stands among the items of the Thread.
fn told_back(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, text: &str, files: &[String]) -> usize {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: text.into(), queued: false, files: files.to_vec() }], cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    cx.run_until_parked();
    cx.update(|cx| terminal.read(cx).chat().expect("a Thread").items.iter().rposition(|item| matches!(item, Item::User { .. }))).expect("the message is there")
}

/// A press of the pointer on the chip `at` of the message `ix` that was sent.
fn press_sent_chip(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize, at: usize) {
    cx.update_window(handle, |_, window, cx| super::edit_and_revert::click_named(window, cx, &format!("user-file-{}", ix * 100 + at))).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_second_and_the_eighth_step_of_a_plan_are_two_commented_chips_that_go_in_one_message(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = plan_thread(cx);
    write(cx, handle, &view, "I agree with the plan but for two steps");
    let files = two_commented_steps(cx, handle, &view);
    assert_eq!(files.len(), 2, "one chip for each place: {files:?}");
    let (second, eighth) = (made_of(&files[0]), made_of(&files[1]));
    assert_eq!((second.cited.text.as_str(), second.cited.whose, second.cited.comment.as_str()), (seen(2).as_str(), Whose::Reply, "drop this step"));
    assert_eq!((eighth.cited.text.as_str(), eighth.cited.whose, eighth.cited.comment.as_str()), (seen(8).as_str(), Whose::Reply, "do this one last"));
    assert!(second.cited.text.contains("Note under step 2") && eighth.cited.text.contains("Note under step 8"), "each is its step with the note that stands under it, whole");
    // The first paragraph of the answer is the line before the steps, so the second step is its third paragraph, and the eighth its ninth.
    assert_eq!(place_of(cx, &terminal, &files[0]), Place::At { item: 1, part: 2, parts: 1 });
    assert_eq!(place_of(cx, &terminal, &files[1]), Place::At { item: 1, part: 8, parts: 1 });
    assert_eq!(field(cx, &view), "I agree with the plan but for two steps", "what the person wrote is as it was");
    // ONE message: their words, and the two chips as its files in the order they were put in; the field has none left, and nothing was said before.
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.run_until_parked();
    let told = said_so();
    assert_eq!(told.len(), 1, "one message was said: {told:?}");
    assert!(matches!(&told[0], chat::Input::Say { text, files: sent } if text == "I agree with the plan but for two steps" && *sent == files), "{told:?}");
    assert!(chips(cx, &view).is_empty() && field(cx, &view).is_empty());
}

#[gpui_kit::test]
fn each_chip_of_the_message_that_was_sent_goes_back_to_its_own_step_and_back_leaves_the_field_with_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = plan_thread(cx);
    write(cx, handle, &view, "I agree but for two steps");
    let files = two_commented_steps(cx, handle, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.run_until_parked();
    let ix = told_back(cx, &terminal, &view, "I agree but for two steps", &files);
    assert!(!cx.update(|cx| view.read(cx).cite_returns()), "nothing took the list anywhere yet");
    // The chip of the eighth step first, the one that is second in the message: the list is taken to the eighth and not to the second, and it is lit where it was said.
    press_sent_chip(cx, handle, ix, 1);
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!((view.lit_item(), view.hit_word(), view.hit_nth()), (Some(1), lead(8).as_str(), 0), "the plan is lit at the eighth step");
        assert!(view.cite_returns(), "Back has somewhere to put the list");
    });
    assert!(cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.cite_back(window, cx))).unwrap(), "Back was this one's");
    cx.update_window(handle, |_, window, cx| assert!(view.read(cx).focus.is_focused(window), "the keyboard is in the field again")).unwrap();
    // The chip of the second step is its own.
    press_sent_chip(cx, handle, ix, 0);
    cx.update(|cx| assert_eq!((view.read(cx).lit_item(), view.read(cx).hit_word()), (Some(1), lead(2).as_str()), "and the second goes to the second"));
    // Nothing of this was said to the agent: the only message that went is the one that was sent.
    assert_eq!(said_so().len(), 1, "{:?}", said_so());
}

#[gpui_kit::test]
fn a_selection_over_two_steps_is_one_chip_that_goes_back_to_the_first_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = plan_thread(cx);
    let words = format!("{}\n\n{}", seen(2), seen(3));
    quote(cx, handle, &view, &words, 0.3);
    let files = chips(cx, &view);
    assert_eq!(files.len(), 1, "one passage, though it takes two paragraphs: {files:?}");
    assert_eq!(made_of(&files[0]).cited.text, words, "the words are the two steps as they were picked");
    assert!(matches!(place_of(cx, &terminal, &files[0]), Place::At { item: 1, part: 2, .. }), "and it stands where its first paragraph does");
    cx.update(|cx| view.update(cx, |view, cx| view.jump_to_cite(&files[0], cx)));
    cx.update(|cx| assert_eq!((view.read(cx).lit_item(), view.read(cx).hit_word()), (Some(1), lead(2).as_str())));
}

#[gpui_kit::test]
fn the_chips_of_a_plan_come_back_from_a_draft_with_their_comments_and_each_still_goes_to_its_step(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("cite-plan-draft");
    let (_guard, handle, _terminal, view) = plan_thread(cx);
    write(cx, handle, &view, "words that wait");
    let kept = two_commented_steps(cx, handle, &view);
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    // The Thread comes up again with a field that has nothing in it yet, and reads what was kept.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.files.clear();
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
    assert_eq!(chips(cx, &view), kept, "the same files, in the same order");
    assert_eq!(field(cx, &view), "words that wait");
    assert_eq!((made_of(&kept[0]).cited.comment.as_str(), made_of(&kept[1]).cited.comment.as_str()), ("drop this step", "do this one last"), "each with its own comment");
    forget_told();
    for (at, number) in [(1, 8), (0, 2)] {
        cx.update(|cx| view.update(cx, |view, cx| view.jump_to_cite(&kept[at], cx)));
        cx.update(|cx| assert_eq!((view.read(cx).lit_item(), view.read(cx).hit_word()), (Some(1), lead(number).as_str()), "chip {at} goes to step {number}"));
        assert!(cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.cite_back(window, cx))).unwrap(), "Back was this chip's");
        cx.update_window(handle, |_, window, _| assert_eq!(crate::controls::stop_here(window), Some(format!("chat-cite-{at}")), "the keyboard is on the chip that was pressed")).unwrap();
    }
    assert!(said_so().is_empty(), "nothing was said to the agent by any of it");
}

#[gpui_kit::test]
fn a_message_that_is_taken_into_its_box_and_let_go_keeps_its_chips_and_each_still_goes_to_its_step(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = plan_thread(cx);
    let files = two_commented_steps(cx, handle, &view);
    let ix = told_back(cx, &terminal, &view, "I agree but for two steps", &files);
    // The box that edits it has both chips; one is taken off in it, and the box is let go: the message is as it was said, with both.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            assert!(view.open_edit(ix, window, cx), "the message can be edited");
            assert_eq!(view.editing.as_ref().map(|edit| edit.files.clone()), Some(files.clone()), "its chips ride in the box");
            view.edit_drop(0, cx);
            assert_eq!(view.editing.as_ref().map(|edit| edit.files.len()), Some(1));
            view.close_edit(Some(window), cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    let sent = cx.update(|cx| terminal.read(cx).chat().and_then(|log| log.items.get(ix).cloned()));
    assert!(matches!(&sent, Some(Item::User { files: kept, .. }) if *kept == files), "the message that was said still has both chips: {sent:?}");
    press_sent_chip(cx, handle, ix, 0);
    cx.update(|cx| assert_eq!((view.read(cx).lit_item(), view.read(cx).hit_word()), (Some(1), lead(2).as_str()), "a chip of the message goes to its step as it did"));
}

#[gpui_kit::test]
fn a_step_that_the_thread_does_not_say_any_more_shows_nothing_arms_no_back_and_leaves_the_draft_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = plan_thread(cx);
    quote(cx, handle, &view, &seen(8), 0.8);
    comment(cx, handle, 0, "do this one last");
    back_in_the_field(cx, handle, &view);
    write(cx, handle, &view, "my own words about the plan");
    cx.update(|cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_selected_range(3..9, cx))));
    let before = draft_of(cx, &view);
    assert_eq!(before.1, 3..9, "the caret is where the person left it");
    let path = chips(cx, &view)[0].clone();
    // The Thread is told again without the plan: the step is gone from it.
    let again = [Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }, Event::User { text: "Another start".into(), queued: false, files: Vec::new() }];
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&again, cx)));
    forget_told();
    cx.update(|cx| view.update(cx, |view, cx| view.jump_to_cite(&path, cx)));
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(view.read(cx).lit_item(), None, "nothing is lit in its place");
        let said = terminal.read(cx).chat().is_some_and(|log| log.items.iter().any(|item| matches!(item, Item::Note { text, .. } if text.contains("cited passage"))));
        assert!(said, "a note says that it is not there");
        assert!(!view.read(cx).cite_returns(), "and Back has nothing to go back from, for the list was taken nowhere");
    });
    assert_eq!(draft_of(cx, &view), before, "the words, the caret and the chip are as they were");
    assert!(said_so().is_empty(), "nothing was said to the agent");
    // The Thread has the plan again (it is told once more): the same chip goes to its step, and now Back has somewhere to go.
    let mut replay = vec![Event::Reset];
    replay.extend(plan_events());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&replay, cx)));
    cx.update(|cx| view.update(cx, |view, cx| view.jump_to_cite(&path, cx)));
    cx.run_until_parked();
    cx.update(|cx| assert_eq!((view.read(cx).lit_item(), view.read(cx).hit_word(), view.read(cx).cite_returns()), (Some(1), lead(8).as_str(), true)));
}

/// The draft as a person has it: the words, where the caret is in them and the chips, in order.
fn draft_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (String, std::ops::Range<usize>, Vec<String>) {
    cx.update(|cx| (view.read(cx).draft(cx), view.read(cx).composer.read(cx).selected_range(), view.read(cx).attached()))
}

#[gpui_kit::test]
fn a_message_that_the_agent_tells_again_with_its_chips_has_each_go_to_its_step_and_back_leaves_the_field_with_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = plan_thread(cx);
    write(cx, handle, &view, "I agree but for two steps");
    let files = two_commented_steps(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.run_until_parked();
    // The agent is started again and tells the session from its beginning: the plan, then the message with the chips that were put back where its block of words stood (`cited::sent`), then what the agent
    // said to it. The rows are made again, and every chip is the file that it was.
    let mut again = vec![Event::Reset];
    again.extend(plan_events());
    again.push(Event::User { text: "I agree but for two steps".into(), queued: false, files: files.clone() });
    again.push(Event::Said { text: "Understood.".into(), fresh: true });
    again.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&again, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    cx.run_until_parked();
    let ix = cx.update(|cx| terminal.read(cx).chat().expect("a Thread").items.iter().rposition(|item| matches!(item, Item::User { .. }))).expect("the message is there");
    let told = cx.update(|cx| terminal.read(cx).chat().and_then(|log| log.items.get(ix).cloned()));
    assert!(matches!(&told, Some(Item::User { files: held, .. }) if *held == files), "the message stands with both chips and no block of words: {told:?}");
    forget_told();
    for (at, number) in [(1, 8), (0, 2)] {
        assert!(!cx.update(|cx| view.read(cx).cite_returns()), "nothing took the list anywhere yet");
        press_sent_chip(cx, handle, ix, at);
        cx.update(|cx| {
            let view = view.read(cx);
            assert_eq!((view.lit_item(), view.hit_word(), view.hit_nth()), (Some(1), lead(number).as_str(), 0), "chip {at} goes to step {number} of the plan that was told again");
            assert!(view.cite_returns(), "Back has somewhere to put the list");
        });
        assert!(cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.cite_back(window, cx))).unwrap(), "Back was this one's");
        cx.update_window(handle, |_, window, cx| assert!(view.read(cx).focus.is_focused(window), "the keyboard is in the field again")).unwrap();
    }
    assert!(said_so().is_empty(), "nothing of this was said to the agent");
}
