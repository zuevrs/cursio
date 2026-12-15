//! A file as it was at a revision, in the viewer (`build100_g3`, t5). The viewer is the one that shows a file of the project (`preview.rs`): what
//! is different is where the text comes from, which is `git show REV:path` (`gitops::show`) and not the disk, and that nothing here is written or
//! looked at again (a file as a commit has it does not change with the folder). The head says `name @ abc1234`, a quiet line under it says
//! `path @ abc1234` and that it is read only, and the buttons that act on the file in the folder (adding it to a prompt, the editor, the menu
//! of the three dots) are not there: they would act on a file that is not this one.
//!
//! Two doors lead here: the palette's `Open file at revision...` (the file that is open in the viewer, then a list of `HEAD`, the branch the
//! project grows from and the last ten commits that touched the file: `gitops::revisions_of`), and the line `View at HEAD` in the menu of a file
//! that git says has changed (the Changes rows and the tree). A file that was not there then, a folder, a submodule, a file of more than 5 MB
//! and a revision git does not know are each said in a line, over the viewer, in plain words.

use super::*;
use crate::gitops::{self, Held};

/// The revision that a file is shown at (`Preview::at`).
pub(super) struct At {
    /// What was asked for, and what `gitops::file_at` is told: `HEAD`, the whole name of a branch, or a commit's hash.
    pub(super) rev: String,
    /// What a person calls it: `HEAD`, the branch's name, or the first seven characters of the hash.
    pub(super) label: String,
    /// The first seven characters of the commit it names, once the read has said which it is.
    pub(super) short: Option<String>,
}

impl At {
    pub(super) fn new(rev: &str) -> At {
        At { rev: rev.to_string(), label: label_of(rev), short: None }
    }

    /// `HEAD (abc1234)` for a name that is not the commit's own; the name alone for a commit's hash.
    fn said(&self) -> String {
        match &self.short {
            Some(short) if *short != self.label => format!("{} ({short})", self.label),
            _ => self.label.clone(),
        }
    }
}

/// What a person calls a revision: a commit's hash is its first seven characters, a branch is its short name, anything else is as it is
/// written (`HEAD`, `HEAD~2`), cut to a length a head can hold.
pub(super) fn label_of(rev: &str) -> String {
    if rev.len() >= 40 && rev.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return rev.chars().take(7).collect();
    }
    let name = ["refs/heads/", "refs/remotes/", "refs/tags/"].iter().find_map(|prefix| rev.strip_prefix(prefix)).unwrap_or(rev);
    crate::graphemes::head(name, 40).to_string()
}

/// What the viewer reads of one file at one revision, in the place where it is read (out of the way of the window): the first seven characters of the
/// commit when there is one, and the text of the file made into what is shown (as `shown_of` makes any file's), or the line that says why there is none.
/// A file that is not text is the card that says so; a file that did not exist then, a folder, a submodule, a file that is too big and a revision
/// that is not there are lines, each in its own words.
pub(super) fn read_revision(root: &Path, rel: &str, rev: &str, path: &Path) -> (Option<String>, Result<(u64, Shown), String>) {
    let label = label_of(rev);
    let at = match gitops::file_at(root, rev, rel) {
        Ok(at) => at,
        Err(error) => return (None, Err(tr_f!("It cannot be read: {why}.", why = ship::explain(&error).0))),
    };
    let short = (!at.short.is_empty()).then(|| at.short.clone());
    let read = match at.held {
        Held::File { size, bytes } => {
            // The viewer shows the first 2 MB and 20,000 lines of any file, from the disk or from a commit.
            let kept = &bytes[..bytes.len().min(disk::GLANCE_BYTES as usize)];
            Ok(shown_of(disk::glance_of_bytes(size, kept, disk::GLANCE_LINES), path))
        }
        Held::TooBig { size } => {
            Err(tr_f!("It is {size} at {label}: too big to be shown here (the most is {most}).", size = crate::figures::size_words(size), label = label, most = crate::figures::size_words(gitops::MOST_SHOWN)))
        }
        Held::Submodule => Err(tr_f!("At {label} this is a submodule: a commit of another project, and no file.", label = label)),
        Held::Folder => Err(tr_f!("At {label} this is a folder, not a file.", label = label)),
        Held::Missing => Err(tr_f!("This file did not exist at {label}.", label = label)),
        Held::NoRevision => Err(tr_f!("There is no revision {label} in this project.", label = label)),
    };
    (short, read)
}

impl Workspace {
    /// Opens the file `path` of the project as it was at the revision `rev` (`HEAD`, a branch's whole name, or a commit's hash). What is read is read out
    /// of the way of the window; until it has come the place says so. A file of another computer is not shown at a revision from here: the git there
    /// is not asked, and nothing is opened.
    pub(in crate::workspace) fn preview_open_at(&mut self, path: &Path, rev: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            self.say_here(tr!("A file of another computer is not shown at a revision from this window").to_string(), true, cx);
            return;
        }
        self.preview_open(path, window, cx);
        let Some(preview) = self.files.card.preview.as_mut().filter(|preview| preview.path == path) else { return };
        // It is the viewer of a file, made over for a file that is not on the disk now: the disk is not looked at again, no table is read from it,
        // and nothing that was picked or asked of a plugin is of this text.
        let (root, rel) = (preview.root.clone(), preview.rel.clone());
        preview.follow = None;
        preview.tabular = false;
        preview.picked = None;
        preview.hears = None;
        preview.shown = Shown::Reading;
        preview.at = Some(At::new(rev));
        let task = self.read_at(root, rel, path.to_path_buf(), rev.to_string(), cx);
        if let Some(preview) = self.files.card.preview.as_mut() {
            preview._reading = Some(task);
        }
        cx.notify();
    }

    /// Reads the file at the revision where git reads it, and puts it where the file's own state is kept when the viewer still shows that file at that
    /// revision.
    fn read_at(&mut self, root: PathBuf, rel: String, path: PathBuf, rev: String, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let (asked_root, asked_rel, asked_rev, named) = (root, rel, rev.clone(), path.clone());
            let (short, read) = cx.background_executor().spawn(async move { read_revision(&asked_root, &asked_rel, &asked_rev, &named) }).await;
            let _ = this.update(cx, |this, cx| {
                let Some(preview) = this.files.card.preview.as_mut().filter(|preview| preview.path == path && preview.at.as_ref().is_some_and(|at| at.rev == rev)) else {
                    return;
                };
                if let Some(at) = preview.at.as_mut() {
                    at.short = short;
                }
                match read {
                    Ok((size, shown)) => {
                        preview.size = size;
                        preview.set_file(shown);
                    }
                    Err(why) => {
                        preview.size = 0;
                        preview.set_file(Shown::Said(why));
                    }
                }
                cx.notify();
            });
        })
    }

    /// The palette's `Open file at revision...`: the file that is open in the viewer is the one meant, and the revisions it is offered at (`HEAD`, the
    /// branch the project grows from, its last ten commits) are asked of git out of the way of the window and come as a list. With no file open it says
    /// so, in a line, and offers nothing.
    pub(in crate::workspace) fn open_file_at_revision(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let Some((root, rel, path)) = self.files.card.preview.as_ref().filter(|_| self.machine.is_none()).map(|preview| (preview.root.clone(), preview.rel.clone(), preview.path.clone()))
        else {
            self.say_here(tr!("Open a file first: it is shown as it was at a commit").to_string(), true, cx);
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let named = path.clone();
            let found = cx.background_executor().spawn(async move { gitops::revisions_of(&root, &rel) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.show_revisions(named, found, window, cx));
        })
        .detach();
    }

    /// The list of revisions that a file is offered at, as a palette, or the line that says why there is none (the folder is no repository, git said
    /// something else, or there is no commit yet).
    fn show_revisions(&mut self, path: PathBuf, found: Result<Vec<gitops::Revision>, gitops::Error>, window: &mut Window, cx: &mut Context<Self>) {
        let revisions = match found {
            Ok(revisions) => revisions,
            Err(error) => {
                self.say_here_error(tr_f!("The revisions of the file could not be read: {why}", why = ship::explain(&error).0), cx);
                return;
            }
        };
        // The file that was asked for is no longer the one in the viewer: the list would be for a file that is not looked at.
        if self.files.card.preview.as_ref().is_none_or(|preview| preview.path != path) {
            return;
        }
        let entries: Vec<Entry> = revisions.iter().map(|revision| Entry::revision(&path, revision)).collect();
        let nothing = tr!("This project has no commit yet, so there is nothing to show the file at").to_string();
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::revisions(entries, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// What the harness says of the revision that the viewer shows.
    pub(in crate::workspace) fn preview_describe_at(&self, out: &mut String) {
        let Some(preview) = self.files.card.preview.as_ref() else { return };
        if let Some(at) = preview.at.as_ref() {
            out.push_str(&format!("preview at: {} ({})\n", at.said(), preview.rel));
        }
    }
}

impl Preview {
    /// The quiet line under the head of a file that is shown at a revision: where it was read from and what it is not.
    pub(super) fn at_note(&self) -> Option<String> {
        let at = self.at.as_ref()?;
        Some(tr_f!("{file} @ {at} \u{b7} read only, not what is in the folder now", file = self.rel, at = at.said()))
    }

    /// The name that the head says: the file's own, and the revision after it.
    pub(super) fn at_name(&self, name: &str) -> String {
        match &self.at {
            Some(at) => format!("{name} @ {}", at.label),
            None => name.to_string(),
        }
    }
}
