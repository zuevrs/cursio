//! What a Thread had is found again by the place of its folder and not by how the folder is spelled (`engine/scope.rs`). A Windows laptop names one folder in several ways (a drive in capitals or in small
//! letters, `\` or `/` between the names, a `\` at the end, the `\\?\` that the system puts in front of a path that was made whole), and a Thread that goes back to its session in a folder that is spelled otherwise than it was
//! left in is the same Thread: held to the access that it had there, and not taken for a new one that takes whatever its agent gives it. The names have a space and letters of another script in them. Where a system
//! has one spelling for a folder (a Unix), another spelling is another place, and what was kept for one is not read for the other, as it is not for the messages that wait (`windows_targets.rs`). The agents are stand-ins
//! that say what Codex's adapter says and what omp's own protocol lists; no agent runs, no folder of these names is made or read, and nothing is kept outside the folders that each test makes.

use super::*;

/// A folder with what a name may have in it: a space, letters of another script and a number sign, as a Windows laptop spells it, with a drive letter and backslashes. Any other system has the same names in a place of
/// its own that is absolute and has nothing in it (the engine walks up from a folder to look for a git folder, and from one that is not absolute the walk ends in the folder that the test runs in).
#[cfg(windows)]
const FOLDER: &str = r"C:\Users\Анна Петрова\проект №1";
#[cfg(not(windows))]
const FOLDER: &str = "/no-such-place/Анна Петрова/проект №1";

/// The agents that the folders are asked of: Codex's adapter (its mode is an option of its own) and omp's own protocol, which lists `default` and `plan`, the one of them that the card rates.
#[derive(Clone, Copy, Debug)]
enum Agent {
    Codex,
    Omp,
}

impl Agent {
    const ALL: [Agent; 2] = [Agent::Codex, Agent::Omp];

    fn vendor(self) -> VendorId {
        match self {
            Agent::Codex => VendorId::Codex,
            Agent::Omp => VendorId::Omp,
        }
    }

    /// What the agent is called by the record of its Thread.
    fn named(self) -> &'static str {
        self.vendor().spec().display_name
    }

    /// The mode the Thread had, and the one that a session made again comes up in: it is wider than that, or not known to be as narrow.
    fn modes(self) -> (&'static str, &'static str) {
        match self {
            Agent::Codex => ("read-only", "agent"),
            Agent::Omp => ("plan", "default"),
        }
    }

    /// The words that the agent gives those two modes, as the Thread says them.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Agent::Codex => ("Read-only", "Auto review"),
            Agent::Omp => ("plan", "default"),
        }
    }

    fn options(self, folder: &str) -> Options {
        Options { cwd: PathBuf::from(folder), ..thread_of(self.vendor()) }
    }

    fn said(self, mode: &str) -> Value {
        match self {
            Agent::Codex => said_in(mode, &[]),
            Agent::Omp => modes_said(mode, &["default", "plan"]),
        }
    }
}

/// The folder `FOLDER` spelled the other ways that another program, or the same one, may say it, with whether the system takes each for the same place (`os_fs::same_place`): a Windows does not tell the spellings
/// apart, and the folder that is beside it is another. A Unix has one spelling for a folder, and it is asked here only of the spellings that no system reads as the same.
fn spellings() -> Vec<(&'static str, String, bool)> {
    let other_separator = if cfg!(windows) { FOLDER.replace('\\', "/") } else { format!("/{}", FOLDER[1..].replace('/', "\\")) };
    let mut spellings = vec![
        ("the same spelling", FOLDER.to_string(), true),
        ("another case", FOLDER.to_lowercase(), cfg!(windows)),
        ("the other separator", other_separator, cfg!(windows)),
        ("another folder in the same parent", FOLDER.replace("проект №1", "проект №2"), false),
    ];
    if cfg!(windows) {
        spellings.push(("a separator at the end", format!(r"{FOLDER}\"), true));
        // The spelling that Windows gives a path that was made whole (`std::fs::canonicalize` says it so): a program that reads its own working folder may say it.
        spellings.push(("the verbatim spelling", format!(r"\\?\{FOLDER}"), true));
    }
    for (name, other, same) in &spellings {
        assert_eq!(crate::os_fs::same_place(Path::new(FOLDER), Path::new(other)), *same, "{name} ({other}): the list says what the system says");
    }
    spellings
}

/// What the agent kept for the session `s1` in `folder`, as a window asks for it.
fn kept(state: &Scratch, agent: Agent, folder: &str) -> Option<String> {
    crate::acp::engine::kept_access_in(state.path(), Path::new(folder), "s1", agent.named())
}

/// The file that a record was kept in before the place of a folder was the key of its name: by the folder as it was spelled.
fn spelled_file(state: &Scratch, folder: &str) -> PathBuf {
    let key = format!("scope-session:{}:s1", Path::new(folder).display());
    state.path().join("scopes").join(format!("{:016x}.scope.json", crate::scrollsave::checksum(key.as_bytes())))
}

/// The records that `state` holds.
fn records(state: &Scratch) -> Vec<PathBuf> {
    std::fs::read_dir(state.path().join("scopes")).expect("the records").flatten().map(|entry| entry.path()).collect()
}

/// The one record that `state` holds.
fn the_record(state: &Scratch) -> PathBuf {
    let kept = records(state);
    assert_eq!(kept.len(), 1, "{kept:?}");
    kept[0].clone()
}

#[test]
fn a_thread_that_goes_back_in_a_folder_with_a_space_and_other_letters_in_its_name_is_held_to_what_it_had() {
    for agent in Agent::ALL {
        let (had, now) = agent.modes();
        let (was_named, now_named) = agent.names();
        let at = format!("{agent:?}: {had}, then {now}");
        let state = Scratch::new("windows-folder-same");
        closed(&state, agent.options(FOLDER), agent.said(had), &["then this"]);
        assert_eq!(kept(&state, agent, FOLDER).as_deref(), Some(had), "{at}: what it had is kept for the folder and the session");
        let mut talk = reopened(&state, agent.options(FOLDER), agent.said(now));
        let told = talk.heard();
        let said = access_notes(&told);
        assert_eq!(said.len(), 1, "{at}: {told:?}");
        assert!(said[0].1 && said[0].0.contains(was_named) && said[0].0.contains(now_named), "{at}: {said:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "then this")), "{at}: what waited is shown waiting: {told:?}");
        assert!(prompts_sent(&talk).is_empty(), "{at}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
        talk.says(chat::Input::SendNow { at: 0, text: "then this".into() });
        assert_eq!(prompts_sent(&talk), ["then this"], "{at}: the person's word lets it go, once");
        assert_eq!(kept(&state, agent, FOLDER).as_deref(), Some(now), "{at}: and the access that they let it go on in is what it has");
    }
}

#[test]
fn a_thread_that_goes_back_in_the_folder_spelled_another_way_is_held_where_the_system_takes_it_for_the_same_folder() {
    for agent in Agent::ALL {
        let (had, now) = agent.modes();
        let (was_named, now_named) = agent.names();
        for (name, other, same) in spellings() {
            let at = format!("{agent:?}, {name} ({other})");
            let state = Scratch::new("windows-folder-spelled");
            closed(&state, agent.options(FOLDER), agent.said(had), &["the old draft"]);
            assert_eq!(kept(&state, agent, &other).as_deref(), same.then_some(had), "{at}: a window that asks by the other spelling is told what the Thread had, where it is the same folder");
            let mut talk = reopened(&state, agent.options(&other), agent.said(now));
            let told = talk.heard();
            let said = access_notes(&told);
            say(&mut talk, "go");
            // What waited is given back to the folder only as it was spelled when it was said (`windows_targets.rs`), and it waits there for the person's word whatever the access; it is never sent by itself.
            let waiting = talk.engine.queued_words();
            assert_eq!(waiting.iter().any(|words| words == "the old draft"), other == FOLDER, "{at}: what waited comes back to the spelling that it was said in and to no other: {waiting:?}");
            assert!(!prompts_sent(&talk).contains(&"the old draft".to_string()), "{at}: what waited is not sent: {:?}", talk.sent_methods());
            if same {
                assert_eq!(said.len(), 1, "{at}: {told:?}");
                assert!(said[0].1 && said[0].0.contains(was_named) && said[0].0.contains(now_named), "{at}: it holds what is said, and says what changed: {said:?}");
                assert!(prompts_sent(&talk).is_empty(), "{at}: nothing is sent in an access that the Thread never had: {:?}", talk.sent_methods());
                let place = waiting.iter().position(|words| words == "go").expect("what was just said waits");
                talk.says(chat::Input::SendNow { at: place, text: "go".into() });
                assert_eq!(prompts_sent(&talk), ["go"], "{at}: the person's word lets that one go, once");
                assert_eq!(kept(&state, agent, FOLDER).as_deref(), Some(now), "{at}: and what is kept is the access that they let it go on in, for the folder, whichever way it is asked for");
                assert_eq!(records(&state).len(), 1, "{at}: one record for the folder and the session, and not one for each way that the folder was spelled: {:?}", records(&state));
            } else {
                // A folder that is another place is another Thread: nothing was kept for it, and it takes the access that it is given.
                assert!(said.is_empty(), "{at}: {told:?}");
                assert_eq!(prompts_sent(&talk), ["go"], "{at}");
            }
        }
    }
}

#[test]
fn what_one_folder_kept_is_not_read_for_the_folder_beside_it_nor_for_another_agent() {
    let state = Scratch::new("windows-folder-beside");
    let beside = FOLDER.replace("проект №1", "проект №2");
    closed(&state, Agent::Codex.options(FOLDER), Agent::Codex.said("read-only"), &[]);
    assert_eq!(kept(&state, Agent::Codex, &beside), None);
    assert_eq!(kept(&state, Agent::Omp, FOLDER), None, "the record of another agent is no record of this one, in the same folder and session");
    let mut other_agent = reopened(&state, Agent::Omp.options(FOLDER), Agent::Omp.said("default"));
    assert!(access_notes(&other_agent.heard()).is_empty());
    say(&mut other_agent, "go");
    assert_eq!(prompts_sent(&other_agent), ["go"]);
}

#[test]
fn a_thread_that_goes_on_in_another_folder_is_judged_by_what_it_had_in_the_folder_that_it_left_by_any_spelling_of_it() {
    let project = FOLDER.replace("проект №1", "проект №2");
    for (name, other, same) in spellings().into_iter().filter(|(_, _, same)| *same) {
        let state = Scratch::new("windows-folder-carry");
        closed(&state, Agent::Codex.options(FOLDER), Agent::Codex.said("read-only"), &[]);
        let at = format!("{name} ({other})");
        assert!(crate::acp::engine::carry_access_in(state.path(), Path::new(&other), Path::new(&project), "s1", Agent::Codex.named()), "{at}: the folder that the window names is the one that the Thread was in (same: {same})");
        assert_eq!(kept(&state, Agent::Codex, &project).as_deref(), Some("read-only"), "{at}: kept for the session under the folder that it goes on in");
        assert_eq!(kept(&state, Agent::Codex, &project.to_lowercase()).as_deref(), if cfg!(windows) { Some("read-only") } else { None }, "{at}");
        let mut talk = reopened(&state, Agent::Codex.options(&project), Agent::Codex.said("agent"));
        let said = access_notes(&talk.heard());
        assert!(said.len() == 1 && said[0].1, "{at}: {said:?}");
        say(&mut talk, "go");
        assert!(prompts_sent(&talk).is_empty(), "{at}: {:?}", talk.sent_methods());
    }
}

#[test]
fn a_record_that_an_earlier_build_kept_under_the_folder_as_it_was_spelled_is_still_read_and_is_taken_over_by_the_one_that_is_kept_now() {
    let state = Scratch::new("windows-folder-earlier");
    closed(&state, Agent::Codex.options(FOLDER), Agent::Codex.said("read-only"), &[]);
    // What an earlier build kept: the same record, in the file that the folder as it was spelled names.
    let record = the_record(&state);
    let earlier = spelled_file(&state, FOLDER);
    std::fs::rename(&record, &earlier).expect("the record is kept the way it was");
    assert_eq!(kept(&state, Agent::Codex, FOLDER).as_deref(), Some("read-only"), "it is still read");
    let mut talk = reopened(&state, Agent::Codex.options(FOLDER), Agent::Codex.said("agent"));
    let said = access_notes(&talk.heard());
    assert!(said.len() == 1 && said[0].1, "a Thread that was left by an earlier build is held to what it had: {said:?}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    talk.says(chat::Input::SendNow { at: 0, text: "go".into() });
    assert_eq!(prompts_sent(&talk), ["go"]);
    // The access that they let it go on in is the newer word, and is read before the old record is.
    assert_eq!(kept(&state, Agent::Codex, FOLDER).as_deref(), Some("agent"));
    let mut again = reopened(&state, Agent::Codex.options(FOLDER), Agent::Codex.said("agent"));
    assert!(access_notes(&again.heard()).is_empty(), "the same access as the newest word holds nothing");
}
