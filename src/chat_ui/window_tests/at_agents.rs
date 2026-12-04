//! `@agent-` (the subagents that the person keeps as files for Claude Code, `chat_offer::AGENT_HINT`): the way to name one among the ways of an `@` in a Thread of Claude Code and nowhere
//! else, the list that follows the word, and what a chosen row is: the words `@agent-NAME ` in the field, no chip and no file that goes along. What the list shows is given by hand
//! (`set_subagents_source`); the files themselves are read by `vendors::subagent_files_tests`.

use super::*;
use crate::chat_offer::Skill;
use std::sync::Arc;

fn agent(name: &str, about: &str) -> Skill {
    Skill { name: name.into(), about: about.into(), badge: "Claude".into(), path: PathBuf::new(), foreign: false }
}

fn two() -> Vec<Skill> {
    vec![agent("reviewer", "Reads a change for faults"), agent("tester", "Writes the missing tests")]
}

/// A Thread of `who` in a project of this run's own, given the subagents by hand.
fn thread_of(cx: &mut TestAppContext, who: &str, name: &str, given: Vec<Skill>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let events = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) }];
    let made = chat_window(cx, true, events);
    made.2.update(cx, |terminal, _| terminal.cwd = Some(a_project(name)));
    made.3.update(cx, |view, _| view.set_subagents_source(Arc::new(move |_| given.clone())));
    made
}

fn type_all(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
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

#[gpui_kit::test]
fn the_way_to_name_a_subagent_is_among_the_ways_of_an_at_in_a_thread_of_claude_code(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread_of(cx, "Claude", "at-agents-way", two());
    type_all(cx, handle, &view, "ask @");
    assert_eq!(offered(cx, &view), ["@folder:", "@symbol:", "@url:", "@agent-", "README.md", "lib.rs"]);
    type_all(cx, handle, &view, "ask @ag");
    assert_eq!(offered(cx, &view)[0], "@agent-");
}

#[gpui_kit::test]
fn another_agents_thread_and_a_project_with_no_subagents_have_no_such_way(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", "at-agents-codex", two());
    type_all(cx, handle, &view, "ask @");
    assert_eq!(offered(cx, &view), ["@folder:", "@symbol:", "@url:", "README.md", "lib.rs"], "the mention is Claude Code's own: no other agent has it");
    drop(_guard);
    let (_guard, handle, _terminal, view) = thread_of(cx, "Claude", "at-agents-none", Vec::new());
    type_all(cx, handle, &view, "ask @");
    assert_eq!(offered(cx, &view), ["@folder:", "@symbol:", "@url:", "README.md", "lib.rs"]);
    type_all(cx, handle, &view, "ask @agent-");
    assert!(offered(cx, &view).is_empty(), "a project with none has no subagent to name, and no file begins with the word");
}

#[gpui_kit::test]
fn the_word_lists_the_subagents_and_what_follows_it_narrows_them_and_a_chosen_row_is_words_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread_of(cx, "Claude", "at-agents-list", two());
    type_all(cx, handle, &view, "ask @agent-");
    assert_eq!(offered(cx, &view), ["@agent-reviewer", "@agent-tester"]);
    type_all(cx, handle, &view, "ask @agent-te");
    assert_eq!(offered(cx, &view), ["@agent-tester"]);
    type_all(cx, handle, &view, "ask @agent-");
    let at = offered(cx, &view).iter().position(|row| row == "@agent-tester").unwrap();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx))).unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.draft(cx), "ask @agent-tester ", "the words of the mention, a space after them, and nothing else");
        assert!(view.files.is_empty(), "no file goes along with it");
    });
    assert!(offered(cx, &view).is_empty(), "the list is closed once a row is chosen");
}
