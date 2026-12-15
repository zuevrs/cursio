//! The rows of the palette that are listed only where a press goes somewhere (`palette_goes_somewhere.rs`), state by state: Next and Previous tab, Answer the waiting agent, Go to the waiting
//! agent, Fold other projects, Unfold the projects' tabs, the commands of the blocks of a shell, and the door to the menu of a Thread's model chip. Each table is one line for each state: what stands in the palette, and why. Where a
//! press can be made without a shell around the window (the tab keys, the folds), the table is held to the press as well: a row is listed exactly where its press changes something, so that
//! a row is never left out where it does something and never listed where it does nothing.

use super::palette_goes_somewhere::Waits;
use super::*;
use crate::palette::Choice;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::popover_kit::window;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

const TABS: [Command; 2] = [Command::NextTab, Command::PreviousTab];
const WAITING: [Command; 2] = [Command::AnswerAgents, Command::NextWaiting];
const PROJECTS: [Command; 2] = [Command::FoldAllProjects, Command::UnfoldProjects];
const BLOCKS: [Command; 5] = [Command::PreviousPrompt, Command::NextPrompt, Command::SelectLastOutput, Command::CopyLastOutput, Command::SelectBlockOutput];

/// A window on this Mac with a tab for each list of panes in `tabs` (stand-ins: nothing runs in them), the first in front, the tabs along the top.
fn open(cx: &mut TestAppContext, tabs: &[&'static [PaneId]]) -> Scene {
    let tabs = tabs.to_vec();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (at, ids) in tabs.iter().enumerate() {
            tab_of(&mut ws, ids, &format!("tab {at}"), window, cx);
        }
        ws.active = 0;
        ws
    })
}

/// The folder that the project `name` is of.
fn root(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from("/tmp").join(format!("goes-somewhere-{name}"))
}

/// Which of `commands` the palette lists now, in their order.
fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>, commands: &[Command]) -> Vec<Command> {
    let entries = cx.update(|cx| view.read(cx).palette_entries(cx));
    commands.iter().copied().filter(|command| entries.iter().any(|entry| entry.choice == Choice::Command(*command))).collect()
}

/// The commands of `all` that stand where `stands` is true, and none where it is not: what a table line says in one word.
fn rows(all: &[Command], stands: bool) -> Vec<Command> {
    if stands { all.to_vec() } else { Vec::new() }
}

/// Whether a press of `command` takes the window anywhere: another tab comes to the front, or a project is folded or unfolded. The window is as it was after.
fn press_goes_somewhere(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, command: Command) -> bool {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let (folded, active) = (ws.folded.clone(), ws.active);
            ws.run_command(command, window, cx);
            let moved = ws.folded != folded || ws.active != active;
            ws.folded = folded;
            ws.active = active;
            moved
        })
    })
    .expect("the window is open")
}

/// The pane `pane` has said how its agent is, as the hooks of the agent say it, and rings for a look as a pane does that nobody has looked at.
fn says(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, state: AgentState) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let terminal = ws.panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, _| {
                terminal.status = Some(PaneStatus {
                    state,
                    message: None,
                    serial: 1,
                    task: None,
                    activity: None,
                    agent: Some("claude".to_string()),
                    subagents: Vec::new(),
                    session: None,
                    doing: None,
                });
            });
            ws.panes.get_mut(&pane).expect("the pane is there").attention = true;
        })
    });
}

/// What a program that began a conversation would have told: the pane shows a Thread.
fn conversation(pane: PaneId) -> [crate::chat::Event; 2] {
    [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("goes-somewhere-test-{pane}")) },
    ]
}

// Where the person's keys step to a tab they are not at (`step_tab`: the strip skips the tabs of a folded project), the rows stand; where the keys have no other tab to go to, they do nothing and the
// rows are not listed. The table is held to the keys: a row stands exactly where a press brings another tab to the front.
#[gpui_kit::test]
fn the_rows_that_step_to_another_tab_stand_exactly_where_a_press_brings_one_to_the_front(cx: &mut TestAppContext) {
    fn nothing(_: &mut Workspace) {}
    fn second_tab_folded_with_its_project(ws: &mut Workspace) {
        ws.tabs[0].kept_with = Some(root("a"));
        ws.tabs[1].kept_with = Some(root("b"));
        ws.folded.insert(root("b"));
    }
    type Case<'a> = (&'a str, &'a [&'static [PaneId]], fn(&mut Workspace), bool);
    let table: [Case<'_>; 5] = [
        ("one tab: there is no other to go to", &[&[1]], nothing, false),
        ("one tab of two panes: the panes are not tabs", &[&[1, 2]], nothing, false),
        ("two tabs: each key goes to the other", &[&[1], &[2]], nothing, true),
        ("three tabs: the keys go round", &[&[1], &[2], &[3]], nothing, true),
        ("two tabs, the other one folded away with its project: the strip does not step to a chip", &[&[1], &[2]], second_tab_folded_with_its_project, false),
    ];
    for (state, tabs, set_up, stands) in table {
        let (_guard, handle, view) = open(cx, tabs);
        cx.update(|cx| view.update(cx, |ws, _| set_up(ws)));
        assert_eq!(listed(cx, &view, &TABS), rows(&TABS, stands), "{state}");
        for command in TABS {
            assert_eq!(press_goes_somewhere(cx, handle, &view, command), stands, "{state}: a press of {command:?} goes to another tab or does not, as its row says");
        }
    }
}

// The same for the projects: the row that folds stands where there is a project of another tab that is not folded, the row that opens them where one is folded. The table is held to the presses.
#[gpui_kit::test]
fn the_rows_for_folding_stand_exactly_where_a_press_folds_or_unfolds_a_project(cx: &mut TestAppContext) {
    // (the state, the project of each tab (none for a tab that is in no project), the projects that are folded, whether the first row stands, whether the second)
    type Case<'a> = (&'a str, &'a [&'a str], &'a [&'a str], bool, bool);
    let table: [Case<'_>; 7] = [
        ("one tab in a project: nothing else to fold, nothing folded", &["a"], &[], false, false),
        ("two tabs of one project: nothing else to fold", &["a", "a"], &[], false, false),
        ("two tabs in no project: no project at all", &["", ""], &[], false, false),
        ("the tab in front is in no project and the other is in one: that one is folded", &["", "b"], &[], true, false),
        ("two projects: the other one is folded", &["a", "b"], &[], true, false),
        ("two projects and the other one is folded already: there is one to open and none to fold", &["a", "b"], &["b"], false, true),
        ("three projects, one of the others folded: the third is folded, the second is opened", &["a", "b", "c"], &["b"], true, true),
    ];
    for (state, projects, folded, folds, unfolds) in table {
        let (projects, folded): (Vec<String>, Vec<String>) = (projects.iter().map(|name| name.to_string()).collect(), folded.iter().map(|name| name.to_string()).collect());
        let (_guard, handle, view) = window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            for (at, name) in projects.iter().enumerate() {
                tab_of(&mut ws, &[at as PaneId + 1], &format!("tab {at}"), window, cx);
                if !name.is_empty() {
                    ws.tabs[at].kept_with = Some(root(name));
                }
            }
            ws.folded = folded.iter().map(|name| root(name)).collect();
            ws.active = 0;
            ws
        });
        let wanted: Vec<Command> = [(Command::FoldAllProjects, folds), (Command::UnfoldProjects, unfolds)].into_iter().filter(|(_, stands)| *stands).map(|(command, _)| command).collect();
        assert_eq!(listed(cx, &view, &PROJECTS), wanted, "{state}");
        for (command, stands) in [(Command::FoldAllProjects, folds), (Command::UnfoldProjects, unfolds)] {
            assert_eq!(press_goes_somewhere(cx, handle, &view, command), stands, "{state}: a press of {command:?} changes the folds or does not, as its row says");
        }
    }
}

// What waits is asked by the one rule that the jump key goes by (`rail::waiting_order`): an agent that asks, that finished or that failed. The inbox's row stands wherever something waits; the jump
// key's row only where it waits outside the tab in front, since the key goes to a pane that is not in front and says on the pill that there is none.
#[gpui_kit::test]
fn the_rows_for_what_waits_stand_where_an_agent_waits_and_the_jump_row_only_where_it_waits_in_another_tab(cx: &mut TestAppContext) {
    // (the state, what each pane says (the pane 1 is in the tab in front, the pane 2 in the other tab), whether the inbox's row stands, whether the jump key's)
    type Case<'a> = (&'a str, &'a [(PaneId, AgentState)], bool, bool);
    let table: [Case<'_>; 8] = [
        ("no agent says anything", &[], false, false),
        ("the agent of the other tab is at work: nobody waits for the person", &[(2, AgentState::Working)], false, false),
        ("the agent of the other tab asks", &[(2, AgentState::Waiting)], true, true),
        ("the agent of the other tab finished and was not looked at", &[(2, AgentState::Done)], true, true),
        ("the agent of the other tab failed", &[(2, AgentState::Error)], true, true),
        ("the agent of the tab in front asks: the key has nowhere to go but the inbox has its card", &[(1, AgentState::Waiting)], true, false),
        ("the agent of the tab in front finished: the same", &[(1, AgentState::Done)], true, false),
        ("both ask: the key goes to the one that is not in front", &[(1, AgentState::Waiting), (2, AgentState::Waiting)], true, true),
    ];
    for (state, said, inbox, jump) in table {
        let (_guard, _handle, view) = open(cx, &[&[1], &[2]]);
        for (pane, how) in said {
            says(cx, &view, *pane, *how);
        }
        let wanted: Vec<Command> = [(Command::AnswerAgents, inbox), (Command::NextWaiting, jump)].into_iter().filter(|(_, stands)| *stands).map(|(command, _)| command).collect();
        assert_eq!(listed(cx, &view, &WAITING), wanted, "{state}");
    }
}

// An agent that stops waiting takes its rows away on the next look, and the tab that comes to the front changes which of the two stands: the table, but through one window.
#[gpui_kit::test]
fn the_rows_for_what_waits_follow_the_agent_as_it_is_answered_and_as_the_tab_in_front_changes(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, &[&[1], &[2]]);
    says(cx, &view, 2, AgentState::Waiting);
    assert_eq!(listed(cx, &view, &WAITING), WAITING.to_vec(), "it waits in the other tab: both rows");
    cx.update(|cx| view.update(cx, |ws, _| ws.active = 1));
    assert_eq!(listed(cx, &view, &WAITING), [Command::AnswerAgents], "the tab that waits is in front now: the inbox has its card and the key has nowhere to go");
    says(cx, &view, 2, AgentState::Working);
    assert_eq!(listed(cx, &view, &WAITING), Vec::<Command>::new(), "it was answered and is at work again: nothing waits for the person");
}

// The same question for what the window cannot see in a pane of its own: a table over what `Waits` says, with the reason for each line.
#[test]
fn the_inbox_row_stands_wherever_something_waits_and_the_jump_row_only_where_a_pane_waits_outside_the_tab_in_front() {
    let none = Waits::default();
    let table: [(&str, Waits, bool, bool); 7] = [
        ("nothing waits", none, false, false),
        ("an agent of the tab in front waits: its card is the inbox's, the jump key has no other pane", Waits { in_this_tab: true, ..none }, true, false),
        ("an agent of another tab, or of another computer that is open or watched, waits: both go to it", Waits { beyond: true, ..none }, true, true),
        ("an agent that runs outside Cursio asks: the inbox lists it, and it has no pane to jump to", Waits { outside: true, ..none }, true, false),
        ("a run of an Automation needs the person: the inbox brings its runs, which are no pane", Waits { run: true, ..none }, true, false),
        ("one in the tab in front and one beyond it", Waits { in_this_tab: true, beyond: true, ..none }, true, true),
        ("everything waits", Waits { in_this_tab: true, beyond: true, outside: true, run: true }, true, true),
    ];
    for (state, waits, inbox, jump) in table {
        assert_eq!(waits.lists(Command::AnswerAgents), inbox, "{state}: the inbox's row");
        assert_eq!(waits.lists(Command::NextWaiting), jump, "{state}: the jump key's row");
    }
}

// The commands of the blocks of a shell (its prompts and what its commands printed) are a Terminal's. Over a Thread a press only says that a Thread has none (`block_nothing.rs`), so
// the rows are not listed there; over a Terminal they are, even where its shell marks nothing yet, since the press says how to turn the marks on.
#[gpui_kit::test]
fn the_commands_of_the_blocks_of_a_shell_stand_over_a_terminal_and_not_over_a_thread(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, &[&[41], &[42]]);
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&42].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&conversation(42), cx));
    });
    cx.run_until_parked();
    assert!(cx.update(|cx| view.read(cx).panes[&42].shows_chat()), "the pane of the second tab is a Thread");
    assert!(!cx.update(|cx| view.read(cx).panes[&41].shows_chat()), "the pane of the first tab is a Terminal");
    assert_eq!(listed(cx, &view, &BLOCKS), BLOCKS.to_vec(), "a Terminal is in front: its blocks are there to walk");
    cx.update(|cx| view.update(cx, |ws, _| ws.active = 1));
    assert_eq!(listed(cx, &view, &BLOCKS), Vec::<Command>::new(), "a Thread is in front: it has no shell prompts and no command output");
    cx.update(|cx| view.update(cx, |ws, _| ws.active = 0));
    assert_eq!(listed(cx, &view, &BLOCKS), BLOCKS.to_vec(), "the Terminal is in front again: they are back");
}

const THREAD: PaneId = 93;
const SHELL: PaneId = 94;

fn setting(id: &str, name: &str, category: &str, current: &str, choices: &[(&str, &str)]) -> crate::chat::Setting {
    crate::chat::Setting {
        id: id.into(),
        name: name.into(),
        category: category.into(),
        current: current.into(),
        choices: choices.iter().map(|(value, name)| crate::chat::Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }).collect(),
        note: String::new(),
    }
}

/// What a Claude Thread says it can change: the model, how much it thinks and the mode. The chip of such a Thread opens the first menu.
fn three_things() -> crate::chat::Event {
    crate::chat::Event::Settings {
        items: vec![
            setting("model", "Model", "model", "sonnet", &[("sonnet", "Claude Sonnet 4.5"), ("opus", "Claude Opus 4.1"), ("haiku", "Claude Haiku 4.5")]),
            setting("effort", "Thinking", "thought_level", "high", &[("low", "Low"), ("medium", "Medium"), ("high", "High")]),
            setting("mode", "Mode", "mode", "default", &[("default", "Default"), ("acceptEdits", "Accept Edits"), ("plan", "Plan")]),
        ],
    }
}

/// The Thread in `pane` hears what its agent said.
fn tell(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, said: &[crate::chat::Event]) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(said, cx));
    });
    cx.run_until_parked();
}

/// Whether the palette lists the row for the menu of the model's chip, once a frame is drawn: the foot of a Thread is asked what it is made of at each of the window's frames.
fn lists_the_models_row(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    listed(cx, view, &[Command::ChangeModel]) == [Command::ChangeModel]
}

/// What the pane with the keyboard says after a press of the row, if it says anything.
fn after_a_press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> Option<String> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::ChangeModel, window, cx))).expect("the window is open");
    cx.update(|cx| {
        let ws = view.read(cx);
        let id = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&id)?.note.as_ref().map(|note| note.text.clone())
    })
}

// The menu of the model's chip (the model, how much it thinks and the mode) is what Command-/ opens from the field of a Thread whose chip has one. The row of the palette is the same door, so
// it stands exactly where that chip opens the menu: not over a Thread that has said nothing of what it can change, or whose agent has nothing to change or is gone, and not over a Terminal.
#[gpui_kit::test]
fn the_row_for_the_models_menu_stands_over_a_thread_whose_chip_opens_it_and_nowhere_else(cx: &mut TestAppContext) {
    let home = crate::testkit::agent_sheet::test_home::TestHome::new("palette-chip");
    let (_guard, handle, view) = super::super::agent_door_tests::window_of(cx, &home, &[(THREAD, "cursio"), (SHELL, "zsh")], false);
    super::super::agent_door_tests::begins_a_thread(&view, THREAD, "Claude Code", &home, cx);
    assert!(!lists_the_models_row(cx, handle, &view), "a Thread that has said nothing of what it can change has no chip");
    tell(cx, &view, THREAD, &[three_things()]);
    assert!(lists_the_models_row(cx, handle, &view), "three things to change: the chip opens the first menu, and the row is its door");
    // The keyboard is in the Terminal beside the Thread: Command-/ opens nothing there, and the press says so. Mended to the new fact: the pane that holds the keyboard is the one the window
    // focuses (`focus_pane`), and the tab's own note of it follows that; setting the note alone moved no focus.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_pane(SHELL, window, cx))).expect("the window is open");
    assert!(!lists_the_models_row(cx, handle, &view), "a Terminal has no such chip");
    assert_eq!(after_a_press(cx, handle, &view).as_deref(), Some("There is no model menu to open here"), "a key that a person gave the row says so over a Terminal");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_pane(THREAD, window, cx))).expect("the window is open");
    assert!(lists_the_models_row(cx, handle, &view), "the Thread has the keyboard again: the row is back");
    // The agent says it has nothing to change: no chip, no row. It says three things again: both are back.
    tell(cx, &view, THREAD, &[crate::chat::Event::Settings { items: Vec::new() }]);
    assert!(!lists_the_models_row(cx, handle, &view), "an agent that is up and has nothing to change has no chip");
    tell(cx, &view, THREAD, &[three_things()]);
    assert!(lists_the_models_row(cx, handle, &view), "it has three things to change again");
    // The agent is gone: its foot has no chip.
    tell(cx, &view, THREAD, &[crate::chat::Event::Over]);
    assert!(!lists_the_models_row(cx, handle, &view), "a Thread whose agent is over has no chip to open");
}

// Where the row stands, its press finds the chip of the Thread (it asks the chip for the menu, which the next frame opens) and the pane has nothing to say. No frame is drawn after the press:
// that the menu then opens is looked at in a window.
#[gpui_kit::test]
fn a_press_of_the_row_over_a_thread_whose_chip_opens_it_finds_the_chip_and_says_nothing(cx: &mut TestAppContext) {
    let home = crate::testkit::agent_sheet::test_home::TestHome::new("palette-chip-press");
    let (_guard, handle, view) = super::super::agent_door_tests::window_of(cx, &home, &[(THREAD, "cursio")], false);
    super::super::agent_door_tests::begins_a_thread(&view, THREAD, "Claude Code", &home, cx);
    tell(cx, &view, THREAD, &[three_things()]);
    assert!(lists_the_models_row(cx, handle, &view), "three things to change: the row stands");
    assert_eq!(after_a_press(cx, handle, &view), None, "the press goes to the chip of the Thread: nothing is said in the pane");
}