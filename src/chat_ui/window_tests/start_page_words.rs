//! Words typed on the page of a new pane. The page gives them to the agent that has the ring or the light, and the conversation starts with them in its field. Where it has no agent to give them
//! to (none is lit and no key has put the ring on one, or the tile that is lit is the Terminal's) they are not lost: they stay in the field of the Thread, as words typed in a Thread do, and no
//! conversation is started with an agent that nobody chose. That holds for the words that come as text (the input method's, and a paste) and for the letters that come by keys one at a
//! time, which join one another: a second commit does not take the first one's place, Backspace takes back the last letter that the page kept (and no word that it did not), and the
//! agent that is chosen next gets them all. No agent runs.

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

/// A Thread that is the page of `list`, with the keyboard in it, and `act` done there (keys pressed, words typed as the input method types them, the clipboard pasted): what the field of the
/// Thread holds after that, and what the Thread asked of its owner (`PagePick` as `id alt`, and `PageDone`).
fn acted_on(cx: &mut TestAppContext, list: AgentList, drafts: &str, act: impl FnOnce(&mut TestAppContext, AnyWindowHandle, &Entity<ChatView>)) -> (String, Vec<String>) {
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
    })
    .unwrap();
    act(cx, handle, &view);
    cx.run_until_parked();
    let draft = cx.update(|cx| view.read(cx).draft(cx));
    let said = seen.borrow().clone();
    (draft, said)
}

fn none_lit() -> AgentList {
    AgentList { rows: vec![agent("Claude Code", false), agent("Codex", false)], current: String::new(), terminal: true, browser: true, ..AgentList::default() }
}

/// Words typed into the Thread as the input method types them, one commit after another.
fn commit(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text(words, window, cx))).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn letters_pressed_on_a_page_where_no_agent_is_lit_are_kept_in_the_field_spaces_between_words_too(cx: &mut TestAppContext) {
    let (draft, seen) = acted_on(cx, none_lit(), "page-keys-none-lit", |cx, handle, _| cx.simulate_keystrokes(handle, "f i x space t h e space c a c h e"));
    assert_eq!(draft, "fix the cache", "the letters that a person pressed are not lost: no agent has them, so they wait in the field");
    assert!(seen.is_empty(), "and no conversation is started with an agent that nobody chose: {seen:?}");
}

#[gpui_kit::test]
fn letters_pressed_on_a_page_where_the_terminal_is_lit_are_kept_in_the_field_and_start_nothing(cx: &mut TestAppContext) {
    let list = AgentList { rows: vec![agent("Claude Code", false)], current: String::new(), terminal: true, shell_lit: true, ..AgentList::default() };
    let (draft, seen) = acted_on(cx, list, "page-keys-shell-lit", |cx, handle, _| cx.simulate_keystrokes(handle, "h i"));
    assert_eq!(draft, "hi", "a letter is never the Terminal's: the letters wait in the field");
    assert!(seen.is_empty(), "and nothing is started: {seen:?}");
}

#[gpui_kit::test]
fn a_space_pressed_first_on_a_page_where_no_agent_is_lit_is_kept_by_nobody(cx: &mut TestAppContext) {
    let (draft, seen) = acted_on(cx, none_lit(), "page-keys-space", |cx, handle, _| cx.simulate_keystrokes(handle, "space space"));
    assert_eq!(draft, "", "space is no words: the field stays empty, as it does for words that come as text");
    assert!(seen.is_empty(), "{seen:?}");
}

#[gpui_kit::test]
fn letters_kept_on_a_page_go_with_the_agent_that_is_chosen_next_and_the_letters_after_the_choice_follow_them(cx: &mut TestAppContext) {
    let (draft, seen) = acted_on(cx, none_lit(), "page-keys-then-choice", |cx, handle, _| cx.simulate_keystrokes(handle, "h i right t"));
    assert_eq!(seen, ["claude-code false"], "the ring went to the first agent and the letter after it chose that agent");
    assert_eq!(draft, "hit", "the letters kept before the choice are not taken out of the field by the letter that chose");
}

#[gpui_kit::test]
fn backspace_on_a_page_takes_back_the_last_kept_letter_one_at_a_time_and_then_is_nobodys(cx: &mut TestAppContext) {
    let (draft, seen) = acted_on(cx, none_lit(), "page-keys-backspace", |cx, handle, _| cx.simulate_keystrokes(handle, "f i x backspace backspace"));
    assert_eq!(draft, "f", "each Backspace takes back the last letter that the page kept");
    let (draft, seen_after) = acted_on(cx, none_lit(), "page-keys-backspace-all", |cx, handle, _| cx.simulate_keystrokes(handle, "a b backspace backspace backspace c"));
    assert_eq!(draft, "c", "a Backspace where nothing is kept takes nothing and breaks nothing: the letters after it are kept as they were");
    assert!(seen.is_empty() && seen_after.is_empty(), "and nothing is started: {seen:?} {seen_after:?}");
}

#[gpui_kit::test]
fn backspace_on_a_page_takes_no_word_that_the_field_held_before_the_page_kept_any(cx: &mut TestAppContext) {
    let (draft, _) = acted_on(cx, none_lit(), "page-keys-backspace-held", |cx, handle, view| {
        // A draft that stood in the field of the Thread before the page was shown to it (or a word that came in another way) is not the page's to take back.
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.begin_with_words("old ".to_string(), window, cx))).unwrap();
        cx.simulate_keystrokes(handle, "n e w backspace backspace backspace backspace");
    });
    assert_eq!(draft, "old ", "the page took back its own three letters and the key found nothing more of its own to take");
}

#[gpui_kit::test]
fn words_that_come_as_text_join_the_letters_that_came_by_keys_and_do_not_take_their_place(cx: &mut TestAppContext) {
    let (draft, seen) = acted_on(cx, none_lit(), "page-keys-then-text", |cx, handle, view| {
        cx.simulate_keystrokes(handle, "f i x");
        commit(cx, handle, view, " the cache");
    });
    assert_eq!(draft, "fix the cache", "one draft, in the order that it was typed");
    assert!(seen.is_empty(), "{seen:?}");
}

#[gpui_kit::test]
fn a_second_commit_of_an_input_method_does_not_take_the_first_ones_place_and_backspace_takes_one_letter_of_it(cx: &mut TestAppContext) {
    let (draft, seen) = acted_on(cx, none_lit(), "page-ime-commits", |cx, handle, view| {
        commit(cx, handle, view, "\u{4e16}\u{754c}");
        commit(cx, handle, view, "\u{4f60}\u{597d}");
        cx.simulate_keystrokes(handle, "backspace");
    });
    assert_eq!(draft, "\u{4e16}\u{754c}\u{4f60}", "what the method committed first is still there, the second joined it, and Backspace took the last letter of the second");
    assert!(seen.is_empty(), "{seen:?}");
}

#[gpui_kit::test]
fn a_paste_on_a_page_where_no_agent_is_lit_goes_to_the_field_and_starts_nothing(cx: &mut TestAppContext) {
    let (draft, seen) = acted_on(cx, none_lit(), "page-paste-none-lit", |cx, handle, _| {
        cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("fix the cache".to_string())));
        crate::keymap::windows::as_a_pc(|| cx.simulate_keystrokes(handle, "ctrl-v"));
    });
    assert_eq!(draft, "fix the cache", "a paste is not lost: no agent has it, so it waits in the field");
    assert!(seen.is_empty(), "and no conversation is started with an agent that nobody chose: {seen:?}");
}

#[gpui_kit::test]
fn a_paste_after_kept_letters_follows_them(cx: &mut TestAppContext) {
    let (draft, _) = acted_on(cx, none_lit(), "page-paste-after-keys", |cx, handle, _| {
        cx.simulate_keystrokes(handle, "t o space");
        cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("the cache".to_string())));
        crate::keymap::windows::as_a_pc(|| cx.simulate_keystrokes(handle, "ctrl-v"));
    });
    assert_eq!(draft, "to the cache", "the paste follows the letters, in one draft");
}

#[gpui_kit::test]
fn a_paste_of_only_space_on_a_page_is_kept_by_nobody(cx: &mut TestAppContext) {
    let (draft, seen) = acted_on(cx, none_lit(), "page-paste-space", |cx, handle, _| {
        cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("   ".to_string())));
        crate::keymap::windows::as_a_pc(|| cx.simulate_keystrokes(handle, "ctrl-v"));
    });
    assert_eq!(draft, "", "space is no words: the field stays empty");
    assert!(seen.is_empty(), "{seen:?}");
}
