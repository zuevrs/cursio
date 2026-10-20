//! The look of the Thread that the owner chose as Cursor's way (2026-10-20, `fix7_thread_look`, options A of `.par/ref/design5_thread_look/`):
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
    Item::Tool(Tool { id: id.into(), title: title.into(), kind: kind.into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None })
}

#[test]
fn a_read_or_an_edit_that_failed_says_it_was_attempted_and_no_other_call_says_anything() {
    let cases: [(&str, ToolState, Option<&str>); 14] = [
        ("read", ToolState::Failed, Some("Read attempted")),
        ("edit", ToolState::Failed, Some("Edit attempted")),
        ("write", ToolState::Failed, Some("Edit attempted")),
        ("execute", ToolState::Failed, None),
        ("search", ToolState::Failed, None),
        ("fetch", ToolState::Failed, None),
        ("delete", ToolState::Failed, None),
        ("subagent", ToolState::Failed, None),
        ("read", ToolState::Done, None),
        ("read", ToolState::Running, None),
        ("read", ToolState::Stopped, None),
        ("edit", ToolState::Done, None),
        ("edit", ToolState::Stopped, None),
        ("execute", ToolState::Done, None),
    ];
    for (kind, state, expected) in cases {
        assert_eq!(rich::attempted_words(kind, state), expected, "{kind} {state:?}");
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
    assert_eq!(words, "Worked for 3s \u{b7} explored 1 file, ran 3 commands", "nothing of the two that failed");
    assert_eq!(failed, 2, "and the number is kept: one failed, one ended with a code that was not 0");
    // The call that ended its turn badly has the card of the footer, and is not counted in its run as well.
    let ended = vec![user, call("1", "cargo build", "execute", ToolState::Failed, vec![]), Item::Footer { how: How::Failed, words: String::new(), secs: 1 }];
    assert_eq!(rows::fold_words_of_run(&ended, 1, 1, None, None, |_| false).1, 0);
}

#[test]
fn a_turn_that_failed_stays_red_in_every_scheme() {
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        assert_eq!(rows::ended(How::Failed, theme).1, theme.danger, "the end of a turn that failed is in the colour of an error ({})", scheme.id);
        assert_ne!(rows::ended(How::Fine, theme).1, theme.danger, "and the end of one that went well is not ({})", scheme.id);
    }
}
