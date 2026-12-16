//! What a person typed in the Changes panel and has given to nobody yet, kept in files the way a Thread's draft is (`scrollsave`: the state folder's `drafts/`, written whole by
//! `atomic_file`, read back at the start, taken away when the words are given): the review comments that no prompt has taken, and the message of a commit that is being written.
//! Both lived in the window's memory only, so a crash, a kill or a power loss ended them with the window, and every door that ends a window by choice had to ask.
//!
//! One file for each project on each computer and for each of the two, named by the hash of the project's folder (`scrollsave::draft_path`). The comments are JSON (`Saved`: only the
//! ones that are not on a prompt yet: a comment that went is not words to keep); the message is the text itself. A third file, of the same shape as the comments, holds the words that were
//! typed for a line and not put down (`peek::Unsaid` and the place of the comment as it stands): they come back under their line when it is opened again, as they do after Escape. A file
//! that cannot be read is set aside as `NAME.bad` (`atomic_file::set_aside`) and the start goes on with an empty field, so the next write does not take it away.
//!
//! `Typed` is what the window knows its files to hold, so that a frame that finds the same words asks nothing of the disk (`Workspace::typed_follow` looks with every frame and writes
//! after a pause in the typing). It is plain data, with no window in it: what is written, when it is stale, and what is taken back at the start are decided here.

use super::*;
use crate::{atomic_file, diff, scrollsave};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[cfg(test)]
mod files_tests;
#[cfg(test)]
mod unsaid_tests;
#[cfg(test)]
mod isolation_tests;

/// How long the typing rests before the words are written: the pause of a Thread's draft (`ChatView::draft_touch`).
const PAUSE: Duration = Duration::from_millis(300);

/// The version of the file of the comments: a file of another one is not read as this one is.
const VERSION: u32 = 1;

/// The most that a file of comments is: forty comments with their words and the lines around them are far under it, and a file over it was not written by this (it is set aside, not read, and a
/// review that would write one is held by the window alone).
const MOST_BYTES: usize = 4 << 20;

/// What the files of one project stand for in the folder of drafts: the comments of its review and the message of its commit.
pub(super) fn review_key(machine: &str, root: &Path) -> String {
    format!("changes-review:{machine}:{}", root.display())
}

pub(super) fn commit_key(machine: &str, root: &Path) -> String {
    format!("changes-commit:{machine}:{}", root.display())
}

/// The words that were typed for a comment on a line and not put down (`peek::Unsaid`, and the place of the comment as it stands): kept in the same shape as the comments of the review, in a
/// file of their own, so that a review that has none is not given words that nobody put down.
pub(super) fn unsaid_key(machine: &str, root: &Path) -> String {
    format!("changes-unsaid:{machine}:{}", root.display())
}

/// A review comment as it is kept: the words, the line they are about and what was around it. A comment that was handed over is not kept, so it is new or written over (`edited`).
#[derive(Serialize, Deserialize)]
struct SavedComment {
    path: String,
    side: String,
    #[serde(default)]
    old: Option<usize>,
    #[serde(default)]
    new: Option<usize>,
    line: String,
    said: String,
    #[serde(default)]
    head: String,
    #[serde(default)]
    before: Vec<SavedLine>,
    #[serde(default)]
    after: Vec<SavedLine>,
    #[serde(default)]
    gone: bool,
    #[serde(default)]
    edited: bool,
}

#[derive(Serialize, Deserialize)]
struct SavedLine {
    side: String,
    text: String,
    #[serde(default)]
    old: Option<usize>,
    #[serde(default)]
    new: Option<usize>,
}

/// The file of the comments of a review: its version, the folder of the project (so that a file that another project's name hashed to is not taken for this one's), and the comments.
#[derive(Serialize, Deserialize)]
struct Saved {
    v: u32,
    root: String,
    comments: Vec<SavedComment>,
}

fn side_word(side: diff::Side) -> &'static str {
    match side {
        diff::Side::Context => "context",
        diff::Side::Added => "added",
        diff::Side::Removed => "removed",
        diff::Side::Note => "note",
    }
}

fn side_of(word: &str) -> Option<diff::Side> {
    Some(match word {
        "context" => diff::Side::Context,
        "added" => diff::Side::Added,
        "removed" => diff::Side::Removed,
        "note" => diff::Side::Note,
        _ => return None,
    })
}

impl SavedLine {
    fn of(line: &diff::Line) -> SavedLine {
        SavedLine { side: side_word(line.side).to_string(), text: line.text.clone(), old: line.old, new: line.new }
    }

    fn line(self) -> Option<diff::Line> {
        Some(diff::Line { side: side_of(&self.side)?, text: self.text, old: self.old, new: self.new })
    }
}

impl SavedComment {
    fn of(comment: &diff::Comment) -> SavedComment {
        SavedComment {
            path: comment.path.clone(),
            side: side_word(comment.side).to_string(),
            old: comment.old,
            new: comment.new,
            line: comment.line.clone(),
            said: comment.said.clone(),
            head: comment.head.clone(),
            before: comment.before.iter().map(SavedLine::of).collect(),
            after: comment.after.iter().map(SavedLine::of).collect(),
            gone: comment.gone,
            edited: matches!(comment.sent, diff::Sent::Edited),
        }
    }

    fn comment(self) -> Option<diff::Comment> {
        Some(diff::Comment {
            path: self.path,
            side: side_of(&self.side)?,
            old: self.old,
            new: self.new,
            line: self.line,
            said: self.said,
            head: self.head,
            before: self.before.into_iter().map(SavedLine::line).collect::<Option<Vec<_>>>()?,
            after: self.after.into_iter().map(SavedLine::line).collect::<Option<Vec<_>>>()?,
            gone: self.gone,
            sent: if self.edited { diff::Sent::Edited } else { diff::Sent::Not },
        })
    }
}

/// The comments of `comments` that no prompt has taken: the ones that are kept.
fn ready(comments: &[diff::Comment]) -> Vec<&diff::Comment> {
    comments.iter().filter(|comment| comment.is_ready()).collect()
}

/// Writes the comments of a review that no prompt has taken to the file of the project `root` on `machine` (`""` is this computer), whole or not at all. A review with none of them leaves
/// no file, so that an older one does not bring back what was handed over since.
pub(super) fn save_review(state: &Path, machine: &str, root: &Path, comments: &[diff::Comment]) -> std::io::Result<()> {
    save_comments(state, &review_key(machine, root), root, comments)
}

/// The same for the file that stands for `key`: the comments of a review, or the words that were typed for a line and not put down.
fn save_comments(state: &Path, key: &str, root: &Path, comments: &[diff::Comment]) -> std::io::Result<()> {
    let file = scrollsave::draft_path(state, key);
    let ready = ready(comments);
    if ready.is_empty() {
        return remove(&file);
    }
    let saved = Saved { v: VERSION, root: root.to_string_lossy().into_owned(), comments: ready.into_iter().map(SavedComment::of).collect() };
    let json = serde_json::to_vec(&saved).map_err(std::io::Error::other)?;
    if json.len() > MOST_BYTES {
        return Err(std::io::Error::other("the comments are more than a file of them holds"));
    }
    atomic_file::write_quick(&file, &json, atomic_file::PRIVATE)?;
    scrollsave::prune_drafts(state, Some(&file));
    Ok(())
}

/// What the file of the project holds: the comments, as `save_review` wrote them. Nothing where there is no file, or it is empty (a power cut leaves such a file), or it is the file of
/// another project. A file that cannot be read as this build's is put aside as `NAME.bad`, so that the comments in it are not lost to the next write, and the start goes on without them.
pub(super) fn read_review(state: &Path, machine: &str, root: &Path) -> Option<Vec<diff::Comment>> {
    read_comments(state, &review_key(machine, root), root)
}

/// The same for the file that stands for `key`.
fn read_comments(state: &Path, key: &str, root: &Path) -> Option<Vec<diff::Comment>> {
    let file = scrollsave::draft_path(state, key);
    let bytes = std::fs::read(&file).ok()?;
    if bytes.iter().all(u8::is_ascii_whitespace) {
        let _ = remove(&file);
        return None;
    }
    if bytes.len() > MOST_BYTES {
        let _ = atomic_file::set_aside(&file, atomic_file::Aside::Move);
        return None;
    }
    let read = serde_json::from_slice::<Saved>(&bytes).ok().filter(|saved| saved.v == VERSION).map(|saved| {
        let of_this = Path::new(&saved.root) == root;
        (of_this, saved.comments.into_iter().map(SavedComment::comment).collect::<Option<Vec<_>>>())
    });
    match read {
        Some((false, _)) => None,
        Some((true, Some(comments))) => Some(comments).filter(|comments| !comments.is_empty()),
        _ => {
            let _ = atomic_file::set_aside(&file, atomic_file::Aside::Move);
            None
        }
    }
}

/// The file of the comments of the project is taken away.
pub(super) fn forget_review(state: &Path, machine: &str, root: &Path) {
    let _ = remove(&scrollsave::draft_path(state, &review_key(machine, root)));
}

/// The file of the words that were typed for a line of the project and not put down is taken away.
fn forget_unsaid(state: &Path, machine: &str, root: &Path) {
    let _ = remove(&scrollsave::draft_path(state, &unsaid_key(machine, root)));
}

/// Writes the words that were typed for lines of the project `root` and not put down, one comment for each line, or takes the file away when there are none.
pub(super) fn save_unsaid(state: &Path, machine: &str, root: &Path, held: &[diff::Comment]) -> std::io::Result<()> {
    save_comments(state, &unsaid_key(machine, root), root, held)
}

/// The words that the file of the project holds for lines, as `save_unsaid` wrote them.
pub(super) fn read_unsaid(state: &Path, machine: &str, root: &Path) -> Option<Vec<diff::Comment>> {
    read_comments(state, &unsaid_key(machine, root), root)
}

/// Writes the message of the commit that is being written for the project `root`, or takes the file away when there is none.
pub(super) fn save_commit(state: &Path, machine: &str, root: &Path, text: &str) -> std::io::Result<()> {
    scrollsave::write_draft_in(state, &[commit_key(machine, root)], text)
}

/// The message that the file of the project holds. A file that is not text is put aside as `NAME.bad`, as a file of comments is.
pub(super) fn read_commit(state: &Path, machine: &str, root: &Path) -> Option<String> {
    let file = scrollsave::draft_path(state, &commit_key(machine, root));
    let bytes = std::fs::read(&file).ok()?;
    match String::from_utf8(bytes) {
        Ok(text) => {
            let text = scrollsave::cap_draft_str(&text, scrollsave::DRAFT_MAX_BYTES).to_string();
            (!text.trim().is_empty()).then_some(text)
        }
        Err(_) => {
            let _ = atomic_file::set_aside(&file, atomic_file::Aside::Move);
            None
        }
    }
}

/// A file that is not there is as good as one that is taken away.
fn remove(file: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// What a message is as the file holds it: a message of blanks is none.
fn kept_words(text: &str) -> &str {
    if text.trim().is_empty() { "" } else { text }
}

/// What the window knows its files to hold, and which projects it has looked at the files of.
#[derive(Default)]
pub(super) struct Typed {
    /// The write that waits for the typing to rest: one at a time.
    task: Option<Task<()>>,
    /// The project whose comments the file holds, and the comments that it holds: the ones that no prompt had taken when it was written or read.
    review: Option<(PathBuf, Vec<diff::Comment>)>,
    /// The messages that the files of the projects hold, for each project that has one.
    commit: HashMap<PathBuf, String>,
    /// The projects whose files were read back in this window already. A file is read back once, at the first look at its project: what the person sent, committed or put away since is
    /// not read again, and a window that comes up later does not take what the first one writes.
    looked_review: HashSet<PathBuf>,
    looked_commit: HashSet<PathBuf>,
    /// The project whose words that were typed for lines and not put down the file holds, and those words.
    unsaid: Option<(PathBuf, Vec<diff::Comment>)>,
    looked_unsaid: HashSet<PathBuf>,
}

/// The review of a window as `Typed` is told of it: the folder of the project, and every comment, sent or not.
pub(super) type Held<'a> = Option<(&'a Path, &'a [diff::Comment])>;

impl Typed {
    /// Whether the file of the review is not what the window holds: a comment was written, written over, taken back or handed over, or the review is of another project now.
    pub(super) fn review_stale(&self, review: Held) -> bool {
        let ready = review.map(|(root, comments)| (root, ready(comments))).filter(|(_, ready)| !ready.is_empty());
        match (&self.review, ready) {
            (None, None) => false,
            (Some(_), None) | (None, Some(_)) => true,
            (Some((was, kept)), Some((root, ready))) => was != root || kept.len() != ready.len() || kept.iter().zip(&ready).any(|(kept, ready)| kept != *ready),
        }
    }

    /// Makes the file of the review hold what the window holds. The file of a project that the review has left is taken away with it: the comments were put away (the person said yes).
    /// Where the write fails the window goes on with the words it has, and writes again when they change.
    pub(super) fn write_review(&mut self, state: &Path, machine: &str, review: Held) {
        let ready = review.map(|(root, comments)| (root, ready(comments))).filter(|(_, ready)| !ready.is_empty());
        if let Some((was, _)) = &self.review
            && ready.as_ref().is_none_or(|(root, _)| *root != was.as_path())
        {
            forget_review(state, machine, was);
        }
        self.review = match (review, ready) {
            (Some((root, comments)), Some((_, ready))) => {
                let _ = save_review(state, machine, root, comments);
                Some((root.to_path_buf(), ready.into_iter().cloned().collect()))
            }
            _ => {
                if let Some((root, _)) = review {
                    forget_review(state, machine, root);
                }
                None
            }
        };
    }

    /// The person put the comments away, by a question that said so: the file goes, and what the window holds is taken for what the file holds, so that no pause that is running writes them
    /// again. A change to them after that is written as any is.
    pub(super) fn gave_up_review(&mut self, state: &Path, machine: &str, review: Held) {
        if let Some((was, _)) = &self.review {
            forget_review(state, machine, was);
        }
        if let Some((root, comments)) = review {
            forget_review(state, machine, root);
            let ready: Vec<diff::Comment> = ready(comments).into_iter().cloned().collect();
            self.review = (!ready.is_empty()).then(|| (root.to_path_buf(), ready));
        } else {
            self.review = None;
        }
    }

    /// The comments that the file of `root` holds, at the first look at the project in this window, and only where the window holds no review (what it holds is newer than any file). The window
    /// then holds what the file holds.
    pub(super) fn take_back_review(&mut self, state: &Path, machine: &str, root: &Path, holds_review: bool) -> Option<Vec<diff::Comment>> {
        if holds_review || !self.looked_review.insert(root.to_path_buf()) {
            return None;
        }
        let comments = read_review(state, machine, root)?;
        self.review = Some((root.to_path_buf(), ready(&comments).into_iter().cloned().collect()));
        Some(comments)
    }

    /// Whether the file of the project's message is not what the box says.
    pub(super) fn commit_stale(&self, root: &Path, text: &str) -> bool {
        self.commit.get(root).map_or("", String::as_str) != kept_words(text)
    }

    /// Makes the file of the project's message say `text`: none for a message of blanks.
    pub(super) fn write_commit(&mut self, state: &Path, machine: &str, root: &Path, text: &str) {
        let _ = save_commit(state, machine, root, text);
        match kept_words(text) {
            "" => self.commit.remove(root),
            words => self.commit.insert(root.to_path_buf(), words.to_string()),
        };
    }

    /// The message that the file of `root` holds, at the first look at the box of the project in this window, and only where the box is empty (words in it are the person's newer ones).
    pub(super) fn take_back_commit(&mut self, state: &Path, machine: &str, root: &Path, box_is_empty: bool) -> Option<String> {
        if !self.looked_commit.insert(root.to_path_buf()) || !box_is_empty {
            return None;
        }
        let text = read_commit(state, machine, root)?;
        self.commit.insert(root.to_path_buf(), text.clone());
        Some(text)
    }

    /// Whether the file of the words that were typed for lines and not put down is not what the window holds for `root`: `held` is one comment for each line, as `Workspace::typed_unsaid` says.
    pub(super) fn unsaid_stale(&self, root: &Path, held: &[diff::Comment]) -> bool {
        match &self.unsaid {
            None => !held.is_empty(),
            Some((was, kept)) => was != root || kept.as_slice() != held,
        }
    }

    /// Makes the file of `root` hold what the window holds for it: none where there are no words, and then no file. The file of another project stays: its words are still in the window.
    pub(super) fn write_unsaid(&mut self, state: &Path, machine: &str, root: &Path, held: &[diff::Comment]) {
        if held.is_empty() {
            forget_unsaid(state, machine, root);
            self.unsaid = None;
        } else {
            let _ = save_unsaid(state, machine, root, held);
            self.unsaid = Some((root.to_path_buf(), held.to_vec()));
        }
    }

    /// The words that the file of `root` holds, at the first look at the project in this window, and only where the window holds none of its own (what it holds is newer than any file). The window
    /// then holds what the file holds.
    pub(super) fn take_back_unsaid(&mut self, state: &Path, machine: &str, root: &Path, holds_words: bool) -> Option<Vec<diff::Comment>> {
        if holds_words || !self.looked_unsaid.insert(root.to_path_buf()) {
            return None;
        }
        let held = read_unsaid(state, machine, root)?;
        self.unsaid = Some((root.to_path_buf(), held.clone()));
        Some(held)
    }
}

impl Workspace {
    /// Called with every frame (`ship_keep`): the comments and the message that a window before left are taken back at the first look at their project, and the ones that are written now
    /// are written to their files after a pause in the typing, when they are not what the files hold. It does nothing where no state folder is kept (a test's own).
    pub(super) fn typed_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = scrollsave::draft_state_dir() else { return };
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else { return };
        let machine = self.machine.clone().unwrap_or_default();
        let holds_words = !self.typed_unsaid(&root, cx).is_empty();
        if let Some(held) = self.files.card.typed.take_back_unsaid(&state, &machine, &root, holds_words) {
            self.files.card.comment_unsaid.bring_back(&root, held);
        }
        let card = &mut self.files.card;
        if let Some(comments) = card.typed.take_back_review(&state, &machine, &root, card.review.is_some()) {
            card.review = Some(peek::Review { root: root.clone(), comments });
            cx.notify();
        }
        if let Some(message) = card.ship.message.clone().filter(|_| card.ship.shown.as_deref() == Some(root.as_path())) {
            let empty = message.read(cx).value().trim().is_empty();
            if let Some(words) = self.files.card.typed.take_back_commit(&state, &machine, &root, empty) {
                message.update(cx, |message, cx| message.set_value(words, window, cx));
                cx.notify();
            }
        }
        if self.files.card.typed.task.is_none() && self.typed_stale(cx) {
            let rested = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PAUSE).await;
                let _ = this.update(cx, |this, cx| {
                    this.files.card.typed.task = None;
                    this.typed_write(cx);
                });
            });
            self.files.card.typed.task = Some(rested);
        }
    }

    /// The comments of the review, as `Typed` is told of them.
    fn typed_review(&self) -> Held<'_> {
        self.files.card.review.as_ref().map(|review| (review.root.as_path(), review.comments.as_slice()))
    }

    /// The project whose message the box holds, and the words in it: none while there is no box.
    fn typed_box(&self, cx: &gpui_kit::App) -> Option<(PathBuf, String)> {
        let ship = &self.files.card.ship;
        ship.message.as_ref()?;
        Some((ship.shown.clone()?, self.ship_text(cx)))
    }

    /// Whether a file is not what the window holds.
    fn typed_stale(&self, cx: &gpui_kit::App) -> bool {
        let typed = &self.files.card.typed;
        typed.review_stale(self.typed_review())
            || self.typed_box(cx).is_some_and(|(root, text)| typed.commit_stale(&root, &text))
            || self.files.tree.as_ref().is_some_and(|tree| typed.unsaid_stale(tree.root(), &self.typed_unsaid(tree.root(), cx)))
    }

    /// Writes what is not written yet. It is also asked where the pause cannot be waited for: at the end of the app, and when a window closes (`Workspace::keep_drafts`, and the window of an
    /// agent), which takes the pause away with the workspace. It writes what the boxes hold now and never what they held when the pause began, so a late ask cannot bring older words back.
    pub(super) fn typed_write(&mut self, cx: &gpui_kit::App) {
        let Some(state) = scrollsave::draft_state_dir() else { return };
        let machine = self.machine.clone().unwrap_or_default();
        let boxed = self.typed_box(cx);
        let unsaid = self.files.tree.as_ref().map(|tree| (tree.root().to_path_buf(), self.typed_unsaid(tree.root(), cx)));
        let card = &mut self.files.card;
        let review = card.review.as_ref().map(|review| (review.root.as_path(), review.comments.as_slice()));
        if card.typed.review_stale(review) {
            card.typed.write_review(&state, &machine, review);
        }
        if let Some((root, text)) = boxed.filter(|(root, text)| card.typed.commit_stale(root, text)) {
            card.typed.write_commit(&state, &machine, &root, &text);
        }
        if let Some((root, held)) = unsaid.filter(|(root, held)| card.typed.unsaid_stale(root, held)) {
            card.typed.write_unsaid(&state, &machine, &root, &held);
        }
    }

    /// The words of the box of a project that is put away when another is shown go to its file now, and not after a pause: the box is given the other project's words in this frame.
    pub(super) fn typed_put_commit(&mut self, root: &Path, text: &str) {
        let Some(state) = scrollsave::draft_state_dir() else { return };
        let machine = self.machine.clone().unwrap_or_default();
        if self.files.card.typed.commit_stale(root, text) {
            self.files.card.typed.write_commit(&state, &machine, root, text);
        }
    }

    /// A commit or the undoing of one changed the words of the box of `root` with no key pressed (the box is emptied, or is given the message that was taken back): the file follows at once.
    /// The box may be that of another project that was put away (`Ship::parked_text`).
    pub(super) fn typed_commit_changed(&mut self, root: &Path, cx: &gpui_kit::App) {
        let ship = &self.files.card.ship;
        let text = if ship.is_shown(root) { self.ship_text(cx) } else { ship.parked_text(root).unwrap_or_default().to_string() };
        self.typed_put_commit(root, &text);
    }

    /// The person said yes to a question that puts the review comments of this window away, and of the windows of the agents taken out of it: their files go with them (`Typed::gave_up_review`).
    pub(crate) fn comments_given_up(&mut self, cx: &mut Context<Self>) {
        if let Some(state) = scrollsave::draft_state_dir() {
            let machine = self.machine.clone().unwrap_or_default();
            let card = &mut self.files.card;
            let review = card.review.as_ref().map(|review| (review.root.as_path(), review.comments.as_slice()));
            card.typed.gave_up_review(&state, &machine, review);
        }
        for window in self.agent_window_workspaces() {
            window.update(cx, |window, cx| window.comments_given_up(cx));
        }
    }
}

/// What the tests of a window's close need of the Changes panel (`shell/changes_close_tests.rs`, `peek/typed_close_tests.rs`).
#[cfg(all(test, feature = "offscreen"))]
impl Workspace {
    /// The panel shows the Changes of the project in `root`, and the box for the message of a commit holds `words` as a keystroke leaves them: the frame that sees them has run, so the pause in
    /// the typing is running and nothing is written until it is over.
    pub(crate) fn changes_words_for_test(&mut self, root: PathBuf, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.files.tree = Some(files::Tree::far(root));
        self.files.open = true;
        self.files.card.view = card::View::Changes;
        self.ship_keep(window, cx);
        let message = self.files.card.ship.message.clone().expect("the first frame makes the box");
        message.update(cx, |message, cx| message.set_value(words.to_string(), window, cx));
        self.ship_keep(window, cx);
    }

    /// The file that this window keeps the message of the commit being written for `root` in.
    pub(crate) fn commit_file_for_test(&self, root: &Path) -> Option<PathBuf> {
        let state = scrollsave::draft_state_dir()?;
        Some(scrollsave::draft_path(&state, &commit_key(self.machine.as_deref().unwrap_or(""), root)))
    }
}
