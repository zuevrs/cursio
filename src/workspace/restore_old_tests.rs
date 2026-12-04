//! The window side of a restore from a layout of another build or of another day: the panels of every shape that `state.json` had
//! (`config::restore_state_tests::HISTORY`), and a layout whose folders, project, Worktree and agent are gone since it was written. The
//! window comes back with its tabs, and what is missing is said in the pane that has the loss and is never a panic or a bare window. The
//! windows are GPUI's test platform and the session is closed: nothing is spawned, so this runs where the pty tests do not.

use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use gpui_kit::TestAppContext;

/// What `docks_saved` makes of each layout of the last weeks: `(the sessions are open, (the panel at the right is open, its width))`. The sessions are shut at every start whatever the layout
/// says (his A1089a: they are plain rows of the list now, and the card of the strip is for the moment it is asked for), so the first of the pair is false for every layout, also for one that
/// left them open; the key and the width that the panel at the left had are read and let go. The panel at the right opens as the person had left it, and layouts that say nothing of the
/// panels have both shut. A width of the panel at the right is a width in points (`Made::Points`): the share of the room is what a layout of this build keeps, and the first frame turns
/// the old width into one.
#[test]
fn the_panels_of_every_older_layout_open_as_they_were_left() {
    for (commit, text) in crate::testkit::config::restore_state_tests::HISTORY {
        let state: State = serde_json::from_str(text).unwrap_or_else(|error| panic!("{commit}: {error}"));
        let (sessions, files) = files_panel::docks_saved(&state);
        let said = (sessions.open, (files.open, files.width));
        let points = |width: f32| Some(files_panel::Made::Points(width));
        let left = match *commit {
            // One card with three views: the files at the right.
            "f67faee5" => (false, (true, points(340.0))),
            "c3e730be" => (false, (true, points(300.0))),
            // The same card, which showed the sessions: it is no panel at the right, the width it had is let go, and the sessions are shut like at every start.
            "9019b275" => (false, (false, None)),
            // The sessions got their own panel once, the files and the changes kept theirs: what the layout said of the sessions is read and let go.
            "8b049152" => (false, (true, points(320.0))),
            "21e5b05d" => (false, (true, None)),
            "ae3cb676" => (false, (true, points(380.0))),
            _ => (false, (false, None)),
        };
        assert_eq!(said, left, "{commit}");
    }
}

/// A layout written by a build of another day whose world has changed since: the folder of a pane is gone, the folder of the project
/// that a tab is kept with is gone, a Worktree has been removed, and the agent of a pane is one that this build has never heard of and
/// that is not on the machine. All of it was said in words that this build reads (`SavedAgent.product` is the word of an agent, which
/// a build that does not know it reads as none).
fn the_world_has_changed() -> (State, PathBuf) {
    let gone = std::env::temp_dir().join(format!("cursio-restore-gone-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&gone);
    let at = |path: &str| gone.join(path).to_string_lossy().into_owned();
    let text = serde_json::json!({
        "server_id": 4_000_000_007_u64,
        "active": 1,
        "tabs": [
            {
                "root": { "leaf": { "pane": 1, "cwd": at("project/src") } },
                "focused": 1, "name": "project", "pinned": at("project")
            },
            {
                "root": {
                    "split": {
                        "axis": "columns", "ratio": 0.5,
                        "first": { "leaf": { "pane": 2, "cwd": at("project-worktrees/fix") } },
                        "second": { "leaf": { "pane": 3, "cwd": null } }
                    }
                },
                "focused": 2, "name": "worktree", "pinned": at("project-worktrees/fix"),
                "agents": { "2": { "product": "quasar", "agent": "quasar-agent-nowhere", "session": "s-9", "chat": false, "seen_at": 5 } }
            }
        ],
        "projects": [at("project")]
    })
    .to_string();
    (serde_json::from_str(&text).expect("a layout this build reads"), gone)
}

#[gpui_kit::test]
fn a_layout_whose_folders_project_worktree_and_agent_are_gone_comes_back_as_its_tabs_and_says_what_is_missing(cx: &mut TestAppContext) {
    let (state, gone) = the_world_has_changed();
    assert_eq!(state.tabs[1].agents[&2].product, None, "an agent that no build of ours knows reads as no product");
    let (_guard, _handle, ws) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    cx.update(|cx| {
        let ws = ws.read(cx);
        // Both tabs, each with its panes, and the tab that was in front is in front.
        assert_eq!(ws.tabs.len(), 2);
        assert_eq!(ws.tabs.iter().map(|tab| tab.root.leaves().len()).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(ws.tabs[ws.active].name.as_deref(), Some("worktree"));
        // The tab is still kept with the project whose folder is gone: the folder is the project's name and not a thing to read.
        assert_eq!(ws.tabs[0].kept_with.as_deref(), Some(gone.join("project").as_path()));
        assert_eq!(ws.tabs[1].kept_with.as_deref(), Some(gone.join("project-worktrees/fix").as_path()));
        // The pane whose agent is gone is a shell that says so, and does not start a program that is not there or a blank session.
        let leaves = ws.tabs[1].root.leaves();
        let terminal = ws.panes[&leaves[0]].terminal.read(cx);
        assert_eq!(terminal.initial_command(), None);
        // The note is wrapped where the screen ends, so its first words are looked for and not the whole of it.
        let note = super::carry_on::missing_command_note("quasar-agent-nowhere", "quasar-agent-nowhere");
        let first_words = note.split(" \u{2014} ").next().unwrap();
        assert!(terminal.screen_text().contains(first_words), "the screen says: {}", terminal.screen_text());
        // The pane beside it has nothing to say: it is a shell.
        assert_eq!(ws.panes[&leaves[1]].terminal.read(cx).initial_command(), None);
    });
    // The restore does not make the folders that are gone, and the window does not make them either.
    assert!(!gone.exists());
}
