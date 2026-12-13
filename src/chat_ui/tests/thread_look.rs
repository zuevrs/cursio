//! The look of the Thread that the owner chose as Cursor's way (2026-10-20, `fix7_thread_look`, options A of `design5_thread_look`):
//! the New line in the accent, a failure that is not drawn red, commands in plain grey words, and Cursor's room between rows. What the
//! window draws of it is `window_tests/thread_look.rs`; here is what has no window: the inks, the words and the numbers.

use super::*;
use crate::theme::contrast;

#[test]
fn the_new_line_is_the_accent_in_its_word_and_a_little_over_a_third_of_it_in_its_rule_and_the_word_is_read_in_every_scheme() {
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let (word, rule) = rows::new_line_inks(theme);
        let accent = theme.accent;
        assert_eq!((rule.h, rule.s, rule.l), (accent.h, accent.s, accent.l), "the rule is the accent, only see-through ({})", scheme.id);
        assert!((rule.a - 0.35).abs() < 0.001, "the rule has {:.3} of the accent, not a third and a bit ({})", rule.a, scheme.id);
        assert!(word == accent || word == theme.text, "the word is the accent, or the plain text where the accent cannot be read ({})", scheme.id);
        if word == accent {
            assert!(contrast(word, code_blocks::pane(theme)) >= code_blocks::READABLE, "the word in the accent is read on the pane ({})", scheme.id);
        }
    }
    // Cursio's own two looks read their accent on the pane, so the word is the accent itself there: that is the New line of the pictures.
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        assert_eq!(rows::new_line_inks(theme).0, theme.accent, "{appearance:?}: the word is the accent whole");
    }
}

// ---- Failures (A): a call that failed is not drawn red and is not counted in the line of its run ----

fn call(id: &str, title: &str, kind: &str, state: ToolState, details: Vec<Detail>) -> Item {
    Item::Tool(Tool { id: id.into(), title: title.into(), kind: kind.into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

#[test]
fn a_call_that_failed_says_it_was_attempted_where_cursor_says_it_and_a_command_or_a_helper_that_failed_says_what_it_did() {
    // Mended to the new fact: a search, a fetch, a delete, a move, a search of the web and a call of a tool say `attempted` too when they failed (they said `Searched`, `Fetched`, `Deleted`,
    // `Moved` and `Called` of what did not happen, and the test held that they said nothing); a command that failed ran, and a helper has its own card.
    let cases: [(&str, ToolState, Option<&str>); 22] = [
        ("read", ToolState::Failed, Some("Read attempted")),
        ("edit", ToolState::Failed, Some("Edit attempted")),
        ("write", ToolState::Failed, Some("Edit attempted")),
        ("search", ToolState::Failed, Some("Search attempted")),
        ("fetch", ToolState::Failed, Some("Fetch attempted")),
        ("delete", ToolState::Failed, Some("Delete attempted")),
        ("move", ToolState::Failed, Some("Move attempted")),
        ("web_search", ToolState::Failed, Some("Search the web attempted")),
        ("call", ToolState::Failed, Some("Call attempted")),
        ("execute", ToolState::Failed, None),
        ("subagent", ToolState::Failed, None),
        ("read", ToolState::Done, None),
        ("read", ToolState::Running, None),
        ("read", ToolState::Stopped, None),
        ("edit", ToolState::Done, None),
        ("edit", ToolState::Stopped, None),
        ("search", ToolState::Done, None),
        ("search", ToolState::Stopped, None),
        ("fetch", ToolState::Running, None),
        ("delete", ToolState::Done, None),
        ("move", ToolState::Stopped, None),
        ("execute", ToolState::Done, None),
    ];
    for (kind, state, expected) in cases {
        assert_eq!(rich::verb_instead(kind, state, false, false), expected, "{kind} {state:?}");
    }
}

#[test]
fn the_line_of_a_run_does_not_tell_the_calls_that_failed_and_the_count_is_kept_for_the_dump() {
    let user = Item::User { text: "go".into(), queued: false, files: Vec::new() };
    let items = vec![
        user.clone(),
        call("1", "Read src/lib.rs", "read", ToolState::Done, vec![]),
        call("2", "cargo build", "execute", ToolState::Failed, vec![Detail::Output("error".into()), Detail::Exit(101)]),
        call("3", "rg nothing", "execute", ToolState::Done, vec![Detail::Exit(1)]),
        call("4", "ls", "execute", ToolState::Done, vec![]),
    ];
    let (words, failed) = rows::fold_words_of_run(&items, 1, 4, Some(3), None, |_| false);
    // Mended to the new fact (b1814): the `ls` that went well only looks, so the line counts it with the searches, as its row says `Listed`, and no longer as a third command that
    // ran; the two that did not go well (`cargo build`, and `rg nothing` that ended with 1) are the two commands it says.
    // Mended again (b2499): the line says what was done and no time of the turn, which is the title of the stamp under the answer.
    assert_eq!(words, "Explored 1 file, 1 search, ran 2 commands", "nothing of the two that failed");
    assert_eq!(failed, 2, "and the number is kept: one failed, one ended with a code that was not 0");
    // The call that ended its turn badly has the card of the footer, and is not counted in its run as well.
    let ended = vec![user, call("1", "cargo build", "execute", ToolState::Failed, vec![]), Item::Footer { how: How::Failed, words: String::new(), secs: 1 }];
    assert_eq!(rows::fold_words_of_run(&ended, 1, 1, None, None, |_| false).1, 0);
}

#[test]
fn a_turn_that_failed_stays_red_in_every_scheme() {
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        assert_eq!(rows::ended(How::Failed, theme).1, theme.failed_mark(), "the mark of the end of a turn that failed is the vivid red of a mark ({})", scheme.id);
        assert_ne!(rows::ended(How::Fine, theme).1, theme.danger, "and the end of one that went well is not ({})", scheme.id);
    }
}

// ---- Commands (A): plain grey words, a call that was allowed says nothing, and one call is no fold ----

fn asked(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn thought(text: &str) -> Item {
    Item::Thought(text.into())
}

fn answer(text: &str) -> Item {
    Item::Said(text.into())
}

fn end_of_turn() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 7 }
}

fn ran(id: &str, title: &str) -> Item {
    call(id, title, "execute", ToolState::Done, vec![Detail::Output("ok".into())])
}

#[test]
fn a_run_is_a_lone_call_when_it_has_one_tool_and_no_other_row_of_work_and_nothing_that_the_agent_said() {
    // MENDED to the new fact (b2494, his A987a, Cursor 3.30): a thought beside the one call made it "one call" and left two rows for one; a thought with ONE call after it is a group
    // line now (`Ran 1 command`), so only a LONE call is a row and the cases that were one call with a thought are none.
    let all = |_: usize| true;
    let one_call = |items: &[Item], has_row: &dyn Fn(usize) -> bool| list_slots::is_one_call(items, 0, items.len(), has_row);
    assert!(one_call(&[ran("1", "ls")], &all), "a lone call");
    assert!(!one_call(&[thought("a"), ran("1", "ls")], &all), "a thought and a call are a group line");
    assert!(!one_call(&[ran("1", "ls"), thought("a")], &all), "a call and a thought are one too");
    assert!(!one_call(&[ran("1", "ls"), ran("2", "pwd")], &all), "two calls are a fold");
    assert!(!one_call(&[thought("a")], &all), "a thought is no call: alone it stays a row of its own");
    assert!(!one_call(&[thought("a"), thought("b"), ran("1", "ls")], &all), "two thoughts and a call are more than one call");
    assert!(!one_call(&[answer("Let me look."), ran("1", "ls")], &all), "what the agent said while it worked stays in the fold that took it in");
    // What has no row of its own (a call that a question stands for, a thought that is not shown) is not counted.
    assert!(one_call(&[ran("1", "ls"), ran("2", "pwd")], &|at| at == 0), "the second call has no row");
    assert!(one_call(&[thought("a"), ran("1", "ls")], &|at| at == 1), "the thought has no row: the call is alone");
    assert!(!one_call(&[thought("a"), ran("1", "ls"), thought("b")], &|at| at != 0), "the first thought has no row, the last one has: a call and a thought");
}

#[test]
fn one_call_is_a_row_of_its_own_and_the_calls_of_a_longer_run_are_a_fold_in_rows_set_from_the_start_and_from_the_last_turn() {
    let one_call_turn = |n: &str| vec![asked(n), ran("1", "ls"), answer("Done."), end_of_turn()];
    let two_call_turn = |n: &str| vec![asked(n), ran("1", "ls"), ran("2", "pwd"), answer("Done."), end_of_turn()];
    for (items, calls_at) in [(one_call_turn("a"), 1), (two_call_turn("b"), 1)] {
        let slots = list_slots::slots(&items, &[]);
        if items.len() == 4 {
            assert_eq!(slots[calls_at].shown, Shown::Plain, "one call stands as a row, not as `Ran 1 command`");
            assert!(slots[calls_at].worked.is_none() && !slots[calls_at].shut, "with no line of time over it and nothing shut: {:?}", slots[calls_at]);
        } else {
            assert_eq!(slots[calls_at].shown, Shown::Run(2), "two calls are a fold");
            assert_eq!(slots[calls_at + 1].shown, Shown::Inside(calls_at));
        }
    }
    // MENDED to the new fact (b2494, his A987a): a thought and a call that went with it were two rows and are a group line now (`Ran 1 command` over the two), as Cursor 3.30
    // draws them, and the answer is where it was.
    let thinking = vec![asked("c"), thought("hm"), ran("1", "ls"), answer("Done."), end_of_turn()];
    let slots = list_slots::slots(&thinking, &[]);
    assert_eq!((slots[1].shown, slots[2].shown), (Shown::Run(2), Shown::Inside(1)));
    // A thought that stands alone stays a run of one, as it was: no group of two (and a bare row while the turn goes on and nothing has shut it, `turn::is_bare`).
    let alone = vec![asked("e"), thought("hm"), answer("Done."), end_of_turn()];
    let slots = list_slots::slots(&alone, &[]);
    assert_eq!(slots[1].shown, Shown::Run(1), "a thought alone is its own run: no group of two, and one that is not taken in with the answer after it");
    // Set again from the last turn, the rows are the same as set from the start.
    let items: Vec<Item> = [one_call_turn("d"), two_call_turn("e"), one_call_turn("f")].concat();
    let tree = chat_tools::Tree::of(&items);
    let from_start = list_slots::slots_when(Thoughts::On, Calls::Every, 0, &items, &[], &tree, 0, &[], None);
    let last_turn = items.iter().rposition(|item| matches!(item, Item::User { .. })).unwrap();
    let again = list_slots::slots_when(Thoughts::On, Calls::Every, 0, &items, &[], &tree, last_turn, &from_start, None);
    assert_eq!(again.iter().map(|slot| slot.shown).collect::<Vec<_>>(), from_start.iter().map(|slot| slot.shown).collect::<Vec<_>>());
    assert_eq!(from_start[1].shown, Shown::Plain);
    assert_eq!(from_start[5].shown, Shown::Run(2));
    assert_eq!(from_start[last_turn + 1].shown, Shown::Plain);
}
