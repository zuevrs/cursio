//! The exact change that an agent with the AIR extension `diffPatch` sends in the diff block of an edit or a write (`_meta.jetbrains.air.diffPatch`, version 1, format
//! `git_patch`, `acp::air::diff_patch_of`): one Git patch for the file of the block, with the `@@` header of each hunk, which says the line that the hunk is at. The text of
//! a block that comes without one is the snippet that the agent changed, which has no place in the file, so the first line of a change was never told (b2200).
//!
//! What is read is checked as hard as it was sent. The counts of a header are the lines that follow it, the hunks follow each other in the file without overlap, and what a
//! hunk puts in or takes away moves the new file's lines by as much as it moves them in the old, so that the lines between two hunks are the same number on both sides. A patch
//! that fails any of this is none, and the block is read from its text fields as it would be without it.

use super::{lines_around_changes, Detail, Mark, Row};

/// Where a hunk is, as its header says: the first line that it holds in the file as it was and in the file as it is, and how many lines it holds of each. A side that holds none
/// is named by the line before the place (`-4,0` puts lines in after line 4), so that its first line is the next.
struct Header {
    old_first: usize,
    old_count: usize,
    new_first: usize,
    new_count: usize,
}

impl Header {
    /// `@@ -a[,b] +c[,d] @@`, and what follows the second pair of signs (the name of the place) is not read. A count that is left out is 1.
    fn of(line: &str) -> Option<Header> {
        let mut words = line.strip_prefix("@@")?.split_whitespace();
        let (old, new) = (words.next()?.strip_prefix('-')?, words.next()?.strip_prefix('+')?);
        if words.next()? != "@@" {
            return None;
        }
        let side = |range: &str| -> Option<(usize, usize)> {
            let (start, count) = match range.split_once(',') {
                Some((start, count)) => (start.parse::<usize>().ok()?, count.parse::<usize>().ok()?),
                None => (range.parse::<usize>().ok()?, 1),
            };
            Some((if count == 0 { start.checked_add(1)? } else { start }, count))
        };
        let ((old_first, old_count), (new_first, new_count)) = (side(old)?, side(new)?);
        Some(Header { old_first, old_count, new_first, new_count })
    }

    /// The line after the last that the hunk holds, in the old file and in the new.
    fn ends(&self) -> Option<(usize, usize)> {
        Some((self.old_first.checked_add(self.old_count)?, self.new_first.checked_add(self.new_count)?))
    }
}

/// The lines of the change that a patch holds, as the card keeps them (`diff_lines` keeps the same for text): `Detail::At` first, where the first of them is in the file, then the
/// lines, with the lines of the file that are between the hunks counted in a `Detail::Skip`. None for a patch that does not hold together, or one that changes nothing.
pub(super) fn lines(patch: &str) -> Option<Vec<Detail>> {
    let mut rest = patch.lines().peekable();
    // The headers before the first hunk say what the block says (its file) and nothing the card needs.
    while rest.next_if(|line| !line.starts_with("@@")).is_some() {}
    let mut rows: Vec<Row> = Vec::new();
    let mut first = None;
    let mut ends: Option<(usize, usize)> = None;
    while let Some(head) = rest.next_if(|line| line.starts_with("@@")) {
        let hunk = Header::of(head)?;
        match ends {
            // Nothing before the first hunk has changed a line's number, so what it names is the same line on both sides.
            None if hunk.old_first != hunk.new_first => return None,
            None => first = Some(hunk.old_first),
            Some((old, new)) => {
                let gap = hunk.old_first.checked_sub(old)?;
                if hunk.new_first.checked_sub(new)? != gap {
                    return None;
                }
                if gap > 0 {
                    rows.push(Row::Gap(gap));
                }
            }
        }
        let (mut old_seen, mut new_seen) = (0usize, 0usize);
        while old_seen < hunk.old_count || new_seen < hunk.new_count {
            let line = rest.next()?;
            match line.as_bytes().first() {
                // A line of context that an editor took its space from is an empty line of it.
                Some(b' ') | None => {
                    if old_seen == hunk.old_count || new_seen == hunk.new_count {
                        return None;
                    }
                    (old_seen, new_seen) = (old_seen + 1, new_seen + 1);
                    rows.push(Row::Line(Mark::Same, line.get(1..).unwrap_or_default()));
                }
                Some(b'-') => {
                    if old_seen == hunk.old_count {
                        return None;
                    }
                    old_seen += 1;
                    rows.push(Row::Line(Mark::Gone, &line[1..]));
                }
                Some(b'+') => {
                    if new_seen == hunk.new_count {
                        return None;
                    }
                    new_seen += 1;
                    rows.push(Row::Line(Mark::New, &line[1..]));
                }
                // The marker that the line before it has no line break at its end: no line.
                Some(b'\\') => {}
                Some(_) => return None,
            }
        }
        while rest.next_if(|line| line.starts_with('\\')).is_some() {}
        ends = Some(hunk.ends()?);
    }
    if rest.any(|line| !line.trim().is_empty()) {
        return None;
    }
    let (lines, before) = lines_around_changes(&rows);
    if lines.is_empty() {
        return None;
    }
    let mut details = Vec::with_capacity(lines.len() + 1);
    details.push(Detail::At(first?.saturating_add(before)));
    details.extend(lines);
    Some(details)
}
