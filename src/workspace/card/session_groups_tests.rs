//! What the groups of the Sessions list are made of, with no window: what a row is grouped under for each way, how the groups are ordered (the newest
//! first, or as the person gave them), which rows a fold takes out of the drawing, that the cut of the list is the flat list's, and what the layout file keeps.

use super::*;
use std::time::Duration;

const NOW_SECS: u64 = 1_800_000_000;

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(NOW_SECS)
}

fn row(at: usize, agent: &str, secs_ago: u64, folder: &str) -> Row {
    let place = Where { folder: folder.to_string(), folder_name: folder.rsplit('/').next().unwrap_or(folder).to_string(), ..Where::default() };
    Row { at, updated: Some(now() - Duration::from_secs(secs_ago)), agent: agent.to_string(), phase: Phase::Earlier, place, mine: None }
}

fn member(at: usize, agent: &str, secs_ago: u64, group: &str) -> Row {
    Row { mine: Some(group.to_string()), ..row(at, agent, secs_ago, "/w/a") }
}

fn input<'a>(pinned: &'a [Row], rest: &'a [Row], most: usize, view: &'a View) -> Input<'a> {
    Input { pinned, rest, most, view, now: now(), offset: 0, mine: &[], narrowed: false }
}

fn groups(names: &[(&str, &str)]) -> Vec<Mine> {
    names.iter().map(|(id, name)| Mine { id: id.to_string(), name: name.to_string() }).collect()
}

fn by(way: GroupBy) -> View {
    View { by: way, ..View::default() }
}

fn ids(layout: &Layout) -> Vec<&str> {
    layout.sections.iter().map(|section| section.id.as_str()).collect()
}

#[test]
fn a_list_with_no_way_is_one_run_with_no_head_the_pinned_first() {
    let pinned = [row(3, "Codex", 5000, "/w/a")];
    let rest = [row(0, "Claude Code", 10, "/w/a"), row(1, "Codex", 20, "/w/b"), row(2, "Claude Code", 30, "/w/a")];
    let layout = layout(&input(&pinned, &rest, 12, &View::default()));
    assert!(!layout.grouped() && layout.sections.is_empty());
    assert_eq!(layout.rows, [3, 0, 1, 2], "the pinned one first, then the others as they came");
    assert_eq!(layout.entries, [Entry::Row(3), Entry::Row(0), Entry::Row(1), Entry::Row(2)]);
    assert_eq!(layout.hidden, 0);
}

#[test]
fn the_cut_of_the_others_is_the_flat_lists_and_the_rest_is_counted_as_hidden_in_every_way() {
    let rest: Vec<Row> = (0..15).map(|at| row(at, "Claude Code", 10 + at as u64, "/w/a")).collect();
    let flat = layout(&input(&[], &rest, 12, &View::default()));
    assert_eq!((flat.rows.len(), flat.hidden), (12, 3));
    for way in GroupBy::WAYS {
        let layout = layout(&input(&[], &rest, 12, &by(way)));
        assert_eq!(layout.rows, flat.rows, "{way:?}: the same rows are listed");
        assert_eq!(layout.hidden, 3, "{way:?}: the same rest stands behind `More sessions`");
    }
}

#[test]
fn by_agent_the_group_with_the_newest_row_comes_first_and_each_group_keeps_the_order_of_its_rows() {
    let rest = [row(0, "Codex", 10, "/w/a"), row(1, "Claude Code", 20, "/w/a"), row(2, "Codex", 30, "/w/a"), row(3, "omp", 5, "/w/a")];
    // The rows are as `arrange` puts them: the newest first. `omp` has the newest, so its group stands first whatever the order of the slice.
    let layout = layout(&input(&[], &rest, 12, &by(GroupBy::Agent)));
    assert_eq!(ids(&layout), ["agent:omp", "agent:codex", "agent:claude"]);
    let codex = &layout.sections[1];
    assert_eq!((codex.label.as_str(), codex.rows.as_slice()), ("Codex", &[0, 2][..]));
    assert_eq!(layout.rows, [3, 0, 2, 1]);
    assert_eq!(layout.entries[0], Entry::Head(0));
    assert_eq!(layout.entries[2], Entry::Head(1), "a head over each group, then its rows");
}

#[test]
fn the_pinned_rows_are_the_first_group_and_are_not_in_the_groups_of_the_way() {
    let pinned = [row(9, "Codex", 99_999, "/w/a")];
    let rest = [row(0, "Codex", 10, "/w/a"), row(1, "Claude Code", 20, "/w/a")];
    let layout = layout(&input(&pinned, &rest, 12, &by(GroupBy::Agent)));
    assert_eq!(ids(&layout), ["pinned", "agent:codex", "agent:claude"]);
    assert_eq!(layout.sections[0].rows, [9]);
    assert_eq!(layout.sections[1].rows, [0], "a pinned session of Codex is not counted in the group of Codex");
    assert_eq!(layout.rows, [9, 0, 1]);
}

#[test]
fn updated_puts_a_row_under_the_day_of_the_persons_clock_and_a_time_ahead_of_it_is_today() {
    let day = 86_400;
    // 1_800_000_000 is 2027-01-15 08:00:00 UTC.
    let rest = [
        row(0, "a", 0, "/w"),        // now
        row(1, "a", day, "/w"),      // a day ago: yesterday
        row(2, "a", 3 * day, "/w"),  // this week
        row(3, "a", 10 * day, "/w"), // this month
        row(4, "a", 45 * day, "/w"), // older
    ];
    let layout_of = |offset: i64, rest: &[Row]| layout(&Input { offset, ..input(&[], rest, 12, &by(GroupBy::Updated)) });
    let labels = |layout: &Layout| layout.sections.iter().map(|section| section.label.clone()).collect::<Vec<_>>();
    assert_eq!(labels(&layout_of(0, &rest)), ["Today", "Yesterday", "This week", "This month", "Older"]);
    // A session that is ahead of this clock (two clocks that differ) is today.
    let ahead = [Row { updated: Some(now() + Duration::from_secs(3 * day)), ..row(0, "a", 0, "/w") }];
    assert_eq!(labels(&layout_of(0, &ahead)), ["Today"]);
    // Nine hours ago is 23:00 of the evening before in UTC, and 02:00 of today on a clock that is three hours east: the days are the person's.
    let nine_hours = [row(0, "a", 9 * 3600, "/w")];
    assert_eq!(labels(&layout_of(0, &nine_hours)), ["Yesterday"]);
    assert_eq!(labels(&layout_of(3 * 3600, &nine_hours)), ["Today"]);
}

#[test]
fn a_row_with_no_time_is_older() {
    let rest = [Row { updated: None, ..row(0, "a", 0, "/w") }];
    let layout = layout(&input(&[], &rest, 12, &by(GroupBy::Updated)));
    assert_eq!(layout.sections[0].label, "Older");
}

#[test]
fn status_is_whether_the_session_came_back_was_archived_or_is_an_earlier_one() {
    let mut back = row(0, "a", 10, "/w");
    back.phase = Phase::Back;
    let mut archived = row(2, "a", 30, "/w");
    archived.phase = Phase::Archived;
    let rest = [back, row(1, "a", 20, "/w"), archived];
    let layout = layout(&input(&[], &rest, 12, &by(GroupBy::Status)));
    // The groups are told by their ids, in this order. The pin of their headings' words is DELETED (`Earlier` is `Past sessions` now): a heading's word is the look, and what this says is the order.
    assert_eq!(ids(&layout), ["status:back", "status:earlier", "status:archived"]);
}

#[test]
fn the_group_of_the_past_sessions_is_called_what_the_funnels_line_for_them_is_called() {
    // The sessions that are over have one name wherever they are named: the heading of their group under Group by Status and the line of `Keep in the list` that switches them are one text
    // of the table, in each language. No word is pinned; what is read is that the two say the same.
    use crate::workspace::sidebar::{Keep, keep_lines};
    let rest = [row(0, "a", 10, "/w")];
    let heading = || layout(&input(&[], &rest, 12, &by(GroupBy::Status))).sections.iter().find(|section| section.id == "status:earlier").map(|section| section.label.clone());
    let funnel = || keep_lines(false, false, true, None).into_iter().find(|line| line.keep == Keep::Past).map(|line| line.label.to_string());
    assert!(heading().is_some() && funnel().is_some(), "the group and the line are there");
    assert_eq!(heading(), funnel(), "the group is called what the switch of it is called");

    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    assert_eq!(heading(), funnel(), "and so it is in Russian");
}

#[test]
fn environment_and_project_and_folder_group_by_where_the_session_ran() {
    let place = |folder: &str, project: &str, env: Env| Where {
        folder: folder.to_string(),
        folder_name: folder.rsplit('/').next().unwrap().to_string(),
        project: project.to_string(),
        project_name: project.rsplit('/').next().unwrap().to_string(),
        env,
    };
    let rest = [
        Row { place: place("/w/api", "/w/api", Env::Main), ..row(0, "a", 10, "/w/api") },
        Row { place: place("/w/api-worktrees/fix", "/w/api", Env::Worktree), ..row(1, "a", 20, "/w/api-worktrees/fix") },
        Row { place: place("/w/web", "/w/web", Env::Main), ..row(2, "a", 30, "/w/web") },
        Row { place: place("/tmp/scratch", "/tmp/scratch", Env::Plain), ..row(3, "a", 40, "/tmp/scratch") },
    ];
    let project = layout(&input(&[], &rest, 12, &by(GroupBy::Project)));
    assert_eq!(project.sections.iter().map(|s| (s.label.as_str(), s.rows.clone())).collect::<Vec<_>>(), [("api", vec![0, 1]), ("web", vec![2]), ("scratch", vec![3])], "a worktree is in its project");
    let folder = layout(&input(&[], &rest, 12, &by(GroupBy::Folder)));
    assert_eq!(folder.sections.len(), 4, "a worktree is a folder of its own");
    assert_eq!(folder.sections[1].label, "fix");
    let env = layout(&input(&[], &rest, 12, &by(GroupBy::Environment)));
    assert_eq!(env.sections.iter().map(|s| (s.label.as_str(), s.rows.clone())).collect::<Vec<_>>(), [("Main folder", vec![0, 2]), ("Worktree", vec![1]), ("Plain folder", vec![3])]);
}

#[test]
fn the_order_the_person_gave_is_kept_and_a_group_it_does_not_name_comes_after_the_ones_it_names() {
    let rest = [row(0, "Codex", 10, "/w"), row(1, "Claude Code", 20, "/w"), row(2, "omp", 30, "/w")];
    let mut view = by(GroupBy::Agent);
    view.by_hand = true;
    view.order.insert("agent".to_string(), vec!["agent:omp".to_string(), "agent:claude".to_string()]);
    let layout_by_hand = layout(&input(&[], &rest, 12, &view));
    assert_eq!(ids(&layout_by_hand), ["agent:omp", "agent:claude", "agent:codex"], "omp and Claude as they were put; Codex was not named and comes last");
    // The same order, not by hand: the newest first.
    view.by_hand = false;
    assert_eq!(ids(&layout(&input(&[], &rest, 12, &view))), ["agent:codex", "agent:claude", "agent:omp"]);
    // The order of another way is not this way's.
    view.by_hand = true;
    view.by = GroupBy::Folder;
    let rest = [row(0, "a", 10, "/w/a"), row(1, "a", 20, "/w/b")];
    assert_eq!(ids(&layout(&input(&[], &rest, 12, &view))), ["folder:/w/a", "folder:/w/b"]);
}

#[test]
fn a_group_is_moved_one_place_among_the_ones_that_stand_now_and_the_order_is_kept_whole() {
    let mut view = by(GroupBy::Agent);
    let shown: Vec<String> = ["agent:a", "agent:b", "agent:c"].map(str::to_string).into();
    assert!(view.move_group(&shown, "agent:a", 1));
    assert!(view.by_hand, "a hand that moved a group has an order of its own");
    assert_eq!(view.order["agent"], ["agent:b", "agent:a", "agent:c"]);
    // Where the groups stand now is where the next move starts from: a goes up again.
    let now_shown = view.order["agent"].clone();
    assert!(view.move_group(&now_shown, "agent:a", -1));
    assert_eq!(view.order["agent"], ["agent:a", "agent:b", "agent:c"]);
    let mut view = by(GroupBy::Agent);
    assert!(!view.move_group(&shown, "agent:a", -1), "the first has no place above");
    assert!(!view.move_group(&shown, "agent:c", 1), "the last has no place below");
    assert!(!view.move_group(&shown, "agent:z", 1), "a group that is not there stays");
    assert!(!view.by_hand && view.order.is_empty(), "nothing moved, so nothing is kept");
}

#[test]
fn a_folded_group_keeps_its_head_and_loses_its_rows_from_the_drawing_and_the_walk_but_not_from_the_count() {
    let rest = [row(0, "Codex", 10, "/w"), row(1, "Claude Code", 20, "/w"), row(2, "Codex", 30, "/w")];
    let mut view = by(GroupBy::Agent);
    view.toggle_fold("agent:codex");
    let layout = layout(&input(&[], &rest, 12, &view));
    assert_eq!(layout.rows, [1], "the rows of the folded group are not walked");
    assert_eq!(layout.entries, [Entry::Head(0), Entry::Head(1), Entry::Row(1)]);
    assert_eq!(layout.sections[0].rows, [0, 2], "the head still counts what is under it");
    assert_eq!(layout.hidden, 0, "a fold is no cut");
    view.toggle_fold("agent:codex");
    assert!(view.folded.is_empty(), "the second press opens it");
}

#[test]
fn the_row_at_a_place_among_the_drawn_rows_is_found_among_the_entries() {
    let rest = [row(0, "Codex", 10, "/w"), row(1, "Claude Code", 20, "/w")];
    let layout = layout(&input(&[], &rest, 12, &by(GroupBy::Agent)));
    // Head, row, head, row.
    assert_eq!(layout.entry_of_row(0), Some(1));
    assert_eq!(layout.entry_of_row(1), Some(3));
    assert_eq!(layout.entry_of_row(2), None);
}

#[test]
fn what_the_layout_file_keeps_of_a_view_is_nothing_for_a_list_as_it_begins_and_comes_back_whole() {
    assert!(View::default().saved().is_default(), "nothing is written for the list as it begins");
    let mut view = by(GroupBy::Project);
    view.by_hand = true;
    view.order.insert("project".to_string(), vec!["project:/w/a".to_string()]);
    view.order.insert("folder".to_string(), Vec::new());
    view.toggle_fold("project:/w/a");
    let saved = view.saved();
    assert_eq!(saved.by, "project");
    assert!(!saved.order.contains_key("folder"), "an order with nothing in it is not kept");
    let back = View::from_saved(&saved);
    assert_eq!((back.by, back.by_hand), (GroupBy::Project, true));
    assert_eq!(back.order["project"], ["project:/w/a"]);
    assert!(back.folded.contains("project:/w/a"));
    // A way that a newer build wrote and this one does not know is no grouping, and the rest is read.
    assert_eq!(View::from_saved(&SessionGroups { by: "colour".to_string(), ..SessionGroups::default() }).by, GroupBy::Off);
}

#[test]
fn every_way_has_its_own_key_and_the_key_names_the_way() {
    for way in GroupBy::WAYS {
        assert_eq!(GroupBy::from_key(way.key()), way);
    }
    assert_eq!(GroupBy::from_key(""), GroupBy::Off);
    let keys: BTreeSet<&str> = GroupBy::WAYS.iter().map(|way| way.key()).collect();
    assert_eq!(keys.len(), GroupBy::WAYS.len());
}

#[test]
fn a_folder_that_exists_is_a_project_of_its_own_and_a_place_that_is_not_there_is_read_as_plain() {
    let dir = std::env::temp_dir().join(format!("cursio-groups-place-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("plain")).unwrap();
    let place = place_of(&dir.join("plain"), None);
    assert_eq!(place.folder_name, "plain");
    assert_eq!(place.env, Env::Plain);
    assert_eq!(place.project_name, "plain", "a folder that is in no project is its own");
    let gone = place_of(&dir.join("not-there/deeper"), None);
    assert_eq!((gone.env, gone.folder_name.as_str()), (Env::Plain, "deeper"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_groups_of_the_person_come_after_the_pinned_ones_and_the_sessions_in_none_stand_under_ungrouped() {
    let pinned = [row(9, "Codex", 99_999, "/w/a")];
    let rest = [row(0, "Codex", 10, "/w/a"), member(1, "Claude Code", 20, "g1"), row(2, "Claude Code", 30, "/w/a"), member(3, "Codex", 40, "g2")];
    let mine = groups(&[("g1", "Parser work"), ("g2", "Release")]);
    let layout = layout(&Input { mine: &mine, ..input(&pinned, &rest, 12, &View::default()) });
    assert_eq!(ids(&layout), ["pinned", "mine:g1", "mine:g2", "rest"]);
    assert_eq!(layout.sections.iter().map(|s| s.kind).collect::<Vec<_>>(), [Kind::Pinned, Kind::Mine, Kind::Mine, Kind::Rest]);
    assert_eq!(layout.sections[1].label, "Parser work");
    assert_eq!(layout.sections[1].rows, [1]);
    assert_eq!(layout.sections[3].rows, [0, 2], "the others, in the order they came");
    assert_eq!(layout.rows, [9, 1, 3, 0, 2]);
}

#[test]
fn a_session_in_a_group_of_the_persons_is_listed_whatever_the_cut_says_and_the_cut_counts_the_others() {
    let mut rest: Vec<Row> = (0..15).map(|at| row(at, "Claude Code", 10 + at as u64, "/w/a")).collect();
    rest[14] = member(14, "Claude Code", 400, "g1");
    let mine = groups(&[("g1", "Old one")]);
    let layout = layout(&Input { mine: &mine, ..input(&[], &rest, 12, &View::default()) });
    assert_eq!(layout.sections[0].rows, [14], "it is the last of fifteen and is listed");
    assert_eq!(layout.sections[1].rows.len(), 12, "twelve of the others");
    assert_eq!(layout.hidden, 2, "fourteen others, twelve listed");
}

#[test]
fn a_group_with_nothing_in_it_keeps_its_head_until_the_list_is_cut_to_what_was_asked_for() {
    let rest = [row(0, "Codex", 10, "/w/a")];
    let mine = groups(&[("g1", "Empty")]);
    let layout_all = layout(&Input { mine: &mine, ..input(&[], &rest, 12, &View::default()) });
    assert_eq!(ids(&layout_all), ["mine:g1", "rest"], "a place to drop a session on");
    assert!(layout_all.sections[0].rows.is_empty());
    let narrowed = layout(&Input { mine: &mine, narrowed: true, ..input(&[], &rest, 12, &View::default()) });
    assert_eq!(ids(&narrowed), ["rest"]);
}

#[test]
fn with_a_way_the_sessions_in_no_group_of_the_persons_stand_in_the_groups_of_the_way() {
    let rest = [row(0, "Codex", 10, "/w/a"), member(1, "Codex", 20, "g1"), row(2, "Claude Code", 30, "/w/a")];
    let mine = groups(&[("g1", "Mine")]);
    let layout = layout(&Input { mine: &mine, ..input(&[], &rest, 12, &by(GroupBy::Agent)) });
    assert_eq!(ids(&layout), ["mine:g1", "agent:codex", "agent:claude"]);
    assert_eq!(layout.sections[1].rows, [0], "the Codex session that is in his group is not counted in the group of Codex");
}

#[test]
fn a_folded_group_of_the_persons_is_folded_like_any_other_and_its_rows_stay_in_the_count() {
    let rest = [member(0, "Codex", 10, "g1"), row(1, "Codex", 20, "/w/a")];
    let mine = groups(&[("g1", "Mine")]);
    let mut view = View::default();
    view.toggle_fold("mine:g1");
    let layout = layout(&Input { mine: &mine, ..input(&[], &rest, 12, &view) });
    assert_eq!(layout.rows, [1]);
    assert_eq!(layout.sections[0].rows, [0]);
}

#[test]
fn a_pinned_session_stays_with_the_pinned_ones_whatever_group_it_is_in() {
    let pinned = [member(5, "Codex", 10, "g1")];
    let rest = [member(0, "Codex", 20, "g1")];
    let mine = groups(&[("g1", "Mine")]);
    let layout = layout(&Input { mine: &mine, ..input(&pinned, &rest, 12, &View::default()) });
    assert_eq!(ids(&layout), ["pinned", "mine:g1"]);
    assert_eq!(layout.sections[1].rows, [0]);
}
