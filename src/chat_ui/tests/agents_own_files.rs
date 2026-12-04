//! b724: the plan that Claude Code's Plan mode writes into its own home (`~/.claude/plans/NAME.md`) is not a change of the person's. Every place that
//! counts what a turn changed asks `vendors::own_files`: the card at the end of the turn, the pill over the field and its offer to commit, the chip
//! of files, the fold line, and the undo of a turn. The tool row of the write itself stays as the agent said it.

use super::*;
use std::path::PathBuf;

/// A home of its own for this test and a project in it, with the home pinned for this thread (the guard gives it back).
struct Place {
    _pin: crate::testkit::procinfo::HomePin,
    home: PathBuf,
    cwd: String,
}

impl Place {
    fn new(name: &str) -> Place {
        let home = crate::testkit::scratch::fresh(name);
        let project = home.join("work/proj");
        std::fs::create_dir_all(project.join("src")).unwrap();
        let cwd = project.to_string_lossy().into_owned();
        Place { _pin: crate::testkit::procinfo::pin_home_in_test(home.clone()), home, cwd }
    }

    fn plan(&self) -> String {
        self.home.join(".claude/plans/quiet-fox.md").to_string_lossy().into_owned()
    }

    fn lib(&self) -> String {
        format!("{}/src/lib.rs", self.cwd)
    }
}

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
}

fn a_checkpoint() -> Item {
    Item::Checkpoint { turn: 1, scope: "pane-1".into(), root: "/tmp".into(), files: 0 }
}

/// A call that wrote `path` and added `lines` lines to it.
fn wrote(id: &str, path: &str, lines: usize) -> Item {
    let mut details = vec![Detail::File(path.into())];
    details.extend((0..lines).map(|n| Detail::Added(format!("line {n}"))));
    Item::Tool(Tool { id: id.into(), title: "Write".into(), kind: "edit".into(), state: ToolState::Done, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

#[test]
fn a_plan_that_the_agent_wrote_into_its_home_is_not_a_file_that_the_turn_changed() {
    let place = Place::new("own-card");
    let items = vec![user("plan it, then fix it"), wrote("1", &place.lib(), 1), wrote("2", &place.plan(), 12), footer()];
    let files = turn_edits(&items, 3, &place.cwd);
    assert_eq!(files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), [place.lib().as_str()], "the card says 1 file, not 2");
    assert_eq!((files[0].added, files[0].removed), (1, 0), "and the plan's twelve lines are not put on the file before it");
    assert_eq!(turn_counts(&items, 3, &place.cwd), vec![(place.lib().as_str(), 1, 0)], "the count that tells whether the card changed says the same");
    assert_eq!(cursor::session_changes(&items, &place.cwd), (1, 1, 0), "the pill over the field: one file, one line");
    assert_eq!(cursor::session_paths(&items, &place.cwd), vec![place.lib()], "and the offer to commit asks git about this one only");
    assert_eq!(cursor::last_changes_card(&items, &place.cwd), Some(3));
    assert_eq!(turn_edits(&items, 3, "").len(), 1, "a path that is whole is told with no folder as well: the places that are not told one (the fold line) see the same");
}

#[test]
fn the_plan_is_told_by_the_words_an_agent_says_a_home_folder_in() {
    let place = Place::new("own-card-words");
    let home = place.home.to_string_lossy().into_owned();
    for (path, cwd) in [("~/.claude/plans/quiet-fox.md", place.cwd.clone()), (".claude/plans/quiet-fox.md", home)] {
        let items = vec![user("a"), wrote("1", path, 12), footer()];
        assert!(turn_edits(&items, 2, &cwd).is_empty(), "{path} under {cwd}");
    }
}

#[test]
fn a_turn_that_wrote_a_plan_and_nothing_else_has_no_card_no_pill_and_no_offer() {
    let place = Place::new("own-card-alone");
    let items = vec![user("plan it"), wrote("1", &place.plan(), 12), footer()];
    assert!(turn_edits(&items, 2, &place.cwd).is_empty());
    assert!(turn_counts(&items, 2, &place.cwd).is_empty());
    assert_eq!(cursor::session_changes(&items, &place.cwd), (0, 0, 0));
    assert!(cursor::session_paths(&items, &place.cwd).is_empty());
    assert_eq!(cursor::last_changes_card(&items, &place.cwd), None);
    let with_checkpoint = vec![user("plan it"), wrote("1", &place.plan(), 12), footer(), a_checkpoint()];
    assert!(!turn::checkpoint_yields(&with_checkpoint, 3, &place.cwd), "no card above it: the checkpoint's own line is not given away");
    // The row of the write itself stays: its hunks are still the agent's own words, with the buttons that go with them.
    let Item::Tool(call) = &items[1] else { unreachable!() };
    assert_eq!(chat_tools::hunks_of(call).len(), 1);
}

#[test]
fn a_dot_claude_folder_in_the_project_and_a_file_in_the_home_that_is_not_in_an_agents_folder_still_count() {
    let place = Place::new("own-card-persons");
    let settings = format!("{}/.claude/settings.json", place.cwd);
    let notes = place.home.join("notes.txt").to_string_lossy().into_owned();
    let items = vec![user("a"), wrote("1", &settings, 2), wrote("2", &notes, 1), wrote("3", &place.plan(), 12), footer()];
    let files = turn_edits(&items, 4, &place.cwd);
    assert_eq!(files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), [settings.as_str(), notes.as_str()]);
    // A relative path is the project's own, whatever its first folder is called.
    let relative = vec![user("a"), wrote("1", ".claude/commands/review.md", 3), footer()];
    assert_eq!(turn_edits(&relative, 2, &place.cwd).len(), 1);
}

#[test]
fn a_thread_whose_folder_is_the_home_has_the_agents_folder_in_it_as_its_own_and_the_rest_as_the_persons() {
    let place = Place::new("own-card-home");
    let home = place.home.to_string_lossy().into_owned();
    let items = vec![user("a"), wrote("1", ".claude/plans/quiet-fox.md", 12), wrote("2", "notes.txt", 2), footer()];
    let files = turn_edits(&items, 3, &home);
    assert_eq!(files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["notes.txt"]);
}

#[test]
fn a_thread_that_works_inside_the_agents_folder_has_the_files_in_it_as_the_persons_own() {
    let place = Place::new("own-card-in-folder");
    let skills = place.home.join(".claude/skills/review");
    std::fs::create_dir_all(&skills).unwrap();
    let skill = skills.join("SKILL.md").to_string_lossy().into_owned();
    let items = vec![user("improve my skill"), wrote("1", &skill, 4), footer()];
    let cwd = skills.to_string_lossy().into_owned();
    assert_eq!(turn_edits(&items, 2, &cwd).len(), 1, "the person's project is the folder, and what he asked for in it is his");
    // A file in another agent's folder is still that agent's.
    let other = place.home.join(".codex/memories/x.md").to_string_lossy().into_owned();
    let items = vec![user("a"), wrote("1", &other, 4), footer()];
    assert!(turn_edits(&items, 2, &cwd).is_empty());
}

#[test]
fn the_fold_line_does_not_count_the_plan_as_an_edit_and_the_chip_of_files_does_not_offer_it() {
    let place = Place::new("own-fold");
    std::fs::write(place.lib(), "pub fn lib() {}\n").unwrap();
    std::fs::create_dir_all(place.home.join(".claude/plans")).unwrap();
    std::fs::write(place.plan(), "# the plan\n").unwrap();
    let items = vec![user("plan it, then fix it"), wrote("1", &place.lib(), 1), wrote("2", &place.plan(), 12), footer()];
    let tally = crate::activity::of_items(&items, false).tally;
    assert_eq!((tally.edited, tally.files, tally.added), (1, 1, 1), "one call that changed one file, one line: the plan's twelve are not there");
    let alone = crate::activity::of_items(&[user("plan it"), wrote("2", &place.plan(), 12), footer()], false).tally;
    assert_eq!(alone, crate::activity::Tally::default(), "a turn that only wrote a plan has nothing to say of edits");

    let log = chat::ChatLog { cwd: place.cwd.clone(), items: items.into(), ..Default::default() };
    let (files, _) = derive_suggestions(&log);
    assert_eq!(files, [place.lib()], "the chip `Files` offers the person's file and not the plan");
}

#[test]
fn a_hunk_of_the_agents_own_file_is_not_put_back_with_the_turn_and_the_persons_is() {
    let place = Place::new("own-hunks");
    let items = [wrote("1", &place.lib(), 1), wrote("2", &place.plan(), 12), wrote("3", "~/.claude/plans/other.md", 3), wrote("4", "src/main.rs", 2)];
    let cwd = std::path::Path::new(&place.cwd);
    let own = |item: &Item| match item {
        Item::Tool(tool) => chat_tools::hunks_of(tool).iter().map(|hunk| chat_tools::hunk_is_agents_own(cwd, None, hunk)).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    assert_eq!(items.iter().map(own).collect::<Vec<_>>(), [[false], [true], [true], [false]]);
    // A hunk that names no file of its own takes the words of the tool.
    let Item::Tool(call) = &items[1] else { unreachable!() };
    let mut hunk = chat_tools::hunks_of(call).remove(0);
    hunk.path = None;
    assert!(chat_tools::hunk_is_agents_own(cwd, Some(&format!("`{}`", place.plan())), &hunk), "the words, with the marks round them cut off");
    assert!(!chat_tools::hunk_is_agents_own(cwd, None, &hunk), "no words, no file");
}
