//! The brief that a new tab begins from (`handoff.rs`, `handoff_waiting.rs`): a file that the agent of the tab reads later, held against what the assistant of the Project decided until then. A decision that was taken
//! back, corrected or narrowed to one agent after the brief was written is not what the agent reads, the rule stays, and nothing that was kept after is put in. Two tabs that are made at once each hold the brief of their
//! own agent, a tab that is closed lets go of its brief (and keeps it while the server keeps its program for the tab to be reopened), one that begins again keeps it, and a brief whose tab never came is not left behind.
//! The assistants and what they decided are files of the test's own, the new tab of a test window has no program under it, and no agent runs.

use super::assistant_notes::View;
use super::assistants_tests::with;
use super::handoff_decisions_window_tests::mira_of;
use super::handoff_preview_window_tests::{asks, chat_of, id_of, tell};
use super::limit_continue_window_tests::{LIMIT, Scene, at_its_limit_after, no_accounts, settle};
use super::PaneId;
use crate::agents::Agent;
use crate::chat::{Event, How};
use crate::chat_ui::ChatEvent;
use crate::config::{ClosedTab, KeptTab, NodeState, TabState};
use crate::handoff::recall::{Ask, Keeper, Kind, NONE_RECORDED, Reach, Record, Unread};
use gpui_kit::TestAppContext;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// The agents of the scene: the one the Thread is with and two that are here, so that either can be handed the work.
const ALL_HERE: [(&str, &str); 3] = [("Claude Code", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE), ("Gemini CLI", crate::testkit::PROGRAM_HERE)];

/// A Thread of Claude Code that was asked twice, answered once and stopped at its limit on the second, in a window whose list of agents has the others by their chat forms, as a hand-off to a new tab starts them.
fn after_two_asks_among(cx: &mut TestAppContext, name: &str, marker: &str) -> Scene {
    let scene = at_its_limit_after(cx, name, "Claude Code", &ALL_HERE, false, Some(marker));
    tell(cx, &scene, &[asks("Then the lexer, same way"), Event::Said { text: "The lexer is next.".into(), fresh: true }, Event::Started, Event::Done { how: How::Failed, words: LIMIT.into(), secs: 1 }]);
    let chat = |name: &str, program: &str| Agent { name: name.to_string(), command: format!("\"$CURSIO_BIN\" acp --name \"{name}\" -- {program}"), listed: true, twin: None };
    let listed = vec![chat("Claude Code", "claude"), chat("Codex", "codex"), chat("Gemini CLI", "gemini --acp")];
    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.candidates = listed));
    scene
}

/// The row of an agent was pressed with Alt held: a new tab is asked for, and nothing has run yet (the brief is made away from the window).
fn ask_new_tab(cx: &mut TestAppContext, scene: &Scene, agent: &str) {
    let id = id_of(cx, scene, agent);
    let chat = chat_of(cx, scene);
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(ChatEvent::PickAgent { id, alt: true })));
}

/// What the window does by itself once the brief is made and the tab is opened.
fn the_tabs_open(cx: &mut TestAppContext, scene: &Scene) {
    settle(cx, scene.handle);
    settle(cx, scene.handle);
}

/// The pane of the tab that was made for the agent called `agent`.
fn pane_of_tab(cx: &mut TestAppContext, scene: &Scene, agent: &str) -> PaneId {
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let names: Vec<Option<String>> = ws.tabs.iter().map(|tab| tab.name.clone()).collect();
        ws.tabs.iter().find(|tab| tab.name.as_deref().is_some_and(|name| name.starts_with(agent))).map(|tab| tab.focused).unwrap_or_else(|| panic!("a tab for {agent} is open: {names:?}"))
    })
}

/// The panes that hold a hand-off that may not be read yet, in the order of their numbers.
fn held_by(cx: &mut TestAppContext, scene: &Scene) -> Vec<PaneId> {
    let mut held: Vec<PaneId> = cx.update(|cx| scene.ws.read(cx).assistants.waiting.iter().map(|(pane, _)| *pane).collect());
    held.sort_unstable();
    held
}

/// The tab that has `pane` is closed, as a person closes it.
fn close_tab_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    with(cx, scene.handle, &scene.ws, |ws, window, cx| {
        let at = ws.tabs.iter().position(|tab| tab.focused == pane).expect("the tab is open");
        ws.close_tab_at(at, window, cx);
    });
    settle(cx, scene.handle);
}

/// The briefs that were written for the agent whose file is called `to` and that have `marker` in them, each with its file: the folder of hand-offs is one for the whole run, and the marker is the test's own.
fn briefs_to(marker: &str, to: &str) -> Vec<(PathBuf, String)> {
    let dir = crate::config::data_dir().join("handoffs");
    let mut found: Vec<(PathBuf, String)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_name()?.to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).ok()?;
            (name.contains(&format!("-to-{to}")) && text.contains(marker)).then_some((path, text))
        })
        .collect();
    found.sort();
    found
}

/// The one brief that a hand-off to `to` wrote for `marker`, as the agent would read it now.
fn the_brief_to(marker: &str, to: &str) -> String {
    let found = briefs_to(marker, to);
    assert_eq!(found.len(), 1, "one brief was written for {to}: {:?}", found.iter().map(|(path, _)| path).collect::<Vec<_>>());
    found.into_iter().next().map(|(_, text)| text).expect("one brief")
}

/// The lines of `before` that `after` does not have.
fn lines_gone(before: &str, after: &str) -> Vec<String> {
    before.lines().filter(|line| !after.lines().any(|other| other == *line)).map(str::to_string).collect()
}

/// The brief with what stands under its Decisions heading taken out: what it says of everything else.
fn without_decisions(text: &str) -> String {
    const HEADING: &str = "## Decisions\n\n";
    let at = text.find(HEADING).expect("the brief has the block");
    let rest = &text[at + HEADING.len()..];
    let end = rest.find("\n## ").map_or(rest.len(), |end| end + 1);
    format!("{}{}", &text[..at], &rest[end..])
}

#[gpui_kit::test]
fn a_decision_taken_back_corrected_or_narrowed_before_the_new_agent_reads_its_brief_is_not_what_it_reads_and_the_rule_stays(cx: &mut TestAppContext) {
    let _accounts = no_accounts("tab-brief-notes");
    let marker = "Marker tab-brief-notes: split the parser";
    let scene = after_two_asks_among(cx, "tab-brief-notes", marker);
    let mira = mira_of(cx, &scene, "tab-brief-notes");
    let rule = mira.keep("Never force-push TABA-RULE to main.");
    mira.require(&rule);
    let commits = mira.keep("Prefer small commits TABA-COMMITS.");
    let tabs = mira.keep("Use tabs in the Makefile TABA-TABS-OLD.");
    let lint = mira.keep("Run the linter first TABA-LINT.");

    ask_new_tab(cx, &scene, "Codex");
    the_tabs_open(cx, &scene);
    let made = the_brief_to(marker, "codex");
    for words in ["TABA-RULE", "TABA-COMMITS", "TABA-TABS-OLD", "TABA-LINT"] {
        assert!(made.contains(words), "the brief carries what was decided, at the go: {words}\n{made}");
    }
    let codex = pane_of_tab(cx, &scene, "Codex");
    assert_eq!(held_by(cx, &scene), [codex], "the brief is held for the tab that was made for it");

    // The person opens the card of the assistant, and takes a decision back before the agent has read the brief.
    with(cx, scene.handle, &scene.ws, |ws, window, cx| ws.open_assistant_notes(mira.owner.clone(), View::Decisions, window, cx));
    let seen = mira.revision(&commits);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_remove(commits.clone(), seen, cx));
    let now = the_brief_to(marker, "codex");
    let gone = lines_gone(&made, &now);
    assert!(gone.len() == 1 && gone[0].contains("TABA-COMMITS"), "only the decision that was taken back is gone: {gone:?}\n{now}");
    assert!(lines_gone(&now, &made).is_empty(), "and nothing is new in it:\n{now}");

    // One is corrected: the agent reads the correction, and the words that it corrects are in no line.
    with(cx, scene.handle, &scene.ws, |ws, window, cx| ws.notes_begin_edit(tabs.clone(), window, cx));
    let field = cx.update(|cx| scene.ws.read(cx).assistants.notes.card.as_ref().and_then(|card| card.edit.as_ref()).map(|edit| edit.field.clone())).expect("the line that corrects a decision is open");
    with(cx, scene.handle, &scene.ws, |ws, window, cx| {
        field.update(cx, |field, cx| field.preset("Use tabs in every Makefile TABA-TABS-NEW.", window, cx));
        ws.notes_save_edit(window, cx);
    });
    let now = the_brief_to(marker, "codex");
    assert!(now.contains("TABA-TABS-NEW") && !now.contains("TABA-TABS-OLD"), "the correction is what is read:\n{now}");

    // One is made to hold for one agent's work alone: a hand-off tells what is for all of it, so it is not told any more.
    let seen = mira.revision(&lint);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_narrow(lint.clone(), seen, "claude".to_string(), cx));
    let now = the_brief_to(marker, "codex");
    assert!(!now.contains("TABA-LINT") && now.contains("TABA-RULE") && now.contains("TABA-TABS-NEW"), "{now}");

    // Another is kept after the go, and the rule is taken back: nothing that was not in the brief is put in, and the rule goes only because it was taken back.
    mira.keep("Answer in short sentences TABA-LATE.");
    let seen = mira.revision(&rule);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_remove(rule.clone(), seen, cx));
    let now = the_brief_to(marker, "codex");
    assert!(!now.contains("TABA-RULE") && now.contains("TABA-TABS-NEW") && !now.contains("TABA-LATE"), "{now}");

    // The last one that was told goes, and the brief says what it says where nobody wrote anything down. Everything else in it is as it was.
    let seen = mira.revision(&tabs);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_remove(tabs.clone(), seen, cx));
    let none = the_brief_to(marker, "codex");
    assert!(none.contains(&format!("## Decisions\n\n{NONE_RECORDED}")) && !none.contains("TABA-TABS-NEW"), "{none}");
    assert_eq!(without_decisions(&none), without_decisions(&made), "only the words of the decisions changed");
    assert_eq!(held_by(cx, &scene), [codex], "and the brief is still held, for what is taken back next");
    assert_eq!(mira.memory.read().of(&mira.owner, &mira.project).count(), 2, "the decisions that were narrowed and kept after the go are still kept: nothing was taken from the assistant");
}

#[gpui_kit::test]
fn two_tabs_made_at_once_hold_the_brief_of_their_own_agent_and_a_closed_one_lets_go_of_its_brief(cx: &mut TestAppContext) {
    let _accounts = no_accounts("tab-brief-two");
    let marker = "Marker tab-brief-two: split the parser";
    let scene = after_two_asks_among(cx, "tab-brief-two", marker);
    let mira = mira_of(cx, &scene, "tab-brief-two");
    let rule = mira.keep("Never force-push TABB-RULE to main.");
    mira.require(&rule);
    let first = mira.keep("Prefer small commits TABB-FIRST.");
    let second = mira.keep("Use tabs in the Makefile TABB-SECOND.");

    // The second is asked for before the brief of the first is made: both briefs come back in their turn, each to the agent that it was made for.
    ask_new_tab(cx, &scene, "Codex");
    ask_new_tab(cx, &scene, "Gemini CLI");
    the_tabs_open(cx, &scene);
    let (codex, gemini) = (pane_of_tab(cx, &scene, "Codex"), pane_of_tab(cx, &scene, "Gemini CLI"));
    assert_ne!(codex, gemini, "a tab for each");
    let mut both = vec![codex, gemini];
    both.sort_unstable();
    assert_eq!(held_by(cx, &scene), both, "each tab holds its brief and no tab holds another's");
    for to in ["codex", "gemini-cli"] {
        let made = the_brief_to(marker, to);
        assert!(made.contains("TABB-RULE") && made.contains("TABB-FIRST") && made.contains("TABB-SECOND"), "the brief for {to} carries what was decided:\n{made}");
    }

    with(cx, scene.handle, &scene.ws, |ws, window, cx| ws.open_assistant_notes(mira.owner.clone(), View::Decisions, window, cx));
    let seen = mira.revision(&first);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_remove(first.clone(), seen, cx));
    for to in ["codex", "gemini-cli"] {
        let now = the_brief_to(marker, to);
        assert!(!now.contains("TABB-FIRST") && now.contains("TABB-RULE") && now.contains("TABB-SECOND"), "a decision taken back is out of both briefs, and the rule is in both:\n{now}");
    }

    // The tab of Codex is closed: nobody will read its brief, so nothing keeps it up to date, and it is left as it is. The brief of the other tab is still the one that its agent will read.
    close_tab_of(cx, &scene, codex);
    let seen = mira.revision(&second);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_remove(second.clone(), seen, cx));
    assert!(!the_brief_to(marker, "gemini-cli").contains("TABB-SECOND"), "the brief of the tab that is open is made again");
    assert!(the_brief_to(marker, "codex").contains("TABB-SECOND"), "the brief of the tab that is gone is a record, and is not made again");
    assert_eq!(held_by(cx, &scene), [gemini], "only the tab that is open holds a brief");
}

/// The record of a closed tab whose program the server keeps for it to be reopened, as the window writes it when the server says that it keeps the pane (a test window has no server that keeps programs).
fn kept_record(pane: PaneId) -> ClosedTab {
    let tab = TabState {
        root: NodeState::Leaf { pane, cwd: None },
        focused: pane,
        name: None,
        kept_with: None,
        pinned: false,
        marks: Default::default(),
        zoomed: None,
        managers: Vec::new(),
        agents: Default::default(),
        floats: Vec::new(),
        panel: None,
    };
    let kept = KeptTab { tab, until: 4_000_000_000, panes: vec![crate::wire::PaneInfo::bare(pane)], names: Default::default(), server: 1, words: Default::default() };
    ClosedTab { title: "Codex".into(), kept: Some(kept), ..Default::default() }
}

#[gpui_kit::test]
fn the_brief_of_a_closed_tab_is_kept_up_to_date_while_the_server_keeps_its_program_and_let_go_of_when_it_does_not(cx: &mut TestAppContext) {
    let _accounts = no_accounts("tab-brief-kept");
    let marker = "Marker tab-brief-kept: split the parser";
    let scene = after_two_asks_among(cx, "tab-brief-kept", marker);
    let mira = mira_of(cx, &scene, "tab-brief-kept");
    let rule = mira.keep("Never force-push TABC-RULE to main.");
    mira.require(&rule);
    let first = mira.keep("Prefer small commits TABC-FIRST.");
    let second = mira.keep("Use tabs in the Makefile TABC-SECOND.");

    ask_new_tab(cx, &scene, "Codex");
    the_tabs_open(cx, &scene);
    let codex = pane_of_tab(cx, &scene, "Codex");
    close_tab_of(cx, &scene, codex);
    // The tab can be reopened with its program, which may not have read the brief: the server keeps it for a while.
    with(cx, scene.handle, &scene.ws, |ws, _, _| ws.closed.insert(0, kept_record(codex)));

    with(cx, scene.handle, &scene.ws, |ws, window, cx| ws.open_assistant_notes(mira.owner.clone(), View::Decisions, window, cx));
    let seen = mira.revision(&first);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_remove(first.clone(), seen, cx));
    let now = the_brief_to(marker, "codex");
    assert!(!now.contains("TABC-FIRST") && now.contains("TABC-RULE") && now.contains("TABC-SECOND"), "a program that is kept reads the brief as it is now:\n{now}");
    assert_eq!(held_by(cx, &scene), [codex], "the brief is still held, though the tab is closed");

    // The server lets the program go (it ended, or the tab was reopened and the window took it back): the brief is not held any more.
    with(cx, scene.handle, &scene.ws, |ws, _, _| ws.kept_gone(codex));
    let seen = mira.revision(&second);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_remove(second.clone(), seen, cx));
    assert!(the_brief_to(marker, "codex").contains("TABC-SECOND"), "nothing is left to read it, so it is not made again");
    assert!(held_by(cx, &scene).is_empty());
}

#[gpui_kit::test]
fn a_tab_that_could_not_start_keeps_its_brief_and_says_where_it_is_and_a_start_in_its_place_holds_it_as_the_tab_did(cx: &mut TestAppContext) {
    let _accounts = no_accounts("tab-brief-retry");
    let marker = "Marker tab-brief-retry: split the parser";
    let scene = after_two_asks_among(cx, "tab-brief-retry", marker);
    let mira = mira_of(cx, &scene, "tab-brief-retry");
    let rule = mira.keep("Never force-push TABD-RULE to main.");
    mira.require(&rule);
    let note = mira.keep("Prefer small commits TABD-NOTE.");

    ask_new_tab(cx, &scene, "Codex");
    the_tabs_open(cx, &scene);
    let first = pane_of_tab(cx, &scene, "Codex");
    let (file, _) = briefs_to(marker, "codex").into_iter().next().expect("the brief was kept");

    // The program is over before it was up: it says why, and the first message that would have told it where the brief is is given up. The person is told where the brief is, and it is not taken away.
    let folder = scene._home.project();
    let began = [Event::Hello { who: "Codex".into(), cwd: folder.to_string_lossy().into_owned(), ready: false, session: None }, Event::Note { text: "the program could not be started".into(), bad: true }, Event::Over];
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&first].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&began, cx));
    });
    settle(cx, scene.handle);
    let said = cx.update(|cx| scene.ws.read(cx).panes[&first].note.as_ref().map(|note| (note.text.clone(), note.bad)));
    let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).expect("a file");
    assert!(said.as_ref().is_some_and(|(words, bad)| *bad && words.contains(&name)), "the pane says where the brief was saved: {said:?}");
    assert!(file.exists() && held_by(cx, &scene) == [first], "the brief stays, and is still held");

    // `Try again` begins the Thread in a pane that takes the place of the old one: the brief goes with it.
    let again = with(cx, scene.handle, &scene.ws, |ws, window, cx| ws.replace_pane(first, "echo again\r".to_string(), Some(folder.clone()), None, window, cx)).expect("the Thread begins again in a pane of its own");
    settle(cx, scene.handle);
    assert_ne!(again, first, "a pane of its own");
    assert_eq!(held_by(cx, &scene), [again], "the brief is held for the pane that took the place of the one that failed");

    with(cx, scene.handle, &scene.ws, |ws, window, cx| ws.open_assistant_notes(mira.owner.clone(), View::Decisions, window, cx));
    let seen = mira.revision(&note);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_remove(note.clone(), seen, cx));
    let now = the_brief_to(marker, "codex");
    assert!(!now.contains("TABD-NOTE") && now.contains("TABD-RULE"), "a decision taken back after the new start is out of the brief, and the rule is in it:\n{now}");
    assert_eq!(held_by(cx, &scene), [again]);
}

/// A keeper that says one thing more at its first look after it is armed than it does at every look after that: what was taken back while a brief was being made.
struct Fading {
    armed: AtomicBool,
    looks: AtomicUsize,
    first: Vec<Record>,
    then: Vec<Record>,
}

impl Keeper for Fading {
    fn read(&self, _: &Ask) -> Result<Vec<Record>, Unread> {
        let later = self.armed.load(Ordering::SeqCst) && self.looks.fetch_add(1, Ordering::SeqCst) >= 1;
        Ok(if later { self.then.clone() } else { self.first.clone() })
    }
}

fn record(id: &str, kind: Kind, text: &str) -> Record {
    Record { id: id.into(), revision: 1, kind, text: text.into(), reach: Reach::default(), origin: None }
}

#[gpui_kit::test]
fn a_decision_taken_back_while_the_brief_was_made_is_not_in_the_brief_of_the_tab_that_opens(cx: &mut TestAppContext) {
    let _accounts = no_accounts("tab-brief-race");
    let marker = "Marker tab-brief-race: split the parser";
    let scene = after_two_asks_among(cx, "tab-brief-race", marker);
    let rule = record("rule", Kind::Constraint, "Never force-push TABE-RULE to main.");
    let note = record("note", Kind::Memory, "Prefer small commits TABE-NOTE.");
    let keeper = Arc::new(Fading { armed: AtomicBool::new(false), looks: AtomicUsize::new(0), first: vec![rule.clone(), note], then: vec![rule] });
    let window_keeper: Arc<dyn Keeper> = keeper.clone();
    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.assistants.keeper = window_keeper));

    // The brief is made from what is written down when it is asked for; by the time the tab opens, the note was taken back, and no card of the assistant was pressed since.
    keeper.armed.store(true, Ordering::SeqCst);
    ask_new_tab(cx, &scene, "Codex");
    the_tabs_open(cx, &scene);
    let brief = the_brief_to(marker, "codex");
    assert!(brief.contains("TABE-RULE") && !brief.contains("TABE-NOTE"), "the file that the new agent is told to read is what is written down when its tab opens:\n{brief}");
    assert!(keeper.looks.load(Ordering::SeqCst) >= 2, "the keeper was asked again before the tab opened");
    assert_eq!(held_by(cx, &scene), [pane_of_tab(cx, &scene, "Codex")], "and the brief is held from then on");
}

#[gpui_kit::test]
fn a_brief_made_for_a_folder_that_went_before_the_tab_was_opened_is_not_left_behind(cx: &mut TestAppContext) {
    let _accounts = no_accounts("tab-brief-folder");
    let marker = "Marker tab-brief-folder: split the parser";
    let scene = after_two_asks_among(cx, "tab-brief-folder", marker);
    let mira = mira_of(cx, &scene, "tab-brief-folder");
    let rule = mira.keep("Never force-push TABF-RULE to main.");
    mira.require(&rule);

    // The folder is there when the hand-off is asked for, and gone when the brief is made: no tab is opened, so no agent is told to read the file, and a file that carries what was written down is not left behind.
    ask_new_tab(cx, &scene, "Codex");
    std::fs::remove_dir_all(scene._home.project()).expect("the folder is taken away");
    the_tabs_open(cx, &scene);
    assert!(briefs_to(marker, "codex").is_empty(), "no brief of a tab that was never opened is kept");
    assert_eq!(cx.update(|cx| scene.ws.read(cx).tabs.len()), 1, "no tab was opened");
    assert!(held_by(cx, &scene).is_empty(), "and nothing is held");
}
