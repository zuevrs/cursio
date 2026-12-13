//! The list of agents of a Thread as the window makes it (`build77_thread_first`): which rows, in which order, who is ticked, what the name in the head of a
//! Thread opens (and what it leaves to an agent's own screen), and what a choice that cannot go on says. No agent runs and nothing is spawned: the panes
//! are stand-ins whose session is closed, and the agents of the catalogue are the config's own, whose programs are `sh` (it is there on every machine)
//! and a name that is nowhere.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::agent_switch::{agent_rows, is_a_row, same_agent};
use super::handoff_door::Door;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::catalogue::{Entry, InstallHint, Kind as EntryKind, State};
use crate::chat::{Event as Said, How};
use crate::config::AcpAgentConfig;
use crate::testkit::hostile;
use gpui_kit::TestAppContext;

const THREAD: PaneId = 61;
const SHELL: PaneId = 62;

/// An entry of the catalogue. No card knows these names, so each stands for an agent of the person's own config (`own`): the list has an agent that no card knows
/// only where the person added it (`is_a_row`, the pin of which agents are rows is `the_rows_are_the_agents_that_are_here_and_have_a_card_or_are_the_persons_own`).
fn entry(id: &str, name: &str, kind: EntryKind, install: Option<&str>) -> Entry {
    Entry {
        id: id.to_string(),
        name: name.to_string(),
        kind,
        command: vec![id.to_string()],
        how_to_install: install.map(|line| vec![InstallHint { label: "npm".to_string(), command: line.to_string() }]).unwrap_or_default(),
        homepage: String::new(),
        auth: Vec::new(),
        notes: String::new(),
        cwd: None,
        needs: id.to_string(),
        own: true,
    }
}

/// How each agent stands, by its id; one that is not in the table is not found.
fn states(table: &'static [(&'static str, State)]) -> impl Fn(&Entry) -> State {
    move |entry| table.iter().find(|(id, _)| *id == entry.id).map(|(_, state)| state.clone()).unwrap_or(State::NotFound)
}

/// The five agents that most of these tests are about: the one in use, the default, one that waits for a sign-in, one that is only found, one that is not here,
/// and a screen that has no Thread.
fn five_and_a_screen() -> Vec<Entry> {
    vec![
        entry("delta", "Delta", EntryKind::Acp, Some("npm install -g delta")),
        entry("gamma", "Gamma", EntryKind::Acp, None),
        entry("screen", "Screen", EntryKind::TerminalOnly, None),
        entry("alpha", "Alpha", EntryKind::Acp, None),
        entry("beta", "Beta", EntryKind::Acp, None),
        entry("echo", "Echo", EntryKind::Acp, None),
    ]
}

fn here() -> impl Fn(&Entry) -> State {
    states(&[("alpha", State::Ready), ("beta", State::Ready), ("gamma", State::NeedsSignIn), ("echo", State::Found)])
}

#[test]
fn the_list_has_the_agents_that_are_here_in_the_order_of_use_and_not_the_ones_that_are_not_here() {
    // MENDED to the new fact (`build162_agent_list_plain`, A610): the agent in use is first, then the default where it can start, then the ones that are ready, the
    // sign-in, the found one; the one that is not here is not in the list at all (it was in `more`, behind the fold `More agents (N)`), and what the row says at the
    // right is a word only where there is something to do (it said `Ready`, `Sign in`, `Found`).
    let entries = five_and_a_screen();
    let config = Config { default_chat_agent: Some("Beta".to_string()), ..Config::default() };
    let list = agent_rows(&entries, config.default_chat_agent.as_deref(), None, "Alpha", &here(), &|_| None, &|_| 0);
    let ids = |rows: &[crate::chat_ui::agent_list::AgentRow]| rows.iter().map(|row| row.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&list.rows), ["alpha", "beta", "gamma", "echo"], "the one in use, the default, the sign-in, the found one; an agent with only its own screen is not in it, nor is the one that is not here");
    assert_eq!(list.current, "Alpha");
    assert_eq!(list.rows.iter().filter(|row| row.in_use).map(|row| row.id.as_str()).collect::<Vec<_>>(), ["alpha"], "the agent in use is ticked and no other is");
    let words: Vec<&str> = list.rows.iter().map(|row| row.word.as_str()).collect();
    assert_eq!(words, ["", "", "Sign in", ""], "a word only where there is something to do: Alpha and Beta are ready, Echo is found, and Gamma waits for a sign-in");
    assert_eq!(list.rows[1].note, "The default", "the tip says that Beta is the default, which no row says in its line");
    assert_eq!(list.rows[0].command, "alpha", "the command that starts it is the first line of the tip, not of the row");
}

#[test]
fn a_row_has_a_word_only_where_there_is_something_to_do_or_something_wrong() {
    // `build162_agent_list_plain` item 2 (the owner's A610): `Ready` was never a word that said anything and `Found` was one that nobody understood. The state of each
    // row is one of the five; the word is `Sign in` and `Failed` and nothing else for an agent that can be started.
    let entries = vec![
        entry("ready", "Ready one", EntryKind::Acp, None),
        entry("found", "Found one", EntryKind::Acp, None),
        entry("signin", "Sign-in one", EntryKind::Acp, None),
        entry("failed", "Failed one", EntryKind::Acp, None),
    ];
    let state = |entry: &Entry| match entry.id.as_str() {
        "ready" => State::Ready,
        "found" => State::Found,
        "signin" => State::NeedsSignIn,
        _ => State::Failed("it did not answer".to_string()),
    };
    let list = agent_rows(&entries, None, None, "Ready one", &state, &|_| None, &|_| 0);
    let word = |id: &str| list.rows.iter().find(|row| row.id == id).unwrap_or_else(|| panic!("{id} is a row")).word.clone();
    assert_eq!([word("ready"), word("found"), word("signin"), word("failed")], ["", "", "Sign in", "Failed"]);
}

#[test]
fn the_rows_are_the_agents_that_are_here_and_have_a_card_or_are_the_persons_own() {
    // `build162_agent_list_plain` item 4 (the owner's A610: "зачем все 22 агента еще если мы под них ничего не настраивали и не тестили"): the ONE rule of which agents
    // are rows. Here AND a card of `vendors` (all nine of them, by the name the catalogue gives): a program that is installed and that no card knows is not a row,
    // and neither is an agent that is not installed. The agent of the person's own config is a row where its program is found, and the agent a Thread is with is a
    // row whatever the rule says.
    for vendor in crate::testkit::vendors::all() {
        let name = vendor.spec().display_name;
        let mut card = entry(name, name, EntryKind::Acp, None);
        card.own = false;
        assert!(is_a_row(&card, &State::Found), "{name} has a card and is installed: a row");
        assert!(is_a_row(&card, &State::NeedsSignIn) && is_a_row(&card, &State::Failed("x".into())), "{name}: waiting for a sign-in or failing a check, it is still here");
        assert!(!is_a_row(&card, &State::NotFound), "{name} is not installed: not a row");
    }
    let goose = Entry { own: false, ..entry("goose", "Goose", EntryKind::Acp, None) };
    assert!(!is_a_row(&goose, &State::Ready), "an installed program that no card knows is not a row");
    assert!(is_a_row(&entry("mine", "My own agent", EntryKind::Acp, None), &State::Found), "the person's own agent is");
    assert!(!is_a_row(&entry("mine", "My own agent", EntryKind::Acp, None), &State::NotFound), "where its program is found");
    // The list: the one with a card, the person's own and the one in use; not Goose, not what is not installed.
    let entries = vec![
        Entry { own: false, ..entry("claude-code", "Claude Code", EntryKind::Acp, None) },
        Entry { own: false, ..entry("codex", "Codex", EntryKind::Acp, None) },
        goose.clone(),
        entry("mine", "My own agent", EntryKind::Acp, None),
        Entry { own: false, ..entry("aider", "Aider", EntryKind::Acp, None) },
    ];
    let state = states(&[("claude-code", State::Ready), ("goose", State::Ready), ("mine", State::Found), ("aider", State::Ready)]);
    let ids = |list: &crate::chat_ui::agent_list::AgentList| list.rows.iter().map(|row| row.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&agent_rows(&entries, None, None, "Claude Code", &state, &|_| None, &|_| 0)), ["claude-code", "mine"]);
    assert_eq!(
        ids(&agent_rows(&entries, None, None, "Goose", &state, &|_| None, &|_| 0)),
        ["goose", "claude-code", "mine"],
        "a Thread that is with Goose has it, ticked, though no card knows it"
    );
}

#[test]
fn the_agent_used_last_in_the_folder_comes_after_the_default_and_before_the_rest() {
    let entries = five_and_a_screen();
    let list = agent_rows(&entries, Some("Beta"), Some("echo"), "Alpha", &here(), &|_| None, &|_| 0);
    let ids: Vec<&str> = list.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, ["alpha", "beta", "echo", "gamma"], "in use, the default, the one used last (a found one before a sign-in), then the rest by how ready each is");
    // A last agent that is not here, or is not known, changes nothing.
    for last in [Some("delta"), Some("nobody"), Some("  "), None] {
        let list = agent_rows(&entries, Some("Beta"), last, "Alpha", &here(), &|_| None, &|_| 0);
        assert_eq!(list.rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["alpha", "beta", "gamma", "echo"], "{last:?}");
    }
}

#[test]
fn a_default_that_is_not_here_has_no_place_at_the_head_of_what_can_be_chosen() {
    let entries = vec![entry("alpha", "Alpha", EntryKind::Acp, None), entry("delta", "Delta", EntryKind::Acp, Some("npm install -g delta"))];
    let config = Config { default_chat_agent: Some("Delta".to_string()), ..Config::default() };
    let state = states(&[("alpha", State::Found)]);
    let list = agent_rows(&entries, config.default_chat_agent.as_deref(), None, "Alpha", &state, &|_| None, &|_| 0);
    let ids: Vec<&str> = list.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, ["alpha"], "the default that is not here is no row at all, since the list has no fold of the ones that are not here");
}

#[test]
fn what_an_agent_has_told_of_its_plan_stands_in_its_tip_and_not_in_its_row() {
    let entries = vec![entry("alpha", "Alpha", EntryKind::Acp, None)];
    let state = states(&[("alpha", State::Ready)]);
    let list = agent_rows(&entries, None, None, "Alpha", &state, &|_| Some("55% left".to_string()), &|_| 0);
    assert!(list.rows[0].note.contains("55% left"), "{}", list.rows[0].note);
    assert_eq!(list.rows[0].word, "", "the row has no word for an agent that is ready, whatever is told of its plan");
}

#[test]
fn a_failed_check_says_failed_in_the_row_and_why_in_the_tip() {
    let entries = vec![entry("alpha", "Alpha", EntryKind::Acp, None), entry("beta", "Beta", EntryKind::Acp, None)];
    let state = |entry: &Entry| if entry.id == "alpha" { State::Failed("it did not answer".to_string()) } else { State::Ready };
    let list = agent_rows(&entries, None, None, "Beta", &state, &|_| None, &|_| 0);
    let alpha = list.rows.iter().find(|row| row.id == "alpha").expect("an agent whose check failed can still be started: it is a row");
    assert_eq!(alpha.word, "Failed");
    assert!(alpha.note.contains("it did not answer"), "{}", alpha.note);
}

#[test]
fn the_agent_in_use_stays_a_ticked_row_when_it_is_no_longer_here() {
    let entries = vec![entry("alpha", "Alpha", EntryKind::Acp, Some("npm install -g alpha")), entry("beta", "Beta", EntryKind::Acp, None)];
    let state = states(&[("beta", State::Ready)]);
    let list = agent_rows(&entries, None, None, "Alpha", &state, &|_| None, &|_| 0);
    let alpha = list.rows.iter().find(|row| row.id == "alpha").expect("the Thread's own agent is a row, not hidden in the fold");
    assert!(alpha.in_use, "ticked");
    assert_eq!(alpha.word, "Not installed", "and it says what it is: the person uninstalled it under an open Thread");
    assert_eq!(alpha.command, "", "no command is said for a program that is not there");
    assert_eq!(list.rows.len(), 2, "and the list is that row and Beta: nothing else of the catalogue is in it");
}

#[test]
fn a_list_with_no_agent_that_is_here_has_only_the_threads_own_name() {
    let entries = five_and_a_screen();
    let list = agent_rows(&entries, None, None, "Nobody", &states(&[]), &|_| None, &|_| 0);
    assert_eq!(list.rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["Nobody"], "the Thread's own name stands first, ticked, and no agent that is not here is a row");
}

#[test]
fn a_thread_with_an_agent_that_is_not_in_the_catalogue_has_it_first_and_ticked() {
    let entries = vec![entry("alpha", "Alpha", EntryKind::Acp, None)];
    let state = states(&[("alpha", State::Ready)]);
    let list = agent_rows(&entries, None, None, "My Own Thing", &state, &|_| None, &|_| 0);
    assert_eq!(list.rows[0].name, "My Own Thing");
    assert!(list.rows[0].in_use && list.rows[0].id.is_empty(), "it stands first, ticked, and no choice of it is an agent of the catalogue");
    assert_eq!(list.current, "My Own Thing");
    assert!(!list.rows[1].in_use);
}

#[test]
fn an_agent_is_the_one_a_conversation_names_by_its_name_its_id_or_as_the_same_program() {
    let claude = entry("claude-code", "Claude Code", EntryKind::Acp, None);
    for who in ["Claude Code", "claude code", "  Claude Code ", "claude-code", "Claude", "claude"] {
        assert!(same_agent(&claude, who), "{who:?} is Claude Code");
    }
    for who in ["", "  ", "Codex", "Claude Code 2", "claude-co"] {
        assert!(!same_agent(&claude, who), "{who:?} is not Claude Code");
    }
    for (name, text) in hostile::texts() {
        assert!(!same_agent(&claude, &text), "{name}: a hostile name is no agent of the catalogue");
        let list = agent_rows(std::slice::from_ref(&claude), None, None, &text, &states(&[("claude-code", State::Ready)]), &|_| None, &|_| 0);
        assert!(list.rows.iter().filter(|row| row.in_use).count() <= 1, "{name}: at most one row is in use");
    }
}

/// A config whose catalogue is three agents of its own: two whose program is `sh` and one whose program is nowhere. Nothing real is looked for.
pub(super) fn own_catalogue(ws: &mut Workspace) {
    ws.config.builtin_agents = Some(false);
    ws.config.default_chat_agent = Some("Alpha".to_string());
    let own = |name: &str, command: &str| AcpAgentConfig { name: name.to_string(), command: command.to_string(), ..Default::default() };
    ws.config.own_acp = vec![own("Alpha", crate::testkit::PROGRAM_HERE), own("Beta", crate::testkit::PROGRAM_HERE), own("Delta", "no-such-agent-anywhere-1f3a")];
}

fn ask(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>, agent: &'static str, alt: bool) {
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.pick_agent(THREAD, agent, alt, window, cx))).unwrap();
    cx.run_until_parked();
}

fn note_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| ws.read(cx).panes[&THREAD].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

#[gpui_kit::test]
fn the_name_in_the_head_of_a_thread_is_the_door_of_the_list_of_agents_and_a_shell_has_none(cx: &mut TestAppContext) {
    let home = TestHome::new("switch-door");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude"), (SHELL, "zsh")], false);
    cx.update(|cx| ws.update(cx, |ws, _| own_catalogue(ws)));
    begins_a_thread(&ws, THREAD, "Alpha", &home, cx);
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(ws.is_switchable_thread(THREAD, cx), "a Thread on this computer can be switched to another agent");
        assert!(ws.has_head_door(THREAD, cx), "its name is a door, whether or not another agent could be handed the session");
        assert!(!ws.is_switchable_thread(SHELL, cx), "a shell is no Thread");
        assert!(!ws.has_head_door(SHELL, cx), "...and its head has no door");
    });
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.open_head_door(THREAD, at, window, cx))).unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let ws = ws.read(cx);
        let menu = ws.pane_menu.as_ref().expect("the list is open");
        assert!(matches!(menu.door, Some(Door::Agents(THREAD))), "it is the list of agents of the Thread");
        let said = ws.door_describe(menu.door.as_ref().expect("a door"), cx);
        // Since `build115_new_tab_starts_calm` (t3) the list of a Thread that has said nothing begins with the row `Terminal`, and the agent in use is the
        // first of the agents: the line pinned `Alpha (in use)` at its start, and says the new fact.
        assert!(
            said.starts_with("agent list: open (pane 61): Terminal [a plain shell, no agent]; Alpha (in use) (1 open); Beta"),
            "the row Terminal is first, then the agent in use, ticked: {said}"
        );
        // MENDED (`build162_agent_list_plain`): the agent that is not here (Delta, whose program is nowhere) is not in the list, and nothing says `not installed`.
        assert!(said.find("Alpha") < said.find("Beta"), "the agents are in the order of the list: {said}");
        assert!(!said.contains("Delta") && !said.contains("not installed") && !said.contains("More agents"), "the one that is not here is not in the list: {said}");
        assert!(!said.contains("goes along"), "a Thread that has said nothing has no switch of what goes along: {said}");
    });
}

#[gpui_kit::test]
fn a_thread_that_has_said_something_has_what_goes_along_in_its_list(cx: &mut TestAppContext) {
    let home = TestHome::new("switch-carries");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| ws.update(cx, |ws, _| own_catalogue(ws)));
    begins_a_thread(&ws, THREAD, "Alpha", &home, cx);
    let carries = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).agent_list_for(THREAD, cx).map(|list| list.carries));
    assert_eq!(carries(cx), Some(false), "an empty Thread carries nothing");
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Said::User { text: "Refactor the parser".to_string(), queued: false, files: Vec::new() },
                    Said::Said { text: "Done.".to_string(), fresh: true },
                    Said::Done { how: How::Fine, words: "Done".to_string(), secs: 3 },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();
    assert_eq!(carries(cx), Some(true), "a Thread with messages has what goes along under its list");
}

/// The agent chosen in the first menu of an empty Thread (the row `Agent` and the tabs send `ChatEvent::PickAgent`; the owner's A1399: the start row has no door of the agent any
/// more) goes the way of the head's list: a choice that cannot go on says what it says there, and one that can leaves the same panes in the same way.
#[gpui_kit::test]
fn the_agent_chosen_in_the_first_menu_of_an_empty_thread_is_the_choice_that_the_head_list_makes(cx: &mut TestAppContext) {
    let outcome = |cx: &mut TestAppContext, label: &str, in_the_menu: bool| {
        let home = TestHome::new(label);
        let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
        cx.update(|cx| ws.update(cx, |ws, _| own_catalogue(ws)));
        begins_a_thread(&ws, THREAD, "Alpha", &home, cx);
        let mut said = Vec::new();
        for agent in ["delta", "beta"] {
            if in_the_menu {
                let chat = cx.update(|cx| ws.read(cx).panes[&THREAD].chat.clone().expect("the pane shows a Thread"));
                cx.update(|cx| chat.update(cx, |_, cx| cx.emit(crate::chat_ui::ChatEvent::PickAgent { id: agent.to_string(), alt: false })));
                cx.run_until_parked();
            } else {
                ask(cx, handle, &ws, agent, false);
            }
            // A choice that goes on hands the Thread to the new agent and the pane that said it is gone, so what is said is looked for where it may be.
            said.push(cx.update(|cx| ws.read(cx).panes.get(&THREAD).and_then(|pane| pane.note.as_ref().map(|note| (note.text.clone(), note.bad)))));
        }
        let mut panes = cx.update(|cx| ws.read(cx).panes.keys().copied().collect::<Vec<_>>());
        panes.sort();
        (said, panes)
    };
    let by_the_head = outcome(cx, "switch-menu-head", false);
    let by_the_menu = outcome(cx, "switch-menu-block", true);
    assert_eq!(by_the_menu, by_the_head, "the first menu and the head's list make the one choice");
    assert!(by_the_head.0[0].as_ref().is_some_and(|(text, _)| text.starts_with("Delta is not installed")), "and a choice that cannot go on says so: {:?}", by_the_head.0);
}

#[gpui_kit::test]
fn a_choice_that_cannot_go_on_says_so_in_a_plain_line_and_changes_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("switch-refuse");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| ws.update(cx, |ws, _| own_catalogue(ws)));
    begins_a_thread(&ws, THREAD, "Alpha", &home, cx);
    let before = cx.update(|cx| ws.read(cx).panes.keys().copied().collect::<Vec<_>>());

    ask(cx, handle, &ws, "alpha", false);
    assert_eq!(note_of(cx, &ws), None, "the agent the Thread is with is no choice: nothing is said");

    ask(cx, handle, &ws, "no-such-agent", false);
    assert_eq!(note_of(cx, &ws), None, "a name that is not in the catalogue is no row: nothing is said");

    ask(cx, handle, &ws, "delta", false);
    let (text, bad) = note_of(cx, &ws).expect("an agent that is not here says so");
    assert!(text.starts_with("Delta is not installed"), "{text}");
    assert!(bad, "an agent with no install line known says it as a trouble: {text}");

    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[Said::User { text: "Refactor the parser".to_string(), queued: false, files: Vec::new() }, Said::Started, Said::Working { doing: Some("Writing".to_string()), secs: 2 }],
                cx,
            );
        });
        ws.update(cx, |ws, _| ws.panes.get_mut(&THREAD).expect("the pane").note = None);
    });
    cx.run_until_parked();
    ask(cx, handle, &ws, "beta", false);
    let (text, bad) = note_of(cx, &ws).expect("a Thread at work is not cut");
    // The words of build87 (t4, S7): the line says what to do, which is to stop the agent first and then choose another (it said `wait for the turn to
    // end, or stop it first`).
    assert_eq!(text, "Alpha is at work. Stop the agent first, then choose another");
    assert!(bad);

    let after = cx.update(|cx| ws.read(cx).panes.keys().copied().collect::<Vec<_>>());
    assert_eq!(before, after, "no pane was made, replaced or closed by any of these");
}
