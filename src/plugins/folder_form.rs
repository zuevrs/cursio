//! The extension of an agent that reads it as a FOLDER of files where an older line reads one file (`vendors::extension::FolderForm`).
//!
//! OpenCode 2 runs the server part of a plugin in a service that has no terminal, so a plugin of one file never tells the pane how the agent is; it reads the part
//! that runs in its own screen only from a folder (`plugins/cursio`) that has the server part (`index.js`) beside it. OpenCode 1 reads `plugins/cursio.js` and no folder.
//! Which one is put in is a fact about the program on the computer (`Which::in_a_folder`), and the one that is not wanted is taken out when it is Cursio's, so that
//! a program that reads both does not tell the pane twice.

use super::*;
use crate::vendors::extension::FolderForm;

impl Which {
    /// The folder form of the extension that the card has, where it has one.
    fn folder_form(self) -> Option<&'static FolderForm> {
        self.extension().folder_form.as_ref()
    }

    /// Whether the card has a folder form at all.
    pub(crate) fn has_a_folder_form(self) -> bool {
        self.folder_form().is_some()
    }

    /// Whether the program that is on this computer reads the extension as a folder: the card has the form and says, by what the program is, that this one does.
    pub(crate) fn in_a_folder(self) -> bool {
        self.has_a_folder_form() && self.spec().hooks.is_some_and(|hooks| hooks.extension_in_a_folder())
    }

    /// Where the folder form is in the agent's own folder and what each of its files says, for `cursio hooks show`; none for a card that has no such form.
    pub(crate) fn form_listing(self) -> Option<(PathBuf, &'static [(&'static str, &'static str)])> {
        Some((self.form_folder_in(&self.folder())?, self.folder_form()?.files))
    }

    /// The folder of the form, in a folder of the agent's.
    fn form_folder_in(self, folder: &Path) -> Option<PathBuf> {
        self.folder_form().map(|form| form.folder_rel.iter().fold(folder.to_path_buf(), |path, part| path.join(part)))
    }

    /// Each file of the form, where it is and what it says.
    fn form_files_in(self, folder: &Path) -> Vec<(PathBuf, &'static str)> {
        match (self.form_folder_in(folder), self.folder_form()) {
            (Some(base), Some(form)) => form.files.iter().map(|(name, text)| (base.join(name), *text)).collect(),
            _ => Vec::new(),
        }
    }
}

/// What one file of Cursio's is as it lies.
enum Part {
    Missing,
    /// Cursio's, and `current` says what this Cursio puts there.
    Ours { current: bool },
    /// Cursio's mark and a text that is not what this Cursio puts: a person changed it, and it is left as it is.
    Edited,
    Foreign,
    Unreadable(String),
}

fn part(path: &Path, source: &str) -> Part {
    match read(path) {
        Err(problem) => Part::Unreadable(problem),
        Ok(None) => Part::Missing,
        Ok(Some(text)) => match mine(&text, source) {
            Mine::Current => Part::Ours { current: true },
            Mine::Older => Part::Ours { current: false },
            Mine::Edited => Part::Edited,
            Mine::Not => Part::Foreign,
        },
    }
}

fn parts_of(which: Which, folder: &Path) -> Vec<(PathBuf, &'static str, Part)> {
    which.form_files_in(folder).into_iter().map(|(path, text)| {
        let state = part(&path, text);
        (path, text, state)
    }).collect()
}

fn foreign(path: &Path) -> String {
    format!("{} is somebody else's file, not Cursio's; it is left as it is (move it away, and Cursio puts its own)", path.display())
}

/// What stops the folder from being read or written: a file that cannot be read, one that is somebody else's, or one that a person changed.
fn problem_of(parts: &[(PathBuf, &'static str, Part)]) -> Option<String> {
    parts.iter().find_map(|(path, _, state)| match state {
        Part::Unreadable(problem) => Some(problem.clone()),
        Part::Foreign => Some(foreign(path)),
        Part::Edited => Some(edited_words(&path.display().to_string())),
        _ => None,
    })
}

/// Whether the file of the OTHER form, the one file of the older line, is Cursio's: it is a leftover that a program of the new line does not need and that a program
/// which reads both would tell the pane twice from.
fn one_file_is_ours(which: Which, folder: &Path) -> bool {
    matches!(part(&which.file_in(folder), which.source()), Part::Ours { .. })
}

/// How the folder form stands: `Yes` when every file is what this Cursio puts, `No` when none is there, and `Old` for anything between, which includes the one file
/// of the older line that is still there.
pub(super) fn hooked(which: Which, folder: &Path) -> (Hooked, String) {
    let place = which.form_folder_in(folder).map(|base| shown(&base)).unwrap_or_default();
    if !folder.exists() {
        return (Hooked::NotHere, place);
    }
    let parts = parts_of(which, folder);
    if let Some(problem) = problem_of(&parts) {
        return (Hooked::Unreadable(problem), place);
    }
    let all_current = parts.iter().all(|(_, _, state)| matches!(state, Part::Ours { current: true }));
    let none_there = parts.iter().all(|(_, _, state)| matches!(state, Part::Missing));
    let leftover = one_file_is_ours(which, folder);
    let state = match (all_current, none_there, leftover) {
        (true, _, false) => Hooked::Yes,
        (_, true, false) => Hooked::No,
        _ => Hooked::Old,
    };
    (state, place)
}

/// `status` and `install` for the folder form.
pub(super) fn command(verb: &str, which: Which, folder: &Path, dry: bool) -> (Vec<String>, Option<String>) {
    let Some(base) = which.form_folder_in(folder) else { return (Vec::new(), None) };
    let place = shown(&base);
    let parts = parts_of(which, folder);
    if let Some(problem) = problem_of(&parts) {
        return (Vec::new(), Some(problem));
    }
    let single = which.file_in(folder);
    let leftover = one_file_is_ours(which, folder);
    let current = parts.iter().all(|(_, _, state)| matches!(state, Part::Ours { current: true }));
    let some_there = parts.iter().any(|(_, _, state)| matches!(state, Part::Ours { .. }));
    if verb == "status" {
        let line = match (current, some_there || leftover) {
            (true, _) if !leftover => format!("installed in {place}"),
            (_, true) => format!("an older Cursio's extension is in {place}; `cursio hooks install {}` brings it up to date", which.word()),
            _ => format!("no extension in {place}"),
        };
        return (vec![line], None);
    }
    if current && !leftover {
        return (vec![format!("{place} already has Cursio's extension")], None);
    }
    let older = some_there || leftover;
    if dry {
        let lines: usize = parts.iter().map(|(_, text, _)| text.lines().count()).sum();
        let mut said = vec![format!("would write {place}: {}, {} (nothing was written)", crate::figures::counted_en(parts.len(), "file", "files"), crate::figures::counted_en(lines, "line", "lines"))];
        if leftover {
            said.push(format!("would remove {} (nothing was removed)", shown(&single)));
        }
        return (said, None);
    }
    for (path, text, state) in &parts {
        if matches!(state, Part::Ours { current: true }) {
            continue;
        }
        if let Err(error) = write(path, text) {
            return (Vec::new(), Some(crate::io_words::cannot("write", path.display(), &error)));
        }
    }
    let mut said = vec![if older {
        format!("replaced an older Cursio's extension in {place}")
    } else {
        format!("put Cursio's extension in {place} (a new folder)")
    }];
    if leftover {
        let _held = crate::install::hold(&single);
        if let Err(error) = std::fs::remove_file(&single) {
            return (Vec::new(), Some(crate::io_words::cannot("remove", single.display(), &error)));
        }
        said.push(format!("took the one-file form out of {} (this OpenCode reads the folder)", shown(&single)));
    }
    said.push(format!("({}: it counts from its next session)", which.when_read()));
    (said, None)
}

/// `uninstall` for an agent that has the folder form: both forms go, whichever one stands, and what is not Cursio's stays.
pub(super) fn uninstall(which: Which, folder: &Path, dry: bool) -> (Vec<String>, Option<String>) {
    let (single_said, problem) = command_one_file("uninstall", which, folder, dry);
    if problem.is_some() {
        return (single_said, problem);
    }
    let (folder_said, problem) = take_out(which, folder, dry);
    if problem.is_some() {
        return (Vec::new(), problem);
    }
    if folder_said.is_empty() {
        return (single_said, None);
    }
    // What the one file said of finding none is not true of the two together.
    let kept = single_said.into_iter().filter(|line| !line.contains("has none of Cursio's")).collect::<Vec<_>>();
    (kept.into_iter().chain(folder_said).collect(), None)
}

/// The files of the folder form that are Cursio's, taken out, and the folder with them where nothing else is in it.
fn take_out(which: Which, folder: &Path, dry: bool) -> (Vec<String>, Option<String>) {
    let Some(base) = which.form_folder_in(folder) else { return (Vec::new(), None) };
    let parts = parts_of(which, folder);
    if let Some(problem) = problem_of(&parts) {
        return (Vec::new(), Some(problem));
    }
    let ours: Vec<&PathBuf> = parts.iter().filter(|(_, _, state)| matches!(state, Part::Ours { .. })).map(|(path, _, _)| path).collect();
    if ours.is_empty() {
        return (Vec::new(), None);
    }
    let place = shown(&base);
    if dry {
        return (vec![format!("would remove {place} (nothing was removed)")], None);
    }
    for path in ours {
        if let Err(error) = std::fs::remove_file(path) {
            return (Vec::new(), Some(crate::io_words::cannot("remove", path.display(), &error)));
        }
    }
    // Only an empty folder goes: a file of the person's own in it keeps it.
    let _ = std::fs::remove_dir(&base);
    (vec![format!("took Cursio's extension out of {place}")], None)
}

#[cfg(test)]
mod tests;
