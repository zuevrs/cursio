//! The Board's card of a tab whose folder has no git: it says nothing of changes, a pull request or "clean" (there is no repository to
//! have any), and it has no Review and no Ship, which would open a Changes panel that cannot show anything. A tab in a repository
//! keeps them. A real window of GPUI's test platform with three tabs (a repository, a folder that was opened, a folder nobody opened),
//! opened on the Board, whose cards are read the way a script reads them (`describe`).

use super::*;
use crate::workspace::door_tests::quiet_workspace;
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

/// The tab whose pane is in `dir`.
fn tab_in(ws: &Workspace, dir: &Path, cx: &gpui_kit::App) -> usize {
    (0..ws.tabs.len())
        .find(|&ix| ws.panes[&ws.tabs[ix].focused].terminal.read(cx).cwd.as_deref() == Some(dir))
        .unwrap_or_else(|| panic!("no tab is in {}", dir.display()))
}

#[gpui_kit::test]
fn a_card_of_a_folder_with_no_git_says_no_clean_and_has_no_review_and_no_ship_and_a_repository_keeps_them(cx: &mut TestAppContext) {
    let base = std::env::temp_dir().canonicalize().unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join(format!("cursio-board-folders-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (app, notes, plain) = (dir.join("app"), dir.join("Notes"), dir.join("Downloads"));
    for folder in [&app, &notes, &plain] {
        std::fs::create_dir_all(folder).expect("a folder");
    }
    let init = std::process::Command::new("git").args(["init", "-q", "-b", "main"]).current_dir(&app).output().expect("git runs");
    assert!(init.status.success(), "{}", String::from_utf8_lossy(&init.stderr));

    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        // The scan of the window must not read the folders of the Mac the test runs on: it looks nowhere.
        ws.config.project_roots = vec![dir.join("no-such-folder").display().to_string()];
        // What the Mac the test runs on remembers of its own projects (`state.json`) is not what the test is about: nothing is yet.
        ws.projects.recents = projects::Recents::new(&[]);
        ws
    });
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.open_tab(Some(app.clone()), None, window, cx);
                // The folder that was opened is a project with no git; the other is a folder nobody opened, in no project at all.
                ws.open_folder_chosen(notes.clone(), window, cx);
                ws.open_tab(Some(plain.clone()), None, window, cx);
                // An agent runs in each (the process poll names it): a tab of a plain shell has no card on the Board (S3-12), and the
                // cards of these folders are what the test reads.
                let panes: Vec<PaneId> = ws.tabs.iter().flat_map(|tab| tab.root.leaves()).collect();
                for id in panes {
                    if let Some(pane) = ws.panes.get(&id) {
                        pane.terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
                    }
                }
                ws.open_overview_in(ViewMode::Board, window, cx);
            })
        })
        .expect("the window is open");

    cx.update(|cx| {
        let ws = workspace.read(cx);
        let (git, folder, nobody) = (tab_in(ws, &app, cx), tab_in(ws, &notes, cx), tab_in(ws, &plain, cx));
        assert_eq!((ws.card_in_repository(git), ws.card_in_repository(folder), ws.card_in_repository(nobody)), (true, false, false));
        // The card of each as a script reads it, in the tray "Ready to review" (what the card of a folder would be in, whatever put it there).
        let agents = ws.agents(cx);
        let overview = ws.overview.as_ref().expect("the Board is open");
        let card = |ix: usize| {
            let glance = ws.board_glance(ix, Column::ReviewReady, &ws.card_stand(ix, &agents), &agents, overview, cx);
            (glance.describe(Column::ReviewReady), glance.offer.acts().map(Act::label).collect::<Vec<_>>())
        };
        let (line, buttons) = card(git);
        assert_eq!(buttons, ["Review", "Ship"], "a repository has changes to look over and to ship: {line}");
        for (name, ix) in [("a folder that was opened", folder), ("a folder nobody opened", nobody)] {
            let (line, buttons) = card(ix);
            assert_eq!(buttons, ["Open"], "{name}: no dead Review or Ship: {line}");
            assert!(!line.contains("clean") && !line.contains("no PR"), "{name}: nothing is said of changes or of a pull request: {line}");
            assert_eq!(line, "Review | - | - | - | Open", "{name}");
        }
        // Where the tab really lies (an agent that did no work is Done), the cards the Board draws say it the same way.
        let text = ws.describe(cx);
        let boards: Vec<&str> = text.lines().filter(|line| line.trim_start().starts_with("board: ")).map(str::trim).collect();
        assert_eq!(boards.len(), 3, "{text}");
        // The repository (the first tab) is clean and has no pull request, as it was; the two folders say neither.
        assert_eq!(boards[0], "board: Done | main | clean | no PR | Open", "{text}");
        assert_eq!(boards[1], "board: Done | - | - | - | Open", "{text}");
        assert_eq!(boards[2], "board: Done | - | - | - | Open", "{text}");
    });
    let _ = std::fs::remove_dir_all(&dir);
}
