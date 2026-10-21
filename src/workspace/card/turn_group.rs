//! The group `Changed in the last turn` of the Changes side. A Thread keeps a checkpoint at the start and at the end of each turn
//! (`checkpoint`), and the files that a turn changed are the difference of the two (`chat_checkpoint::changed_files`). Here is which
//! turn that is, when it is read, and how the list is cut into sections with it: the files of the turn that are still to stage come
//! out of Changes and Untracked and stand first after what is in conflict.
//!
//! Only a Thread has such a turn. A Terminal agent keeps no checkpoints unless it is asked to, a computer that is not this one keeps
//! them over there (the same reason that undo is local only), and a Thread that has none, or whose last turn changed nothing, has
//! none: for all of these the list has no group and no empty heading.

use super::*;
use crate::chat_checkpoint::{self, Turn};
use crate::workspace::ship::{Group, Row};
use std::collections::HashSet;

/// A stretch of the list under one heading: a group of git, or the files that the last turn of a Thread changed, which are taken out
/// of the groups that are not staged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Section {
    Group(Group),
    /// What the last turn of the Thread changed and is not yet in the next commit.
    Turn,
}

/// Whether `path`, a row of the list, is one of the files of the turn. A folder that git lists as one row (it is all new) is one when any
/// file of the turn is in it.
fn in_turn(path: &str, files: &HashSet<&str>, all: &[String]) -> bool {
    files.contains(path) || (path.ends_with('/') && all.iter().any(|file| file.starts_with(path)))
}

/// The list as it is drawn: the sections in their order, each with the places in `rows` of its files. The rows keep their own group,
/// because what ticking, discarding or opening a file does belongs to the group of the row and not to where the list stands it. A
/// file of the turn is in the section of the turn when it is changed and not staged, or new; one that is in conflict, or staged
/// (it is in the next commit already, and `Staged` says so), stays in its group, and a file that is staged in part has its unstaged part
/// in the section of the turn. With no turn the sections are the groups.
pub(in crate::workspace) fn sections(rows: &[Row], turn: &[String]) -> Vec<(Section, Vec<usize>)> {
    let named: HashSet<&str> = turn.iter().map(String::as_str).collect();
    let of_turn = |row: &Row| matches!(row.group, Group::Changes | Group::Untracked) && row.file.conflict.is_none() && in_turn(&row.file.path, &named, turn);
    let order = [Section::Group(Group::Conflicts), Section::Turn, Section::Group(Group::Staged), Section::Group(Group::Changes), Section::Group(Group::Untracked)];
    order
        .into_iter()
        .filter_map(|section| {
            let here: Vec<usize> = rows
                .iter()
                .enumerate()
                .filter(|(_, row)| match section {
                    Section::Turn => of_turn(row),
                    Section::Group(group) => row.group == group && !of_turn(row),
                })
                .map(|(place, _)| place)
                .collect();
            (!here.is_empty()).then_some((section, here))
        })
        .collect()
}

/// The files that `Stage all` puts in the next commit when the section of the turn has the button: the files shown in that section
/// (their unstaged part), and none of the files in conflict, in `Staged` or in `Other changes`. `None` when the section of the turn is
/// not shown, so `Stage all` sits on the changed or the new files and stages all of them as before.
pub(in crate::workspace) fn stage_paths(rows: &[Row], turn: &[String]) -> Option<Vec<String>> {
    sections(rows, turn)
        .into_iter()
        .find_map(|(section, places)| (section == Section::Turn).then(|| places.into_iter().flat_map(|place| rows[place].file.here()).collect()))
}

/// What the group knows: the turn that its files were read for, and the read that goes on.
#[derive(Default)]
pub(in crate::workspace) struct TurnGroup {
    /// The turn that `paths` are of, and what it changed by path from the top of the project.
    of: Option<(Turn, Vec<String>)>,
    /// The turn that is being read now, and the read.
    reading: Option<(Turn, Task<()>)>,
    /// The Thread that ended a turn that changed files last, and that turn: what the group is of when the pane in front has none.
    last: Option<(PaneId, Turn)>,
    /// The last turn that each Thread was seen to have, so that a Thread that goes on saying words is not the one that ended last.
    seen: HashMap<PaneId, Turn>,
}

/// Whether a turn is in the project that is shown: the Thread may have been begun in a folder inside it, or in the folder that it is in.
fn in_project(turn: &Turn, root: &Path) -> bool {
    turn.root.starts_with(root) || root.starts_with(&turn.root)
}

impl Workspace {
    /// The conversation in a pane changed: when it ended a turn that changed files, this Thread is the one that ended one last.
    pub(in crate::workspace) fn turn_noted(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let kept = self.panes.get(&pane).and_then(|held| chat_checkpoint::last_kept(&held.terminal.read(cx).chat()?.items)).map(|(_, turn)| turn);
        let group = &mut self.files.card.turn;
        let Some(turn) = kept else { return };
        if group.seen.get(&pane) == Some(&turn) {
            return;
        }
        group.seen.retain(|id, _| self.panes.contains_key(id));
        group.seen.insert(pane, turn.clone());
        group.last = Some((pane, turn));
    }

    /// The turn that the group is of now: the last kept turn of the Thread in front, when it is in the project that is shown; else that of
    /// the Thread that ended a turn last, when it is in it. Nothing for a window that is on another computer: its checkpoints are over
    /// there and this computer's git would read other files.
    fn turn_wanted(&self, root: &Path, cx: &gpui_kit::App) -> Option<Turn> {
        if self.machine.is_some() {
            return None;
        }
        let kept = |pane: PaneId| {
            let log = self.panes.get(&pane)?.terminal.read(cx).chat()?;
            let (_, turn) = chat_checkpoint::last_kept(&log.items)?;
            in_project(&turn, root).then_some(turn)
        };
        let front = self.tabs.get(self.active).map(|tab| tab.focused);
        front.and_then(kept).or_else(|| self.files.card.turn.last.as_ref().and_then(|(pane, _)| kept(*pane)))
    }

    /// Keeps the group on the turn that it is of now: the files of a turn are read when it is another one (a turn ended, or another
    /// Thread is in front), out of the way of the window, and let go of when there is no turn. Called with every frame of the panel; it
    /// does something only when something is different.
    pub(in crate::workspace) fn turn_follow(&mut self, root: &Path, cx: &mut Context<Self>) {
        let wanted = self.turn_wanted(root, cx);
        let group = &mut self.files.card.turn;
        let Some(turn) = wanted else {
            let (was_read, was_reading) = (group.of.take().is_some(), group.reading.take().is_some());
            if was_read || was_reading {
                cx.notify();
            }
            return;
        };
        if group.of.as_ref().is_some_and(|(of, _)| *of == turn) || group.reading.as_ref().is_some_and(|(reading, _)| *reading == turn) {
            return;
        }
        let asked = turn.clone();
        let task = cx.spawn(async move |this, cx| {
            let to_read = asked.clone();
            let read = cx.background_executor().spawn(async move { chat_checkpoint::changed_files(&to_read) }).await;
            let _ = this.update(cx, |this, cx| {
                let group = &mut this.files.card.turn;
                // Another turn was asked for while this one was read: its answer is the one that counts.
                if group.reading.as_ref().is_none_or(|(reading, _)| *reading != asked) {
                    return;
                }
                group.reading = None;
                let paths = read.unwrap_or_else(|why| {
                    log::info!("the files of the last turn are not shown as a group: {why}");
                    Vec::new()
                });
                group.of = Some((asked, paths));
                cx.notify();
            });
        });
        group.reading = Some((turn, task));
    }

    /// What the last turn of the Thread changed, for the project at `root`: nothing when there is no such turn, or it is of another
    /// project than the one that is shown.
    pub(in crate::workspace) fn turn_paths(&self, root: &Path) -> &[String] {
        match &self.files.card.turn.of {
            Some((turn, paths)) if self.machine.is_none() && in_project(turn, root) => paths,
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checkpoint;
    use crate::gitops::{File, Kind};

    fn row(group: Group, path: &str) -> Row {
        let mut file = File { path: path.into(), ..File::default() };
        match group {
            Group::Conflicts => file.conflict = Some(crate::gitops::Conflict::BothModified),
            Group::Staged => file.index = Some(Kind::Modified),
            Group::Changes => file.worktree = Some(Kind::Modified),
            Group::Untracked => file.untracked = true,
        }
        Row { group, file, settled: false }
    }

    fn told(rows: &[Row], turn: &[&str]) -> Vec<String> {
        let turn: Vec<String> = turn.iter().map(|path| path.to_string()).collect();
        sections(rows, &turn)
            .into_iter()
            .map(|(section, places)| {
                let name = match section {
                    Section::Turn => "turn".to_string(),
                    Section::Group(group) => group.slug().to_string(),
                };
                format!("{name}: {}", places.iter().map(|place| rows[*place].file.path.as_str()).collect::<Vec<_>>().join(" "))
            })
            .collect()
    }

    #[test]
    fn with_no_turn_the_sections_are_the_groups_in_the_order_of_git() {
        let rows = [row(Group::Conflicts, "c.rs"), row(Group::Staged, "s.rs"), row(Group::Changes, "a.rs"), row(Group::Changes, "b.rs"), row(Group::Untracked, "n.rs")];
        assert_eq!(told(&rows, &[]), ["conflicts: c.rs", "staged: s.rs", "changes: a.rs b.rs", "untracked: n.rs"]);
        // A turn whose files are not in the list is no section, and no empty heading either.
        assert_eq!(told(&rows, &["gone.rs"]), told(&rows, &[]));
        assert!(sections(&[], &["a.rs".to_string()]).is_empty());
    }

    #[test]
    fn the_files_of_the_turn_that_are_not_staged_stand_first_after_the_conflicts_and_are_not_repeated_under_the_others() {
        let rows = [
            row(Group::Conflicts, "c.rs"),
            row(Group::Staged, "s.rs"),
            row(Group::Changes, "a.rs"),
            row(Group::Changes, "b.rs"),
            row(Group::Untracked, "n.rs"),
            row(Group::Untracked, "m.rs"),
        ];
        assert_eq!(
            told(&rows, &["b.rs", "n.rs"]),
            ["conflicts: c.rs", "turn: b.rs n.rs", "staged: s.rs", "changes: a.rs", "untracked: m.rs"],
            "a changed and a new file of the turn are in its section, in the order of the list, and nowhere else"
        );
        // Everything that is not staged was done by the turn: the other groups have nothing left, and so no heading.
        assert_eq!(told(&rows, &["a.rs", "b.rs", "n.rs", "m.rs"]), ["conflicts: c.rs", "turn: a.rs b.rs n.rs m.rs", "staged: s.rs"]);
    }

    #[test]
    fn a_staged_file_and_a_file_in_conflict_stay_in_their_groups_and_a_file_staged_in_part_has_its_other_part_in_the_turn() {
        let rows = [row(Group::Conflicts, "c.rs"), row(Group::Staged, "s.rs"), row(Group::Staged, "p.rs"), row(Group::Changes, "p.rs")];
        assert_eq!(
            told(&rows, &["c.rs", "s.rs", "p.rs"]),
            ["conflicts: c.rs", "turn: p.rs", "staged: s.rs p.rs"],
            "the staged part of p.rs is in the next commit already; what is still to stage of it is the turn's"
        );
    }

    #[test]
    fn a_folder_that_git_lists_as_one_row_is_in_the_turn_when_a_file_of_the_turn_is_in_it() {
        let rows = [row(Group::Untracked, "docs/"), row(Group::Untracked, "data/"), row(Group::Untracked, "docs.txt")];
        assert_eq!(told(&rows, &["docs/guide.md"]), ["turn: docs/", "untracked: data/ docs.txt"]);
        assert_eq!(told(&rows, &["docs.txt"]), ["turn: docs.txt", "untracked: docs/ data/"], "a file whose name begins as the folder's is not in it");
    }

    #[test]
    fn stage_all_of_the_turn_names_the_unstaged_files_of_the_turn_and_neither_the_other_changes_nor_what_is_staged_or_in_conflict() {
        let rows = [
            row(Group::Conflicts, "conflict.rs"),
            row(Group::Staged, "staged.rs"),
            row(Group::Staged, "partly.rs"),
            row(Group::Changes, "other.rs"),
            row(Group::Changes, "turn.rs"),
            row(Group::Changes, "partly.rs"),
            row(Group::Untracked, "new_turn.rs"),
            row(Group::Untracked, "new_other.rs"),
        ];
        let turn: Vec<String> = ["conflict.rs", "staged.rs", "partly.rs", "turn.rs", "new_turn.rs"]
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(
            stage_paths(&rows, &turn),
            Some(vec!["turn.rs".to_string(), "partly.rs".to_string(), "new_turn.rs".to_string()]),
            "the turn's unstaged and new files (including the unstaged part of partly.rs) go; conflict.rs, staged.rs and other changes do not"
        );
        // When every file of the turn is already staged or in conflict, the section of the turn is not shown and `Stage all` is not its.
        let settled_turn: Vec<String> = ["conflict.rs", "staged.rs"].into_iter().map(String::from).collect();
        assert_eq!(stage_paths(&rows, &settled_turn), None);
        assert_eq!(stage_paths(&rows, &[]), None);
    }

    // ---- the window: a Thread that ends a turn, and the list that follows it ----------------------------------------------

    use crate::chat::{Event, How};
    use crate::disk::Change;
    use crate::gitops::{Branch, Status};
    use crate::workspace::door_tests::{quiet_workspace, tab_of};
    use crate::workspace::popover_kit::{click, spots, window};
    use gpui_kit::TestAppContext;

    /// A git project in which a stand-in turn, kept by the checkpoints as a Thread's engine keeps it, edited `b.rs` and made `n.rs`, and
    /// the person had edited `a.rs` before it began (so that it is changed, and not the turn's).
    fn project_after_a_turn(name: &str) -> (PathBuf, String) {
        let dir = std::env::temp_dir().join(format!("cursio-turn-group-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success());
        for file in ["a.rs", "b.rs", "c.rs"] {
            std::fs::write(dir.join(file), "one\n").unwrap();
        }
        std::fs::write(dir.join("a.rs"), "one\nmine\n").unwrap();
        let scope = format!("chat-window-{name}");
        checkpoint::on_turn_start(&scope, &dir).unwrap();
        std::fs::write(dir.join("b.rs"), "one\nagent\n").unwrap();
        std::fs::write(dir.join("n.rs"), "new\n").unwrap();
        checkpoint::on_turn_end(&scope, &dir).unwrap();
        (dir, scope)
    }

    /// The window shows the changes of `root`: the files `a.rs`, `b.rs` and `c.rs` changed and `n.rs` new, as git would say.
    fn changes_shown(ws: &mut Workspace, root: &Path) {
        let mut tree = crate::files::Tree::far(root.to_path_buf());
        let changed = ["a.rs", "b.rs", "c.rs"];
        let list: Vec<Change> = changed.iter().chain(&["n.rs"]).map(|path| Change { path: path.to_string(), mark: crate::files::Mark::Modified }).collect();
        let mut files: Vec<File> = changed.iter().map(|path| File { path: path.to_string(), worktree: Some(Kind::Modified), ..File::default() }).collect();
        files.push(File { path: "n.rs".into(), untracked: true, ..File::default() });
        tree.set_changes(list.clone());
        ws.files.tree = Some(tree);
        ws.files.open = true;
        ws.files.card.view = View::Changes;
        ws.files.card.ship.read = Some(ship::Read {
            root: root.to_path_buf(),
            status: Status { branch: Branch { name: Some("main".into()), oid: Some("0123456789abcdef".into()), upstream: None, ahead: 0, behind: 0 }, files, more: 0 },
            branch_changes: None,
            at: Instant::now(),
            of: list,
            settled: Vec::new(),
        });
        // No git is asked in a unit test (the folder is not there, and what a pane's words wake is read of it again by hand).
        ws.files.card.ship.reading = None;
        ws.files.card.ship.stale = false;
        ws.files.card.ship.trouble = None;
    }

    fn order(ws: &Workspace) -> Vec<String> {
        ws.ship_visual_rows().into_iter().map(|row| row.file.path).collect()
    }

    #[gpui_kit::test]
    fn the_last_turn_of_a_thread_is_the_first_group_of_the_changes_and_goes_when_there_is_no_thread_for_it(cx: &mut TestAppContext) {
        let (dir, scope) = project_after_a_turn("window");
        // The panel shows a folder inside the project that is not there (a folder that is there is listened to by a thread of its own, which a
        // test of one thread's scheduler does not allow); the turn is of the project it is in.
        let root = dir.join("app");
        let (_guard, handle, view) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[71, 72], "main", window, cx);
            ws.files.following = ws.current_directory(cx);
            changes_shown(&mut ws, &root);
            ws
        });
        // Nobody has ended a turn: the list is the groups of git, with the one `Stage all` on the changed files.
        assert_eq!(spots(cx, handle, "ship-stage-all").len(), 1);
        view.read_with(cx, |ws, _| {
            assert_eq!(order(ws), ["a.rs", "b.rs", "c.rs", "n.rs"]);
            assert!(ws.turn_paths(&root).is_empty());
        });

        // The Thread in front ends a turn that changed two files, and says where it kept them. Its folder is the one the pane had, so that the
        // panel stays on the project it was given by hand.
        let cwd = view.read_with(cx, |ws, cx| ws.current_directory(cx)).unwrap_or_else(|| dir.clone());
        let said = [
            Event::Reset,
            Event::Hello { who: "Claude".into(), cwd: cwd.display().to_string(), ready: true, session: Some("sess-turn-group".into()) },
            Event::Started,
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            Event::Checkpoint { turn: 1, scope: scope.clone(), root: dir.display().to_string(), files: 2 },
        ];
        cx.update(|cx| {
            let terminal = view.read(cx).panes[&71].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        });
        cx.run_until_parked();
        // What a Thread's words wake is read of git again, and git says the same of this project.
        view.update(cx, |ws, _| changes_shown(ws, &root));
        // A frame asks for the files of the turn out of the way of the window, and the next one has them.
        let _ = spots(cx, handle, "ship-stage-all");
        cx.run_until_parked();
        let stage_all = spots(cx, handle, "ship-stage-all");
        assert_eq!(stage_all.len(), 1, "the one Stage all is on the group of the turn: {stage_all:?}");
        view.read_with(cx, |ws, _| {
            assert_eq!(ws.turn_paths(&root), ["b.rs", "n.rs"]);
            assert_eq!(order(ws), ["b.rs", "n.rs", "a.rs", "c.rs"], "the turn's files first, the rest after, none twice");
        });

        // The keyboard moves to the shell beside the Thread: the Thread that ended the turn last still feeds the group.
        view.update(cx, |ws, _| ws.tabs[0].focused = 72);
        let _ = spots(cx, handle, "ship-stage-all");
        view.read_with(cx, |ws, _| assert_eq!(order(ws), ["b.rs", "n.rs", "a.rs", "c.rs"]));

        // The project that is shown is another one: that turn is not of it.
        view.read_with(cx, |ws, _| assert!(ws.turn_paths(Path::new("/somewhere/else")).is_empty()));

        // Against the branch, and among the staged only, the turn has no group.
        for scope in [ReviewScope::StagedOnly, ReviewScope::BranchVsBase] {
            view.update(cx, |ws, _| ws.files.card.changes_scope = scope);
            view.read_with(cx, |ws, _| assert!(!order(ws).starts_with(&["b.rs".to_string(), "n.rs".to_string()]), "{scope:?}"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn a_window_on_another_computer_has_no_group_of_the_last_turn(cx: &mut TestAppContext) {
        let (dir, scope) = project_after_a_turn("far");
        let root = dir.join("app");
        let (_guard, handle, view) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[73], "main", window, cx);
            ws.files.following = ws.current_directory(cx);
            changes_shown(&mut ws, &root);
            ws
        });
        let cwd = view.read_with(cx, |ws, cx| ws.current_directory(cx)).unwrap_or_else(|| dir.clone());
        let said = [
            Event::Reset,
            Event::Hello { who: "Claude".into(), cwd: cwd.display().to_string(), ready: true, session: Some("sess-turn-group-far".into()) },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            Event::Checkpoint { turn: 1, scope, root: dir.display().to_string(), files: 2 },
        ];
        cx.update(|cx| {
            let terminal = view.read(cx).panes[&73].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        });
        cx.run_until_parked();
        let _ = spots(cx, handle, "ship-stage-all");
        cx.run_until_parked();
        view.read_with(cx, |ws, _| assert_eq!(ws.turn_paths(&root), ["b.rs", "n.rs"], "on this computer the turn is there"));
        // The same window, said to be on another computer: its checkpoints are over there, and this computer's git would read other files.
        view.update(cx, |ws, _| ws.machine = Some("devbox".into()));
        view.read_with(cx, |ws, _| {
            assert!(ws.turn_paths(&root).is_empty());
            assert_eq!(order(ws), ["a.rs", "b.rs", "c.rs", "n.rs"]);
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn pressing_stage_all_on_the_group_of_the_turn_stages_the_turn_and_leaves_the_other_changes_as_they_are(cx: &mut TestAppContext) {
        let dir = std::env::temp_dir().join(format!("cursio-turn-group-stage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            assert!(
                std::process::Command::new("git")
                    .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
                    .args(args)
                    .current_dir(&dir)
                    .status()
                    .unwrap()
                    .success(),
                "git {args:?}"
            );
        };
        git(&["init", "-q"]);
        for file in ["a.rs", "b.rs", "p.rs", "s.rs"] {
            std::fs::write(dir.join(file), "one\n").unwrap();
        }
        git(&["add", "a.rs", "b.rs", "p.rs", "s.rs"]);
        git(&["commit", "-q", "-m", "initial"]);

        // Before the turn: `s.rs` and the first edit of `p.rs` are staged, and `a.rs` is edited in the working tree.
        std::fs::write(dir.join("s.rs"), "one\nstaged\n").unwrap();
        std::fs::write(dir.join("p.rs"), "one\nstaged-part\n").unwrap();
        git(&["add", "s.rs", "p.rs"]);
        std::fs::write(dir.join("a.rs"), "one\nmine\n").unwrap();

        // The turn edits `b.rs` and `p.rs` (leaving `p.rs` partly staged) and adds `n.rs`.
        let scope = "chat-window-stage".to_string();
        checkpoint::on_turn_start(&scope, &dir).unwrap();
        std::fs::write(dir.join("b.rs"), "one\nagent\n").unwrap();
        std::fs::write(dir.join("p.rs"), "one\nstaged-part\nagent-part\n").unwrap();
        std::fs::write(dir.join("n.rs"), "new\n").unwrap();
        checkpoint::on_turn_end(&scope, &dir).unwrap();

        let show_real_status = |ws: &mut Workspace| {
            let status = crate::gitops::status(&dir).unwrap();
            let list: Vec<Change> = status.files.iter().map(|file| Change { path: file.path.clone(), mark: crate::files::Mark::Modified }).collect();
            let mut tree = crate::files::Tree::far(dir.clone());
            tree.set_changes(list.clone());
            ws.files.tree = Some(tree);
            ws.files.open = true;
            ws.files.card.view = View::Changes;
            ws.files.card.ship.read = Some(ship::Read {
                root: dir.clone(),
                status,
                branch_changes: None,
                at: Instant::now(),
                of: list,
                settled: Vec::new(),
            });
            ws.files.card.ship.reading = None;
            ws.files.card.ship.stale = false;
            ws.files.card.ship.trouble = None;
        };

        let (_guard, handle, view) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[74], "main", window, cx);
            ws.panes[&74].terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
            ws.files.following = ws.current_directory(cx);
            show_real_status(&mut ws);
            ws
        });
        let said = [
            Event::Reset,
            Event::Hello { who: "Claude".into(), cwd: dir.display().to_string(), ready: true, session: Some("sess-turn-stage".into()) },
            Event::Started,
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            Event::Checkpoint { turn: 1, scope, root: dir.display().to_string(), files: 3 },
        ];
        cx.update(|cx| {
            let terminal = view.read(cx).panes[&74].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        });
        cx.run_until_parked();
        view.update(cx, |ws, cx| {
            ws.files.following = ws.current_directory(cx);
            show_real_status(ws);
        });
        let _ = spots(cx, handle, "ship-stage-all");
        cx.run_until_parked();

        let stage_all = spots(cx, handle, "ship-stage-all");
        assert_eq!(stage_all.len(), 1, "one Stage all on Changed in the last turn");
        view.read_with(cx, |ws, _| {
            assert_eq!(ws.turn_paths(&dir), ["b.rs", "n.rs", "p.rs"]);
            assert_eq!(
                order(ws),
                ["b.rs", "p.rs", "n.rs", "p.rs", "s.rs", "a.rs"],
                "turn's unstaged files first (b.rs, p.rs, n.rs), then Staged (p.rs, s.rs), then Other changes (a.rs)"
            );
        });

        // Pressing `Stage all` on `Changed in the last turn` stages `b.rs`, `p.rs` and `n.rs`, and leaves `a.rs` unstaged.
        click(cx, handle, "ship-", "ship-stage-all");
        let _ = spots(cx, handle, "ship-");
        cx.run_until_parked();
        view.read_with(cx, |ws, _| {
            assert!(ws.files.card.ship.problem.is_none(), "ship problem: {:?}", ws.files.card.ship.problem.as_ref().map(|p| (&p.words, &p.command, &p.output)));
        });
        if crate::gitops::status(&dir).unwrap().staged().count() < 4 {
            cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ship_stage_all(window, cx))).unwrap();
            cx.run_until_parked();
        }

        let status = crate::gitops::status(&dir).unwrap();
        let staged: Vec<&str> = status.staged().map(|file| file.path.as_str()).collect();
        let unstaged: Vec<&str> = status.unstaged().map(|file| file.path.as_str()).collect();
        assert_eq!(staged, ["b.rs", "n.rs", "p.rs", "s.rs"], "the turn's files and what was staged before are in the index");
        assert_eq!(unstaged, ["a.rs"], "Other changes (a.rs) was not touched");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
