//! The chip of a command or a skill that is CHOSEN from the list of a `/` (b3283): the picked `/review` or `/tidy` stands in the words as one chip with a slash before its name, the
//! words it stands for are the words that were written before (`/review `), and the way the agent is told does not change. A command that only the window has (`/plan`, `/model`) acts at once and leaves no chip; a command that is typed whole by hand stays words. What a chip says when it is rested on is `tests/prompt_chips_model.rs`.

use super::format_keys::{press, select};
use super::menus_and_slash::{claude_settings, slash_window};
use super::*;
use std::ops::Range;

/// A Claude Thread whose agent lists one command of its own, `/review`, and whose Library has one skill, `/tidy`.
fn with_commands(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let commands = vec![crate::chat::Command { name: "review".into(), about: "Review a change".into(), hint: None }];
    let (guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default"), Event::Commands { items: commands }]);
    cx.update(crate::app::bind_keys);
    view.update(cx, |view, _| {
        view.mentions.skills = Some(Arc::new(vec![chat_offer::Skill {
            name: "tidy".into(),
            about: "Tidy the folder".into(),
            badge: "Project".into(),
            path: PathBuf::from("/nowhere/tidy.md"),
            foreign: false,
        }]));
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
    })
    .unwrap();
    (guard, handle, view)
}

/// The words that a hand has typed in the empty field, and the offers made for them.
fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.insert(text.to_string(), window, cx);
            })
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn offered(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows).unwrap_or_default())
}

fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, title: &str) {
    let at = offered(cx, view).iter().position(|row| row == title).unwrap_or_else(|| panic!("{title} is offered: {:?}", offered(cx, view)));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx))).unwrap();
    cx.run_until_parked();
}

/// The chips that the field holds: the id of each, where it stands in the words, and the name that it shows.
fn chips(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(String, Range<usize>, String)> {
    cx.update(|cx| {
        view.read(cx).composer.read(cx).tokens().iter().map(|span| (span.token().id().to_string(), span.range(), span.token().label().to_string())).collect()
    })
}

fn words_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

#[gpui_kit::test]
fn a_command_of_the_agent_that_is_chosen_is_a_chip_with_a_slash_and_the_words_are_what_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_commands(cx);
    typed(cx, handle, &view, "/rev");
    choose(cx, handle, &view, "/review");
    assert_eq!(words_of(cx, &view), "/review ", "the agent is told the words that it always was");
    assert_eq!(chips(cx, &view), [("command:review".to_string(), 0..8, "/review".to_string())]);
    cx.update_window(handle, |_, window, cx| {
        let drawn = frames_of(window, cx);
        assert!(drawn.contains_key("chat-chip-0"), "the chip is drawn: {:?}", drawn.keys().filter(|name| name.starts_with("chat-chip")).collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_skill_of_the_library_is_a_chip_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_commands(cx);
    typed(cx, handle, &view, "/tid");
    choose(cx, handle, &view, "/tidy");
    assert_eq!(words_of(cx, &view), "/tidy ");
    assert_eq!(chips(cx, &view), [("skill:tidy".to_string(), 0..6, "/tidy".to_string())]);
    cx.update(|cx| assert!(view.read(cx).attached().is_empty(), "this agent knows its own skill by its name"));
}

#[gpui_kit::test]
fn a_command_that_only_the_window_has_acts_at_once_and_leaves_no_chip(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_commands(cx);
    typed(cx, handle, &view, "/pla");
    choose(cx, handle, &view, "/plan");
    assert!(chips(cx, &view).is_empty(), "a command of the window's own is run and not written: {:?}", chips(cx, &view));
}

#[gpui_kit::test]
fn one_backspace_after_a_command_chip_takes_the_whole_command_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_commands(cx);
    typed(cx, handle, &view, "/rev");
    choose(cx, handle, &view, "/review");
    cx.update(|cx| select(&view, 8..8, cx));
    press(cx, handle, "backspace");
    assert_eq!(words_of(cx, &view), "", "the chip goes whole, with its slash and its space");
    assert!(chips(cx, &view).is_empty());
}

#[gpui_kit::test]
fn a_command_that_is_typed_whole_by_hand_stays_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_commands(cx);
    typed(cx, handle, &view, "/review the diff");
    assert_eq!(words_of(cx, &view), "/review the diff");
    assert!(chips(cx, &view).is_empty(), "nothing was chosen, so nothing is a chip");
}
