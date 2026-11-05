//! The line under a Thread's row, the agent and the model, for `list_rows = "with_model"` (`build138_thread_send_models` t3, research31c I08): the default
//! choice is the row that was always drawn (no line, the old height, nothing asked of a pane), the other says `Claude Code, Sonnet 5.5` under the title of a
//! Thread and nowhere else, as tall as the eye's row, and leaves a row that already has a second line alone. A window of GPUI's test platform with stand-in
//! panes that hear what a session would say; no agent runs.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::sidebar::row_height;
use super::*;
use crate::chat::{Choose, Event, Setting};
use crate::config::ListRows;
use crate::palette::Command;
use crate::sessions::{ByModel, Digest, Usage};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane.
const SONNET: PaneId = 9201;
const CODEX: PaneId = 9202;
const SHELL: PaneId = 9203;
const BARE: PaneId = 9204;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

fn choice(value: &str, name: &str) -> Choose {
    Choose { value: value.to_string(), name: name.to_string(), note: String::new(), group: String::new() }
}

/// The agent's own option for its model: the one that it is at, and the others it takes.
fn model_option(current: &str) -> Setting {
    Setting {
        id: "model".to_string(),
        name: "Model".to_string(),
        category: "model".to_string(),
        current: current.to_string(),
        choices: vec![choice("sonnet", "Sonnet 5.5"), choice("opus", "Opus 5"), choice("haiku", "Haiku 5")],
        note: String::new(),
    }
}

/// What a session of `who` says when it comes up: the conversation begins, its options (a model among them, unless `current` is none) and that it is ready.
fn hears(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, who: &str, current: Option<&str>) {
    let items = current.map(|current| vec![model_option(current)]).unwrap_or_default();
    let said = [
        Event::Reset,
        Event::Settings { items },
        Event::Hello { who: who.to_string(), cwd: "/tmp".to_string(), ready: true, session: Some(format!("{who}-{pane}")) },
    ];
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
    });
}

/// A window of 1000 x 700 with the vertical list, a tab for each of `tabs` (the first in front), the choice as asked and the eye as asked. Every pane of
/// the tab named `Claude Code` hears a session of Claude Code on Sonnet, every pane of the one named `Codex` a session of Codex on Haiku, and the one named
/// `bare` a session whose agent lists no model; the tab named `shell` hears nothing: it is a Terminal.
fn open(cx: &mut TestAppContext, rows: ListRows, eye: bool, tabs: Vec<(&'static str, Vec<PaneId>)>) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let named = tabs.clone();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (name, panes) in &named {
            tab_of(&mut ws, panes, name, window, cx);
        }
        ws.active = 0;
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws.config.list_rows = rows;
        ws.sidebar.activity = eye;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    for (name, panes) in &tabs {
        for pane in panes {
            match *name {
                "Claude Code" => hears(cx, &view, *pane, "Claude Code", Some("sonnet")),
                "Codex" => hears(cx, &view, *pane, "Codex", Some("haiku")),
                "bare" => hears(cx, &view, *pane, "Claude Code", None),
                _ => {}
            }
        }
    }
    cx.run_until_parked();
    (guard, handle, view, clock)
}

fn rows(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<crate::sidebar::Row> {
    cx.update(|cx| workspace.read(cx).sidebar_rows(cx))
}

fn line_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, row: &crate::sidebar::Row) -> Option<String> {
    cx.update(|cx| workspace.read(cx).side_model_line(row, cx))
}

fn height_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, row: &crate::sidebar::Row) -> f32 {
    cx.update(|cx| workspace.read(cx).side_row_height(row, cx))
}

fn tabs() -> Vec<(&'static str, Vec<PaneId>)> {
    vec![("Claude Code", vec![SONNET]), ("Codex", vec![CODEX]), ("shell", vec![SHELL]), ("bare", vec![BARE])]
}

#[gpui_kit::test]
fn the_default_choice_has_no_line_and_every_row_is_the_height_it_always_was(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, ListRows::Title, false, tabs());
    for row in rows(cx, &workspace) {
        assert_eq!(line_of(cx, &workspace, &row), None, "{}: the default has no line", row.title);
        assert_eq!(height_of(cx, &workspace, &row), row_height(false, false), "{}: a row of the title alone", row.title);
    }
    assert!(spots(cx, handle, "side-model").is_empty(), "no line is drawn");
    let boxes = spots(cx, handle, "side-tab-");
    for ix in 0..4 {
        assert_eq!(boxes[&format!("side-tab-{ix}")][3], row_height(false, false), "row {ix} is 32 points");
    }
    assert!(!cx.update(|cx| workspace.read(cx).tab_names_report(cx)).contains("[model line"), "the report of the tabs says nothing of a line");
    assert_eq!(cx.update(|cx| workspace.read(cx).session_model_room()), 0.0, "a session of the panel has no room for one");
}

#[gpui_kit::test]
fn with_the_model_a_thread_says_its_agent_and_model_and_is_as_tall_as_the_eye_row(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, ListRows::WithModel, false, tabs());
    let rows = rows(cx, &workspace);
    assert_eq!(line_of(cx, &workspace, &rows[0]).as_deref(), Some("Claude Code, Sonnet 5.5"));
    assert_eq!(line_of(cx, &workspace, &rows[1]).as_deref(), Some("Codex, Haiku 5"), "each Thread says its own agent and its own model");
    assert_eq!(line_of(cx, &workspace, &rows[2]), None, "a Terminal has no line");
    assert_eq!(line_of(cx, &workspace, &rows[3]).as_deref(), Some("Claude Code"), "an agent that lists no model is said by its name alone");
    let tall = row_height(true, false);
    assert!(tall > row_height(false, false), "the eye's row is taller than the calm one");
    assert_eq!([0, 1, 3].map(|ix| height_of(cx, &workspace, &rows[ix])), [tall; 3]);
    assert_eq!(height_of(cx, &workspace, &rows[2]), row_height(false, false), "the Terminal's row stays 32 points");
    // What is drawn is what the list counted: the boxes of the rows are the heights, and the lines have boxes of their own, inside their rows.
    let boxes = spots(cx, handle, "side-");
    for (ix, wanted) in [(0, tall), (1, tall), (2, row_height(false, false)), (3, tall)] {
        assert_eq!(boxes[&format!("side-tab-{ix}")][3], wanted, "row {ix}");
    }
    let (first, tab) = (boxes["side-model-0"], boxes["side-tab-0"]);
    assert!(first[1] >= tab[1] && first[1] + first[3] <= tab[1] + tab[3], "the line {first:?} is inside its row {tab:?}");
    assert!(boxes.contains_key("side-model-1") && boxes.contains_key("side-model-3") && !boxes.contains_key("side-model-2"), "a line for each Thread, none for the Terminal");
    let report = cx.update(|cx| workspace.read(cx).tab_names_report(cx));
    assert!(report.contains("tab 0: Claude Code [model line: Claude Code, Sonnet 5.5]"), "{report}");
    assert!(report.contains("tab 1: Codex [model line: Codex, Haiku 5]"), "{report}");
    assert!(report.contains("tab 2: shell\n"), "{report}");
}

#[gpui_kit::test]
fn the_line_is_the_thread_that_has_the_keyboard_and_follows_the_model_when_it_is_changed(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, _clock) = open(cx, ListRows::WithModel, false, vec![("Claude Code", vec![SONNET, CODEX])]);
    // The second pane of the tab is a Thread of Codex: the pane with the keyboard is the first.
    hears(cx, &workspace, CODEX, "Codex", Some("haiku"));
    let row = rows(cx, &workspace).remove(0);
    assert_eq!(line_of(cx, &workspace, &row).as_deref(), Some("Claude Code, Sonnet 5.5"));
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[0].focused = CODEX));
    assert_eq!(line_of(cx, &workspace, &row).as_deref(), Some("Codex, Haiku 5"), "the other has it now");
    // The person chooses another model of the first Thread: the agent says the option again, and the line follows.
    hears(cx, &workspace, SONNET, "Claude Code", Some("opus"));
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[0].focused = SONNET));
    assert_eq!(line_of(cx, &workspace, &row).as_deref(), Some("Claude Code, Opus 5"));
}

#[gpui_kit::test]
fn the_eye_keeps_its_own_second_line_and_a_row_with_facts_gets_no_third(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, ListRows::WithModel, true, tabs());
    for row in rows(cx, &workspace) {
        assert_eq!(line_of(cx, &workspace, &row), None, "{}: the eye's row says how the agent is, and no more", row.title);
        assert_eq!(height_of(cx, &workspace, &row), row_height(true, false), "{}: the eye's row is the height it was", row.title);
    }
    assert!(spots(cx, handle, "side-model").is_empty());
    // With the eye off, a person who asked the list for ports has them as the second line, and that line is not followed by a third.
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.sidebar.activity = false;
            ws.config.tab_facts_named = true;
            ws.config.tab_facts = crate::facts::Shown { ports: true, ..crate::facts::Shown::none() };
        })
    });
    let mut row = rows(cx, &workspace).remove(0);
    assert!(line_of(cx, &workspace, &row).is_some(), "with no facts the Thread has its line");
    row.facts.ports = vec![3000];
    assert_eq!(line_of(cx, &workspace, &row), None, "with ports to say the row has a second line already");
    assert_eq!(height_of(cx, &workspace, &row), row_height(false, true), "and it is the row with facts, as it was");
}

#[gpui_kit::test]
fn a_row_keeps_its_height_while_its_name_is_typed_and_the_line_is_not_drawn_then(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, ListRows::WithModel, false, tabs());
    let tall = row_height(true, false);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.start_rename(0, window, cx))).expect("the window is open");
    let boxes = spots(cx, handle, "side-");
    assert_eq!(boxes["side-tab-0"][3], tall, "the list counted the row at its height with the line, and the row keeps it");
    assert!(!boxes.contains_key("side-model-0"), "the field is the whole of the row's words: no line beside it");
    assert!(boxes.contains_key("side-model-1"), "the other rows have theirs");
}

#[gpui_kit::test]
fn the_command_says_the_state_it_goes_to_and_writes_the_other_choice(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, _clock) = open(cx, ListRows::Title, false, vec![("shell", vec![SHELL])]);
    let says = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Pick>::new()));
    let seen = says.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                seen.borrow_mut().push(pick.clone());
            }
        })
    });
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_list_model(cx)));
    assert_eq!(*says.borrow(), [Pick::ListRows(ListRows::WithModel)], "off is turned on");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.list_rows = ListRows::WithModel));
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_list_model(cx)));
    assert_eq!(says.borrow().last(), Some(&Pick::ListRows(ListRows::Title)), "on is turned off");
    assert_eq!(Command::ToggleListModel.title(), "Show model under Threads");
    assert_eq!(Command::ToggleListModel.title_while_on(), Some("Hide model under Threads"));
    assert!(Command::ALL.contains(&Command::ToggleListModel));
    assert_eq!(Command::ToggleListModel.shortcut(), None, "a command of the palette alone has no key");
}

fn digest(models: Vec<ByModel>) -> Digest {
    Digest { usage: None, models, recap: None, cost_nanos: 0 }
}

fn used(model: &str, fresh: u64) -> ByModel {
    ByModel { model: Some(model.to_string()), usage: Usage { fresh, out: 0, cached: 0 } }
}

#[gpui_kit::test]
fn an_earlier_session_has_the_line_and_the_room_only_with_the_choice(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, _clock) = open(cx, ListRows::Title, false, vec![("shell", vec![SHELL])]);
    let read = digest(vec![used("claude-haiku-4-5-20251001", 10), used("claude-sonnet-4-5-20250929", 900)]);
    let said = |cx: &mut TestAppContext, agent: &str, digest: Option<&Digest>| cx.update(|cx| workspace.read(cx).session_model_words(agent, digest));
    assert_eq!((said(cx, "Claude Code", Some(&read)), cx.update(|cx| workspace.read(cx).session_model_room())), (None, 0.0), "the default has neither");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.list_rows = ListRows::WithModel));
    assert_eq!(said(cx, "Claude Code", Some(&read)).as_deref(), Some("Claude Code, Sonnet 4.5"), "the model that used most");
    assert_eq!(said(cx, "Cursor Agent", None).as_deref(), Some("Cursor Agent"), "an agent that keeps no file is said by its name alone");
    assert_eq!(said(cx, "Codex", Some(&digest(Vec::new()))).as_deref(), Some("Codex"), "a file that says no model is the same");
    let room = cx.update(|cx| workspace.read(cx).session_model_room());
    assert_eq!(room, crate::model_line::session_room());
    assert_eq!(crate::scale::row_height(crate::scale::Row::Session) + room, crate::scale::row_height(crate::scale::Row::Agent), "the one line costs a Session row what it costs a tab's");
}
