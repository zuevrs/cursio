//! Floating panes on the server (`build81`, f4, `Request::Float`): what the server says of a pane that a window floats over its tab, and that
//! nothing else of the pane changes. The picture in picture is the window's (`workspace/float/`): the server keeps one word, so that
//! `cursio ps` and a window that comes up later can say it. The windows' part is `workspace/float_lives_tests.rs`.

use super::light_tests::window;
use super::*;
use super::light_tests::heard;

#[test]
fn a_pane_that_floats_says_so_in_what_the_server_says_of_it_and_one_that_does_not_says_nothing() {
    let server = Server::new_test_server();
    let _agent = server.add_test_pane(1, None, "claude", None);
    let _shell = server.add_test_pane(2, None, "zsh", None);
    assert!(server.infos().iter().all(|info| !info.floating));
    server.set_floating(1, true).expect("a pane of this server");
    let infos = server.infos();
    assert!(infos.iter().find(|info| info.id == 1).unwrap().floating);
    assert!(!infos.iter().find(|info| info.id == 2).unwrap().floating);
    // A pane that does not float says nothing: what an older reader sees of the list is what it saw.
    let plain = serde_json::to_string(infos.iter().find(|info| info.id == 2).unwrap()).unwrap();
    assert!(!plain.contains("floating"), "{plain}");
    server.set_floating(1, false).expect("and the word goes again");
    assert!(server.infos().iter().all(|info| !info.floating));
    assert!(server.set_floating(99, true).is_err(), "a pane that is nobody's cannot float");
}

#[test]
fn floating_changes_nothing_else_of_a_pane_it_stays_parked_or_not_and_keeps_its_helpers_and_its_agent() {
    let server = Server::new_test_server();
    let _lead = server.add_test_pane(1, None, "claude", None);
    let _helper = server.add_test_pane(2, Some(1), "claude", None);
    server.say_test_pane(1, AgentState::Working, Some("claude"), Some("on it"));
    server.set_parked(2, true).unwrap();
    server.set_floating(1, true).unwrap();
    server.say_test_pane(1, AgentState::Waiting, Some("claude"), Some("May I run the tests?"));
    let infos = server.infos();
    let lead = infos.iter().find(|info| info.id == 1).unwrap();
    assert!(lead.floating && !lead.parked);
    assert_eq!(lead.status.as_ref().map(|status| status.state), Some(AgentState::Waiting), "the server hears it as it hears any pane");
    assert_eq!(lead.children, vec![2], "its helpers are still under it");
    assert!(infos.iter().find(|info| info.id == 2).is_some_and(|info| info.parked && !info.floating), "the word is its own: a parked pane does not float");
    assert!(server.pane(1).is_some(), "the pane is still the server's own");
}

#[test]
fn the_request_to_float_is_answered_ok_and_the_list_says_the_word_and_a_pane_nobody_has_is_answered_in_words() {
    let server = Server::new_test_server();
    let _one = server.add_test_pane(1, None, "zsh", None);
    let _two = server.add_test_pane(2, None, "zsh", None);
    let (client, queue) = window(1);
    lock(&server.clients).push(client.clone());
    let _ = heard(&queue);
    assert!(server.handle(&client, Request::Float { pane: 2, on: true }));
    assert_eq!(heard(&queue), vec![Reply::Ok]);
    assert!(server.handle(&client, Request::List));
    let listed = heard(&queue).into_iter().find_map(|reply| match reply {
        Reply::Panes(panes) => Some(panes),
        _ => None,
    });
    let listed = listed.expect("the list");
    assert_eq!(listed.iter().filter(|info| info.floating).map(|info| info.id).collect::<Vec<_>>(), vec![2]);
    assert!(server.handle(&client, Request::Float { pane: 99, on: true }), "the connection goes on");
    assert!(
        matches!(heard(&queue).as_slice(), [Reply::Error { pane: Some(99), message }] if message == "no such pane"),
        "a pane that is nobody's is told in words"
    );
}

#[test]
fn a_server_says_in_its_greeting_that_it_reads_float_and_the_request_needs_that_word() {
    // Mended in build81 (f6) to the new fact: the list of words gained `restart` after `float` (`server_restart_tests.rs` pins that word on its own).
    // Mended again in build109 (t5): it gained `notify` after `restart`; and in build214 (t3) `wake_mode` after `notify` (`server_wake_mode_tests.rs` pins that word on its own).
    // And for taking a plugin away: it gained `plugin_remove` after `wake_mode` (`plugin_cmd_remove_tests.rs` pins that word on its own).
    // And for who else is attached (b3716): it gained `away` after that (`wire/away_tests.rs` and `wire/gate_tests.rs` pin that word on their own).
    // Mended in b2918 to the new fact: it gained `plugin_prompts` after that, for the questions that plugins ask (`server_plugin_prompts_tests.rs` pins that word on its own).
    // And for the screen of an earlier time (b1704): it gained `read_at` after that (`server_read_at_tests.rs` and `wire/gate_tests.rs` pin that word on their own).
    // Mended in b2778 to the new fact: it gained `workflow` last, for the runs that agents keep (`server_workflow_tests.rs` and `wire/gate_tests.rs` pin that word on their own).
    // Mended in b1703 to the new fact: it gained `tape_at` after that, for the bar under a pane that goes back (`server_tape_at_tests.rs` pins that word on its own).
    // Mended to the new fact: it gained `events` after that, for `cursio events` (`wire/events_tests.rs` and `wire/gate_tests.rs` pin that word on their own).
    // Mended to the NEW fact: it gained `arrange` after that, for the panes that a command line arranges (`wire/arrange_tests.rs` pins that word on its own).
    // And for a closed tab's programs that stay alive for a while: it gained `keep` after that (`server_keep_tests.rs` pins that word on its own).
    // Mended to the NEW fact: it gained `automation` after that, for an agent's ask of an Automation (`wire/automation_tests.rs` pins that word on its own).
    // And for the arranging verbs and the kinds of event that came later: it gained `arrange_more` and then `events_more` (`wire/arrange_more_tests.rs` pins those two on their own).
    // Mended to the NEW fact: it gained `queued` last, for a start that waits for a place in the server (`wire/queued_tests.rs` pins that word on its own).
    // Mended to the NEW fact: and `queued_apart` after that, for the starts that a window has held in a thread of the server's own (`wire/queued_apart_tests.rs` pins that word on its own).
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut words = vec![
            "float".to_string(),
            "restart".to_string(),
            "notify".to_string(),
            "wake_mode".to_string(),
            "plugin_remove".to_string(),
            "away".to_string(),
            "plugin_prompts".to_string(),
            "read_at".to_string(),
            "workflow".to_string(),
            "tape_at".to_string(),
            "events".to_string(),
            "arrange".to_string(),
            "keep".to_string(),
            "automation".to_string(),
            "arrange_more".to_string(),
            "events_more".to_string(),
            "queued".to_string(),
            "queued_apart".to_string(),
    ];
    // Mended to the NEW fact: a server of unix says `upgrade` last, for the turn into another build in place (`wire::READS_UPGRADE`; a server of Windows never says it).
    #[cfg(unix)]
    words.push("upgrade".to_string());
    // Mended to the NEW fact: `input_if` came after `upgrade` for the typed words and the keys that are held to what the agent said (`wire/input_if_tests.rs`), and `input_once` after it for the intent that such input
    // may carry (`server_typed_once_tests.rs`); both are said by a server of every system.
    words.push("input_if".to_string());
    words.push("input_once".to_string());
    assert_eq!(wire::reads(), words);
    assert_eq!(Request::Float { pane: 1, on: true }.needs_read(), Some(wire::READS_FLOAT));
    assert_eq!(Request::Park { pane: 1, on: true }.needs_read(), None, "what came before is not asked for by a word");
    assert_eq!(Request::List.needs_read(), None);
    let welcome = Reply::Welcome {
        version: wire::VERSION,
        server_id: 1,
        pid: 1,
        panes: Vec::new(),
        chat_tokens: true,
        parent_panes: Vec::new(),
        plugins: true,
        manager: true,
        wake: None,
        park: true,
        reads: wire::reads(),
        build: None,
    };
    let said = serde_json::to_string(&welcome).unwrap();
    // Mended in build109 (t5) to the new fact: the greeting says `notify` after `restart`; and in build214 (t3): `wake_mode` after `notify`; and `plugin_remove` after it; and `away` after it (b3716); and `plugin_prompts` after it (b2918); and `read_at` after it (b1704); and `workflow` after it (b2778); and `tape_at` after it (b1703); and `events` after it, for `cursio events`; and `arrange` after it; and `keep` after it; and `automation` after it; and, mended to the NEW fact, `arrange_more` and `events_more` last.
    // Mended to the NEW fact: a server of unix says `upgrade` after `queued_apart` (`wire::READS_UPGRADE`), and every server says `input_if` and `input_once` after that, so the list ends with those words.
    let end = if cfg!(unix) { "\"queued_apart\",\"upgrade\",\"input_if\",\"input_once\"]" } else { "\"queued_apart\",\"input_if\",\"input_once\"]" };
    let list = format!("\"reads\":[\"float\",\"restart\",\"notify\",\"wake_mode\",\"plugin_remove\",\"away\",\"plugin_prompts\",\"read_at\",\"workflow\",\"tape_at\",\"events\",\"arrange\",\"keep\",\"automation\",\"arrange_more\",\"events_more\",\"queued\",{end}");
    assert!(said.contains(&list), "{said}");
    assert_eq!(serde_json::from_str::<Reply>(&said).unwrap(), welcome);
    // A welcome from before has no `reads`, and reads as a server that says no word.
    let before = br#"{"Welcome":{"version":2,"server_id":7,"pid":1,"panes":[],"chat_tokens":true,"parent_panes":[],"manager":true,"park":true}}"#;
    let Reply::Welcome { reads, .. } = serde_json::from_slice(before).unwrap() else { panic!("not a welcome") };
    assert!(reads.is_empty(), "a server from before the floats does not say it reads them");
}
