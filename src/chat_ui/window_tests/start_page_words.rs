//! Words typed on the page of a new pane. The page gives them to the agent that has the ring or the light, and the conversation starts with them in its field. Where it has no agent to give them
//! to (none is lit and no key has put the ring on one, or the tile that is lit is the Terminal's) they are not lost: they stay in the field of the Thread, as words typed in a Thread do, and no
//! conversation is started with an agent that nobody chose. No agent runs.

use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use std::cell::RefCell;
use std::rc::Rc;

fn agent(name: &str, in_use: bool) -> AgentRow {
    AgentRow { id: name.to_lowercase().replace(' ', "-"), name: name.into(), word: String::new(), command: name.to_lowercase(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

/// A Thread that is the page of `list`, with the keyboard in it, and `words` typed into it as the input method types them: what the field of the Thread holds after that, and what the
/// Thread asked of its owner (`PagePick` as `id alt`, and `PageDone`).
fn typed_on(cx: &mut TestAppContext, list: AgentList, words: &str, drafts: &str) -> (String, Vec<String>) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir(drafts);
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let kept = seen.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::PagePick { id, alt } => kept.borrow_mut().push(format!("{id} {alt}")),
            ChatEvent::PageDone => kept.borrow_mut().push("done".to_string()),
            _ => {}
        })
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| view.set_start_source(Rc::new(move |_: &gpui_kit::App| Some(list.clone()))));
        let shown = view.update(cx, |view, cx| {
            let list = view.start_source().and_then(|source| source(cx));
            list.is_some_and(|list| view.set_page(&list, window, cx))
        });
        assert!(shown, "the Thread is the page");
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        view.update(cx, |view, cx| view.type_text(words, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    let draft = cx.update(|cx| view.read(cx).draft(cx));
    let said = seen.borrow().clone();
    (draft, said)
}

#[gpui_kit::test]
fn words_typed_on_a_page_where_no_agent_is_lit_are_kept_in_the_field_and_start_nothing(cx: &mut TestAppContext) {
    let list = AgentList { rows: vec![agent("Claude Code", false), agent("Codex", false)], current: String::new(), terminal: true, browser: true, ..AgentList::default() };
    let (draft, seen) = typed_on(cx, list, "fix the cache", "page-words-none-lit");
    assert_eq!(draft, "fix the cache", "the words that a person typed are not lost: no agent has them, so they wait in the field");
    assert!(seen.is_empty(), "and no conversation is started with an agent that nobody chose: {seen:?}");
}

#[gpui_kit::test]
fn words_typed_on_a_page_where_the_terminal_is_lit_are_kept_in_the_field_and_start_nothing(cx: &mut TestAppContext) {
    let list = AgentList { rows: vec![agent("Claude Code", false)], current: String::new(), terminal: true, shell_lit: true, ..AgentList::default() };
    let (draft, seen) = typed_on(cx, list, "fix the cache", "page-words-shell-lit");
    assert_eq!(draft, "fix the cache", "a letter is never the Terminal's: the words wait in the field");
    assert!(seen.is_empty(), "and nothing is started: {seen:?}");
}

#[gpui_kit::test]
fn words_that_are_only_space_are_kept_by_nobody(cx: &mut TestAppContext) {
    let list = AgentList { rows: vec![agent("Claude Code", false), agent("Codex", false)], current: String::new(), terminal: true, ..AgentList::default() };
    let (draft, seen) = typed_on(cx, list, "   ", "page-words-space");
    assert_eq!(draft, "", "space is no words: the field stays empty");
    assert!(seen.is_empty(), "{seen:?}");
}
