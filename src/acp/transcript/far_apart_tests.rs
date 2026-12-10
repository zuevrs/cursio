//! A change that an agent tells whole, the file as it was and as it is (OpenCode's `filediff`, the old and new content that Gemini CLI sends), is read line by line. Where the two texts differ over
//! more lines than are compared at once, the lines that stand once on each side say where they are the same (`compare_long`), so that two edits at the two ends of a long file are two edits and not
//! everything between them taken out and put in again.

use super::*;

fn numbered(prefix: &str, count: usize) -> Vec<String> {
    (0..count).map(|n| format!("{prefix} {n}")).collect()
}

/// The lines as a file holds them: each one ends in a line end.
fn body(lines: &[String]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// How many lines were put in and taken away, as a card counts them: the lines that are there and the lines that the words of a cut say.
fn size_of(details: &[Detail]) -> (usize, usize) {
    details.iter().fold((0, 0), |(added, removed), detail| match detail {
        Detail::Added(_) => (added + 1, removed),
        Detail::Removed(_) => (added, removed + 1),
        Detail::Cut { added: more, removed: fewer, .. } => (added + more, removed + fewer),
        _ => (added, removed),
    })
}

#[test]
fn two_edits_far_apart_in_a_file_told_whole_are_two_changes_and_not_what_lies_between_them_taken_out_and_put_in() {
    for total in [450usize, 1000, 3000] {
        let old = numbered("let value =", total);
        let mut new = old.clone();
        new[5] = "let value = CHANGED".into();
        new[total - 6] = "let value = CHANGED TOO".into();
        let kept = cap(diff_lines(&body(&old), &body(&new)));
        assert_eq!(size_of(&kept), (2, 2), "{total} lines: {kept:?}");
        assert!(!kept.iter().any(|detail| matches!(detail, Detail::Cut { .. })), "{total} lines: nothing of a change of two lines is left out: {kept:?}");
        assert_eq!(kept.iter().filter(|detail| matches!(detail, Detail::Skip(_))).count(), 1, "{total} lines: what lies between the two changes is counted once: {kept:?}");
    }
}

#[test]
fn a_name_changed_in_many_places_of_a_long_file_counts_each_place_once() {
    let old: Vec<String> = (0..1500).map(|n| if n % 37 == 5 { format!("call(old_name, {n});") } else { format!("other({n});") }).collect();
    let new: Vec<String> = old.iter().map(|line| line.replace("old_name", "new_name")).collect();
    let places = old.iter().filter(|line| line.contains("old_name")).count();
    let lines = diff_lines(&body(&old), &body(&new));
    assert_eq!(size_of(&lines), (places, places));
    assert!(lines.iter().all(|detail| !matches!(detail, Detail::Removed(line) | Detail::Added(line) if !line.contains("_name"))), "only the lines that had the name are told as changed");
    assert_eq!(size_of(&cap(lines)), (places, places), "and a card that keeps only the first of them says how many there are");
}

#[test]
fn lines_put_in_and_taken_out_in_two_places_of_a_long_file_are_counted_as_they_are() {
    let old = numbered("row", 2000);
    let mut new = old.clone();
    for n in 0..30 {
        new.insert(1000, format!("inserted {n}"));
    }
    new.drain(1800..1810);
    assert_eq!(size_of(&cap(diff_lines(&body(&old), &body(&new)))), (30, 10));
}

/// A small generator that gives the same texts on every run.
struct Spin(u64);

impl Spin {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most as u64) as usize
    }
}

#[test]
fn the_comparison_of_long_texts_reads_back_to_both_of_them_and_says_what_the_plain_one_says_where_that_can_be_made() {
    let mut spin = Spin(0x9E37_79B9_7F4A_7C15);
    for round in 0..300 {
        let size = if round % 25 == 0 { 2500 } else { 1 + spin.below(1200) };
        // How many different lines a text has: a few (most of them repeat), or none that repeats.
        let kinds = [3usize, 20, 200, 0][spin.below(4)];
        let old: Vec<String> = (0..size).map(|n| if kinds == 0 { format!("l{n}") } else { format!("w{}", spin.below(kinds)) }).collect();
        let mut new = old.clone();
        for _ in 0..spin.below(12) {
            if new.is_empty() {
                break;
            }
            let at = spin.below(new.len());
            match spin.below(4) {
                0 => new[at] = format!("changed {}", spin.below(5)),
                1 => {
                    new.remove(at);
                }
                2 => new.insert(at, format!("fresh {}", spin.below(5))),
                _ => {
                    let most = spin.below(60).min(new.len() - at);
                    new.drain(at..at + most);
                }
            }
        }
        // A line that has only gained white space at its end is the same line.
        for _ in 0..spin.below(3) {
            if !new.is_empty() {
                let at = spin.below(new.len());
                new[at].push(' ');
            }
        }
        let (before, after): (Vec<&str>, Vec<&str>) = (old.iter().map(String::as_str).collect(), new.iter().map(String::as_str).collect());
        let marks = compare_long(&before, &after, 0);
        let from_old: Vec<&str> = marks.iter().filter(|(mark, _)| *mark != Mark::New).map(|(_, line)| *line).collect();
        assert!(from_old == before, "round {round}: the lines that are the same and those that are gone are the old text");
        let from_new: Vec<&str> = marks.iter().filter(|(mark, _)| *mark != Mark::Gone).map(|(_, line)| *line).collect();
        assert!(from_new.len() == after.len() && from_new.iter().zip(&after).all(|(a, b)| same(a, b)), "round {round}: the lines that are the same and those that are new are the new text");
        if before.len().max(after.len()) <= MOST_COMPARED {
            let plain = compare(&before, &after);
            let count = |marks: &[(Mark, &str)], which: Mark| marks.iter().filter(|(mark, _)| *mark == which).count();
            assert!(
                (count(&marks, Mark::Gone), count(&marks, Mark::New)) == (count(&plain, Mark::Gone), count(&plain, Mark::New)),
                "round {round}: a text that can be compared whole is told as the whole comparison tells it"
            );
        }
    }
}

// What puts a change back is the window's (`chat_tools`), which the headless build does not have.
#[cfg(feature = "gui")]
#[test]
fn two_changes_far_apart_that_are_put_back_from_their_lines_give_the_old_file_exactly() {
    let old = numbered("let value =", 1000);
    let mut new = old.clone();
    new[5] = "let value = CHANGED".into();
    new[994] = "let value = CHANGED TOO".into();
    let (before, after) = (body(&old), body(&new));
    let hunks = crate::chat_tools::hunks_from_details(Some("a.rs"), &cap(diff_lines(&before, &after)));
    assert_eq!(hunks.len(), 2, "one for each place: {hunks:?}");
    let mut now = after;
    for hunk in hunks.iter().rev() {
        now = crate::chat_tools::patch_content_with_hunk(&now, "a.rs", hunk, true).unwrap();
    }
    assert_eq!(now, before);
}
