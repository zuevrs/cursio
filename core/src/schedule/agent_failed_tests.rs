//! `on agent_failed "NAME/SEAT"`: read as the seat of `agent_done` is read, pointed at in the same words when it is said wrong, an event and not a time.

use super::*;

#[test]
fn a_failed_agent_is_an_event_of_its_seat_that_is_read_as_a_done_one_is() {
    assert_eq!(Spec::parse(r#"on agent_failed "work/builder""#).unwrap(), Spec::AgentFailed { rig: "work".into(), seat: "builder".into() });
    assert_eq!(Spec::parse("on agent_failed work/builder").unwrap(), Spec::AgentFailed { rig: "work".into(), seat: "builder".into() }, "the quotes are for a name with a space in it");
    assert_eq!(Spec::parse(r#"ON Agent_Failed "Work/Builder""#).unwrap(), Spec::AgentFailed { rig: "Work".into(), seat: "Builder".into() }, "the word is any case, and the names keep theirs");
    let done = Spec::parse(r#"on agent_done "work/builder""#).unwrap();
    assert_ne!(done, Spec::parse(r#"on agent_failed "work/builder""#).unwrap(), "a done agent and a failed one are two events");
    let failed = Spec::parse(r#"on agent_failed "work/builder""#).unwrap();
    assert!(failed.is_event(), "an event is not a time");
    assert_eq!(next_after(&failed, 1_800_000_000, &Zone::utc()), None, "and no clock has it next");
}

#[test]
fn a_failed_agent_that_is_said_wrong_is_pointed_at_with_what_would_be_right() {
    let seat = "a seat is written as NAME/SEAT: a pane called NAME/SEAT, or a run of the Automation NAME";
    let table: [(&str, usize, &str); 8] = [
        ("on agent_failed", 15, r#"the seat ("NAME/SEAT") is missing"#),
        (r#"on agent_failed "builder""#, 16, seat),
        (r#"on agent_failed "work/""#, 16, seat),
        (r#"on agent_failed "/builder""#, 16, seat),
        (r#"on agent_failed "a/b/c""#, 16, seat),
        (r#"on agent_failed "work/builder" now"#, 31, "`now` is more than the schedule says"),
        (r#"on agent_failed "work/builder"#, 16, "never closed"),
        ("on agent_fail \"work/builder\"", 3, "`agent_fail` is not an event: file_changed, agent_done, agent_failed or github"),
    ];
    for (said, at, words) in table {
        let error = Spec::parse(said).expect_err(said);
        assert_eq!(error.at, at, "{said:?}: {error}");
        assert!(error.message.contains(words), "{said:?}: {:?} should say {words:?}", error.message);
    }
}
