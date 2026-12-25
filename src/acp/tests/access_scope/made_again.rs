//! What a session that is made again for a Thread takes from the one before it, and what it must not (`engine/scope.rs`, `engine/list_holds.rs`). The access that the Thread had is the id, the name and the
//! line that its agent gave the value: an adapter that keeps the id and the name of a value and words what it allows otherwise (Codex's `workspace-write` under a sandbox that the folder configures, a
//! profile that a project words in its own file) gives another access, which the id alone does not show. A Thread that goes on in another folder is a program that is begun there for the same session, and
//! what the Thread had is kept for it under that folder. A doubt of an empty list belongs to the program that said it. The agents are stand-ins that say what the adapters say (Codex's 2.16.1 as its source
//! words the presets and the profiles, Claude Code's, and the older list of modes of the other cards); no agent runs, and nothing is kept outside the folders that each test makes.

use super::access_evidence::AGENTS;
use super::*;

/// What Codex's adapter (2.16.1) says of its `workspace-write` preset, and what it says of the same preset where a sandbox is configured for the folder: the id and the name are the same.
const WORKSPACE_LINE: &str = "Edit workspace files; ask before writing outside the workspace or accessing the network.";
const CONFIGURED_LINE: &str = "Edit files allowed by the configured sandbox and ask for approval when required.";

/// `said` with the line `words` for the value `value`, which keeps its id and its name.
fn worded(mut said: Value, value: &str, words: &str) -> Value {
    fn word(entries: &mut [Value], value: &str, words: &str) {
        for entry in entries.iter_mut() {
            if entry["value"] == value {
                entry["description"] = json!(words);
            }
            if let Some(inner) = entry.get_mut("options").and_then(Value::as_array_mut) {
                word(inner, value, words);
            }
        }
    }
    if let Some(entries) = said["configOptions"][0].get_mut("options").and_then(Value::as_array_mut) {
        word(entries, value, words);
    }
    said
}

/// What an agent says of its session when it lists its modes the older way, `current` of the `modes`, each with the line that the agent gives it.
fn modes_worded(current: &str, modes: &[(&str, &str)]) -> Value {
    let listed: Vec<Value> = modes.iter().map(|(id, words)| json!({"id": id, "name": id, "description": words})).collect();
    json!({"sessionId": "s1", "modes": {"currentModeId": current, "availableModes": listed}})
}

/// What Droid says of its session in `current`, with the line under `level` in its older list of modes as `words`: its option has no line of its own, and the rows take the lines of that list (`mode_notes`).
fn droid_worded(current: &str, level: &str, words: &str) -> Value {
    let mut said = droid_said(current);
    if let Some(modes) = said["modes"]["availableModes"].as_array_mut() {
        for mode in modes.iter_mut().filter(|mode| mode["id"] == level) {
            mode["description"] = json!(words);
        }
    }
    said
}

/// What the Thread of Codex calls its agent: the record of its access is read by it.
fn codex() -> &'static str {
    VendorId::Codex.spec().display_name
}

/// The folder of a Thread of no project and a project, under `state`, made.
fn two_folders(state: &Scratch) -> (PathBuf, PathBuf) {
    let (thread, project) = (state.path().join("thread"), state.path().join("project"));
    std::fs::create_dir_all(&thread).expect("a folder");
    std::fs::create_dir_all(&project).expect("a folder");
    (thread, project)
}

// ---- the same value, worded otherwise

#[test]
fn a_value_that_keeps_its_id_and_its_name_and_is_worded_otherwise_is_not_the_access_the_thread_had() {
    let (before, after) = ("Asks before it changes anything.", "Changes what it likes without asking.");
    for agent in AGENTS {
        let [had, ..] = agent.ids();
        let state = Scratch::new("made-again-worded");
        closed(&state, agent.options(), worded(agent.said(had), had, before), &[]);
        let mut talk = reopened(&state, agent.options(), worded(agent.said(had), had, after));
        let told = talk.heard();
        let said = access_notes(&told);
        assert_eq!(said.len(), 1, "{agent:?}: {told:?}");
        assert!(said[0].1, "{agent:?}: it holds what waits: {said:?}");
        assert!(said[0].0.contains(before) && said[0].0.contains(after), "{agent:?}: the name is the same, so it says the two lines: {said:?}");
        say(&mut talk, "go");
        assert!(prompts_sent(&talk).is_empty(), "{agent:?}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.queued_words(), ["go"], "{agent:?}");
        talk.says(chat::Input::SendNow { at: 0, text: "go".into() });
        assert_eq!(prompts_sent(&talk), ["go"], "{agent:?}: the person's word lets the message go, once");
        assert!(access_notes(&talk.heard()).is_empty(), "{agent:?}: what they accepted is not said again");
    }
}

#[test]
fn a_preset_that_codex_words_for_a_configured_sandbox_is_told_apart_from_the_one_the_thread_had() {
    // The adapter gives `workspace-write` the same id and name where the folder configures a sandbox, and another line.
    let state = Scratch::new("made-again-preset");
    closed(&state, codex_in(&std::env::temp_dir()), worded(said_in("workspace-write", &[]), "workspace-write", WORKSPACE_LINE), &[]);
    let mut talk = reopened(&state, codex_in(&std::env::temp_dir()), worded(said_in("workspace-write", &[]), "workspace-write", CONFIGURED_LINE));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("Workspace access") && said[0].0.contains(CONFIGURED_LINE) && said[0].0.contains(WORKSPACE_LINE), "{said:?}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    // The same line again is the same access: nothing is said and nothing is held.
    let again = Scratch::new("made-again-preset-same");
    closed(&again, codex_in(&std::env::temp_dir()), worded(said_in("workspace-write", &[]), "workspace-write", CONFIGURED_LINE), &[]);
    let mut same = reopened(&again, codex_in(&std::env::temp_dir()), worded(said_in("workspace-write", &[]), "workspace-write", CONFIGURED_LINE));
    assert!(access_notes(&same.heard()).is_empty());
    say(&mut same, "go");
    assert_eq!(prompts_sent(&same), ["go"]);
}

#[test]
fn every_agent_whose_card_rates_its_modes_holds_a_thread_whose_mode_the_agent_words_otherwise() {
    // (agent, the mode the Thread had, another that it lists): the ids are those that the card of the agent rates.
    let cases = [
        (VendorId::Antigravity, "default", "accept-edits"),
        (VendorId::Claude, "default", "bypassPermissions"),
        (VendorId::Codex, "read-only", "agent-full-access"),
        (VendorId::Cursor, "plan", "agent"),
        (VendorId::Devin, "ask", "bypass"),
        (VendorId::Dsh, "plan", "agent"),
        (VendorId::Gemini, "default", "yolo"),
        (VendorId::OpenCode, "plan", "build"),
    ];
    let (before, after) = ("Asks before it changes anything.", "Changes what it likes without asking.");
    for (n, (vendor, had, other)) in cases.into_iter().enumerate() {
        let at = vendor.spec().display_name;
        let state = Scratch::new(&format!("made-again-card-{n}"));
        closed(&state, thread_of(vendor), modes_worded(had, &[(had, before), (other, "Another.")]), &[]);
        // Said again as it was said, the value is the access that the Thread had.
        let mut same = reopened(&state, thread_of(vendor), modes_worded(had, &[(had, before), (other, "Another.")]));
        assert!(access_notes(&same.heard()).is_empty(), "{at}: the same line is the same access");
        // Said with another line, it is not.
        let mut talk = reopened(&state, thread_of(vendor), modes_worded(had, &[(had, after), (other, "Another.")]));
        let told = talk.heard();
        let said = access_notes(&told);
        assert!(said.len() == 1 && said[0].1 && said[0].0.contains(before) && said[0].0.contains(after), "{at}: {told:?}");
        say(&mut talk, "go");
        assert!(prompts_sent(&talk).is_empty(), "{at}: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.queued_words(), ["go"], "{at}");
    }
}

#[test]
fn a_level_that_droid_words_otherwise_in_its_older_list_is_not_the_access_the_thread_had() {
    // Droid names its mode by an id of its own (`autonomy_level`); the line of a level is the one that its older list of modes says with the session.
    let (before, after) = ("Build feature specs (read-only)", "Build feature specs and apply them");
    let state = Scratch::new("made-again-droid");
    closed(&state, thread_of(VendorId::Droid), droid_worded("spec", "spec", before), &[]);
    let mut same = reopened(&state, thread_of(VendorId::Droid), droid_worded("spec", "spec", before));
    assert!(access_notes(&same.heard()).is_empty(), "the same line is the same access");
    let mut talk = reopened(&state, thread_of(VendorId::Droid), droid_worded("spec", "spec", after));
    let told = talk.heard();
    let said = access_notes(&told);
    assert!(said.len() == 1 && said[0].1 && said[0].0.contains(before) && said[0].0.contains(after), "{told:?}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["go"]);
}

#[test]
fn an_agent_whose_card_rates_none_of_its_modes_is_left_as_it_was_when_it_words_a_mode_otherwise() {
    for (n, vendor) in [VendorId::Grok, VendorId::Hermes].into_iter().enumerate() {
        let at = vendor.spec().display_name;
        let state = Scratch::new(&format!("made-again-unrated-{n}"));
        closed(&state, thread_of(vendor), modes_worded("default", &[("default", "One line."), ("yolo", "Another.")]), &[]);
        let mut talk = reopened(&state, thread_of(vendor), modes_worded("default", &[("default", "A second line."), ("yolo", "Another.")]));
        assert!(access_notes(&talk.heard()).is_empty(), "{at}: nothing is said of a mode that no row of its card rates");
        assert!(!state.path().join("scopes").exists(), "{at}: and nothing is kept of it");
    }
}

#[test]
fn a_line_that_one_side_does_not_say_is_no_difference_in_what_the_access_allows() {
    // The record of a Thread has no line where the agent gave none; the agent that comes may give one, or the other way round.
    for agent in AGENTS {
        let [had, ..] = agent.ids();
        for (n, (before, after)) in [("", "A line."), ("A line.", ""), ("", "")].into_iter().enumerate() {
            let state = Scratch::new(&format!("made-again-missing-{n}"));
            closed(&state, agent.options(), worded(agent.said(had), had, before), &[]);
            let mut talk = reopened(&state, agent.options(), worded(agent.said(had), had, after));
            let told = talk.heard();
            assert!(access_notes(&told).is_empty(), "{agent:?}: {before:?}, then {after:?}: {told:?}");
        }
    }
}

#[test]
fn two_agents_reusing_a_session_id_in_one_folder_keep_both_access_checks() {
    let state = Scratch::new("made-again-shared-session");
    let folder = Scratch::new("shared-session-project");
    let cwd = folder.create();
    for agent in AGENTS {
        let options = Options { cwd: cwd.to_path_buf(), ..agent.options() };
        closed(&state, options, agent.said(agent.ids()[0]), &[]);
    }
    for agent in AGENTS {
        let options = Options { cwd: cwd.to_path_buf(), ..agent.options() };
        let mut talk = reopened(&state, options, agent.said(agent.ids()[1]));
        let notes = access_notes(&talk.heard());
        assert!(notes.len() == 1 && notes[0].1, "{agent:?}: {notes:?}");
        say(&mut talk, "review");
        assert!(prompts_sent(&talk).is_empty(), "{agent:?}");
        assert_eq!(talk.engine.queued_words(), ["review"]);
        talk.says(chat::Input::SendNow { at: 0, text: "review".into() });
        assert_eq!(prompts_sent(&talk), ["review"]);
    }
}

#[test]
fn a_record_that_was_kept_before_lines_were_kept_still_reads_and_says_no_difference() {
    let state = Scratch::new("made-again-old-record");
    closed(&state, codex_in(&std::env::temp_dir()), said_in("workspace-write", &[]), &[]);
    let kept: Vec<PathBuf> = std::fs::read_dir(state.path().join("scopes")).expect("the records").flatten().map(|entry| entry.path()).collect();
    assert_eq!(kept.len(), 1, "{kept:?}");
    // What an older Cursio wrote has no line.
    let mut record: Value = serde_json::from_slice(&std::fs::read(&kept[0]).expect("the record")).expect("JSON");
    assert!(record.as_object_mut().expect("an object").remove("words").is_some(), "the record keeps the line: {record}");
    crate::atomic_file::write(&kept[0], &serde_json::to_vec(&record).expect("JSON"), crate::atomic_file::Mode::Exact(0o600)).expect("the record is written");
    assert_eq!(crate::acp::engine::kept_access_in(state.path(), &std::env::temp_dir(), "s1", codex()).as_deref(), Some("workspace-write"), "it is still read");
    let mut talk = reopened(&state, codex_in(&std::env::temp_dir()), worded(said_in("workspace-write", &[]), "workspace-write", CONFIGURED_LINE));
    assert!(access_notes(&talk.heard()).is_empty(), "a Thread that has no line kept is not held for the line that the agent gives now");
}

#[test]
fn a_permission_profile_that_is_worded_otherwise_holds_what_waits_and_one_that_is_worded_as_it_was_holds_nothing() {
    let wider: Profile = (REVIEW.0, REVIEW.1, "Reads the folder and writes into it.");
    let state = Scratch::new("made-again-profile");
    let (mut talk, told) = reopens(&state, (REVIEW.0, &[REVIEW]), said_in(REVIEW.0, &[wider]));
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains(REVIEW.2) && said[0].0.contains(wider.2), "{said:?}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["go"]);
    let kept = Scratch::new("made-again-profile-same");
    let (mut same, told) = reopens(&kept, (REVIEW.0, &[REVIEW]), said_in(REVIEW.0, &[REVIEW]));
    assert!(access_notes(&told).is_empty(), "{told:?}");
    say(&mut same, "go");
    assert_eq!(prompts_sent(&same), ["go"]);
}

#[test]
fn a_permission_change_at_the_end_of_a_long_profile_holds_the_restored_queue() {
    let details = "Scope includes the current project and its test fixtures. ".repeat(10);
    let profile = |rule: &str| worded(said_in(REVIEW.0, &[REVIEW]), REVIEW.0, &format!("{details}{rule}"));
    let folder = std::env::temp_dir();
    let state = Scratch::new("long-profile-changed");
    closed(&state, codex_in(&folder), profile("Read only."), &["review"]);
    let mut talk = reopened(&state, codex_in(&folder), profile("Write allowed."));
    let notes = access_notes(&talk.heard());
    assert_eq!(notes.len(), 1);
    assert!(notes[0].1 && notes[0].0.contains("Read only.") && notes[0].0.contains("Write allowed."));
    assert!(prompts_sent(&talk).is_empty());
    assert_eq!(talk.engine.queued_words(), ["review"]);
    talk.says(chat::Input::SendNow { at: 0, text: "review".into() });
    assert_eq!(prompts_sent(&talk), ["review"]);

    let same = Scratch::new("long-profile-unchanged");
    closed(&same, codex_in(&folder), profile("Read only."), &[]);
    let mut talk = reopened(&same, codex_in(&folder), profile("Read only."));
    assert!(access_notes(&talk.heard()).is_empty());
    say(&mut talk, "review");
    assert_eq!(prompts_sent(&talk), ["review"]);
}

// ---- a Thread that goes on in another folder

#[test]
fn a_thread_that_goes_on_in_a_project_is_judged_by_the_access_it_had_where_it_was() {
    let state = Scratch::new("made-again-project");
    let (thread, project) = two_folders(&state);
    closed(&state, codex_in(&thread), said_in("read-only", &[]), &[]);
    let kept = |folder: &Path| crate::acp::engine::kept_access_in(state.path(), folder, "s1", codex());
    assert_eq!(kept(&project), None, "nothing is kept for the session under the project");
    // Another agent's record, another session and a folder that kept nothing are not carried.
    assert!(!crate::acp::engine::carry_access_in(state.path(), &thread, &project, "s1", VendorId::Claude.spec().display_name));
    assert!(!crate::acp::engine::carry_access_in(state.path(), &thread, &project, "s2", codex()));
    assert!(!crate::acp::engine::carry_access_in(state.path(), &project, &thread, "s1", codex()));
    assert_eq!(kept(&project), None);
    // What the window does before it begins the program that goes on in the project.
    assert!(crate::acp::engine::carry_access_in(state.path(), &thread, &project, "s1", codex()));
    assert_eq!(kept(&project).as_deref(), Some("read-only"), "the session has what it had under the project");
    assert_eq!(kept(&thread).as_deref(), Some("read-only"), "and what was kept where the Thread was stays");
    // The program that is begun there goes back to the session, and the agent says an access that is wider than the Thread had.
    let mut talk = reopened(&state, codex_in(&project), said_in("agent", &[]));
    // It goes back to the session that the Thread has, in the project, so that what was said before goes on from there.
    let begins = talk.sent.iter().find(|line| matches!(line["method"].as_str(), Some("session/load" | "session/resume"))).expect("a request for the session").clone();
    assert_eq!(begins["params"]["sessionId"], "s1");
    assert_eq!(begins["params"]["cwd"], json!(project.to_string_lossy().into_owned()), "in the project that was chosen");
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("Auto review") && said[0].0.contains("Read-only"), "{said:?}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["go"]);
    talk.says(chat::Input::SendNow { at: 0, text: "go".into() });
    assert_eq!(prompts_sent(&talk), ["go"], "the person's word lets it go, once");
    let sent = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").expect("the message went");
    assert_eq!(sent["params"]["sessionId"], "s1", "to the session that the Thread had");
    assert_eq!(kept(&project).as_deref(), Some("agent"), "and the access that they let it go on in is what it has");
}

#[test]
fn an_unproven_profile_requires_a_confirmed_access_choice_in_the_project() {
    use crate::vendors::session_actions::Said;
    let state = Scratch::new("project-access-choice");
    let (thread, project) = two_folders(&state);
    let profiles = Profiles::new("project-access-store", Product::Codex);
    let name = "a".repeat(68);
    accounts::add_in(&profiles.base, Product::Codex, &name, NOW).unwrap();
    profiles.switch_to(&name);
    let dir = profiles.dir(&name);
    let label = Said::account_name(&dir);
    let open = |resume: bool, mode: &str| {
        let mut options = codex_in(&project);
        if resume { options.resume = Some("s1".into()); }
        let mut talk = Talk::new(options);
        talk.engine.queue_folder = Some(state.path().to_path_buf());
        talk.engine.watch_account(profiles.base.clone(), Product::Codex, Some(dir.clone()));
        up_with(&mut talk, comes_back());
        let id = talk.sent.last().unwrap()["id"].clone();
        talk.hears(json!({"jsonrpc":"2.0", "id":id, "result":said_in(mode, &[])}));
        talk
    };
    // A previous visit in this project allowed more. A label cannot import that choice.
    drop(open(false, "agent-full-access"));
    let carry = |selected: Option<&Path>| crate::acp::engine::carry_access(state.path(), &thread, &project, "s1", codex(), &label, selected);
    assert!(!carry(None));
    assert!(!carry(Some(&profiles.dir("work"))));
    assert!(carry(Some(&dir)));
    drop(open(true, "agent-full-access"));
    let mut talk = open(true, "agent-full-access");
    say(&mut talk, "review");
    assert_eq!(talk.engine.queued_words(), ["review"]);
    let send = chat::Input::SendNow { at: 0, text: "review".into() };
    talk.says(send);
    assert!(prompts_sent(&talk).is_empty());
    talk.says(chat::Input::Set { id: "mode".into(), value: "read-only".into() });
    let asked = mode_asked(&talk).expect("a request for read-only access");
    agent_refuses(&mut talk, &asked);
    talk.says(chat::Input::SendNow { at: 0, text: "review".into() });
    assert!(prompts_sent(&talk).is_empty());
    talk.says(chat::Input::Set { id: "mode".into(), value: "read-only".into() });
    let retry = mode_asked(&talk).expect("a second request");
    assert_ne!(retry["id"], asked["id"]);
    agent_takes(&mut talk, &retry, said_in("read-only", &[]));
    assert_eq!(prompts_sent(&talk), ["review"]);
    ends_turn(&mut talk, "end_turn");
    drop(talk);
    let mut returned = open(true, "read-only");
    say(&mut returned, "next");
    assert_eq!(prompts_sent(&returned), ["next"]);
}

#[test]
fn a_thread_that_goes_on_in_a_project_in_the_access_it_had_holds_nothing() {
    let state = Scratch::new("made-again-project-same");
    let (thread, project) = two_folders(&state);
    closed(&state, codex_in(&thread), said_in("read-only", &[]), &[]);
    assert!(crate::acp::engine::carry_access_in(state.path(), &thread, &project, "s1", codex()));
    let mut talk = reopened(&state, codex_in(&project), said_in("read-only", &[]));
    assert!(access_notes(&talk.heard()).is_empty());
    say(&mut talk, "go");
    assert_eq!(prompts_sent(&talk), ["go"]);
}

#[cfg(unix)]
#[test]
fn folders_that_the_person_names_by_a_link_are_read_and_kept_by_the_folder_that_the_program_has() {
    // The window names the folders as it has them; the program that works in one reads its own working folder, which the system spells with the links resolved.
    let state = Scratch::new("made-again-link");
    let (thread, project) = two_folders(&state);
    let (thread_link, project_link) = (state.path().join("thread-link"), state.path().join("project-link"));
    std::os::unix::fs::symlink(&thread, &thread_link).expect("a link");
    std::os::unix::fs::symlink(&project, &project_link).expect("a link");
    let (thread_real, project_real) = (std::fs::canonicalize(&thread).expect("a folder"), std::fs::canonicalize(&project).expect("a folder"));
    closed(&state, codex_in(&thread_real), said_in("read-only", &[]), &[]);
    assert!(crate::acp::engine::carry_access_in(state.path(), &thread_link, &project_link, "s1", codex()));
    let kept = |folder: &Path| crate::acp::engine::kept_access_in(state.path(), folder, "s1", codex());
    assert_eq!(kept(&project_real).as_deref(), Some("read-only"), "the folder that the program there has");
    assert_eq!(kept(&project_link).as_deref(), Some("read-only"), "and the folder as it was named");
    let mut talk = reopened(&state, codex_in(&project_real), said_in("agent", &[]));
    let told = talk.heard();
    assert_eq!(access_notes(&told).len(), 1, "{told:?}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
}

#[test]
fn a_profile_that_the_project_words_otherwise_holds_the_thread_that_goes_on_in_it() {
    // A project's own file words a profile that the Thread had under the same name: the agent says the same id and name, and another line.
    let worded_by_the_project: Profile = (REVIEW.0, REVIEW.1, "Reads the folder and writes into it.");
    let state = Scratch::new("made-again-project-profile");
    let (thread, project) = two_folders(&state);
    closed(&state, codex_in(&thread), said_in(REVIEW.0, &[REVIEW]), &[]);
    assert!(crate::acp::engine::carry_access_in(state.path(), &thread, &project, "s1", codex()));
    let mut talk = reopened(&state, codex_in(&project), said_in(REVIEW.0, &[worded_by_the_project]));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains(REVIEW.2) && said[0].0.contains(worded_by_the_project.2), "{said:?}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
}

// ---- a doubt of an empty list

#[test]
fn an_empty_list_that_was_doubted_of_the_program_that_went_is_doubted_again_of_the_one_that_comes() {
    let mut talk = waiting("read-only");
    let empty = || json!({"sessionUpdate": "config_option_update", "configOptions": []});
    // The first program says its options with nothing in them over chips that stand: that is not believed yet.
    talk.update(empty());
    assert_eq!(picked_now(&mut talk, "mode"), "read-only", "the chips stand");
    // The agent is begun again for the session, and the program that comes says its options as they were.
    talk.says(chat::Input::RestartAgent);
    assert_eq!(talk.wakes, ["s1"], "the program is begun again for the session that the Thread has");
    answers_load(&mut talk, said_in("read-only", &[]));
    talk.heard();
    // It says an empty list of its own, and that is the first one that it said: the doubt of the program before it is not its doubt.
    talk.update(empty());
    assert_eq!(picked_now(&mut talk, "mode"), "read-only", "its first empty list is held as any first one is");
    // Said twice in a row it is the agent's word: it has none.
    talk.update(empty());
    let told = talk.heard();
    assert!(settings_told(&told).is_empty(), "the chips go when the agent says it twice: {told:?}");
}
