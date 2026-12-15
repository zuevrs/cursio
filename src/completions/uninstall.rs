//! `cursio completions uninstall`: the way back of `cursio completions install`, and of nothing else.
//!
//! `install` writes two kinds of thing: a script in a folder of the shell's, and, when the person said yes, a block at the end of their own
//! rc file (a comment, `MARKER`, and the lines under it that tell the shell where the script is). This takes out those two and no more:
//!
//! - a script that is a plain file with Cursio's own line in its head (`# Made by `cursio completions SHELL``) at one of the places `install`
//!   puts it. A link, and a file that is not Cursio's, are left where they are and said;
//! - from the rc file, the block as `install` wrote it: the blank line before the comment, the comment and the lines of that shell under it.
//!   Every other line is the person's and stays to the byte, and a block whose lines under the comment are not the ones `install` writes is left
//!   whole and said (the person changed it, so it is theirs). The file is written back whole or not at all, THROUGH a link and with its own mode
//!   (`atomic_file`), under the turn that `install` takes for the folder.
//!
//! Where a script was put is not kept anywhere, so it is looked for where `install` would choose today (`plan`), in the folder that the marked
//! `fpath=(...)` line names, in `~/.zsh/completions` and in the folders of zsh's `fpath` that the caller gives. `--dir` looks in that folder only.
//! PowerShell's profile is the person's and is never written, so only its file is taken out and the line that loads it is said.
//!
//! The words are plain English, as those of every verb of the command line are.

use super::{MARKER, Plan, Shell, plan, under};
use std::io::Write;
use std::ops::Range;
use std::path::{Path, PathBuf};

/// The shells that there are scripts for, in the order that a run over all of them goes.
pub const SHELLS: [Shell; 4] = [Shell::Zsh, Shell::Bash, Shell::Fish, Shell::PowerShell];

/// How many lines `install` writes under `MARKER` for a shell: zsh puts its folder in the `fpath` and starts `compinit`, bash sources the script, and
/// fish and PowerShell have no rc file written.
pub fn lines_under_the_marker(shell: Shell) -> usize {
    match shell {
        Shell::Zsh => 2,
        Shell::Bash => 1,
        Shell::Fish | Shell::PowerShell => 0,
    }
}

/// Whether `line` is the `at`th (from 0) that `install` writes under `MARKER` for `shell`. The folder in the line of zsh and the script in the line of
/// bash are whatever `plan` chose for that person, so the line is known by its shape.
pub fn is_an_install_line(shell: Shell, at: usize, line: &str) -> bool {
    match (shell, at) {
        (Shell::Zsh, 0) => line.starts_with("fpath=(") && line.ends_with(" $fpath)"),
        (Shell::Zsh, 1) => line == "autoload -Uz compinit && compinit",
        (Shell::Bash, 0) => {
            let Some((shown, sourced)) = line.strip_prefix("[ -f ").and_then(|rest| rest.split_once(" ] && . ")) else {
                return false;
            };
            shown == sourced && shown.ends_with("/cursio")
        }
        _ => false,
    }
}

/// The folder that the first line of a block of zsh names: `fpath=(~/.zsh/completions $fpath)` is `~/.zsh/completions`.
fn folder_of_line(home: &Path, line: &str) -> Option<PathBuf> {
    let shown = line.strip_prefix("fpath=(")?.strip_suffix(" $fpath)")?;
    Some(match shown.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(shown),
    })
}

/// What was found of the blocks that `install` added to an rc file.
#[derive(Debug, PartialEq, Eq)]
struct Blocks {
    /// The bytes to cut, in order: each block with the one blank line that `install` put before it.
    cuts: Vec<Range<usize>>,
    /// The first line under the comment of each block, which names the folder that zsh was told about.
    first_lines: Vec<String>,
    /// The lines (from 1) of a comment of `install` that has no lines of `install` under it.
    edited: Vec<usize>,
}

/// The lines of `bytes` as ranges that each end after their line end (a last line may have none).
fn line_ranges(bytes: &[u8]) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    while start < bytes.len() {
        let end = bytes[start..].iter().position(|byte| *byte == b'\n').map_or(bytes.len(), |at| start + at + 1);
        lines.push(start..end);
        start = end;
    }
    lines
}

/// The text of a line without its end (`\n` or `\r\n`), when it is text.
fn line_text(bytes: &[u8], range: &Range<usize>) -> Option<String> {
    let line = std::str::from_utf8(&bytes[range.clone()]).ok()?;
    Some(line.trim_end_matches('\n').trim_end_matches('\r').to_string())
}

/// The blocks of `install` in the bytes of an rc file. A file that is not UTF-8 is read as bytes: a line that is not text is never one of Cursio's.
fn blocks_in(shell: Shell, bytes: &[u8]) -> Blocks {
    let lines = line_ranges(bytes);
    let text: Vec<Option<String>> = lines.iter().map(|range| line_text(bytes, range)).collect();
    let wanted = lines_under_the_marker(shell);
    let mut found = Blocks { cuts: Vec::new(), first_lines: Vec::new(), edited: Vec::new() };
    let mut at = 0;
    while at < lines.len() {
        if text[at].as_deref() != Some(MARKER) {
            at += 1;
            continue;
        }
        let whole = wanted > 0
            && (0..wanted).all(|under| text.get(at + 1 + under).and_then(Option::as_deref).is_some_and(|line| is_an_install_line(shell, under, line)));
        if !whole {
            found.edited.push(at + 1);
            at += 1;
            continue;
        }
        // The one empty line that `install` put in front of its comment, and no other.
        let first = if at > 0 && text[at - 1].as_deref() == Some("") { at - 1 } else { at };
        found.cuts.push(lines[first].start..lines[at + wanted].end);
        found.first_lines.push(text[at + 1].clone().unwrap_or_default());
        at += wanted + 1;
    }
    found
}

/// `bytes` without the `cuts`, which are in order and do not overlap.
fn without(bytes: &[u8], cuts: &[Range<usize>]) -> Vec<u8> {
    let mut kept = Vec::with_capacity(bytes.len());
    let mut from = 0;
    for cut in cuts {
        kept.extend_from_slice(&bytes[from..cut.start]);
        from = cut.end;
    }
    kept.extend_from_slice(&bytes[from..]);
    kept
}

/// What one run looked at and did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// What was taken out, and in a dry run what would be.
    pub taken: usize,
    /// What was found and left alone, each with the reason, because it is the person's.
    pub left: Vec<String>,
    /// What could not be taken out, each as the words that follow `not done:`.
    pub failed: Vec<String>,
}

/// What a person asked for.
pub struct Ask<'a> {
    /// The shells, all four when none was named.
    pub shells: &'a [Shell],
    /// Whether one was named, which is told when it has nothing to take out.
    pub named: bool,
    /// The one folder to look in, with no rc file touched (`--dir`).
    pub folder: Option<&'a Path>,
    /// Says what would be taken out and takes nothing.
    pub dry: bool,
    /// Whether the run ends with a line of its own (nothing to take out, or a dry run). `cursio uninstall` has its own words for both, and asks for none.
    pub summary: bool,
}

/// What stands at a place where a script may be.
enum Script {
    /// A plain file with Cursio's line in its head for this shell.
    Ours,
    /// Something else that is there, and why it is left.
    Left(String),
    Absent,
}

fn script_at(shell: Shell, file: &Path) -> Script {
    let Ok(meta) = std::fs::symlink_metadata(file) else {
        return Script::Absent;
    };
    if meta.file_type().is_symlink() {
        return Script::Left("it is a link, and a link is yours".to_string());
    }
    if !meta.is_file() {
        return Script::Left("it is not a file".to_string());
    }
    let mut head = vec![0u8; 4096];
    let read = std::fs::File::open(file).and_then(|mut open| std::io::Read::read(&mut open, &mut head));
    match read {
        Ok(count) if String::from_utf8_lossy(&head[..count]).contains(&format!("# Made by `cursio completions {}`", shell.word())) => Script::Ours,
        Ok(_) => Script::Left("it is not a script that Cursio made".to_string()),
        Err(error) => Script::Left(format!("cannot read it: {}", crate::io_words::why(&error))),
    }
}

/// The places where the script of `shell` may be, in order and with none twice: where `plan` puts it for this person, and for zsh also the folders
/// that the `fpath=(...)` lines of `install` name, `~/.zsh/completions` and the folders of zsh's `fpath`.
fn candidates(shell: Shell, standing: &Plan, zsh_folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut places = vec![standing.file.clone()];
    if shell == Shell::Zsh {
        places.extend(zsh_folders.iter().map(|dir| dir.join("_cursio")));
    }
    let mut seen: Vec<PathBuf> = Vec::new();
    places.retain(|place| {
        let new = !seen.contains(place);
        seen.push(place.clone());
        new
    });
    places
}

/// The verb that tells of one thing taken out.
fn took(dry: bool) -> &'static str {
    if dry { "Would take out" } else { "Took out" }
}

/// Takes out what `install` put in place, or says what it would. Says each thing on `out`, and the next is looked at whatever the one before did.
/// `fpath` is the folders of zsh's `fpath` (asked of zsh by the caller, which is slow, and only where zsh is asked for).
pub fn run(ask: &Ask, home: &Path, fpath: &[PathBuf], out: &mut dyn Write) -> Outcome {
    let mut outcome = Outcome::default();
    for &shell in ask.shells {
        // Where `install` would put it with no machine asked: the same function, so that this cannot look elsewhere than install writes.
        let standing = plan(shell, home, ask.folder, &[], &|_| false);
        let mut zsh_folders: Vec<PathBuf> = Vec::new();
        if let Some(rc) = standing.rc.as_ref().filter(|_| ask.folder.is_none()) {
            blocks_of_file(ask, shell, home, &rc.file, &mut zsh_folders, &mut outcome, out);
        }
        if shell == Shell::Zsh && ask.folder.is_none() {
            zsh_folders.push(home.join(".zsh").join("completions"));
            zsh_folders.extend(fpath.iter().cloned());
        }
        for file in candidates(shell, &standing, &zsh_folders) {
            let shown = under(home, &file.display().to_string());
            match script_at(shell, &file) {
                Script::Absent => {}
                Script::Left(why) => {
                    let _ = writeln!(out, "Left {shown}: {why}");
                    outcome.left.push(format!("{shown}: {why}"));
                }
                Script::Ours => {
                    let gone = if ask.dry { Ok(()) } else { std::fs::remove_file(&file) };
                    match gone {
                        Ok(()) => {
                            let _ = writeln!(out, "{} the {} completions: {shown}", took(ask.dry), shell.word());
                            outcome.taken += 1;
                        }
                        Err(error) => {
                            let words = crate::io_words::cannot("remove", &shown, &error);
                            let _ = writeln!(out, "Not done: {words}");
                            outcome.failed.push(words);
                        }
                    }
                    if shell == Shell::PowerShell {
                        let _ = writeln!(
                            out,
                            "PowerShell's profile is yours and `completions install` never wrote it: a line in it that loads {shown} is yours to take out ($PROFILE is its path)"
                        );
                    }
                }
            }
        }
    }
    if !ask.summary {
        return outcome;
    }
    if outcome.taken == 0 && outcome.left.is_empty() && outcome.failed.is_empty() {
        let which = if ask.named { format!("{} ", ask.shells[0].word()) } else { String::new() };
        let _ = writeln!(out, "Nothing to take out: no {which}completions of Cursio's are in place.");
    } else if ask.dry && outcome.taken > 0 {
        let _ = writeln!(out, "Nothing was taken out: this was a dry run.");
    }
    outcome
}

/// The block of `install` in one rc file: looked for, said and taken out. The folders that zsh was told of go into `folders`.
fn blocks_of_file(ask: &Ask, shell: Shell, home: &Path, file: &Path, folders: &mut Vec<PathBuf>, outcome: &mut Outcome, out: &mut dyn Write) {
    let shown = under(home, &file.display().to_string());
    let bytes = match crate::os_fs::read_their_bytes(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => {
            let words = crate::io_words::cannot_at("read", file, &error);
            let _ = writeln!(out, "Not done: {words}");
            outcome.failed.push(words);
            return;
        }
    };
    let blocks = blocks_in(shell, &bytes);
    folders.extend(blocks.first_lines.iter().filter_map(|line| folder_of_line(home, line)));
    for line in &blocks.edited {
        let why = format!("line {line} is the comment of `completions install`, but the lines under it are not the ones it writes, so they are yours");
        let _ = writeln!(out, "Left {shown}: {why}");
        outcome.left.push(format!("{shown}: {why}"));
    }
    if blocks.cuts.is_empty() {
        return;
    }
    let under_it = match lines_under_the_marker(shell) {
        1 => "line".to_string(),
        many => format!("{many} lines"),
    };
    let words = format!("the comment and the {under_it} under it that `cursio completions install` added to {shown}");
    let cut = if ask.dry { Ok(blocks.cuts.len()) } else { take_block(file, shell) };
    match cut {
        Ok(0) => {}
        Ok(count) => {
            let _ = writeln!(out, "{} {words}", took(ask.dry));
            outcome.taken += count;
        }
        Err(words) => {
            let _ = writeln!(out, "Not done: {words}");
            outcome.failed.push(words);
        }
    }
}

/// Cuts the blocks out of the file, which is read again under the turn for its folder (a second `install` or `uninstall` may have changed it while
/// this one looked) and written back whole, through a link, with the mode it has. How many blocks were cut.
fn take_block(file: &Path, shell: Shell) -> Result<usize, String> {
    let _turn = crate::install::hold(file);
    let bytes = crate::os_fs::read_their_bytes(file).map_err(|error| crate::io_words::cannot_at("read", file, &error))?;
    let blocks = blocks_in(shell, &bytes);
    if blocks.cuts.is_empty() {
        return Ok(0);
    }
    let meta = std::fs::metadata(file).map_err(|error| crate::io_words::cannot_at("read", file, &error))?;
    // A file that the person made read-only is read-only: it is not written over by a rename into its folder.
    if meta.permissions().readonly() {
        return Err(crate::io_words::cannot_at("write", file, &std::io::Error::from(std::io::ErrorKind::PermissionDenied)));
    }
    use crate::os_fs::PermissionsExt as _;
    let mode = meta.permissions().mode() & 0o7777;
    crate::atomic_file::write(file, &without(&bytes, &blocks.cuts), crate::atomic_file::Mode::Exact(mode))
        .map_err(|error| crate::io_words::cannot_at("write", file, &error))?;
    Ok(blocks.cuts.len())
}

#[cfg(test)]
mod tests;
