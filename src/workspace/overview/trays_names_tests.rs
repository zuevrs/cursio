//! One tab, one name: the Board, the List and the Timeline call a tab what the tab strip calls it (three Threads of one agent are told
//! apart by what each was asked, as the strip tells them), and the Timeline's row of a Thread that asks keeps its name whole beside
//! the chip that says it asks. The windows are of GPUI's test platform, with plain panes that say how they stand (no program starts).

use super::*;
use crate::wire::{AgentState, PaneStatus};
use crate::workspace::popover_kit;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

pub(in crate::workspace::overview) fn pane_info(id: u32, process: &str, status: Option<PaneStatus>) -> PaneInfo {
    PaneInfo {
        id,
        pid: id + 100,
        cols: 80,
        rows: 24,
        scrollback: 100,
        process: process.to_string(),
        cwd: Some("/tmp/project".to_string()),
        title: None,
        exited: None,
        status,
        name: None,
        ports: Vec::new(),
        parent: None,
        children: Vec::new(),
        manager: false,
        tab: None,
    }
}

pub(in crate::workspace::overview) fn status_of(state: AgentState, message: &str, task: &str, serial: u64) -> PaneStatus {
    PaneStatus {
        state,
        message: Some(message.to_string()),
        serial,
        task: Some(task.to_string()),
        activity: None,
        agent: Some("Claude Code".to_string()),
        subagents: Vec::new(),
        session: Some(format!("sess-{serial}")),
        doing: None,
    }
}

/// A workspace with no tab, that starts nothing and listens to nothing.
pub(in crate::workspace::overview) fn quiet_workspace(window: &mut Window, cx: &mut Context<Workspace>) -> Workspace {
    let session = Session::connect(false).expect("test session");
    session.close();
    let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
    let scheme = crate::theme::schemes::default_for(Appearance::Dark);
    let mut ws = Workspace::new(scheme, Config::default(), session, State::default(), None, machines, window, cx);
    ws._scan = None;
    ws._quiet = None;
    ws._news = None;
    ws.files.watch = None;
    ws.projects.watch = None;
    ws.browser = crate::workspace::browser_view::Browser::new(cx);
    ws.runs = crate::workspace::schedules::Runs::default();
    let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
    for id in ids {
        ws.session.unregister(id);
    }
    ws.tabs.clear();
    ws.panes.clear();
    ws
}

/// A tab of one pane that says how it stands, with the name a person gave it or none.
pub(in crate::workspace::overview) fn attach_tab(ws: &mut Workspace, info: &PaneInfo, name: Option<&str>, window: &mut Window, cx: &mut Context<Workspace>) -> PaneId {
    let id = ws.attach_pane(info, window, cx);
    ws.session.unregister(id);
    let tab = ws.next_tab;
    ws.next_tab += 1;
    ws.tabs.push(Tab { id: tab, root: Node::Leaf(id), focused: id, name: name.map(str::to_string), kept_with: None, pinned: false, zoomed: None });
    id
}

/// A tab of one agent that nothing rang for: the person has seen what it said, so its card is in the tray of its own state (an agent
/// that ended its turn is in the last), and not in the first with what wants a look (`attach_pane` takes a pane that arrives with a
/// status for one that rang).
pub(in crate::workspace::overview) fn attach_seen_tab(ws: &mut Workspace, info: &PaneInfo, name: Option<&str>, window: &mut Window, cx: &mut Context<Workspace>) -> PaneId {
    let id = attach_tab(ws, info, name, window, cx);
    if let Some(pane) = ws.panes.get_mut(&id) {
        pane.attention = false;
    }
    id
}

pub(in crate::workspace::overview) type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window of tabs that are each one agent at work that nobody named: three Threads of one agent in a folder, asked these things.
fn three_of_one_agent(cx: &mut TestAppContext, tasks: &[&str]) -> Opened {
    let tasks: Vec<String> = tasks.iter().map(|task| task.to_string()).collect();
    popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, task) in tasks.iter().enumerate() {
            let info = pane_info(n as u32 + 1, "claude", Some(status_of(AgentState::Working, "Working", task, 1)));
            attach_tab(&mut ws, &info, None, window, cx);
        }
        ws.active = 0;
        ws
    })
}

pub(in crate::workspace::overview) fn open(cx: &mut TestAppContext, (_, handle, workspace): &Opened, mode: ViewMode) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_overview_in(mode, window, cx))).expect("the window is open");
}

/// The card lines `describe` gives for the tabs in this view: `card 0: toolsb [Running]` as the title it says and how it stands.
fn card_titles(cx: &mut TestAppContext, (_, _, workspace): &Opened, tabs: usize) -> Vec<String> {
    workspace.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        (0..tabs)
            .map(|ix| {
                let line = out.lines().find(|line| line.contains(&format!("card {ix}:"))).unwrap_or_else(|| panic!("no card {ix} in:\n{out}"));
                let title = line.split_once(&format!("card {ix}: ")).map(|(_, rest)| rest).unwrap_or_default();
                title.split(" [").next().unwrap_or_default().to_string()
            })
            .collect()
    })
}

/// What the label of each lane of the Timeline calls it, in the order of the lanes, as `describe` says it: `timeline label 1: NAME | CHIP | LINE`.
fn lane_names(cx: &mut TestAppContext, opened: &Opened) -> Vec<String> {
    open(cx, opened, ViewMode::Timeline);
    opened.2.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out.lines()
            .filter_map(|line| line.strip_prefix("timeline label "))
            .filter_map(|rest| rest.split_once(": ").map(|(_, words)| words))
            .map(|words| words.split(" | ").next().unwrap_or_default().to_string())
            .collect()
    })
}

#[gpui_kit::test]
fn three_tabs_of_one_agent_have_three_names_in_the_board_the_list_and_the_timeline(cx: &mut TestAppContext) {
    let tasks = ["toolsb", "markdown", "hello there"];
    let opened = three_of_one_agent(cx, &tasks);
    let (_, _, workspace) = &opened;

    // The strip tells them apart by what each was asked, and the three tabs are all `claude` in the same folder.
    workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (labels, words) = ws.strip_tab_words(&agents, cx);
        assert!(labels.iter().all(|(title, _)| title == "claude"), "the tabs are three of one name: {labels:?}");
        let strip: Vec<&str> = words.iter().map(|(title, _)| title.as_str()).collect();
        assert_eq!(strip, tasks, "the strip");
    });

    // The cards of the Board and the rows of the List say the same words, and so do their faces.
    for mode in [ViewMode::Board, ViewMode::List] {
        open(cx, &opened, mode);
        assert_eq!(card_titles(cx, &opened, 3), tasks, "{mode:?}");
        workspace.update(cx, |ws, cx| {
            let agents = ws.agents(cx);
            let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
            let overview = ws.overview.as_ref().expect("the overview is open");
            let faces: Vec<String> = (0..3).map(|ix| ws.inbox_face(ix, &laid, &agents, &titles, overview, false, cx).title).collect();
            assert_eq!(faces, tasks, "the faces of {mode:?}");
        });
    }

    // The lanes of the Timeline are three, one for each tab, and each is called what its tab is.
    let mut lanes = lane_names(cx, &opened);
    lanes.sort();
    let mut expected: Vec<String> = tasks.iter().map(|task| task.to_string()).collect();
    expected.sort();
    assert_eq!(lanes, expected, "the Timeline");
}

#[gpui_kit::test]
fn a_tab_that_has_no_twin_is_called_as_it_always_was_in_all_four_places(cx: &mut TestAppContext) {
    // One agent at work in one tab, and a tab that a person named: nothing to tell apart, so no task takes the place of a name.
    let opened = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let first = pane_info(1, "claude", Some(status_of(AgentState::Working, "Working", "Refactor the parser", 1)));
        attach_tab(&mut ws, &first, None, window, cx);
        let second = pane_info(2, "codex", Some(status_of(AgentState::Working, "Working", "Write the tests", 1)));
        attach_tab(&mut ws, &second, Some("Parser tests"), window, cx);
        ws.active = 0;
        ws
    });
    let (_, _, workspace) = &opened;
    let strip: Vec<String> = workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        ws.strip_tab_words(&agents, cx).1.into_iter().map(|(title, _)| title).collect()
    });
    assert_eq!(strip, ["claude", "Parser tests"], "a tab with no twin says its name, whatever its agent was asked");
    open(cx, &opened, ViewMode::Board);
    // three lanes (build6_board_lanes): the card of the Board is titled by what its agent was asked (S2: a Terminal agent by its task, as the
    // hook told it), and a tab that a person named keeps its name over it. The strip and the Timeline say what they said.
    assert_eq!(card_titles(cx, &opened, 2), ["Refactor the parser", "Parser tests"], "the Board");
    let mut lanes = lane_names(cx, &opened);
    lanes.sort();
    let mut expected = strip.clone();
    expected.sort();
    assert_eq!(lanes, expected, "the Timeline");
}

/// How wide `text` is on one line in the window's own font, as the lane's name is set (13 points, medium).
fn natural_width(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) -> f32 {
    handle
        .update(cx, |_, window, _| {
            let mut style = window.text_style();
            style.font_weight = gpui_kit::FontWeight::MEDIUM;
            let run = style.to_run(text.len());
            f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), gpui_kit::px(13.0), &[run], None).width)
        })
        .expect("the window is open")
}

#[gpui_kit::test]
fn the_timeline_row_of_a_thread_that_asks_shows_its_title_without_an_ellipsis(cx: &mut TestAppContext) {
    let title = "Draft migration";
    let opened = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let asking = pane_info(
            1,
            "claude",
            Some(status_of(AgentState::Waiting, "Needs approval: Run cargo test --locked --release", "Draft the migration of the sessions", 1)),
        );
        attach_tab(&mut ws, &asking, Some(title), window, cx);
        ws.active = 0;
        ws
    });
    open(cx, &opened, ViewMode::Timeline);
    let boxes = popover_kit::spots(cx, opened.1, "timeline-");
    let (name, chip) = (boxes["timeline-name-1"], boxes["timeline-needs-1"]);
    // The title has the room of the whole column: the box it is set in is as wide as the words are, or wider, which is what no ellipsis is.
    let natural = natural_width(cx, opened.1, title);
    assert!(natural <= name[2] + 0.5, "'{title}' needs {natural} points and its box is {} wide: {name:?}", name[2]);
    // The chip that says it asks is under the name, at its start, and not beside it taking the room of the words.
    assert!(chip[1] >= name[1] + name[3] - 1.0, "the chip {chip:?} stands under the name {name:?}");
    assert!((chip[0] - name[0]).abs() < 1.5, "the chip {chip:?} begins where the name {name:?} does");
}
