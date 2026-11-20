//! `Show 20 more lines` (`gitops::context`): the stretches between the pieces of a diff, the whole file read out of one wide diff, what a person
//! opened and what that comes to as rows. The lines are checked against git itself, on throwaway repositories, so that a number that is one off
//! is a red here and not a line in the wrong place in a window.

use super::context::{self, ALL_UP_TO, Expansion, Gap, MOST_LINES, MOST_OPEN, Row, STEP, Shown, Wide, Why};
use super::tests::Place;
use super::*;
use crate::diff::{self, Side};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

/// `count` lines, `line 1` to `line N`.
fn numbered(count: usize) -> String {
    (1..=count).map(|n| format!("line {n}\n")).collect()
}

/// `count` lines, with the lines at `at` (numbers from 1) written over with `changed N`.
fn changed(count: usize, at: &[usize]) -> String {
    (1..=count).map(|n| if at.contains(&n) { format!("changed {n}\n") } else { format!("line {n}\n") }).collect()
}

/// A repository with `f.txt` of `count` lines committed.
fn repo_with(place: &Place, name: &str, count: usize) -> PathBuf {
    let repo = place.repo(name);
    fs::write(repo.join("f.txt"), numbered(count)).unwrap();
    place.git(&repo, &["add", "-A"]);
    place.git(&repo, &["commit", "-q", "-m", "one"]);
    repo
}

fn small(repo: &Path, scope: Scope) -> diff::Diff {
    diff::parse(&diff_in(repo, Some("f.txt"), scope, context::USUAL).unwrap())
}

fn wide(repo: &Path, scope: Scope) -> Wide {
    Wide::read(&diff_in(repo, Some("f.txt"), scope, context::WIDE).unwrap()).unwrap()
}

fn hidden(gaps: &[Gap]) -> Vec<Option<usize>> {
    gaps.iter().map(|gap| gap.hidden).collect()
}

/// The lines over the pieces without the line of the file that git adds to each (`@@ -7,7 +7,7 @@ line 6`).
fn heads(shown: &diff::Diff) -> Vec<String> {
    shown.hunks.iter().map(|hunk| hunk.head.rsplit_once(" @@").map_or(hunk.head.clone(), |(numbers, _)| format!("{numbers} @@"))).collect()
}

/// The lines as a person would count them: each one's text and its number in the file as it is.
fn numbers(lines: &[diff::Line]) -> Vec<(String, Option<usize>, Option<usize>)> {
    lines.iter().map(|line| (line.text.clone(), line.old, line.new)).collect()
}

/// The new file as the pieces and the opened stretches make it, in order: each stretch, then the piece after it.
fn put_together(shown: &diff::Diff, plan: &[Shown]) -> Vec<(String, usize)> {
    let mut made = Vec::new();
    for (ix, stretch) in plan.iter().enumerate() {
        made.extend(stretch.top.iter().chain(&stretch.bottom).map(|line| (line.text.clone(), line.new.unwrap())));
        if let Some(hunk) = shown.hunks.get(ix) {
            let kept = hunk.lines.iter().filter(|line| !matches!(line.side, Side::Removed | Side::Note));
            made.extend(kept.map(|line| (line.text.clone(), line.new.unwrap())));
        }
    }
    made
}

/// What the file really has, by line.
fn the_file(repo: &Path) -> Vec<(String, usize)> {
    fs::read_to_string(repo.join("f.txt")).unwrap().lines().enumerate().map(|(ix, line)| (line.to_string(), ix + 1)).collect()
}

#[test]
fn the_stretches_between_pieces_are_told_by_the_heads_and_the_last_one_by_what_the_file_has() {
    let Some(place) = Place::new("ctx_gaps") else { return };
    let repo = repo_with(&place, "p", 100);
    fs::write(repo.join("f.txt"), changed(100, &[10, 50, 95])).unwrap();
    let shown = small(&repo, Scope::Unstaged);
    assert_eq!(heads(&shown), ["@@ -7,7 +7,7 @@", "@@ -47,7 +47,7 @@", "@@ -92,7 +92,7 @@"]);
    // Lines 1 to 6 are above the first piece, 14 to 46 between the first and the second, 54 to 91 between the second and the third. The third
    // ends at line 98: whether 99 and 100 are there is not known until the file has been read, for it shows the usual three lines under it.
    let gaps = context::gaps(&shown, None).unwrap();
    assert_eq!(hidden(&gaps), [Some(6), Some(33), Some(38), None]);
    assert_eq!((gaps[1].new, gaps[1].old), (14, 14));
    assert_eq!((gaps[2].new, gaps[2].old), (54, 54));
    // Known, the last stretch has the two lines that are left.
    let all = context::gaps(&shown, Some(100)).unwrap();
    assert_eq!(hidden(&all), [Some(6), Some(33), Some(38), Some(2)]);
    assert_eq!(all[3].new, 99);
    // A change on the last line: nothing is under it, and the piece says so by showing fewer than three lines under it.
    fs::write(repo.join("f.txt"), changed(100, &[100])).unwrap();
    let end = context::gaps(&small(&repo, Scope::Unstaged), None).unwrap();
    assert_eq!(hidden(&end), [Some(96), Some(0)]);
    // A change on the first line: nothing is above it.
    fs::write(repo.join("f.txt"), changed(100, &[1])).unwrap();
    let start = context::gaps(&small(&repo, Scope::Unstaged), None).unwrap();
    assert_eq!(hidden(&start), [Some(0), None]);
}

#[test]
fn the_numbers_of_the_old_file_are_carried_across_lines_that_were_put_in_and_taken_out() {
    let Some(place) = Place::new("ctx_numbers") else { return };
    let repo = repo_with(&place, "p", 60);
    // Three lines are put in after line 5 and two are taken out, at 40 and 41: the new file has 61 lines. Below the lines that were put in, a
    // line had a number 3 less before; below the two that were taken out, 1 less.
    let mut text = String::new();
    for n in 1..=60 {
        match n {
            5 => text.push_str("line 5\nnew a\nnew b\nnew c\n"),
            40 | 41 => {}
            _ => text.push_str(&format!("line {n}\n")),
        }
    }
    fs::write(repo.join("f.txt"), text).unwrap();
    let shown = small(&repo, Scope::Unstaged);
    assert_eq!(heads(&shown), ["@@ -3,6 +3,9 @@", "@@ -37,8 +40,6 @@"]);
    let file = wide(&repo, Scope::Unstaged);
    assert_eq!(file.total(), 61);
    let gaps = context::gaps(&shown, Some(file.total())).unwrap();
    assert_eq!(hidden(&gaps), [Some(2), Some(28), Some(16)]);
    // Between the pieces: the new line 12 is the old line 9, and so on.
    assert_eq!((gaps[1].new, gaps[1].old), (12, 9));
    let between = file.lines(gaps[1].new, 3);
    let line = |text: &str, old: usize, new: usize| (text.to_string(), Some(old), Some(new));
    assert_eq!(numbers(&between), [line("line 9", 9, 12), line("line 10", 10, 13), line("line 11", 11, 14)]);
    // After the second piece: the new line 46 is the old line 45.
    assert_eq!((gaps[2].new, gaps[2].old), (46, 45));
    assert_eq!(numbers(&file.lines(gaps[2].new, 1)), [line("line 45", 45, 46)]);
    // A line that the change put in is no line of a stretch: the wide file knows it as put in, with no old number.
    assert_eq!(numbers(&file.lines(7, 1)), [("new b".to_string(), None, Some(7))]);
    assert!(file.agrees_with(&shown));
}

#[test]
fn a_whole_file_is_read_for_a_staged_change_an_unstaged_one_and_a_change_since_the_last_commit() {
    let Some(place) = Place::new("ctx_scopes") else { return };
    let repo = repo_with(&place, "p", 80);
    // One change is staged and another is not: the staged diff has the first, the unstaged the second, and `HEAD` both.
    fs::write(repo.join("f.txt"), changed(80, &[10])).unwrap();
    place.git(&repo, &["add", "f.txt"]);
    fs::write(repo.join("f.txt"), changed(80, &[10, 70])).unwrap();
    for (scope, kind, pieces) in [(Scope::Staged, "staged", 1), (Scope::Unstaged, "unstaged", 1), (Scope::Head, "since the last commit", 2)] {
        let (shown, file) = (small(&repo, scope), wide(&repo, scope));
        assert_eq!(shown.hunks.len(), pieces, "{kind}");
        assert!(file.agrees_with(&shown), "{kind}: the whole file is the file the pieces were read of");
        let gaps = context::gaps(&shown, Some(file.total())).unwrap();
        let mut open = Expansion::default();
        open.everything(&gaps);
        let plan = context::plan(&gaps, &open, Some(&file));
        let made = put_together(&shown, &plan);
        let worktree_or_index: Vec<_> = made.iter().map(|(text, _)| text.as_str()).collect();
        assert_eq!(worktree_or_index.len(), 80, "{kind}: every line once");
        assert_eq!(made.iter().map(|(_, number)| *number).collect::<Vec<_>>(), (1..=80).collect::<Vec<_>>(), "{kind}: by their numbers");
    }
    // The staged file has line 10 changed and line 70 as it was; the unstaged one has line 70 changed.
    assert_eq!(wide(&repo, Scope::Staged).lines(70, 1)[0].text, "line 70");
    assert_eq!(wide(&repo, Scope::Staged).lines(10, 1)[0].text, "changed 10");
    assert_eq!(wide(&repo, Scope::Unstaged).lines(70, 1)[0].text, "changed 70");
    assert_eq!(wide(&repo, Scope::Head).total(), 80);
}

#[test]
fn a_change_since_the_base_of_the_branch_reads_as_the_other_scopes_do() {
    let Some(place) = Place::new("ctx_base") else { return };
    let repo = repo_with(&place, "p", 50);
    place.git(&repo, &["checkout", "-q", "-b", "work"]);
    fs::write(repo.join("f.txt"), changed(50, &[20])).unwrap();
    place.git(&repo, &["commit", "-q", "-am", "work"]);
    fs::write(repo.join("f.txt"), changed(50, &[20, 40])).unwrap();
    let (shown, file) = (small(&repo, Scope::BranchBase), wide(&repo, Scope::BranchBase));
    assert!(file.agrees_with(&shown));
    assert_eq!(shown.hunks.len(), 2, "the committed change and the one in the folder are both in a change since the base");
    let gaps = context::gaps(&shown, Some(file.total())).unwrap();
    assert_eq!(hidden(&gaps), [Some(16), Some(13), Some(7)]);
}

#[test]
fn a_file_that_changed_between_the_two_readings_is_not_the_file_the_pieces_were_read_of() {
    let Some(place) = Place::new("ctx_stale") else { return };
    let repo = repo_with(&place, "p", 40);
    fs::write(repo.join("f.txt"), changed(40, &[20])).unwrap();
    let shown = small(&repo, Scope::Unstaged);
    assert!(wide(&repo, Scope::Unstaged).agrees_with(&shown));
    // A line far above the piece is written over after the first reading: the piece is the same, but a stretch has a changed line in it, and
    // drawing it as an unchanged one would be a lie.
    fs::write(repo.join("f.txt"), changed(40, &[3, 20])).unwrap();
    let after = wide(&repo, Scope::Unstaged);
    assert!(after.agrees_with(&small(&repo, Scope::Unstaged)), "the file that the new pieces were read of");
    assert!(!after.agrees_with(&shown), "a changed line is in the stretch above the piece");
    // A line put in above: every line under it has moved by one, so the piece is not where it was.
    fs::write(repo.join("f.txt"), format!("a new first line\n{}", changed(40, &[20]))).unwrap();
    assert!(!wide(&repo, Scope::Unstaged).agrees_with(&shown), "line 20 is now line 21");
    // A change that was put back: nothing differs, and there is nothing to read.
    fs::write(repo.join("f.txt"), numbered(40)).unwrap();
    assert_eq!(Wide::read(&diff_in(&repo, Some("f.txt"), Scope::Unstaged, context::WIDE).unwrap()), Err(Why::Unreadable));
}

#[test]
fn opening_a_stretch_gives_twenty_lines_at_a_time_and_each_change_gets_its_share() {
    let Some(place) = Place::new("ctx_open") else { return };
    let repo = repo_with(&place, "p", 200);
    fs::write(repo.join("f.txt"), changed(200, &[30, 150])).unwrap();
    let shown = small(&repo, Scope::Unstaged);
    let file = wide(&repo, Scope::Unstaged);
    let gaps = context::gaps(&shown, Some(file.total())).unwrap();
    assert_eq!(hidden(&gaps), [Some(26), Some(113), Some(47)]);
    let mut open = Expansion::default();
    assert!(open.is_empty());
    // Before the first piece: the lines just above it.
    open.more(&gaps, 0);
    let plan = context::plan(&gaps, &open, Some(&file));
    assert_eq!(plan[0].bottom.len(), STEP);
    assert_eq!(plan[0].bottom[0].new, Some(7), "lines 7 to 26 are opened, and 27 to 29 are what the piece itself has");
    assert_eq!(plan[0].bottom.last().unwrap().new, Some(26));
    assert!(plan[0].top.is_empty());
    assert_eq!(plan[0].row, Some(Row { at: 0, rest: Some(6) }));
    // Between two pieces ten come from each side.
    open.more(&gaps, 1);
    let plan = context::plan(&gaps, &open, Some(&file));
    assert_eq!((plan[1].top.len(), plan[1].bottom.len()), (10, 10));
    assert_eq!(plan[1].top[0].new, Some(gaps[1].new), "the top ones start where the piece before ends");
    assert_eq!(plan[1].bottom.last().unwrap().new, Some(gaps[1].new + 113 - 1), "the bottom ones end where the piece after begins");
    assert_eq!(plan[1].row.unwrap().rest, Some(93));
    // After the last piece: the lines just under it.
    open.more(&gaps, 2);
    let plan = context::plan(&gaps, &open, Some(&file));
    assert_eq!((plan[2].top.len(), plan[2].bottom.len()), (STEP, 0));
    assert_eq!(plan[2].top[0].new, Some(154));
    // Each of these is the line that the file really has there, with both numbers, and none is a changed one.
    for stretch in &plan {
        for line in stretch.top.iter().chain(&stretch.bottom) {
            assert_eq!(line.side, Side::Context);
            assert_eq!(line.text, format!("line {}", line.new.unwrap()), "{line:?}");
            assert_eq!(line.old, line.new, "nothing was put in or taken out, so the numbers are the same");
        }
    }
    // A press again goes on from there, and the stretch that is open to its end has no row left.
    open.more(&gaps, 1);
    let plan = context::plan(&gaps, &open, Some(&file));
    assert_eq!((plan[1].top.len(), plan[1].bottom.len()), (20, 20));
    open.all_of(&gaps, 0);
    let plan = context::plan(&gaps, &open, Some(&file));
    assert_eq!(plan[0].row, None);
    assert_eq!(plan[0].bottom.len(), 26);
    // What is open of a stretch that is open cannot go on: a press changes nothing.
    let before = open.clone();
    open.more(&gaps, 0);
    open.all_of(&gaps, 0);
    assert_eq!(open, before);
    // And an index that is no stretch is no press.
    open.more(&gaps, 9);
    open.all_of(&gaps, 9);
    assert_eq!(open, before);
}

#[test]
fn a_stretch_that_is_less_than_a_press_is_opened_whole_by_one_press() {
    let Some(place) = Place::new("ctx_small") else { return };
    let repo = repo_with(&place, "p", 80);
    // Two changes 8 lines apart: between the pieces is the one line that neither has.
    fs::write(repo.join("f.txt"), changed(80, &[20, 28])).unwrap();
    let (shown, file) = (small(&repo, Scope::Unstaged), wide(&repo, Scope::Unstaged));
    let gaps = context::gaps(&shown, Some(file.total())).unwrap();
    assert_eq!(shown.hunks.len(), 2);
    assert_eq!(hidden(&gaps), [Some(16), Some(1), Some(49)]);
    let mut open = Expansion::default();
    open.more(&gaps, 1);
    let plan = context::plan(&gaps, &open, Some(&file));
    assert_eq!((plan[1].top.len(), plan[1].bottom.len(), plan[1].row), (1, 0, None), "one line, and no row for the rest of nothing");
    assert_eq!(plan[1].top[0].text, "line 24");
    // The same for a stretch of 11: a press of the row opens all of it, not 10 and 1 with a row of 0 lines.
    fs::write(repo.join("f.txt"), changed(80, &[20, 38])).unwrap();
    let (shown, file) = (small(&repo, Scope::Unstaged), wide(&repo, Scope::Unstaged));
    let gaps = context::gaps(&shown, Some(file.total())).unwrap();
    assert_eq!(gaps[1].hidden, Some(11));
    let mut open = Expansion::default();
    open.more(&gaps, 1);
    let plan = context::plan(&gaps, &open, Some(&file));
    assert_eq!((plan[1].top.len() + plan[1].bottom.len(), plan[1].row), (11, None));
    assert!(plan[1].top.iter().chain(&plan[1].bottom).map(|line| line.new.unwrap()).eq(24..=34));
}

#[test]
fn a_key_opens_twenty_around_one_piece_and_the_other_key_opens_everything() {
    let Some(place) = Place::new("ctx_keys") else { return };
    let repo = repo_with(&place, "p", 300);
    fs::write(repo.join("f.txt"), changed(300, &[100, 200])).unwrap();
    let (shown, file) = (small(&repo, Scope::Unstaged), wide(&repo, Scope::Unstaged));
    let gaps = context::gaps(&shown, Some(file.total())).unwrap();
    assert_eq!(hidden(&gaps), [Some(96), Some(93), Some(97)]);
    let mut open = Expansion::default();
    open.around(&gaps, 1);
    let plan = context::plan(&gaps, &open, Some(&file));
    // The second piece, between lines 197 and 203: twenty above it (177 to 196) and twenty under it (204 to 223), and the first piece untouched.
    assert_eq!((plan[1].top.len(), plan[1].bottom.len()), (0, STEP));
    assert_eq!(plan[1].bottom[0].new, Some(177));
    assert_eq!(plan[1].bottom.last().unwrap().new, Some(196));
    assert_eq!((plan[2].top.len(), plan[2].bottom.len()), (STEP, 0));
    assert_eq!(plan[2].top[0].new, Some(204));
    assert_eq!(plan[2].top.last().unwrap().new, Some(223));
    assert_eq!((plan[0].top.len(), plan[0].bottom.len()), (0, 0));
    // The first piece has only the stretch above it and the one under it.
    let mut first = Expansion::default();
    first.around(&gaps, 0);
    let plan = context::plan(&gaps, &first, Some(&file));
    assert_eq!((plan[0].bottom.len(), plan[1].top.len()), (STEP, STEP));
    assert_eq!(plan[0].bottom[0].new, Some(77));
    assert_eq!(plan[1].top[0].new, Some(104));
    // A piece that is not there opens nothing, and the last stretch has no piece after it.
    let mut none = Expansion::default();
    none.around(&gaps, 7);
    assert!(none.is_empty());
    open.everything(&gaps);
    let plan = context::plan(&gaps, &open, Some(&file));
    assert!(plan.iter().all(|stretch| stretch.row.is_none()), "nothing is left hidden");
    let made = put_together(&shown, &plan);
    assert_eq!(made, the_file(&repo), "the pieces and the opened lines are the whole file");
    open.clear();
    assert!(open.is_empty());
}

#[test]
fn no_more_than_six_hundred_lines_are_opened_and_then_no_row_offers_more() {
    let Some(place) = Place::new("ctx_cap") else { return };
    let repo = repo_with(&place, "p", 3000);
    fs::write(repo.join("f.txt"), changed(3000, &[1000, 2000])).unwrap();
    let (shown, file) = (small(&repo, Scope::Unstaged), wide(&repo, Scope::Unstaged));
    let gaps = context::gaps(&shown, Some(file.total())).unwrap();
    assert_eq!(hidden(&gaps), [Some(996), Some(993), Some(997)]);
    // Press after press on the middle stretch, 20 a time: thirty presses are all that there is room for.
    let mut open = Expansion::default();
    for _ in 0..45 {
        open.more(&gaps, 1);
    }
    assert_eq!(open.total(), MOST_OPEN);
    assert!(open.is_full());
    let plan = context::plan(&gaps, &open, Some(&file));
    assert_eq!(plan[1].top.len() + plan[1].bottom.len(), MOST_OPEN);
    assert!(plan.iter().all(|stretch| stretch.row.is_none()), "a row that gives nothing is not drawn");
    // The other keys give nothing either, and what was opened stays.
    let before = open.clone();
    open.more(&gaps, 0);
    open.all_of(&gaps, 2);
    open.around(&gaps, 0);
    open.everything(&gaps);
    assert_eq!(open, before);
    // Every stretch whole takes the room from the top of the file down: the first stretch gets the 600, the others none.
    let mut all = Expansion::default();
    all.everything(&gaps);
    assert_eq!((all.total(), all.is_full()), (MOST_OPEN, true));
    let plan = context::plan(&gaps, &all, Some(&file));
    assert_eq!((plan[0].bottom.len(), plan[1].top.len() + plan[1].bottom.len(), plan[2].top.len()), (MOST_OPEN, 0, 0));
    // A stretch that is asked whole when there is room for only part of it is given that part.
    let mut part = Expansion::default();
    part.all_of(&gaps, 0);
    assert_eq!(part.total(), MOST_OPEN, "996 lines were asked, 600 are room");
    // Without the file nothing is open, so nothing is full, and the rows are there to be pressed.
    let plan = context::plan(&gaps, &open, None);
    assert!(plan.iter().all(|stretch| stretch.row.is_some()));
}

#[test]
fn the_words_of_a_row_say_twenty_more_and_all_of_them_only_where_that_is_two_hundred_or_fewer() {
    let row = |rest: Option<usize>| Row { at: 1, rest };
    let words = |rest: Option<usize>| (row(rest).step_words(), row(rest).all_words());
    let some = |text: &str| Some(text.to_string());
    assert_eq!(words(Some(1)), (None, some("Show 1 line")));
    assert_eq!(words(Some(STEP)), (None, some("Show all 20 lines")), "twenty is all of it: one button");
    assert_eq!(words(Some(STEP + 1)), (some("Show 20 more lines"), some("Show all 21 lines")));
    assert_eq!(words(Some(ALL_UP_TO)), (some("Show 20 more lines"), some("Show all 200 lines")));
    assert_eq!(words(Some(ALL_UP_TO + 1)), (some("Show 20 more lines"), None));
    assert_eq!(words(Some(1_500)), (some("Show 20 more lines"), None));
    assert_eq!(words(None), (some("Show 20 more lines"), None), "a stretch of an unknown length offers twenty");
}

#[test]
fn without_the_file_nothing_is_open_and_every_stretch_is_a_row() {
    let Some(place) = Place::new("ctx_nofile") else { return };
    let repo = repo_with(&place, "p", 100);
    fs::write(repo.join("f.txt"), changed(100, &[20, 80])).unwrap();
    let gaps = context::gaps(&small(&repo, Scope::Unstaged), None).unwrap();
    let mut open = Expansion::default();
    open.more(&gaps, 1);
    let plan = context::plan(&gaps, &open, None);
    assert!(plan.iter().all(|stretch| stretch.top.is_empty() && stretch.bottom.is_empty()), "no lines are known to draw");
    assert_eq!(plan[1].row.unwrap().rest, Some(gaps[1].hidden.unwrap()), "and what is hidden is all of it, whatever was asked");
    assert_eq!(plan[2].row, Some(Row { at: 2, rest: None }), "the last stretch is not known to be there until the file is read");
    // An edge with nothing hidden has no row.
    fs::write(repo.join("f.txt"), changed(100, &[1])).unwrap();
    let gaps = context::gaps(&small(&repo, Scope::Unstaged), None).unwrap();
    assert_eq!(context::plan(&gaps, &Expansion::default(), None)[0], Shown::default());
}

#[test]
fn a_file_longer_than_five_thousand_lines_is_not_opened_and_says_why() {
    let Some(place) = Place::new("ctx_long") else { return };
    let repo = repo_with(&place, "p", MOST_LINES + 100);
    fs::write(repo.join("f.txt"), changed(MOST_LINES + 100, &[3])).unwrap();
    let text = diff_in(&repo, Some("f.txt"), Scope::Unstaged, context::WIDE).unwrap();
    assert_eq!(Wide::read(&text), Err(Why::TooLong), "one piece with more lines than a file may have");
    // Two changes at its ends, further apart than the context that was asked for: two pieces, and still too long.
    let far = repo_with(&place, "q", MOST_LINES * 3);
    fs::write(far.join("f.txt"), changed(MOST_LINES * 3, &[1, MOST_LINES * 3])).unwrap();
    let text = diff_in(&far, Some("f.txt"), Scope::Unstaged, context::WIDE).unwrap();
    assert_eq!(diff::parse(&text).hunks.len(), 2);
    assert_eq!(Wide::read(&text), Err(Why::TooLong));
    // A file of exactly the most is opened, and one of one line more is not.
    let exact = repo_with(&place, "r", MOST_LINES);
    fs::write(exact.join("f.txt"), changed(MOST_LINES, &[MOST_LINES / 2])).unwrap();
    assert_eq!(wide(&exact, Scope::Unstaged).total(), MOST_LINES);
    let one_more = repo_with(&place, "s", MOST_LINES + 1);
    fs::write(one_more.join("f.txt"), changed(MOST_LINES + 1, &[MOST_LINES / 2])).unwrap();
    let text = diff_in(&one_more, Some("f.txt"), Scope::Unstaged, context::WIDE).unwrap();
    assert_eq!(Wide::read(&text), Err(Why::TooLong));
}

#[test]
fn what_is_not_a_whole_text_diff_is_refused_and_a_head_that_does_not_add_up_offers_nothing() {
    assert_eq!(Wide::read(""), Err(Why::Unreadable), "no change at all");
    assert_eq!(Wide::read("Binary files a/x and b/x differ\n"), Err(Why::Unreadable));
    // The text was cut: the head says four lines and three are there.
    assert_eq!(Wide::read("@@ -1,4 +1,4 @@\n one\n two\n-three\n+3\n"), Err(Why::Unreadable));
    assert!(Wide::read("@@ -1,3 +1,3 @@\n one\n two\n-three\n+3\n").is_ok());
    // A piece that does not begin at the first line: the file has lines above it that the context did not reach.
    assert_eq!(Wide::read("@@ -4,1 +4,1 @@\n-a\n+b\n"), Err(Why::TooLong));
    // Gaps: a head that cannot be read, two sides that disagree, and two pieces that overlap.
    let piece = |head: &str| diff::Hunk { head: head.to_string(), lines: Vec::new() };
    let of = |heads: &[&str]| diff::Diff { hunks: heads.iter().map(|head| piece(head)).collect(), binary: false };
    assert!(context::gaps(&of(&["@@ nonsense @@"]), None).is_none());
    assert!(context::gaps(&of(&["@@ -10,3 +12,3 @@"]), None).is_none(), "the first piece starts at 10 before and at 12 after: lines before it were put in or taken out");
    assert!(context::gaps(&of(&["@@ -10,3 +10,3 @@", "@@ -20,3 +25,3 @@"]), None).is_none(), "7 lines between on one side and 12 on the other");
    assert!(context::gaps(&of(&["@@ -10,10 +10,10 @@", "@@ -15,3 +15,3 @@"]), None).is_none(), "overlapping pieces");
    assert!(context::gaps(&diff::Diff::default(), None).is_none(), "no piece, no stretch");
    // A pure deletion of a whole file and a new file have nothing hidden anywhere.
    let gone = diff::parse("@@ -1,3 +0,0 @@\n-a\n-b\n-c\n");
    assert_eq!(hidden(&context::gaps(&gone, None).unwrap()), [Some(0), Some(0)]);
    let new = diff::parse("@@ -0,0 +1,2 @@\n+a\n+b\n");
    assert_eq!(hidden(&context::gaps(&new, None).unwrap()), [Some(0), Some(0)]);
}

#[test]
fn a_head_at_the_largest_number_offers_nothing_and_has_no_number_added_to_it() {
    let max = usize::MAX;
    let of = |heads: &[String]| diff::Diff { hunks: heads.iter().map(|head| diff::Hunk { head: head.clone(), lines: Vec::new() }).collect(), binary: false };
    // The end of a piece is where it starts and how long it is: a start with no room left for the length has no end.
    assert!(context::gaps(&of(&[format!("@@ -{max},2 +{max},2 @@")]), None).is_none());
    assert!(context::gaps(&of(&["@@ -1,2 +1,2 @@".to_string(), format!("@@ -{max},2 +{max},2 @@")]), None).is_none());
    assert!(context::gaps(&of(&[format!("@@ -{max},2 +{max},2 @@"), "@@ -1,2 +1,2 @@".to_string()]), Some(10)).is_none());
    // A piece with no line begins after the line that git names, and no line comes after the largest number.
    assert!(context::gaps(&of(&[format!("@@ -{max},0 +{max},0 @@")]), None).is_none());
    assert_eq!(Wide::read(&format!("@@ -{max},0 +{max},0 @@\n")), Err(Why::Unreadable));
}

#[test]
fn the_pieces_and_the_opened_stretches_make_the_file_line_by_line_for_changes_of_every_shape() {
    let Some(place) = Place::new("ctx_shapes") else { return };
    let repo = repo_with(&place, "p", 60);
    let base = numbered(60);
    let lines: Vec<&str> = base.lines().collect();
    let with = |edit: &dyn Fn(usize, &str) -> Option<String>| -> String {
        lines.iter().enumerate().map(|(ix, line)| edit(ix + 1, line).unwrap_or_default()).collect()
    };
    let shapes: Vec<(&str, String)> = vec![
        ("the first line", with(&|n, line| Some(if n == 1 { "first\n".to_string() } else { format!("{line}\n") }))),
        ("the last line", with(&|n, line| Some(if n == 60 { "last\n".to_string() } else { format!("{line}\n") }))),
        (
            "lines put in at the start, two taken out and some put in at the end",
            format!("a\nb\nc\nd\ne\n{}one more\ntwo more\n", with(&|n, line| (!matches!(n, 30 | 31)).then(|| format!("{line}\n")))),
        ),
        ("two changes with one line between their pieces", with(&|n, line| Some(if n == 20 || n == 28 { "x\n".to_string() } else { format!("{line}\n") }))),
        ("changes that run into each other", with(&|n, line| Some(if (20..=22).contains(&n) || n == 26 { "x\n".to_string() } else { format!("{line}\n") }))),
        ("the end of the file with no newline", format!("{}last without a newline", with(&|n, line| (n < 60).then(|| format!("{line}\n"))))),
        ("a lot of lines gone", with(&|n, line| (!(10..=50).contains(&n)).then(|| format!("{line}\n")))),
    ];
    for (name, text) in shapes {
        fs::write(repo.join("f.txt"), &text).unwrap();
        let (shown, file) = (small(&repo, Scope::Unstaged), wide(&repo, Scope::Unstaged));
        assert!(file.agrees_with(&shown), "{name}");
        let gaps = context::gaps(&shown, Some(file.total())).unwrap_or_else(|| panic!("{name}: no stretches in {:?}", shown.hunks));
        let mut open = Expansion::default();
        open.everything(&gaps);
        let plan = context::plan(&gaps, &open, Some(&file));
        assert!(plan.iter().all(|stretch| stretch.row.is_none()), "{name}");
        assert_eq!(put_together(&shown, &plan), the_file(&repo), "{name}");
        // The same without the file's length, where the last stretch is told by the piece: the same stretches.
        let told = context::gaps(&shown, None).unwrap();
        assert_eq!(told.len(), gaps.len(), "{name}");
        for (told, known) in told.iter().zip(&gaps) {
            assert!(told.hidden.is_none() || told.hidden == known.hidden, "{name}: {told:?} and {known:?}");
        }
    }
}

#[test]
fn a_sweep_of_changes_that_come_from_a_fixed_chance_is_put_together_right() {
    let Some(place) = Place::new("ctx_chance") else { return };
    let repo = repo_with(&place, "p", 70);
    // A sequence of numbers that is the same on every run, so that a red is a red that can be had again.
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = move |below: u64| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % below
    };
    let mut tried = 0;
    for round in 0..14 {
        let mut text = String::new();
        let changes = 1 + next(5);
        let mut chosen: Vec<u64> = (0..changes).map(|_| 1 + next(70)).collect();
        chosen.sort_unstable();
        chosen.dedup();
        for n in 1..=70u64 {
            let line = format!("line {n}\n");
            if chosen.contains(&n) {
                match next(3) {
                    0 => text.push_str(&format!("rewritten {n} in round {round}\n")),
                    1 => {}
                    _ => text.push_str(&format!("{line}put in {n}\nand again {n}\n")),
                }
            } else {
                text.push_str(&line);
            }
        }
        if round % 5 == 4 {
            text.push_str("a last line\n");
        }
        fs::write(repo.join("f.txt"), &text).unwrap();
        let (shown, file) = (small(&repo, Scope::Unstaged), wide(&repo, Scope::Unstaged));
        if shown.hunks.is_empty() {
            continue;
        }
        tried += 1;
        assert!(file.agrees_with(&shown), "round {round}: {chosen:?}");
        let gaps = context::gaps(&shown, Some(file.total())).unwrap_or_else(|| panic!("round {round}: {chosen:?}: {:?}", shown.hunks));
        let mut open = Expansion::default();
        open.everything(&gaps);
        let plan = context::plan(&gaps, &open, Some(&file));
        let file_lines = the_file(&repo);
        assert_eq!(put_together(&shown, &plan), file_lines, "round {round}: {chosen:?}");
        // One press of every row, twice, never shows a line that the file has not, or twice.
        let mut open = Expansion::default();
        for _ in 0..2 {
            for at in 0..gaps.len() {
                open.more(&gaps, at);
            }
        }
        let made = put_together(&shown, &context::plan(&gaps, &open, Some(&file)));
        let numbers: Vec<usize> = made.iter().map(|(_, number)| *number).collect();
        assert!(numbers.windows(2).all(|pair| pair[0] < pair[1]), "round {round}: in order and once each: {numbers:?}");
        for (text, number) in &made {
            assert_eq!(text, &file_lines[number - 1].0, "round {round}: line {number}");
        }
    }
    assert!(tried >= 10, "the sweep must have had changes to try: {tried}");
}

#[test]
fn the_command_line_says_how_many_lines_of_context_with_context_and_refuses_what_is_not_a_count() {
    let Some(place) = Place::new("ctx_cli") else { return };
    let repo = repo_with(&place, "p", 100);
    fs::write(repo.join("f.txt"), changed(100, &[50])).unwrap();
    let run = |words: &[&str]| -> (i32, Value) {
        let mut all = vec!["--root".to_string(), repo.display().to_string(), "--json".to_string()];
        all.extend(words.iter().map(|word| word.to_string()));
        let (code, out, _) = cli::answer(&all);
        (code, serde_json::from_str::<Value>(&out).unwrap())
    };
    let lines_of = |said: &Value| said["diff"].as_str().unwrap().lines().filter(|line| line.starts_with(' ')).count();
    let (code, usual) = run(&["diff", "f.txt"]);
    assert_eq!((code, lines_of(&usual)), (0, 6), "three on each side, as it always was");
    let (_, ten) = run(&["diff", "--context", "10", "f.txt"]);
    assert_eq!(lines_of(&ten), 20);
    let (_, none) = run(&["diff", "--context=0", "f.txt"]);
    assert_eq!(lines_of(&none), 0);
    let (_, whole) = run(&["diff", "--context", "100000", "f.txt"]);
    assert_eq!(lines_of(&whole), 99, "the whole file but the one line that changed, in one piece");
    for bad in ["-1", "x", "100001", "", "3.5"] {
        let (code, said) = run(&["diff", "--context", bad, "f.txt"]);
        assert_eq!(code, 2, "{bad:?}: {said}");
        assert!(said["message"].as_str().unwrap().contains("--context is a number of lines"), "{said}");
    }
    let (code, said) = run(&["diff", "--context"]);
    assert_eq!(code, 2, "{said}");
    // It goes with the other options: a staged change.
    place.git(&repo, &["add", "f.txt"]);
    let (_, staged) = run(&["diff", "--staged", "--context", "5", "f.txt"]);
    assert_eq!(lines_of(&staged), 10);
    // And the help says it.
    let (code, help, _) = cli::answer(&["--help".to_string()]);
    assert_eq!(code, 0);
    assert!(help.contains("--context N"), "{help}");
}

#[test]
fn head_asks_for_all_that_differs_from_the_last_commit_and_goes_with_neither_staged_nor_base() {
    let Some(place) = Place::new("ctx_head") else { return };
    let repo = repo_with(&place, "p", 100);
    // One change is staged and another is not: the change over the panes is both, and `--head` is how it is read.
    fs::write(repo.join("f.txt"), changed(100, &[20])).unwrap();
    place.git(&repo, &["add", "f.txt"]);
    fs::write(repo.join("f.txt"), changed(100, &[20, 80])).unwrap();
    let run = |words: &[&str]| -> (i32, Value) {
        let mut all = vec!["--root".to_string(), repo.display().to_string(), "--json".to_string()];
        all.extend(words.iter().map(|word| word.to_string()));
        let (code, out, _) = cli::answer(&all);
        (code, serde_json::from_str::<Value>(&out).unwrap())
    };
    let pieces = |said: &Value| said["diff"].as_str().unwrap().lines().filter(|line| line.starts_with("@@")).count();
    assert_eq!(pieces(&run(&["diff", "--staged", "f.txt"]).1), 1);
    assert_eq!(pieces(&run(&["diff", "f.txt"]).1), 1, "what is not staged is the other one");
    let (code, head) = run(&["diff", "--head", "f.txt"]);
    assert_eq!((code, pieces(&head)), (0, 2), "both, as one change");
    let (_, wide) = run(&["diff", "--head", "--context", "100000", "f.txt"]);
    assert_eq!(pieces(&wide), 1, "and the whole file between them is one piece");
    for other in ["--staged", "--base"] {
        let (code, said) = run(&["diff", "--head", other, "f.txt"]);
        assert_eq!(code, 2, "{other}: {said}");
        assert!(said["message"].as_str().unwrap().contains("not two of them"), "{said}");
    }
}
