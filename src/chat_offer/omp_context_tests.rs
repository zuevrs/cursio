//! When a Thread shows the door to omp's `/context` (the row of the ring's tray and the button of the Usage window): omp only, and only where omp advertises the command. A name that
//! another agent advertises is that agent's own, and the word typed by hand is still said as an agent's word is (`said`), for omp as for the rest.

use super::*;

fn thread_of(who: &str, commands: &[&str]) -> Talk {
    let mut log = ChatLog { who: who.into(), ready: true, ..ChatLog::default() };
    log.items = vec![Item::User { text: "hello".into(), queued: false, files: Vec::new() }].into();
    log.commands = commands.iter().map(|name| Command { name: (*name).into(), about: String::new(), hint: None }).collect();
    Talk::of(&log, true)
}

#[test]
fn the_door_to_the_context_is_omps_and_only_where_omp_advertises_the_command() {
    assert!(thread_of("omp", &["compact", "context"]).shows_context());
    assert!(thread_of("omp", &["CONTEXT"]).shows_context(), "a command is no matter of case");
    assert!(!thread_of("omp", &["compact"]).shows_context(), "omp that does not advertise it has no door: it is never typed into a Thread that would give it to the model");
    assert!(!thread_of("omp", &[]).shows_context());
    for who in ["Claude Code", "Codex", "Gemini", "Cursor Agent", "OpenCode", "pi", "Hermes", "dsh"] {
        assert!(!thread_of(who, &["context"]).shows_context(), "{who} says its own `/context`: it is the agent's, and the window draws no door of its own");
    }
}

#[test]
fn the_typed_context_of_omp_goes_to_omp_as_the_agents_word_and_is_not_a_window_of_ours() {
    let talk = thread_of("omp", &["context"]);
    assert_eq!(said(&talk, &[], "/context"), Said::Agent, "omp's own command: its reply is the card of the command in the Thread");
    assert_eq!(said(&talk, &[], "/context all"), Said::Agent);
}
