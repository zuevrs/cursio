//! The line ends of a file that a hunk is taken back from (`revert_hunk`). `git apply` reads the file as git would commit it, puts the patch in, and writes the whole of the result as git would check it out
//! (`core.autocrlf`, the `eol` and `text` attributes). A file whose lines end otherwise than that, LF where `core.autocrlf` is true (what an agent, a script or a Mac writes) or CR LF where it is input or
//! the attributes say `eol=lf` (what an editor of Windows writes), or some of each, comes back with every line ended the way git writes them, the lines of other changes and the lines that
//! nobody touched. `keep` finds what each line ended with before and gives it back; the text of a line, a byte order mark and a last line with no end are not its business.

use super::*;
use std::fs;

/// The largest file whose line ends are put back: it is read twice and held in pieces, and a file of this size is not a text that a person has been editing by hand. A larger one is left as git wrote it.
const MOST: u64 = 16 << 20;

/// A line of a file: its text without the end, whether the end was CR LF, and whether it had an end (the last line of a file may have none).
struct Line<'a> {
    text: &'a [u8],
    cr: bool,
    lf: bool,
}

fn lines(bytes: &[u8]) -> Vec<Line<'_>> {
    bytes
        .split_inclusive(|byte| *byte == b'\n')
        .map(|raw| match raw.strip_suffix(b"\n") {
            Some(line) => match line.strip_suffix(b"\r") {
                Some(text) => Line { text, cr: true, lf: true },
                None => Line { text: line, cr: false, lf: true },
            },
            None => Line { text: raw, cr: false, lf: false },
        })
        .collect()
}

/// How the line at `at` ends, CR LF or not: as the line itself does where it has an end, and as the line before it does where it has none (the last line of a file) or is not there (a place
/// after the last line). None where there is no line with an end to learn it from.
fn style(lines: &[Line], at: usize) -> Option<bool> {
    match lines.get(at) {
        Some(line) if line.lf => Some(line.cr),
        _ => at.checked_sub(1).and_then(|before| lines.get(before)).filter(|line| line.lf).map(|line| line.cr),
    }
}

/// `after`, a file that git wrote from `before` with a change in some lines, with the line ends that `before` has. The lines that come first and the lines that come last and are the same text in
/// both keep the ends that they had; the lines between them, the ones that were changed, take the ends of the lines of `before` that they stand in the place of one by one, and a line that
/// has no such line (a line put in) ends as the last of those does, or as the line above it when there is none (the line below it at the top of the file). The text of every line is that of `after`.
/// None where there is nothing to give back: the ends are those of `before` already, one of the two is no text (a 0 byte is what git takes for a file that is not, and writes as it is), or
/// `before` is empty.
///
/// Where a hunk takes away a line that is the same text as the line beside it, in a file with both kinds of line end, which of the two went is a guess: the lines that come first stay, and the last goes.
pub(super) fn keep(before: &[u8], after: &[u8]) -> Option<Vec<u8>> {
    if before.is_empty() || before.contains(&0) || after.contains(&0) {
        return None;
    }
    let was = lines(before);
    let now = lines(after);
    let top = was.iter().zip(&now).take_while(|(was, now)| was.text == now.text).count();
    let bottom = was[top..].iter().rev().zip(now[top..].iter().rev()).take_while(|(was, now)| was.text == now.text).count();
    let changed = top..was.len() - bottom;
    // What a line put in ends as: the line above the place, or the line below it at the top of the file.
    let beside = if top > 0 { style(&was, top - 1) } else { style(&was, changed.end) };
    let taken: Vec<Option<bool>> = changed.clone().map(|at| style(&was, at)).collect();
    let mut kept = Vec::with_capacity(after.len() + 16);
    for (at, line) in now.iter().enumerate() {
        let crlf = if at < top {
            style(&was, at)
        } else if at >= now.len() - bottom {
            style(&was, was.len() - (now.len() - at))
        } else {
            let nth = at - top;
            taken.get(nth).or(taken.last()).copied().flatten().or(beside)
        };
        kept.extend_from_slice(line.text);
        if line.lf {
            if crlf.unwrap_or(line.cr) {
                kept.push(b'\r');
            }
            kept.push(b'\n');
        }
    }
    (kept != after).then_some(kept)
}

/// The bytes of the file at `path` if it is a file of text that `keep` may work on: not a link, not a folder, not larger than `MOST`.
pub(super) fn read(path: &Path) -> Option<Vec<u8>> {
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.is_file() && meta.len() <= MOST { fs::read(path).ok() } else { None }
}

/// Gives the file at `path` the line ends that `before` had, where git has written it otherwise (`keep`). The file is written whole or not at all, with the mode that it has, and only where it is
/// still what git wrote when it is about to be written: an editor that has saved it since is not asked. Where it cannot be written, or is not the file that it was, it stays as git wrote it, which is
/// what the hunk taken back asks of the call whatever the line ends are, so that no failure here is the failure of the call.
pub(super) fn put_back(path: &Path, before: &[u8]) {
    let Some(written) = read(path) else { return };
    let Some(kept) = keep(before, &written) else { return };
    if read(path).as_deref() != Some(written.as_slice()) {
        return;
    }
    let Ok(meta) = fs::metadata(path) else { return };
    let mode = meta.permissions().mode() & 0o7777;
    // As a plain write asks it: a file that is read only is not written (the rename would take its place whatever its mode).
    if fs::OpenOptions::new().write(true).open(path).is_err() {
        return;
    }
    let _ = crate::atomic_file::write(path, &kept, crate::atomic_file::Mode::Exact(mode));
}
