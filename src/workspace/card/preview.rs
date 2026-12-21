//! A file of the project, read in the panel: at the right of the tree in the Files tab, in the slot `files-read` (`files_view::files_split`), where every way in puts it (a click in the tree, a
//! path pressed in a Thread or in a terminal's output, a line of the one search, a file asked for from outside): the name and the folder, how big it is, and the text with the numbers
//! of its lines in the mono font. It is only read: the head has the one button that adds the file to a prompt, the three dots for
//! the rest (open it in an editor, show it in Finder, copy its path), and Esc, or the cross, puts it away. The panel is shown on its Files tab when a file is asked for, and the file takes
//! no room from the panes: the Thread beside the panel is never covered.
//!
//! What is read is bounded (`disk::glance`): the first 2 MB, and of them the first 20,000 lines, with a line that says so. A
//! picture is shown as one, on this computer. What is not text is a card with what is known of it. On another computer the
//! file is read there, and the text comes over the connection. A CSV or a TSV (and a `.txt` whose first rows are certain to be a table
//! of tabs) is shown as a table (`table`, which is made by `crate::table_file`): its head stays at the top, the numbers are at the right
//! edge of their column, the first 2,000 rows and 50 columns are kept and the rest is told in one line, and a file of more than 20 MB is
//! read by its head. `Show as text` is always at its foot, and the text of such a file has `Show as table`. A PDF of this computer is shown as its
//! pages, drawn by the system (`pages`, which is made with `crate::pdf_pages`): one column that scrolls, each page at the width of the file, a
//! quiet `Page 3 of 12` at the foot, the first 50 pages with the rest told in one line, and a file that has a password or is damaged says so by its name.
//!
//! The text is coloured as the language of the file says (`crate::highlight`), and the numbers of its lines can be clicked: a click
//! picks the line, a click with Shift the lines up to it, and "Add to prompt" puts the name of the file with those lines, and the
//! lines, on the prompt of an agent. A Markdown file can also be set as a page (`Page`). What is known of the lines, with no window,
//! is in `lines`.
//!
//! A plugin can draw a file too (`Open with NAME` in the menu of the Files panel, `[[openers]]` of its manifest): the peek is on the
//! file as for any file, the plugin is asked in the same breath, and its document comes beside the text (`Shown::Plugin`) with a
//! `Preview | Source` switch in the head, `Source` being the file as it is shown here without a plugin. While the plugin has not
//! answered, a quiet line says it was asked; if it does not answer in time, or cannot, the peek stays what it was and the line says so.

use super::*;
use crate::disk::{self, Glance};
use crate::highlight::{self, Lang};
use crate::tsp_view::{PanelDoc, TspEvent, TspView};
use gpui_kit::component::text::{TextView, TextViewState, TextViewStyle};
use gpui_kit::{ObjectFit, ScrollStrategy, StyledImage as _, UniformListScrollHandle, img, uniform_list};
use std::hash::{DefaultHasher, Hash, Hasher};

mod lines;
use lines::{LineRange, Page, Picked, Row};
mod at_line;
mod at_revision;
mod viewer;
use at_revision::At;
mod aids;
mod blame;
mod changed;
mod go_to;
mod page_find;
mod remote_link;
mod table;
use table::Form;
use crate::design::{Lit, Shaped};
mod outline;
mod pages;
mod find;
mod moved;
mod crumbs;
mod edit;
mod edit_leave;
mod edit_view;
pub(super) use edit::Drafts;
#[cfg(all(test, feature = "offscreen"))]
mod edit_tests;
// The ways out of a window over text that was changed and not saved: they ask, show the file, and let the text go only on the second press.
#[cfg(all(test, feature = "offscreen"))]
mod edit_leave_tests;
// Another program writes the file again while the person decides about the first time, and a file that is put away or renamed comes back.
#[cfg(all(test, feature = "offscreen"))]
mod edit_outside_writer_tests;
// A write that came while the file was first read, and the large tree through which other programs write.
#[cfg(all(test, feature = "offscreen"))]
mod edit_first_read_tests;
#[cfg(all(test, feature = "offscreen"))]
mod edit_large_tree_tests;
#[cfg(all(test, feature = "offscreen"))]
mod moved_tests;
#[cfg(test)]
mod stamp_tests;
#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod page_table_tests;
#[cfg(all(test, feature = "offscreen"))]
mod in_panel_tests;
#[cfg(all(test, feature = "offscreen"))]
mod strip_beside_tests;
#[cfg(all(test, feature = "offscreen"))]
mod follow_tests;
#[cfg(all(test, feature = "offscreen"))]
mod picture_follow_tests;
#[cfg(all(test, feature = "offscreen"))]
mod table_tests;
#[cfg(all(test, feature = "offscreen", target_os = "macos"))]
mod pages_tests;
#[cfg(all(test, feature = "offscreen"))]
mod open_door_tests;
#[cfg(test)]
mod front_matter_tests;
#[cfg(all(test, feature = "offscreen"))]
mod at_revision_tests;
#[cfg(all(test, feature = "offscreen"))]
mod at_line_tests;
#[cfg(all(test, feature = "offscreen"))]
mod add_key_tests;
#[cfg(all(test, feature = "offscreen"))]
mod found_file_tests;
#[cfg(all(test, feature = "offscreen"))]
mod found_line_tests;
#[cfg(all(test, feature = "offscreen"))]
mod found_line_computer_tests;
// F4 and Shift-F4 through the lines that the search of the files found.
#[cfg(all(test, feature = "offscreen"))]
mod search_walk_tests;
#[cfg(test)]
mod outline_tests;
#[cfg(all(test, feature = "offscreen"))]
mod outline_window_tests;
// Command-A picks every line of the file that is open.
#[cfg(all(test, feature = "offscreen"))]
mod select_all_tests;
// Control-G asks for a line of the file that is open.
#[cfg(all(test, feature = "offscreen"))]
mod go_to_tests;
// Command-F finds words in a Markdown file that is set as a page.
#[cfg(all(test, feature = "offscreen"))]
mod page_find_tests;
// Show git blame puts who wrote each line beside the lines of the file that is open.
#[cfg(all(test, feature = "offscreen"))]
mod blame_tests;
// Copy remote URL puts the link to the file on the host of the remote on the clipboard.
#[cfg(all(test, feature = "offscreen"))]
mod remote_link_tests;
#[cfg(all(test, feature = "offscreen"))]
mod find_window_tests;
// The folders and the file of the head are crumbs, and a press on one lists the files beside it.
#[cfg(all(test, feature = "offscreen"))]
mod crumbs_window_tests;
// The words of a heading are read in the time of their length.
#[cfg(test)]
mod outline_hostile_tests;
// The page of a file that is made of nested marks is read by the library in the time of a page.
#[cfg(test)]
mod page_hostile_tests;
// A picture that is opened is asked its size of the disk on a thread of the disk's own.
#[cfg(test)]
mod picture_size_tests;
// A file that is named as a picture and is no plain file, or is too big to be drawn, is a card.
#[cfg(all(test, feature = "offscreen"))]
mod picture_card_tests;
// A file whose read never ends says so after a while, and Try again asks for it once more.
#[cfg(all(test, feature = "offscreen"))]
mod stalled_tests;
// A file that a plugin's viewer is asked to draw: what is not given, what falls back to the file, Escape, and a file that is asked again.
#[cfg(all(test, feature = "offscreen"))]
mod viewer_window_tests;
// The line that the search found is the row that is picked however the file is written, and a request that is not over is not what the next one opens.
#[cfg(all(test, feature = "offscreen"))]
mod found_line_decode_tests;
// A file that is written over with a picture or with zeros is the card of a file that is not text, and is text again when it is.
#[cfg(all(test, feature = "offscreen"))]
mod follow_binary_tests;
// A file that could not be read for the moment is read again, as it was asked for, and the line that was asked for in it waits for that read.
#[cfg(all(test, feature = "offscreen", unix))]
mod retry_read_tests;
// A CSV that Windows wrote in UTF-16 is a table in the viewer, and its text is text.
#[cfg(all(test, feature = "offscreen"))]
mod table_utf16_tests;

/// What is known of the file that is looked at.
pub(super) enum Shown {
    Reading,
    /// It could not be read, and why.
    Said(String),
    /// The text, a line to a row (coloured by `lang`, when it is), how many lines the file has when it is shown to its end, and the
    /// page that a Markdown file makes, when it can be set as one.
    Text { rows: Arc<Vec<Row>>, count: usize, cut: bool, lang: Option<Lang>, page: Option<SharedString> },
    /// A picture, on this computer.
    Image,
    /// A file of rows and columns (`crate::table_file`): what was made of it, and how many bytes of the file that was made of.
    Table { table: Arc<crate::table_file::Table>, read: u64 },
    /// A PDF of this computer, opened (`crate::pdf_pages`): its pages are drawn by `pages` and kept in `Preview::pages`.
    Pdf(Arc<crate::pdf_pages::Pdf>),
    /// Not text.
    Binary,
    /// A plugin was asked to draw the file: what it drew, and the file as it is shown without a plugin (`Preview::file`).
    Plugin(Box<Opened>),
    /// A file that is named as a picture and is none: its first bytes are no picture's (`Looks::NotPicture`).
    NotPicture,
}

/// How long after the host's own two seconds (`plugin_host::OPEN_WAIT`) the window gives up on a plugin that was asked to draw a file.
/// The host says it first, with the reason; this is for an answer that never comes.
const ANSWER_GRACE: Duration = Duration::from_millis(500);

/// What a plugin was asked to draw of the file that is looked at: who, how the asking stands, which side is shown, and the file's own
/// state, which is read as it always is whatever the plugin says. Only the PATH of the file goes to the plugin (see `OpenParams`): the
/// plugin is a program with the person's own rights and reads the file itself, of whatever size, so a file of more than 8 MiB is not
/// read by Cursio in its name, and the `Source` side keeps the bounds that the peek always had.
pub(super) struct Opened {
    plugin: String,
    /// The name that the person knows the plugin by.
    name: String,
    opener: String,
    asking: Asking,
    side: Side,
    /// The file as the peek shows any file: read, or being read.
    source: Shown,
    /// The plugin has this long to answer, and then the peek says it did not.
    _due: Option<Task<()>>,
    /// What a viewer of a Luau plugin was asked (`viewer.rs`): none for a plugin that opens the file by its path.
    viewer: Option<viewer::ViewerAsk>,
}

/// How the asking of a plugin stands.
enum Asking {
    /// Asked, and no answer yet: the file is shown as it is, and a quiet line says that the plugin was asked.
    Waiting,
    /// Answered with a document, which `view` draws; `summary` is what a script reads of it. (What the view says back is listened to
    /// by `Preview::hears`: a subscription is not what a `Shown` may hold, which the thread that reads a file hands over.)
    Drawn { view: Entity<TspView>, summary: String, _doc: Entity<PanelDoc> },
    /// No document: why, in a line of plain words.
    Failed(String),
}

/// Which of the two the peek shows of a file that a plugin was asked to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    /// What the plugin drew.
    Preview,
    /// The file as the peek shows any file.
    Source,
}

impl Opened {
    /// Whether the answer of `plugin` for `opener` is the one that this is waiting for.
    fn awaits(&self, plugin: &str, opener: &str) -> bool {
        matches!(self.asking, Asking::Waiting) && self.plugin == plugin && self.opener == opener
    }
}

/// How often the disk is asked what the file that is looked at is now, where nothing has said that the folder changed (a folder that is listened
/// to makes it a net: `safety_net`).
const PREVIEW_EVERY: Duration = Duration::from_secs(2);

/// How big a file was, when it was written and which file it was: what tells that it is not what was read. A write changes the size or the time. A program that puts another file at the name (it writes
/// beside the file and renames it over, or it copies a file and keeps the time it had) can leave both as they were, and then only the number that the system gives each file tells that it is another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: std::time::SystemTime,
    /// The device and the number of the file (`quick_edit::identity_of`), none where the system gives none. The size and the time alone tell then, as they did before the number was asked.
    id: Option<(u64, u64)>,
}

impl Stamp {
    /// What `meta` says of a file, and the number `id` that the system gives it.
    fn of(meta: &std::fs::Metadata, id: Option<(u64, u64)>) -> Stamp {
        Stamp { len: meta.len(), modified: meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH), id }
    }

    /// Whether this stamp, taken now, is of the file that `then` was taken of: the same size and the same time, and the same number where both have one. A number that one of them lacks (a disk that
    /// numbers nothing, a file that could not be asked for the moment) leaves the size and the time to tell, so a file is never taken for another because a number was missing.
    fn is_of_the_file_that(&self, then: &Stamp) -> bool {
        let same_number = match (self.id, then.id) {
            (Some(ours), Some(theirs)) => ours == theirs,
            _ => true,
        };
        self.has_the_size_and_time_of(then) && same_number
    }

    /// Whether the size and the time are those of `then`, whichever file has them: a file that was moved keeps both, and the look for it asks no more (`moved`).
    fn has_the_size_and_time_of(&self, then: &Stamp) -> bool {
        self.len == then.len && self.modified == then.modified
    }
}

/// The size of a file, the time it was written and which file it is, or none when it is not there (or cannot be asked). The number is asked of the system by the name, at each look: one more question
/// of the same file that is already asked about, and no read of it.
fn stamp_of(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some(Stamp::of(&meta, crate::quick_edit::identity_of(&meta, path)))
}

/// Whether two looks at a file found the same of it: neither found it, or both did and the later one found the file that the earlier one found (`Stamp::is_of_the_file_that`).
fn found_alike(now: Option<Stamp>, then: Option<Stamp>) -> bool {
    match (now, then) {
        (Some(now), Some(then)) => now.is_of_the_file_that(&then),
        (None, None) => true,
        _ => false,
    }
}

/// What the next look reads again, when a read of a file that is there (`stamp`) went wrong for the moment: another program had it open (a scan of the disk, a tool that was writing it) or the disk
/// did not answer. It is the form that the read asked for, so that a table is asked for as a table. A read that went well asks for nothing, and so does a file that is not there: that one is looked
/// for by the stamp it had (`moved`) and is read when it comes back.
fn retry_after(read: &Result<(u64, Shown), String>, stamp: Option<Stamp>, form: Form) -> Option<Form> {
    (read.is_err() && stamp.is_some()).then_some(form)
}

/// Whether a look at a file that found `now` of it may leave it as it is: it is the file that was read, with the size and the time it had then (`found_alike`), and that read did not go wrong. A file that
/// could not be read is read again though it was not written to, since a lock that is lifted writes nothing.
fn is_as_read(now: Option<Stamp>, had: Option<Stamp>, retry: Option<Form>) -> bool {
    found_alike(now, had) && retry.is_none()
}

/// What a file that is named as a picture is, as the disk says (`picture_on_disk`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Looks {
    /// A plain file of a size that is drawn whose first bytes are a picture's, or one that is not there or cannot be asked: it is drawn, and the picture says what is wrong with it.
    Drawn,
    /// A pipe, a socket, a folder, or a file that is too big for a picture: the card of a file that is not text.
    Card,
    /// A plain file whose first bytes are no picture's (the pointer that Git LFS leaves in place of one that was not fetched, a `._shot.png` of a Mac): the card of a file that is not a picture.
    NotPicture,
}

impl Looks {
    /// What the viewer shows of a file that the disk says is this.
    fn shown(self) -> Shown {
        match self {
            Looks::Drawn => Shown::Image,
            Looks::Card => Shown::Binary,
            Looks::NotPicture => Shown::NotPicture,
        }
    }
}

/// How many bytes a picture has, for the line under it, and what it is (`Looks`): a file named as a picture that is a pipe, is far too big or begins with what no picture does is a card, and is not handed to
/// the loader of pictures, which reads a file whole and makes an empty box of what it cannot decode. Asked of the disk on a thread of its own and waited for a moment (`stuck_disk`) because a click asks it: a
/// picture that cannot be read, or that is in a folder that does not answer, has no size to say and is drawn as it was. `ask` is the question, given so that a test can hold it.
fn picture_facts_by(path: &Path, ask: impl FnOnce(&Path) -> (u64, Looks) + std::marker::Send + 'static) -> (u64, Looks) {
    let asked = path.to_path_buf();
    let place = crate::stuck_disk::place_of("picture", path.parent().unwrap_or(path));
    crate::stuck_disk::within(&place, crate::stuck_disk::PATIENCE_ASKED, move || ask(&asked)).unwrap_or((0, Looks::Drawn))
}

/// What the disk says of the file of a picture (`picture_facts_by`): how many bytes it has and what it is. A file that is not there is drawn, as it was: the picture says that it is gone.
fn picture_on_disk(path: &Path) -> (u64, Looks) {
    let Ok(meta) = std::fs::metadata(path) else { return (0, Looks::Drawn) };
    let looks = if !crate::picture_cache::is_drawn_from(&meta) {
        Looks::Card
    } else if crate::picture_cache::head_is_a_picture(path) {
        Looks::Drawn
    } else {
        Looks::NotPicture
    };
    (meta.len(), looks)
}

/// `picture_facts_by` over the disk, and the stamp that the file had just before the disk was asked: what `preview_follow` compares to tell that the picture was written to since it was drawn (there is no read of
/// it here to take a stamp from). The stamp is taken first, so that a write in between is seen by the next look and not lost. It is none for a file that is not there and for a disk that did not answer in time.
fn picture_facts_stamped(path: &Path) -> ((u64, Looks), Option<Stamp>) {
    let told = Arc::new(std::sync::Mutex::new(None));
    let facts = picture_facts_by(path, {
        let told = told.clone();
        move |asked| {
            if let Ok(mut told) = told.lock() {
                *told = stamp_of(asked);
            }
            picture_on_disk(asked)
        }
    });
    let stamp = told.lock().ok().and_then(|told| *told);
    (facts, stamp)
}

/// What the viewer shows of a picture's file as the disk has it now, for `preview_follow` (out of the way of the window): what the file is (`picture_on_disk`), or the words of a file that cannot be read where
/// it is not there, as the look at a text says them. `stamp` is what `stamp_of` said of it just before.
fn picture_read(path: &Path, stamp: Option<Stamp>) -> Result<(u64, Shown), String> {
    if stamp.is_none()
        && let Err(error) = std::fs::metadata(path)
    {
        return Err(tr_f!("It cannot be read: {why}.", why = crate::io_words::why(&error)));
    }
    let (size, looks) = picture_on_disk(path);
    Ok((size, looks.shown()))
}

/// What each picture that the viewer drew was when it was last looked at, the oldest first, for as long as the window runs: a picture that was written to while another file was open is drawn from what it is
/// then when it is opened again, and not from what the cache holds, which keeps a picture by the name of its file and does not look at the file again (`picture_cache::forget`).
#[derive(Default)]
pub(super) struct Seen(Vec<(PathBuf, Option<Stamp>)>);

/// How many pictures keep what they were when they were last looked at.
const MOST_SEEN: usize = 32;

impl Seen {
    /// Notes what the picture at `path` is now, and says whether it is not what it was when it was last noted. A picture that was not noted before is not said to have changed: nothing tells what the
    /// cache holds of it.
    fn note(&mut self, path: &Path, now: Option<Stamp>) -> bool {
        let before = self.0.iter().position(|(kept, _)| kept == path).map(|at| self.0.remove(at).1);
        self.0.push((path.to_path_buf(), now));
        if self.0.len() > MOST_SEEN {
            self.0.remove(0);
        }
        before.is_some_and(|before| !found_alike(now, before))
    }
}

/// What the viewer keeps to tell that the file has been written to since it was read (`preview_follow`).
struct Follow {
    /// The file's path from the root of the project, as it was read.
    rel: String,
    /// Its stamp from just before it was read (or, for a picture, just before the disk was asked what it is): none when it was not there.
    stamp: Option<Stamp>,
    /// The stamp it had when it was last there, kept while it is gone: a file that was only moved keeps its size and the time it was written, which is how it is told from the others (`moved`).
    lost: Option<Stamp>,
    /// When the disk was last asked about it.
    looked: Instant,
    /// The look that is going on, out of the way of the window.
    looking: Option<Task<()>>,
    /// The folder was heard to change while that look was going on: it is looked at once more when it is over.
    stale: bool,
    /// The file is a picture that the window draws from its file: a look at it asks the disk what it is now (`picture_read`), and a picture that was written to is let go of by the cache
    /// (`picture_cache::forget`) so that the next frame draws it as it is. There is no text of it to read again.
    picture: bool,
    /// The last read of the file went wrong while the file was there (`retry_after`): the form it asked for, which the next look asks for again whether or not the file was written to.
    retry: Option<Form>,
}

impl Follow {
    fn new(rel: String) -> Follow {
        Follow { rel, stamp: None, lost: None, looked: crate::widgets::now(), looking: None, stale: false, picture: false, retry: None }
    }

    /// For a picture, whose `stamp` is the one that the disk had when it was asked what the picture is (`picture_facts_stamped`).
    fn of_picture(rel: String, stamp: Option<Stamp>) -> Follow {
        Follow { stamp, picture: true, ..Follow::new(rel) }
    }
}

/// What a look at the file that is open found.
enum Looked {
    /// It is as it was read.
    Same,
    /// It was written to or taken away: what is read of it now, or what the disk says a picture is now (`stamp` is none where it is gone).
    Changed { stamp: Option<Stamp>, read: Result<(u64, Shown), String>, note: Option<&'static str> },
    /// It is not where it was, and a file of the stamp it had is where git lists a new one: the file was moved there (`moved`), and this is what is read of it.
    Moved { path: PathBuf, rel: String, stamp: Option<Stamp>, read: Result<(u64, Shown), String>, note: Option<&'static str> },
}

/// A read of the file that has not come back: how long it has been out (`controls::SlowWatch`), and the form that it asked for, which `Try again` asks for once more.
struct Out {
    watch: crate::controls::SlowWatch,
    form: Form,
}

/// The file that is looked at.
pub(super) struct Preview {
    root: PathBuf,
    path: PathBuf,
    /// The path from the root, as the file is asked for (it is what the file is read by, here or on another computer).
    rel: String,
    size: u64,
    shown: Shown,
    scroll: UniformListScrollHandle,
    /// The file is one that can be shown as a table: its text then has the way back to it (`Show as table`).
    tabular: bool,
    /// How far a table is scrolled sideways, a PDF's column of pages down, and a Markdown page down (`preview_page`, which the list of its headings scrolls).
    across: gpui_kit::ScrollHandle,
    /// The pictures of the pages of a PDF that is shown, which are let go of with the file.
    pages: Option<Entity<pages::PageImages>>,
    /// What the harness reads of the pages of a PDF: it is worked out when the column is drawn.
    pdf_said: std::cell::RefCell<String>,
    /// A quiet line under the head, for a file that is not what its name says (`pages::NOT_PDF`).
    note: Option<&'static str>,
    /// The file is on another computer.
    far: bool,
    /// The lines that were picked by clicking their numbers: none is the whole file.
    picked: Option<Picked>,
    /// A Markdown file as the text it is written in, or as the page it makes.
    page: Page,
    _reading: Option<Task<()>>,
    /// The read of the file that has not come back: so that the line that says `Reading` says, after a while, that it takes longer than expected and has `Try again`.
    out: Option<Out>,
    /// What the document that a plugin drew of the file says back to the peek (a click that no field took).
    hears: Option<Subscription>,
    /// The Thread that asked for the file (the pane that had the keys when a chip, a row of the tree or a card opened it): the file is
    /// read in the panel at the right of it, and `Add to prompt` puts the words on its line. None when the pane
    /// that had the keys was no Thread.
    asker: Option<PaneId>,
    /// What tells that the file was written to since it was read. None for a file of another computer, which is not read again here.
    follow: Option<Follow>,
    /// The file is shown as it was at a revision of the project and not as it is in the folder (`at_revision.rs`): read only, never read again.
    at: Option<At>,
    /// A line to go to when the text has come, picked and brought into view: the one that a click on a path in a terminal named (`build100_g3`, t6).
    line: Option<usize>,
    /// The helpers that open over the file: the bar that asks for a line (`go_to`).
    aids: aids::Aids,
    /// The row of the find under the head while it is open: what is looked for in the lines and where the look stands (`find.rs`).
    finding: Option<find::Finding>,
    /// The text of the file while it is being changed here (`edit.rs`).
    edit: Option<edit::Edit>,
}

impl Preview {
    /// The file as the peek shows any file, which is what `Source` shows: its own state, whether a plugin was asked to draw it or not.
    fn file(&self) -> &Shown {
        match &self.shown {
            Shown::Plugin(open) => &open.source,
            shown => shown,
        }
    }

    /// What was read of the file goes where the file's own state is kept.
    fn set_file(&mut self, shown: Shown) {
        match &mut self.shown {
            Shown::Plugin(open) => open.source = shown,
            other => *other = shown,
        }
    }

    /// The line that was asked for (a click on `path:line` in a terminal) is picked and brought to near the top of the view, when the text has come and has
    /// the line; asked once, so that a file that is read again (it was written to) keeps the place the person has scrolled to. A read that went wrong does not use
    /// it up (`put_read`): it is for the text that the next read brings.
    fn go_to_line(&mut self) {
        let Some(line) = self.line.take() else { return };
        let markdown = match self.file() {
            // Lines are from 1, so line 0 and one past the end pick nothing: this is the one guard (`at_line` keeps what was named as it came, b3012).
            Shown::Text { rows, page, .. } if line >= 1 && line <= rows.len() => page.is_some(),
            _ => return,
        };
        // A Markdown file is shown as its text, so that the line is there to be seen.
        if markdown {
            self.page = Page::Raw;
        }
        self.picked = Picked::click(None, line, false);
        self.scroll.scroll_to_item_strict(line.saturating_sub(4), ScrollStrategy::Top);
    }

    /// What a plugin was asked to draw of the file, when one was.
    fn opened(&self) -> Option<&Opened> {
        match &self.shown {
            Shown::Plugin(open) => Some(open),
            _ => None,
        }
    }

    /// Whether the file's own text is what is in front, and not a plugin's document: its lines are what the keys scroll and the numbers pick.
    fn on_file(&self) -> bool {
        self.opened().is_none_or(|open| open.side == Side::Source)
    }
}

/// Whether a file is a picture that can be drawn, by what its name ends in.
pub(super) fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ["png", "jpg", "jpeg", "gif", "webp", "bmp", "ico"].iter().any(|known| ext.eq_ignore_ascii_case(known)))
}

/// What is read of a file, made into what is shown of it: the text as rows, tabs four spaces and a line break of the Windows kind not
/// a character, coloured as the language of the file (by its name) says. It is made where the file is read, out of the way of the window.
fn shown_of(glance: Glance, path: &Path) -> (u64, Shown) {
    match glance.text {
        None => (glance.size, Shown::Binary),
        Some(text) => {
            let lang = lines::lang_of(path, &text);
            let page = lines::page_of(path, &text, glance.cut);
            let rows = Arc::new(lines::rows_of(&text, lang));
            (glance.size, Shown::Text { rows, count: glance.lines, cut: glance.cut, lang, page })
        }
    }
}

/// What the viewer reads of one file, in the place where it is read, out of the way of the window, and the quiet line that goes with it, if
/// any: a file that may be a table is read as one unless its text was asked for (`Form::Text`): a `.csv` or a `.tsv` of this computer by its
/// head and with no line cut (`table::read_table`), a `.pdf` of this computer whose first bytes are a PDF's as its pages (`pages::read_pdf`; one
/// whose bytes are not is read as any file, with the line `pages::NOT_PDF`), any other, and a file of another computer (`far`), by what the
/// glance reads of it. The first reading of a file and the look that follows it (`preview_follow`) read it the same way, so a table or a PDF
/// that is looked at again is still one.
fn read_as(
    far: Option<Arc<Far>>,
    root: &Path,
    rel: String,
    path: &Path,
    form: Form,
) -> (Result<(u64, Shown), String>, Option<&'static str>) {
    let mut note = None;
    if form == Form::Natural && far.is_none() {
        if let Some(read) = table::read_table(root, &rel, path) {
            return (read, None);
        }
        match pages::read_pdf(root, &rel, path) {
            pages::Read::Done(done) => return (done, None),
            pages::Read::NotPdf => note = Some(tr!(pages::NOT_PDF)),
            pages::Read::No => {}
        }
    }
    let glance = match far {
        Some(far) => far
            .ask(Question::Glance { root: far::text_of(root), path: rel })
            .map_err(|why| far::explained(&why, far.host()))
            .and_then(|told| told.glance.ok_or_else(|| tr!("The other computer did not say what is in it.").to_string())),
        None => disk::glance(root, &rel, disk::GLANCE_BYTES, disk::GLANCE_LINES),
    };
    let read = glance.map(|glance| {
        if form == Form::Natural
            && let Some(shown) = table::table_of_glance(&glance, path)
        {
            return (glance.size, shown);
        }
        shown_of(glance, path)
    });
    (read, note)
}

/// Puts what was read where the file's own state is kept: the pictures of the pages of a PDF are made here and let go of with the file.
fn put_read(preview: &mut Preview, read: Result<(u64, Shown), String>, note: Option<&'static str>, cx: &mut Context<Workspace>) {
    let owner = cx.weak_entity();
    preview.pages = None;
    preview.note = None;
    let went_wrong = read.is_err();
    match read {
        Ok((size, shown)) => {
            preview.size = size;
            preview.tabular |= matches!(shown, Shown::Table { .. });
            if let Shown::Pdf(pdf) = &shown {
                preview.pages = Some(cx.new(|cx| pages::PageImages::new(pdf.clone(), owner, cx)));
            }
            // The line is for the text of a file that is no PDF; a file that is not text has the card that says so.
            preview.note = note.filter(|_| matches!(shown, Shown::Text { .. }));
            preview.set_file(shown);
        }
        Err(why) => preview.set_file(Shown::Said(why)),
    }
    // A read that went wrong has no text to go to a line in: the line that was asked for waits for the read that is made again (`Follow::retry`), and is not used up by this one.
    if !went_wrong {
        preview.go_to_line();
    }
    // The column that says who wrote each line is of the text that was read before: git is asked again for this one.
    if preview.aids.blame.is_some() {
        blame::ask(preview, cx);
    }
    // The bar along the lines that changed since the last commit is of the text that was read before too, whether the file is read for the first time or again.
    changed::ask(preview, cx);
    preview.find_again(cx);
}

/// How the file is opened to be worked on: in an app of the Mac, in the editor of a terminal in a tab of its own, or as the
/// Mac would open it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Editing {
    App(String),
    Terminal(String),
    Default,
}

/// Which editor is meant: the one the config names (`editor`), else `$VISUAL`, else `$EDITOR`, else the Mac's own choice. A name that is
/// one of the editors that have an app is that app (`code`, `cursor`, `zed`, `subl`, or the name of the app itself); any other
/// is a program for a terminal.
pub(super) fn editing(config: Option<&str>, visual: Option<&str>, editor: Option<&str>) -> Editing {
    let given = [config, visual, editor].into_iter().flatten().map(str::trim).find(|text| !text.is_empty());
    let Some(given) = given else { return Editing::Default };
    let program = given.split_whitespace().next().unwrap_or(given);
    let name = crate::os_paths::last_part(program).to_ascii_lowercase();
    let app = match name.as_str() {
        "code" | "visual studio code" => Some("Visual Studio Code"),
        "cursor" => Some("Cursor"),
        "zed" => Some("Zed"),
        "subl" | "sublime text" | "sublime" => Some("Sublime Text"),
        "textedit" => Some("TextEdit"),
        "xcode" => Some("Xcode"),
        _ => None,
    };
    match app {
        Some(app) => Editing::App(app.to_string()),
        // What the config names with a space or a capital is an app, as `open -a` has it ("Nova", "CotEditor"); what is found in
        // the environment is a program.
        None if config.map(str::trim) == Some(given) && given.chars().next().is_some_and(char::is_uppercase) => {
            Editing::App(given.to_string())
        }
        None => Editing::Terminal(given.to_string()),
    }
}

/// What the line for a named editor says in the three dots of a head: `Open in nvim` for a program of a terminal, `Open in Nova` for an
/// app. Nothing when no editor is named (the menu's `Open` is the Mac's own choice), or when the menu has a line of that name already
/// (`taken`: the editors that are installed have theirs).
fn named_editor_title(editing: &Editing, taken: &[&str]) -> Option<String> {
    let name = match editing {
        Editing::Default => return None,
        Editing::App(app) => app.as_str(),
        Editing::Terminal(command) => command.split_whitespace().next().map(crate::os_paths::last_part).filter(|name| !name.is_empty())?,
    };
    let title = tr_f!("Open in {name}", name = name);
    (!taken.contains(&title.as_str())).then_some(title)
}

/// What is typed into the shell of a tab to work on a file in an editor of a terminal, with the line break that sends it. None
/// when the name of the file holds a control character (see `view::shell_quote`): nothing is typed for it.
fn editor_line(command: &str, path: &Path) -> Option<String> {
    let inside = crate::view::shell_quote(&path.to_string_lossy())?;
    Some(format!("{command} {inside}\r"))
}

/// How the library sets a Markdown file as a page: a step of size for each level of heading, the code in a line as a chip, and what is
/// in a block, a table's cell and the gaps are the library's, in sizes that suit a card.
fn page_style(theme: Theme) -> TextViewStyle {
    TextViewStyle::default()
        .paragraph_gap(gpui_kit::rems(0.65))
        .heading_font_size(|level, _| {
            px(match level {
                1 => 22.0,
                2 => 18.0,
                3 => 16.0,
                _ => 14.0,
            })
        })
        .inline_code(gpui_kit::HighlightStyle {
            color: Some(theme.text),
            background_color: Some(theme.chip),
            ..Default::default()
        })
        .code_block(gpui_kit::StyleRefinement::default().p_3().border_0())
        .table_cell(gpui_kit::StyleRefinement::default().px_2().py_1())
}

/// An app's name that is to be given to `files::open` for the run of the program: kept once for each name.
fn app_name(app: &str) -> &'static str {
    static KEPT: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let Ok(mut kept) = KEPT.lock() else { return "TextEdit" };
    if let Some(known) = kept.iter().find(|known| **known == app) {
        return known;
    }
    let leaked: &'static str = Box::leak(app.to_string().into_boxed_str());
    kept.push(leaked);
    leaked
}

impl Workspace {
    /// Whether a file is looked at: it is read in the panel, at the right of the tree (`render_preview`).
    pub(in crate::workspace) fn previewing(&self) -> bool {
        self.files.card.preview.is_some()
    }

    /// The path of the file that is looked at: the file of the place that Back and Forward note (`nav_history.rs`).
    pub(in crate::workspace) fn preview_path(&self) -> Option<PathBuf> {
        self.files.card.preview.as_ref().map(|preview| preview.path.clone())
    }

    /// The Thread that asked for the file that is looked at, while its pane is there and still shows a Thread: the pane that `Add to prompt` writes to.
    pub(in crate::workspace) fn preview_asker(&self) -> Option<PaneId> {
        let asker = self.files.card.preview.as_ref()?.asker?;
        self.panes.get(&asker).is_some_and(|pane| pane.shows_chat()).then_some(asker)
    }

    /// The Thread that has the keys now, if the pane in front is one: the pane that a file asked for now is asked for by (`Preview::asker`).
    fn preview_asking_pane(&self) -> Option<PaneId> {
        self.tabs.get(self.active).map(|tab| tab.focused).filter(|id| self.panes.get(id).is_some_and(|pane| pane.shows_chat()))
    }

    /// The root folder of the project whose file is being read, if one is.
    pub(in crate::workspace) fn preview_project_root(&self) -> Option<&Path> {
        self.files.card.preview.as_ref().map(|preview| preview.root.as_path())
    }

    /// The project root for a file that is asked to be read: the root of the tree when it is open (or already holds the file), or the
    /// project of the pane in front (or of the file's own folder) when both panels are shut and no tree was built for it yet.
    fn preview_root(&self, path: &Path, cx: &gpui_kit::App) -> Option<(PathBuf, String)> {
        let strip_under = |file: &Path, root: &Path| -> Option<String> {
            if let Ok(rel) = file.strip_prefix(root) {
                return Some(rel.to_string_lossy().into_owned());
            }
            if self.machine.is_none()
                && let (Ok(canon_file), Ok(canon_root)) = (crate::os_fs::canonical(file), crate::os_fs::canonical(root))
                && let Ok(rel) = canon_file.strip_prefix(&canon_root)
            {
                return Some(rel.to_string_lossy().into_owned());
            }
            None
        };
        if let Some(tree) = self.files.tree.as_ref() {
            if let Some(rel) = strip_under(path, tree.root()) {
                return Some((tree.root().to_path_buf(), rel));
            }
            if self.card_shown() {
                return None;
            }
        }
        let cwd = self
            .focused_pane()
            .and_then(|pane| {
                let term = pane.terminal.read(cx);
                // A Thread's folder as the disk has it (its words are `~/proj`: b713), else the pane's.
                term.chat().and_then(crate::chat::ChatLog::folder).or_else(|| term.cwd.clone())
            })
            .or_else(|| self.current_directory(cx))
            .or_else(|| path.parent().map(Path::to_path_buf))?;
        let root = if self.machine.is_some() {
            files::root_of(&cwd)
        } else {
            projects::files_root_of(&cwd, self.projects.recents.list(), crate::procinfo::home().as_deref())
        };
        if let Some(rel) = strip_under(path, &root) {
            return Some((root, rel));
        }
        let parent = path.parent()?.to_path_buf();
        let file_root = if self.machine.is_some() {
            files::root_of(&parent)
        } else {
            projects::files_root_of(&parent, self.projects.recents.list(), crate::procinfo::home().as_deref())
        };
        strip_under(path, &file_root).map(|rel| (file_root, rel))
    }

    /// Opens a file of the project to be read. What is read is read out of the way of the window; until it has come the place says so.
    pub(in crate::workspace) fn preview_open(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some((root, rel)) = self.preview_root(path, cx) else { return };
        self.preview_open_under(root, rel, path, window, cx);
    }

    /// Opens a file to be read from under the root that is given, where `preview_open` finds the root by the pane in front and the tree of the panel (`preview_root`): the file of a helper's
    /// Worktree is read from that Worktree, whichever project the panel shows.
    pub(in crate::workspace) fn preview_open_under(&mut self, root: PathBuf, rel: String, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        let (path, remote) = (path.to_path_buf(), self.far.is_some());
        let picture = !remote && is_image(&path);
        let (shown, size, reading, follow) = if picture {
            // What is no plain file, or is too big for a picture, is a card that says so: the loader of pictures would read it to its end. What begins with no picture's bytes is a card too: it
            // would make an empty box of it.
            let ((size, looks), stamp) = picture_facts_stamped(&path);
            // A picture that was written to since the viewer last drew it is drawn from what it is now, and not from what the cache holds of it.
            if self.files.card.seen.note(&path, stamp) {
                crate::picture_cache::forget(cx, &path);
            }
            (looks.shown(), size, None, Some(Follow::of_picture(rel.clone(), stamp)))
        } else {
            (Shown::Reading, 0, Some(self.preview_read(&root, &rel, &path, Form::Natural, cx)), (!remote).then(|| Follow::new(rel.clone())))
        };
        let out = reading.as_ref().map(|_| Out { watch: crate::controls::SlowWatch::begin(cx), form: Form::Natural });
        // The Thread that had the keys when the file was asked for is the one that `Add to prompt` writes to, wherever the file is read (in the panel).
        let asker = self.preview_asking_pane();
        let file = path.clone();
        self.files.card.put_away();
        self.files.card.preview = Some(Preview {
            root,
            rel,
            tabular: crate::table_file::is_table_name(&path),
            path,
            size,
            shown,
            scroll: UniformListScrollHandle::new(),
            across: gpui_kit::ScrollHandle::new(),
            pages: None,
            pdf_said: std::cell::RefCell::new(String::new()),
            note: None,
            far: remote,
            picked: None,
            page: Page::default(),
            _reading: reading,
            out,
            hears: None,
            asker,
            follow,
            at: None,
            line: None,
            aids: aids::Aids::default(),
            finding: None,
            edit: None,
        });
        // The panel is the one place a file is read in: it is shown on its Files tab, with the tree taken to the file (`files_for_file`).
        self.files_for_file(&file, window, cx);
        self.files_menu = None;
        window.focus(&self.peek_focus, cx);
        // A text of this file that was changed and not saved when it was put away comes back, and has the keyboard.
        self.preview_edit_restore(window, cx);
        // A file opened is a place of its own for Back and Forward (`nav_history.rs`).
        self.note_place(true);
        cx.notify();
    }

    /// The file that is looked at is the file as it is now. When an agent, an editor or a script has written to it, or taken it away, or put another file at its name, since it was
    /// read (its size or the time it was written is not what it was, or the number that the system gives the file is not: another file can have the size and the time of the first), it is read again and what shows is what is in it: the place that was scrolled
    /// to stays, and so do the lines that were picked while the file still has them, and a table stays a table while the text of a file that may be
    /// a table stays its text (a table that was written over with bytes that are no text is the table again when it is one). The disk is asked about it (one look, out of the way of the window) at most once in `PREVIEW_EVERY` and the file is
    /// read only when it has changed, so nothing is read for every frame; `forced` is for when the folder was heard to change (`card_catch_up`),
    /// which does not wait for the time. A file of another computer and a plugin's document are not looked at again here; the find of a text that
    /// is read again looks in it again (`put_read`). A picture is looked at the same way, but what the disk is asked is what the file is (`picture_read`) and what the cache holds of it is let go of, so
    /// that the window draws what the file is now; the size under the picture is the file's, and a picture that is taken away says so as a text does.
    ///
    /// A file that could not be read for the moment (another program had it open) is read again at the next look though it was not written to, as it was asked for before (`Follow::retry`),
    /// and the line that was asked for in it waits for that read.
    ///
    /// A file that is not where it was is looked for where git lists a new file or a new folder (`moved`): one of the size and the time it was written that the file had is where it
    /// went, and the viewer follows it there, as the head of a tab follows a file that is renamed. It is looked for at each look while the file is gone, since git may say so a moment
    /// after the folder was heard to change; a file that was written to as well as moved has no such mark, and says that it cannot be read.
    pub(in crate::workspace) fn preview_follow(&mut self, forced: bool, cx: &mut Context<Self>) {
        let every = self.safety_net(PREVIEW_EVERY);
        let now = crate::widgets::now();
        let places: Vec<PathBuf> = self
            .files
            .tree
            .as_ref()
            .map(|tree| {
                let root = tree.root();
                tree.changes().iter().filter(|change| matches!(change.mark, files::Mark::Added | files::Mark::Renamed | files::Mark::Untracked)).map(|change| root.join(&change.path)).collect()
            })
            .unwrap_or_default();
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let settled = !matches!(preview.shown, Shown::Reading) && preview.opened().is_none();
        // A table or a PDF is asked for as what it is, and a text as its text (the text of a file that may be a table stays so). A file that is no text at the moment has no word on it, and is asked for as
        // it was when it was opened: a table that was written over with zeros is the table again when it is one.
        let form = if matches!(preview.shown, Shown::Table { .. } | Shown::Pdf(_) | Shown::Binary) { Form::Natural } else { Form::Text };
        let (root, path) = (preview.root.clone(), preview.path.clone());
        let Some(follow) = preview.follow.as_mut().filter(|_| settled) else { return };
        if follow.looking.is_some() {
            // What the look finds may be from before the change that was just heard: it is looked at once more when it is over.
            follow.stale |= forced;
            return;
        }
        if !forced && now.saturating_duration_since(follow.looked) < every {
            return;
        }
        follow.looked = now;
        let (rel, had, lost, kept, picture, retry) = (follow.rel.clone(), follow.stamp, follow.lost, path.clone(), follow.picture, follow.retry);
        // A file that could not be read is asked for as it was asked for the first time, whatever is shown in its place.
        let form = retry.unwrap_or(form);
        let task = cx.spawn(async move |this, cx| {
            let looked = cx
                .background_executor()
                .spawn(async move {
                    let stamp = stamp_of(&path);
                    // A file that is not there, and that was, may be a file that was moved: one that git lists as new has the size and the time that it had.
                    if stamp.is_none()
                        && let Some(was) = lost.or(had)
                        && let Some(found) = moved::find_moved(&places, was)
                        && let Ok(under) = found.strip_prefix(&root)
                    {
                        let moved_rel = under.to_string_lossy().into_owned();
                        let (stamp, read, note) = if picture {
                            let stamp = stamp_of(&found);
                            (stamp, picture_read(&found, stamp), None)
                        } else {
                            let (read, note) = read_as(None, &root, moved_rel.clone(), &found, form);
                            (stamp_of(&found), read, note)
                        };
                        return Looked::Moved { path: found, rel: moved_rel, stamp, read, note };
                    }
                    if is_as_read(stamp, had, retry) {
                        return Looked::Same;
                    }
                    let (read, note) = if picture { (picture_read(&path, stamp), None) } else { read_as(None, &root, rel, &path, form) };
                    Looked::Changed { stamp, read, note }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let Some(preview) = this.files.card.preview.as_mut().filter(|preview| preview.path == kept) else { return };
                let stale = preview.follow.as_mut().is_some_and(|follow| {
                    follow.looking = None;
                    std::mem::take(&mut follow.stale)
                });
                let (found, moved_to) = match looked {
                    Looked::Same => (None, None),
                    Looked::Changed { stamp, read, note } => (Some((stamp, read, note)), None),
                    Looked::Moved { path, rel, stamp, read, note } => (Some((stamp, read, note)), Some((path, rel))),
                };
                let moved_now = moved_to.is_some();
                // A text that is being changed is looked at against the disk when the file was seen to change (`edit.rs`).
                let edited = found.is_some() && preview.edit.is_some();
                // The viewer follows the file to its new place: what is open is that file, and its place in the history of the window is where it is now.
                if let Some((path, rel)) = moved_to {
                    preview.path = path;
                    preview.rel = rel.clone();
                    if let Some(follow) = preview.follow.as_mut() {
                        follow.rel = rel;
                        follow.lost = None;
                    }
                }
                if let Some((stamp, read, note)) = found {
                    if let Some(follow) = preview.follow.as_mut() {
                        follow.stamp = stamp;
                        follow.retry = retry_after(&read, stamp, form);
                        // What the stamp was when the file was last there is kept while it is gone, to tell the file that took its place.
                        match stamp {
                            Some(_) => follow.lost = None,
                            None => follow.lost = lost.or(had),
                        }
                    }
                    match &read {
                        Ok((_, shown)) => {
                            // What was picked stays while the file still has those lines, and goes when it has not.
                            let lines = if let Shown::Text { rows, .. } = shown { rows.len() } else { 0 };
                            preview.picked = preview.picked.filter(|picked| picked.range().last <= lines);
                            if !matches!(shown, Shown::Text { page: Some(_), .. }) {
                                preview.page = Page::Raw;
                            }
                        }
                        // A file that is gone says so in the words of a file that cannot be read.
                        Err(_) => {
                            preview.size = 0;
                            preview.picked = None;
                            preview.page = Page::Raw;
                        }
                    }
                    put_read(preview, read, note, cx);
                    // A picture is drawn by the window from its file, which the cache keeps by the name of the file and does not look at again: what it holds of the file as it was is let go
                    // of, and the next frame draws it as it is now.
                    if picture {
                        crate::picture_cache::forget(cx, &kept);
                        crate::picture_cache::forget(cx, &preview.path);
                        this.files.card.seen.note(&preview.path, stamp);
                    }
                    cx.notify();
                }
                if moved_now {
                    this.note_place(false);
                }
                if edited {
                    this.preview_edit_look(cx);
                }
                if stale {
                    this.preview_follow(true, cx);
                }
            });
        });
        if let Some(follow) = self.files.card.preview.as_mut().and_then(|preview| preview.follow.as_mut()) {
            follow.looking = Some(task);
        }
    }

    /// Reads the file that is looked at, out of the way of the window, and puts what was read where the file's own state is kept. A file that
    /// may be a table is read as one unless its text was asked for (`Form::Text`): a `.csv` or a `.tsv` of this computer by its head and with no
    /// line cut (`table::read_table`), any other, and a file of another computer, by what the glance reads of it. A `.pdf` of this computer whose
    /// first bytes are a PDF's is read and opened as one (`pages::read_pdf`); one whose bytes are not is read as any file, and a quiet line says so.
    /// The stamp that `preview_follow` compares is taken before the read, so that a write that comes in the middle of it is seen by the next look
    /// and not lost.
    fn preview_read(&mut self, root: &Path, rel: &str, path: &Path, form: Form, cx: &mut Context<Self>) -> Task<()> {
        let far = self.far.clone();
        let (asked_root, asked_rel, kept, named) = (root.to_path_buf(), rel.to_string(), path.to_path_buf(), path.to_path_buf());
        cx.spawn(async move |this, cx| {
            // Off the window's thread, as a file that may not answer is read (`read_later`): a disk or a computer that stands still holds this read and nothing else.
            let (stamp, read, note) = crate::read_later::off_the_window(cx.background_executor(), move || {
                let stamp = if far.is_some() { None } else { stamp_of(&named) };
                let (read, note) = read_as(far, &asked_root, asked_rel, &named, form);
                (stamp, read, note)
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(preview) = this.files.card.preview.as_mut().filter(|preview| preview.path == kept) {
                    if let Some(follow) = preview.follow.as_mut() {
                        follow.stamp = stamp;
                        follow.retry = retry_after(&read, stamp, form);
                    }
                    preview.out = None;
                    put_read(preview, read, note, cx);
                    cx.notify();
                }
            });
        })
    }

    /// A file that may be a table is shown as its text (`Show as text`) or as the table (`Show as table`): it is read again for the other, so what
    /// is shown is the file as it is now, and the place that a plugin's document or the picked lines had stays what it was.
    fn preview_show_as(&mut self, form: Form, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_ref() else { return };
        let (root, rel, path) = (preview.root.clone(), preview.rel.clone(), preview.path.clone());
        let task = self.preview_read(&root, &rel, &path, form, cx);
        let out = Out { watch: crate::controls::SlowWatch::begin(cx), form };
        if let Some(preview) = self.files.card.preview.as_mut() {
            preview.out = Some(out);
            preview.picked = None;
            preview.scroll = UniformListScrollHandle::new();
            preview.across = gpui_kit::ScrollHandle::new();
            preview.pages = None;
            preview.note = None;
            // A look that was going on was made for the other form: it is let go of, and the file is read again for this one.
            if let Some(follow) = preview.follow.as_mut() {
                follow.looking = None;
                follow.stale = false;
            }
            preview.set_file(Shown::Reading);
            preview._reading = Some(task);
        }
        cx.notify();
    }

    /// The button of a read that takes too long: the read that stands still is let go of, so that what it finds lands on nothing, and the file is asked for once more as it was asked.
    fn preview_ask_again(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_ref() else { return };
        let Some(form) = preview.out.as_ref().map(|out| out.form) else { return };
        let (root, rel, path) = (preview.root.clone(), preview.rel.clone(), preview.path.clone());
        let task = self.preview_read(&root, &rel, &path, form, cx);
        let out = Out { watch: crate::controls::SlowWatch::begin(cx), form };
        if let Some(preview) = self.files.card.preview.as_mut() {
            preview._reading = Some(task);
            preview.out = Some(out);
        }
        cx.notify();
    }

    /// The file is put away, and the keyboard goes back to the pane. A text of it that was changed and not saved is kept, and the corner says so.
    pub(in crate::workspace) fn preview_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kept = self.files.card.preview.as_ref().filter(|preview| preview.edit.as_ref().is_some_and(edit::Edit::worth_keeping)).map(|preview| {
            preview.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
        });
        if self.files.card.preview.is_some() {
            self.files.card.drop_preview();
            self.focus_current(window, cx);
            if let Some(name) = kept {
                self.say_here(tr_f!("Unsaved changes in {name} are kept. Choose Edit here to go on.", name = name), false, cx);
            }
            cx.notify();
        }
    }

    /// The file the card shows, and the line that was picked in it (the first when none): what the doors to the editor open.
    pub(in crate::workspace) fn preview_subject(&self) -> Option<(PathBuf, u32)> {
        let preview = self.files.card.preview.as_ref()?;
        let line = preview.picked.map_or(1, |picked| picked.range().first);
        Some((preview.path.clone(), u32::try_from(line).unwrap_or(1)))
    }

    /// Whether the button of the head goes through the doors to the editor (`editor::wants_door`): always for a file of another
    /// computer, which no app of this Mac can open. What the config names that is not one of the three (an app, a program for a
    /// terminal) is left to what it did before the doors.
    fn preview_uses_door(&self) -> bool {
        let far = self.files.card.preview.as_ref().is_some_and(|preview| preview.far);
        // What the environment names that is none of the editors of the table (`nvim`) is left to what it did before; one that is (`code`) is Auto's
        // to take (`editor::auto`).
        let other = matches!(crate::editor::environment(), crate::editor::Environment::Other);
        // A file whose kind has an editor of its own (`[editor_kinds]`) goes through the doors when that editor is installed, whatever the one editor's word is.
        let path = self.files.card.preview.as_ref().map(|preview| preview.path.as_path());
        far || crate::editor::wants_door_for(&self.editor_ask_for(path), other, &crate::editor::found())
    }

    /// Which editor is meant for a file of this Mac, from the config and the environment as they are now (`editing`).
    fn editing_now(&self) -> Editing {
        let visual = std::env::var("VISUAL").ok();
        let editor = std::env::var("EDITOR").ok();
        // `auto` is the key left out: it is no program or app to be run.
        let word = self.config.editor.as_deref().filter(|word| crate::editor::word_of(Some(word)) != crate::editor::Word::Auto);
        editing(word, visual.as_deref(), editor.as_deref())
    }

    /// The line of the three dots in the head of a file for the editor that the config or `$VISUAL` or `$EDITOR` names when it is not one
    /// of the three that have a door: it is what the head's own button opened before the head had one button (see `named_editor_title`).
    /// None where that button went through the doors (a file of another computer, or an editor that is one of the three): the menu's
    /// door line is its line.
    pub(in crate::workspace) fn preview_named_editor(&self, taken: &[&str]) -> Option<String> {
        if self.files.card.preview.is_none() || self.preview_uses_door() {
            return None;
        }
        named_editor_title(&self.editing_now(), taken)
    }

    /// The file is opened to be worked on: in the editor that the config chooses (Cursor, Zed or VS Code), at the line that was
    /// picked, on this Mac or over ssh; else by the app or the program that the config or the environment names, or as the Mac
    /// would open it, where a file that runs is opened as text and never started (`files::open_arguments`, the rule of every door that
    /// opens a path: b361). An editor of a terminal is run in a tab of its own.
    pub(in crate::workspace) fn preview_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.preview.is_none() {
            return;
        }
        let (door, editing) = (self.preview_uses_door(), self.editing_now());
        self.preview_edit_as(door, editing, window, cx);
    }

    /// `preview_edit` once the config and the environment have been read: whether the head goes through the doors to the editor, and which
    /// editor is meant otherwise. It is a seam for the tests, which cannot know which editors the computer they run on has.
    pub(super) fn preview_edit_as(&mut self, door: bool, editing: Editing, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, root)) = self.files.card.preview.as_ref().map(|preview| (preview.path.clone(), preview.root.clone())) else {
            return;
        };
        if door {
            let line = self.preview_subject().map_or(1, |(_, line)| line);
            self.open_in_editor(crate::editor::Which::Chosen, path, Some(line), cx);
            return;
        }
        // A program that was named and is not there (`editor = "Notepad++"` on a PC without it) is said in the corner, and not left to look like a button that does nothing.
        let told = match editing {
            Editing::App(app) => files::open_told(&path, files::Open::With(app_name(&app))),
            Editing::Default => files::open_told(&path, files::Open::Default),
            Editing::Terminal(command) => {
                let Some(line) = editor_line(&command, &path) else {
                    self.say_here(tr!(crate::view::NOT_TYPED).to_string(), true, cx);
                    return;
                };
                self.preview_close(window, cx);
                self.open_tab(Some(root), Some(line), window, cx);
                None
            }
        };
        if let Some(words) = told {
            self.say_here(words, true, cx);
        }
    }

    /// The keys of the place: Esc puts the file away, the arrows and the page keys scroll it, Home and End go to its ends.
    pub(super) fn preview_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // The list that a crumb opens has the keys while it is open: the arrows move in it, Enter reads the file it stands on and Esc puts it away before anything else is.
        if self.crumbs_key(event, window, cx) {
            return;
        }
        let Some(preview) = self.files.card.preview.as_ref() else { return };
        // The text is being changed: the field has the keys, and only Command-S and Esc are the file's (`edit.rs`).
        if preview.edit.is_some() {
            self.preview_edit_key(event, window, cx);
            return;
        }
        // A bar over the file has the keyboard, the one that asks for a line or the find of a page or of the lines: what is typed in its field is not a key of the file (a space is a space there, and an arrow moves the caret).
        if self.preview_go_to_has_keyboard(window, cx) || self.page_find_has_keyboard(window, cx) || self.preview_find_in_field(window, cx) {
            return;
        }
        let count = match preview.file() {
            Shown::Text { rows, .. } if preview.page == Page::Raw && preview.on_file() => rows.len(),
            Shown::Table { table, .. } if preview.on_file() => table.rows.len(),
            _ => 0,
        };
        // A table that is wider than the card goes sideways with the arrows at the sides.
        if matches!(preview.file(), Shown::Table { .. }) && preview.on_file() && matches!(event.keystroke.key.as_str(), "left" | "right") {
            let (at, most) = (preview.across.offset(), preview.across.max_offset());
            let step = if event.keystroke.key == "left" { 48.0 } else { -48.0 };
            let x = (f32::from(at.x) + step).clamp(-f32::from(most.x).max(0.0), 0.0);
            preview.across.set_offset(gpui_kit::point(gpui_kit::px(x), at.y));
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // A step of one row, of a page, or all the way to an end.
        enum Step {
            Rows(isize),
            Page(isize),
            End(bool),
        }
        // A PDF is a column of pages that goes by points and not by rows of a list.
        if matches!(preview.file(), Shown::Pdf(_)) && preview.on_file() && pages::scroll_by_key(&preview.across, event.keystroke.key.as_str()) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let step = match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                // The bar that asks for a line, with the keyboard gone out of its field, is put away before the lines are let go.
                if self.preview_go_to_is_open() {
                    self.preview_go_to_close(window, cx);
                    return;
                }
                // The bar of the find of a page, with the keyboard gone out of its field, is put away the same way.
                if self.page_find_is_open() {
                    self.page_find_close(window, cx);
                    return;
                }
                // The row of the find of the lines is shut the same way.
                if self.files.card.preview.as_ref().is_some_and(|preview| preview.finding.is_some()) {
                    self.preview_find_close(window, cx);
                    return;
                }
                // The lines that were picked are let go first, and the file is put away by the next Esc.
                if let Some(preview) = self.files.card.preview.as_mut()
                    && preview.picked.take().is_some()
                {
                    cx.notify();
                    return;
                }
                self.preview_close(window, cx);
                return;
            }
            "down" => Step::Rows(1),
            "up" => Step::Rows(-1),
            "pagedown" | "space" => Step::Page(1),
            "pageup" => Step::Page(-1),
            "home" => Step::End(false),
            "end" => Step::End(true),
            _ => return,
        };
        cx.stop_propagation();
        if count == 0 {
            return;
        }
        // Where the list is. The handle knows the height of the view (`item`) and of all the rows together (`contents`), so a row is the second over
        // the count; it is the first row that shows that a step starts from, worked out from how far the list is scrolled.
        let handle = preview.scroll.clone();
        let (offset, sizes) = {
            let state = handle.0.borrow();
            (f32::from(state.base_handle.offset().y), state.last_item_size.map(|size| (f32::from(size.item.height), f32::from(size.contents.height))))
        };
        let row = sizes.map(|(_, all)| all / count as f32).filter(|row| *row > 0.0).unwrap_or(18.0);
        let fit = sizes.map(|(view, _)| (view / row).floor() as isize).unwrap_or(24);
        let top = ((-offset) / row).round().max(0.0) as isize;
        let next = match step {
            Step::Rows(by) => top.saturating_add(by),
            // A page is the rows of the view less two, so the eye keeps two rows that it knows.
            Step::Page(way) => top.saturating_add(way * (fit - 2).max(1)),
            Step::End(last) => if last { count as isize } else { 0 },
        };
        // Strict: a step goes the whole way also when the row it comes to is in view already, as in a card that holds more rows than 24.
        handle.scroll_to_item_strict(next.clamp(0, count as isize - 1) as usize, ScrollStrategy::Top);
        cx.notify();
    }

    /// What the harness says of the file that is looked at.
    pub(in crate::workspace) fn preview_describe(&self, out: &mut String) {
        // The texts that were changed and not saved in files that were put away (`edit.rs`).
        let kept: Vec<String> = self.files.card.drafts.paths().map(|path| path.display().to_string()).collect();
        if !kept.is_empty() {
            out.push_str(&format!("preview unsaved: {}\n", kept.join(", ")));
        }
        let Some(preview) = self.files.card.preview.as_ref() else { return };
        let shown = match preview.file() {
            Shown::Reading | Shown::Plugin(_) => "reading".to_string(),
            Shown::Said(why) => format!("not shown: {why}"),
            Shown::Text { rows, count, cut, .. } => {
                format!("text, {count} lines, {} drawn{}", rows.len(), if *cut { ", cut" } else { "" })
            }
            Shown::Table { table, .. } => format!("table, {} columns, {} rows", table.columns, table.rows_total()),
            Shown::Pdf(pdf) => format!("pdf, {} page{}", pdf.total(), if pdf.total() == 1 { "" } else { "s" }),
            Shown::Image => "image".to_string(),
            Shown::Binary => "binary".to_string(),
            Shown::NotPicture => "not a picture".to_string(),
        };
        out.push_str(&format!(
            "preview: {} ({}) {shown}{}\n",
            preview.path.strip_prefix(&preview.root).unwrap_or(&preview.path).display(),
            crate::figures::size_words(preview.size),
            if preview.far { ", on another computer" } else { "" },
        ));
        preview.edit_describe(out);
        // Where the file is read: in the panel, as wide as the last frame drew the panel, the tree and the file (the tree is 0 where the tab shows the file alone), or not drawn
        // (the panel has no room, or shows another tab, or the words of a search take the tab).
        match self.files.read_seen.get() {
            Some(seen) => out.push_str(&format!("viewer: in the panel | panel {:.0} | tree {:.0} | file {:.0}\n", seen.panel, seen.tree, seen.file)),
            None => out.push_str("viewer: not drawn\n"),
        }
        self.preview_describe_at(out);
        self.crumbs_describe(out);
        if let Shown::Table { table, read } = preview.file() {
            table::describe(table, *read, out);
        }
        if matches!(preview.file(), Shown::Pdf(_)) {
            out.push_str(&preview.pdf_said.borrow());
        }
        if let Some(note) = preview.note {
            out.push_str(&format!("preview note: {note}\n"));
        }
        if matches!(preview.file(), Shown::Text { .. }) && preview.tabular {
            out.push_str("preview table: shown as text\n");
        }
        if let Shown::Text { lang, .. } = preview.file() {
            out.push_str(&match lang {
                Some(lang) => format!("preview colour: {lang:?}\n"),
                None => "preview colour: none\n".to_string(),
            });
        }
        if let Some(lines) = preview.picked {
            out.push_str(&format!("preview picked: {}\n", lines.range()));
        }
        preview.find_describe(out);
        if matches!(preview.file(), Shown::Text { page: Some(_), .. }) {
            out.push_str(&format!("preview page: {}\n", if preview.page == Page::Rendered { "rendered" } else { "raw" }));
        }
        if let Some(find) = preview.aids.find.as_ref().filter(|_| preview.page_text().is_some()) {
            out.push_str(&format!("preview find: {}\n", find.describe()));
        }
        if let Some(lines) = preview.aids.blame.as_ref().and_then(|blame| blame.lines.as_ref()) {
            out.push_str(&blame::describe(lines));
        }
        if let Some(open) = preview.opened() {
            let side = if open.side == Side::Preview { "preview" } else { "source" };
            match &open.asking {
                Asking::Waiting => out.push_str(&format!("preview plugin: {}/{} asked, no answer yet\n", open.plugin, open.opener)),
                Asking::Failed(why) => out.push_str(&format!("preview plugin: {}/{} no document: {why}\n", open.plugin, open.opener)),
                Asking::Drawn { summary, .. } => {
                    out.push_str(&format!("preview plugin: {}/{} drawn, {side} is shown\n", open.plugin, open.opener));
                    out.push_str(&format!("preview plugin document: {summary}"));
                    if !summary.ends_with('\n') {
                        out.push('\n');
                    }
                }
            }
        }
    }

    /// A click on the number of a line picks the line, and with Shift the lines from the one that was picked first.
    fn preview_pick(&mut self, line: usize, shift: bool, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        preview.picked = Picked::click(preview.picked, line, shift);
        cx.notify();
    }

    /// Command-A: every line of the text that is shown is picked, as a click on the first number and a click with Shift on the last pick them, so that `Add to prompt` hands an
    /// agent the whole file. Where no lines are shown (a page, a table, a picture, a file that is not text, an empty one) nothing is picked.
    fn preview_select_all(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let count = match preview.file() {
            Shown::Text { rows, .. } if preview.page == Page::Raw && preview.on_file() => rows.len(),
            _ => 0,
        };
        if let Some(all) = Picked::all(count) {
            preview.picked = Some(all);
            cx.notify();
        }
    }

    /// A Markdown file is set as a page, or shown as the text it is written in. The lines that were picked by their numbers are let go:
    /// there are no numbers on a page.
    fn preview_flip(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        preview.page = preview.page.flipped();
        preview.picked = None;
        cx.notify();
    }

    /// Opens the peek on a file for a plugin to draw (`Open with NAME`): the peek is on the file as for any file, read as ever, and the
    /// plugin is asked in the same breath. Only the PATH goes (`Request::PluginOpen`), whatever the size of the file: the plugin is a
    /// program with the person's own rights and reads it itself; Cursio reads nothing in its name. The plugin has `OPEN_WAIT` and a
    /// moment more to answer; until then a quiet line says it was asked, and what comes of it is `preview_plugin_answer`. A file that is
    /// outside the project that the Files panel shows is not looked at, and nothing is asked.
    pub(in crate::workspace) fn preview_ask_plugin(&mut self, opener: &plugins::OpenerView, pane: Option<PaneId>, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.preview.as_ref().is_none_or(|preview| preview.path != path) {
            self.preview_open(path, window, cx);
        }
        let Some(preview) = self.files.card.preview.as_mut().filter(|preview| preview.path == path) else { return };
        // What the peek has of the file is what it had: another asking of the same file keeps the text that was read under the new one.
        let source = match std::mem::replace(&mut preview.shown, Shown::Reading) {
            Shown::Plugin(open) => open.source,
            file => file,
        };
        preview.hears = None;
        let (plugin, id, waiting) = (opener.plugin.clone(), opener.opener.clone(), path.to_path_buf());
        let due = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(crate::plugin_host::OPEN_WAIT + ANSWER_GRACE).await;
            let _ = this.update(cx, |this, cx| this.preview_plugin_due(&plugin, &id, &waiting, cx));
        });
        preview.shown = Shown::Plugin(Box::new(Opened {
            plugin: opener.plugin.clone(),
            name: opener.plugin_name.clone(),
            opener: opener.opener.clone(),
            asking: Asking::Waiting,
            side: Side::Source,
            source,
            _due: Some(due),
            viewer: None,
        }));
        self.files_menu = None;
        window.focus(&self.peek_focus, cx);
        self.session.request(&Request::PluginOpen {
            plugin: opener.plugin.clone(),
            opener: opener.opener.clone(),
            path: path.to_string_lossy().into_owned(),
            pane,
        });
        cx.notify();
    }

    /// What a plugin said to `Open with`: a document, which the peek draws and puts in front, or the reason there is none, which the
    /// peek says in a line and is otherwise as it was. An answer that is for a file that is not looked at any more, or that the peek
    /// did not ask for (or has been given already), is left alone.
    pub(in crate::workspace) fn preview_plugin_answer(&mut self, answer: plugins::OpenAnswer, window: &mut Window, cx: &mut Context<Self>) {
        let drawn = {
            let Some(preview) = self.files.card.preview.as_mut().filter(|preview| preview.path.to_string_lossy() == answer.path) else { return };
            let Shown::Plugin(open) = &mut preview.shown else { return };
            if open.viewer.is_some() || !open.awaits(&answer.plugin, &answer.opener) {
                return;
            }
            open._due = None;
            match answer.doc {
                Some(news) if crate::tsp::panel::is_open(&news) => Some(news),
                _ => {
                    let why = answer.error.unwrap_or_else(|| "the plugin drew nothing".to_string());
                    open.asking = Asking::Failed(plugins::open_failure_words(&open.name, &why));
                    None
                }
            }
        };
        match drawn {
            // A still picture of the file: what is done in it goes nowhere (no panel of the plugin is its own), and a click that no field took gives the keyboard back to the peek, where Esc is.
            Some(news) => self.preview_draw(news, window, cx),
            None => cx.notify(),
        }
    }

    /// The time that a plugin has to draw a file is over: the peek says so, and is the file's own.
    fn preview_plugin_due(&mut self, plugin: &str, opener: &str, path: &Path, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut().filter(|preview| preview.path == path) else { return };
        let Shown::Plugin(open) = &mut preview.shown else { return };
        if open.awaits(plugin, opener) {
            open.asking = Asking::Failed(plugins::open_failure_words(&open.name, "timeout: the plugin did not answer in time"));
            cx.notify();
        }
    }

    /// The switch in the head: what the plugin drew of the file, or the file as it is written.
    fn preview_plugin_flip(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let Shown::Plugin(open) = &mut preview.shown else { return };
        if matches!(open.asking, Asking::Drawn { .. }) {
            open.side = if open.side == Side::Preview { Side::Source } else { Side::Preview };
            preview.picked = None;
            cx.notify();
        }
    }

    /// What an agent is told of the file that is looked at: its name, and of the lines that are picked, their numbers and what they say.
    /// The name goes as that of a file does from the folder the pane in front is in.
    fn preview_message(&self, cx: &gpui_kit::App) -> Option<String> {
        let preview = self.files.card.preview.as_ref()?;
        let base = self.current_directory(cx).unwrap_or_default();
        let (rows, picked) = match preview.file() {
            Shown::Text { rows, .. } if preview.page == Page::Raw && preview.on_file() => (rows.as_slice(), preview.picked.map(Picked::range)),
            _ => (&[][..], None),
        };
        Some(lines::message(&preview.path, &base, rows, picked))
    }

    /// The picked lines (or the file, when none are picked) are put on the line of an agent, for the person to add a question to and
    /// send: of the pane in front when that is one, else of the only agent there is, else of the one that is picked from a list. The file
    /// is put away when the text goes, and not when it is refused (what is told is told here, over the file: what a pane says of itself is
    /// under it).
    fn preview_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.preview_message(cx) else { return };
        // The Thread that asked for the file takes the words, whichever pane has the keys now: with the file beside it that is the Thread
        // the person is looking at, and a line of another one would be a surprise.
        if let Some(asker) = self.preview_asker() {
            self.files.card.drop_preview();
            self.hand_to(send::Taker::Pane(asker), asker, text, window, cx);
            cx.notify();
            return;
        }
        let (who, choices) = self.who(cx);
        let refusal = match (&who, choices.first()) {
            (Who::Nobody, _) => Some(ask::NO_AGENT),
            (Who::Here(_) | Who::One(_), Some(first)) if text.contains('\n') && !self.keeps_pastes(first.pane, cx) => Some(ask::NOT_KEPT),
            _ => None,
        };
        if let Some(refusal) = refusal {
            cx.emit(WorkspaceEvent::Tell(refusal.to_string()));
            return;
        }
        // The keyboard is left to whoever takes the text: the pane, or the list of agents.
        self.files.card.drop_preview();
        self.send_to_agent(Send::Ask(text), window, cx);
        cx.notify();
    }

    /// ⌘L (`add-to-prompt`): the act of the button `Add to prompt` of the head, as a key and no second button (b509). A file that is shown as it was at a
    /// revision has no such button (it is not the file in the folder), so it has no such key.
    fn preview_add_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.preview.as_ref().is_none_or(|preview| preview.at.is_some()) {
            return cx.propagate();
        }
        self.preview_send(window, cx);
    }

    /// The choice between a Markdown file set as a page and the text it is written in, in the head: one control, which a click
    /// anywhere on it flips.
    fn preview_toggle(&self, page: Page, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            controls::segmented(theme)
                .id("file-preview-md-toggle")
                .cursor_pointer()
                .tooltip(widgets::tip(
                    tr!("Rendered or raw"),
                    Some(tr!("A page, or the text with line numbers")),
                    None,
                    theme,
                ))
                .child(controls::segment("file-preview-md-rendered", tr!("Rendered"), page == Page::Rendered, theme))
                .child(controls::segment("file-preview-md-raw", tr!("Raw"), page == Page::Raw, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    if this.page_find_has_keyboard(window, cx) {
                        window.focus(&this.peek_focus, cx);
                    }
                    this.preview_flip(cx);
                })),
            || "file-preview-md-toggle".to_string(),
        )
        .into_any_element()
    }

    /// The choice between what a plugin drew of the file and the file as it is written, in the head: one control, which a click anywhere
    /// on it flips (as the Markdown file's is).
    fn preview_plugin_toggle(&self, side: Side, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            controls::segmented(theme)
                .id("file-preview-plugin-toggle")
                .cursor_pointer()
                .tooltip(widgets::tip(tr!("Preview or source"), Some(tr!("What the plugin drew of the file, or the file as it is written")), None, theme))
                .child(controls::segment("file-preview-plugin-doc", tr!("Preview"), side == Side::Preview, theme))
                .child(controls::segment("file-preview-plugin-source", tr!("Source"), side == Side::Source, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.preview_plugin_flip(cx))),
            || "file-preview-plugin-toggle".to_string(),
        )
        .into_any_element()
    }

    /// A Markdown file set as a page: the library's text view, in a place that scrolls and lets the words be selected. A page that is long, in a card with
    /// the room, has the list of its headings beside it (`outline`, b3389), and a press on one takes the page to it. Once the find of the page has been asked for (`page_find`) the view is
    /// drawn from the state that the find owns, so that the places it found are lit and can be brought into view; the scroller is the same one before and after, so the page stays where it was scrolled.
    fn preview_page(&self, text: SharedString, preview: &Preview, width: f32, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // The view keeps what it has made of a text by its id: another file is another view. Its state is kept here, by the same id, so that the list of
        // headings can ask it to show a line (`outline::show`); a file that is read again is the same view with other text.
        let mut hasher = DefaultHasher::new();
        preview.path.hash(&mut hasher);
        let key = hasher.finish() as usize;
        // Once the find has been asked for the state is its own; the text is the file's as it is now (it may have been read again since the last frame), and a state keeps what it has when the text is the same.
        let finding = preview.aids.find.is_some();
        let state = match preview.aids.find.as_ref() {
            Some(find) => find.state.clone(),
            None => window.use_keyed_state(("file-page", key), cx, |_, cx| TextViewState::markdown(&text, cx)),
        };
        state.update(cx, |state, cx| state.set_text(&text, cx));
        let scroll = preview.across.clone();
        let (viewport, most) = (f32::from(scroll.bounds().size.height), f32::from(scroll.max_offset().y));
        let found = if outline::may_be_long(width, viewport, most) { outline::headings(&text) } else { Vec::new() };
        // The page is measured as it is drawn, and the list is asked of that measure: a frame more, asked once until the page has a height (a page that is never given one asks no more).
        let asked = window.use_keyed_state(("file-page-measured", key), cx, |_, _| false);
        if viewport > 0.0 {
            asked.update(cx, |asked, _| *asked = false);
        } else if found.len() >= outline::AT_LEAST && !*asked.read(cx) {
            asked.update(cx, |asked, _| *asked = true);
            window.request_animation_frame();
        }
        let beside = outline::wanted(found.len(), width, viewport, most).then(|| self.page_outline(&found, &state, &text));
        let reveal = scroll.clone();
        let view = TextView::new(&state)
            .style(page_style(theme))
            .selectable(true)
            .on_link_click(|url, _, _, cx| crate::links::clicked(url, cx))
            // A line that the find brings is only made to show; a heading that is pressed is stood near the top.
            .on_reveal(move |line, window, _| if finding { page_find::bring_into_view(&reveal, line, window) } else { outline::bring(&reveal, line, window) });
        let page = probe::named(
            div()
                .id("file-preview-page")
                .flex_1()
                .min_w_0()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .px(px(28.0))
                .py(px(18.0))
                .text_size(px(13.5))
                .text_color(theme.text)
                .line_height(gpui_kit::relative(1.55))
                .child(div().w_full().max_w(px(760.0)).child(view)),
            || "file-preview-page".to_string(),
        );
        match beside {
            Some(list) => div().flex_1().min_h_0().flex().child(page).child(list).into_any_element(),
            None => page.into_any_element(),
        }
    }

    /// The one button that gives the file, or the lines that are picked, to an agent: it puts them on the prompt of the agent in front (or
    /// of the only one, or of the one picked from a list) and sends nothing. It is the old `Send to agent` and `Add to the Thread` as
    /// one; with nothing picked the two did the same. A picture alone where the head is narrow (the words are in its tip). It is a stop
    /// of the Tab key, and its ring lies over its fill.
    fn preview_add_button(&self, picked: Option<LineRange>, name: &str, compact: bool, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = "file-preview-send";
        let (said, title, hint) = add_words(picked, name);
        let act = cx.listener(|this, _: &ClickEvent, window, cx| this.preview_send(window, cx));
        let button = if compact {
            probe::named(
                controls::icon_button(id, ADD_ICON, theme).selected(picked.is_some()).tooltip(widgets::tip_with(title, hint, theme)).on_click(act),
                move || id.to_string(),
            )
            .into_any_element()
        } else {
            match picked {
                Some(_) => probe::named(lit_pill(id, said, theme).tooltip(widgets::tip_with(title, hint, theme)).on_click(act), move || id.to_string())
                    .into_any_element(),
                None => probe::named(pill(id, ADD_ICON, said, theme).tooltip(widgets::tip_with(title, hint, theme)).on_click(act), move || id.to_string())
                    .into_any_element(),
            }
        };
        self.card_stop_over(id, button, crate::design::Form::Chip.corner(), window, cx, |this, window, cx| this.preview_send(window, cx)).flex_none().into_any_element()
    }

    /// `Open in editor`, next to the words that say the file was cut: the head has no button of its own for it (the three dots have the
    /// editors). When it goes through the doors its tip says which editor and where ("Open in Zed", "Open in Zed on devbox").
    fn preview_editor_button(&self, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = "preview-open-editor";
        let words = if self.preview_uses_door() { self.editor_door_words(self.files.card.preview.as_ref().map(|preview| preview.path.as_path())) } else { None };
        let (title, hint) = match words {
            Some((_, title, hint)) => (title, hint),
            None => (
                tr!("Open in editor").to_string(),
                tr!("Opens the file in the editor from the settings file (editor), or $VISUAL or $EDITOR, or as the Mac opens it").to_string(),
            ),
        };
        let act = cx.listener(|this, _: &ClickEvent, window, cx| this.preview_edit(window, cx));
        let button = probe::named(pill(id, assets::OPEN, tr!("Open in editor"), theme).tooltip(widgets::tip_with(title, hint, theme)).on_click(act), move || id.to_string())
            .into_any_element();
        self.card_stop_over(id, button, crate::design::Form::Chip.corner(), window, cx, |this, window, cx| this.preview_edit(window, cx)).flex_none().into_any_element()
    }

    /// The three dots of the head: the menu of the file, the one that a row of the tree has, without the lines that add its name to a
    /// prompt (the first button of the head is that act).
    fn preview_more_button(&self, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let button = probe::named(
            controls::icon_button("preview-more", assets::MORE, theme)
                .opens_list(false)
                .tooltip(widgets::tip_for_icon(tr!("More"), None, theme))
                .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                    if let Some(path) = this.files.card.preview.as_ref().map(|preview| preview.path.clone()) {
                        this.open_files_menu_with(path, false, event.position(), false, window, cx);
                    }
                })),
            || "preview-more".to_string(),
        );
        self.card_stop("preview-more", button, crate::design::Form::Chip.corner(), window, cx, |this, window, cx| {
            if let Some(path) = this.files.card.preview.as_ref().map(|preview| preview.path.clone()) {
                let spot = probe::context_menu_at("preview-more", (600.0, 80.0), window);
                this.open_files_menu_with(path, false, spot, false, window, cx);
            }
        })
        .flex_none()
        .into_any_element()
    }

    /// The file that is read, drawn in the room it is given at the right of the tree in the Files tab of the panel (`files_view::files_split`): its head, the bars that are open and its body, on
    /// the panel's own fill. Only the size of `room` is read, the file stands where the tab puts it.
    pub(in crate::workspace) fn render_preview(&self, room: Rect, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(preview) = self.files.card.preview.as_ref() else {
            return div().into_any_element();
        };
        let mono = SharedString::from(self.config.font.code_mono().to_string());
        let size = self.code_size();
        let inside = preview.path.strip_prefix(&preview.root).unwrap_or(&preview.path);
        let name = inside.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let folders = inside.parent().filter(|dir| !dir.as_os_str().is_empty()).map(|dir| format!("{}/", dir.display())).unwrap_or_default();
        let details = match preview.file() {
            Shown::Text { count, cut, .. } => {
                let (size, lines) = (crate::figures::size_words(preview.size), diff::thousands(*count));
                Some(if *cut {
                    tr_n!(*count, "{size} \u{b7} first {lines} line", "{size} \u{b7} first {lines} lines", size = size, lines = lines)
                } else {
                    tr_n!(*count, "{size} \u{b7} {lines} line", "{size} \u{b7} {lines} lines", size = size, lines = lines)
                })
            }
            Shown::Table { table, .. } => Some(table::details(table, preview.size)),
            Shown::Pdf(pdf) => Some(pages::details(pdf, preview.size)),
            Shown::Image | Shown::Binary | Shown::NotPicture => Some(crate::figures::size_words(preview.size)),
            Shown::Reading | Shown::Said(_) | Shown::Plugin(_) => None,
        };
        // The head holds a name, a size, one button, the three dots and the cross: it goes to pictures only under 520 points.
        let compact = room.w < 520.0;
        let local = !preview.far;
        // The lines that are picked count only where their numbers are shown.
        let picked = match preview.file() {
            Shown::Text { .. } if preview.page == Page::Raw && preview.on_file() => preview.picked.map(Picked::range),
            _ => None,
        };
        let flip = (matches!(preview.file(), Shown::Text { page: Some(_), .. }) && preview.on_file() && preview.edit.is_none()).then(|| self.preview_toggle(preview.page, cx));
        // A file that a plugin was asked to draw: the switch between its picture and the file (once there is a picture), the quiet line
        // that says the plugin was asked or could not, and the picture itself when it is the side that is in front.
        let drawn = preview.opened().filter(|open| matches!(open.asking, Asking::Drawn { .. }));
        let plugin_switch = drawn.map(|open| self.preview_plugin_toggle(open.side, cx));
        let note = preview.opened().and_then(|open| match &open.asking {
            Asking::Waiting => Some(tr_f!("Asking {name}\u{2026}", name = open.name)),
            Asking::Failed(why) => Some(why.clone()),
            Asking::Drawn { .. } => None,
        });
        let note = note.map(|words| {
            probe::named(
                div().flex_none().px(px(14.0)).py(px(7.0)).text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(words)),
                || "file-preview-plugin-note".to_string(),
            )
        });
        // A file that is not what its name says, in the same quiet line.
        let not_pdf = preview.note.map(|words| {
            probe::named(
                div().flex_none().px(px(14.0)).py(px(7.0)).text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(words)),
                || "file-preview-note".to_string(),
            )
        });
        // A file as it was at a revision says where it is from, and that it is not what is in the folder.
        let at_line = preview.at_note().map(|words| {
            probe::named(
                div().flex_none().px(px(14.0)).py(px(7.0)).text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(words)),
                || "file-preview-at-note".to_string(),
            )
        });
        let lines_find_bar = self.preview_find_bar(preview, cx);
        let plugin_body = drawn.and_then(|open| match (open.side, &open.asking) {
            (Side::Preview, Asking::Drawn { view, .. }) => {
                view.update(cx, |view, cx| view.set_theme(theme, cx));
                Some(
                    probe::named(
                        div().id("file-preview-plugin").relative().flex_1().min_h_0().flex().flex_col().child(div().size_full().child(view.clone())),
                        || "file-preview-plugin".to_string(),
                    )
                    .into_any_element(),
                )
            }
            _ => None,
        });
        let crumbs = (local && preview.at.is_none()).then(|| self.preview_crumbs(preview, compact, window, cx));
        let base = div()
            .flex_none()
            .h(px(40.0))
            .overflow_hidden()
            .px(px(14.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(glyph(crate::files_list::icon_of(&name, false, false), controls::ICON, theme.text_dim));
        let base = match crumbs {
            // A file of this computer is its folders and its file as crumbs (`crumbs.rs`): each one lists the files that stand beside it.
            Some(crumbs) => base.child(crumbs),
            // The file and the folders before it are one line in one size (`name_and_rest`): the folders were 12 points beside a name of 13.5.
            None => base.child(crate::workspace::name_and_rest::name_and_rest(
                13.5,
                6.0,
                (SharedString::from(preview.at_name(&name)), theme.text, gpui_kit::FontWeight::SEMIBOLD),
                Some(folders).filter(|folders| !folders.is_empty()).map(|folders| (SharedString::from(folders), theme.text_faint)),
                ("preview-title", 0),
            )),
        };
        let base = base
            .child(div().flex_1())
            .children(details.filter(|_| !compact).map(|details| {
                div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(details))
            }))
            .children(plugin_switch)
            .children(flip);
        let close = probe::named(
            controls::icon_button("preview-close", assets::CLOSE, theme)
                .tooltip(widgets::tip(tr!("Close"), None, Some(tr!("Esc").to_string()), theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.preview_close(window, cx))),
            || "preview-close".to_string(),
        );
        let close = self.card_stop("preview-close", close, crate::design::Form::Chip.corner(), window, cx, |this, window, cx| this.preview_close(window, cx)).flex_none();
        // The buttons that act on the file in the folder are not for a file that is shown as it was at a revision: it is not that file.
        let header = if preview.at.is_some() {
            base.child(close)
        } else {
            base.child(self.preview_add_button(picked, &name, compact, window, cx)).child(self.preview_more_button(window, cx)).child(close)
        };
        let card = |icon: &'static str, title: String, line: String| {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .child(glyph(icon, crate::controls::ICON_LARGE, theme.text_faint))
                .child(div().text_size(px(13.5)).font_weight(crate::theme::medium()).text_color(theme.text).child(SharedString::from(title)))
                .child(div().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(line)))
                .into_any_element()
        };
        // While the text is being changed the field, and the foot under it, are the body (`edit_view.rs`).
        let edited = preview.edit.is_some().then(|| self.preview_edit_body(preview, size, &mono, window, cx));
        let body: gpui_kit::AnyElement = edited.or(plugin_body).unwrap_or_else(|| match preview.file() {
            Shown::Reading => match preview.out.as_ref().filter(|out| out.watch.is_slow()) {
                // A read that stands still (a disk that does not answer, a computer that does not reply) says so after a while and has `Try again`, which lets it go and asks once more.
                Some(out) => {
                    let again = || controls::Way::retry("preview-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.preview_ask_again(cx)));
                    controls::waiting_block(Some(&out.watch), controls::Room::Panel, tr!("Reading\u{2026}"), again, &theme).named("state-preview-reading").into_any_element()
                }
                None => div().p(px(8.0)).child(said(tr!("Reading\u{2026}"), theme)).into_any_element(),
            },
            Shown::Plugin(_) => div().p(px(8.0)).child(said(tr!("Reading\u{2026}"), theme)).into_any_element(),
            Shown::Said(text) => div().p(px(8.0)).child(said(text.clone(), theme)).into_any_element(),
            Shown::Binary if preview.at.is_some() => {
                card(crate::files_list::icon_of(&name, false, false), name.clone(), tr_f!("Not text \u{b7} {size}. It is shown here as a file of the project at that revision.", size = crate::figures::size_words(preview.size)))
            }
            Shown::Binary => card(
                crate::files_list::icon_of(&name, false, false),
                name.clone(),
                tr_f!("Not text \u{b7} {size}. {hint}", size = crate::figures::size_words(preview.size), hint = tr!(crate::os_words::file_words(tr_const!("Open it in an editor, or show it in Finder.")))),
            ),
            Shown::NotPicture => card(
                crate::files_list::icon_of(&name, false, false),
                name.clone(),
                tr_f!("Not a picture \u{b7} {size}. {hint}", size = crate::figures::size_words(preview.size), hint = tr!(crate::os_words::file_words(tr_const!("Open it in an editor, or show it in Finder.")))),
            ),
            Shown::Image if local => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .p(px(16.0))
                .child(probe::named(
                    // A click on the picture shows it as large as the window goes (`picture_sheet.rs`).
                    div()
                        .id("preview-image-box")
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_click({
                            let held = crate::chat_ui::ThreadPicture::file(preview.path.clone(), "");
                            cx.listener(move |this, _: &ClickEvent, window, cx| this.open_viewer(held.clone(), window, cx))
                        })
                        .child(img(crate::picture_cache::source(preview.path.clone())).max_w_full().max_h_full().object_fit(ObjectFit::Contain).with_fallback({
                            // A picture whose first bytes are right and the rest is not (a file that was cut short, a picture of a kind that is not decoded) is said so, and is no empty box.
                            let dim = theme.text_faint;
                            move || div().size_full().flex().items_center().justify_center().text_size(px(12.0)).text_color(dim).child(tr!("The picture could not be drawn")).into_any_element()
                        })),
                    || "preview-image".to_string(),
                ))
                .child(div().flex_none().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(format!(
                    "{} \u{b7} {}",
                    inside.extension().map(|ext| ext.to_string_lossy().to_uppercase()).unwrap_or_default(),
                    crate::figures::size_words(preview.size)
                ))))
                .into_any_element(),
            Shown::Image => card(assets::FILE_IMAGE, name.clone(), tr_f!("A picture \u{b7} {size}", size = crate::figures::size_words(preview.size))),
            Shown::Table { table, read } => self.preview_table(preview, table, *read, room.w, size, window, cx),
            Shown::Pdf(pdf) => self.preview_pdf(preview, pdf, room, window, cx),
            Shown::Text { rows, count, cut, page, .. } => {
                if rows.is_empty() {
                    div().p(px(8.0)).child(said(tr!("The file is empty."), theme)).into_any_element()
                } else if let (Page::Rendered, Some(text)) = (preview.page, page) {
                    self.preview_page(text.clone(), preview, room.w, window, cx)
                } else {
                    let height = (size * 1.5).round();
                    let digits = rows.len().to_string().len().max(2) as f32;
                    let gutter = digits * size * 0.62 + 6.0;
                    let shown = rows.clone();
                    // Who wrote each line goes between its number and its text, while the column is on and git has said.
                    let blamed = preview.blame_lines(shown.len());
                    let since = blame::now();
                    // The bar along the lines that changed since the last commit, as far as git has said; it asks for frames while its new bars come in.
                    let bars = preview.bars(shown.len());
                    if let Some(bars) = &bars {
                        bars.keep_coming(window);
                    }
                    let last = shown.len();
                    // The colours are fitted to what the panel is filled with, as the chat's are to its blocks.
                    let palette = highlight::palette_on(&theme, design::fill(&theme, Tone::Panel));
                    // The places of the find that are lit in the lines that are drawn, and the one that is looked at.
                    let lit = preview.finding.as_ref().filter(|_| preview.finds_in()).map(|finding| (finding.found.clone(), finding.at));
                    let this = cx.entity();
                    let list = uniform_list("preview-lines", shown.len(), move |range, _, _| {
                        range
                            .map(|ix| {
                                let line = ix + 1;
                                let row = &shown[ix];
                                let on = picked.is_some_and(|picked| picked.contains(line));
                                let words = row.parts.iter().filter(|(_, kind)| !palette.is_text(*kind)).map(|(part, kind)| {
                                    (part.clone(), gpui_kit::HighlightStyle { color: Some(palette.color(*kind)), ..Default::default() })
                                });
                                let text = gpui_kit::StyledText::new(row.text.clone()).with_highlights(find::lit(words, lit.as_ref(), ix, &theme));
                                // The number is what is clicked to pick the line, and with Shift the lines up to it.
                                let number = probe::named(
                                    div()
                                        .id(("preview-line", ix))
                                        .w(px(gutter))
                                        .flex_none()
                                        .flex()
                                        .justify_end()
                                        .cursor_pointer()
                                        // accent: press — a toggle word that is on
                                        .text_color(if on { theme.accent } else { theme.text_faint })
                                        .hover(move |style| style.text_color(theme.text))
                                        .on_click({
                                            let this = this.clone();
                                            move |event: &ClickEvent, _, cx| {
                                                let shift = event.modifiers().shift;
                                                this.update(cx, |this, cx| this.preview_pick(line, shift, cx));
                                            }
                                        })
                                        .child(SharedString::from(line.to_string())),
                                    move || format!("file-preview-line-{line}"),
                                );
                                let who = blamed.as_ref().map(|lines| blame::cell(lines, ix, since, size, theme));
                                let edge = bars.as_ref().map(|bars| bars.of(line, last, theme)).unwrap_or_default();
                                div()
                                    .relative()
                                    .h(px(height))
                                    .w_full()
                                    .px(px(14.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(14.0))
                                    .font_family(mono.clone())
                                    .text_size(px(size))
                                    // The lines that are picked take the tone of a choice that is made.
                                    .when(on, |row| row.bg(design::selected(&theme, Tone::Panel)))
                                    // The bar of a line that changed since the last commit stands at the left edge of its row and takes no room.
                                    .children(edge)
                                    .child(number)
                                    .children(who)
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_color(palette.text)
                                            .child(text),
                                    )
                            })
                            .collect::<Vec<_>>()
                    })
                    .track_scroll(&preview.scroll)
                    .flex_1()
                    .min_h_0()
                    .w_full();
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .child(probe::named(div().flex_1().min_h_0().flex().flex_col().py(px(6.0)).child(list), || "preview-text".to_string()))
                        .when(*cut, |column| {
                            column.child(
                                div()
                                    .flex_none()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .text_size(px(11.5))
                                    .text_color(theme.text_faint)
                                    .child(probe::named(
                                        // The way out is next to the words that name it (the head has no Open in editor of its own: it
                                        // is a line of the menu of the three dots). Where the card is narrow the button wraps under them.
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .items_center()
                                            .gap_x(px(10.0))
                                            .gap_y(px(6.0))
                                            .child(SharedString::from(tr_n!(*count, "Showing the first {lines} line. The rest is not shown here.", "Showing the first {lines} lines. The rest is not shown here.", lines = diff::thousands(*count))))
                                            .when(preview.at.is_none(), |line| line.child(self.preview_editor_button(window, cx))),
                                        || "preview-cut".to_string(),
                                    )),
                            )
                        })
                        // The text of a file that is a table has the way back to the table at its foot.
                        .when(preview.tabular, |column| {
                            column.child(probe::named(
                                div().flex_none().px(px(14.0)).py(px(7.0)).flex().items_center().child(self.preview_table_button(window, cx)),
                                || "preview-text-foot".to_string(),
                            ))
                        })
                        .into_any_element()
                }
            }
        });
        // The bar that asks for a line, when it is open (`go_to`): a row of its own under the head.
        let go_bar = self.preview_go_to_bar(cx);
        let find_bar = self.page_find_bar(cx);
        // The file has no card of its own: the panel is the card, and the file stands on its fill, with the hairline of the tree's edge between them.
        div()
            .id("preview")
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.peek_focus)
            .key_context(crate::keymap::table::PEEK_CONTEXT)
            .on_action(cx.listener(|this, _: &crate::actions::AddToPrompt, window, cx| this.preview_add_key(window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::SelectAllText, _, cx| this.preview_select_all(cx)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.preview_key(event, window, cx)))
            .child(header)
            .children(go_bar)
            .children(find_bar)
            .children(lines_find_bar)
            .children(note)
            .children(not_pdf)
            .children(at_line)
            .child(body)
            .children(self.crumbs_scrim(preview, cx))
            .into_any_element()
    }
}

/// What the button of the head says of what it adds, with the title and the line of its tip: the file by its name, or the lines that
/// are picked in it (`Add lines 2\u{2013}4`). Nothing is sent, and the tip says so.
fn add_words(picked: Option<LineRange>, name: &str) -> (String, String, String) {
    match picked {
        // One line and a run of lines are each a whole sentence, so that a language can say a number of lines in its own words.
        Some(lines) if lines.first == lines.last => {
            let line = lines.first;
            (
                tr_f!("Add line {line}", line = line),
                tr_f!("Add line {line} to the prompt", line = line),
                tr_f!("Puts {name} with line {line} on the prompt of the agent in front. Nothing is sent: add your question, then send it", name = name, line = line),
            )
        }
        Some(lines) => {
            let (first, last) = (lines.first, lines.last);
            (
                tr_f!("Add lines {first}\u{2013}{last}", first = first, last = last),
                tr_f!("Add lines {first}\u{2013}{last} to the prompt", first = first, last = last),
                tr_f!("Puts {name} with lines {first}\u{2013}{last} on the prompt of the agent in front. Nothing is sent: add your question, then send it", name = name, first = first, last = last),
            )
        }
        None => (
            tr!(ADD_TO_PROMPT).to_string(),
            tr!("Add to the prompt").to_string(),
            tr_f!("Puts {name} on the prompt of the agent in front. Nothing is sent. Click a line number to add lines, Shift for a run", name = name),
        ),
    }
}

/// A button of the head of a picture and a word that is found in 24 points, as `controls::HIT` asks: the quiet tone of `small_action`,
/// a step higher and in 12-point words (`small_action` is 20 high and is found in 20). The ring of the stop that holds it is drawn over
/// it (`Workspace::card_stop_over`).
fn pill(id: &'static str, icon: &'static str, label: impl Into<SharedString>, theme: Theme) -> Stateful<gpui_kit::Div> {
    let quiet = design::quiet(&theme);
    div()
        .id(id)
        .h(px(controls::HIT))
        .px(px(10.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.0))
        .shaped(crate::design::Form::Chip)
        .cursor_pointer()
        .bg(quiet.fill)
        .text_size(px(12.0))
        .font_weight(crate::theme::medium())
        .text_color(quiet.ink)
        .lit_shaped(&theme, Lit::Button)
        .child(glyph(icon, controls::ICON_SMALL, quiet.ink))
        .child(label.into())
}

/// The pill of a picked range (`Add line 2`): the one fill of the place, as `small_button`, but 24 points high (`controls::HIT`) where
/// that is 22, and with the radius of its neighbours.
fn lit_pill(id: &'static str, label: impl Into<SharedString>, theme: Theme) -> Stateful<gpui_kit::Div> {
    let primary = design::primary(&theme);
    div()
        .id(id)
        .h(px(controls::HIT))
        .px(px(10.0))
        .flex_none()
        .flex()
        .items_center()
        .shaped(crate::design::Form::Chip)
        .cursor_pointer()
        .bg(primary.fill)
        .text_size(px(12.0))
        .font_weight(crate::theme::medium())
        .text_color(primary.ink)
        .map(|button| crate::controls::fade_fill_with_press(button, primary.hover))
        .active(move |style| style.bg(primary.pressed))
        .child(label.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_known_by_the_end_of_its_name() {
        assert!(is_image(Path::new("a/b/logo.PNG")));
        assert!(is_image(Path::new("shot.jpeg")));
        assert!(!is_image(Path::new("notes.md")));
        assert!(!is_image(Path::new("png")));
    }

    #[test]
    fn files_preview_draws_the_pictures_that_can_be_drawn_and_no_text_as_one() {
        for name in ["a.png", "a.jpg", "a.jpeg", "a.webp", "a.gif", "dir/Photo.WEBP", "dir/Photo.JPG"] {
            assert!(is_image(Path::new(name)), "{name}");
        }
        for name in ["a.md", "a.markdown", "a.rs", "a.svg.txt", "gif", "a.png.bak"] {
            assert!(!is_image(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn the_lines_of_a_file_have_no_tabs_and_no_carriage_returns() {
        let rows = lines::rows_of("fn main() {\r\n\tlet x = 1;\r\n}\n", None);
        assert_eq!(rows.iter().map(|row| row.text.to_string()).collect::<Vec<_>>(), ["fn main() {", "    let x = 1;", "}"]);
        assert!(lines::rows_of("", None).is_empty());
    }

    #[test]
    fn files_preview_makes_what_it_read_into_coloured_rows_and_a_page_for_markdown() {
        let read = |text: &str, cut: bool| Glance { size: text.len() as u64, text: Some(text.to_string()), lines: text.lines().count(), cut };
        // Code is coloured as its language says, and has no page.
        let (size, shown) = shown_of(read("fn a() {}\n", false), Path::new("/p/src/a.rs"));
        assert_eq!(size, 10);
        match shown {
            Shown::Text { rows, count, cut, lang, page } => {
                assert_eq!((rows.len(), count, cut, lang, page), (1, 1, false, Some(Lang::Rust), None));
                assert!(rows[0].parts.iter().any(|(range, kind)| &rows[0].text[range.clone()] == "fn" && *kind == highlight::Kind::Keyword));
            }
            _ => panic!("code is text"),
        }
        // A Markdown file is coloured as Markdown and can be set as a page.
        match shown_of(read("# Title\n\nwords\n", false), Path::new("/p/README.md")).1 {
            Shown::Text { rows, lang, page, .. } => {
                assert_eq!((rows.len(), lang, page.as_deref()), (3, Some(Lang::Markdown), Some("# Title\n\nwords\n")));
            }
            _ => panic!("Markdown is text"),
        }
        // One that was cut is not a page; a file of no known language is plain; what is not text is not shown as text.
        assert!(matches!(shown_of(read("# T\n", true), Path::new("/p/README.md")).1, Shown::Text { page: None, .. }));
        assert!(matches!(shown_of(read("hello\n", false), Path::new("/p/notes.txt")).1, Shown::Text { lang: None, page: None, .. }));
        assert!(matches!(shown_of(Glance { size: 3, text: None, lines: 0, cut: false }, Path::new("/p/a.bin")).1, Shown::Binary));
    }

    #[test]
    fn the_editor_is_the_one_the_config_names_then_visual_then_editor_and_a_terminal_one_runs_in_a_tab() {
        let app = |name: &str| Editing::App(name.to_string());
        let term = |name: &str| Editing::Terminal(name.to_string());
        assert_eq!(editing(None, None, None), Editing::Default);
        assert_eq!(editing(Some("  "), Some(""), None), Editing::Default);
        // The config comes first, and an app of the Mac is named as such.
        assert_eq!(editing(Some("Zed"), Some("vim"), Some("nano")), app("Zed"));
        assert_eq!(editing(Some("Visual Studio Code"), None, None), app("Visual Studio Code"));
        assert_eq!(editing(Some("CotEditor"), None, None), app("CotEditor"));
        // The environment names a program: a known one that has an app is that app, another is run in a terminal.
        assert_eq!(editing(None, Some("code --wait"), Some("vim")), app("Visual Studio Code"));
        assert_eq!(editing(None, None, Some("/usr/local/bin/subl -w")), app("Sublime Text"));
        assert_eq!(editing(None, Some("nvim"), Some("code")), term("nvim"));
        assert_eq!(editing(None, None, Some("emacs -nw")), term("emacs -nw"));
        // A program named in the config, in lower case, is run as one.
        assert_eq!(editing(Some("hx"), None, None), term("hx"));
    }

    #[test]
    fn the_three_dots_have_a_line_for_a_named_editor_that_has_no_door_and_none_for_what_the_menu_has_already() {
        let title = |editing: &Editing, taken: &[&str]| named_editor_title(editing, taken);
        // No editor is named: the menu's `Open` is the Mac's own choice, and it has a line.
        assert_eq!(title(&Editing::Default, &[]), None);
        // A program of a terminal is named by the program, not by its flags or the folders it is in.
        assert_eq!(title(&Editing::Terminal("nvim".into()), &[]).as_deref(), Some("Open in nvim"));
        assert_eq!(title(&Editing::Terminal("emacs -nw".into()), &[]).as_deref(), Some("Open in emacs"));
        assert_eq!(title(&Editing::Terminal("/usr/local/bin/hx --config x".into()), &[]).as_deref(), Some("Open in hx"));
        assert_eq!(title(&Editing::Terminal("  ".into()), &[]), None, "a name of nothing names nothing");
        // An app of the Mac that the menu does not list yet; one that it lists (an installed editor has `Open in NAME`) is not given twice.
        assert_eq!(title(&Editing::App("Nova".into()), &["Open in Zed"]).as_deref(), Some("Open in Nova"));
        assert_eq!(title(&Editing::App("Sublime Text".into()), &["Open in Zed", "Open in Sublime Text"]), None);
    }

    #[test]
    fn an_editor_of_a_terminal_is_typed_the_file_quoted_and_not_a_file_whose_name_holds_a_control_character() {
        // The name is spelled as the shell of the tab spells it (`view::shell_quote`): the single quotes of a Unix shell are what is told here; on Windows the shell is the
        // computer's own (`cmd` and PowerShell quote another way, and the one that runs the test is not the one that the person has), so the line is read with its own spelling.
        let spelled = |posix: &str, name: &str| if cfg!(unix) { posix.to_string() } else { crate::view::shell_quote(name).expect("a name with no control character has a spelling") };
        assert_eq!(editor_line("nvim", Path::new("/p/src/a.rs")), Some(format!("nvim {}\r", spelled("/p/src/a.rs", "/p/src/a.rs"))));
        assert_eq!(editor_line("emacs -nw", Path::new("/p/my notes.md")), Some(format!("emacs -nw {}\r", spelled("'/p/my notes.md'", "/p/my notes.md"))));
        for name in ["/p/a\nb", "/p/a\rb", "/p/\u{1b}[2J", "/p/a\u{3}", "/p/a\u{7f}"] {
            assert_eq!(editor_line("vim", Path::new(name)), None, "{name:?}");
        }
    }

    pub(super) fn a_preview(shown: Shown) -> Preview {
        Preview {
            root: PathBuf::from("/p"),
            path: PathBuf::from("/p/data.sqlite"),
            rel: "data.sqlite".to_string(),
            size: 3,
            shown,
            scroll: UniformListScrollHandle::new(),
            tabular: false,
            across: gpui_kit::ScrollHandle::new(),
            pages: None,
            pdf_said: std::cell::RefCell::new(String::new()),
            note: None,
            far: false,
            picked: None,
            page: Page::default(),
            _reading: None,
            out: None,
            hears: None,
            asker: None,
            follow: None,
            at: None,
            line: None,
            aids: aids::Aids::default(),
            finding: None,
            edit: None,
        }
    }

    fn asked(source: Shown, asking: Asking, side: Side) -> Shown {
        Shown::Plugin(Box::new(Opened { plugin: "demo".into(), name: "Demo".into(), opener: "tables".into(), asking, side, source, _due: None, viewer: None }))
    }

    #[test]
    fn a_file_that_a_plugin_was_asked_to_draw_keeps_its_own_state_under_the_plugins_and_what_is_read_goes_there() {
        let mut preview = a_preview(asked(Shown::Reading, Asking::Waiting, Side::Source));
        assert!(matches!(preview.file(), Shown::Reading) && preview.opened().is_some());
        preview.set_file(Shown::Binary);
        assert!(matches!(preview.file(), Shown::Binary), "the file is read into what is under the plugin's state");
        assert!(matches!(&preview.shown, Shown::Plugin(open) if matches!(open.source, Shown::Binary)));
        // Without a plugin, the state is the file's own and nothing is hidden under it.
        let mut plain = a_preview(Shown::Reading);
        plain.set_file(Shown::Said("gone".into()));
        assert!(matches!(&plain.shown, Shown::Said(why) if why == "gone") && plain.opened().is_none());
        assert!(matches!(plain.file(), Shown::Said(_)));
    }

    #[test]
    fn the_files_own_lines_are_what_the_keys_and_the_numbers_are_for_except_while_a_plugins_document_is_in_front() {
        assert!(a_preview(Shown::Reading).on_file(), "no plugin: the file's");
        assert!(a_preview(asked(Shown::Reading, Asking::Waiting, Side::Source)).on_file(), "asked, and no answer: the file's");
        assert!(a_preview(asked(Shown::Reading, Asking::Failed("no".into()), Side::Source)).on_file(), "no document: the file's");
        assert!(!a_preview(asked(Shown::Reading, Asking::Failed("no".into()), Side::Preview)).on_file(), "the side that is in front says it");
    }

    #[test]
    fn an_answer_is_taken_only_by_the_plugin_and_the_opener_that_were_asked_and_only_once() {
        let waiting = Opened { plugin: "demo".into(), name: "Demo".into(), opener: "tables".into(), asking: Asking::Waiting, side: Side::Source, source: Shown::Reading, _due: None, viewer: None };
        assert!(waiting.awaits("demo", "tables"));
        assert!(!waiting.awaits("other", "tables") && !waiting.awaits("demo", "csv"), "another plugin's answer, or another opener's, is not this one's");
        let failed = Opened { asking: Asking::Failed("Demo did not answer in time.".into()), ..waiting };
        assert!(!failed.awaits("demo", "tables"), "an answer that comes after the plugin was given up on is let go");
    }

    #[test]
    fn an_app_name_is_kept_once_for_the_run_of_the_program() {
        let first = app_name("Nova");
        let again = app_name("Nova");
        assert_eq!(first, "Nova");
        assert!(std::ptr::eq(first, again));
    }
}
