//! The person's changes set against the disk's: which of the person's own go onto the file that is there now.
//!
//! Three texts are in play: the file as it was when the person began (`base`), the text they made of it (`mine`), and what the disk holds now
//! (`theirs`). Each of the person's changes is a `Share`: the lines of `base` that they replaced and the lines they put. A share that the disk did not
//! touch can be carried onto the disk's text as it is; a share whose lines the disk also changed (or touched: next to them) clashes, and is shown
//! beside what the disk has there, and the person chooses with their own eyes, by keeping their text whole or the disk's.
//!
//! Lines are compared with their line ends (the last line of a file that has none is a line that is not the same as one that has), so a change of
//! the last line end is a change like any other.

use std::collections::HashMap;
use std::ops::Range;

use crate::diff::{Hunk, Line, Side};

/// The most edits (lines put in and lines taken out) that the diff looks for. A rewrite of a file that is past it comes out as one change from the
/// first line that differs to the last, which is a clash with anything of the disk's and never a wrong text.
const MOST_EDITS: isize = 1000;

/// How many lines of the file are shown on each side of a change.
const AROUND: usize = 2;

/// One run of lines that differ: the lines of one text and the lines of the other that stand for them. Either may be empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Run {
    pub a: Range<usize>,
    pub b: Range<usize>,
}

/// One change of the person's: the lines of the file as it was that they replaced, and the lines they put.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    /// The lines of the file as the person began (`base`).
    pub old: Range<usize>,
    /// The lines of the person's text (`mine`) that stand for them.
    pub new: Range<usize>,
    /// The lines of the disk's text (`theirs`) that stand for `old`, where the share can be carried onto them.
    pub onto: Range<usize>,
    /// What the disk has where it changed the lines that touch these (None where the share does not clash).
    pub disk: Option<Range<usize>>,
    /// Whether the disk changed lines that touch these, or the lines that were to be replaced are not the same on the disk: the share cannot be put onto it.
    pub clash: bool,
}

/// The three texts, and the person's changes against the other two.
#[derive(Clone, Debug)]
pub struct Carry {
    base: Vec<String>,
    mine: Vec<String>,
    theirs: Vec<String>,
    pub shares: Vec<Share>,
}

/// A text as its lines, each with its line end (a text with no line end at the last line has one line that has none).
fn lines_of(text: &str) -> Vec<String> {
    text.split_inclusive('\n').map(str::to_owned).collect()
}

/// Whether two runs touch: they overlap, or one ends where the other begins (two changes at the same place cannot be told which comes first).
fn touches(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start <= b.end && b.start <= a.end
}

impl Carry {
    pub fn new(base: &str, mine: &str, theirs: &str) -> Carry {
        let (base, mine, theirs) = (lines_of(base), lines_of(mine), lines_of(theirs));
        let ours = runs(&base, &mine);
        let theirs_runs = runs(&base, &theirs);
        let shares = ours
            .into_iter()
            .map(|run| {
                let near: Vec<&Run> = theirs_runs.iter().filter(|other| touches(&run.a, &other.a)).collect();
                // Where the lines of `run.a` stand in the disk's text: after every change of the disk's that is wholly before them.
                let shift: isize = theirs_runs.iter().filter(|other| other.a.end < run.a.start).map(|other| other.b.len() as isize - other.a.len() as isize).sum();
                let start = ((run.a.start as isize + shift).max(0) as usize).min(theirs.len());
                let onto = start..(start + run.a.len()).min(theirs.len());
                let same = onto.len() == run.a.len() && base[run.a.clone()] == theirs[onto.clone()];
                let disk = (!near.is_empty()).then(|| {
                    let from = near.iter().map(|other| other.b.start).min().unwrap_or_default();
                    let to = near.iter().map(|other| other.b.end).max().unwrap_or_default();
                    from..to
                });
                Share { clash: !near.is_empty() || !same, old: run.a, new: run.b, onto, disk }
            })
            .collect();
        Carry { base, mine, theirs, shares }
    }

    /// Which shares are carried unless the person says otherwise: the ones that do not clash.
    pub fn clean(&self) -> Vec<bool> {
        self.shares.iter().map(|share| !share.clash).collect()
    }

    /// The disk's text with the shares that are `picked` put onto it. A share that clashes is never put, whatever is said of it.
    pub fn result(&self, picked: &[bool]) -> String {
        let mut text = String::new();
        let mut at = 0;
        for (ix, share) in self.shares.iter().enumerate() {
            if share.clash || !picked.get(ix).copied().unwrap_or(false) {
                continue;
            }
            text.extend(self.theirs[at..share.onto.start].iter().map(String::as_str));
            text.extend(self.mine[share.new.clone()].iter().map(String::as_str));
            at = share.onto.end;
        }
        text.extend(self.theirs[at..].iter().map(String::as_str));
        text
    }

    /// A share as a hunk of a diff, to be read: the lines that the person took out and the lines that they put, with a few of the file around them.
    pub fn hunk(&self, ix: usize) -> Option<Hunk> {
        let share = self.shares.get(ix)?;
        let shown = |line: &str| line.trim_end_matches('\n').to_owned();
        let context = |range: Range<usize>| range.map(|at| Line { side: Side::Context, text: shown(&self.base[at]), old: Some(at + 1), new: None });
        let before = share.old.start.saturating_sub(AROUND)..share.old.start;
        let after = share.old.end..(share.old.end + AROUND).min(self.base.len());
        let mut lines: Vec<Line> = context(before).collect();
        lines.extend(share.old.clone().map(|at| Line { side: Side::Removed, text: shown(&self.base[at]), old: Some(at + 1), new: None }));
        lines.extend(share.new.clone().map(|at| Line { side: Side::Added, text: shown(&self.mine[at]), old: None, new: Some(at + 1) }));
        lines.extend(context(after));
        Some(Hunk { head: format!("@@ {} @@", share.onto.start + 1), lines })
    }

    /// What the disk has where a share clashes: the lines, as the disk has them (none, where the disk took the lines out).
    pub fn disk_lines(&self, ix: usize) -> Vec<String> {
        let Some(range) = self.shares.get(ix).and_then(|share| share.disk.clone()) else { return Vec::new() };
        self.theirs[range].iter().map(|line| line.trim_end_matches('\n').to_owned()).collect()
    }

    /// The line of the disk's text where a share would go, counting from 1.
    pub fn line_on_disk(&self, ix: usize) -> usize {
        self.shares.get(ix).map_or(1, |share| share.onto.start + 1)
    }
}

/// The runs of lines that differ between two texts, in order: each has the lines of `a` and the lines of `b` that stand for them, and between two
/// runs there is at least one line that is the same.
pub(super) fn runs(a: &[String], b: &[String]) -> Vec<Run> {
    runs_within(a, b, MOST_EDITS)
}

fn runs_within(a: &[String], b: &[String], most: isize) -> Vec<Run> {
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (a_mid, b_mid) = (head..a.len() - tail, head..b.len() - tail);
    if a_mid.is_empty() && b_mid.is_empty() {
        return Vec::new();
    }
    if a_mid.is_empty() || b_mid.is_empty() {
        return vec![Run { a: a_mid, b: b_mid }];
    }
    let mut ids: HashMap<&str, u32> = HashMap::new();
    let x = numbered(&mut ids, &a[a_mid.clone()]);
    let y = numbered(&mut ids, &b[b_mid.clone()]);
    match matches(&x, &y, most) {
        Some(pairs) => between(&pairs, &a_mid, &b_mid),
        // Too much differs to tell which lines are the same: the whole middle is one change.
        None => vec![Run { a: a_mid, b: b_mid }],
    }
}

/// The lines as numbers, the same number for the same line, so that they are compared as numbers.
fn numbered<'a>(ids: &mut HashMap<&'a str, u32>, lines: &'a [String]) -> Vec<u32> {
    lines
        .iter()
        .map(|line| {
            let next = ids.len() as u32;
            *ids.entry(line.as_str()).or_insert(next)
        })
        .collect()
}

/// The runs that lie between the lines that are the same, `pairs` (the places in the middles, in order), in the places of the whole texts.
fn between(pairs: &[(usize, usize)], a_mid: &Range<usize>, b_mid: &Range<usize>) -> Vec<Run> {
    let mut runs = Vec::new();
    let (mut a_at, mut b_at) = (a_mid.start, b_mid.start);
    for (i, j) in pairs {
        let (i, j) = (a_mid.start + i, b_mid.start + j);
        if i > a_at || j > b_at {
            runs.push(Run { a: a_at..i, b: b_at..j });
        }
        (a_at, b_at) = (i + 1, j + 1);
    }
    if a_at < a_mid.end || b_at < b_mid.end {
        runs.push(Run { a: a_at..a_mid.end, b: b_at..b_mid.end });
    }
    runs
}

/// The lines that are the same in two sequences, as pairs of their places, in order and as many as there can be (the longest common subsequence), by
/// Myers's way of walking from a corner to the other. None where more than `most` lines would have to be put in and taken out.
pub(super) fn matches(a: &[u32], b: &[u32], most: isize) -> Option<Vec<(usize, usize)>> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let max = (n + m).min(most);
    // `v[at(k)]` is the furthest that a walk along the diagonal `k` (x minus y) has come in x.
    let at = |k: isize| (k + max + 1) as usize;
    let mut v = vec![0isize; (2 * max + 3) as usize];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    for d in 0..=max {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let down = k == -d || (k != d && v[at(k - 1)] < v[at(k + 1)]);
            let mut x = if down { v[at(k + 1)] } else { v[at(k - 1)] + 1 };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[at(k)] = x;
            if x >= n && y >= m {
                return Some(walked_back(&trace, n, m, at));
            }
            k += 2;
        }
    }
    None
}

/// The lines that were the same on the way that `matches` found, from the end to the start and then turned about.
fn walked_back(trace: &[Vec<isize>], n: isize, m: isize, at: impl Fn(isize) -> usize) -> Vec<(usize, usize)> {
    let (mut x, mut y) = (n, m);
    let mut pairs = Vec::new();
    for d in (0..trace.len() as isize).rev() {
        if d == 0 {
            while x > 0 && y > 0 {
                (x, y) = (x - 1, y - 1);
                pairs.push((x as usize, y as usize));
            }
            break;
        }
        let v = &trace[d as usize];
        let k = x - y;
        let down = k == -d || (k != d && v[at(k - 1)] < v[at(k + 1)]);
        let before_k = if down { k + 1 } else { k - 1 };
        let before_x = v[at(before_k)];
        let before_y = before_x - before_k;
        let (mid_x, mid_y) = if down { (before_x, before_y + 1) } else { (before_x + 1, before_y) };
        while x > mid_x && y > mid_y {
            (x, y) = (x - 1, y - 1);
            pairs.push((x as usize, y as usize));
        }
        (x, y) = (before_x, before_y);
    }
    pairs.reverse();
    pairs
}

#[cfg(test)]
pub(super) fn runs_with_limit(a: &[String], b: &[String], most: isize) -> Vec<Run> {
    runs_within(a, b, most)
}
