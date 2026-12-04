//! Keyboard navigation and focus tests for the three panels beside the panes (`Sessions`, `Files`, `Changes`).

use super::*;
use crate::disk::Change;
use crate::gitops::{Branch, File, Kind, Status};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn temp_folder(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("cursio-panel-keys-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    crate::os_fs::canonical(&path).unwrap_or(path)
}

pub(super) fn setup_changes(ws: &mut Workspace, root: &Path) {
    let mut tree = files::Tree::new(root.to_path_buf());
    let mut changes = Vec::new();
    let mut status_files = Vec::new();
    for path in ["src/a.rs", "src/b.rs", "src/c.rs"] {
        changes.push(Change {
            path: path.to_string(),
            mark: files::Mark::Modified,
            from: None,
        });
        status_files.push(File {
            path: path.to_string(),
            from: None,
            index: None,
            worktree: Some(Kind::Modified),
            conflict: None,
            untracked: false,
        });
    }
    tree.set_changes(changes.clone());
    ws.files.tree = Some(tree);
    ws.files.card.ship.read = Some(ship::Read {
        root: root.to_path_buf(),
        status: Status {
            branch: Branch {
                name: Some("main".to_string()),
                oid: Some("0123456789abcdef".to_string()),
                upstream: None,
                ahead: 0,
                behind: 0,
            },
            files: status_files,
            more: 0,
        },
        branch_changes: None,
        // A read is believed for a few seconds of the wall clock (`ship_follow`), and then git is asked again: in a folder that is no
        // repository it says there is nothing, and the list that the test walks is gone. A test that runs under load takes longer than that
        // between its window and its last part, so the read is dated ahead and is fresh for as long as the test runs.
        at: Instant::now() + std::time::Duration::from_secs(3600),
        of: changes,
        settled: Vec::new(),
    });
    ws.files.card.ship.reading = None;
}

#[gpui_kit::test]
fn panel_keys_open_and_focus_sessions_files_and_changes_walk_rows_and_escape_returns_to_pane(cx: &mut TestAppContext) {
    let dir = temp_folder("panels");
    let src = dir.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.rs"), "pub fn a() {}\n").unwrap();
    fs::write(src.join("b.rs"), "pub fn b() {}\n").unwrap();
    fs::write(dir.join("README.md"), "# readme\n").unwrap();

    let (_guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |t, _| t.cwd = Some(dir.clone()));
        }
        ws.files.following = Some(dir.clone());
        setup_changes(&mut ws, &dir);
        ws.focus_current(window, cx);
        ws
    });

    // Initially panels are closed and the active pane has the keyboard.
    let (sessions_open, files_open, pane_focused) = cx
        .update_window(handle, |_, window, cx| {
            let ws = view.read(cx);
            let pane_focused = ws.panes.get(&1).unwrap().view.read(cx).focus.is_focused(window);
            (ws.files.sessions.open, ws.files.open, pane_focused)
        })
        .unwrap();
    assert!(!sessions_open && !files_open && pane_focused);

    // 1. `cmd-alt-f` (`FocusFiles`) opens the Files panel and puts the keyboard on `files-tree`.
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-f", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let (files_open, stop_name, selected_ix) = cx
        .update_window(handle, |_, window, cx| {
            let ws = view.read(cx);
            let sel = ws.files.list.as_ref().and_then(|l| l.read(cx).selected_index());
            (ws.files.open && ws.files.card.view == card::View::Files, controls::stop_here(window), sel)
        })
        .unwrap();
    assert!(files_open, "cmd-alt-f must open the Files panel");
    assert_eq!(stop_name.as_deref(), Some("files-tree"), "cmd-alt-f must focus the files tree");
    assert_eq!(selected_ix, Some(0), "initial selected row in files tree is 0");

    // `Down` walks to row 1 (`README.md`), `Right` on row 0 (`src` folder) unfolds it.
    cx.update_window(handle, |_, window, cx| {
        window.press("right", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("down", cx);
        window.render_frame(cx);
    })
    .unwrap();
    let selected_after_down = cx
        .update_window(handle, |_, _, cx| {
            view.read(cx).files.list.as_ref().and_then(|l| l.read(cx).selected_index())
        })
        .unwrap();
    assert_eq!(selected_after_down, Some(1), "Down moves selection to row 1");

    // `Esc` returns keyboard focus to the active pane.
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    let pane_focused_after_esc = cx
        .update_window(handle, |_, window, cx| {
            view.read(cx).panes.get(&1).unwrap().view.read(cx).focus.is_focused(window)
        })
        .unwrap();
    assert!(pane_focused_after_esc, "Escape in Files tree must return keyboard focus to the pane");

    // 2. `cmd-alt-c` (`FocusChanges`) switches the right panel to Changes and focuses `changes-list`.
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-c", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let (is_changes, stop_name, change_pick) = cx
        .update_window(handle, |_, window, cx| {
            let ws = view.read(cx);
            (
                ws.files.open && ws.files.card.view == card::View::Changes,
                controls::stop_here(window),
                ws.files.card.change_pick,
            )
        })
        .unwrap();
    assert!(is_changes, "cmd-alt-c must switch to Changes view");
    assert_eq!(stop_name.as_deref(), Some("changes-list"), "cmd-alt-c must focus changes-list");
    assert_eq!(change_pick, 0);

    // `Down` walks to change 1, `Left` folds the changes list, `Right` unfolds it, `Esc` returns to pane.
    cx.update_window(handle, |_, window, cx| {
        window.press("down", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.change_pick), 1);

    cx.update_window(handle, |_, window, cx| {
        window.press("left", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert!(view.read_with(cx, |ws, _| ws.files.card.changes_folded));

    cx.update_window(handle, |_, window, cx| {
        window.press("right", cx);
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    let (unfolded, back_in_pane) = cx
        .update_window(handle, |_, window, cx| {
            let ws = view.read(cx);
            (
                !ws.files.card.changes_folded,
                ws.panes.get(&1).unwrap().view.read(cx).focus.is_focused(window),
            )
        })
        .unwrap();
    assert!(unfolded && back_in_pane);

    // 3. `cmd-alt-s` (`FocusSessions`) opens the sessions where the window keeps them (a card from the clock, with the tabs along the top: the panel is gone, his A1089a) and puts the
    // keyboard in their search.
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-s", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let (sessions_open, in_the_search) = cx
        .update_window(handle, |_, window, cx| {
            let ws = view.read(cx);
            (ws.sessions_shown(), ws.files.card.filter_field().is_some_and(|field| field.read(cx).focus.is_focused(window)))
        })
        .unwrap();
    assert!(sessions_open, "cmd-alt-s must open the sessions");
    assert!(in_the_search, "cmd-alt-s must put the keyboard in the search of the sessions");

    // `Esc` in the sessions returns focus to the pane.
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    let back_in_pane = cx
        .update_window(handle, |_, window, cx| {
            view.read(cx).panes.get(&1).unwrap().view.read(cx).focus.is_focused(window)
        })
        .unwrap();
    assert!(back_in_pane, "Escape in the sessions must return keyboard focus to the pane");

    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn context_menu_key_opens_right_click_menu_on_active_tab_pane_head_session_file_change_and_thread_message(cx: &mut TestAppContext) {
    let dir = temp_folder("context-menu");
    let src = dir.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.rs"), "pub fn a() {}\n").unwrap();
    fs::write(src.join("b.rs"), "pub fn b() {}\n").unwrap();
    fs::write(dir.join("README.md"), "# readme\n").unwrap();

    let (_guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |t, _| {
                t.cwd = Some(dir.clone());
            });
        }
        ws.files.following = Some(dir.clone());
        setup_changes(&mut ws, &dir);
        ws.found.clear();
        ws.files.card.set_test_earlier(
            dir.clone(),
            vec![crate::sessions::Past {
                product: crate::sessions::Product::Claude,
                id: "past-session-1".into(),
                title: "Earlier session".into(),
                cwd: dir.clone(),
                at: std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000),
                file: Some(dir.join("README.md")),
                named: false,
                archived: false,
            }],
        );
        ws.focus_current(window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |t, cx| {
            t.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello {
                        who: "Claude Code".into(),
                        cwd: dir.to_string_lossy().into_owned(),
                        ready: true,
                        session: Some("ctx-test-1".into()),
                    },
                    crate::chat::Event::User {
                        text: "hello from keyboard".into(),
                        queued: false,
                        files: Vec::new(),
                    },
                    crate::chat::Event::Said {
                        text: "Here is the answer.".into(),
                        fresh: false,
                    },
                    crate::chat::Event::Done {
                        how: crate::chat::How::Fine,
                        words: String::new(),
                        secs: 1,
                    },
                ],
                cx,
            );
        });
    });
    cx.executor().run_until_parked();

    // 1. Active tab (`tab-0`): `shift-f10` opens `tab-menu`, positioned at `(x, y + h)` when mouse is at `(0, 0)`, and `escape` restores focus to `tab-0`.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        let focus = view.read(cx).card_stop_handle("tab-0", cx);
        window.focus(&focus, cx);
        window.render_frame(cx);
        assert_eq!(controls::stop_here(window).as_deref(), Some("tab-0"));
        window.press("shift-f10", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let ws = view.read(cx);
        let menu = ws.sidebar.menu.as_ref().expect("shift-f10 on tab-0 must open tab_menu");
        let (tx, ty, _, th, ..) = probe::drawn_of("tab-0").expect("tab-0 drawn");
        assert!((menu.at.0 - tx).abs() < 1.0 && (menu.at.1 - (ty + th)).abs() < 1.0, "menu at left edge under tab-0: {:?} vs ({tx}, {})", menu.at, ty + th);
        assert!(probe::drawn_of("tab-menu-rename").is_some(), "tab menu items drawn");
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).sidebar.menu.is_none(), "Esc closes tab menu");
        assert_eq!(controls::stop_here(window).as_deref(), Some("tab-0"), "Esc restores focus to tab-0");
    })
    .unwrap();

    // 2. Pane's head (`pane-head-1`): `shift-f10` opens `pane_menu` and `escape` restores focus to `pane-head-1`.
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).card_stop_handle("pane-head-1", cx);
        window.focus(&focus, cx);
        window.render_frame(cx);
        assert_eq!(controls::stop_here(window).as_deref(), Some("pane-head-1"));
        window.press("shift-f10", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).pane_menu.is_some(), "shift-f10 on pane-head-1 must open pane_menu");
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).pane_menu.is_none(), "Esc closes pane menu");
        assert_eq!(controls::stop_here(window).as_deref(), Some("pane-head-1"), "Esc restores focus to pane-head-1");
    })
    .unwrap();

    // 3. Session row in the sessions (`sessions-list`): `cmd-alt-s` opens them with the keyboard in the search, a Down from there goes to the rows (`focus_session_rows`), `shift-f10` opens
    // `session-menu`, and `escape` returns focus to `sessions-list`.
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-s", cx);
        window.render_frame(cx);
        view.update(cx, |ws, cx| ws.focus_session_rows(window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.set_test_earlier(
                dir.clone(),
                vec![crate::sessions::Past {
                    product: crate::sessions::Product::Claude,
                    id: "past-session-1".into(),
                    title: "Earlier session".into(),
                    cwd: dir.clone(),
                    at: std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000),
                    file: Some(dir.join("README.md")),
                    named: false,
                    archived: false,
                }],
            );
            cx.notify();
        });
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(controls::stop_here(window).as_deref(), Some("sessions-list"));
        if !view.read(cx).agents(cx).is_empty() {
            window.press("down", cx);
            window.render_frame(cx);
        }
        window.press("shift-f10", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).files.card.has_menu(), "shift-f10 on sessions-list must open session menu");
        assert!(probe::drawn_of("session-menu-resume").is_some() || probe::drawn_of("session-menu-rename").is_some(), "session menu rows drawn");
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!view.read(cx).files.card.has_menu(), "Esc closes session menu");
        assert_eq!(controls::stop_here(window).as_deref(), Some("sessions-list"), "Esc restores focus to sessions-list");
    })
    .unwrap();

    // 4. File in Files (`files-tree`): `cmd-alt-f` focuses `files-tree`, `shift-f10` opens `files_menu`, and `escape` returns focus to `files-tree`.
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-f", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(controls::stop_here(window).as_deref(), Some("files-tree"));
        window.press("shift-f10", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).files_menu.is_some(), "shift-f10 on files-tree must open files_menu");
        assert!(probe::drawn_of("files-menu-mention").is_some(), "files menu rows drawn");
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).files_menu.is_none(), "Esc closes files menu");
        assert_eq!(controls::stop_here(window).as_deref(), Some("files-tree"), "Esc restores focus to files-tree");
    })
    .unwrap();

    // 5. File in Changes (`changes-list`): `cmd-alt-c` focuses `changes-list`, `shift-f10` opens `files_menu`, and `escape` returns focus to `changes-list`.
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-c", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(controls::stop_here(window).as_deref(), Some("changes-list"));
        window.press("shift-f10", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).files_menu.is_some(), "shift-f10 on changes-list must open files_menu");
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).files_menu.is_none(), "Esc closes changes files menu");
        assert_eq!(controls::stop_here(window).as_deref(), Some("changes-list"), "Esc restores focus to changes-list");
    })
    .unwrap();

    // 6. Message in a Thread (`msg-row-0`): focus `msg-row-0`, `shift-f10` opens `msg-menu`, and `escape` restores focus to `msg-row-0`.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.files.sessions.open = false;
            ws.files.open = false;
            cx.notify();
        });
        window.render_frame(cx);
        window.render_frame(cx);
        let chat = view.read(cx).panes.get(&1).and_then(|p| p.chat.clone()).expect("pane 1 has chat view");
        let focus = chat.read(cx).stop_handle("msg-row-0", cx);
        window.focus(&focus, cx);
        window.render_frame(cx);
        assert_eq!(controls::stop_here(window).as_deref(), Some("msg-row-0"));
        window.press("shift-f10", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(probe::drawn_of("msg-menu-copy-0").is_some(), "shift-f10 on msg-row-0 must open msg-menu with copy action");
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(controls::stop_here(window).as_deref(), Some("msg-row-0"), "Esc closes msg-menu and restores focus to msg-row-0");
    })
    .unwrap();

    let _ = fs::remove_dir_all(&dir);
}
