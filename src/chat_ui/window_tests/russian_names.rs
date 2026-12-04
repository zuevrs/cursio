//! A box of the Thread that is named by what it says has the same name in a window that speaks Russian as in one that speaks English, so a script reads the Thread by one set of names in every
//! language (`probe::slug` asks for the English of the words). Two places stand for the rest, each named by a whole text of the table: the mark under a message that waits for the agent, and the
//! banner over the field while a message that waited is changed.

use super::edit_and_revert::drawn_at;
use super::held_messages::{on_its_way, say};
use super::live_waits::drawn;
use super::*;
use crate::chat::Event;
use crate::i18n::{self, Lang};
use crate::widgets;

#[gpui_kit::test]
fn the_mark_of_a_message_that_waits_for_the_agent_is_named_in_russian_as_in_english(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let words = "Waiting for the agent";
    assert_ne!(i18n::text(words), words, "{words} has a Russian row, so the window draws it in other letters than its name is made of");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, on_its_way());
    drawn(cx, handle, &view, 860.0, 900.0);
    cx.update_window(handle, |_, window, cx| say(&view, "first words", window, cx)).unwrap();
    let marked = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(
        marked.contains_key("chat-early-mark-0") && marked.contains_key("chat-early-says-waiting-for-the-agent"),
        "the mark of a message that waits is named by the English of its words: {:?}",
        marked.keys().collect::<Vec<_>>()
    );
}

#[gpui_kit::test]
fn the_banner_of_a_message_that_is_being_changed_is_named_in_russian_as_in_english(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let words = "Editing queued message";
    assert_ne!(i18n::text(words), words, "{words} has a Russian row, so the window draws it in other letters than its name is made of");
    let user = |text: &str, queued: bool| Event::User { text: text.into(), queued, files: Vec::new() };
    let told = vec![user("Running turn", false), Event::Working { doing: Some("Inspecting".into()), secs: 3 }, user("one", true), user("two", true)];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), Vec::new(), window, cx));
        let open = drawn_at(window, cx, 900.0);
        assert!(
            open.contains_key("chat-edit-banner") && open.contains_key("chat-edit-says-editing-queued-message"),
            "the banner of a change is named by the English of its words: {:?}",
            names_with(&open, "chat-edit")
        );
    })
    .unwrap();
}
