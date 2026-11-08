//! Whether the program in a pane has told the server how it stands in its own voice, and how long ago (`PaneInner::heard_ago`, build195 h4): what the
//! Agents page says as `Heard 2m ago` and `Not heard yet`. A hook and a report on the terminal's own channel are the program's voice; a word that the
//! server made from the screen, a helper's note on its Manager and a word that no longer stands are not. No program is started and no pane has a
//! terminal, so no pseudo-terminal is opened and no agent runs.

use super::program_voice_tests::{b64, hook_says, s, say, seat, source};
use super::*;

/// A pane's number is the key of stores that every test of the binary shares, so this is an unusual one.
const PANE: u32 = 4731;

/// How long ago the program in the pane was heard, as the server would say it `after` the instant of the pane's last word.
fn heard(pane: &Pane, after: Duration) -> Option<Duration> {
    let inner = lock(&pane.inner);
    let at = inner.last_status_at.unwrap_or_else(Instant::now);
    inner.heard_ago(at + after)
}

#[test]
fn a_program_is_heard_by_a_hook_and_by_its_own_report_and_not_by_a_word_that_the_server_made() {
    let (server, hooked, start) = seat(PANE);
    assert_eq!(heard(&hooked, s(0)), None, "a pane that has said nothing has not been heard");
    hook_says(&server, &hooked, start, AgentState::Working);
    assert_eq!(heard(&hooked, s(0)), Some(s(0)));
    assert_eq!(heard(&hooked, s(90)), Some(s(90)), "the age is the time since the word");

    let (server, reported, start) = seat(PANE + 1);
    say(&server, &reported, start, &format!("state=working:app=stand-in:msg={}", b64("Compiling")));
    assert_eq!(source(&reported), Some("osc7501"), "the word is a report's");
    assert_eq!(heard(&reported, s(120)), Some(s(120)), "a report on the terminal's own channel is the program's voice too");

    // What the server made from the screen after a key, and a helper's note on its Manager, are not the program telling how it stands.
    for made in ["screen", "subagent"] {
        lock(&hooked.inner).last_status_source = Some(made);
        assert_eq!(heard(&hooked, s(1)), None, "a word whose source is {made}");
    }
    lock(&hooked.inner).last_status_source = Some("hook");
    assert_eq!(heard(&hooked, s(1)), Some(s(1)));
    // A word that no longer stands (the shell came back) is no one's: the pane is not claimed for whatever runs in it now.
    lock(&hooked.inner).status = None;
    assert_eq!(heard(&hooked, s(1)), None);
}
