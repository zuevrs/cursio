//! The voices of a Thread after two switches with no message to the agent in the middle (`fix202_carry_shown_twice`, t3 flow c).
//!
//! Claude Code, then Codex that was never spoken to, then OpenCode that answers the pointer at once (the Thread's last row was a waiting card, so the second
//! switch is not quiet) and then the person's words. The log says three starts, Codex's among them although it has no turn: a head over each turn of an agent is
//! the view's business (`chat_ui::tests::head_starts`), and the number of starts must not grow with the turns that the agent that speaks goes on to say.

use super::carry_once_tests::{NO_ADDRESS, claude_code_thread, go_on_with, notes};
use super::*;
use crate::handoff::{Where, first_prompt};
use std::path::Path;

/// The starts that the log gives, each with the agent that says what is there.
fn starts_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<(usize, String)> {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a Thread");
        log.voice_starts().into_iter().map(|at| (at, log.author_of(at).to_string())).collect()
    })
}

fn starts(list: &[(usize, &str)]) -> Vec<(usize, String)> {
    list.iter().map(|(at, who)| (*at, who.to_string())).collect()
}

#[gpui_kit::test]
fn two_hops_with_no_message_to_the_middle_agent_have_three_starts_and_the_turns_after_them_add_none(cx: &mut TestAppContext) {
    let _titles = crate::testkit::thread_usage::use_test_dir("carry-heads-pin");
    let (_one, claude) = claude_code_thread(cx, 7900, "c202-heads-claude");
    assert_eq!(starts_of(cx, &claude), starts(&[(0, "Claude Code")]), "one agent: the first row only");

    let (_two, codex, _prelude) = go_on_with(cx, 7901, &claude, "Claude Code", "Codex", "/tmp/handoff-one.md");
    hear(cx, &codex, &up("Codex", "c202-heads-codex"));
    hear(cx, &codex, &notes(&[NO_ADDRESS]));
    assert_eq!(starts_of(cx, &codex), starts(&[(0, "Claude Code"), (3, "Codex")]), "Claude Code's turn, and Codex from the note of its hop");

    // The second switch sends its pointer at once, since nothing was said to Codex: the rows are kept with their authors, the note is put, the agent comes up.
    let (_three, opencode) = pane(7902, cx);
    let (kept, title) = cx.update(|cx| {
        let old = codex.read(cx);
        let log = old.chat().expect("a Thread");
        (crate::chat_restart::seed_for_switch(&log.items).by_authors(log), old.title.clone())
    });
    cx.update(|cx| {
        opencode.update(cx, |terminal, cx| {
            terminal.carries_title(title);
            terminal.seed_chat_meta("OpenCode".to_string(), "/work/app".to_string(), cx);
            for (item, by) in kept {
                terminal.chat_put_by(item, &by, cx);
            }
            terminal.chat_put(Item::Note { text: format!("{CONTINUED}OpenCode \u{b7} Everything"), bad: false }, cx);
        });
    });
    hear(cx, &opencode, &up("OpenCode", "c202-heads-opencode"));
    let three = starts(&[(0, "Claude Code"), (3, "Codex"), (5, "OpenCode")]);
    assert_eq!(starts_of(cx, &opencode), three, "Codex has a start of its own (the note and the card of its hop) and OpenCode's follows it");

    let pointer = first_prompt("Codex", "/work/app", Where::File(Path::new("/tmp/handoff-two.md")));
    hear(cx, &opencode, &[user(&pointer), Event::Started, said("OpenCode says 2."), done()]);
    hear(cx, &opencode, &[user("and times three"), Event::Started, said("OpenCode says 3."), done()]);
    assert_eq!(starts_of(cx, &opencode), three, "the turns that OpenCode says after its first add no start: a second head over them is the view's fault");
}
