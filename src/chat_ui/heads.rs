//! Where the head of an agent (its mark and its name) is wanted over a Thread's rows: ONE rule for every state of the Thread (fix176, t3).
//!
//! A head tells the agents of a Thread apart, so a Thread that has had one agent has none, and a Thread that has had more has one over the first
//! turn of each run of rows that one agent said: at rest, while an agent works, after a switch, after a trip to the agent's own screen and back,
//! and after the window was opened again (the rows above the agent's own session come back with their authors: `chat_kept`). The rule reads only
//! what the log says of who said what (`ChatLog::voice_starts`, `author_of`), asked again each time the log has changed, so that no state of the
//! Thread has a rule of its own: before this, the first view had one rule (a conversation that was there when the window was made had a head over
//! its first turn, whoever said it, so a fork of one agent had `Claude Code` over rows it only carried), a live change of agent another (a place
//! was pushed when the name changed), and the places that the log kept a third.

use crate::chat::ChatLog;

/// Whether two names say one agent: the same words, or two words that one card knows (`Codex`, and the name an adapter gives itself with its
/// version, `codex-acp 0.9.1`, are Codex's). A name that no card knows is told from another by its letters alone.
fn same_agent(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim(), b.trim());
    if a.to_lowercase() == b.to_lowercase() {
        return true;
    }
    match (crate::vendors::by_name(a), crate::vendors::by_name(b)) {
        (Some(one), Some(other)) => one == other,
        _ => false,
    }
}

/// The places from which the head of an agent is wanted in `log`, in the order of the rows: the first item and each place from which another agent
/// speaks. None where one agent said all of it (a Thread that was begun here, a fork of one agent, a conversation taken up from the agent's own
/// session): there is nothing to tell apart, and none for a fork that carries the rows of another agent (`ChatLog::carried_by_fork`): it is one agent's Thread. The list is the log's, whole, and the same every time it is asked, so what was drawn over earlier rows
/// is still wanted where it was.
pub(super) fn of(log: &ChatLog) -> Vec<usize> {
    // A fork is one agent's Thread: the rows that it carried keep whose they were for the choices under them (`fork_at`), and no head tells them apart.
    if log.carried_by_fork {
        return Vec::new();
    }
    let mut starts: Vec<usize> = Vec::new();
    let mut last: Option<&str> = None;
    for start in log.voice_starts() {
        let who = log.author_of(start);
        // A run that goes on in the same agent under another spelling of its name is one run.
        if last.is_some_and(|last| same_agent(last, who)) {
            continue;
        }
        starts.push(start);
        last = Some(who);
    }
    if starts.len() < 2 { Vec::new() } else { starts }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Event, How, Item};

    fn said(log: &mut ChatLog, by: &str, text: &str) {
        log.put_by(Item::User { text: format!("ask {text}"), queued: false, files: Vec::new() }, by);
        log.put_by(Item::Said(text.into()), by);
        log.put_by(Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }, by);
    }

    fn with(who: &str) -> ChatLog {
        let mut log = ChatLog::default();
        log.apply(Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s".into()) });
        log
    }

    #[test]
    fn the_names_that_one_card_knows_are_one_agent() {
        assert!(same_agent("Codex", "codex"));
        assert!(same_agent("Codex", "codex-acp 0.9.1"));
        assert!(same_agent("Claude Code", "Claude Agent 0.99.0"));
        assert!(same_agent(" omp ", "omp"));
        assert!(!same_agent("Codex", "Claude Code"));
        assert!(!same_agent("Alpha", "Beta"));
        // Two names that no card knows are told by their letters.
        assert!(same_agent("Stand-in", "stand-in"));
        assert!(!same_agent("Stand-in", "Codex"));
        assert!(!same_agent("", "Codex"));
    }

    #[test]
    fn a_log_that_one_agent_said_has_no_head_whatever_way_it_was_made() {
        // Empty, a conversation told by the agent, a conversation that was carried (a fork), one that went on in the same agent under another spelling.
        assert!(of(&ChatLog::default()).is_empty());
        let mut told = with("Claude Code");
        told.apply(Event::User { text: "hi".into(), queued: false, files: Vec::new() });
        told.apply(Event::Said { text: "hello".into(), fresh: true });
        assert!(of(&told).is_empty());
        let mut carried = with("Claude Code");
        said(&mut carried, "Claude Code", "one");
        said(&mut carried, "Claude Code", "two");
        assert!(of(&carried).is_empty(), "{:?}", carried.voice_starts());
        let mut respelt = with("Codex");
        said(&mut respelt, "Codex", "one");
        said(&mut respelt, "codex-acp 0.9.1", "two");
        assert!(of(&respelt).is_empty());
    }

    #[test]
    fn three_agents_have_a_head_over_each_run_and_the_same_list_every_time() {
        let mut log = with("omp");
        said(&mut log, "Claude Code", "one");
        log.put_by(Item::Note { text: "Continued with Codex \u{b7} Everything".into(), bad: false }, "Codex");
        said(&mut log, "Codex", "two");
        log.put(Item::Note { text: "Continued with omp \u{b7} Everything".into(), bad: false });
        // The runs: Claude Code's 0..3, Codex's 3..7 (its note, its turn), and what is after them is omp's.
        let wanted = of(&log);
        assert_eq!(wanted, [0, 3, 7], "{:?}", log.voice_starts());
        assert_eq!(wanted.iter().map(|at| log.author_of(*at)).collect::<Vec<_>>(), ["Claude Code", "Codex", "omp"]);
        assert_eq!(of(&log), wanted, "asked again, the same");
        // omp answers: nothing of the earlier places moves.
        log.apply(Event::User { text: "ask three".into(), queued: false, files: Vec::new() });
        log.apply(Event::Said { text: "three".into(), fresh: true });
        assert_eq!(of(&log), wanted);
    }

    #[test]
    fn the_rows_that_a_fork_carried_keep_their_agent_and_have_no_head() {
        let mut log = with("Claude Code");
        said(&mut log, "Codex", "one");
        said(&mut log, "Claude Code", "two");
        assert_eq!(of(&log), [0, 3], "the same rows in a Thread that went on after Codex have a head over each run: {:?}", log.voice_starts());
        // The same rows as a fork carries them: whose they were is still known, and nothing tells it in the window.
        log.carried_by_fork = true;
        assert!(of(&log).is_empty(), "{:?}", log.voice_starts());
        assert_eq!(log.author_of(0), "Codex");
    }

    #[test]
    fn an_agent_that_comes_up_under_another_name_has_a_head_of_its_own_and_one_that_respells_its_own_has_none() {
        let mut log = with("Alpha");
        log.apply(Event::User { text: "ask".into(), queued: false, files: Vec::new() });
        log.apply(Event::Said { text: "one".into(), fresh: true });
        log.apply(Event::Hello { who: "Beta".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) });
        log.apply(Event::Said { text: "two".into(), fresh: true });
        assert_eq!(of(&log).len(), 2, "{:?}", log.voice_starts());
        let mut again = with("Codex");
        again.apply(Event::User { text: "ask".into(), queued: false, files: Vec::new() });
        again.apply(Event::Said { text: "one".into(), fresh: true });
        again.apply(Event::Hello { who: "codex-acp 0.9.1".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) });
        again.apply(Event::Said { text: "two".into(), fresh: true });
        assert!(of(&again).is_empty(), "{:?}", again.voice_starts());
    }
}
