//! The note of a mandate (`Event::Mandate`, b3851): what a superagent asked a worker to do is the first words of the worker's Thread, said as one quiet note. A quiet note that is told
//! before the agent is up is taken away when it comes up (`Hello { ready: true }`), unless the window put it itself; the note of the mandate is of the session and stays.

use super::*;

const BRIEF: &str = "Make the parser accept a trailing comma.";

fn notes(log: &ChatLog) -> Vec<&str> {
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, bad: false } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn up() -> Event {
    Event::Hello { who: "dsh".into(), cwd: "/w".into(), ready: true, session: Some("sess-w".into()) }
}

#[test]
fn the_note_of_a_mandate_stays_when_the_agent_comes_up_and_a_quiet_note_told_before_it_goes() {
    let mut log = ChatLog::default();
    log.apply(Event::Reset);
    log.apply(Event::Note { text: "a note of the replay".into(), bad: false });
    log.apply(Event::Mandate { text: BRIEF.into() });
    log.apply(Event::Said { text: "On it.".into(), fresh: true });
    assert_eq!(notes(&log), ["a note of the replay", BRIEF], "both stand while the session is told");
    log.apply(up());
    assert_eq!(notes(&log), [BRIEF], "the agent is up: the note of the replay is taken away, the mandate is of the session");
    assert_eq!(log.items.first(), Some(&Item::Note { text: BRIEF.into(), bad: false }), "and it is the first words of the Thread");
    assert_eq!(log.items.get(1), Some(&Item::Said("On it.".into())));
}

#[test]
fn the_mandate_is_one_note_however_many_times_the_session_is_told_and_is_no_message_of_the_person() {
    let mut log = ChatLog::default();
    for _ in 0..3 {
        log.apply(Event::Reset);
        log.apply(Event::Mandate { text: BRIEF.into() });
        log.apply(Event::Said { text: "On it.".into(), fresh: true });
        log.apply(up());
    }
    assert_eq!(notes(&log), [BRIEF]);
    assert!(!log.items.iter().any(|item| matches!(item, Item::User { .. })), "it is no message that the person wrote: {:?}", log.describe());
    // A session that is told from its beginning again has the mandate it says, and not the one before it.
    log.apply(Event::Reset);
    log.apply(Event::Mandate { text: "Another brief".into() });
    log.apply(Event::Said { text: "Yes.".into(), fresh: true });
    log.apply(up());
    assert_eq!(notes(&log), ["Another brief"]);
}

#[test]
fn a_note_that_the_window_wrote_still_stays_beside_the_mandate_and_is_carried_across_a_replay() {
    let mut log = ChatLog::default();
    log.apply(Event::Reset);
    log.apply(Event::Mandate { text: BRIEF.into() });
    log.apply(Event::Said { text: "On it.".into(), fresh: true });
    log.apply(up());
    log.put(Item::Note { text: "Model set to Claude Opus 4.1.".into(), bad: false });
    assert_eq!(notes(&log), [BRIEF, "Model set to Claude Opus 4.1."]);
    // The session is told again: the window's own note comes back where it stood, and the mandate comes from the session, once.
    log.apply(Event::Reset);
    log.apply(Event::Mandate { text: BRIEF.into() });
    log.apply(Event::Said { text: "On it.".into(), fresh: true });
    log.apply(up());
    assert_eq!(notes(&log), [BRIEF, "Model set to Claude Opus 4.1."], "{:?}", log.describe());
}
