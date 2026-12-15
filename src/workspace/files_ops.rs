//! Copy, Paste and Move to Trash for a file or a folder of the Files tree (`b3369`). Copy keeps the address
//! of one file or folder, Paste puts a copy of it in the folder that the menu was opened on (or beside the file), and Move to Trash hands it to the system's own Trash.
//! What a person could lose is the thing that none of them does: nothing is removed for good here (the Trash can give a file back), a paste never writes over what is
//! there (the copy takes ` copy`, ` copy 2` ... after the name, as Finder's does), and a folder is never copied into itself.
//!
//! The work is done off the window's thread (a folder may be large) and the panel looks again when it ends. These lines are for the files of this Mac: what is on another
//! Computer is not copied or trashed from here (it is brought here first), so `far` has none of them.

use super::*;
use std::ffi::{OsStr, OsString};
use std::io;

/// How many names ` copy`, ` copy 2` ... are tried before a paste gives up on finding a free one.
const MOST_COPIES: u32 = 1000;

/// What a copy's name has after the name it was made from, as a copy in Finder does (`notes copy.txt`, `notes copy 2.txt`): a name of a file that is made, which does not
/// change with the window's language, so that a person who works in two languages does not meet two spellings.
const COPY: &str = " copy";

/// Why a paste or a move to the Trash did not happen.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Trouble {
    /// What was copied is not there any more.
    Gone,
    /// The folder to paste into is not there any more.
    NoFolder,
    /// A folder pasted into itself, or into a folder inside it.
    IntoItself,
    /// The system said no or failed: a sentence, made when it happened (it names the file and says the cause).
    Failed(String),
}

impl Trouble {
    pub(super) fn words(&self) -> String {
        match self {
            Trouble::Gone => tr!("What was copied is not there any more.").to_string(),
            Trouble::NoFolder => tr!("The folder to paste into is not there any more.").to_string(),
            Trouble::IntoItself => tr!("A folder is not copied into itself.").to_string(),
            Trouble::Failed(words) => words.clone(),
        }
    }

    /// A paste that the system refused, in the words of its cause.
    fn not_pasted(from: &Path, error: &io::Error) -> Trouble {
        Trouble::Failed(tr_f!("{name} was not pasted: {why}.", name = shown(from), why = crate::io_words::why_at(from, error)))
    }

    /// A copy that stopped: where the thing that was pasted is a folder, the entry in it that stopped the copy is named, with the path from the folder, so that the sentence does not blame the whole.
    fn stopped(from: &Path, stopped: Stopped) -> Trouble {
        match stopped.at {
            None => Trouble::not_pasted(from, &stopped.error),
            Some(at) => {
                let inside = at.strip_prefix(from).unwrap_or(&at).display().to_string();
                Trouble::Failed(tr_f!("{name} was not pasted: {inside}: {why}.", name = shown(from), inside = inside, why = crate::io_words::why_at(&at, &stopped.error)))
            }
        }
    }
}

/// Where a copy stopped and why: `at` is the entry below the pasted folder that could not be copied, none where it is the pasted thing itself.
struct Stopped {
    at: Option<PathBuf>,
    error: io::Error,
}

impl From<io::Error> for Stopped {
    fn from(error: io::Error) -> Stopped {
        Stopped { at: None, error }
    }
}

/// The name of a file or a folder as a sentence says it: its last name, with the middle left out of one that is very long.
pub(super) fn shown(path: &Path) -> String {
    let name = path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
    crate::graphemes::middle(&name, 40)
}

/// The lines of the menu of a file or a folder that come after the ones that copy its path: the address of a file on its site, then Copy, Paste (only once something
/// was copied) and Move to Trash (only where the system has a Trash that can be reached: a Mac). The label, the name that the probes know it by, and what it does,
/// as `files_menu_items` has them.
pub(super) fn more_items(dir: bool, far: bool, copied: bool) -> Vec<(String, String, FilesDo)> {
    if far {
        return Vec::new();
    }
    let item = |label: &str, key: &str, what: FilesDo| (label.to_string(), key.to_string(), what);
    let mut items = Vec::new();
    if !dir {
        items.push(item(tr!("Copy remote URL"), "copy-remote-url", FilesDo::CopyRemoteUrl));
    }
    items.push(item(tr!("Copy"), "copy-file", FilesDo::CopyFile));
    if copied {
        items.push(item(tr!("Paste"), "paste-file", FilesDo::PasteFile));
    }
    items.extend(trash_items());
    items
}

#[cfg(target_os = "macos")]
fn trash_items() -> Vec<(String, String, FilesDo)> {
    vec![(tr!("Move to Trash").to_string(), "trash".to_string(), FilesDo::Trash)]
}

/// Windows has a Recycle Bin that the standard library cannot reach, so it has no line: nothing is offered that would remove a file for good.
#[cfg(not(target_os = "macos"))]
fn trash_items() -> Vec<(String, String, FilesDo)> {
    Vec::new()
}

/// A name for what is pasted into `dir` that nothing has: its own name when that is free, and else the name with ` copy` after it (before the extension of a file), then
/// ` copy 2`, ` copy 3` ... The name is never one that is there, a link that leads nowhere included.
pub(super) fn free_name(dir: &Path, name: &OsStr, folder: bool) -> io::Result<PathBuf> {
    let plain = dir.join(name);
    if !taken(&plain) {
        return Ok(plain);
    }
    // A folder has no extension: the dot in `v1.2` is part of its name.
    let path = Path::new(name);
    let (stem, extension) = if folder { (name, None) } else { (path.file_stem().unwrap_or(name), path.extension()) };
    for number in 1..=MOST_COPIES {
        let mut candidate: OsString = stem.to_os_string();
        candidate.push(COPY);
        if number > 1 {
            candidate.push(format!(" {number}"));
        }
        if let Some(extension) = extension {
            candidate.push(".");
            candidate.push(extension);
        }
        let candidate = dir.join(candidate);
        if !taken(&candidate) {
            return Ok(candidate);
        }
    }
    Err(io::Error::other(tr!("it has too many copies here already")))
}

fn taken(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// Puts a copy of `from` (a file, a link or a folder with all that is in it) into the folder `into`, under a name that is free there, and says where it is. A link is
/// copied as a link and never followed, so that a folder that links to its own parent is not copied for ever and a link out of the project stays a link. A copy that
/// failed half way leaves what it made: nothing here removes a file. Where the account may not make a link (Windows without Developer Mode, for an account that is no administrator) a link is
/// made as what can be made without the right: a junction for a link to a folder and a copy of the file for a link to one (`os_fs::link_or_stand_in`), and the answer has each of those, so
/// that the paste can say it.
pub(super) fn paste_noted(from: &Path, into: &Path) -> Result<(PathBuf, Vec<crate::os_fs::Linked>), Trouble> {
    let meta = match std::fs::symlink_metadata(from) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(Trouble::Gone),
        Err(error) => return Err(Trouble::not_pasted(from, &error)),
    };
    if !std::fs::metadata(into).is_ok_and(|meta| meta.is_dir()) {
        return Err(Trouble::NoFolder);
    }
    if meta.is_dir()
        && let (Ok(source), Ok(target)) = (crate::os_fs::canonical(from), crate::os_fs::canonical(into))
        && crate::os_fs::is_within(&target, &source)
    {
        return Err(Trouble::IntoItself);
    }
    let name = from.file_name().ok_or(Trouble::Gone)?;
    let to = free_name(into, name, meta.is_dir()).map_err(|error| Trouble::not_pasted(from, &error))?;
    let mut stood_in = Vec::new();
    copy_all(from, &to, &mut stood_in).map_err(|stopped| Trouble::stopped(from, stopped))?;
    Ok((to, stood_in))
}

/// `paste_noted` for the places that want the path and no more.
#[cfg(test)]
pub(super) fn paste(from: &Path, into: &Path) -> Result<PathBuf, Trouble> {
    paste_noted(from, into).map(|(made, _)| made)
}

/// The folder that a paste onto the row `target` goes into: the row itself when it is a folder, the folder beside it when it is a file, and none when the row has gone since the
/// list was drawn. It asks the disk, so it is only asked on the thread that makes the paste (`paste_onto`) and never on the window's own.
fn paste_place(target: &Path) -> Option<PathBuf> {
    match std::fs::metadata(target) {
        Ok(meta) if meta.is_dir() => Some(target.to_path_buf()),
        Ok(_) => Some(target.parent().map_or_else(|| target.to_path_buf(), Path::to_path_buf)),
        Err(_) => None,
    }
}

/// `paste_noted` onto the row `target` of the list: into it when it is a folder, beside it when it is a file (`paste_place`).
pub(super) fn paste_onto_noted(from: &Path, target: &Path) -> Result<(PathBuf, Vec<crate::os_fs::Linked>), Trouble> {
    let into = paste_place(target).ok_or(Trouble::NoFolder)?;
    paste_noted(from, &into)
}

/// `paste_onto_noted` for the places that want the path and no more.
#[cfg(test)]
pub(super) fn paste_onto(from: &Path, target: &Path) -> Result<PathBuf, Trouble> {
    paste_onto_noted(from, target).map(|(made, _)| made)
}

/// `from` as `to`, which is not there yet. A link is made as a link, and where the account may not make one as what stands in for it (`os_fs::link_or_stand_in`), which `stood_in` is
/// given: a link to a file is copied from where it leads, wherever that is, as the person asked for the link to be copied and can see it.
fn copy_all(from: &Path, to: &Path, stood_in: &mut Vec<crate::os_fs::Linked>) -> Result<(), Stopped> {
    let kind = std::fs::symlink_metadata(from)?.file_type();
    if kind.is_symlink() {
        // A target that is a relative path leads from the folder of the link that is copied, and a junction is made to the place that it leads to.
        let how = crate::os_fs::link_or_stand_in(&std::fs::read_link(from)?, to, from.parent().unwrap_or(from), None)?;
        if how != crate::os_fs::Linked::Symbolic {
            stood_in.push(how);
        }
        Ok(())
    } else if kind.is_dir() {
        std::fs::create_dir(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let inside = entry.path();
            // What stopped the copy is the deepest entry that could not be copied: the first one to say so keeps its place.
            copy_all(&inside, &to.join(entry.file_name()), stood_in).map_err(|stopped| Stopped { at: stopped.at.or(Some(inside)), ..stopped })?;
        }
        // The folder is given what the original has once it is full, so that a folder that may not be written into is still copied whole. A system that
        // will not take the mode (an access list that says otherwise) leaves the folder with the mode that a new one has, which is no reason to say the paste failed.
        if let Ok(original) = std::fs::metadata(from) {
            let _ = std::fs::set_permissions(to, original.permissions());
        }
        Ok(())
    } else if kind.is_file() {
        Ok(copy_file(from, to)?)
    } else {
        // A socket, a pipe or a device is told as what it is, and anything else as what it is not.
        Err(io::Error::other(crate::io_words::kind_words(&kind).unwrap_or(tr!("it is not a file or a folder"))).into())
    }
}

/// The bytes and the mode of the file `from` as the file `to`, which is not there yet: the name is taken with `create_new`, so that a file, or a link, that has come to
/// `to` since `free_name` looked is never written over and never written through (`std::fs::copy` opens its target to create or empty it, and follows a link that is there).
pub(super) fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    let mut source = std::fs::File::open(from)?;
    let mut target = std::fs::OpenOptions::new().write(true).create_new(true).open(to)?;
    io::copy(&mut source, &mut target)?;
    target.set_permissions(source.metadata()?.permissions())
}

/// What a paste says when it is over: `Pasted notes.txt.`, and after it what the links in it were made as where the account may not make a link (`io_words::stood_in_words`).
pub(super) fn pasted_words(made: &Path, stood_in: &[crate::os_fs::Linked]) -> String {
    let said = tr_f!("Pasted {name}.", name = shown(made));
    match crate::io_words::stood_in_words(stood_in) {
        links if links.is_empty() => said,
        links => format!("{said} {links}."),
    }
}

/// The call that moves a path to the Trash: the system's own, or a stand-in that a test puts in its place. It says in a sentence why when it could not.
#[cfg(target_os = "macos")]
pub(super) type TrashCall = fn(&Path) -> Result<(), String>;

/// Moves what is at `path` to the Trash with `how`, and says in a sentence why when it could not.
#[cfg(target_os = "macos")]
pub(super) fn trash(path: &Path, how: TrashCall) -> Result<(), Trouble> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(Trouble::Failed(tr_f!("{name} is not there any more.", name = shown(path))));
        }
        Err(error) => {
            return Err(Trouble::Failed(tr_f!("{name} was not moved to the Trash: {why}.", name = shown(path), why = crate::io_words::why_at(path, &error))));
        }
    }
    how(path).map_err(|why| Trouble::Failed(tr_f!("{name} was not moved to the Trash: {why}.", name = shown(path), why = why)))
}

impl Workspace {
    /// The lines that the menu of `path` has after those that copy its path (`more_items`), by what is copied now.
    pub(super) fn files_more_items(&self, dir: bool, far: bool) -> Vec<(String, String, FilesDo)> {
        more_items(dir, far, self.files.copied.is_some())
    }

    /// Copy: the file or the folder is kept for Paste.
    pub(super) fn files_copy(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let words = tr_f!("Copied {name}. Paste it into a folder.", name = shown(&path));
        self.files.copied = Some(path);
        self.say_here(words, false, cx);
    }

    /// Paste: what was copied goes into `target` when that is a folder, and into the folder of `target` when it is a file.
    pub(super) fn files_paste(&mut self, target: PathBuf, cx: &mut Context<Self>) {
        let Some(from) = self.files.copied.clone() else {
            self.say_here(tr!("Nothing was copied yet: copy a file or a folder first.").to_string(), true, cx);
            return;
        };
        // A row that is a folder takes the paste into it; a file's takes it beside the file; a row of a folder that went since the list was drawn takes nothing. Which of them it is is
        // asked of its disk with the paste, on a thread of its own: a row on a mount that does not answer would hold the window here.
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { paste_onto_noted(&from, &target) }).await;
            let _ = this.update(cx, |this, cx| this.files_pasted(done, cx));
        })
        .detach();
    }

    /// What the panel does when a paste is over: the copy is shown in its place, and said, or the trouble is.
    fn files_pasted(&mut self, done: Result<(PathBuf, Vec<crate::os_fs::Linked>), Trouble>, cx: &mut Context<Self>) {
        match done {
            Ok((made, stood_in)) => {
                self.files_show_new(&made, cx);
                self.say_here(pasted_words(&made, &stood_in), false, cx);
            }
            Err(trouble) => self.say_here_error(trouble.words(), cx),
        }
        cx.notify();
    }

    /// The tree reads its open folders again (a folder that was open has the copy in its listing only now), opens the folder that has the copy, and brings the copy into view, as
    /// a file that was made in the panel is (`new_make`): the list that shows only what has changed would not show it until git has looked.
    fn files_show_new(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.files.changed_only = false;
        if let Some(tree) = self.files.tree.as_mut() {
            tree.refresh();
            if let Some(folder) = path.parent() {
                tree.reveal(folder);
            }
        }
        if let Some(line) = self.files.tree.as_ref().and_then(|tree| tree.line_of(path)) {
            self.scroll_files_to(line, cx);
        }
    }

    /// Move to Trash: the file or the folder goes to the system's Trash, where the person can take it back.
    #[cfg(target_os = "macos")]
    pub(super) fn files_trash(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        // The folder of the project is what the list hangs from: it is not moved out from under it.
        if self.files.tree.as_ref().is_some_and(|tree| tree.root() == path.as_path()) {
            self.say_here(tr!("The project folder is not moved to the Trash from its own list.").to_string(), true, cx);
            return;
        }
        let how = self.files.trash_with.unwrap_or(crate::macos::trash_item);
        cx.spawn_in(window, async move |this, cx| {
            let named = path.clone();
            let done = cx.background_executor().spawn(async move { trash(&path, how) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.files_trashed(&named, done, window, cx));
        })
        .detach();
    }

    /// What the panel does when the move to the Trash is over: what was shown of the thing is put away, the tree looks again, and it is said.
    #[cfg(target_os = "macos")]
    fn files_trashed(&mut self, path: &Path, done: Result<(), Trouble>, window: &mut Window, cx: &mut Context<Self>) {
        match done {
            Ok(()) => {
                // A file that was read, picked or copied is not there any more, nor is anything that was in a folder that went.
                if self.preview_subject().is_some_and(|(shown, _)| crate::os_fs::is_within(&shown, path)) {
                    self.preview_close(window, cx);
                }
                self.files.card.chosen.retain(|picked| !crate::os_fs::is_within(picked, path));
                if self.files.copied.as_deref().is_some_and(|copied| crate::os_fs::is_within(copied, path)) {
                    self.files.copied = None;
                }
                if let Some(tree) = self.files.tree.as_mut() {
                    tree.refresh();
                }
                self.say_here(tr_f!("Moved {name} to the Trash.", name = shown(path)), false, cx);
            }
            Err(trouble) => self.say_here_error(trouble.words(), cx),
        }
        cx.notify();
    }
}
