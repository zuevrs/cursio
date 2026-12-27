#[test]
fn a_cold_launch_denial_is_last_and_survives_recovery_without_changing_the_driver() {
    let mut line = "cursio acp --tools browser --resume preserved -- driver --tools all".to_owned();
    assert!(super::lock_restored_tools(&mut line));
    assert_eq!(crate::agents::saved_tools_scope(&line), Some("none"));
    assert!(line.ends_with(" -- driver --tools all"));
    let capped = line.clone();
    assert!(super::lock_restored_tools(&mut line));
    assert_eq!(line, capped);
    let mut broken = "cursio acp --name -- --tools all -- other".to_owned();
    assert!(!super::lock_restored_tools(&mut broken));
}

#[test]
fn return_rebuilds_only_the_current_command_with_the_recorded_ceiling() {
    use crate::config::ChatTools;
    use crate::agents::{saved_tools_scope, acp_command_of};
    let current = r#""$CURSIO_BIN" acp --name "Field" --model current -- driver --region east --tools all"#;
    for (prior, limit, expected) in [
        ("--tools all --tools browser,git", ChatTools::Read, "read,browser,git"),
        ("--tools plugins", ChatTools::Panes, "none"),
        ("--tools all", ChatTools::None, "none"),
        ("--tools none", ChatTools::All, "none"),
        ("", ChatTools::All, "none"),
    ] {
        let saved = current.replace("--model current", prior);
        let next = super::limited_assistant_return(&saved, current, "r19", limit).unwrap();
        assert_eq!(saved_tools_scope(&next), Some(expected));
        assert_eq!(acp_command_of(&next), acp_command_of(current));
        assert!(next.contains(" --model current --resume r19 "));
        let again = super::limited_assistant_return(&next, current, "r19", ChatTools::All).unwrap();
        assert_eq!(saved_tools_scope(&again), Some(expected));
        assert!(super::limited_assistant_return(&next, &current.replace("east", "west"), "r19", limit).is_err());
    }
}

#[test]
fn a_reattached_engine_cannot_lend_its_record_to_another_thread_or_a_replacement() {
    use super::matching_attachment;
    let saved = ("one".to_string(), "active".to_string(), "line".to_string());
    let same = |live, session, agent, current, line| {
        matching_attachment(Some(&saved), live, session, agent, current, line)
    };
    assert_eq!(same(true, "active", "one", Some("active"), Some("line")), Some("line"));
    assert_eq!(same(false, "active", "one", Some("active"), Some("line")), None);
    assert_eq!(same(true, "active", "two", Some("active"), Some("line")), None);
    assert_eq!(same(true, "active", "one", None, Some("line")), None);
    assert_eq!(same(true, "active", "one", Some("sibling"), Some("line")), None);
    assert_eq!(same(true, "sibling", "one", Some("sibling"), Some("line")), None);
    assert_eq!(same(true, "active", "one", Some("active"), Some("other")), None);
    assert_eq!(matching_attachment(None, true, "active", "one", Some("active"), Some("line")), None);
}

use super::{assistant_return_line, return_words};

#[test]
fn retry_uses_only_the_verified_adapter_and_exact_session() {
    let saved = r#""$CURSIO_BIN" acp --name "Claude Code" --tools none -- '/var/agent dir/a' --resume adapter"#;
    let current = saved.replace("--tools none", "--model deep");
    // Updating the Cursio launcher does not authorize changing the adapter.
    let earlier = saved.replace(r#""$CURSIO_BIN""#, r#""/var/previous build/cursio""#);
    let line = super::assistant_return_line(&earlier, &current, "thread_91").unwrap();
    assert!(!line.contains("previous build"));
    assert!(super::assistant_return_line(&earlier, &current.replace("--resume adapter", "--resume other"), "thread_91").is_none());
    for id in ["ref_9", "conv-782"] {
        let line = assistant_return_line(saved, &current, id).expect("same adapter");
        assert_eq!(crate::agents::acp_command_of(&line), crate::agents::acp_command_of(saved));
        assert!(line.contains(&format!(" --model deep --resume {id} -- ")));
    }
    for id in ["", " ", " --", "x\r", "--help", "x | y", "$(x)", "a/../b", "abc;exit"] {
        assert!(assistant_return_line(saved, &current, id).is_none());
    }
    assert!(assistant_return_line(saved, &current.replace("dir/a", "dir/b"), "ref_9").is_none());
    assert!(assistant_return_line("other", &current, "ref_9").is_none());
}

#[test]
fn only_spoken_messages_become_display_rows() {
    use crate::chat::Item;
    let rows = return_words(&[
        Item::Said("before".to_string()),
        Item::Note { text: "lost".to_string(), bad: true },
        Item::Said("partial".to_string()),
    ]);
    assert_eq!(rows.iter().map(|row| row.text.as_str()).collect::<Vec<_>>(), ["before", "partial"]);
}

#[cfg(feature = "offscreen")]
use gpui_kit::TestAppContext;

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn assistant_resume_after_a_drop_asks_the_adapter_even_without_a_vendor_file(cx: &mut TestAppContext) {
    use super::super::assistants_tests::*;
    use super::super::profile_tab::NoProgramsOnPath;
    use crate::assistants::record::Draft;
    use crate::testkit::assistants::{of_project, seat};
    use crate::wire::AgentState;

    let _no_path = NoProgramsOnPath::new();
    let pane = 29481;
    let (opened, store) = scene(cx, "assistant-recovery", &[(pane, "work")]);
    let (_guard, handle, ws, _clock) = opened;
    let adapter = crate::testkit::stage_windows::program(&crate::testkit::scratch::fresh("retry"), "adapter", "#!/bin/sh\nexit 1\n", "exit /b 1");
    let other = project_folder("default-dir");
    let folder = project_folder("allowed-dir");
    let entry = crate::config::AcpAgentConfig {
        name: "Claude Code".into(), command: adapter.to_string_lossy().into_owned(),
        cwd: Some(other.to_string_lossy().into_owned()), ..Default::default()
    };
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.own_acp = vec![entry]));
    found_agents(cx, &ws, &["claude"]);
    let mut talks = seat("claude");
    talks.model = Some("chosen".to_string());
    let owner = store.create(Draft { talks, ..of_project("Jun", &folder.to_string_lossy()) }).unwrap();
    let session = "provider_only_83";
    tie(&store, &owner, &folder, "claude", session);
    let other_owner = store.create(Draft { talks: seat("claude"), ..of_project("Kai", &other.to_string_lossy()) }).unwrap();
    tie(&store, &other_owner, &other, "claude", "foreign");
    changed(cx, &ws);
    let initial = ws.read_with(cx, |ws, _| ws.assistant_entry("claude").unwrap().resume_line(session).unwrap());
    claude_thread(cx, &ws, pane, &folder, session, AgentState::Done);
    with(cx, handle, &ws, |ws, _, cx| {
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.started_as(&initial));
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            terminal.hears(&[crate::chat::Event::Said { text: "partial reply".into(), fresh: true }], cx);
            terminal.process_is("cursio", cx);
            terminal.process_is("zsh", cx);
            terminal.cwd = Some(other.clone());
        });
        let super::ThreadReturn::Assistant { folder: selected, line, .. } = ws.thread_return(pane, None, cx) else {
            panic!("a verified provider conversation can be retried");
        };
        assert_eq!(selected, folder);
        assert!(line.contains(&format!(" --resume {session} ")));
        assert!(matches!(ws.thread_return(pane, Some("foreign"), cx), super::ThreadReturn::Refuse));
        assert!(ws.panes.contains_key(&pane));
        let saved_scope = ws.panes[&pane].terminal.read(cx).draft_scope().map(str::to_owned);
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.set_draft_scope(Some("another:project".to_string())));
        assert!(matches!(ws.thread_return(pane, None, cx), super::ThreadReturn::Refuse));
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.set_draft_scope(saved_scope));
    });
    super::super::popover_kit::click(cx, handle, "chat-ended", "chat-ended-resume");
    ws.read_with(cx, |ws, cx| {
        let replacement = ws.tabs[ws.active].focused;
        assert_ne!(replacement, pane);
        let terminal = ws.panes[&replacement].terminal.read(cx);
        assert_eq!(terminal.session(), Some(session));
        let typed = terminal.initial_command().unwrap();
        assert_eq!(crate::agents::acp_command_of(typed), crate::agents::acp_command_of(&initial));
        assert!(typed.contains(&format!(" --resume {session} ")));
        assert!(typed.contains(" --model ") && typed.contains("chosen"));
        assert!(!typed.contains(" --cwd "));
        assert!(!typed.contains(" --prompt "));
        assert_eq!(terminal.cwd.as_deref(), Some(folder.as_path()));
    });
    let second = ws.read_with(cx, |ws, _| ws.tabs[ws.active].focused);
    let terminal = cx.update(|cx| ws.read(cx).panes[&second].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| {
        use crate::chat::Event;
        terminal.hears(&[Event::Reset, Event::Hello {
            who: "Claude Code".into(), cwd: folder.to_string_lossy().into_owned(), ready: false, session: Some(session.into()),
        }, Event::Note { text: "unavailable".into(), bad: true }, Event::Over], cx);
    }));
    ws.read_with(cx, |ws, cx| {
        let again = ws.tie_of_pane(second, &store.read(), cx).expect("a failed request still belongs to the same assistant");
        assert_eq!(again.assistant, owner);
        let log = ws.panes[&second].terminal.read(cx).chat().unwrap();
        assert!(log.items.iter().any(|row| matches!(row, crate::chat::Item::Said(text) if text == "partial reply")));
        assert!(!ws.assistant_waits_for_tie(second));
        assert!(matches!(ws.thread_return(second, Some(session), cx), super::ThreadReturn::Assistant { .. }));
    });
}
