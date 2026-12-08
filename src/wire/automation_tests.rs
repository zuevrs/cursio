//! The words that ask for an Automation (`Request::Automation`, `Reply::Automation`): each verb is written and read back as it was said, the ask waits at the word `automation` of the welcome and at no flag, a peer
//! that leaves out what has a default is still read, and a word that is no verb is refused. The gate is pinned with the others in `gate_tests.rs`.

use super::*;

fn asks() -> Vec<Automation> {
    let fields = |when: Option<&str>, command: Option<&str>, queue: Option<bool>| AutomationFields {
        when: when.map(str::to_string),
        command: command.map(str::to_string),
        queue,
        ..AutomationFields::default()
    };
    vec![
        Automation::Add {
            name: "nightly".into(),
            fields: AutomationFields {
                when: Some("daily 03:00".into()),
                project: Some("~/app".into()),
                agent: Some("claude".into()),
                prompt: Some("Summarise the new issues".into()),
                command: None,
                queue: Some(true),
            },
        },
        Automation::Add { name: "tidy".into(), fields: fields(Some("every 30m"), Some("cargo clean"), None) },
        Automation::Edit { name: "nightly".into(), rename: Some("morning".into()), fields: AutomationFields { prompt: Some(String::new()), ..fields(None, None, Some(false)) } },
        Automation::Edit { name: "nightly".into(), rename: None, fields: AutomationFields::default() },
        Automation::Remove { name: "nightly".into() },
    ]
}

fn request_read_back(request: &Request) -> Request {
    let bytes = control(request);
    let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else { panic!("not a request") };
    read
}

#[test]
fn every_ask_is_read_back_as_it_was_said_and_waits_at_the_word_automation() {
    for what in asks() {
        for (from, agent) in [(None, false), (Some(7), false), (Some(7), true), (None, true)] {
            let request = Request::Automation { what: what.clone(), from, agent };
            assert_eq!(request_read_back(&request), request);
            assert_eq!(request.needs_read(), Some(READS_AUTOMATION), "{request:?}");
            assert!(!request.is_plugin() && !request.needs_manager() && !request.needs_park(), "{request:?}: a word of the welcome and no flag");
        }
    }
    // A server that is out says the word as it is spelled here, so it is not taken from the constant; a new word goes at the end of the list.
    assert_eq!(READS_AUTOMATION, "automation");
    // Mended to the new fact: two words came after it (`arrange_more` and `events_more`, pinned in `arrange_more_tests.rs`), so it is no longer the last.
    assert!(reads().iter().any(|word| word == "automation"));
}

#[test]
fn the_answer_is_read_back_and_a_peer_that_leaves_out_what_has_a_default_is_still_read() {
    for reply in [
        Reply::Automation { by_person: true, said: String::new() },
        Reply::Automation { by_person: false, said: "asked the person to make the automation nightly".into() },
    ] {
        let bytes = control(&reply);
        let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else { panic!("not a reply") };
        assert_eq!(read, reply);
    }
    let said = String::from_utf8_lossy(&control(&Reply::Automation { by_person: false, said: String::new() })).to_string();
    assert!(!said.contains("by_person") && !said.contains("said"), "what has no word is left out of the line: {said}");
    let bare: Request = serde_json::from_str(r#"{"Automation":{"what":{"remove":{"name":"nightly"}}}}"#).unwrap();
    assert_eq!(bare, Request::Automation { what: Automation::Remove { name: "nightly".into() }, from: None, agent: false });
    let thin: Request = serde_json::from_str(r#"{"Automation":{"what":{"add":{"name":"a","fields":{}}},"agent":true}}"#).unwrap();
    assert_eq!(thin, Request::Automation { what: Automation::Add { name: "a".into(), fields: AutomationFields::default() }, from: None, agent: true });
}

#[test]
fn a_word_that_is_no_verb_and_a_key_of_the_wrong_kind_are_refused() {
    for text in [
        r#"{"Automation":{"what":{"launch":{"name":"x"}}}}"#,
        r#"{"Automation":{"what":{"add":{"name":"a","fields":{"queue":"yes"}}}}}"#,
        r#"{"Automation":{"what":{"remove":{}}}}"#,
        r#"{"Automation":{}}"#,
    ] {
        assert!(serde_json::from_str::<Request>(text).is_err(), "{text} was read");
    }
}

#[test]
fn the_name_and_the_word_of_an_ask_are_the_ones_the_command_line_says() {
    let all = asks();
    let said: Vec<(&str, &str)> = all.iter().map(|what| (what.verb(), what.name())).collect();
    assert_eq!(said, [("add", "nightly"), ("add", "tidy"), ("edit", "nightly"), ("edit", "nightly"), ("remove", "nightly")], "an edit that renames is still about the name it has now");
}
