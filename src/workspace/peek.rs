//! The change that is looked at over the panes: it opens when a file of the Changes list is clicked, is read again while it is
//! looked at, and has a button on each piece of it that hands the piece to the agent in front. A line of it can have a comment,
//! and the comments go to the agent together, as one review.
//!
//! The panels at the sides are in `card`; the state of this (`Peek`, `Review`, the place a comment is typed in) is kept there,
//! in `Card`, with what the panels keep, and is made and drawn here.

use super::card::{ADD_ICON, Card, counts_text, heading, said, small_button};
use super::*;
use crate::{diff, gitops};
use gpui_kit::Focusable as _;

mod find;
mod kit;
mod more;
mod near;
mod trim;
mod select_all;
use more::More;
use kit::{Does, Kit, Mood, composer_row, note_facts, note_row};
use crate::design::{Form, Shaped};

/// How often a change that is looked at is read again, while it is.
const PEEK_EVERY: Duration = Duration::from_secs(2);
/// How long a change that was read again says so.
const UPDATED_FOR: Duration = Duration::from_millis(2500);
/// How far from the left the words of a comment begin: under the text of the lines.
const UNDER_TEXT: f32 = 110.0;
/// The most lines of a change that are drawn.
const MOST_DRAWN: usize = 1500;
/// How far the keys scroll a change, a line at a time.
const LINE: f32 = 20.0;

/// What is said when something is to be put on the line of a pane that would run it.
const NOT_HERE: &str = tr_const!("The pane in front would run pasted lines as commands: bring an agent in front and add it again.");

/// What is said when one more comment would not go into the message of the review: those that are written are to be added to the prompt
/// first (the review's button is the one name of that act, `Add to prompt`).
fn review_is_full(most: usize) -> String {
    tr_f!("{most} comments are as many as go in one message: add them to the prompt first.", most = most)
}

/// What the bar of a review and the banner over the changes say of its notes (b2081, N26): how many (and in how many files, in the banner), and
/// where they stand with the agent: `1 note · sent`, `1 note · edited`, `3 notes · 1 sent · 1 edited`. Notes that are all new say only how
/// many there are.
fn review_words(tally: &diff::Tally, with_files: bool) -> String {
    let mut words = tr_n!(tally.total, "{n} note", "{n} notes");
    if with_files {
        words = tr_f!("{notes} in {files}", notes = words, files = tr_n!(tally.files, "{n} file", "{n} files"));
    }
    if tally.total > 0 && tally.sent == tally.total {
        words = format!("{words} · {}", tr!("sent"));
    } else if tally.total > 0 && tally.edited == tally.total {
        words = format!("{words} · {}", tr!("edited"));
    } else {
        if tally.sent > 0 {
            words = format!("{words} · {}", tr_f!("{n} sent", n = tally.sent));
        }
        if tally.edited > 0 {
            words = format!("{words} · {}", tr_f!("{n} edited", n = tally.edited));
        }
    }
    words
}

/// How tall the head of the overlay is: the same as the heads of the docks beside it (`files_view::DOCK_HEAD`), so that the
/// lines under them meet.
const HEAD: f32 = 36.0;
/// How tall the bar of the review under the head is: a row of a list.
const BAR: f32 = 32.0;
/// The two sizes of words over the change: the title (the file), and all the rest. Only a path, a number or code is mono.
const TITLE: f32 = 12.5;
const SECOND: f32 = 11.5;
/// How wide the overlay has to be for the line that says a line can be clicked, and for the buttons to say their whole
/// words: below that the line goes first, and then the buttons say one word.
const HINT_FROM: f32 = 680.0;
const WORDS_FROM: f32 = 480.0;

/// What the head of the overlay has room for, by how wide the overlay is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Room {
    /// The quiet line that says a line of the change can be clicked to comment on it.
    hint: bool,
    /// The names of the buttons that add a piece to the prompt in full ("Add to prompt"), and not one word ("Add").
    words: bool,
}

fn head_room(width: f32) -> Room {
    Room { hint: width >= HINT_FROM, words: width >= WORDS_FROM }
}

/// What the button that adds a piece to the prompt says in the room it has. A pane that does not take the piece has a button that says
/// what it would do (the reason is in its tooltip), not what the pane is.
fn send_words(target: Target, label: &str, room: Room) -> String {
    match target {
        Target::Nowhere => tr!("Add").to_string(),
        Target::Line => label.to_string(),
        Target::Agent if room.words => label.to_string(),
        Target::Agent => tr!("Add").to_string(),
    }
}

/// How wide the overlay has to be for the head to hold the switch between unified and split and the buttons to the file before and
/// the file after; narrower, it holds the path, the counts and the way to close, and those two are by their keys.
const TOOLS_FROM: f32 = 520.0;
/// What the switch takes of the head, with the gap before it: its two segments (`controls::segment`, a little under 140 points).
const TOGGLE_ROOM: f32 = controls::SM + 140.0;
/// What the two buttons to the other files take (round buttons of 22 points), with the gap before each.
const STEPS_ROOM: f32 = controls::SM + 22.0 + controls::SM + 22.0;
/// How wide the overlay has to be for the head to hold the three dots, the menu of the file (the one that a row of the Changes list has on its right
/// button). The head is full to its last point at 685 with everything that can come before them, at the longest counts of a big change, so the
/// dots wait until the overlay is 700 wide; narrower, the menu is that right button's.
const MENU_FROM: f32 = 700.0;
/// What the three dots take of the head, with the gap before them: a round button of 22 points.
const MENU_ROOM: f32 = controls::SM + 22.0;

/// What the head of the overlay holds besides the mark, the path, the counts and the way to close: the words and buttons that come
/// and go, so that `path_room` can leave room for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Parts {
    /// "Updated", for a few seconds after the file changed on the disk.
    updated: bool,
    /// The quiet line that says a line of the change can be clicked.
    hint: bool,
    /// The switch between unified and split.
    toggle: bool,
    /// The buttons to the file before this one and the file after it.
    steps: bool,
    /// The three dots: the menu of the file.
    menu: bool,
}

impl Parts {
    /// What the head holds when the overlay is `width` wide: the switch and the buttons to the other files only from `TOOLS_FROM`, the three dots
    /// only from `MENU_FROM`, and both only for a change that is shown.
    fn of(width: f32, shown: bool, updated: bool, hint: bool) -> Parts {
        let tools = shown && width >= TOOLS_FROM;
        Parts { updated, hint, toggle: tools, steps: tools, menu: shown && width >= MENU_FROM }
    }
}

/// How much of the width of the head is taken by what is not the path: the mark, the counts, and each of `parts` that is there,
/// and the way to close, with the gaps between them.
fn head_taken(counts: Option<&diff::Count>, parts: Parts) -> f32 {
    let digits = |count: usize| count.max(1).ilog10() as f32 + 1.0;
    let counts = counts.map_or(0.0, |count| 48.0 + 7.0 * (digits(count.added) + digits(count.removed)));
    controls::MD
        + 16.0
        + controls::SM
        + controls::SM
        + counts
        + controls::SM
        + if parts.updated { controls::SM + 50.0 } else { 0.0 }
        + if parts.hint { controls::SM + 150.0 } else { 0.0 }
        + if parts.toggle { TOGGLE_ROOM } else { 0.0 }
        + if parts.steps { STEPS_ROOM } else { 0.0 }
        + if parts.menu { MENU_ROOM } else { 0.0 }
        + 22.0
        + controls::SM
}

/// How many letters of mono the path in the head can have, by how wide the overlay is and what else the head holds (`head_taken`).
fn path_room(width: f32, counts: Option<&diff::Count>, parts: Parts) -> usize {
    (((width - head_taken(counts, parts)) / (TITLE * 0.6)).floor().max(0.0) as usize).max(6)
}

/// A file name cut to at most `most` letters from its middle, so that its start and its extension stay.
fn cut_name(name: &str, most: usize) -> String {
    let most = most.max(2);
    let count = name.chars().count();
    if count <= most {
        return name.to_string();
    }
    let ext = name
        .rfind('.')
        .map(|at| name[at..].chars().count())
        .filter(|ext| *ext + 2 < most && *ext < count)
        .unwrap_or(0);
    let start = (most - 1 - ext).max(1);
    format!("{}\u{2026}{}", crate::graphemes::head(name, start), crate::graphemes::tail(name, ext))
}

/// A path as the head says it: the folders it is in and the name of the file, in at most `most` letters. The name is what tells
/// which file it is, and stays as long as it can; the folders give way from their start, so that the one the file is in stays
/// (`\u{2026}/workspace/`, not `src/work\u{2026}`), and go altogether when not even that fits.
fn fit_path(path: &str, most: usize) -> (String, String) {
    let slash = if path.ends_with('/') { "/" } else { "" };
    let plain = path.trim_end_matches('/');
    let (folders, name) = match plain.rsplit_once('/') {
        Some((folders, name)) => (format!("{folders}/"), format!("{name}{slash}")),
        None => (String::new(), format!("{plain}{slash}")),
    };
    let name_letters = name.chars().count();
    // One letter of air between the name and the folders.
    if name_letters + 1 >= most {
        return (String::new(), cut_name(&name, most));
    }
    let room = most - name_letters - 1;
    if folders.chars().count() <= room {
        return (folders, name);
    }
    let parts: Vec<&str> = folders.split_inclusive('/').collect();
    for keep in (1..parts.len()).rev() {
        let text = format!("\u{2026}/{}", parts[parts.len() - keep..].concat());
        if text.chars().count() <= room {
            return (text, name);
        }
    }
    (String::new(), name)
}

/// The whole path of the change as the tip of the path in the head, and only where the head shows less of it: the folders were cut back to the last
/// ones behind an ellipsis or dropped for a long name, or the name itself was cut. A path that is shown whole has nothing to add. It is the rule of the
/// rows of the Changes list (`ship_view::path_tip`) and of the Files tree for a name that it cut, and the same tip.
fn head_path_tip(path: &str, shown: (&str, &str)) -> Option<String> {
    let whole = fit_path(path, usize::MAX);
    (shown != (whole.0.as_str(), whole.1.as_str())).then(|| path.trim_end_matches('/').to_string())
}

/// The colour a mark is told in, in the list and over the change.
fn mark_tint(mark: files::Mark, theme: Theme) -> gpui_kit::Hsla {
    match mark {
        files::Mark::Modified => theme.warn,
        files::Mark::Added | files::Mark::Untracked => theme.diff_add(),
        files::Mark::Deleted => theme.diff_del(),
        files::Mark::Conflict => theme.danger,
        files::Mark::Renamed => theme.text_dim,
    }
}

/// What was written about the lines of the changes of a project.
pub(super) struct Review {
    pub(super) root: PathBuf,
    pub(super) comments: Vec<diff::Comment>,
}

/// A change that is looked at.
pub(super) struct Peek {
    pub(super) root: PathBuf,
    /// The file, from the root of the project.
    pub(super) path: String,
    mark: files::Mark,
    pub(super) state: Looked,
    scroll: ScrollHandle,
    _reading: Option<Task<()>>,
    /// When what is shown was read, and the next reading when it is on its way.
    read_at: Instant,
    again: Option<Task<()>>,
    /// The file was seen to change while it was being read: it is read once more when that is over.
    stale: bool,
    /// When what is shown last became other than it was: for a moment it says so.
    updated: Option<Instant>,
    _flash: Option<Task<()>>,
    /// The line a comment is being typed for.
    writing: Option<diff::Comment>,
    /// Which part of the file is shown: what is staged, or what is not yet. None for the whole change since the last commit
    /// (a file that is new, a folder, a file in conflict), which has no piece that is staged alone.
    pub(super) scope: Option<gitops::Scope>,
    /// The kit's viewer, when `diff_kit` is on: it draws the change in place of Cursio's own rows.
    kit: Option<Kit>,
    /// The number of the older turn of a Thread that this change is of (`card_peek_past`), none for a change of the working tree. It is
    /// read once and only read: no comment goes on its lines, no piece of it goes to the index, and it is not read again, for a turn does
    /// not change.
    pub(super) turn: Option<u32>,
    /// The hash of the commit that this change is of (`card_peek_commit`), none for a change of the working tree and for one of an older turn. It is read once and only read,
    /// as a turn's is: no comment goes on its lines and no piece of it goes to the index.
    pub(super) commit: Option<String>,
    /// What the change that is shown comes to as one number (`Looked::print`), kept with it so that a viewed file's change is folded without
    /// its lines being read again at each frame.
    pub(super) print: Option<super::card::viewed::Print>,
    /// The unchanged lines that were opened around the pieces (`Show 20 more lines`), and the file they are drawn from (see `more`).
    more: More,
    /// The find in this change (`find`, b3573): its words, its matches and the one that is current. A change that is opened afresh has none.
    find: find::Find,
    /// Command-A was pressed in the usual view, which has no picking of lines of its own: every line of the change counts as picked, and the bar under the head says so (`select_all`).
    /// The kit's viewer picks in itself and keeps its lines in `Kit::keep`.
    all: bool,
}

impl Peek {
    /// The change is of something that is over, an older turn or a commit: it is only looked at.
    pub(super) fn past(&self) -> bool {
        self.turn.is_some() || self.commit.is_some()
    }

    /// What was read of the change is what is shown now.
    fn see(&mut self, looked: Looked) {
        self.print = looked.print();
        self.state = looked;
        // The matches of the words in the bar are looked for again in what is shown now, and stay at the place they were (`find::Find::refresh`).
        self.find.refresh(&self.state);
    }

    /// The field of the find's bar, once the bar has been opened: a window that changes its scheme tells it (`look::fields_dress`).
    pub(super) fn find_field(&self) -> Option<&gpui_kit::Entity<crate::field::Field>> {
        self.find.field()
    }
}

#[derive(PartialEq)]
pub(super) enum Looked {
    Reading,
    Shown(diff::Diff),
    /// There is nothing to show, and why.
    Said(String),
}

impl Looked {
    /// What was read, as the one number that a viewed file's tick holds (`card::viewed`): none while it is being read and where there
    /// is no change to have read (the file does not differ any more, it is empty, git could not say).
    pub(in crate::workspace) fn print(&self) -> Option<super::card::viewed::Print> {
        use super::card::viewed;
        match self {
            Looked::Shown(shown) => Some(viewed::print_of(shown)),
            Looked::Said(said) if said == tr!(NOT_TEXT) => Some(viewed::print_of_words(said)),
            _ => None,
        }
    }
}

/// What is said of a file that git no longer finds different, and of a new file with nothing in it: no line of
/// either is in a change.
const NO_CHANGE: &str = tr_const!("It does not differ from the last commit any more.");
const EMPTY_FILE: &str = tr_const!("The file is empty.");
/// What is said of a part of a change that is all staged, or of which nothing is: no line of either is in a change.
const ALL_STAGED: &str = tr_const!("Nothing is left to stage in it.");
const NONE_STAGED: &str = tr_const!("Nothing of it is staged any more.");
/// What is said of a change that is not text: git says only that it differs. It is the one thing a viewed file's tick can know of such a
/// change (`Looked::print`).
const NOT_TEXT: &str = tr_const!("It is not text: git says only that it differs.");
/// What is said over a change whose every changed line differs from its other side in whitespace only: the lines are drawn as git has them, and
/// a person who looks for what changed is told at once that no letter of it did.
const ONLY_WHITESPACE: &str = tr_const!("Only whitespace changed: the letters are the same.");
/// What is said of a file that a commit touched where no line of it changed in a way that can be shown (a change of mode, a file that was moved as it was).
const NOT_IN_LINES: &str = tr_const!("That commit changed this file in no line that can be shown.");

/// Whether a change is nothing but whitespace: something was put in or taken out, and what is left of the lines of each side once every space, tab
/// and line end is dropped is the same (an indent that moved, a blank line that went, two lines joined or one split). A change with a letter on one
/// side only is not, and nor is a file that is not text or a change of no lines. The two sides are walked together and the walk ends at the first
/// letter that differs, so a change that is not whitespace only costs a look at its first lines at each frame.
fn only_whitespace(shown: &diff::Diff) -> bool {
    fn letters(shown: &diff::Diff, side: diff::Side) -> impl Iterator<Item = char> + '_ {
        shown.hunks.iter().flat_map(|hunk| &hunk.lines).filter(move |line| line.side == side).flat_map(|line| line.text.chars()).filter(|ch| !ch.is_whitespace())
    }
    !shown.binary && shown.counts() != (0, 0) && letters(shown, diff::Side::Added).eq(letters(shown, diff::Side::Removed))
}

/// Where `n` and `p` go in the body that is drawn here (the kit's viewer has its own, `kit::hop`). The blocks of the body are the pieces of the change
/// one for one and a last one after them; `top` is the block at the top of the view, `into` whether the view has gone past its start, and `pieces`
/// how many blocks are pieces. `n` goes to the start of the next piece. `p` goes to the start of the piece that is read, and from its start to the one
/// before it. An end stays an end (none), and so does a change that has no piece.
fn piece_hop(top: usize, into: bool, pieces: usize, forward: bool) -> Option<usize> {
    if pieces == 0 {
        return None;
    }
    if forward {
        return (top + 1 < pieces).then_some(top + 1);
    }
    match (top >= pieces, into) {
        // Under the last piece, in what follows it: the last piece is the one that was read.
        (true, _) => Some(pieces - 1),
        (false, true) => Some(top),
        (false, false) => top.checked_sub(1),
    }
}

/// Which block of the body is at the top of the view, and whether the view has gone past its start: `tops` are where the blocks begin and `seen` is where
/// the view begins, in the one space the scroll keeps them in. A view within a point of a start is at it: an offset that was set to a start is a hair
/// off it after the arithmetic, and `n` from there must go on and not stay.
fn block_at(tops: &[f32], seen: f32) -> (usize, bool) {
    let top = tops.iter().rposition(|start| *start <= seen + 1.0).unwrap_or(0);
    (top, tops.get(top).is_some_and(|start| seen - start > 1.0))
}

impl Card {
    /// The comments of the file that is looked at, and the one that is being written, go with their lines (see
    /// `diff::follow`). Called whenever its change was read: the first time too, as a comment may be from an
    /// earlier look at the file, and its lines may have moved since.
    fn follow_comments(&mut self) {
        let Some(peek) = self.peek.as_mut() else { return };
        let nothing = diff::Diff::default();
        let shown = match &peek.state {
            Looked::Shown(shown) => shown,
            Looked::Said(said) if [tr!(NO_CHANGE), tr!(EMPTY_FILE), tr!(ALL_STAGED), tr!(NONE_STAGED)].contains(&said.as_str()) => &nothing,
            // Not read yet, or not readable: nothing is known of the lines, and no comment is told otherwise.
            _ => return,
        };
        if let Some(review) = self.review.as_mut().filter(|review| review.root == peek.root) {
            diff::follow(&mut review.comments, &peek.path, shown);
        }
        if let Some(anchor) = peek.writing.as_mut() {
            diff::follow(std::slice::from_mut(anchor), &peek.path, shown);
        }
    }

    /// The file, the head of the piece at `ix`, and which part of the file is shown: what staging that piece alone needs
    /// (see `ship_hunk`).
    pub(in crate::workspace) fn peek_hunk(&self, ix: usize) -> Option<(String, String, Option<gitops::Scope>)> {
        let peek = self.peek.as_ref()?;
        let Looked::Shown(shown) = &peek.state else { return None };
        Some((peek.path.clone(), shown.hunks.get(ix)?.head.clone(), peek.scope))
    }
}

/// Where a piece of a change would go, as the pane in front takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// An agent, which takes a paste as one piece of text.
    Agent,
    /// A pane that takes a paste as one piece, and is not known to be an agent: a shell that asks for it.
    Line,
    /// A pane that does not ask for pasted text to be kept in one piece: what is pasted runs there as
    /// lines that are typed, and a piece of a change is not put there.
    Nowhere,
}

impl Target {
    fn label(self) -> &'static str {
        match self {
            // The one name of the act, wherever the piece lands: the tip says where (`card::ADD_TO_PROMPT`).
            Target::Agent | Target::Line => super::card::ADD_TO_PROMPT,
            Target::Nowhere => tr!("Not here"),
        }
    }
}

/// What a button of the review adds to the prompt of an agent (`Workspace::add_to_agent`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Adds {
    /// One piece of a change.
    Piece,
    /// The comments of the review, as one message.
    Comments,
    /// The lines that are picked out in the diff.
    Lines,
}

/// Reads what changed in a file, on this computer: what git says of it, and for a
/// file that git does not know yet, the file as all put in.
fn look(root: &Path, path: &str, mark: files::Mark) -> Looked {
    looked_of(crate::disk::seen(root, path, mark))
}

/// What was read of a change, as it is shown.
fn looked_of(seen: crate::disk::Seen) -> Looked {
    use crate::disk::Seen;
    match seen {
        Seen::New { text } => {
            let all = diff::all_added(&text, diff::MOST_NEW);
            if all.is_empty() { Looked::Said(tr!(EMPTY_FILE).to_string()) } else { Looked::Shown(all) }
        }
        Seen::Diff { text } => {
            let parsed = diff::parse(&text);
            if parsed.binary {
                Looked::Said(tr!(NOT_TEXT).to_string())
            } else if parsed.is_empty() {
                Looked::Said(tr!(NO_CHANGE).to_string())
            } else {
                Looked::Shown(parsed)
            }
        }
        Seen::Said { text } => Looked::Said(text),
    }
}

/// What was read of one file of an older turn, as it is shown: the lines that the turn put in and took out of it.
fn looked_of_past(kind: crate::checkpoint::ChangeKind, said: Result<String, String>) -> Looked {
    match said {
        Err(why) => Looked::Said(why),
        Ok(text) => {
            let parsed = diff::parse(&text);
            if parsed.binary {
                Looked::Said(tr!(NOT_TEXT).to_string())
            } else if parsed.is_empty() {
                Looked::Said(super::card::turn_pick::nothing_to_show(kind).to_string())
            } else {
                Looked::Shown(parsed)
            }
        }
    }
}

/// Reads what changed in a file where the project is: here, or on the computer
/// that `far` is the way to.
fn look_in(far: Option<&Arc<Far>>, root: &Path, path: &str, mark: files::Mark) -> Looked {
    let Some(far) = far else { return look(root, path, mark) };
    match far.ask(Question::Look { root: far::text_of(root), path: path.to_string(), mark }) {
        Ok(told) => match told.seen {
            Some(seen) => looked_of(seen),
            None => Looked::Said(tr_f!("{} did not say.", far.host())),
        },
        Err(why) => Looked::Said(far::explained(&why, far.host())),
    }
}

/// Reads one part of a change, where the project is: what of a file is staged, what is not yet, or what differs from the base branch.
/// It is what `cursio git diff` says, so it is read in the same way on another computer. `picked` is the base that a person picked in the Branch view (`Ship::picked_base`): what differs from
/// the base is read against it, where one was picked, and no other part is.
fn look_scoped(place: &ship::Place, root: &Path, path: &str, scope: gitops::Scope, picked: Option<&str>) -> Looked {
    let staged = scope == gitops::Scope::Staged;
    let base = scope == gitops::Scope::BranchBase;
    let against = picked.filter(|_| base).map(str::to_string);
    let diff_of = |staged: bool, base: bool| ship::ask(place, root, &ship::Do::Diff { path: path.to_string(), staged, base, against: against.clone().filter(|_| base) });
    match diff_of(staged, base) {
        Ok(value) => {
            let parsed = diff::parse(value.get("diff").and_then(|text| text.as_str()).unwrap_or_default());
            if parsed.binary {
                Looked::Said(tr!(NOT_TEXT).to_string())
            } else if parsed.is_empty() {
                if base {
                    return Looked::Said(tr!(NO_CHANGE).to_string());
                }
                // Nothing in this part. If the other part has the change, it is all staged (or none of it is); if that is
                // empty too, the file was changed back or committed from outside, and does not differ at all.
                let elsewhere = diff_of(!staged, false).ok().map(|other| {
                    let other = diff::parse(other.get("diff").and_then(|text| text.as_str()).unwrap_or_default());
                    other.is_empty() && !other.binary
                });
                Looked::Said(
                    match elsewhere {
                        Some(true) => tr!(NO_CHANGE),
                        _ if staged => tr!(NONE_STAGED),
                        _ => tr!(ALL_STAGED),
                    }
                    .to_string(),
                )
            } else {
                Looked::Shown(parsed)
            }
        }
        Err(error) => Looked::Said(error.to_string()),
    }
}

/// What one commit did to one file, read where the project is: the lines it put in and took out. It is what `cursio git diff --commit HASH -- FILE` says, so it is read in the
/// same way on another computer.
fn look_commit(place: &ship::Place, root: &Path, oid: &str, path: &str) -> Looked {
    match ship::ask(place, root, &ship::Do::CommitPatch { oid: oid.to_string(), path: path.to_string() }) {
        Ok(value) => {
            let parsed = diff::parse(value.get("diff").and_then(|text| text.as_str()).unwrap_or_default());
            if parsed.binary {
                Looked::Said(tr!(NOT_TEXT).to_string())
            } else if parsed.is_empty() {
                Looked::Said(tr!(NOT_IN_LINES).to_string())
            } else {
                Looked::Shown(parsed)
            }
        }
        Err(error) => Looked::Said(error.to_string()),
    }
}

/// Reads a change, or the part of it that `scope` says, where the project is; `picked` is the base that a person picked in the Branch view, for the part that differs from the base.
pub(in crate::workspace) fn look_part(
    far: Option<&Arc<Far>>,
    place: Option<&ship::Place>,
    root: &Path,
    path: &str,
    mark: files::Mark,
    scope: Option<gitops::Scope>,
    picked: Option<&str>,
) -> Looked {
    match (scope, place) {
        (Some(scope), Some(place)) => look_scoped(place, root, path, scope, picked),
        _ => look_in(far, root, path, mark),
    }
}

impl Workspace {
    // ---- looking at a change ----------------------------------------------

    /// Opens a change over the panes. It is read where the project is: on another
    /// computer, by the Cursio there. A computer that cannot be asked (it is not
    /// in the config) gets a tab that runs `git diff`, as it did.
    ///
    /// `scope` says which part of the file is read: what is staged, or what is not yet, so that a piece of it can be staged
    /// or unstaged alone (see `ship_hunk`); none for the whole change.
    pub(super) fn card_peek(&mut self, change: crate::disk::Change, scope: Option<gitops::Scope>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let root = tree.root().to_path_buf();
        if self.machine.is_some() && self.far.is_none() {
            let path = root.join(change.path.trim_end_matches('/'));
            self.show_changes(&path, window, cx);
            return;
        }
        let far = self.far.clone();
        let place = self.ship_target().ok().map(|(place, _)| place);
        let picked = self.files.card.ship.picked_base(&root);
        let (path, mark) = (change.path, change.mark);
        let (state, reading) = if path.ends_with('/') {
            (
                Looked::Said(tr!("A folder that git does not know yet: what is in it is not compared with anything.").to_string()),
                None,
            )
        } else {
            let (asked_root, asked_path) = (root.clone(), path.clone());
            let (kept_root, kept_path) = (root.clone(), path.clone());
            let task = cx.spawn(async move |this, cx| {
                let looked = cx
                    .background_executor()
                    .spawn(async move { look_part(far.as_ref(), place.as_ref(), &asked_root, &asked_path, mark, scope, picked.as_deref()) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if let Some(peek) = this.files.card.peek.as_mut()
                        && peek.root == kept_root
                        && peek.path == kept_path
                    {
                        peek.see(looked);
                        this.files.card.follow_comments();
                        this.kit_sync(cx);
                        cx.notify();
                    }
                    this.card_peek_catch_up(cx);
                });
            });
            (Looked::Reading, Some(task))
        };
        self.files.card.close_preview();
        self.files.card.peek = Some(Peek {
            root,
            path,
            mark,
            state,
            scroll: ScrollHandle::new(),
            _reading: reading,
            read_at: Instant::now(),
            again: None,
            stale: false,
            updated: None,
            _flash: None,
            writing: None,
            scope,
            kit: None,
            turn: None,
            commit: None,
            print: None,
            more: More::default(),
            find: find::Find::default(),
            all: false,
        });
        self.files_menu = None;
        self.kit_open(cx);
        window.focus(&self.peek_focus, cx);
        cx.notify();
    }

    /// Opens one file of an older turn over the panes, from the rows of the picker: what that turn did to it, read from the turn's two
    /// trees out of the way of the window. It is only looked at (see `Peek::turn`).
    pub(super) fn card_peek_past(&mut self, number: u32, file: super::card::turn_pick::TurnFile, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let root = tree.root().to_path_buf();
        let Some(job) = self.turn_patcher(number, &file) else { return };
        let (path, kind) = (file.change.path.clone(), file.change.kind);
        let (kept_root, kept_path) = (root.clone(), path.clone());
        let task = cx.spawn(async move |this, cx| {
            let said = cx.background_executor().spawn(async move { job() }).await;
            let looked = looked_of_past(kind, said);
            let _ = this.update(cx, |this, cx| {
                if let Some(peek) = this.files.card.peek.as_mut().filter(|peek| peek.turn == Some(number) && peek.root == kept_root && peek.path == kept_path) {
                    peek.state = looked;
                    cx.notify();
                }
            });
        });
        self.files.card.close_preview();
        self.files.card.peek = Some(Peek {
            root,
            path,
            mark: super::card::turn_group::mark_of(kind),
            state: Looked::Reading,
            scroll: ScrollHandle::new(),
            _reading: Some(task),
            read_at: Instant::now(),
            again: None,
            stale: false,
            updated: None,
            _flash: None,
            writing: None,
            scope: None,
            kit: None,
            turn: Some(number),
            commit: None,
            print: None,
            more: More::default(),
            find: find::Find::default(),
            all: false,
        });
        self.files_menu = None;
        window.focus(&self.peek_focus, cx);
        cx.notify();
    }

    /// Opens one file of a commit over the panes, from the page of that commit in the Branch view: what the commit did to it, read from git out of the way of the window. It is only
    /// looked at (see `Peek::commit`).
    pub(super) fn card_peek_commit(&mut self, root: &Path, oid: &str, path: &str, kind: crate::gitops::Kind, window: &mut Window, cx: &mut Context<Self>) {
        let Ok((place, _)) = self.ship_target() else { return };
        let (asked_root, asked_oid, asked_path) = (root.to_path_buf(), oid.to_string(), path.to_string());
        let (kept_root, kept_oid, kept_path) = (asked_root.clone(), asked_oid.clone(), asked_path.clone());
        let task = cx.spawn(async move |this, cx| {
            let looked = cx.background_executor().spawn(async move { look_commit(&place, &asked_root, &asked_oid, &asked_path) }).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(peek) = this.files.card.peek.as_mut().filter(|peek| peek.commit.as_deref() == Some(kept_oid.as_str()) && peek.root == kept_root && peek.path == kept_path) {
                    peek.state = looked;
                    cx.notify();
                }
            });
        });
        self.files.card.close_preview();
        self.files.card.peek = Some(Peek {
            root: root.to_path_buf(),
            path: path.to_string(),
            mark: super::card::commit_page::mark(kind),
            state: Looked::Reading,
            scroll: ScrollHandle::new(),
            _reading: Some(task),
            read_at: Instant::now(),
            again: None,
            stale: false,
            updated: None,
            _flash: None,
            writing: None,
            scope: None,
            kit: None,
            turn: None,
            commit: Some(oid.to_string()),
            print: None,
            more: More::default(),
            find: find::Find::default(),
            all: false,
        });
        self.files_menu = None;
        window.focus(&self.peek_focus, cx);
        cx.notify();
    }

    pub(super) fn close_peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let had_preview = self.previewing();
        self.files.card.close_preview();
        if self.files.card.peek.take().is_some() || had_preview {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// A change that is looked at is read again now and then: what an agent writes while it is looked at is
    /// in it. Called with every frame; it does something only when it is time. `seen`: the file was seen to change,
    /// so it is time whenever it was last read.
    pub(super) fn card_refresh_peek(&mut self, seen: bool, cx: &mut Context<Self>) {
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        let far = self.far.clone();
        let place = self.ship_target().ok().map(|(place, _)| place);
        let every = self.safety_net(PEEK_EVERY);
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        if peek.past() {
            return;
        }
        if peek.again.is_some() || matches!(peek.state, Looked::Reading) {
            // What it is being read from may be from before the change: it is read once more when it has been.
            peek.stale |= seen;
            return;
        }
        if peek.path.ends_with('/') || (!seen && peek.read_at.elapsed() < every) {
            return;
        }
        // It may have been put in the index, or taken out of it, since: git says how it is now.
        let mark = self
            .files
            .tree
            .as_ref()
            .and_then(|tree| tree.changes().iter().find(|change| change.path == peek.path).map(|change| change.mark))
            .unwrap_or(peek.mark);
        let (root, path, scope) = (peek.root.clone(), peek.path.clone(), peek.scope);
        let picked = self.files.card.ship.picked_base(&root);
        let (kept_root, kept_path) = (root.clone(), path.clone());
        let task = cx.spawn(async move |this, cx| {
            let looked = cx
                .background_executor()
                .spawn(async move { look_part(far.as_ref(), place.as_ref(), &root, &path, mark, scope, picked.as_deref()) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.card_peek_read_again(&kept_root, &kept_path, mark, looked, cx);
                this.card_peek_catch_up(cx);
            });
        });
        if let Some(peek) = self.files.card.peek.as_mut() {
            peek.again = Some(task);
        }
    }

    /// The file that is looked at was seen to change while it was being read: it is read once more, now that it is not.
    fn card_peek_catch_up(&mut self, cx: &mut Context<Self>) {
        let stale = self
            .files
            .card
            .peek
            .as_mut()
            .is_some_and(|peek| peek.again.is_none() && !matches!(peek.state, Looked::Reading) && std::mem::take(&mut peek.stale));
        if stale {
            self.card_refresh_peek(true, cx);
        }
    }

    fn card_peek_read_again(&mut self, root: &Path, path: &str, mark: files::Mark, looked: Looked, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        if peek.root != root || peek.path != path {
            return;
        }
        peek.again = None;
        peek.read_at = Instant::now();
        peek.mark = mark;
        if peek.state == looked {
            return;
        }
        peek.see(looked);
        peek.updated = Some(Instant::now());
        // The comments, and the one that is being written, go with their lines when the lines moved.
        self.files.card.follow_comments();
        self.kit_sync(cx);
        // What was opened around the pieces stays where the pieces are the same, and is read again where the file is not.
        self.peek_more_follow(cx);
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        // A comment that is being written about a line that is not there any more is not about anything.
        let still_there = match (&peek.writing, &peek.state) {
            (Some(anchor), Looked::Shown(shown)) => {
                shown.hunks.iter().any(|hunk| hunk.lines.iter().any(|line| anchor.is_on(&peek.path, line)))
            }
            (Some(_), _) => false,
            (None, _) => true,
        };
        if !still_there {
            peek.writing = None;
        }
        peek._flash = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(UPDATED_FOR + Duration::from_millis(100)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
        cx.notify();
    }

    // ---- comments on the lines of a change -------------------------------

    /// The place a comment is typed in.
    fn comment_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Field> {
        if let Some(field) = &self.files.card.field {
            return field.clone();
        }
        let theme = self.theme;
        let field = cx.new(|cx| Field::new(tr!("Comment on this line"), theme, 12.5, window, cx));
        self.files.card.field = Some(field.clone());
        field
    }

    /// A comment is to be written about this line of the change that is looked at: the place for it opens
    /// under the line, with what was written about the line before in it.
    fn comment_on(&mut self, hunk: usize, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        // The comments are about the lines of the working tree: a turn or a commit that is over has none to take.
        if peek.past() {
            return;
        }
        let Looked::Shown(shown) = &peek.state else { return };
        let Some(piece) = shown.hunks.get(hunk) else { return };
        let Some(on) = piece.lines.get(line) else { return };
        if on.side == diff::Side::Note {
            return;
        }
        // The comment takes its piece of the change along: the head of the hunk and the lines around the line.
        let anchor = diff::Comment::on(&peek.path, on, "").in_hunk(piece, line);
        let before = self
            .files
            .card
            .review
            .as_ref()
            .filter(|review| review.root == peek.root)
            .and_then(|review| review.comments.iter().find(|comment| comment.is_on_the_line_of(&anchor)))
            .map(|comment| comment.said.clone())
            .unwrap_or_default();
        let field = self.comment_field(window, cx);
        field.update(cx, |field, cx| {
            field.preset(&before, window, cx);
            field.select_all(window, cx);
        });
        if let Some(peek) = self.files.card.peek.as_mut() {
            peek.writing = Some(anchor);
        }
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// What is typed goes down on its line, and the keyboard is the change's again. Nothing typed takes back
    /// what was written there before.
    fn comment_down(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let said =
            self.files.card.field.as_ref().map(|field| field.read(cx).text().trim().to_string()).unwrap_or_default();
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        let Some(anchor) = peek.writing.take() else { return };
        let root = peek.root.clone();
        // A review is of one project at a time.
        if self.files.card.review.as_ref().is_some_and(|review| review.root != root && !review.comments.is_empty()) {
            cx.emit(WorkspaceEvent::Tell(
                tr!("The comments written in another project were put away: a review is of one project at a time.").to_string(),
            ));
        }
        let review = self.files.card.review.get_or_insert_with(|| Review { root: root.clone(), comments: Vec::new() });
        if review.root != root {
            *review = Review { root, comments: Vec::new() };
        }
        let at = review.comments.iter().position(|comment| comment.is_on_the_line_of(&anchor));
        match (said.is_empty(), at) {
            (true, Some(at)) => {
                review.comments.remove(at);
            }
            (true, None) => {}
            // Words written over a note that went make it ready to go again (`Comment::rewrite`).
            (false, Some(at)) => review.comments[at].rewrite(said),
            // The notes that went stay, so it is those that wait for the next message that fill one (`diff::MOST_COMMENTS`).
            (false, None) if diff::tally(&review.comments).ready() >= diff::MOST_COMMENTS => {
                cx.emit(WorkspaceEvent::Tell(review_is_full(diff::MOST_COMMENTS)));
            }
            (false, None) => review.comments.push(diff::Comment { said, ..anchor }),
        }
        if review.comments.is_empty() {
            self.files.card.review = None;
        }
        let focus = self.peek_focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    /// What has the keyboard while a change is looked at: the kit's viewer, when it draws the change (it scrolls by the keys
    /// itself), and else the overlay.
    fn peek_focus_handle(&self, cx: &gpui_kit::App) -> FocusHandle {
        match self.files.card.peek.as_ref().filter(|peek| matches!(peek.state, Looked::Shown(_))).and_then(|peek| peek.kit.as_ref()) {
            Some(kit) => kit.state.read(cx).focus_handle(cx),
            None => self.peek_focus.clone(),
        }
    }

    /// The keyboard is not left in the place of a comment that is not there, and a comment that is being
    /// written is let go of when the keyboard went somewhere else. Called with every frame.
    pub(super) fn card_keep_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.kit_take_keyboard(window, cx);
        let Some(field) = self.files.card.field.clone() else { return };
        let here = field.read(cx).focus.is_focused(window);
        let writing = self.files.card.peek.as_ref().is_some_and(|peek| peek.writing.is_some());
        if here && !writing {
            if self.files.card.peek.is_some() {
                let focus = self.peek_focus_handle(cx);
                window.focus(&focus, cx);
            } else {
                self.focus_current(window, cx);
            }
        } else if !here
            && writing
            && let Some(peek) = self.files.card.peek.as_mut()
        {
            peek.writing = None;
        }
    }

    /// The comment that was being typed is let go.
    fn comment_leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(peek) = self.files.card.peek.as_mut() {
            peek.writing = None;
        }
        let focus = self.peek_focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The words of a note are opened under its line to be written over, as a press on the line does (`Edit` on its card). A note whose line is
    /// not in the change that is shown (it is under the heading of those that are not) has no line to open under.
    fn comment_edit(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let found = {
            let Some(peek) = self.files.card.peek.as_ref() else { return };
            let Looked::Shown(shown) = &peek.state else { return };
            let Some(comment) = self.files.card.review.as_ref().and_then(|review| review.comments.get(ix)) else { return };
            shown.hunks.iter().enumerate().find_map(|(at, hunk)| hunk.lines.iter().position(|line| comment.is_on(&peek.path, line)).map(|place| (at, place)))
        };
        if let Some((hunk, line)) = found {
            self.comment_on(hunk, line, window, cx);
        }
    }

    /// A comment is taken back.
    fn comment_remove(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(review) = self.files.card.review.as_mut() else { return };
        if ix < review.comments.len() {
            review.comments.remove(ix);
        }
        if review.comments.is_empty() {
            self.files.card.review = None;
        }
        cx.notify();
    }

    /// All the comments are taken back.
    fn review_discard(&mut self, cx: &mut Context<Self>) {
        if self.files.card.review.take().is_some() {
            cx.notify();
        }
    }

    /// The comments are put on the line of an agent, one message for it: of the pane in front when
    /// that is one, else of the only agent there is, else of the one that is picked. Where that pane
    /// does not keep a paste in one piece they are not put there.
    fn review_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.hunk_target(cx);
        if target == Target::Nowhere {
            cx.emit(WorkspaceEvent::Tell(tr!(NOT_HERE).to_string()));
            return;
        }
        let Some(review) = self.files.card.review.as_ref() else { return };
        // What went stays on its line and is not told again (b2081): the notes that are new, and those that were written over since they went.
        let mut comments: Vec<diff::Comment> = review.comments.iter().filter(|comment| comment.is_ready()).cloned().collect();
        if comments.is_empty() {
            return;
        }
        comments.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.new.or(a.old).cmp(&b.new.or(b.old))));
        let text = diff::review_for_agent(&comments);
        if target == Target::Agent {
            self.send_to_agent(Send::Review(text), window, cx);
        } else if self.review_chip_in_front(&text, cx) || self.paste_into_focused_or_chat(&text, window, cx) {
            self.review_sent(tr!("the pane in front"), window, cx);
        }
    }

    /// Whether the pane in front shows a Thread that took the comments as ONE chip, `Review` (`ChatView::add_review`): a terminal, and a Thread that cannot
    /// have a chip, are given the words as text.
    fn review_chip_in_front(&mut self, words: &str, cx: &mut Context<Self>) -> bool {
        let Some(chat) = self.focused_pane().filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()) else { return false };
        chat.update(cx, |chat, cx| chat.add_review(words, cx))
    }

    /// The comments were put on the line of the agent called `who`: each that was ready now says so (to whom and when), and stays on its line, and
    /// can be written over to be ready again. The change is put away and the keyboard goes back to the pane.
    pub(super) fn review_sent(&mut self, who: &str, window: &mut Window, cx: &mut Context<Self>) {
        let at = crate::sessions::wall_now();
        if let Some(review) = self.files.card.review.as_mut() {
            for comment in review.comments.iter_mut().filter(|comment| comment.is_ready()) {
                comment.hand_over(who, at);
            }
        }
        self.files.card.peek = None;
        self.focus_current(window, cx);
        cx.notify();
    }

    /// Where a piece of a change would go: it is a few lines of text, and it is put on the line of an
    /// agent: the pane in front when that is one, or the one there is somewhere else, or one that is
    /// picked. With no agent, it goes to the pane in front, only where that keeps it as one paste.
    fn hunk_target(&self, cx: &gpui_kit::App) -> Target {
        let kept = self.tabs.get(self.active).is_some_and(|tab| self.keeps_pastes(tab.focused, cx));
        match self.who(cx).0 {
            Who::Here(_) if kept => Target::Agent,
            Who::One(_) | Who::Many => Target::Agent,
            Who::Nobody if kept && self.focused_pane().is_some() => Target::Line,
            _ => Target::Nowhere,
        }
    }

    /// Puts a piece of the change on the line of an agent, for it to be told of it, and goes back.
    fn send_hunk(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.hunk_target(cx);
        if target == Target::Nowhere {
            cx.emit(WorkspaceEvent::Tell(tr!(NOT_HERE).to_string()));
            return;
        }
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        let Looked::Shown(shown) = &peek.state else { return };
        let Some(hunk) = shown.hunks.get(ix) else { return };
        let text = hunk.for_agent(&peek.path);
        if target == Target::Agent {
            self.send_to_agent(Send::Hunk(text), window, cx);
        } else if self.paste_into_focused_or_chat(&text, window, cx) {
            self.close_peek(window, cx);
        }
    }

    /// The keys of the change that is looked at: Esc puts it away, and the
    /// others read it.
    fn peek_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        let modifiers = event.keystroke.modifiers;
        // The moves that another editor's diff puts on Alt are the moves that `[` and `n` make here: `⌥H` is the file before this one, and `⌥F5` and `⌥J` the next
        // piece (b3617, b3618, b3615). Only with Alt alone held, and not while a comment is typed (the field has the keys then, and Alt is how some keyboards type).
        if modifiers.alt && !(modifiers.platform || modifiers.control || modifiers.shift) && peek.writing.is_none() {
            let kit = peek.kit.is_some();
            match event.keystroke.key.as_str() {
                "h" => self.peek_file(false, window, cx),
                "f5" | "j" if kit => self.kit_hop(true, cx),
                "f5" | "j" => self.peek_hop(true),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if modifiers.platform || modifiers.control || modifiers.alt {
            return;
        }
        // The bar of the find has the keyboard (b3573): what is typed in its field is not a key of the change (`j` is a letter there), and Enter and Escape are the bar's own.
        if self.peek_find_has_keyboard(window, cx) {
            return;
        }
        // A comment is being typed: Enter puts it down and Esc lets it go. The rest is for the field.
        if peek.writing.is_some() {
            match event.keystroke.key.as_str() {
                "enter" => self.comment_down(window, cx),
                "escape" => self.comment_leave(window, cx),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let scroll = peek.scroll.clone();
        let kit = peek.kit.is_some();
        let find_open = peek.find.is_open();
        let all = peek.all;
        let (path, scope, mark) = (peek.path.clone(), peek.scope, peek.mark);
        let page = (f32::from(scroll.bounds().size.height) - 60.0).max(120.0);
        let line = 3.0 * LINE;
        let go = |to: f32| {
            let most = f32::from(scroll.max_offset().y);
            let y = to.clamp(0.0, most);
            scroll.set_offset(point(px(0.0), px(-y)));
        };
        let at = f32::from(scroll.offset().y).abs();
        match event.keystroke.key.as_str() {
            // With the bar of the find open Escape puts the bar away first, and the change at the next press.
            "escape" if find_open => self.peek_find_close(window, cx),
            // Lines that Command-A picked are let go before the change is put away.
            "escape" if all => self.kit_clear(cx),
            "escape" => self.close_peek(window, cx),
            // The kit's viewer scrolls by these keys itself.
            "down" | "j" if !kit => go(at + line),
            "up" | "k" if !kit => go(at - line),
            "pagedown" | "space" if !kit => go(at + page),
            "pageup" if !kit => go(at - page),
            "home" if !kit => go(0.0),
            "end" if !kit => go(f32::MAX),
            "n" if kit => self.kit_hop(true, cx),
            "p" if kit => self.kit_hop(false, cx),
            "n" | "p" if !kit => self.peek_hop(event.keystroke.key == "n"),
            // The differences of whitespace at the edges of a line are hidden, or shown again (`trim`).
            "w" if !kit && !modifiers.shift => self.files.card.ignore_trim = !self.files.card.ignore_trim,
            "c" if kit => self.kit_comment_here(window, cx),
            "s" if kit => self.kit_send_selection(window, cx),
            // More lines around the piece that is being read: `z` twenty on each side of it, `shift-z` every stretch whole.
            "z" if !kit => self.peek_more_key(modifiers.shift, cx),
            "]" => self.peek_file(true, window, cx),
            "[" => self.peek_file(false, window, cx),
            // The file is viewed, or is not any more (`card::viewed`): the same press as on its box in the list.
            "v" if !modifiers.shift => self.viewed_toggle(&path, scope, mark, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// ⌘L (`add-to-prompt`): the act of the button `Add to prompt` that the change has under its head, as a key and no second button (b509). The lines that are
    /// picked out in the kit's viewer go when there are any, else the comments that are ready (written and not handed over yet, or written over since
    /// they were: b2081); with neither the head has no such button and the key does nothing, and so while a comment is being typed (the field has the keys then).
    fn peek_add_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_ref() else { return cx.propagate() };
        if peek.writing.is_some() {
            return cx.propagate();
        }
        if !self.kit_selection().is_empty() {
            return self.kit_send_selection(window, cx);
        }
        // The notes that went stay on their lines (b2081) and are not what the key hands over: only those that are ready are.
        let ready = self.files.card.review.as_ref().filter(|review| review.root == peek.root && !peek.past()).map_or(0, |review| diff::tally(&review.comments).ready());
        if ready > 0 {
            return self.review_send(window, cx);
        }
        cx.propagate();
    }

    /// The change over the panes, with a button for each piece of it that
    /// hands the piece to the agent in front.
    pub(super) fn render_peek(&self, area: Rect, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(peek) = self.files.card.peek.as_ref() else {
            return div().into_any_element();
        };
        let mono = SharedString::from(self.config.font.code_mono().to_string());
        let size = self.code_size();
        let counts = match &peek.state {
            Looked::Shown(shown) => Some(shown.counts()),
            _ => None,
        };
        let target = self.hunk_target(cx);
        let label = target.label();
        let (here, review_tally) = match self.files.card.review.as_ref().filter(|review| review.root == peek.root && !peek.past()) {
            Some(review) => (
                review.comments.iter().enumerate().filter(|(_, comment)| comment.path == peek.path).collect::<Vec<_>>(),
                diff::tally(&review.comments),
            ),
            None => (Vec::new(), diff::Tally::default()),
        };
        let room = head_room(area.w);
        let words = send_words(target, label, room);
        let updated = peek.updated.is_some_and(|at| at.elapsed() < UPDATED_FOR);
        let kit = peek.kit.as_ref().filter(|_| matches!(peek.state, Looked::Shown(_)));
        let hint = kit.is_none() && matches!(peek.state, Looked::Shown(_)) && review_tally.total == 0 && room.hint && !peek.past();
        // The arrows go to the next file of the list that the change is of: the changes of the working tree, or, for an older turn, the
        // files of that turn (`peek_neighbour`).
        let parts = Parts::of(area.w, matches!(peek.state, Looked::Shown(_)), updated, hint);
        // A viewed file's change stands as one line, with the press that shows it (`card::viewed`).
        let folded = match &peek.state {
            Looked::Shown(shown) if kit.is_none() => self.viewed_fold(peek, shown),
            _ => None,
        };
        let header = self.peek_head(peek, (area.w, counts, parts), &mono, window, cx);
        // The find's bar, when it is open (b3573): a row of its own under the head, over the review's.
        let find_bar = self.peek_find_bar(peek, area.w, cx);
        let bar = (review_tally.total > 0).then(|| self.review_bar(review_tally, target, &words, cx));
        let picked = if kit.is_some() || peek.all { self.kit_selection() } else { Vec::new() };
        let picking = (!picked.is_empty()).then(|| self.selection_bar(picked.len(), target, &words, cx));
        let mut marks: Option<gpui_kit::Div> = None;
        // The body is a list of blocks that the scroll holds: one for each piece of the change, with the stretch before it (see `more`).
        let body: Vec<gpui_kit::AnyElement> = match (&peek.state, kit) {
            (Looked::Reading, _) => vec![div().p(px(8.0)).child(said(tr!("Reading\u{2026}"), theme)).into_any_element()],
            (Looked::Said(text), _) => vec![div().p(px(8.0)).child(said(text.clone(), theme)).into_any_element()],
            (Looked::Shown(shown), Some(kit)) => vec![self.render_kit(peek, kit, shown, &here, cx)],
            (Looked::Shown(_), None) if folded.is_some() => {
                vec![self.viewed_fold_line(folded.unwrap_or_default(), &peek.path, peek.print.unwrap_or_default(), cx)]
            }
            (Looked::Shown(shown), None) => {
                let split = self.config.diff_view == crate::config::DiffView::Split;
                let opened = peek.more.plan(shown);
                let extra: Vec<usize> = opened.as_ref().map(more::Plan::rows).unwrap_or_default();
                // Where along the change the lines that were put in and taken out are: a track at its edge shows it at a glance.
                marks = Some(ticks(&row_marks_around(&shown.hunks, split, MOST_DRAWN, &extra))).filter(|along| !along.is_empty()).map(|along| {
                    probe::named(marker_track(&along, theme), || "peek-diff-markers".to_string())
                });
                let mut left = MOST_DRAWN;
                let mut flat = 0;
                let mut put = vec![false; here.len()];
                let mut blocks: Vec<gpui_kit::AnyElement> = Vec::new();
                let block = || div().flex_none().w_full().flex().flex_col();
                let mut column = block();
                // Where the next row stands in the body, as far as the heights are known (`near`).
                let mut y = 0.0_f32;
                // A change that is no more than whitespace says so before its first piece, inside the first block, so that the blocks stay the pieces one for one.
                if only_whitespace(shown) {
                    column = column.child(probe::named(said(tr!(ONLY_WHITESPACE), theme), || "peek-only-whitespace".to_string()));
                    y += near::SAID;
                }
                // With the differences of whitespace at the edges of a line hidden (`W`), how each line of each piece is drawn, and a line under the first that says how many are not.
                let kinds: Vec<Vec<trim::Drawn>> = if self.files.card.ignore_trim { shown.hunks.iter().map(|hunk| trim::drawn(&hunk.lines)).collect() } else { Vec::new() };
                let not_drawn: usize = kinds.iter().map(|kinds| trim::hidden(kinds)).sum();
                if not_drawn > 0 {
                    let said_of = tr_n!(not_drawn, "{n} line that differs in whitespace only is hidden: W shows it", "{n} lines that differ in whitespace only are hidden: W shows them");
                    column = column.child(probe::named(said(said_of, theme), || "peek-trim-hidden".to_string()));
                }
                // The rows are all of one height, so the ones that are far from what is seen are not built: a gap of their height stands for them (`near`).
                let row = size * 1.5;
                let nearby = self.peek_near(peek, area.h, !kinds.is_empty() || !here.is_empty());
                let mut cut = false;
                for (hunk_ix, hunk) in shown.hunks.iter().enumerate() {
                    if left == 0 {
                        column = column.child(said(tr!("The rest of the change is not drawn."), theme));
                        cut = true;
                        break;
                    }
                    if let Some(plan) = opened.as_ref() {
                        let drawn = self.peek_stretch(plan, hunk_ix, split, (&mono, size), cx);
                        y += drawn.len() as f32 * row;
                        if hunk_ix == 0 && !drawn.is_empty() {
                            // The first piece has nothing over it to be set apart from but what was opened over it.
                            column = column.child(block().pb(px(10.0)).children(drawn));
                        } else {
                            column = column.children(drawn);
                        }
                    }
                    column = column.child(self.hunk_head(hunk_ix, hunk, &mono, (target, &words), window, cx));
                    y += controls::ROW + if hunk_ix == 0 { 0.0 } else { 10.0 };
                    // How this piece's lines are drawn with the differences of whitespace hidden: empty where nothing is, and the lines are as git gave them.
                    let hidden_here = kinds.get(hunk_ix).map(Vec::as_slice).unwrap_or_default();
                    let copies = trim::copies(&hunk.lines, hidden_here);
                    if split {
                        let pairs = split_pairs(&hunk.lines);
                        let rows = pairs.len().min(left);
                        let built = nearby.map_or(0..rows, |view| near::rows_near(view, y, rows, row));
                        if built.start > 0 {
                            column = column.child(near::stand_in(built.start, row));
                            flat += built.start;
                        }
                        for (left_side, right_side) in pairs.into_iter().take(built.end).skip(built.start) {
                            let (drawn_left, drawn_right) = (trim::cell(hidden_here, &copies, left_side), trim::cell(hidden_here, &copies, right_side));
                            if drawn_left.is_none() && drawn_right.is_none() {
                                continue;
                            }
                            column = column.child(self.split_diff_line((hunk_ix, false), flat, drawn_left, drawn_right, &mono, size, cx));
                            flat += 1;
                            for (_, line) in [left_side, right_side].into_iter().flatten() {
                                if peek.writing.as_ref().is_some_and(|anchor| anchor.is_on(&peek.path, line)) {
                                    column = column.child(self.comment_composer(cx));
                                }
                                for (at, (ix, comment)) in here.iter().enumerate() {
                                    if !put[at] && comment.is_on(&peek.path, line) {
                                        put[at] = true;
                                        column = column.child(self.comment_row(*ix, comment, cx));
                                    }
                                }
                            }
                        }
                        if built.end < rows {
                            column = column.child(near::stand_in(rows - built.end, row));
                            flat += rows - built.end;
                        }
                        y += rows as f32 * row;
                    } else {
                        let rows = hunk.lines.len().min(left);
                        let built = nearby.map_or(0..rows, |view| near::rows_near(view, y, rows, row));
                        if built.start > 0 {
                            column = column.child(near::stand_in(built.start, row));
                            flat += built.start;
                        }
                        for (line_ix, line) in hunk.lines.iter().enumerate().take(built.end).skip(built.start) {
                            if hidden_here.get(line_ix) == Some(&trim::Drawn::Hidden) {
                                continue;
                            }
                            column = column.child(self.diff_line((hunk_ix, line_ix, flat), trim::pick(&copies, line_ix, line), &mono, size, cx));
                            flat += 1;
                            if peek.writing.as_ref().is_some_and(|anchor| anchor.is_on(&peek.path, line)) {
                                column = column.child(self.comment_composer(cx));
                            }
                            for (at, (ix, comment)) in here.iter().enumerate() {
                                if comment.is_on(&peek.path, line) {
                                    put[at] = true;
                                    column = column.child(self.comment_row(*ix, comment, cx));
                                }
                            }
                        }
                        if built.end < rows {
                            column = column.child(near::stand_in(rows - built.end, row));
                            flat += rows - built.end;
                        }
                        y += rows as f32 * row;
                    }
                    left = left.saturating_sub(hunk.lines.len());
                    blocks.push(std::mem::replace(&mut column, block()).into_any_element());
                }
                // Under the last piece: what was opened there, the row that opens more, and why no row is there when none can be.
                if !cut && let Some(plan) = opened.as_ref() {
                    column = column.children(self.peek_stretch(plan, shown.hunks.len(), split, (&mono, size), cx));
                }
                if let Some(reason) = opened.as_ref().and_then(|opened| opened.said.clone()) {
                    column = column.child(said(reason, theme));
                }
                // What was written about lines that the change has not got now.
                if put.contains(&false) {
                    column = column.child(heading(tr!("Comments on lines that are not shown now"), theme));
                    for (at, (ix, comment)) in here.iter().enumerate() {
                        if !put[at] {
                            column = column.child(self.comment_row(*ix, comment, cx));
                        }
                    }
                }
                blocks.push(column.pb(px(12.0)).into_any_element());
                blocks
            }
        };
        div()
            .id("peek")
            .absolute()
            .left(px(area.x))
            .top(px(area.y))
            .w(px(area.w))
            .h(px(area.h))
            .occlude()
            .track_focus(&self.peek_focus)
            .key_context(crate::keymap::table::PEEK_CONTEXT)
            .on_action(cx.listener(|this, _: &crate::actions::AddToPrompt, window, cx| this.peek_add_key(window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::SelectAllText, _, cx| this.peek_select_all(cx)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.peek_key(event, window, cx)))
            .child(widgets::arrive(
                widgets::card_of(theme, crate::design::CARD)
                    .size_full()
                    .child(header)
                    .children(find_bar)
                    .children(bar)
                    .children(picking)
                    .child(if kit.is_some() {
                        body.into_iter().next().unwrap_or_else(|| div().into_any_element())
                    } else {
                        // The track of marks lies under the scrollbar, which is added after what it holds.
                        widgets::scrolling(
                            div()
                                .relative()
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .child(probe::named(
                                    div()
                                        .id("peek-body")
                                        .flex_1()
                                        .min_h_0()
                                        .flex()
                                        .flex_col()
                                        .overflow_y_scroll()
                                        .track_scroll(&peek.scroll)
                                        .children(body),
                                    || "peek-body".to_string(),
                                ))
                                .children(marks),
                            &peek.scroll,
                        )
                        .into_any_element()
                    }),
                "peek-card",
            ))
            .into_any_element()
    }

    /// The head of the change: its mark, its path, what it put in and took out, and the way to put it away. One size for the
    /// title (the name of the file) and one for all the rest; mono for the path and the numbers only. What there is not room for
    /// goes in the order the width asks (see `head_room`), and the path gives way before the close does. The buttons of it are stops of the
    /// Tab key, each with the ring of a key (`card_stop`).
    fn peek_head(
        &self,
        peek: &Peek,
        (width, counts, parts): (f32, Option<(usize, usize)>, Parts),
        mono: &SharedString,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let theme = self.theme;
        let counts = counts.map(|(added, removed)| diff::Count { added, removed, binary: false });
        let (folders, name) = fit_path(&peek.path, path_room(width, counts.as_ref(), parts));
        let whole_path = head_path_tip(&peek.path, (folders.as_str(), name.as_str()));
        let (before, after) = self.peek_neighbours(peek);
        let tint = mark_tint(peek.mark, theme);
        div()
            .flex_none()
            .h(px(HEAD))
            .overflow_hidden()
            .pl(px(controls::MD))
            .pr(px(controls::SM))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .border_b_1()
            .border_color(theme.overlay_border)
            .child(
                div()
                    .id("peek-mark")
                    .size(px(16.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(Form::Mark)
                    .bg(tint.opacity(0.16))
                    .text_size(px(10.0))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(tint)
                    .tooltip(widgets::tip(peek.mark.title(), None, None, theme))
                    .child(peek.mark.letter()),
            )
            // The file and the folders before it are one line in one size (`name_and_rest`): the folders were `SECOND` beside a name of `TITLE`.
            // `path_room` counts the letters of this line at `TITLE`, so it is the width that it takes now.
            // The line holds the room it had, as the wrapper is a row of one that shrinks as it did; the whole path is its tip where the line shows less of it.
            .child(
                div()
                    .id("peek-path")
                    .min_w_0()
                    .flex()
                    .when_some(whole_path, |line, whole| line.tooltip(widgets::tip_of(whole, None, theme)))
                    .child(
                        super::name_and_rest::name_and_rest(
                            TITLE,
                            6.0,
                            (SharedString::from(name), theme.text, gpui_kit::FontWeight::SEMIBOLD),
                            Some(folders).filter(|folders| !folders.is_empty()).map(|folders| (SharedString::from(folders), theme.text_faint)),
                            ("peek-title", 0),
                        )
                        .font_family(mono.clone()),
                    ),
            )
            .children(
                counts
                    .and_then(|count| counts_text(Some(&count), theme))
                    .map(|counts| counts.font_family(mono.clone()).text_size(px(SECOND))),
            )
            .child(div().flex_1())
            .when(parts.updated, |head| head.child(div().flex_none().text_size(px(SECOND)).text_color(theme.text_dim).child(tr!("Updated"))))
            .when(parts.hint, |head| {
                head.child(div().flex_none().text_size(px(SECOND)).text_color(theme.text_faint).child(tr!("Click a line to comment")))
            })
            .when(parts.toggle, |head| head.child(self.view_toggle(window, cx)))
            .when(parts.steps, |head| {
                head.child(self.step_button("peek-prev-file", assets::CHEVRON_UP, tr!("Previous file"), "[", before, false, window, cx))
                    .child(self.step_button("peek-next-file", assets::CHEVRON_DOWN, tr!("Next file"), "]", after, true, window, cx))
            })
            .when(parts.menu, |head| head.child(self.menu_button(window, cx)))
            .child(
                self.card_stop(
                    "peek-close",
                    probe::named(
                        round_button("peek-close", assets::CLOSE, theme, 22.0)
                            .tooltip(widgets::tip(tr!("Close"), None, Some(tr!("Esc").to_string()), theme))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_peek(window, cx))),
                        || "peek-close".to_string(),
                    ),
                    crate::design::Corner::CAPSULE,
                    window,
                    cx,
                    |this, window, cx| this.close_peek(window, cx),
                )
                .flex_none(),
            )
    }

    /// Where `[` and `]` go from the file that is looked at: its place, in the list that the keys walk, of the file after it (`forward`) or the one
    /// before it. The list is the changed files of the working tree, or, for a file of an older turn, the files of THAT turn in the order of its
    /// rows (the turn is only read, and the arrows stay inside it). The two buttons of the head and the two keys all ask this one function, so
    /// they never differ about where an end is.
    pub(super) fn peek_neighbour(&self, peek: &Peek, forward: bool) -> Option<usize> {
        let paths: Vec<&str> = match (peek.turn, peek.commit.as_deref()) {
            (Some(number), _) => self.turn_files(number)?.iter().map(|file| file.change.path.as_str()).collect(),
            (None, Some(oid)) => self.commit_files(&peek.root, oid)?.iter().map(|file| file.path.as_str()).collect(),
            (None, None) => self.files.tree.as_ref()?.changes().iter().map(|change| change.path.as_str()).collect(),
        };
        kit::neighbour(&paths, &peek.path, forward)
    }

    /// The files of the commit that the Branch view's page is open on, in the order of the page: the list that `[` and `]` walk for a file of that commit.
    pub(super) fn commit_files(&self, root: &Path, oid: &str) -> Option<&[crate::gitops::Changed]> {
        let viewing = self.files.card.ship.folders.get(root)?.commit.as_ref().filter(|viewing| viewing.oid == oid)?;
        Some(viewing.got.as_ref()?.as_ref().ok()?.files.as_slice())
    }

    /// Whether there is a file before this one and after it, as `[` and `]` count them (`peek_neighbour`).
    fn peek_neighbours(&self, peek: &Peek) -> (bool, bool) {
        (self.peek_neighbour(peek, false).is_some(), self.peek_neighbour(peek, true).is_some())
    }

    /// A round button of the head that goes to the file before or after this one among the changed files. At the end of the list
    /// it is dim and does nothing, and the Tab key passes it by; otherwise it is a stop of that key.
    #[allow(clippy::too_many_arguments)]
    fn step_button(
        &self,
        id: &'static str,
        icon: &'static str,
        label: &'static str,
        key: &'static str,
        on: bool,
        forward: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let button = probe::named(
            round_button(id, icon, theme, 22.0)
                .tooltip(widgets::tip(label, None, Some(key.to_string()), theme))
                .when(!on, |button| button.opacity(controls::DISABLED).cursor_default())
                .when(on, |button| button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.peek_file(forward, window, cx)))),
            move || id.to_string(),
        );
        if !on {
            return button.into_any_element();
        }
        self.card_stop(id, button, Form::Press.corner(), window, cx, move |this, window, cx| this.peek_file(forward, window, cx)).flex_none().into_any_element()
    }

    /// The three dots of the head: the menu of the file that the change is of, the one that a row of the Changes list has on its right button, for an
    /// overlay that has the room (`MENU_FROM`). It is a stop of the Tab key, and Enter or Space on it opens the menu where the button is.
    fn menu_button(&self, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let button = probe::named(
            round_button("peek-menu", assets::MORE, theme, 22.0)
                .tooltip(widgets::tip(tr!("More"), None, None, theme))
                .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.peek_menu(event.position(), window, cx))),
            || "peek-menu".to_string(),
        );
        self.card_stop("peek-menu", button, Form::Press.corner(), window, cx, |this, window, cx| {
            let spot = probe::context_menu_at("peek-menu", (600.0, 80.0), window);
            this.peek_menu(spot, window, cx);
        })
        .flex_none()
        .into_any_element()
    }

    /// The menu of the file that the change is of, opened where the three dots (or the key on them) asked for it: the lines of a row of the Changes list.
    fn peek_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.files.card.peek.as_ref().map(|peek| peek.root.join(&peek.path)) {
            self.open_files_menu(path, false, at, window, cx);
        }
    }

    /// `n` and `p` in the body that Cursio draws: the view goes to the start of the next piece of the change, or of the one that is read and then of the
    /// one before it (`piece_hop`). The places are read off the scroll, whose first blocks are the pieces one for one, with one more under the last. The
    /// count of the pieces is the change's (as `more::piece_in_view` goes by it), never the count of the scroll's children: an offscreen build puts the
    /// probe's mark (`probe::named`) after the blocks, drawn over the whole body, and its top is the top of the view, so it would be taken for the block
    /// that is read and `n` would have nowhere to go.
    fn peek_hop(&self, forward: bool) {
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        let Looked::Shown(shown) = &peek.state else { return };
        let scroll = &peek.scroll;
        let tops: Vec<f32> = (0..=shown.hunks.len()).map_while(|ix| scroll.bounds_for_item(ix)).map(|block| f32::from(block.top())).collect();
        let (top, into) = block_at(&tops, f32::from(scroll.bounds().top() - scroll.offset().y));
        if let Some(to) = piece_hop(top, into, tops.len().saturating_sub(1), forward) {
            scroll.scroll_to_top_of_item(to);
        }
    }

    /// The title of the tip of a button that adds `what` to the prompt of the agent in front: the button has the one name of the act
    /// (`Add to prompt`) wherever it lands, and the tip says whose prompt, by the name of the agent that is in front (`Add this piece to
    /// Claude’s prompt`), or of an agent that is not (`to an agent’s prompt`). A sentence for each thing that is added, not one with the
    /// thing as a hole: a language that bends the noun by its case cannot take it from a hole.
    pub(super) fn add_to_agent(&self, what: Adds, cx: &gpui_kit::App) -> String {
        let pane = self.tabs.get(self.active).map(|tab| tab.focused);
        let name = pane.and_then(|pane| self.agents(cx).into_iter().find(|agent| agent.key.1 == pane).map(|agent| agent.title().to_string()));
        match (what, name) {
            (Adds::Piece, Some(name)) => tr_f!("Add this piece to {name}\u{2019}s prompt", name = name),
            (Adds::Piece, None) => tr!("Add this piece to an agent\u{2019}s prompt").to_string(),
            (Adds::Comments, Some(name)) => tr_f!("Add the comments to {name}\u{2019}s prompt", name = name),
            (Adds::Comments, None) => tr!("Add the comments to an agent\u{2019}s prompt").to_string(),
            (Adds::Lines, Some(name)) => tr_f!("Add these lines to {name}\u{2019}s prompt", name = name),
            (Adds::Lines, None) => tr!("Add these lines to an agent\u{2019}s prompt").to_string(),
        }
    }

    /// The tip of the button of a piece of a change: where it goes (see `add_to_agent`), and what the pane does with it.
    fn hunk_help(&self, target: Target, cx: &gpui_kit::App) -> (String, &'static str) {
        match target {
            Target::Agent => (self.add_to_agent(Adds::Piece, cx), tr!("It goes on that pane’s line, to add to and send")),
            Target::Line => (tr!("Add this piece to the line in front").to_string(), tr!("It is not run: it waits there for you")),
            Target::Nowhere => (tr!("The pane in front does not take it").to_string(), tr!("Bring an agent in front: it would run there as lines that are typed")),
        }
    }

    /// The button that adds something to the prompt of the agent in front: one look wherever it is. It is lit when the pane takes what it
    /// hands, and quiet when it does not, still clickable, for a click says why.
    fn send_pill(&self, id: impl Into<ElementId>, words: &str, target: Target, help: (String, &str)) -> widgets::Pill {
        let theme = self.theme;
        let colours = if target == Target::Nowhere {
            widgets::Colours { fill: theme.chip, text: theme.text_faint, hover: theme.pill_hover, press: crate::design::press(&theme) }
        } else {
            widgets::Colours {
                // accent: press — the tinted button palette of the diff view (fill)
                fill: theme.accent.opacity(0.14),
                // accent: press — the tinted button palette of the diff view (text)
                text: theme.accent,
                // accent: press — the tinted button palette of the diff view (hover)
                hover: theme.accent.opacity(0.26),
                // accent: press — the tinted button palette of the diff view (pressed)
                press: theme.accent.opacity(0.4),
            }
        };
        widgets::pill(id, 22.0, colours)
            .px(px(9.0))
            .text_size(px(SECOND))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .child(glyph(ADD_ICON, controls::ICON, colours.text))
            .child(SharedString::from(words.to_string()))
            .tooltip(widgets::tip_with(help.0, help.1.to_string(), theme))
    }

    /// The line over a piece of a change: where it is in the file, what it put in and took out, and the button that hands it
    /// to the agent.
    fn hunk_head(
        &self,
        ix: usize,
        hunk: &diff::Hunk,
        mono: &SharedString,
        (target, words): (Target, &str),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (added, removed) = hunk.counts();
        // A turn or a commit that is over is only looked at: its piece is not handed to the agent as if it were what the folder holds now.
        let past = self.files.card.peek.as_ref().is_some_and(Peek::past);
        let button = self
            .send_pill(("peek-send", ix), words, target, self.hunk_help(target, cx))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.send_hunk(ix, window, cx)));
        div()
            .flex_none()
            .w_full()
            .h(px(controls::ROW))
            .overflow_hidden()
            .mt(px(if ix == 0 { 0.0 } else { 10.0 }))
            .px(px(controls::MD))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .bg(theme.chip)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(mono.clone())
                    .text_size(px(SECOND))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(hunk.head.clone())),
            )
            .children(counts_text(Some(&diff::Count { added, removed, binary: false }), theme).map(|counts| counts.font_family(mono.clone()).text_size(px(SECOND))))
            .children(self.ship_hunk_buttons(ix, window, cx))
            // The button has a fill, so the ring of the key is laid over it (`card_stop_over`).
            .children((!past).then(|| {
                self.card_stop_over(
                    &format!("peek-send-{ix}"),
                    probe::named(button, move || format!("peek-send-{ix}")),
                    Form::Chip.corner(),
                    window,
                    cx,
                    move |this, window, cx| this.send_hunk(ix, window, cx),
                )
                .flex_none()
            }))
            .into_any_element()
    }

    /// Side-by-side split row for a hunk when `diff_view == DiffView::Split` and `diff_kit` is off. `opened`: it is a line that was opened
    /// around the pieces (see `more`), which is no line of a piece: it takes no click, `hunk_ix` is not a piece, and the number that stands
    /// for its place in the piece is its line in the file.
    #[allow(clippy::too_many_arguments)]
    fn split_diff_line(
        &self,
        (hunk_ix, opened): (usize, bool),
        flat: usize,
        left_side: Option<(usize, &diff::Line)>,
        right_side: Option<(usize, &diff::Line)>,
        mono: &SharedString,
        size: f32,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ids = if opened { ("peek-ctx-l", "peek-ctx-r", "peek-ctx-row") } else { ("peek-split-l", "peek-split-r", "peek-split-row") };
        let cell = |side: Option<(usize, &diff::Line)>, is_right: bool| {
            let Some((line_ix, line)) = side else {
                return div()
                    .flex_1()
                    .min_w_0()
                    .h(px(size * 1.5))
                    .when(is_right, |d| d.border_l_1().border_color(theme.overlay_border))
                    .into_any_element();
            };
            let (sign, tint, ground) = match line.side {
                diff::Side::Added => ("+", Some(theme.diff_add()), Some(theme.diff_tint(true).opacity(theme.diff_wash(0.13)))),
                diff::Side::Removed => ("\u{2212}", Some(theme.diff_del()), Some(theme.diff_tint(false).opacity(theme.diff_wash(0.13)))),
                diff::Side::Context | diff::Side::Note => (" ", None, None),
            };
            let hovered = match line.side {
                diff::Side::Added => theme.diff_tint(true).opacity(theme.diff_wash(0.24)),
                diff::Side::Removed => theme.diff_tint(false).opacity(theme.diff_wash(0.24)),
                diff::Side::Context | diff::Side::Note => theme.pill_hover,
            };
            let num = if is_right { line.new } else { line.old };
            let half = div()
                .id((if is_right { ids.1 } else { ids.0 }, flat))
                .flex_1()
                .min_w_0()
                .h(px(size * 1.5))
                .flex()
                .items_center()
                .font_family(mono.clone())
                .text_size(px(size))
                .when(is_right, |d| d.border_l_1().border_color(theme.overlay_border))
                .when_some(ground, |d, g| d.bg(g))
                .when(line.side != diff::Side::Note && !opened, |d| {
                    d.cursor_pointer().hover(|s| s.bg(hovered)).on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| this.comment_on(hunk_ix, line_ix, window, cx),
                    ))
                })
                .child(
                    div()
                        .w(px(38.0))
                        .flex_none()
                        .pr(px(6.0))
                        .flex()
                        .justify_end()
                        .text_color(theme.text_faint)
                        .child(num.map(|n| n.to_string()).unwrap_or_default()),
                )
                .child(div().w(px(14.0)).flex_none().text_color(tint.unwrap_or(theme.text_faint)).child(sign))
                .child(find::in_cell(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .pr(px(8.0))
                        .text_color(if tint.is_some() { theme.text } else { theme.text_dim }),
                    &line.text,
                    // The words of the find that stand in this line (b3573); a line that was opened around the pieces is no line of the change and has none.
                    (!opened).then(|| ((hunk_ix, line_ix), self.peek_find_row((hunk_ix, line_ix), &line.text))),
                    theme,
                ));
            if !is_right || left_side.is_none() {
                probe::named(half, move || if opened { format!("peek-context-{line_ix}") } else { format!("peek-line-{hunk_ix}-{line_ix}") })
                    .into_any_element()
            } else {
                half.into_any_element()
            }
        };
        div()
            .id((ids.2, flat))
            .flex_none()
            .w_full()
            .h(px(size * 1.5))
            .flex()
            .items_center()
            .child(cell(left_side, false))
            .child(cell(right_side, true))
            .into_any_element()
    }

    /// One line of a change: where it was, where it is, and what it says. A click on it opens the place for
    /// a comment about it.
    fn diff_line(
        &self,
        (hunk_ix, line_ix, flat): (usize, usize, usize),
        line: &diff::Line,
        mono: &SharedString,
        size: f32,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let row = self.line_row(("peek-line", flat), Some((hunk_ix, line_ix)), line, mono, size, cx);
        probe::named(row, move || format!("peek-line-{hunk_ix}-{line_ix}")).into_any_element()
    }

    /// The row of one line of a change. `click` is the piece and the line that a click on it writes a comment about: a line that was opened
    /// around the pieces (see `more`) is no line of a piece and has none, and takes no click.
    pub(super) fn line_row(
        &self,
        id: (&'static str, usize),
        click: Option<(usize, usize)>,
        line: &diff::Line,
        mono: &SharedString,
        size: f32,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let theme = self.theme;
        let (sign, tint, ground) = match line.side {
            diff::Side::Added => ("+", Some(theme.diff_add()), Some(theme.diff_tint(true).opacity(theme.diff_wash(0.13)))),
            diff::Side::Removed => ("\u{2212}", Some(theme.diff_del()), Some(theme.diff_tint(false).opacity(theme.diff_wash(0.13)))),
            diff::Side::Context | diff::Side::Note => (" ", None, None),
        };
        let hovered = match line.side {
            diff::Side::Added => theme.diff_tint(true).opacity(theme.diff_wash(0.24)),
            diff::Side::Removed => theme.diff_tint(false).opacity(theme.diff_wash(0.24)),
            diff::Side::Context | diff::Side::Note => theme.pill_hover,
        };
        let number = |at: Option<usize>| {
            div()
                .w(px(40.0))
                .flex_none()
                .pr(px(8.0))
                .flex()
                .justify_end()
                .text_color(theme.text_faint)
                .child(at.map(|at| at.to_string()).unwrap_or_default())
        };
        div()
            .id(id)
            .flex_none()
            .w_full()
            .h(px(size * 1.5))
            .flex()
            .items_center()
            .font_family(mono.clone())
            .text_size(px(size))
            .when_some(ground, |row, ground| row.bg(ground))
            .when_some(click.filter(|_| line.side != diff::Side::Note), |row, (hunk_ix, line_ix)| {
                row.cursor_pointer().hover(|style| style.bg(hovered)).on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| this.comment_on(hunk_ix, line_ix, window, cx),
                ))
            })
            .child(number(line.old))
            .child(number(line.new))
            .child(div().w(px(16.0)).flex_none().text_color(tint.unwrap_or(theme.text_faint)).child(sign))
            .child(find::in_cell(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .pr(px(12.0))
                    .text_color(if tint.is_some() { theme.text } else { theme.text_dim }),
                &line.text,
                // The words of the find that stand in this line (b3573); a line that was opened around the pieces has no place in a piece and none.
                click.map(|at| (at, self.peek_find_row(at, &line.text))),
                theme,
            ))
    }

    /// The place for a comment, under the line it is about.
    fn comment_composer(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        composer_row(
            self.theme,
            self.files.card.field.clone(),
            UNDER_TEXT,
            cx.listener(|this, _: &ClickEvent, window, cx| this.comment_down(window, cx)),
            cx.listener(|this, _: &ClickEvent, window, cx| this.comment_leave(window, cx)),
        )
    }

    /// A comment that was put down, under its line: its words, how it stands with the agent (new, handed over to whom and when, or written over
    /// since), and the buttons to write it over or take it back, and to hand it over again where it was written over.
    fn comment_row(&self, ix: usize, comment: &diff::Comment, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let facts = note_facts(comment);
        let add: Option<Does> = (facts.mood == Mood::Edited).then(|| Box::new(cx.listener(|this, _: &ClickEvent, window, cx| this.review_send(window, cx))) as Does);
        note_row(
            self.theme,
            ix,
            &facts,
            UNDER_TEXT,
            cx.listener(move |this, _: &ClickEvent, window, cx| this.comment_edit(ix, window, cx)),
            cx.listener(move |this, _: &ClickEvent, _, cx| this.comment_remove(ix, cx)),
            add,
        )
    }

    /// Under the head, while there are comments: how many, and the buttons that hand them to the agent in front (as the pane takes
    /// them) or take them all back. It is a row of its own so that nothing in the head has to give way for it.
    fn review_bar(&self, tally: diff::Tally, target: Target, words: &str, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        div()
            .flex_none()
            .h(px(BAR))
            .pl(px(controls::MD))
            .pr(px(controls::SM))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .border_b_1()
            .border_color(theme.overlay_border)
            // accent: owed — the tint of a head band in the diff view (B6)
            .bg(theme.accent.opacity(0.06))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(SECOND))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(review_words(&tally, false))),
            )
            .child(div().flex_1())
            .child(probe::named(
                small_button("peek-review-discard", tr!("Discard"), false, theme)
                    .tooltip(widgets::tip(tr!("Take all the comments back"), None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.review_discard(cx))),
                || "peek-review-discard".to_string(),
            ))
            // The button is there while something waits to go: notes that went stay on their lines and are not handed over a second time.
            .children((tally.ready() > 0).then(|| probe::named(self.review_send_button("peek-review-send", target, words, cx), || "peek-review-send".to_string())))
    }

    /// The button that hands the comments to the agent in front, or says that it cannot.
    fn review_send_button(&self, id: &'static str, target: Target, label: &str, cx: &mut Context<Self>) -> widgets::Pill {
        let help = match target {
            Target::Agent => (self.add_to_agent(Adds::Comments, cx), tr!("They go on that pane’s line as one message, to add to and send")),
            Target::Line => (tr!("Add the comments to the line in front").to_string(), tr!("They are not run: they wait there for you")),
            Target::Nowhere => (tr!("The pane in front does not take them").to_string(), tr!("Bring an agent in front: it would run there as lines that are typed")),
        };
        self.send_pill(id, label, target, help).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.review_send(window, cx)))
    }

    /// At the top of the changes: what was written, and the buttons that hand it over or take it back.
    pub(super) fn review_banner(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let root = self.files.tree.as_ref()?.root();
        let review = self.files.card.review.as_ref().filter(|review| review.root == root)?;
        let tally = diff::tally(&review.comments);
        let target = self.hunk_target(cx);
        let label = send_words(target, target.label(), Room { hint: false, words: true });
        let said = review_words(&tally, true);
        Some(
            div()
                .flex_none()
                .mx(px(2.0))
                .my(px(2.0))
                .px(px(6.0))
                .py(px(4.0))
                .shaped(Form::Card)
                // accent: owed — the tint of a comment pill banner in the diff view (B6)
                .bg(theme.accent.opacity(0.08))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(div().text_size(px(12.0)).text_color(theme.text).child(said))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(4.0))
                        // Notes that went stay on their lines and are not handed over a second time: the button is there while one waits.
                        .children((tally.ready() > 0).then(|| probe::named(self.review_send_button("review-send", target, &label, cx), || "review-send".to_string())))
                        .child(probe::named(
                            small_button("review-discard", tr!("Discard"), false, theme)
                                .tooltip(widgets::tip(tr!("Take all the comments back"), None, None, theme))
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.review_discard(cx))),
                            || "review-discard".to_string(),
                        )),
                )
                .into_any_element(),
        )
    }

    /// What the review and the change that is looked at say of themselves, in words, for the harness.
    pub(super) fn peek_describe(&self, out: &mut String, cx: &gpui_kit::App) {
        if let Some(review) = &self.files.card.review {
            // How each note stands with the agent (b2081): nothing for one that is new, who got it, or that it was written over since it went.
            let told: Vec<String> = review
                .comments
                .iter()
                .map(|comment| {
                    let state = match &comment.sent {
                        diff::Sent::Not => String::new(),
                        diff::Sent::To { who, .. } => format!(" (sent to {who})"),
                        diff::Sent::Edited => " (edited)".to_string(),
                    };
                    format!("{} {} \"{}\"{state}", comment.path, comment.place(), comment.said)
                })
                .collect();
            out.push_str(&format!("review: {}: {}\n", review.comments.len(), told.join("; ")));
        }
        if let Some(peek) = &self.files.card.peek {
            if peek.writing.is_some() {
                out.push_str("writing a comment\n");
            }
            out.push_str(&match &peek.state {
                Looked::Reading => format!("peek: {} reading\n", peek.path),
                Looked::Said(text) => format!("peek: {}: {text}\n", peek.path),
                // A commit that is over has no button, no tip and no part of the index either: only what it did to the file.
                Looked::Shown(shown) if peek.commit.is_some() => {
                    let (added, removed) = shown.counts();
                    format!(
                        "peek: {} {} +{added} -{removed}, {} hunk{}, commit {}, read only\n",
                        peek.path,
                        peek.mark.letter(),
                        shown.hunks.len(),
                        if shown.hunks.len() == 1 { "" } else { "s" },
                        peek.commit.as_deref().unwrap_or_default().chars().take(7).collect::<String>(),
                    )
                }
                // A turn that is over has no button, no tip and no part of the index: only what it did to the file.
                Looked::Shown(shown) if peek.turn.is_some() => {
                    let (added, removed) = shown.counts();
                    format!(
                        "peek: {} {} +{added} -{removed}, {} hunk{}, turn {}, read only\n",
                        peek.path,
                        peek.mark.letter(),
                        shown.hunks.len(),
                        if shown.hunks.len() == 1 { "" } else { "s" },
                        peek.turn.unwrap_or_default(),
                    )
                }
                Looked::Shown(shown) => {
                    let (added, removed) = shown.counts();
                    let target = self.hunk_target(cx);
                    format!(
                        "peek: {} {} +{added} -{removed}, {} hunk{}, scrolled {:.0}/{:.0}, button: {}, tip: {}{}\n",
                        peek.path,
                        peek.mark.letter(),
                        shown.hunks.len(),
                        if shown.hunks.len() == 1 { "" } else { "s" },
                        f32::from(peek.scroll.offset().y).abs(),
                        f32::from(peek.scroll.max_offset().y),
                        target.label(),
                        self.hunk_help(target, cx).0,
                        if peek.updated.is_some_and(|at| at.elapsed() < UPDATED_FOR) { ", updated" } else { "" },
                    )
                }
            });
            // What was opened around the pieces, and what each stretch offers.
            if let (Looked::Shown(shown), None) = (&peek.state, &peek.kit) {
                out.push_str(&peek.more.describe(shown));
            }
            // The marks along the edge of the change: how many runs of lines put in and taken out they stand for.
            if let (Looked::Shown(shown), None) = (&peek.state, &peek.kit) {
                let along = ticks(&row_marks(&shown.hunks, self.config.diff_view == crate::config::DiffView::Split, MOST_DRAWN));
                if !along.is_empty() {
                    let added = along.iter().filter(|tick| tick.added).count();
                    out.push_str(&format!("peek markers: {added} added, {} removed\n", along.len() - added));
                }
            }
            match peek.scope {
                Some(gitops::Scope::Staged) => out.push_str("peek part: staged\n"),
                Some(gitops::Scope::Unstaged) => out.push_str("peek part: not staged\n"),
                Some(gitops::Scope::BranchBase) => out.push_str("peek part: branch vs base\n"),
                // `Head` is how the window reads the whole change of a file opened with no part asked for (see `diff_context`): a file is never held by it.
                None | Some(gitops::Scope::Head) => {}
            }
            if let Some(kit) = &peek.kit
                && matches!(peek.state, Looked::Shown(_))
            {
                out.push_str(&format!(
                    "kit: {}, hunk {}, {} lines picked\n",
                    self.config.diff_view.word(),
                    kit.at.map_or("none".to_string(), |at| at.to_string()),
                    self.kit_selection().len(),
                ));
                // The marks beside the viewer, as the marks along the edge of Cursio's own body are told above.
                if !kit.marks.is_empty() {
                    let added = kit.marks.iter().filter(|tick| tick.added).count();
                    out.push_str(&format!("kit markers: {added} added, {} removed\n", kit.marks.len() - added));
                }
            }
        }
        self.viewed_describe(out);
        self.preview_describe(out);
    }
}

/// A paired row of a side-by-side split diff: the left (removed/context) and right (added/context) sides.
pub(super) type SplitPair<'a> = (Option<(usize, &'a diff::Line)>, Option<(usize, &'a diff::Line)>);

/// Pairs removed and added lines of a hunk into `(left, right)` side-by-side rows for split view.
pub(super) fn split_pairs(lines: &[diff::Line]) -> Vec<SplitPair<'_>> {
    let mut out = Vec::new();
    let mut ix = 0;
    while ix < lines.len() {
        match lines[ix].side {
            diff::Side::Context | diff::Side::Note => {
                out.push((Some((ix, &lines[ix])), Some((ix, &lines[ix]))));
                ix += 1;
            }
            diff::Side::Removed => {
                let rem_start = ix;
                while ix < lines.len() && lines[ix].side == diff::Side::Removed {
                    ix += 1;
                }
                let rem_end = ix;
                let add_start = ix;
                while ix < lines.len() && lines[ix].side == diff::Side::Added {
                    ix += 1;
                }
                let add_end = ix;
                let count = (rem_end - rem_start).max(add_end - add_start);
                for offset in 0..count {
                    let left = (rem_start + offset < rem_end).then(|| (rem_start + offset, &lines[rem_start + offset]));
                    let right = (add_start + offset < add_end).then(|| (add_start + offset, &lines[add_start + offset]));
                    out.push((left, right));
                }
            }
            diff::Side::Added => {
                out.push((None, Some((ix, &lines[ix]))));
                ix += 1;
            }
        }
    }
    out
}

/// How wide the track of marks along the right edge of the change is.
const MARKS: f32 = 4.0;

/// What a row of the change holds, for the track of marks: a line that was put in, one that was taken out, or neither (the head
/// of a piece, a line that did not change, a note). In the split view a row holds both when a line is paired with another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RowMark {
    added: bool,
    removed: bool,
}

/// The rows of the change as it is drawn, one mark to a row: the head of each piece, then its lines (in the split view its pairs
/// of lines), as many as are drawn (`most`: Cursio's own body draws `MOST_DRAWN`, the kit's viewer all of them), and the one line
/// that says the rest is not drawn. The track is by these rows, so that a mark is where the lines it stands for are along the
/// length of what scrolls.
fn row_marks(hunks: &[diff::Hunk], split: bool, most: usize) -> Vec<RowMark> {
    row_marks_around(hunks, split, most, &[])
}

/// `row_marks` for a change with rows drawn around its pieces (see `more`): `extra[n]` is how many rows are drawn before the head of the
/// piece `n`, and `extra[hunks.len()]` how many after the last piece. They hold neither a line put in nor one taken out.
fn row_marks_around(hunks: &[diff::Hunk], split: bool, most: usize, extra: &[usize]) -> Vec<RowMark> {
    let mut rows = Vec::new();
    let mut left = most;
    let around = |rows: &mut Vec<RowMark>, at: usize| rows.extend(std::iter::repeat_n(RowMark::default(), extra.get(at).copied().unwrap_or(0)));
    for (ix, hunk) in hunks.iter().enumerate() {
        // Where the drawing stops, the one line that says so stands in the place of the piece and of what is around it.
        if left > 0 {
            around(&mut rows, ix);
        }
        rows.push(RowMark::default());
        if left == 0 {
            return rows;
        }
        if split {
            for (old, new) in split_pairs(&hunk.lines).into_iter().take(left) {
                rows.push(RowMark {
                    removed: old.is_some_and(|(_, line)| line.side == diff::Side::Removed),
                    added: new.is_some_and(|(_, line)| line.side == diff::Side::Added),
                });
            }
        } else {
            rows.extend(
                hunk.lines
                    .iter()
                    .take(left)
                    .map(|line| RowMark { added: line.side == diff::Side::Added, removed: line.side == diff::Side::Removed }),
            );
        }
        left = left.saturating_sub(hunk.lines.len());
    }
    around(&mut rows, hunks.len());
    rows
}

/// How many rows a track tells apart at the most: it is a few hundred points tall, and the runs of a change of many thousands of
/// rows are looked for in pairs (`ticks`), so a change of more rows than this is reduced to this many first (`coarse`).
const TRACK_ROWS: usize = 800;

/// `rows` as at most `most` rows, for a change of more rows than the track can tell apart: each row of the result holds what a
/// stretch of the rows held, so that a run of lines put in or taken out is still where it was along the whole. Fewer rows are
/// left as they are.
fn coarse(rows: &[RowMark], most: usize) -> Vec<RowMark> {
    if rows.len() <= most {
        return rows.to_vec();
    }
    (0..most)
        .map(|ix| {
            let stretch = &rows[ix * rows.len() / most..(ix + 1) * rows.len() / most];
            RowMark { added: stretch.iter().any(|row| row.added), removed: stretch.iter().any(|row| row.removed) }
        })
        .collect()
}

/// A run of lines put in or taken out, as a mark on the track.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tick {
    added: bool,
    /// Where it begins along the track, and how long it is, as parts of the whole.
    from: f32,
    len: f32,
    /// A run of the other kind is on some of the same rows (a line that was changed, in the split view): each of the two has half
    /// of the width of the track.
    shared: bool,
}

/// The marks of the track: one for each run of rows that have lines put in, and one for each run that have lines taken out, at
/// the place of the run among all the rows.
fn ticks(rows: &[RowMark]) -> Vec<Tick> {
    let total = rows.len();
    let mut runs: Vec<(bool, usize, usize)> = Vec::new();
    for added in [false, true] {
        let mut began: Option<usize> = None;
        for (ix, row) in rows.iter().enumerate() {
            let on = if added { row.added } else { row.removed };
            match (on, began) {
                (true, None) => began = Some(ix),
                (false, Some(from)) => {
                    runs.push((added, from, ix));
                    began = None;
                }
                _ => {}
            }
        }
        if let Some(from) = began {
            runs.push((added, from, total));
        }
    }
    runs.iter()
        .map(|&(added, start, end)| Tick {
            added,
            from: start as f32 / total as f32,
            len: (end - start) as f32 / total as f32,
            shared: runs.iter().any(|&(other, from, to)| other != added && from < end && start < to),
        })
        .collect()
}

/// The track along the right edge of the change, `MARKS` wide: green where lines were put in and red where they were taken out,
/// each at its place along the whole change, which is seen at a glance where it scrolls too far to show. It takes no click: the
/// scrollbar at the same edge is the one that is taken.
fn marker_track(ticks: &[Tick], theme: Theme) -> gpui_kit::Div {
    let mut track = div()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .right(px(1.0))
        .w(px(MARKS))
        .shaped(Form::Round)
        .bg(theme.text_faint.opacity(0.10));
    for tick in ticks {
        let (left, width) = match (tick.shared, tick.added) {
            (false, _) => (0.0, MARKS),
            (true, false) => (0.0, MARKS / 2.0),
            (true, true) => (MARKS / 2.0, MARKS / 2.0),
        };
        track = track.child(
            div()
                .absolute()
                .left(px(left))
                .w(px(width))
                .top(gpui_kit::relative(tick.from))
                .h(gpui_kit::relative(tick.len))
                .min_h(px(2.0))
                .bg(if tick.added { theme.diff_add().opacity(0.9) } else { theme.diff_del().opacity(0.9) }),
        );
    }
    track
}

#[cfg(test)]
mod hostile_tests;
#[cfg(all(test, feature = "offscreen"))]
mod more_tests;
#[cfg(all(test, feature = "offscreen"))]
mod add_key_tests;
#[cfg(all(test, feature = "offscreen"))]
mod sent_notes_tests;
#[cfg(all(test, feature = "offscreen"))]
mod review_chip_tests;
#[cfg(all(test, feature = "offscreen"))]
mod whitespace_tests;
#[cfg(all(test, feature = "offscreen"))]
mod hop_tests;
#[cfg(all(test, feature = "offscreen"))]
mod head_menu_tests;
#[cfg(test)]
mod head_tip_tests;
#[cfg(all(test, feature = "offscreen"))]
mod diff_keys_tests;
#[cfg(test)]
mod trim_tests;
#[cfg(all(test, feature = "offscreen"))]
mod trim_window_tests;
#[cfg(test)]
mod find_tests;
#[cfg(all(test, feature = "offscreen"))]
mod find_window_tests;
// Command-A picks every line of the change.
#[cfg(all(test, feature = "offscreen"))]
mod select_all_tests;
// Which rows of a long change are built.
#[cfg(all(test, feature = "offscreen"))]
mod near_tests;
#[cfg(test)]
mod tests {
    use super::*;

    /// A piece of a change from the signs at the head of its lines: a space, a plus, a minus.
    fn piece(signs: &str) -> diff::Hunk {
        let lines = signs
            .chars()
            .map(|sign| diff::Line {
                side: match sign {
                    '+' => diff::Side::Added,
                    '-' => diff::Side::Removed,
                    _ => diff::Side::Context,
                },
                text: String::new(),
                old: None,
                new: None,
            })
            .collect();
        diff::Hunk { head: "@@ -1 +1 @@".to_string(), lines }
    }

    #[test]
    fn the_track_of_marks_has_a_mark_for_each_run_of_lines_where_the_run_is_among_the_rows() {
        // One head and eleven lines: a run of two taken out at rows 3 and 4, then one put in at row 9.
        let rows = row_marks(&[piece("  --    +  ")], false, MOST_DRAWN);
        assert_eq!(rows.len(), 12, "a head, and a row for each line");
        let found = ticks(&rows);
        assert_eq!(found.len(), 2);
        let (red, green) = (found.iter().find(|tick| !tick.added).unwrap(), found.iter().find(|tick| tick.added).unwrap());
        assert!((red.from - 3.0 / 12.0).abs() < 1e-6 && (red.len - 2.0 / 12.0).abs() < 1e-6, "{red:?}");
        assert!((green.from - 9.0 / 12.0).abs() < 1e-6 && (green.len - 1.0 / 12.0).abs() < 1e-6, "{green:?}");
        assert!(!red.shared && !green.shared, "they are on rows of their own");
        // Nothing changed, nothing to mark.
        assert!(ticks(&row_marks(&[piece("    ")], false, MOST_DRAWN)).is_empty());
        assert!(ticks(&[]).is_empty());
    }

    #[test]
    fn the_head_of_each_piece_is_a_row_and_a_run_stops_at_the_end_of_its_piece() {
        // Two pieces: the last line of the first and the first line of the second are both put in, with a head between them.
        let rows = row_marks(&[piece(" +"), piece("+ ")], false, MOST_DRAWN);
        assert_eq!(rows.len(), 6, "two heads, and two lines each");
        let found = ticks(&rows);
        assert_eq!(found.len(), 2, "the head between them is a row that holds neither: they are two runs, not one");
        assert!(found.iter().all(|tick| tick.added));
    }

    #[test]
    fn a_run_that_reaches_the_last_row_has_its_mark_to_the_end_of_the_track() {
        let found = ticks(&row_marks(&[piece("  ++")], false, MOST_DRAWN));
        assert_eq!(found.len(), 1);
        assert!((found[0].from + found[0].len - 1.0).abs() < 1e-6, "{:?}", found[0]);
    }

    #[test]
    fn in_the_split_view_a_line_changed_is_a_row_with_both_and_the_two_marks_share_the_track() {
        // Two lines taken out and four put in: the first two of those put in are on the rows of the lines taken out, side by side,
        // and the other two have rows to themselves.
        let rows = row_marks(&[piece(" --++++ ")], true, MOST_DRAWN);
        // A head, one context row, four paired rows (two with both), and one context row.
        assert_eq!(rows.len(), 1 + 1 + 4 + 1);
        assert_eq!(rows[2], RowMark { added: true, removed: true });
        assert_eq!(rows[3], RowMark { added: true, removed: true });
        assert_eq!(rows[4], RowMark { added: true, removed: false });
        let found = ticks(&rows);
        let (red, green) = (found.iter().find(|tick| !tick.added).unwrap(), found.iter().find(|tick| tick.added).unwrap());
        assert!(red.shared && green.shared, "the run taken out and the run put in are on the same rows");
        assert!(green.len > red.len, "the run put in goes on past the one taken out");
        // The same change in the unified view has no row that holds both.
        let unified = ticks(&row_marks(&[piece(" --++++ ")], false, MOST_DRAWN));
        assert!(unified.iter().all(|tick| !tick.shared));
    }

    #[test]
    fn the_rows_of_a_change_that_is_cut_are_as_many_as_are_drawn_and_one_line_that_says_so() {
        let long = piece(&"+".repeat(MOST_DRAWN + 40));
        let rows = row_marks(&[long.clone(), piece("-")], false, MOST_DRAWN);
        // The first piece: its head and `MOST_DRAWN` lines; the second is where the cut is said, as one row.
        assert_eq!(rows.len(), 1 + MOST_DRAWN + 1);
        assert!(!rows.last().unwrap().removed, "the second piece is not drawn, so its lines have no mark");
        let found = ticks(&rows);
        assert_eq!(found.len(), 1);
        assert!(found[0].from > 0.0 && found[0].from < 0.01);
    }

    #[test]
    fn a_change_that_is_not_cut_has_a_row_for_every_line_and_a_mark_for_the_last_of_them() {
        // The kit's viewer draws all of a change, so its track is by all the rows, where Cursio's own body is cut at `MOST_DRAWN`.
        let long = piece(&format!("{}+", " ".repeat(MOST_DRAWN + 40)));
        let rows = row_marks(std::slice::from_ref(&long), false, usize::MAX);
        assert_eq!(rows.len(), 1 + MOST_DRAWN + 41);
        let found = ticks(&rows);
        assert_eq!(found.len(), 1);
        assert!((found[0].from + found[0].len - 1.0).abs() < 1e-6, "the last line is marked at the end of the track: {:?}", found[0]);
        // Cut where Cursio's own body is cut, that line is not drawn and has no mark.
        assert!(ticks(&row_marks(&[long], false, MOST_DRAWN)).is_empty());
    }

    #[test]
    fn rows_are_reduced_to_as_many_as_a_track_tells_apart_with_what_each_stretch_of_them_held() {
        let mut rows = vec![RowMark::default(); 1000];
        rows[250..260].fill(RowMark { added: true, removed: false });
        rows[700..710].fill(RowMark { added: false, removed: true });
        // Fewer rows than are asked for, and as many, are left as they are.
        assert_eq!(coarse(&rows, 1000), rows);
        assert_eq!(coarse(&rows, 5000), rows);
        assert!(coarse(&[], 5).is_empty());
        // Ten rows to one: the run put in is the one row 25 and the run taken out the one row 70, where they were along the whole.
        let few = coarse(&rows, 100);
        assert_eq!(few.len(), 100);
        assert_eq!(few.iter().filter(|row| row.added).count(), 1);
        assert_eq!(few.iter().position(|row| row.added), Some(25));
        assert_eq!(few.iter().position(|row| row.removed), Some(70));
        let (whole, reduced) = (ticks(&rows), ticks(&few));
        assert_eq!(whole.len(), reduced.len());
        for (whole, reduced) in whole.iter().zip(&reduced) {
            assert!((whole.from - reduced.from).abs() < 1e-6 && (whole.len - reduced.len).abs() < 1e-6, "{whole:?} {reduced:?}");
        }
        // Rows that do not divide evenly: every row is in one stretch and none in two, and none of the stretches is empty.
        let odd: Vec<RowMark> = (0..1003).map(|ix| RowMark { added: ix == 999, removed: false }).collect();
        let few = coarse(&odd, 100);
        assert_eq!(few.len(), 100);
        assert_eq!(few.iter().filter(|row| row.added).count(), 1, "one row was put in, so one stretch holds it");
        assert!(few[99].added, "a row near the end is in the last stretch");
    }

    #[test]
    fn a_change_of_a_great_many_runs_is_marked_from_the_reduced_rows_and_not_from_all_of_them() {
        // Four hundred thousand rows with a run of one in every other: looking for the runs that overlap, in pairs, would be
        // tens of billions of looks. Reduced to what the track tells apart, each stretch holds both, and there are two marks.
        let rows: Vec<RowMark> = (0..400_000).map(|ix| RowMark { added: ix % 4 == 1, removed: ix % 4 == 3 }).collect();
        let reduced = coarse(&rows, TRACK_ROWS);
        assert_eq!(reduced.len(), TRACK_ROWS);
        let found = ticks(&reduced);
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|tick| tick.shared && tick.from == 0.0 && (tick.len - 1.0).abs() < 1e-6), "{found:?}");
    }

    #[test]
    fn a_piece_of_a_change_is_not_put_where_the_pane_does_not_keep_a_paste_in_one_piece() {
        // One name for the one act, whoever is in front: the agent or the line of a shell (the tip says which).
        assert_eq!(Target::Agent.label(), "Add to prompt");
        assert_eq!(Target::Line.label(), "Add to prompt");
        assert_eq!(Target::Nowhere.label(), "Not here");
    }

    #[test]
    fn what_a_refusal_of_the_door_says_to_do_is_to_add_again_and_not_to_send() {
        // The door's name is `Add to prompt` (nothing is sent), so its refusals ask for the same act in the same words.
        assert_eq!(NOT_HERE, "The pane in front would run pasted lines as commands: bring an agent in front and add it again.");
        assert_eq!(review_is_full(20), "20 comments are as many as go in one message: add them to the prompt first.");
        for said in [NOT_HERE.to_string(), review_is_full(20)] {
            assert!(!said.to_lowercase().contains("send"), "{said}");
        }
    }

    #[test]
    fn the_doors_that_only_add_to_a_prompt_wear_the_plus_and_not_the_arrow_of_a_message_that_has_left() {
        assert_eq!(ADD_ICON, crate::assets::PLUS);
        // The arrow is the sending icon of the `assets` module; its path is cut in two here so that this test does not find itself.
        let arrow = concat!("assets::", "SEND");
        for (door, source) in [
            ("the head of a file", include_str!("card/preview.rs")),
            ("the pills of a change and of a review", include_str!("peek.rs")),
            ("the button of a failed check", include_str!("card/ship_view.rs")),
        ] {
            assert!(!source.contains(arrow), "{door} wears the arrow of a message that has left, and it sends nothing");
        }
    }

    #[test]
    fn a_path_that_does_not_fit_loses_its_folders_from_the_start_and_keeps_the_file_name() {
        let fit = |path: &str, most| fit_path(path, most);
        // What fits is as it is, folders and name apart.
        assert_eq!(fit("src/workspace/card.rs", 40), ("src/workspace/".to_string(), "card.rs".to_string()));
        assert_eq!(fit("card.rs", 3), (String::new(), "ca\u{2026}".to_string()), "a name alone is cut, and not the room it is in");
        // The folders give way from their start, so that the one the file is in stays.
        assert_eq!(fit("src/workspace/card.rs", 20), ("\u{2026}/workspace/".to_string(), "card.rs".to_string()));
        assert_eq!(fit("src/ui/panels/deep/card.rs", 24), ("\u{2026}/panels/deep/".to_string(), "card.rs".to_string()));
        assert_eq!(fit("src/ui/panels/deep/card.rs", 20), ("\u{2026}/deep/".to_string(), "card.rs".to_string()));
        // When not even the last folder fits with its mark, the name is all there is.
        assert_eq!(fit("src/workspace/card.rs", 12), (String::new(), "card.rs".to_string()));
        // A name too long for the room is cut from its middle and keeps its extension.
        assert_eq!(fit("a_very_long_file_name_indeed.rs", 12), (String::new(), "a_very_l\u{2026}.rs".to_string()));
        // A folder that is all new is a path that ends with a slash, and keeps it.
        assert_eq!(fit("src/fresh/", 30), ("src/".to_string(), "fresh/".to_string()));
        assert_eq!(fit("fresh/", 30), (String::new(), "fresh/".to_string()));
        // Letters that are more than a byte are cut as letters, whatever the room.
        let russian = "\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}/\u{43c}\u{43e}\u{434}\u{443}\u{43b}\u{44c}/\u{444}\u{430}\u{439}\u{43b}.rs";
        for most in 0..40 {
            let (folders, name) = fit(russian, most);
            assert!(folders.chars().count() + name.chars().count() <= most.max(2) + 1, "{most}: {folders:?} {name:?}");
        }
        // Never more letters than asked for (a few at the least), and the name is never empty.
        for most in 0..60 {
            let (folders, name) = fit("src/workspace/rail/panels/card.rs", most);
            assert!(!name.is_empty());
            assert!(folders.chars().count() + name.chars().count() <= most.max(2) + 1, "{most}: {folders:?} {name:?}");
        }
    }

    #[test]
    fn the_head_has_room_for_the_path_by_how_wide_the_overlay_is_and_what_else_it_holds() {
        let counts = diff::Count { added: 3, removed: 2, binary: false };
        let (updated, hint) = (Parts { updated: true, ..Parts::default() }, Parts { hint: true, ..Parts::default() });
        let wide = path_room(1100.0, Some(&counts), hint);
        let narrow = path_room(320.0, Some(&counts), updated);
        assert!(wide > narrow, "{wide} {narrow}");
        // What else is in the head takes from the path: the words and buttons that come and go, and the counts.
        let bare = path_room(600.0, Some(&counts), Parts::default());
        assert!(bare > path_room(600.0, Some(&counts), updated));
        assert!(bare > path_room(600.0, Some(&counts), hint));
        assert!(bare > path_room(600.0, Some(&counts), Parts { toggle: true, ..Parts::default() }));
        assert!(bare > path_room(600.0, Some(&counts), Parts { steps: true, ..Parts::default() }));
        assert!(path_room(600.0, None, Parts::default()) > bare);
        let long = diff::Count { added: 12_345, removed: 6_789, binary: false };
        assert!(bare > path_room(600.0, Some(&long), Parts::default()));
        // The narrowest overlay (320 pt) still has the name of a file; and no width, not even none, has less than that.
        assert!(narrow >= 6);
        assert_eq!(path_room(0.0, None, Parts { updated: true, hint: true, toggle: true, steps: true, menu: true }), 6);
        // More width never takes room from the path.
        let mut last = 0;
        for width in (0..1600).step_by(40) {
            let room = path_room(width as f32, Some(&counts), Parts::default());
            assert!(room >= last, "{width}");
            last = room;
        }
    }

    #[test]
    fn the_switch_and_the_buttons_to_the_other_files_come_from_520_points_and_only_for_a_change_that_is_shown() {
        assert_eq!(Parts::of(519.0, true, false, false), Parts::default());
        assert_eq!(Parts::of(520.0, true, false, false), Parts { toggle: true, steps: true, ..Parts::default() });
        assert_eq!(Parts::of(1000.0, false, true, true), Parts { updated: true, hint: true, ..Parts::default() });
        assert_eq!(Parts::of(320.0, true, true, false), Parts { updated: true, ..Parts::default() });
    }

    #[test]
    fn the_head_never_holds_more_than_the_overlay_is_wide_so_the_close_is_not_clipped() {
        // At every width from 320 pt, with all that can be in the head at that width (and the counts of a big change): what is not the
        // path, and the least the path has, fit in the width, so the way to close is not pushed out of the head.
        let counts = diff::Count { added: 1_234, removed: 5_678, binary: false };
        let least = 6.0 * TITLE * 0.6;
        for width in (320..=1600).step_by(8) {
            let width = width as f32;
            let parts = Parts::of(width, true, true, head_room(width).hint);
            assert!(head_taken(Some(&counts), parts) + least <= width, "{width}: {parts:?}");
        }
    }

    #[test]
    fn the_quiet_words_go_first_and_then_the_buttons_say_one_word() {
        assert_eq!(head_room(320.0), Room { hint: false, words: false });
        assert_eq!(head_room(479.0), Room { hint: false, words: false });
        assert_eq!(head_room(480.0), Room { hint: false, words: true });
        assert_eq!(head_room(679.0), Room { hint: false, words: true });
        assert_eq!(head_room(680.0), Room { hint: true, words: true });
        let (wide, narrow) = (head_room(900.0), head_room(320.0));
        assert_eq!(send_words(Target::Agent, "Add to prompt", wide), "Add to prompt");
        assert_eq!(send_words(Target::Agent, "Add to prompt", narrow), "Add");
        // A pane that takes a piece as a line says what that is; one that takes nothing still says what the button would do.
        assert_eq!(send_words(Target::Line, "Add to prompt", narrow), "Add to prompt");
        assert_eq!(send_words(Target::Nowhere, "Not here", wide), "Add");
    }

    #[test]
    fn a_file_is_read_as_what_it_is_against_what_git_has() {
        let dir = std::env::temp_dir().join(format!("cursio-card-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Git is not asked here: a file that is new is all put in, whatever is around it.
        std::fs::write(dir.join("new.txt"), "a\nb\n").unwrap();
        match look(&dir, "new.txt", files::Mark::Untracked) {
            Looked::Shown(shown) => assert_eq!(shown.counts(), (2, 0)),
            _ => panic!("a new file is shown as put in"),
        }
        std::fs::write(dir.join("empty.txt"), "").unwrap();
        assert!(matches!(look(&dir, "empty.txt", files::Mark::Untracked), Looked::Said(_)));
        std::fs::write(dir.join("picture.bin"), [0x89, b'P', 0, 0, 1, 2, 0, 3]).unwrap();
        assert!(matches!(look(&dir, "picture.bin", files::Mark::Untracked), Looked::Said(_)));
        assert!(matches!(look(&dir, "gone.txt", files::Mark::Untracked), Looked::Said(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_part_of_a_change_says_whether_the_other_part_has_it_or_the_file_does_not_differ_at_all() {
        if crate::disk::git().is_none() {
            println!("SKIPPED: an_empty_part_of_a_change_says_whether_the_other_part_has_it: git is not installed here");
            return;
        }
        let root = std::env::temp_dir().join(format!("cursio-peek-scope-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&root)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|status| status.success());
            assert!(ok, "git {args:?}");
        };
        let said = |scope| match look_scoped(&ship::Place::Here, &root, "a.txt", scope, None) {
            Looked::Said(said) => said,
            Looked::Shown(_) => "shown".to_string(),
            Looked::Reading => "reading".to_string(),
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(root.join("a.txt"), "one\n").unwrap();
        git(&["add", "a.txt"]);
        git(&["commit", "-q", "-m", "one"]);
        std::fs::write(root.join("a.txt"), "two\n").unwrap();
        // Changed and not staged: the change is in the part to stage, and none of it is staged.
        assert_eq!(said(gitops::Scope::Unstaged), "shown");
        assert_eq!(said(gitops::Scope::Staged), NONE_STAGED);
        // All staged: the part that is staged has it, and nothing is left to stage.
        git(&["add", "a.txt"]);
        assert_eq!(said(gitops::Scope::Staged), "shown");
        assert_eq!(said(gitops::Scope::Unstaged), ALL_STAGED);
        // Committed from outside the window: neither part has it, and the file does not differ from the last commit any more.
        git(&["commit", "-q", "-m", "two"]);
        assert_eq!(said(gitops::Scope::Staged), NO_CHANGE);
        assert_eq!(said(gitops::Scope::Unstaged), NO_CHANGE);
        // Against the branch base (`main` before the second commit on a feature branch), `BranchBase` shows the committed diff.
        git(&["checkout", "-q", "-b", "feature"]);
        std::fs::write(root.join("a.txt"), "three\n").unwrap();
        git(&["commit", "-q", "-a", "-m", "three"]);
        assert_eq!(said(gitops::Scope::BranchBase), "shown");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_of_the_branch_scope_is_read_against_the_base_that_a_person_picked_and_against_the_usual_base_where_none_was() {
        if crate::disk::git().is_none() {
            println!("SKIPPED: a_file_of_the_branch_scope_is_read_against_the_base_that_a_person_picked: git is not installed here");
            return;
        }
        let root = std::env::temp_dir().join(format!("cursio-peek-picked-base-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&root)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|status| status.success());
            assert!(ok, "git {args:?}");
        };
        // `main` has `a.txt`; `develop` is made from it and puts a line in it; `feature` is made from `develop` and puts one more.
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(root.join("a.txt"), "one\n").unwrap();
        git(&["add", "a.txt"]);
        git(&["commit", "-q", "-m", "one"]);
        git(&["checkout", "-q", "-b", "develop"]);
        std::fs::write(root.join("a.txt"), "one\ntwo\n").unwrap();
        git(&["commit", "-q", "-a", "-m", "two"]);
        git(&["checkout", "-q", "-b", "feature"]);
        std::fs::write(root.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        git(&["commit", "-q", "-a", "-m", "three"]);
        // The base that the person picked is held by what the Branch view keeps of the folder (`Ship`), as the pick leaves it.
        let mut state = ship::Ship::default();
        let mut folder = ship::branch::Folder::new(Some("feature".to_string()));
        folder.base = Some("develop".to_string());
        state.folders.insert(root.clone(), folder);
        let put_in = |picked: Option<&str>| match look_scoped(&ship::Place::Here, &root, "a.txt", gitops::Scope::BranchBase, picked) {
            Looked::Shown(shown) => shown.hunks.iter().flat_map(|hunk| hunk.lines.iter()).filter(|line| line.side == diff::Side::Added).map(|line| line.text.clone()).collect::<Vec<_>>(),
            Looked::Said(said) => panic!("a change was to be shown: {said}"),
            Looked::Reading => panic!("a change was to be shown"),
        };
        assert_eq!(put_in(None), ["two", "three"], "no base was picked: it is read against main, where both lines are the branch's");
        assert_eq!(put_in(state.picked_base(&root).as_deref()), ["three"], "the picked base is develop: only what the branch put in after it");
        // A part that is not the one against the base is not read against it.
        let staged = look_scoped(&ship::Place::Here, &root, "a.txt", gitops::Scope::Staged, state.picked_base(&root).as_deref());
        assert!(matches!(staged, Looked::Said(_)), "nothing is staged, whatever base was picked");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn split_pairs_aligns_removed_and_added_runs_and_duplicates_context() {
        let parsed = diff::parse(
            "diff --git a/x.rs b/x.rs\n--- a/x.rs\n+++ b/x.rs\n@@ -1,4 +1,4 @@\n ctx1\n-old1\n-old2\n+new1\n ctx2\n+only_added\n",
        );
        let pairs = split_pairs(&parsed.hunks[0].lines);
        assert_eq!(pairs.len(), 5);
        assert_eq!(pairs[0].0.unwrap().1.text, "ctx1");
        assert_eq!(pairs[0].1.unwrap().1.text, "ctx1");
        assert_eq!(pairs[1].0.unwrap().1.text, "old1");
        assert_eq!(pairs[1].1.unwrap().1.text, "new1");
        assert_eq!(pairs[2].0.unwrap().1.text, "old2");
        assert!(pairs[2].1.is_none());
        assert_eq!(pairs[3].0.unwrap().1.text, "ctx2");
        assert_eq!(pairs[3].1.unwrap().1.text, "ctx2");
        assert!(pairs[4].0.is_none());
        assert_eq!(pairs[4].1.unwrap().1.text, "only_added");
    }
}
