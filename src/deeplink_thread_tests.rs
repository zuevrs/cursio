//! The link of a Thread (`b3588`, `b3634`): `cursio://thread?agent=KEY&session=ID` names an agent and one of its sessions, and `&message=N` the N-th message of the person in
//! it. It is a link like the others (`deeplink_tests`): written by a stranger, so what is pinned is that only a whole name of an agent and a plain session number get through,
//! and that what gets through opens a Thread that the person already has and sends nothing.

use crate::deeplink::{Refusal, parse};

const SESSION: &str = "0b6d3f0e-1111-4222-8333-444455556666";

#[test]
fn a_link_that_names_an_agent_and_a_session_is_taken_and_has_no_words_for_a_line() {
    let handed = parse(&format!("cursio://thread?agent=claude&session={SESSION}"));
    let Some(Ok(link)) = handed else { panic!("a link of a Thread is taken: {handed:?}") };
    assert_eq!(link.line(), None, "nothing is put on a line and nothing is sent: the Thread that the person had is what opens");
}

#[test]
fn the_message_of_a_thread_link_is_a_number_from_one() {
    for (query, taken) in [("&message=3", true), ("&message=1", true), ("&message=0", false), ("&message=-1", false), ("&message=two", false), ("&message=", false), ("&message=1%202", false)] {
        let handed = parse(&format!("cursio://thread?agent=claude&session={SESSION}{query}"));
        assert_eq!(matches!(handed, Some(Ok(_))), taken, "{query:?}: {handed:?}");
    }
}

#[test]
fn a_thread_link_that_is_not_whole_is_refused_with_a_reason_that_is_not_the_one_for_an_act_that_is_not_known() {
    for url in [
        // No agent, no session, an agent that is none of the nine, and a session that is a path, a flag or a word that hides something.
        format!("cursio://thread?session={SESSION}"),
        "cursio://thread?agent=claude".to_string(),
        format!("cursio://thread?agent=nothing&session={SESSION}"),
        "cursio://thread?agent=claude&session=..%2F..%2Fetc".to_string(),
        "cursio://thread?agent=claude&session=--resume".to_string(),
        "cursio://thread?agent=claude&session=a%00b".to_string(),
        format!("cursio://thread?agent=claude&session={SESSION}%E2%80%AE"),
        // A field twice is two readings of one link.
        format!("cursio://thread?agent=claude&agent=codex&session={SESSION}"),
        format!("cursio://thread?agent=claude&session={SESSION}&session={SESSION}"),
    ] {
        let handed = parse(&url);
        assert!(matches!(&handed, Some(Err(why)) if *why != Refusal::Unknown), "{url}: {handed:?}");
    }
}
