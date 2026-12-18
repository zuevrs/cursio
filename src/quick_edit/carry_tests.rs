//! The diff of lines and the carrying of a person's changes onto what the disk holds now.

use super::carry::{matches, runs, runs_with_limit};
use super::*;
use crate::diff::Side;

/// A deterministic dice: the tests need many different inputs and the same ones at every run.
struct Dice(u64);

impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below as u64) as usize
    }
}

fn lines(text: &str) -> Vec<String> {
    text.split_inclusive('\n').map(str::to_owned).collect()
}

/// The length of the longest common subsequence, by the plain table: what the faster walk is held against.
fn longest_common(a: &[u32], b: &[u32]) -> usize {
    let mut table = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 0..a.len() {
        for j in 0..b.len() {
            table[i + 1][j + 1] = if a[i] == b[j] { table[i][j] + 1 } else { table[i][j + 1].max(table[i + 1][j]) };
        }
    }
    table[a.len()][b.len()]
}

/// `a` with each run's lines put as the lines of `b` that stand for them: it must be `b`.
fn applied(a: &[String], b: &[String], runs: &[super::carry::Run]) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 0;
    for run in runs {
        out.extend_from_slice(&a[at..run.a.start]);
        out.extend_from_slice(&b[run.b.clone()]);
        at = run.a.end;
    }
    out.extend_from_slice(&a[at..]);
    out
}

#[test]
fn the_lines_that_are_the_same_are_as_many_as_they_can_be() {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    for round in 0..600 {
        let letters = 2 + round % 4;
        let a: Vec<u32> = (0..dice.next(14)).map(|_| dice.next(letters) as u32).collect();
        let b: Vec<u32> = (0..dice.next(14)).map(|_| dice.next(letters) as u32).collect();
        let pairs = matches(&a, &b, 1000).expect("it is within the limit");
        assert_eq!(pairs.len(), longest_common(&a, &b), "{a:?} {b:?}");
        assert!(pairs.windows(2).all(|two| two[0].0 < two[1].0 && two[0].1 < two[1].1), "in order: {pairs:?}");
        assert!(pairs.iter().all(|(i, j)| a[*i] == b[*j]), "the same lines: {a:?} {b:?} {pairs:?}");
    }
}

#[test]
fn a_walk_that_would_need_more_changes_than_the_limit_says_so() {
    let a: Vec<u32> = (0..20).collect();
    let b: Vec<u32> = (100..120).collect();
    assert!(matches(&a, &b, 10).is_none());
    assert_eq!(matches(&a, &b, 40).unwrap(), Vec::new());
}

#[test]
fn the_runs_that_differ_make_the_one_text_of_the_other() {
    let mut dice = Dice(0xD1B5_4A32_D192_ED03);
    for round in 0..400 {
        let a = lines(&(0..dice.next(30)).map(|_| format!("{}\n", dice.next(3 + round % 5))).collect::<String>());
        let b = lines(&(0..dice.next(30)).map(|_| format!("{}\n", dice.next(3 + round % 5))).collect::<String>());
        for found in [runs(&a, &b), runs_with_limit(&a, &b, 3)] {
            assert_eq!(applied(&a, &b, &found), b, "{a:?} {b:?}");
            // Between two runs there is a line that is the same, and a run is a change.
            assert!(found.windows(2).all(|two| two[0].a.end < two[1].a.start && two[0].b.end < two[1].b.start));
            assert!(found.iter().all(|run| !run.a.is_empty() || !run.b.is_empty()));
        }
    }
}

#[test]
fn texts_that_are_the_same_have_no_runs() {
    assert!(runs(&lines("a\nb\n"), &lines("a\nb\n")).is_empty());
    assert!(runs(&[], &[]).is_empty());
}

#[test]
fn the_last_line_with_no_end_is_not_the_same_line_as_one_with_an_end() {
    let found = runs(&lines("a\nb"), &lines("a\nb\n"));
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].a.clone(), found[0].b.clone()), (1..2, 1..2));
}

#[test]
fn a_file_of_twenty_thousand_lines_with_a_few_changes_is_told_in_a_few_runs() {
    let base: String = (0..20_000).map(|n| format!("line {n}\n")).collect();
    let mut mine = lines(&base);
    let mut theirs = lines(&base);
    for at in [10, 4_000, 9_999, 15_000] {
        mine[at] = format!("mine {at}\n");
    }
    for at in [2_000, 8_000, 19_990] {
        theirs[at] = format!("theirs {at}\n");
    }
    let carry = Carry::new(&base, &mine.concat(), &theirs.concat());
    assert_eq!(carry.shares.len(), 4);
    assert!(carry.shares.iter().all(|share| !share.clash));
    let all = carry.result(&carry.clean());
    let mut both = lines(&base);
    for at in [10, 4_000, 9_999, 15_000] {
        both[at] = format!("mine {at}\n");
    }
    for at in [2_000, 8_000, 19_990] {
        both[at] = format!("theirs {at}\n");
    }
    assert_eq!(all, both.concat());
}

const BASE: &str = "one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine\nten\n";

#[test]
fn changes_in_different_places_are_both_kept_and_carried_in_their_places() {
    let mine = BASE.replace("two\n", "TWO\n");
    let theirs = BASE.replace("eight\n", "EIGHT\n");
    let carry = Carry::new(BASE, &mine, &theirs);
    assert_eq!(carry.shares.len(), 1);
    assert!(!carry.shares[0].clash);
    assert_eq!(carry.result(&carry.clean()), BASE.replace("two\n", "TWO\n").replace("eight\n", "EIGHT\n"));
    // Not picked: the disk's text as it is.
    assert_eq!(carry.result(&[false]), theirs);
}

#[test]
fn lines_that_the_disk_put_in_before_a_change_move_its_place_and_not_its_lines() {
    let mine = BASE.replace("six\n", "SIX\n");
    let theirs = format!("new first\nnew second\n{BASE}");
    let carry = Carry::new(BASE, &mine, &theirs);
    assert_eq!(carry.shares[0].onto, 7..8, "line six is the eighth line of the disk's text");
    assert_eq!(carry.line_on_disk(0), 8);
    assert_eq!(carry.result(&carry.clean()), format!("new first\nnew second\n{}", BASE.replace("six\n", "SIX\n")));
    // And when the disk took lines out before it.
    let theirs = BASE.replace("one\ntwo\nthree\n", "");
    let carry = Carry::new(BASE, &mine, &theirs);
    assert_eq!(carry.result(&carry.clean()), BASE.replace("one\ntwo\nthree\n", "").replace("six\n", "SIX\n"));
}

#[test]
fn a_line_that_both_changed_clashes_and_is_never_put_on_the_disk_s_text() {
    let mine = BASE.replace("five\n", "FIVE, mine\n");
    let theirs = BASE.replace("five\n", "FIVE, an agent's\n");
    let carry = Carry::new(BASE, &mine, &theirs);
    assert_eq!(carry.shares.len(), 1);
    assert!(carry.shares[0].clash);
    assert_eq!(carry.clean(), vec![false]);
    // Whatever is picked, the disk's text stands there.
    assert_eq!(carry.result(&[true]), theirs);
    assert_eq!(carry.disk_lines(0), vec!["FIVE, an agent's".to_string()]);
}

#[test]
fn a_line_that_the_disk_took_out_and_the_person_changed_clashes() {
    let mine = BASE.replace("five\n", "FIVE\n");
    let theirs = BASE.replace("five\n", "");
    let carry = Carry::new(BASE, &mine, &theirs);
    assert!(carry.shares[0].clash);
    assert!(carry.disk_lines(0).is_empty(), "the disk has no line there");
    assert_eq!(carry.result(&[true]), theirs);
}

#[test]
fn changes_next_to_each_other_clash_for_neither_can_be_told_to_come_first() {
    let mine = BASE.replace("three\n", "THREE\n");
    let theirs = BASE.replace("four\n", "FOUR\n");
    assert!(Carry::new(BASE, &mine, &theirs).shares[0].clash);
    // A line between them is enough.
    let theirs = BASE.replace("five\n", "FIVE\n");
    assert!(!Carry::new(BASE, &mine, &theirs).shares[0].clash);
}

#[test]
fn lines_put_in_at_the_same_place_clash_and_at_two_places_do_not() {
    let mine = BASE.replace("four\n", "four\nmine\n");
    let same = BASE.replace("four\n", "four\ntheirs\n");
    assert!(Carry::new(BASE, &mine, &same).shares[0].clash);
    let apart = BASE.replace("nine\n", "nine\ntheirs\n");
    let carry = Carry::new(BASE, &mine, &apart);
    assert!(!carry.shares[0].clash);
    assert_eq!(carry.result(&carry.clean()), BASE.replace("four\n", "four\nmine\n").replace("nine\n", "nine\ntheirs\n"));
}

#[test]
fn a_disk_that_did_not_change_takes_the_person_s_text_whole() {
    let mine = "one\nTWO\nthree\nfour\nfive\nsix\nseven\neight\nnine\nten\nand eleven\n";
    let carry = Carry::new(BASE, mine, BASE);
    assert_eq!(carry.shares.len(), 2);
    assert_eq!(carry.result(&carry.clean()), mine);
}

#[test]
fn a_person_who_changed_nothing_has_nothing_to_carry_and_the_disk_stands() {
    let theirs = BASE.replace("two\n", "TWO\n");
    let carry = Carry::new(BASE, BASE, &theirs);
    assert!(carry.shares.is_empty());
    assert_eq!(carry.result(&[]), theirs);
}

#[test]
fn a_change_of_the_last_line_end_is_a_change_of_the_last_line() {
    let base = "a\nb";
    let mine = "a\nb\n";
    let theirs = "A\nb";
    let carry = Carry::new(base, mine, theirs);
    assert_eq!(carry.shares.len(), 1);
    // The disk changed the line above it, which touches it: told as a clash and not guessed.
    assert!(carry.shares[0].clash);
    let carry = Carry::new("a\nb\nc", "a\nb\nc\n", "A\nb\nc");
    assert!(!carry.shares[0].clash);
    assert_eq!(carry.result(&carry.clean()), "A\nb\nc\n");
}

#[test]
fn what_is_picked_is_what_is_carried() {
    let mine = BASE.replace("two\n", "TWO\n").replace("nine\n", "NINE\n");
    let theirs = BASE.replace("five\n", "FIVE\n");
    let carry = Carry::new(BASE, &mine, &theirs);
    assert_eq!(carry.shares.len(), 2);
    assert_eq!(carry.result(&[true, false]), theirs.replace("two\n", "TWO\n"));
    assert_eq!(carry.result(&[false, true]), theirs.replace("nine\n", "NINE\n"));
    assert_eq!(carry.result(&[true, true]), mine.replace("five\n", "FIVE\n"));
    assert_eq!(carry.result(&[]), theirs, "what is not said is not carried");
}

#[test]
fn changes_in_separate_zones_of_a_text_are_all_found_and_all_carried() {
    let mut dice = Dice(0xA076_1D64_78BD_642F);
    for _ in 0..200 {
        // Ten zones of three lines, the middle one is the zone's own; nothing is changed in the lines between zones.
        let zones = 10;
        let base: Vec<String> = (0..zones * 4).map(|n| format!("line {n}\n")).collect();
        let (mut mine, mut theirs, mut both) = (base.clone(), base.clone(), base.clone());
        for zone in 0..zones {
            let line = zone * 4 + 1;
            match dice.next(4) {
                0 => {
                    mine[line] = format!("mine {zone}\n");
                    both[line] = format!("mine {zone}\n");
                }
                1 => {
                    theirs[line] = format!("theirs {zone}\n");
                    both[line] = format!("theirs {zone}\n");
                }
                2 => {
                    // Both change the zone: the disk's text stands there.
                    mine[line] = format!("mine {zone}\n");
                    theirs[line] = format!("theirs {zone}\n");
                    both[line] = format!("theirs {zone}\n");
                }
                _ => {}
            }
        }
        let carry = Carry::new(&base.concat(), &mine.concat(), &theirs.concat());
        assert_eq!(carry.result(&carry.clean()), both.concat());
    }
}

#[test]
fn a_share_is_shown_as_a_hunk_with_what_was_taken_out_and_what_was_put() {
    let mine = BASE.replace("five\n", "FIVE\nand more\n");
    let carry = Carry::new(BASE, &mine, BASE);
    let hunk = carry.hunk(0).unwrap();
    let sides: Vec<(Side, &str)> = hunk.lines.iter().map(|line| (line.side, line.text.as_str())).collect();
    assert_eq!(
        sides,
        vec![
            (Side::Context, "three"),
            (Side::Context, "four"),
            (Side::Removed, "five"),
            (Side::Added, "FIVE"),
            (Side::Added, "and more"),
            (Side::Context, "six"),
            (Side::Context, "seven"),
        ]
    );
    assert!(carry.hunk(1).is_none());
}

#[test]
fn a_rewrite_that_is_more_than_the_diff_looks_for_is_one_change_that_clashes_with_any_other() {
    let base: String = (0..3_000).map(|n| format!("old {n}\n")).collect();
    let mine: String = (0..3_000).map(|n| format!("new {n}\n")).collect();
    let theirs = base.replace("old 7\n", "old seven\n");
    let carry = Carry::new(&base, &mine, &theirs);
    assert_eq!(carry.shares.len(), 1);
    assert!(carry.shares[0].clash);
    assert_eq!(carry.result(&[true]), theirs);
}
