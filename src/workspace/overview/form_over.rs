//! A question that comes up over the overview and goes (the question of an Archive Task from a card of the Board, the bar's button, the
//! command): the Board stays under it as it was, the question has the keyboard and Escape puts away only the question, and the Board has
//! the keyboard again at once. The Board's blue button no longer asks anything: it opens a new Thread, whose chip says where the work runs.
//! A real window of GPUI's test platform, the real keys and clicks, and tabs that are agents that have said nothing yet (the process poll
//! names one: the workspace has nothing behind it that could start a program). A plain shell has no card on the Board since S3-12, so the
//! tabs of these windows are not shells.

use super::*;
use crate::testkit::wire::pane_info_for_test;
use crate::workspace::popover_kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn agent(id: u32) -> PaneInfo {
    PaneInfo {
        pid: id + 100,
        process: "claude".to_string(),
        cwd: Some("/tmp/project".to_string()),
        ..pane_info_for_test(id)
    }
}

/// A window with a tab for each of `agents` agents that have said nothing yet, the first in front.
fn window_of(cx: &mut TestAppContext, agents: u32) -> Opened {
    popover_kit::window(cx, move |window, cx| {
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
        for n in 1..=agents {
            let id = ws.attach_pane(&agent(n), window, cx);
            ws.session.unregister(id);
            let tab = ws.next_tab;
            ws.next_tab += 1;
            ws.tabs.push(Tab { id: tab, root: Node::Leaf(id), focused: id, name: Some(format!("agent {n}")), kept_with: None, pinned: false, zoomed: None });
        }
        ws.active = 0;
        ws
    })
}

/// What the window stands as, read between two frames.
#[derive(Debug, PartialEq)]
struct Seen {
    /// An overview is open.
    overview: bool,
    /// The question of a task is up.
    form: bool,
    /// The card the keys are on, while an overview is open.
    cursor: Option<usize>,
    /// The keys have moved the cursor, which is what makes its card the one that is open.
    keyed: bool,
    /// The keyboard is the overview's.
    keyboard: bool,
    /// The tab in front, and how many tabs there are.
    active: usize,
    tabs: usize,
}

fn seen(cx: &mut TestAppContext, (_, handle, workspace): &Opened) -> Seen {
    handle
        .update(cx, |_, window, cx| {
            let ws = workspace.read(cx);
            let overview = ws.overview.as_ref();
            Seen {
                overview: overview.is_some(),
                form: ws.task.is_some(),
                cursor: overview.map(|overview| overview.cursor),
                keyed: overview.is_some_and(|overview| overview.inbox.keyed.get()),
                keyboard: overview.is_some_and(|overview| overview.focus.is_focused(window)),
                active: ws.active,
                tabs: ws.tabs.len(),
            }
        })
        .expect("the window is open")
}

/// The Board, opened as its door does, with the keys on this card.
fn board_on(cx: &mut TestAppContext, opened: &Opened, card: usize) {
    let (_, handle, workspace) = opened;
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.open_overview(window, cx);
                if let Some(overview) = ws.overview.as_mut() {
                    overview.cursor = card;
                    overview.inbox.keyed.set(true);
                }
            })
        })
        .expect("the window is open");
    // The frames that settle the Board (what it is laid in) are drawn before anything is pressed.
    popover_kit::spots(cx, *handle, "overview-");
}

/// A key, as the keyboard sends it to what has it.
fn press(cx: &mut TestAppContext, (_, handle, _): &Opened, key: &str) {
    cx.update_window(*handle, |_, window, cx| window.press(key, cx)).expect("the window is open");
}

/// A click on the control of this name, as the mouse makes it.
fn click(cx: &mut TestAppContext, (_, handle, _): &Opened, prefix: &str, name: &str) {
    popover_kit::click(cx, *handle, prefix, name);
}

/// Frames are drawn, as they are while a person looks: before each the overview asks whether the person has moved on.
fn frames(cx: &mut TestAppContext, (_, handle, _): &Opened) {
    cx.update_window(*handle, |_, window, cx| {
        for _ in 0..4 {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
}

/// Every pane of the window is in `found`, as the panes of a tab are that was opened in a folder that git, or only a person, made a project:
/// the blue button of the Board is the same in a repository and in anything else.
fn put_in(cx: &mut TestAppContext, (_, handle, workspace): &Opened, found: Option<crate::projects::Found>) {
    handle
        .update(cx, |_, _, cx| {
            workspace.update(cx, |ws, cx| {
                for pane in ws.panes.values_mut() {
                    pane.project = found.clone();
                }
                cx.notify();
            })
        })
        .expect("the window is open");
}

/// The panes of the window are in a git repository.
fn in_a_repository(cx: &mut TestAppContext, opened: &Opened) {
    put_in(cx, opened, Some(crate::projects::Found::new(std::path::PathBuf::from("/tmp/project"), Some("main".to_string()))));
}

/// What the dump of the window says the blue button of the Board's header is called.
fn button_word(cx: &mut TestAppContext, (_, handle, workspace): &Opened) -> String {
    handle
        .update(cx, |_, _, cx| {
            let dump = workspace.read(cx).describe(cx);
            dump.lines().find_map(|line| line.strip_prefix("overview new: ")).unwrap_or("no word in the dump").to_string()
        })
        .expect("the window is open")
}

/// The names of the controls that a frame drew, of those that start with `prefix`.
fn drawn(cx: &mut TestAppContext, (_, handle, _): &Opened, prefix: &str) -> Vec<String> {
    popover_kit::drawn(cx, *handle, prefix)
}

/// The Board with the keys on its second card, and the question of an Archive Task over it, as a card's button makes it once git has looked.
fn form_over_board(cx: &mut TestAppContext) -> Opened {
    let opened = window_of(cx, 3);
    in_a_repository(cx, &opened);
    board_on(cx, &opened, 1);
    let before = seen(cx, &opened);
    assert!(before.overview && !before.form && before.cursor == Some(1), "the Board is up with the keys on the second card: {before:?}");
    let (_, handle, workspace) = &opened;
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.put_up_an_archive_question(window, cx))).expect("the window is open");
    frames(cx, &opened);
    opened
}

#[gpui_kit::test]
fn the_question_of_an_archive_puts_itself_over_the_board_and_the_board_stays_as_it_was(cx: &mut TestAppContext) {
    let opened = form_over_board(cx);
    let over = seen(cx, &opened);
    assert!(over.form, "the question of an archive is up: {over:?}");
    assert!(over.overview, "the Board is not put away by it: {over:?}");
    assert_eq!((over.cursor, over.active, over.tabs), (Some(1), 0, 3), "the keys are on the card they were on, and nothing else moved: {over:?}");
    // What the person sees: the question, and the Board under it.
    let form = drawn(cx, &opened, "task-");
    assert!(form.iter().any(|name| name == "task-archive-confirm"), "the button of the question is drawn: {form:?}");
    let board = drawn(cx, &opened, "overview-");
    assert!(board.iter().any(|name| name == "overview-card-1"), "the cards of the Board are drawn under it: {board:?}");
}

#[gpui_kit::test]
fn escape_puts_away_only_the_question_and_the_keys_of_the_board_work_again_at_once(cx: &mut TestAppContext) {
    let opened = form_over_board(cx);
    press(cx, &opened, "escape");
    let after = seen(cx, &opened);
    assert!(!after.form, "Escape put the question away: {after:?}");
    assert!(after.overview, "and only the question, not the Board: {after:?}");
    assert!(after.keyboard, "the keyboard is the Board's again: {after:?}");
    assert_eq!((after.cursor, after.active, after.tabs), (Some(1), 0, 3), "the Board is as it was: {after:?}");
    assert!(drawn(cx, &opened, "overview-").iter().any(|name| name == "overview-card-1"), "its cards are drawn");
    assert!(drawn(cx, &opened, "task-").is_empty(), "and the question is gone from the window");
    // An arrow moves the keys on the Board, with no click in between.
    press(cx, &opened, "down");
    let moved = seen(cx, &opened);
    assert!(moved.overview, "{moved:?}");
    assert_ne!(moved.cursor, Some(1), "an arrow key moves the card the keys are on: {moved:?}");
    // And the Board still has Escape for itself: with no form over it, it goes.
    press(cx, &opened, "escape");
    assert!(!seen(cx, &opened).overview, "Escape on the Board puts the Board away");
}

#[gpui_kit::test]
fn a_question_put_away_over_no_overview_gives_the_keyboard_to_the_pane_in_front_as_it_always_did(cx: &mut TestAppContext) {
    let opened = window_of(cx, 2);
    let (_, handle, workspace) = &opened;
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.put_up_an_archive_question(window, cx))).expect("the window is open");
    frames(cx, &opened);
    assert!(seen(cx, &opened).form);
    press(cx, &opened, "escape");
    let gone = seen(cx, &opened);
    assert!(!gone.form && !gone.overview && !gone.keyboard, "{gone:?}");
    let pane_has_it = handle
        .update(cx, |_, window, cx| {
            workspace.read(cx).focused_pane().is_some_and(|pane| pane.focus_handle(cx).is_focused(window))
        })
        .expect("the window is open");
    assert!(pane_has_it, "the keyboard is in the pane in front");
}

#[gpui_kit::test]
fn the_blue_button_is_new_thread_in_every_place_and_new_terminal_where_a_new_tab_is_one(cx: &mut TestAppContext) {
    // The tabs of this window are in /tmp/project, which no project was found for.
    let opened = window_of(cx, 3);
    board_on(cx, &opened, 1);
    assert_eq!(button_word(cx, &opened), "New Thread", "no project: the button makes a new tab, a Thread");
    // The folder is a project that a person opened, with no git in it: the same.
    put_in(cx, &opened, Some(crate::projects::Found { root: "/tmp/project".into(), branch: None, kind: crate::projects::Kind::Folder, copy: None }));
    frames(cx, &opened);
    assert_eq!(button_word(cx, &opened), "New Thread", "a folder that is no repository: {}", button_word(cx, &opened));
    // A repository: the same word. The Board has no button of its own for a Task any more: where the work of a new Thread runs is the chip of its field.
    in_a_repository(cx, &opened);
    frames(cx, &opened);
    assert_eq!(button_word(cx, &opened), "New Thread", "a repository");
    // A window of another computer has no folder here to make a Task from, whatever its tabs are in: the button makes a new tab there.
    let (_, handle, workspace) = &opened;
    handle.update(cx, |_, _, cx| workspace.update(cx, |ws, _| ws.machine = Some("devbox".to_string()))).expect("the window is open");
    frames(cx, &opened);
    assert_eq!(button_word(cx, &opened), "New Thread", "another computer");
    // Where the settings say that a new tab is a Terminal the button says that, for it opens one.
    handle
        .update(cx, |_, _, cx| {
            workspace.update(cx, |ws, cx| {
                ws.config.new_tab = Some(crate::config::NewTabOpens::Terminal);
                cx.notify();
            })
        })
        .expect("the window is open");
    frames(cx, &opened);
    assert_eq!(button_word(cx, &opened), "New Terminal", "a new tab that is a Terminal");
}

#[gpui_kit::test]
fn in_a_folder_that_is_no_repository_the_blue_button_opens_a_new_tab_as_the_key_does_and_no_form(cx: &mut TestAppContext) {
    let opened = window_of(cx, 3);
    board_on(cx, &opened, 1);
    assert_eq!(button_word(cx, &opened), "New Thread");
    click(cx, &opened, "overview-", "overview-new-task");
    frames(cx, &opened);
    let after = seen(cx, &opened);
    assert!(!after.form, "no form of a Task comes up over a folder that has no git: {after:?}");
    assert_eq!((after.tabs, after.active), (4, 3), "a new tab opened and is in front, as the New Tab key makes it: {after:?}");
    assert!(!after.overview, "the Board goes by itself when the tab in front is another, as it does for the key: {after:?}");
}

#[gpui_kit::test]
fn in_a_repository_the_blue_button_opens_a_new_tab_as_the_key_does_and_no_form(cx: &mut TestAppContext) {
    let opened = window_of(cx, 3);
    in_a_repository(cx, &opened);
    board_on(cx, &opened, 1);
    assert_eq!(button_word(cx, &opened), "New Thread");
    click(cx, &opened, "overview-", "overview-new-task");
    frames(cx, &opened);
    let after = seen(cx, &opened);
    assert!(!after.form, "no form comes up over the Board: the Thread that opened has the chip for a worktree: {after:?}");
    assert_eq!((after.tabs, after.active), (4, 3), "a new tab opened and is in front, as the New Tab key makes it: {after:?}");
    assert!(!after.overview, "the Board goes by itself when the tab in front is another, as it does for the key: {after:?}");
}
