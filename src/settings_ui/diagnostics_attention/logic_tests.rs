//! What the Diagnostics page counts as a fault, from canned looks and canned plugin lines (`diagnostics_attention.rs`): which things come first, which are left to other pages, and where the
//! button of each one goes. Nothing here reads the computer, asks the session server or runs a program.

use super::*;
use crate::adapters::OnDisk;
use crate::agents_health::{AdapterFound, Found, Sessions};
use crate::testkit::doctor::standing::sample_look_at;
use crate::welcome::Standing as Is;

const HOME: &str = "/Users/zed";

/// An agent that is here, with the hooks in the state that is given.
fn here(hooks: Is) -> Found {
    Found { here: true, version: Some("1.0.0".to_string()), hooks: Some(hooks), ..Found::default() }
}

/// A look at a computer whose session server is fine and whose agents are the ones given (every other agent is away).
fn look_of(agents: Vec<(VendorId, Found)>) -> Look {
    let mut look = sample_look_at(HOME);
    look.server = Probe::Running(0);
    look.agents = VendorId::ALL
        .iter()
        .map(|id| {
            let found = agents.iter().find(|(own, _)| own == id).map(|(_, found)| found.clone()).unwrap_or_default();
            AgentStanding::of(id.spec(), &found, false)
        })
        .collect();
    look
}

fn plugin(id: &str, ok: bool, status: &str, diagnosis: &str) -> PluginLine {
    PluginLine { id: id.to_string(), name: String::new(), status: status.to_string(), ok, diagnosis: diagnosis.to_string() }
}

#[test]
fn a_computer_that_is_as_it_should_be_has_no_fault() {
    let fine = look_of(vec![(VendorId::Claude, here(Is::Done)), (VendorId::Pi, here(Is::Done)), (VendorId::Gemini, here(Is::Itself))]);
    assert_eq!(faults(&fine, &[], true), []);
    // A server that is not running is no fault (it starts with the window), a folder that is not there yet is none, and an agent that is away is nobody's concern.
    let mut quiet = look_of(vec![(VendorId::Claude, here(Is::Done)), (VendorId::Codex, Found { hooks: Some(Is::Open), ..Found::default() })]);
    quiet.server = Probe::NotRunning;
    assert_eq!(faults(&quiet, &[], true), []);
    let absent = look_of(vec![(VendorId::Claude, here(Is::Absent))]);
    assert_eq!(faults(&absent, &[], true), []);
}

#[test]
fn a_newer_version_is_the_updates_page_and_no_fault() {
    use crate::agents_health::Newest;
    use crate::update_check::give::Give;
    let found = Found { update: Some(Newest { installed: "1.0.0".to_string(), newest: "2.0.0".to_string(), give: Give::Update }), ..here(Is::Done) };
    assert_eq!(faults(&look_of(vec![(VendorId::Claude, found)]), &[], true), []);
}

#[test]
fn a_server_in_trouble_comes_first_and_hands_over_its_line_and_never_runs_it() {
    let mut look = look_of(vec![(VendorId::Claude, here(Is::Open))]);
    look.server = Probe::Troubled("it answers in another build's words".to_string());
    let found = faults(&look, &[], true);
    assert_eq!(found.iter().map(|fault| fault.key.as_str()).collect::<Vec<_>>(), ["server", "claude"], "the server first, then the agents");
    assert_eq!(found[0].way, Way::Copy("cursio --kill-server".to_string()));
    assert!(found[0].says.as_deref().is_some_and(|says| says.contains("it answers in another build's words")), "{:?}", found[0]);
    assert_eq!(found[0].word_probe(), "diagnostics-server", "the word keeps the name that the row had among the checks");
}

#[test]
fn hooks_that_are_missing_or_only_partly_in_go_to_the_sheet_that_asks_first() {
    for hooks in [Is::Open, Is::Some(6, 9), Is::Old] {
        let found = faults(&look_of(vec![(VendorId::Claude, here(hooks.clone()))]), &[], true);
        assert_eq!(found.len(), 1, "{hooks:?}");
        // MENDED to the new fact: the sheet is the one of THIS agent (`Way::SetUp` names it), not the sheet of every agent.
        assert_eq!(found[0].way, Way::SetUp(VendorId::Claude), "{hooks:?}");
        assert_eq!((found[0].key.as_str(), found[0].title), ("claude", "Claude Code"));
    }
    // MENDED to the new fact: what the sheet mends is Cursio's own integration with the agent, said as ONE phrase (what Cursio put in, and not the doctor's own phrase for the hooks or the agent's version), so
    // the sentence under the name that said it a second time ("partly installed", "an older Cursio's extension") is no part of the finding any more, and a state that is not there at all is another phrase
    // than one that is out of date.
    let partly = faults(&look_of(vec![(VendorId::Claude, here(Is::Some(6, 9)))]), &[], true);
    let missing = faults(&look_of(vec![(VendorId::Claude, here(Is::Open))]), &[], true);
    assert_eq!((partly[0].says.as_deref(), missing[0].says.as_deref()), (None, None), "one finding says it once");
    assert_ne!(partly[0].word, missing[0].word);
    for fault in [&partly[0], &missing[0]] {
        assert!(fault.word.contains("Cursio"), "it names Cursio's integration: {:?}", fault.word);
    }
}

#[test]
fn an_older_block_of_hermes_and_the_missing_hooks_of_codex_are_each_one_finding_for_the_sheet_of_that_one_agent() {
    let look = look_of(vec![(VendorId::Hermes, here(Is::Old)), (VendorId::Codex, here(Is::Open))]);
    let found = faults(&look, &[], true);
    let (hermes, codex) = (found.iter().find(|fault| fault.key == "hermes").expect("Hermes"), found.iter().find(|fault| fault.key == "codex").expect("Codex"));
    assert_eq!(found.len(), 2);
    assert_eq!((&hermes.way, &codex.way), (&Way::SetUp(VendorId::Hermes), &Way::SetUp(VendorId::Codex)), "each has the sheet of its own agent");
    assert_eq!((hermes.says.as_deref(), codex.says.as_deref()), (None, None), "and says one thing, once");
    assert_ne!(hermes.word, codex.word, "out of date is not the same finding as not set up");
    for fault in [hermes, codex] {
        assert!(fault.word.contains("Cursio") && !fault.word.to_lowercase().contains("hermes"), "the integration is what is found, not the agent: {:?}", fault.word);
    }
}

#[test]
fn a_window_that_keeps_its_data_apart_tells_the_finding_in_words_and_drops_only_the_button_that_writes() {
    let folder = PathBuf::from("/stand-in/agent-folder");
    let mut set_up = faults(&look_of(vec![(VendorId::Claude, here(Is::Open))]), &[], true).remove(0);
    let others = [
        faults(&look_of(vec![(VendorId::Codex, here(Is::Untrusted))]), &[], true).remove(0),
        faults(&look_of(vec![(VendorId::Claude, Found { folder: Some(folder.clone()), ..here(Is::Trouble("a stray bracket".to_string())) })]), &[], true).remove(0),
    ];
    let word = set_up.word.clone();
    assert!(set_up.has_button());
    set_up.keep_apart();
    assert_eq!((set_up.way.clone(), set_up.has_button(), &set_up.word), (Way::Apart, false, &word), "the finding is the same one, and there is no button");
    assert!(set_up.says.as_deref().is_some_and(|says| says.contains("regular Cursio")), "it says where to do it: {:?}", set_up.says);
    // A button that only opens a page or a folder writes nothing, so a window that keeps its data apart keeps it.
    for mut fault in others {
        let before = fault.clone();
        fault.keep_apart();
        assert_eq!(fault, before);
        assert!(fault.has_button());
    }
    assert_eq!(set_up.way_word(), "none");
}

#[test]
fn hooks_that_are_in_and_not_trusted_yet_are_the_agents_to_trust_so_the_button_goes_to_its_page() {
    let found = faults(&look_of(vec![(VendorId::Codex, here(Is::Untrusted))]), &[], true);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].way, Way::Agent(VendorId::Codex), "the sheet that sets agents up could do nothing for it");
    assert_eq!(found[0].word, Hooks::Silent.phrase(false));
}

#[test]
fn a_settings_file_that_cannot_be_read_and_sessions_that_cannot_be_listed_are_shown_in_their_folders() {
    let folder = PathBuf::from("/stand-in/agent-folder");
    let unreadable = Found { folder: Some(folder.clone()), ..here(Is::Trouble("it has a stray bracket".to_string())) };
    let found = faults(&look_of(vec![(VendorId::Claude, unreadable)]), &[], true);
    assert_eq!(found[0].way, Way::Show(folder));
    let locked = PathBuf::from("/stand-in/sessions");
    let sessions = Found { sessions: Some(Sessions::Unreadable { why: "permission was denied".to_string(), folder: locked.clone() }), ..here(Is::Done) };
    let found = faults(&look_of(vec![(VendorId::Claude, sessions)]), &[], true);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].way, Way::Show(locked));
    assert!(found[0].says.as_deref().is_some_and(|says| says.contains("permission was denied")), "{:?}", found[0]);
}

#[test]
fn an_adapter_that_did_not_start_is_a_fault_and_one_that_moves_to_the_pinned_version_by_itself_is_not() {
    let did_not_start = Found { adapter: Some(AdapterFound { disk: OnDisk::DidNotStart, cached: None }), ..here(Is::Done) };
    let found = faults(&look_of(vec![(VendorId::Claude, did_not_start)]), &[], true);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].way, Way::Agent(VendorId::Claude));
    let old = Found { adapter: Some(AdapterFound { disk: OnDisk::Installed { version: Some("0.0.1".to_string()), trial: false }, cached: None }), ..here(Is::Done) };
    assert_eq!(faults(&look_of(vec![(VendorId::Claude, old)]), &[], true), [], "it moves a moment after a window starts: nobody has to do anything");
}

#[test]
fn an_agent_has_one_row_and_its_hooks_come_before_its_adapter_and_its_sessions() {
    let sessions = Sessions::Unreadable { why: "no".to_string(), folder: PathBuf::from("/s") };
    let adapter = AdapterFound { disk: OnDisk::DidNotStart, cached: None };
    let everything = Found { sessions: Some(sessions.clone()), adapter: Some(adapter.clone()), ..here(Is::Some(1, 9)) };
    let found = faults(&look_of(vec![(VendorId::Claude, everything)]), &[], true);
    // MENDED to the new fact: the sheet that puts the hooks in is the one of this agent.
    assert_eq!((found.len(), &found[0].way), (1, &Way::SetUp(VendorId::Claude)), "the hooks, which the sheet puts in");
    let rest = Found { sessions: Some(sessions), adapter: Some(adapter), ..here(Is::Done) };
    let found = faults(&look_of(vec![(VendorId::Claude, rest)]), &[], true);
    assert_eq!((found.len(), &found[0].way), (1, &Way::Agent(VendorId::Claude)), "with the hooks in, the adapter that did not start is the one");
}

#[test]
fn an_agent_that_is_away_is_never_a_fault_whatever_its_files_say() {
    let away = Found { here: false, hooks: Some(Is::Open), ..Found::default() };
    assert_eq!(faults(&look_of(vec![(VendorId::Claude, away)]), &[], true), []);
}

#[test]
fn faults_stand_in_the_order_of_the_cards() {
    let look = look_of(vec![(VendorId::Codex, here(Is::Untrusted)), (VendorId::Claude, here(Is::Open))]);
    let keys: Vec<String> = faults(&look, &[], true).into_iter().map(|fault| fault.key).collect();
    assert_eq!(keys, ["claude", "codex"]);
}

#[test]
fn a_plugin_that_is_not_as_it_should_be_is_a_fault_only_where_the_session_server_hosts_the_plugins() {
    let fine = look_of(vec![]);
    let lines = [
        plugin("tidy", true, "running", "running"),
        plugin("waiting", false, "needs approval", "needs approval: plugin.toml or the program it runs is not approved (run `cursio plugin enable waiting` in your terminal)"),
    ];
    assert_eq!(faults(&fine, &lines, false), [], "a server that does not host them says nothing of them");
    let found = faults(&fine, &lines, true);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].key.as_str(), found[0].title, found[0].word.as_str()), ("plugin-waiting", "waiting", "needs approval"));
    assert_eq!(found[0].way, Way::Plugins);
    assert!(found[0].says.as_deref().is_some_and(|says| says.starts_with("plugin.toml or the program it runs")), "the advice has no state in front of it: {:?}", found[0]);
}

#[test]
fn what_a_plugin_says_beyond_its_state_is_its_advice_and_nothing_where_it_says_only_the_state() {
    let (state, advice) = plugin_words(&plugin("a", false, "build failed", "build failed: see the log"));
    assert_eq!((state.as_str(), advice.as_deref()), ("build failed", Some("see the log")));
    let (state, advice) = plugin_words(&plugin("b", true, "running", "running"));
    assert_eq!((state.as_str(), advice), ("running", None));
    // A status that has a reason after a colon is told by what stands before it.
    let (state, _) = plugin_words(&plugin("c", false, "stopped: it crashed twice", "stopped after repeated failures"));
    assert_eq!(state, "stopped");
}

#[test]
fn the_names_of_the_controls_of_a_fault_are_made_of_its_key_and_stay_apart_from_the_rows_behind_more() {
    let look = look_of(vec![(VendorId::Claude, here(Is::Open))]);
    let found = faults(&look, &[plugin("tidy", false, "off", "off: broken")], true);
    let probes: Vec<String> = found.iter().flat_map(|fault| [fault.word_probe(), fault.button_probe()]).collect();
    assert_eq!(probes, ["diagnostics-fault-claude", "diagnostics-fix-claude", "diagnostics-fault-plugin-tidy", "diagnostics-fix-plugin-tidy"]);
    // The row of the same agent behind `More` is `diagnostics-hooks-claude` and the row of the plugin is `diagnostics-plugin-tidy`: no name is drawn twice.
    assert!(probes.iter().all(|probe| probe != "diagnostics-hooks-claude" && probe != "diagnostics-plugin-tidy"));
}
