//! What the Agents page says of the sessions of an agent whose list Cursio cannot read (b3254). Gemini CLI answers `session/list` with `Method not found` (seen on a real 0.68.0), so the sentence that
//! every card with a way of being asked has, `It lists them when Cursio asks`, is not true of it: it keeps no list that Cursio can read, and Cursio shows the Threads that it began.

use super::*;

/// What the page says of the sessions of an agent that is on this computer and has nothing else to say.
fn said_of(id: VendorId) -> Fact {
    let found = Found { here: true, ..Found::default() };
    judge(id.spec(), &found, false).fact(Kind::Sessions).clone()
}

#[test]
fn an_agent_that_keeps_no_list_of_sessions_that_cursio_can_read_is_not_said_to_list_them() {
    let gemini = said_of(VendorId::Gemini);
    assert_ne!(gemini.note, "It lists them when Cursio asks", "{} answers the ask with `Method not found`", VendorId::Gemini.spec().display_name);
    assert!(gemini.note.contains("Thread"), "it says what is shown instead: {}", gemini.note);
    // How this agent is, and no fault: nothing to attend to, nothing to fix.
    assert_eq!((gemini.grade, gemini.fix), (Grade::Ok, None));
}

#[test]
fn the_agents_that_do_list_their_sessions_when_asked_still_say_so() {
    for id in [VendorId::Cursor, VendorId::Grok, VendorId::Hermes] {
        assert_eq!(said_of(id).note, "It lists them when Cursio asks", "{id:?}");
    }
}
