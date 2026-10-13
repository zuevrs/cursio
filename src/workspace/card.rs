//! Two panels sit beside the panes, and show three views of the project that the pane in front is in. At the left, the
//! sessions that agents had in it; at the right, its files and what has changed in it since the last commit, which are one
//! panel with a switch between the two (`render_sessions`, `render_files`).
//!
//! The files are drawn in `files_view`. Here are the other two views, and what goes with them: going back to a session that
//! an agent had before, and reading a change over the panes: it is read again while it is looked
//! at, a piece of it can be handed to the agent in front, and a line of it can
//! have a comment, which goes to the agent with the others as a review.

use super::*;
use crate::controls::{Phase, Room, StateBlock, state_block};
use crate::{asked, diff, limits, sessions};
use std::collections::BTreeMap;
use std::time::SystemTime;

/// How many earlier sessions are listed.
const MOST_EARLIER: usize = 12;
/// How long what was read of the sessions is believed.
const EARLIER_FOR: Duration = Duration::from_secs(20);
/// How long what was read of the answers of the agents (what is kept of them) is believed.
const HEARD_FOR: Duration = Duration::from_secs(20);
/// How long what another computer said of the agents it can be asked about is believed, and how long after it could
/// not be reached it is not asked again.
const THERE_FOR: Duration = Duration::from_secs(600);
const THERE_RETRY: Duration = Duration::from_secs(60);

/// What the agents used is told for this many days, of this many projects (the ones worked in last), and
/// is read again when it is this old.
const SPEND_DAYS: usize = 7;
const SPEND_PROJECTS: usize = 12;
const SPEND_SESSIONS: usize = 30;
const SPEND_FOR: Duration = Duration::from_secs(60);
/// How long what was counted of the changes is believed.
const COUNTED_FOR: Duration = Duration::from_secs(6);
/// How often a change that is looked at is read again, while it is.
const PEEK_EVERY: Duration = Duration::from_secs(2);
/// How long a change that was read again says so.
const UPDATED_FOR: Duration = Duration::from_millis(2500);
/// How far from the left the words of a comment begin: under the text of the lines.
const UNDER_TEXT: f32 = 110.0;
/// The most files of the changes that are listed.
const MOST_LISTED: usize = 500;
/// The most lines of a change that are drawn.
const MOST_DRAWN: usize = 1500;
/// How far the keys scroll a change, a line at a time.
const LINE: f32 = 20.0;

/// What is said when something is to be put on the line of a pane that would run it.
const NOT_HERE: &str = "The pane in front does not keep pasted text in one piece: the lines would run there as commands. \
                        Bring an agent in front, and send it again.";

/// What a panel shows: the sessions, which have the panel at the left to themselves, or the files or the changes, which
/// share the panel at the right (it has a switch for the two, and `Card::view` says which is shown there).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum View {
    Sessions,
    #[default]
    Files,
    Changes,
}

impl View {
    /// The two views of the panel at the right, in the order of its switch.
    const RIGHT: [View; 2] = [View::Files, View::Changes];

    fn label(self) -> &'static str {
        match self {
            View::Sessions => "Sessions",
            View::Files => "Files",
            View::Changes => "Changes",
        }
    }

    fn slug(self) -> &'static str {
        match self {
            View::Sessions => "sessions",
            View::Files => "files",
            View::Changes => "changes",
        }
    }

    /// How the view of the panel at the right is written in the layout that is kept: the files are what it shows when
    /// nothing is said. The sessions are not a view of it, and are never written there.
    pub(super) fn saved(self) -> Option<String> {
        (self == View::Changes).then(|| self.slug().to_string())
    }

    /// What a layout says the panel at the right showed. A layout from before the sessions had a panel of their own may say
    /// "sessions", for the card that was one place with three views: the sessions are the panel at the left now (see
    /// `files_panel::docks_saved`), and the panel at the right shows what it shows when nothing is said.
    fn from_saved(saved: Option<&str>) -> View {
        match saved {
            Some("changes") => View::Changes,
            _ => View::Files,
        }
    }
}

/// What the panels know beyond the files: the views, and what the sessions and the changes are made of.
#[derive(Default)]
pub(super) struct Card {
    /// What the panel at the right shows: the files or the changes.
    pub(super) view: View,
    /// The sessions of the project that are over, as they were last read.
    earlier: Option<Earlier>,
    reading: Option<Task<()>>,
    digesting: Option<Task<()>>,
    /// What the agents of the chat list said they had in the project, when asked over ACP (see `asked`): what is kept of
    /// their answers is read when the sessions are shown, and the agents that are due are asked in the background.
    heard: Option<Heard>,
    hearing: Option<Task<()>>,
    /// What the computer the project is on says of the agents it can be asked about (when it is another computer than this
    /// one: here the chat list is this one's), read now and then.
    there: Option<There>,
    rostering: Option<Task<()>>,
    /// The agents that are being asked now.
    asking: Vec<Asking>,
    /// When each agent was last asked about a project in this run, whatever came of it: none is asked twice in `asked::EVERY`.
    tried: HashMap<(String, PathBuf), Instant>,
    /// Why an agent did not tell about a project (by its name and the project), as of the last time it was asked: it is
    /// said of that project only, for another one it may have answered.
    unsaid: BTreeMap<(String, PathBuf), String>,
    /// The sessions that were gone back to from here, and the panes they are in. An agent that is at work
    /// in one is not an earlier session, whether or not it has written to its files lately.
    resumed: Vec<(String, PaneId)>,
    /// How many lines each changed file has put in and taken out.
    counted: Option<Counted>,
    counting: Option<Task<()>>,
    /// The files were seen to change (see `card_woken`): the change that is looked at is read again, and the lines are
    /// counted again, as soon as git has said which files they are. And that the counting is wanted again when
    /// the one that is going on is over: what it counts may be from before.
    woken: bool,
    recount: bool,
    /// The change that is looked at over the panes.
    peek: Option<Peek>,
    /// What was written about the lines of the changes of a project, to go to the agent in one message.
    review: Option<Review>,
    /// The place a comment is typed in, made the first time it is wanted.
    field: Option<Entity<Field>>,
    scroll_sessions: ScrollHandle,
    scroll_changes: ScrollHandle,
    /// The names the user gave to sessions (by `sessions::name_key`): they are said where the first thing
    /// that was asked would be, and are kept with the layout.
    pub(super) names: BTreeMap<String, String>,
    /// The name that is being typed.
    naming: Option<Naming>,
    /// What the agents used lately, in the projects that are worked in: read now and then.
    spend: Option<Spent>,
    spending: Option<Task<()>>,
    /// The foot of the sessions is open: the days, and the projects.
    spend_open: bool,
    /// The limits of the agents are being read (see `limits`).
    limiting: Option<Task<()>>,
    /// The list of the changes is folded to its header line (the button there, "Collapse all").
    changes_folded: bool,
}

/// What the agents used lately, and when that was read.
struct Spent {
    spend: sessions::Spend,
    at: Instant,
    /// Why what another computer's agents used is not told, when it is not: that Cursio over there is
    /// older than this one, and does not know the question.
    trouble: Option<String>,
}

/// What is being given a name in the sessions' panel.
#[derive(Clone, Debug, PartialEq, Eq)]
enum NameFor {
    /// A session that is over, by `sessions::name_key`.
    Session(String),
    /// The tab (by its id) that an agent at work is in: it is what the tab is called.
    Tab(u64),
}

/// The name that is being typed, and what it is for.
struct Naming {
    target: NameFor,
    field: Entity<Field>,
}

impl Card {
    /// The panels' views as the layout that was kept left them.
    pub(super) fn saved(saved: Option<&str>, names: BTreeMap<String, String>) -> Card {
        Card { view: View::from_saved(saved), names, ..Card::default() }
    }

    /// Nothing is looked at.
    pub(super) fn put_away(&mut self) {
        self.peek = None;
    }

    /// The files were seen to change.
    pub(super) fn woke(&mut self) {
        self.woken = true;
    }

    fn peeking(&self) -> bool {
        self.peek.is_some()
    }

    /// The place a comment is typed in, when it is made.
    pub(super) fn field(&self) -> Option<&Entity<Field>> {
        self.field.as_ref()
    }

    /// The place a name is typed in, while one is.
    pub(super) fn naming_field_here(&self) -> Option<Entity<Field>> {
        self.naming.as_ref().map(|naming| naming.field.clone())
    }

    /// The place a comment is typed in, when the keyboard is in it.
    pub(super) fn comment_field_here(&self, window: &Window, cx: &gpui_kit::App) -> Option<Entity<Field>> {
        self.field.clone().filter(|field| field.read(cx).focus.is_focused(window))
    }
}

struct Earlier {
    root: PathBuf,
    list: Vec<sessions::Past>,
    /// Why they could not be read, when they could not.
    trouble: Option<String>,
    at: Instant,
    /// What each of them used and how it ended (by the id of the session), as far as the files
    /// have been read: they come a little after the list, which does not wait for them.
    digests: HashMap<String, sessions::Digest>,
}

/// What the agents said they had in a project, as far as it is known.
struct Heard {
    root: PathBuf,
    /// The project as an agent may say where it was: as it is written, and as the system tells it.
    roots: Vec<PathBuf>,
    /// The agents it was read for.
    of: Vec<String>,
    caches: Vec<asked::Cache>,
    at: Instant,
}

/// What another computer said of the agents that it can be asked about, and when.
struct There {
    askers: Vec<asked::Asker>,
    /// Why it could not say, in words for the sessions' panel: it was not reached, or its Cursio is older and does not know the
    /// question (`older`), which is said once, in a line.
    said: Option<String>,
    older: bool,
    at: Instant,
}

impl There {
    /// What is known of a computer once it has answered the question of which agents it can be asked about, or has not
    /// (`told`): `known` is what was known before, which stays when it could not be asked again. A Cursio that does not
    /// know the question says so, once, for all its agents (`older`), and has none to ask.
    fn of(told: Result<Vec<asked::AskerTold>, String>, known: Vec<asked::Asker>, host: &str, at: Instant) -> There {
        match told {
            Ok(told) => There { askers: asked::askers_told(&told), said: None, older: false, at },
            Err(why) if far::is_older(&why) => {
                let said = format!("Cursio on {host} is older than this one: update it there (Settings, Computers) to see the sessions of its other agents.");
                There { askers: Vec::new(), said: Some(said), older: true, at }
            }
            Err(why) => There { askers: known, said: Some(far::explained(&why, host)), older: false, at },
        }
    }

    /// Whether it is time to ask again, `elapsed` after it said: a computer that said is asked again in ten minutes, one
    /// that could not be reached in one (a wait, and not a try every second), and an older Cursio in ten (it may be
    /// updated by then).
    fn stale_after(&self, elapsed: Duration) -> bool {
        let believed = if self.said.is_some() && !self.older { THERE_RETRY } else { THERE_FOR };
        elapsed >= believed
    }

    fn stale(&self) -> bool {
        self.stale_after(self.at.elapsed())
    }
}

/// An agent that is being asked which sessions it has in a project.
struct Asking {
    name: String,
    root: PathBuf,
    _task: Task<()>,
}

/// A row of the Earlier list: a session that a file tells of, or one that its agent said it had.
enum Seen {
    File(sessions::Past),
    Said(asked::Said),
}

impl Seen {
    fn when(&self) -> Option<SystemTime> {
        match self {
            Seen::File(past) => Some(past.at),
            Seen::Said(said) => said.when(),
        }
    }
}

struct Counted {
    root: PathBuf,
    /// The changes that were counted: when the list is another, they are counted again.
    of: Vec<crate::disk::Change>,
    /// How each of them stood, by its path.
    marks: HashMap<String, files::Mark>,
    counts: HashMap<String, diff::Count>,
    at: Instant,
}

impl Counted {
    fn new(root: PathBuf, of: Vec<crate::disk::Change>, counts: HashMap<String, diff::Count>) -> Counted {
        let marks = of.iter().map(|change| (change.path.clone(), change.mark)).collect();
        Counted { root, of, marks, counts, at: Instant::now() }
    }

    /// The count of a change, when what was counted was this file as it stands now: the same path, in the same state.
    /// A change that is new, or that git says another thing of, has none until it has been counted, and the others keep
    /// theirs meanwhile: the list does not go blank each time it moves.
    fn count_of(&self, change: &crate::disk::Change) -> Option<&diff::Count> {
        if self.marks.get(&change.path) != Some(&change.mark) {
            return None;
        }
        self.counts.get(&change.path)
    }
}

/// What was written about the lines of the changes of a project.
struct Review {
    root: PathBuf,
    comments: Vec<diff::Comment>,
}

/// A change that is looked at.
struct Peek {
    root: PathBuf,
    /// The file, from the root of the project.
    path: String,
    mark: files::Mark,
    state: Looked,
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
}

#[derive(PartialEq)]
enum Looked {
    Reading,
    Shown(diff::Diff),
    /// There is nothing to show, and why.
    Said(String),
}

/// What is said of a file that git no longer finds different, and of a new file with nothing in it: no line of
/// either is in a change.
const NO_CHANGE: &str = "It does not differ from the last commit any more.";
const EMPTY_FILE: &str = "The file is empty.";

impl Card {
    /// The comments of the file that is looked at, and the one that is being written, go with their lines (see
    /// `diff::follow`). Called whenever its change was read: the first time too, as a comment may be from an
    /// earlier look at the file, and its lines may have moved since.
    fn follow_comments(&mut self) {
        let Some(peek) = self.peek.as_mut() else { return };
        let nothing = diff::Diff::default();
        let shown = match &peek.state {
            Looked::Shown(shown) => shown,
            Looked::Said(said) if said == NO_CHANGE || said == EMPTY_FILE => &nothing,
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
            Target::Agent => "Send to agent",
            Target::Line => "Put on the line",
            Target::Nowhere => "Not here",
        }
    }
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
            if all.is_empty() { Looked::Said(EMPTY_FILE.to_string()) } else { Looked::Shown(all) }
        }
        Seen::Diff { text } => {
            let parsed = diff::parse(&text);
            if parsed.binary {
                Looked::Said("It is not text: git says only that it differs.".to_string())
            } else if parsed.is_empty() {
                Looked::Said(NO_CHANGE.to_string())
            } else {
                Looked::Shown(parsed)
            }
        }
        Seen::Said { text } => Looked::Said(text),
    }
}

/// Reads what changed in a file where the project is: here, or on the computer
/// that `far` is the way to.
fn look_in(far: Option<&Arc<Far>>, root: &Path, path: &str, mark: files::Mark) -> Looked {
    let Some(far) = far else { return look(root, path, mark) };
    match far.ask(Question::Look { root: far::text_of(root), path: path.to_string(), mark }) {
        Ok(told) => match told.seen {
            Some(seen) => looked_of(seen),
            None => Looked::Said(format!("{} did not say.", far.host())),
        },
        Err(why) => Looked::Said(far::explained(&why, far.host())),
    }
}

/// How many lines the changes put in and took out, where the project is.
fn count_in(far: Option<&Arc<Far>>, root: &Path, changes: &[crate::disk::Change]) -> HashMap<String, diff::Count> {
    match far {
        None => crate::disk::counts(root, changes),
        Some(far) => far
            .ask(Question::Counts { root: far::text_of(root) })
            .map(|told| told.counts)
            .unwrap_or_default(),
    }
}

/// What the agents used in the last days in these projects, from the sessions that are over: their files
/// are read (a file that has not changed since it was is not read again), and only those written to in the
/// days that are told of. For a thread that is not the window's.
fn spend_read(roots: &[PathBuf]) -> sessions::Spend {
    let now = SystemTime::now();
    let Some(homes) = sessions::Homes::here() else {
        return sessions::spend(&[], now, 0, SPEND_DAYS);
    };
    // A day more than are told of: where the day ends depends on the clock.
    let window = Duration::from_secs((SPEND_DAYS as u64 + 1) * 86_400);
    let mut rows = Vec::new();
    for root in roots {
        for past in sessions::earlier(root, &homes, SPEND_SESSIONS, now) {
            if now.duration_since(past.at).is_ok_and(|age| age > window) {
                continue;
            }
            let Some(usage) = sessions::digest(&past).and_then(|digest| digest.usage) else { continue };
            rows.push(sessions::Used { product: past.product, root: root.clone(), at: past.at, usage });
        }
    }
    sessions::spend(&rows, now, sessions::utc_offset(now), SPEND_DAYS)
}

/// What the agents used in the last days in these projects, where the projects are: on this computer, or
/// on the one that `far` is the way to. The days are those of this computer's clock, for it is what the
/// user reads the days by: the other computer tells how long ago each session was at work.
fn spend_in(far: Option<&Arc<Far>>, roots: &[PathBuf]) -> Result<sessions::Spend, String> {
    match far {
        None => Ok(spend_read(roots)),
        Some(far) => {
            let told = far
                .ask(Question::Used {
                    roots: roots.iter().map(|root| far::text_of(root)).collect(),
                    most: SPEND_SESSIONS,
                    // A day more than are told of: where the day ends depends on the clock.
                    days: SPEND_DAYS as u32 + 1,
                })
                .map_err(|why| far::explained(&why, far.host()))?;
            let now = SystemTime::now();
            let rows: Vec<sessions::Used> = told.used.iter().filter_map(|row| row.used(now)).collect();
            Ok(sessions::spend(&rows, now, sessions::utc_offset(now), SPEND_DAYS))
        }
    }
}

/// The sessions of a project that are over, where the project is: on this
/// computer, or on the one that `far` is the way to (and why not, when not).
fn earlier_in(far: Option<&Arc<Far>>, root: &Path) -> Result<Vec<sessions::Past>, String> {
    match far {
        None => Ok(match sessions::Homes::here() {
            Some(homes) => sessions::earlier(root, &homes, MOST_EARLIER, SystemTime::now()),
            None => Vec::new(),
        }),
        Some(far) => {
            let told = far
                .ask(Question::Earlier { root: far::text_of(root), most: MOST_EARLIER })
                .map_err(|why| far::explained(&why, far.host()))?;
            let now = SystemTime::now();
            Ok(told.earlier.iter().map(|session| session.past(now)).collect())
        }
    }
}

/// `9s`, `3m`, `2h`: how long, in two letters.
fn short(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs}s"),
        60..3600 => format!("{}m", secs / 60),
        _ => format!("{}h", secs / 3600),
    }
}

/// The plus and the minus of a count of lines, each in its colour, as one
/// small text.
fn counts_text(count: Option<&diff::Count>, theme: Theme) -> Option<gpui_kit::Div> {
    let count = count?;
    let mut line = div().flex_none().flex().items_center().gap(px(5.0)).text_size(px(11.0));
    if count.binary {
        return Some(line.text_color(theme.text_faint).child("binary"));
    }
    if count.added > 0 {
        line = line.child(div().text_color(theme.ok).child(format!("+{}", diff::thousands(count.added))));
    }
    if count.removed > 0 {
        line = line.child(div().text_color(theme.danger).child(format!("\u{2212}{}", diff::thousands(count.removed))));
    }
    if count.added + count.removed > 0 {
        line = line.child(
            div().flex().items_center().gap(px(1.0)).children(diff_cells(count.added, count.removed).into_iter().map(|cell| {
                div().w(px(4.0)).h(px(9.0)).rounded(px(1.0)).bg(match cell {
                    Cell::Added => theme.ok,
                    Cell::Removed => theme.danger,
                    Cell::Plain => theme.text_faint.opacity(0.28),
                })
            })),
        );
    }
    Some(line)
}

/// A cell of the little bar that shows how a change divides into lines put in and lines taken out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cell {
    Added,
    Removed,
    Plain,
}

/// The five cells of that bar, as the divisions of a pull request are drawn: each side has as many as its share of the lines
/// comes to (rounded), a side that has any lines has at least one, and what no side has is plain.
fn diff_cells(added: usize, removed: usize) -> [Cell; 5] {
    let total = added + removed;
    let mut cells = [Cell::Plain; 5];
    if total == 0 {
        return cells;
    }
    let share = |part: usize| (part as f64 / total as f64 * 5.0).round() as usize;
    let mut green = if added > 0 { share(added).max(1) } else { 0 };
    let mut red = if removed > 0 { share(removed).max(1) } else { 0 };
    // The shares are rounded, so they can come to more than there are cells: the greater side gives way.
    while green + red > 5 {
        if green >= red {
            green -= 1;
        } else {
            red -= 1;
        }
    }
    for (ix, cell) in cells.iter_mut().enumerate() {
        *cell = if ix < green {
            Cell::Added
        } else if ix < green + red {
            Cell::Removed
        } else {
            Cell::Plain
        };
    }
    cells
}

/// A path cut to at most `most` letters from its middle: where the folders of it are what tells which it is, its start (which part
/// of the project) and its end (which folder) both stay, and what is between is said with a mark. `src/workspace/rail/panels/` in
/// 18 letters is `src/\u{2026}/rail/panels/`; one name too long for that has its own middle cut.
fn middle(path: &str, most: usize) -> String {
    let most = most.max(1);
    if path.chars().count() <= most {
        return path.to_string();
    }
    let parts: Vec<&str> = path.split_inclusive('/').collect();
    if parts.len() > 2 {
        for keep in (1..parts.len() - 1).rev() {
            let text = format!("{}\u{2026}/{}", parts[0], parts[parts.len() - keep..].concat());
            if text.chars().count() <= most {
                return text;
            }
        }
    }
    let chars: Vec<char> = path.chars().collect();
    let keep = most - 1;
    let (start, end) = (keep.div_ceil(2), keep / 2);
    format!("{}\u{2026}{}", chars[..start].iter().collect::<String>(), chars[chars.len() - end..].iter().collect::<String>())
}

/// How high the words over a group of rows are: as the sidebar's headings are.
const GROUP: f32 = 28.0;

/// The words over a group of rows: small and quiet, level with the marks of the rows under them.
fn heading(text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    heading_with(None, text, theme)
}

/// The same with a dot before the words that says the group is live: it is lit while something is going on in it. It
/// does not breathe: a window that is idle stays idle.
fn heading_live(text: &'static str, live: bool, theme: Theme) -> gpui_kit::Div {
    heading_with(Some(widgets::dot(if live { theme.accent } else { theme.text_faint.opacity(0.4) }, 6.0)), text, theme)
}

fn heading_with(lead: Option<gpui_kit::Div>, text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    div()
        .flex_none()
        .h(px(GROUP))
        .pt(px(8.0))
        .px(px(11.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(11.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(theme.text_faint)
        .children(lead)
        .child(text.into())
}

/// A line that says something that is not a row: a trouble, a note.
fn said(text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    div().flex_none().px(px(11.0)).py(px(5.0)).text_size(px(11.5)).text_color(theme.text_faint).child(text.into())
}

/// What a group says when there is nothing in it: a quiet picture and one line (`controls::state_block`).
fn quiet(icon: &'static str, text: impl Into<SharedString>, theme: Theme) -> StateBlock {
    state_block(Phase::Empty, Room::Panel, text, &theme).icon(icon)
}

/// What the Changes list says when there is nothing in it: that nothing has changed, or, in a folder that is in no git
/// repository, that there is no git to say what has changed, and what to do about it.
fn nothing_changed(in_repository: bool) -> (&'static str, Option<&'static str>) {
    if in_repository {
        ("Nothing has changed since the last commit", None)
    } else {
        ("This folder is not in a git repository", Some("Run git init in it to follow its changes."))
    }
}

/// A row that stands for the ones that are not listed: the three dots where a mark would be, and how many there are.
fn fold_row(text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    div()
        .w_full()
        .flex_none()
        .h(px(32.0))
        .pl(px(10.0))
        .pr(px(6.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(div().size(px(22.0)).flex_none().flex().items_center().justify_center().child(glyph(assets::MORE, 14.0, theme.text_faint)))
        .child(div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_faint).child(text.into()))
}

/// Which heading of the Earlier list a session is under, by the day it was last at work on the clock of the one who looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Day {
    Today,
    Yesterday,
    ThisWeek,
    Older,
}

impl Day {
    fn label(self) -> &'static str {
        match self {
            Day::Today => "Today",
            Day::Yesterday => "Yesterday",
            Day::ThisWeek => "Earlier this week",
            Day::Older => "Older",
        }
    }

    /// The group of what happened at `then`, as `now` sees it: by calendar days of a clock `offset` seconds ahead of UTC,
    /// so that what was done at one in the night is yesterday's for the one who sits up, and not a day and a half old.
    /// What is in the future (two clocks that differ) is today's; two to six days back is this week's; the rest is older.
    fn of(now: SystemTime, then: SystemTime, offset: i64) -> Day {
        let day = |at: SystemTime| {
            let secs = at.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
            (secs + offset).div_euclid(86_400)
        };
        match day(now) - day(then) {
            ..=0 => Day::Today,
            1 => Day::Yesterday,
            2..=6 => Day::ThisWeek,
            _ => Day::Older,
        }
    }
}

/// A thin bar that is `fill` (of 0 to 1) full: in the colour of a window that is nearly used up, from 80 and from 95 percent.
fn limit_bar(fill: f32, percent: u32, theme: Theme) -> gpui_kit::Div {
    const WIDTH: f32 = 44.0;
    let colour = if percent >= 95 {
        theme.danger
    } else if percent >= 80 {
        theme.warn
    } else {
        theme.text_dim
    };
    div()
        .flex_none()
        .w(px(WIDTH))
        .h(px(4.0))
        .rounded(px(2.0))
        .bg(theme.text_faint.opacity(0.25))
        .child(div().h_full().w(px(WIDTH * fill.clamp(0.0, 1.0))).rounded(px(2.0)).bg(colour))
}

/// A line of the limits of one agent: its mark, the 5 hours and the week each with a bar and what is used (and a dot
/// where it is going faster than its time), and then when it resets: dim, and how old it is, when it was told a while ago.
fn limits_row(ix: usize, name: &'static str, said: &limits::Said, theme: Theme) -> gpui_kit::AnyElement {
    let face = match crate::mark::auto_logo(name) {
        Some(path) => widgets::Face::Logo(path),
        None => widgets::Face::Initials(rail::monogram(name)),
    };
    let window = |label: &'static str, part: &Option<limits::Part>| {
        part.as_ref().map(|part| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(div().text_color(theme.text_faint).child(label))
                .child(limit_bar(part.fill, part.percent, theme))
                .child(div().text_color(theme.text_dim).child(SharedString::from(format!("{}%", part.percent))))
                .when(part.pace == limits::Pace::Over, |this| this.child(div().flex_none().size(px(5.0)).rounded_full().bg(theme.warn)))
        })
    };
    let at = said.old.clone().or_else(|| said.resets.as_ref().map(|at| format!("resets {at}")));
    let line = div()
        .id(("card-limits", ix))
        .w_full()
        .h(px(18.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(11.0))
        .when(said.old.is_some(), |this| this.opacity(0.6))
        .tooltip(widgets::tip_with(format!("{name}: limits"), said.text(), theme))
        .child(widgets::disc(14.0, crate::mark::auto_rgb(name), face, None, theme))
        .children(window("5h", &said.five))
        .children(window("week", &said.week))
        .child(div().flex_1().min_w_0().truncate().text_color(theme.text_faint).child(SharedString::from(at.unwrap_or_default())));
    probe::named(line, move || format!("card-limits-{}", probe::slug(name, || "agent".to_string()))).into_any_element()
}

/// A row of a panel that is clicked.
fn row(id: impl Into<ElementId>, theme: Theme) -> Stateful<gpui_kit::Div> {
    // As a row of the sidebar is: 10 points of corner, a hairline that is clear until the row is picked, and the same
    // fills when it is pointed at and pressed.
    div()
        .id(id)
        .w_full()
        .flex_none()
        .min_h(px(46.0))
        .pl(px(10.0))
        .pr(px(6.0))
        .py(px(5.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover))
        .active(|style| style.bg(theme.pill_active))
}

/// What the tooltip of an earlier session says: the whole of its title (or of the name it was given), and under it what there
/// is more to tell: what was asked first when it has a name, how it ended, what it used, and always what a click does.
fn earlier_tip(title: &str, first: &str, named: bool, recap: Option<&str>, used: Option<sessions::Usage>) -> (String, String) {
    let sentence = |text: &str| {
        let text = text.trim();
        if text.ends_with(['.', '!', '?', '\u{2026}']) { text.to_string() } else { format!("{text}.") }
    };
    let mut told = Vec::new();
    if named {
        told.push(format!("First asked: {}", sentence(first)));
    }
    if let Some(recap) = recap.filter(|recap| !recap.trim().is_empty()) {
        told.push(format!("It ended: {}", sentence(recap)));
    }
    if let Some(usage) = used {
        told.push(format!(
            "Used {} tokens ({} written, {} read for the first time){}.",
            sessions::tokens_said(usage.total()),
            sessions::tokens_said(usage.out),
            sessions::tokens_said(usage.fresh),
            if usage.cached > 0 { format!(", and read {} more from its cache", sessions::tokens_said(usage.cached)) } else { String::new() },
        ));
    }
    told.push("Resume it: a new tab in its folder, where the agent carries on from it".to_string());
    (title.to_string(), told.join(" "))
}

/// A row that is the one in front: the soft fill with the hairline that the sidebar gives the tab that is in front.
fn picked_row(row: Stateful<gpui_kit::Div>, theme: Theme) -> Stateful<gpui_kit::Div> {
    row.bg(theme.pill_active).border_color(theme.card_border)
}

/// A small button with a picture and a word, in the line of a row: what a row can be asked to do besides its click.
fn small_action(id: impl Into<ElementId>, icon: &'static str, label: &'static str, theme: Theme) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .h(px(20.0))
        .px(px(7.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .bg(theme.chip)
        .text_size(px(11.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(theme.text_dim)
        .hover(|style| style.bg(theme.pill_active).text_color(theme.text))
        .child(glyph(icon, controls::ICON_SMALL, theme.text_dim))
        .child(label)
}

/// The pencil at the end of a row, which is there while the row is pointed at: it is for naming.
fn pencil(id: impl Into<ElementId>, group: SharedString, theme: Theme) -> widgets::RoundButton {
    // Not hidden, only clear of nothing: it is still a thing that is drawn, and is where a click on it lands.
    // It lies over the end of the first line, so that it takes no room from the words while it is not wanted.
    round_button(id, assets::PENCIL, theme, 22.0)
        .absolute()
        .top(px(4.0))
        .right(px(6.0))
        .bg(theme.chip)
        .opacity(0.0)
        .group_hover(group, |style| style.opacity(1.0))
}

/// Two lines in a row: what it is, and a word more.
fn two_lines(top: String, below: String, theme: Theme) -> gpui_kit::Div {
    two_lines_and(top, below, None, theme)
}

/// Two lines in a row; the second gives way to the row's buttons while the group that is named is pointed at.
fn two_lines_and(top: String, below: String, hidden_on: Option<SharedString>, theme: Theme) -> gpui_kit::Div {
    two_lines_with(top_line(top, theme).into_any_element(), below, hidden_on, theme)
}

/// What is said on the first line of a row: one line, 13 points, medium, as the title of a tab is.
fn top_line(text: String, theme: Theme) -> gpui_kit::Div {
    div()
        .truncate()
        .text_size(px(13.0))
        .line_height(px(18.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(theme.text)
        .child(SharedString::from(text))
}

/// The same with the first line as the caller made it: a name that is being typed is there.
fn two_lines_with(top: gpui_kit::AnyElement, below: String, hidden_on: Option<SharedString>, theme: Theme) -> gpui_kit::Div {
    // The second line is what a row says about itself; where a row has buttons for when it is pointed at, they take its place.
    div().flex_1().min_w_0().flex().flex_col().child(top).child(
        div().h(px(18.0)).flex().items_center().child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(11.5))
                .text_color(theme.text_dim)
                .when_some(hidden_on, |this, group| this.group_hover(group, |style| style.opacity(0.0)))
                .child(SharedString::from(below)),
        ),
    )
}

/// A small button with words in it: the one that does the thing, or the one that does not.
fn small_button(id: &'static str, label: impl Into<SharedString>, primary: bool, theme: Theme) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .h(px(22.0))
        .px(px(9.0))
        .flex_none()
        .flex()
        .items_center()
        .rounded_full()
        .cursor_pointer()
        .text_size(px(11.5))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .when(primary, |button| {
            button.bg(theme.accent.opacity(0.14)).text_color(theme.accent).hover(|style| style.bg(theme.accent.opacity(0.26))).active(|style| style.bg(theme.accent.opacity(0.4)))
        })
        .when(!primary, |button| button.text_color(theme.text_dim).hover(|style| style.bg(theme.pill_hover)).active(|style| style.bg(theme.pill_active)))
        .child(label.into())
}

impl Workspace {
    // ---- which view --------------------------------------------------------

    /// A panel is shown, and shows this: the sessions in the panel at the left, the files or the changes in the one at the
    /// right. Whichever it is, the panel at the other side is left as it was, open or shut: this is how the palette, the
    /// keys, a notification or a review comment reach a view, and none of them has a reason to put the other one away.
    pub(super) fn card_open(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        let side = if view == View::Sessions { files_panel::Side::Left } else { files_panel::Side::Right };
        let opened = match side {
            files_panel::Side::Left => !std::mem::replace(&mut self.files.sessions.open, true),
            files_panel::Side::Right => !std::mem::replace(&mut self.files.open, true),
        };
        if view == View::Sessions {
            // What is seen first is what is there now.
            if opened {
                self.files.card.earlier = None;
                self.files.card.heard = None;
            }
            self.card_follow(cx);
        } else {
            self.card_show(view, window, cx);
        }
        if opened {
            self.touch(cx);
            self.say_if_no_room(side, window, cx);
        }
        cx.notify();
    }

    /// The panel at the right shows this (the files or the changes) from now on.
    fn card_show(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.view != view {
            self.files.card.view = view;
            // Where a file is looked for is only there among the files.
            if view != View::Files
                && self.files.search.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window))
            {
                self.focus_current(window, cx);
            }
            // What is seen first is what is there now.
            if view == View::Changes {
                self.files.card.counted = None;
            }
            self.touch(cx);
        }
        self.card_follow(cx);
        cx.notify();
    }

    /// Keeps what the panels show up to date: the sessions that are over are
    /// read again now and then, and the changes are counted when they are
    /// other than they were. Called with every frame, and every little while,
    /// and it does something only when something is different.
    pub(super) fn card_follow(&mut self, cx: &mut Context<Self>) {
        let root = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf());
        // What is looked at is a change in the project that is shown.
        if self.files.card.peek.as_ref().is_some_and(|peek| Some(&peek.root) != root.as_ref()) {
            self.files.card.peek = None;
        }
        self.files.card.resumed.retain(|(_, pane)| self.panes.contains_key(pane));
        self.card_refresh_peek(false, cx);
        let Some(root) = root else { return };
        // What is on another computer is asked of it, when it can be.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        if self.files.sessions.open {
            self.card_read_earlier(&root, cx);
            self.card_hear_agents(&root, cx);
            self.card_read_spend(&root, cx);
            self.card_read_limits(cx);
        }
        if self.files.open && self.files.card.view == View::Changes {
            self.card_count_changes(&root, false, cx);
        }
    }

    /// The button of a trouble in reading the earlier sessions: read them again now, not when they are due.
    pub(super) fn card_again(&mut self, cx: &mut Context<Self>) {
        self.files.card.earlier = None;
        self.card_follow(cx);
        cx.notify();
    }

    /// Git has said what has changed, after the files were seen to change (see `card_woken`): the change that is looked
    /// at is read again, whatever the time since it was, and so are the lines of the list when it is what is shown. A
    /// file that was written in does not change the list, only its lines.
    pub(super) fn card_catch_up(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.files.card.woken) {
            return;
        }
        self.card_refresh_peek(true, cx);
        let root = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf());
        if let Some(root) = root
            && self.files.open
            && self.files.card.view == View::Changes
            && !(self.machine.is_some() && self.far.is_none())
        {
            self.card_count_changes(&root, true, cx);
        }
    }

    // ---- sessions ----------------------------------------------------------

    /// Has what the agents used lately read, out of the way of the window, now and then: the files of this
    /// computer's agents, or what another computer says of the files it has.
    fn card_read_spend(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.files.card.spending.is_some() || (self.machine.is_some() && self.far.is_none()) {
            return;
        }
        if self.files.card.spend.as_ref().is_some_and(|spent| spent.at.elapsed() < SPEND_FOR) {
            return;
        }
        let mut roots: Vec<PathBuf> = self.projects.recents.list().iter().take(SPEND_PROJECTS).cloned().collect();
        if !roots.iter().any(|known| known == root) {
            roots.push(root.to_path_buf());
        }
        let far = self.far.clone();
        self.files.card.spending = Some(cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { spend_in(far.as_ref(), &roots) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.spending = None;
                let (spend, trouble) = match read {
                    Ok(spend) => (spend, None),
                    // A Cursio over there that is older does not know the question, and that is said. Any
                    // other trouble (it is not reached) is told by the sessions, which ask it as well; what
                    // was known stays.
                    Err(why) if why.contains("older than this one") => (sessions::Spend::default(), Some(why)),
                    Err(_) => match this.files.card.spend.take() {
                        Some(known) => (known.spend, known.trouble),
                        None => (sessions::Spend::default(), None),
                    },
                };
                let changed = this.files.card.spend.as_ref().map(|spent| (&spent.spend, &spent.trouble)) != Some((&spend, &trouble));
                this.files.card.spend = Some(Spent { spend, at: Instant::now(), trouble });
                if changed {
                    cx.notify();
                }
            });
        }));
    }

    /// Has the limits of the agents read, out of the way of the window: not more than once a minute, whichever of the
    /// card and the rail asks, and not while Cursio is not the app in front (see `limits::wanted`).
    fn card_read_limits(&mut self, cx: &mut Context<Self>) {
        if self.files.card.limiting.is_some() || self.machine.is_some() || !limits::wanted() {
            return;
        }
        self.files.card.limiting = Some(cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async { limits::poll() }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.limiting = None;
                if found.is_some() {
                    cx.notify();
                }
            });
        }));
    }

    fn card_read_earlier(&mut self, root: &Path, cx: &mut Context<Self>) {
        let fresh = self
            .files
            .card
            .earlier
            .as_ref()
            .is_some_and(|earlier| earlier.root == root && earlier.at.elapsed() < EARLIER_FOR);
        if fresh || self.files.card.reading.is_some() {
            return;
        }
        let root = root.to_path_buf();
        let far = self.far.clone();
        self.files.card.reading = Some(cx.spawn(async move |this, cx| {
            let asked = root.clone();
            let read = cx.background_executor().spawn(async move { earlier_in(far.as_ref(), &asked) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.reading = None;
                let (list, trouble) = match read {
                    Ok(list) => (list, None),
                    Err(why) => (Vec::new(), Some(why)),
                };
                // Another computer's clock is not ours: what was told is how long ago, so a
                // session is the same one when it is the same to the minute.
                let key = |list: &[sessions::Past]| -> Vec<(String, String, PathBuf, u64)> {
                    list.iter()
                        .map(|past| {
                            let at = past.at.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs() / 60;
                            (past.id.clone(), past.title.clone(), past.cwd.clone(), at)
                        })
                        .collect()
                };
                let same = this.files.card.earlier.as_ref().is_some_and(|earlier| {
                    earlier.root == root && earlier.trouble == trouble && key(&earlier.list) == key(&list)
                });
                // What was read of their files stays while the list is read again.
                let digests = this
                    .files
                    .card
                    .earlier
                    .as_ref()
                    .filter(|earlier| earlier.root == root)
                    .map(|earlier| earlier.digests.clone())
                    .unwrap_or_default();
                this.files.card.earlier = Some(Earlier { root, list, trouble, at: Instant::now(), digests });
                if !same {
                    cx.notify();
                }
                this.card_read_digests(cx);
            });
        }));
    }

    /// The agents that are asked which sessions they have in the project: those of the chat list that are on this computer,
    /// or, for a project that is on another one, those that it said it can ask (none until it has said).
    fn card_askers(&self) -> Vec<asked::Asker> {
        if self.machine.is_none() {
            return asked::askers(&self.candidates, &self.found);
        }
        self.files.card.there.as_ref().map(|there| there.askers.clone()).unwrap_or_default()
    }

    /// Whether it is known which agents the computer that the project is on can be asked about. When it is not, or not
    /// lately, it is asked (out of the way of the window, and one asking at a time), and the agents are looked at as soon
    /// as it has said; a computer that cannot be reached, or whose Cursio is older and does not know the question, is
    /// not asked again for a while, and says so in one line.
    fn card_know_askers(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(far) = self.far.clone() else { return false };
        if self.files.card.there.as_ref().is_some_and(|there| !there.stale()) {
            return true;
        }
        if self.files.card.rostering.is_some() {
            return self.files.card.there.is_some();
        }
        let host = far.host().to_string();
        self.files.card.rostering = Some(cx.spawn(async move |this, cx| {
            let told = cx.background_executor().spawn(async move { far.ask(Question::Askers) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.rostering = None;
                // What was known stays when it could not be asked again.
                let known = this.files.card.there.take().map(|there| there.askers).unwrap_or_default();
                this.files.card.there = Some(There::of(told.map(|told| told.askers), known, &host, Instant::now()));
                cx.notify();
                // Only what is shown is looked at: nothing is asked for a panel that is closed.
                if this.files.sessions.open {
                    let shown = this.files.tree.as_ref().map(|tree| tree.root().to_path_buf());
                    if let Some(root) = shown {
                        this.card_hear_agents(&root, cx);
                    }
                }
            });
        }));
        self.files.card.there.is_some()
    }

    /// Has what the agents said they had read, out of the way of the window: what was kept of their answers, so that it is
    /// shown at once, and then the agents that are due are asked: here, or over the connection to the computer that the
    /// project is on, whose agents they are.
    fn card_hear_agents(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.files.card.hearing.is_some() {
            return;
        }
        if self.machine.is_some() && !self.card_know_askers(cx) {
            return;
        }
        let askers = self.card_askers();
        let machine = self.machine.clone();
        let of: Vec<String> = askers.iter().map(|asker| asker.name.clone()).collect();
        let fresh = self
            .files
            .card
            .heard
            .as_ref()
            .is_some_and(|heard| heard.root == root && heard.of == of && heard.at.elapsed() < HEARD_FOR);
        if fresh {
            return;
        }
        let root = root.to_path_buf();
        self.files.card.hearing = Some(cx.spawn(async move |this, cx| {
            let asked_of = root.clone();
            let (roots, caches) = cx
                .background_executor()
                .spawn(async move {
                    let dir = crate::config::data_dir();
                    let mut roots = vec![asked_of.clone()];
                    // (Over there a link is for the computer there to say: it tells the folder as it was asked about.)
                    if machine.is_none()
                        && let Ok(real) = asked_of.canonicalize()
                        && real != asked_of
                    {
                        roots.push(real);
                    }
                    let caches: Vec<asked::Cache> = askers
                        .iter()
                        .filter_map(|asker| asked::load(&dir, machine.as_deref(), &asker.name, &asked_of))
                        .collect();
                    (roots, caches)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.hearing = None;
                let same = this
                    .files
                    .card
                    .heard
                    .as_ref()
                    .is_some_and(|heard| heard.root == root && heard.of == of && heard.caches == caches);
                this.files.card.heard = Some(Heard { root: root.clone(), roots, of, caches, at: Instant::now() });
                if !same {
                    cx.notify();
                }
                this.card_ask_due(&root, cx);
            });
        }));
    }

    /// Asks the agents that are due, in the background: each at most once in ten minutes for a project (what was kept of
    /// the last answer says, for the runs before this one, and what was tried in this run, for it was no answer). The
    /// ones that a package runner would fetch are not asked by themselves: a click does that.
    fn card_ask_due(&mut self, root: &Path, cx: &mut Context<Self>) {
        let now = asked::unix_now();
        // What was kept is what says who is due: it is not known for a project that is not the one that was read.
        if self.files.card.heard.as_ref().is_none_or(|heard| heard.root != root) {
            return;
        }
        for asker in self.card_askers().into_iter().filter(|asker| !asker.on_click) {
            // A few at a time: each is a program, and a thread of the window that waits for it. The next one is asked
            // when one has answered.
            if self.files.card.asking.len() >= asked::AT_ONCE {
                break;
            }
            let tried =
                self.files.card.tried.get(&(asker.name.clone(), root.to_path_buf())).is_some_and(|at| at.elapsed() < asked::EVERY);
            let busy = self.files.card.asking.iter().any(|asking| asking.name == asker.name && asking.root == root);
            let kept = self
                .files
                .card
                .heard
                .as_ref()
                .filter(|heard| heard.root == root)
                .and_then(|heard| heard.caches.iter().find(|cache| cache.agent == asker.name));
            if tried || busy || !asked::due(kept, now) {
                continue;
            }
            self.card_ask(asker, root, asked::WITHIN_AUTO, cx);
        }
    }

    /// Starts asking an agent which sessions it has in the project: `cursio acp --list` runs it, and ends it when it
    /// has taken `within`. What it says is kept on disk and shown; why it could not is said in a quiet line. For a project
    /// that is on another computer the question goes there, to its Cursio, which runs the agent that it knows by this name.
    fn card_ask(&mut self, asker: asked::Asker, root: &Path, within: Duration, cx: &mut Context<Self>) {
        let exe = std::env::current_exe().ok();
        let (machine, far) = (self.machine.clone(), self.far.clone());
        if (machine.is_some() && far.is_none()) || (machine.is_none() && exe.is_none()) {
            return;
        }
        let (name, root) = (asker.name.clone(), root.to_path_buf());
        self.files.card.tried.insert((name.clone(), root.clone()), Instant::now());
        self.files.card.unsaid.remove(&(name.clone(), root.clone()));
        let (done_name, done_root) = (name.clone(), root.clone());
        let task = cx.spawn(async move |this, cx| {
            let asked_of = done_root.clone();
            let answered = cx
                .background_executor()
                .spawn(async move {
                    let dir = crate::config::data_dir();
                    match (machine, far, exe) {
                        (Some(machine), Some(far), _) => asked::refresh_far(&dir, &machine, &far, &asked_of, &asker, within),
                        (_, _, Some(exe)) => {
                            let command = asked::command_for(&exe, &asked_of, &asker.argv);
                            asked::refresh(&dir, command, &asked_of, &asker, within)
                        }
                        _ => Err("it cannot be asked from here".to_string()),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.asking.retain(|asking| !(asking.name == done_name && asking.root == done_root));
                match answered {
                    Ok(cache) => {
                        // Another project is shown by now: what was kept is read when this one is shown again.
                        if let Some(heard) = this.files.card.heard.as_mut().filter(|heard| heard.root == done_root) {
                            heard.caches.retain(|kept| kept.agent != cache.agent);
                            heard.caches.push(cache);
                        }
                    }
                    Err(why) => {
                        this.files.card.unsaid.insert((done_name, done_root.clone()), why);
                    }
                }
                cx.notify();
                let shown = this.files.sessions.open
                    && this.files.tree.as_ref().is_some_and(|tree| tree.root() == done_root);
                if shown {
                    this.card_ask_due(&done_root, cx);
                }
            });
        });
        self.files.card.asking.push(Asking { name, root, _task: task });
        cx.notify();
    }

    /// A click on the row of an agent that is not asked by itself: it is asked now, and the row says so.
    fn ask_by_click(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else { return };
        if self.files.card.asking.iter().any(|asking| asking.name == name && asking.root == root) {
            return;
        }
        let Some(asker) = self.card_askers().into_iter().find(|asker| asker.name == name) else {
            return;
        };
        self.card_ask(asker, &root, asked::WITHIN_CLICK, cx);
    }

    /// Reads the files of the sessions that are listed, out of the way of the window, for what each used
    /// and how it ended. A file that was read and has not changed is not read again.
    fn card_read_digests(&mut self, cx: &mut Context<Self>) {
        if self.files.card.digesting.is_some() {
            return;
        }
        let Some(earlier) = self.files.card.earlier.as_ref() else { return };
        let root = earlier.root.clone();
        let asked: Vec<sessions::Past> = earlier.list.iter().filter(|past| past.file.is_some()).cloned().collect();
        // The files of another computer are read there: it is asked what each session used and how it ended.
        let far = self.far.clone().filter(|_| !earlier.list.is_empty());
        if asked.is_empty() && far.is_none() {
            return;
        }
        self.files.card.digesting = Some(cx.spawn(async move |this, cx| {
            let asked_of = root.clone();
            let read = cx
                .background_executor()
                .spawn(async move {
                    match far {
                        Some(far) => far
                            .ask(Question::Used { roots: vec![far::text_of(&asked_of)], most: MOST_EARLIER, days: 0 })
                            .map(|told| told.used.into_iter().map(|row| (row.id.clone(), row.digest())).collect::<Vec<_>>())
                            // An older Cursio there says what it cannot tell in the foot of the sessions.
                            .unwrap_or_default(),
                        None => asked
                            .into_iter()
                            .filter_map(|past| sessions::digest(&past).map(|digest| (past.id, digest)))
                            .collect::<Vec<_>>(),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.digesting = None;
                let Some(earlier) = this.files.card.earlier.as_mut().filter(|earlier| earlier.root == root) else {
                    return;
                };
                let mut changed = false;
                for (id, digest) in read {
                    if earlier.digests.get(&id) != Some(&digest) {
                        earlier.digests.insert(id, digest);
                        changed = true;
                    }
                }
                if changed {
                    cx.notify();
                }
            });
        }));
    }

    /// Goes back to a session that an agent had: a tab in the folder it was
    /// in, which says to the agent to carry on from it.
    fn resume_session(&mut self, past: &sessions::Past, as_chat: bool, window: &mut Window, cx: &mut Context<Self>) {
        // As a chat: the agent is run by `cursio acp`, which shows what was said in the session as a conversation. The pane is in
        // that session from the start (`pane_resumes`), whatever the agent says of it.
        let Some((command, session)) = past.product.resume_pane(&past.id, as_chat) else { return };
        // Whether a folder over there is there is for its shell to say, in the tab that goes to it.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        if self.machine.is_none() && !past.cwd.is_dir() {
            let shown = projects::shown(&past.cwd, crate::procinfo::home().as_deref());
            cx.emit(WorkspaceEvent::Tell(format!("{shown} is not there any more.")));
            return;
        }
        self.open_tab(Some(past.cwd.clone()), Some(format!("{command}\r")), window, cx);
        if let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.files.card.resumed.push((past.id.clone(), pane));
            self.pane_resumes(pane, &session, cx);
        }
        // A session that has a name goes back to its tab with it.
        if let Some(name) = self.files.card.names.get(&sessions::name_key(past.product, &past.id)).cloned()
            && let Some(tab) = self.tabs.get_mut(self.active)
        {
            tab.name = Some(name);
        }
    }

    /// Goes back to a session that an agent said it had, as a chat with that agent: a tab in the folder it was in, where
    /// `cursio acp` starts the agent and asks it for the session (`session/load`, or `session/resume` where that is all it can).
    fn resume_asked(&mut self, said: &asked::Said, window: &mut Window, cx: &mut Context<Self>) {
        let askers = self.card_askers();
        let Some(command) = askers
            .iter()
            .find(|asker| asker.name == said.agent)
            .and_then(|asker| asked::resume_command(&asker.chat, &said.id))
        else {
            return;
        };
        let cwd = PathBuf::from(&said.cwd);
        // Whether a folder over there is there is for its shell to say, in the tab that goes to it (as for the sessions that
        // files tell of): the command is typed there, and `$CURSIO_BIN` is the Cursio of that computer.
        if self.machine.is_none() && !cwd.is_dir() {
            let shown = projects::shown(&cwd, crate::procinfo::home().as_deref());
            cx.emit(WorkspaceEvent::Tell(format!("{shown} is not there any more.")));
            return;
        }
        self.open_tab(Some(cwd), Some(format!("{command}\r")), window, cx);
        if let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.files.card.resumed.push((said.id.clone(), pane));
            self.pane_resumes(pane, &said.id, cx);
        }
    }

    /// A pane was put in the place of another (the agent in it was switched to its other form): the sessions that
    /// were gone back to in the old one are in the new one.
    pub(super) fn card_moved(&mut self, from: PaneId, to: PaneId) {
        for (_, pane) in self.files.card.resumed.iter_mut().filter(|(_, pane)| *pane == from) {
            *pane = to;
        }
    }

    /// What a session is called: the name the user gave it, else what was asked first in it.
    fn session_called(&self, past: &sessions::Past) -> String {
        self.files
            .card
            .names
            .get(&sessions::name_key(past.product, &past.id))
            .cloned()
            .unwrap_or_else(|| past.title.clone())
    }

    /// Puts a field where the name is, with the name selected so that typing replaces it. Enter keeps what
    /// was typed, Escape does not, and so does clicking elsewhere; a name with nothing in it takes the
    /// name away.
    fn start_naming(&mut self, target: NameFor, current: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.naming.as_ref().is_some_and(|naming| naming.target == target) {
            return;
        }
        // One at a time.
        self.finish_naming(true, false, window, cx);
        let theme = self.theme;
        let field = cx.new(|cx| {
            let mut field = Field::new("Name it", theme, 12.5, window, cx);
            field.preset(current, window, cx);
            field
        });
        field.update(cx, |field, cx| field.select_all(window, cx));
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.files.card.naming = Some(Naming { target, field });
        cx.notify();
    }

    /// Ends the naming, keeping what was typed or not.
    pub(super) fn finish_naming(&mut self, keep: bool, refocus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.files.card.naming.take() else {
            return;
        };
        if keep {
            let name = crate::tabs::clean_name(naming.field.read(cx).text());
            match naming.target {
                NameFor::Session(key) => match name {
                    Some(name) => {
                        self.files.card.names.insert(key, name);
                    }
                    None => {
                        self.files.card.names.remove(&key);
                    }
                },
                NameFor::Tab(id) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                        tab.name = name;
                    }
                }
            }
            self.touch(cx);
        }
        if refocus {
            self.focus_current(window, cx);
        }
        cx.notify();
    }

    /// Whether the keyboard has left the name that is being typed, which ends the naming (asked at every
    /// drawing, as the tabs' names are: a window that is not in front is not sent a focus event).
    pub(super) fn naming_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = &self.files.card.naming else {
            return;
        };
        let gone = match &naming.target {
            NameFor::Tab(id) => !self.tabs.iter().any(|tab| tab.id == *id),
            NameFor::Session(_) => false,
        };
        // The panel of the sessions is not open any more, or the keyboard is elsewhere.
        if gone || !self.files.sessions.open || !naming.field.read(cx).focus.is_focused(window) {
            self.finish_naming(!gone, false, window, cx);
        }
    }

    /// The place a name is typed in, for the row it is for.
    fn naming_field(&self, target: &NameFor, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let naming = self.files.card.naming.as_ref().filter(|naming| naming.target == *target)?;
        Some(
            div()
                .min_w_0()
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                    "enter" => {
                        cx.stop_propagation();
                        this.finish_naming(true, true, window, cx);
                    }
                    "escape" => {
                        cx.stop_propagation();
                        this.finish_naming(false, true, window, cx);
                    }
                    _ => {}
                }))
                .child(naming.field.clone())
                .into_any_element(),
        )
    }

    /// Why the sessions of the project could not be read, when they could not.
    fn earlier_trouble(&self, root: &Path) -> Option<String> {
        let earlier = self.files.card.earlier.as_ref().filter(|earlier| earlier.root == root)?;
        earlier.trouble.clone()
    }

    /// The sessions of the project that are over: what was read of them, less the ones that were gone back
    /// to from here and are in a pane that is still there.
    fn earlier_now(&self, root: &Path, cx: &gpui_kit::App) -> Option<Vec<&sessions::Past>> {
        let earlier = self.files.card.earlier.as_ref().filter(|earlier| earlier.root == root)?;
        let at_work = self.resumed_at_work(cx);
        Some(earlier.list.iter().filter(|past| !at_work.contains(&past.id.as_str())).collect())
    }

    /// The ids of the sessions that were gone back to from here and are in a pane that is still there.
    fn resumed_at_work(&self, cx: &gpui_kit::App) -> Vec<&str> {
        self.files
            .card
            .resumed
            .iter()
            .filter(|(_, pane)| self.panes.get(pane).is_some_and(|pane| pane.terminal.read(cx).exited.is_none()))
            .map(|(id, _)| id.as_str())
            .collect()
    }

    /// What the agents said they had in the project, as the list shows it (see `asked::shown`): none while they have not
    /// been heard from.
    fn asked_shown(&self, root: &Path) -> Option<asked::Shown> {
        let heard = self.files.card.heard.as_ref().filter(|heard| heard.root == root)?;
        let askers = self.card_askers();
        // What a file told of, even if it is at work now, is not told again by its agent.
        let known: HashSet<&str> = self.files.card.earlier.iter().flat_map(|earlier| earlier.list.iter()).map(|past| past.id.as_str()).collect();
        let caches: Vec<asked::Cache> =
            heard.caches.iter().filter(|cache| askers.iter().any(|asker| asker.name == cache.agent)).cloned().collect();
        Some(asked::shown(&caches, &heard.roots, &known, MOST_EARLIER))
    }

    /// The rows of the Earlier list: the sessions that files tell of, and the ones that the agents said they had (which a
    /// file did not tell of already), the newest first. None while there is something that is not read yet.
    fn earlier_all(&self, root: &Path, cx: &gpui_kit::App) -> Option<Vec<Seen>> {
        let files = self.earlier_now(root, cx)?;
        let mut rows: Vec<Seen> = files.into_iter().cloned().map(Seen::File).collect();
        // On this computer, or over there: the agents that are asked are the ones of the computer the project is on, and their
        // sessions meet the files' by id and by time all the same.
        if !self.card_askers().is_empty() {
            let at_work = self.resumed_at_work(cx);
            for said in self.asked_shown(root)?.rows {
                if !at_work.contains(&said.id.as_str()) {
                    rows.push(Seen::Said(said));
                }
            }
        }
        // Stable: a file and an agent that tie have the file first.
        rows.sort_by_key(|row| std::cmp::Reverse(row.when()));
        Some(rows)
    }

    /// The agents that are at work in the project: the panes that are in it.
    fn card_running(&self, root: &Path, cx: &gpui_kit::App) -> Vec<rail::Agent> {
        self.agents(cx)
            .into_iter()
            .filter(|agent| {
                self.panes
                    .get(&agent.key.1)
                    .and_then(|pane| pane.terminal.read(cx).cwd.clone())
                    .is_some_and(|cwd| projects::contains(root, &cwd))
            })
            .collect()
    }

    pub(super) fn card_sessions(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else {
            return state_block(Phase::Empty, Room::Panel, "No folder is open", &theme)
                .icon(assets::FOLDER)
                .hint("Open one to see its sessions.")
                .named("state-sessions-nofolder")
                .into_any_element();
        };
        let running = self.card_running(&root, cx);
        let mut list = div()
            .id("card-sessions-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.files.card.scroll_sessions)
            .px(px(6.0))
            .pb(px(8.0))
            .flex()
            .flex_col()
            .child(heading_live("Running", !running.is_empty(), theme));
        if running.is_empty() {
            list = list.child(quiet(assets::BOT, "No agent is at work here", theme));
        }
        for (ix, agent) in running.iter().enumerate() {
            list = list.child(self.running_row(ix, agent, cx));
        }
        // What was before is under the day it was last at work (the rows are the newest first, so a day is a run).
        if self.machine.is_some() && self.far.is_none() {
            list = list.child(heading("Earlier", theme));
            list = list.child(
                state_block(Phase::Failed, Room::Panel, "This computer is not in the config any more", &theme)
                    .hint("Add it again under Settings, Computers, to read its sessions."),
            );
        } else {
            match self.earlier_all(&root, cx) {
                Some(earlier) => {
                    if let Some(trouble) = self.earlier_trouble(&root) {
                        let mono = SharedString::from(self.config.font.family.clone());
                        list = list.child(heading("Earlier", theme)).child(
                            state_block(Phase::Failed, Room::Panel, "Could not read the earlier sessions", &theme)
                                .hint("Check that they can be read, then try again.")
                                .reason(&trouble, mono)
                                .retry("sessions-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.card_again(cx)))
                                .named("state-sessions-failed"),
                        );
                    } else if earlier.is_empty() && !self.files.card.asking.iter().any(|asking| asking.root == root) {
                        let others = !self.card_askers().is_empty();
                        list = list.child(heading("Earlier", theme)).child(quiet(
                            assets::CHAT,
                            if others {
                                "No earlier session in this project"
                            } else {
                                "No earlier session of Claude Code, Codex, omp or pi here"
                            },
                            theme,
                        ));
                    }
                    let now = SystemTime::now();
                    let offset = sessions::utc_offset(now);
                    let mut under = None;
                    for (ix, row) in earlier.iter().enumerate() {
                        let day = row.when().map_or(Day::Older, |at| Day::of(now, at, offset));
                        if under != Some(day) {
                            list = list.child(heading(day.label(), theme));
                            under = Some(day);
                        }
                        list = list.child(match row {
                            Seen::File(past) => self.earlier_row(ix, past, now, cx),
                            Seen::Said(told) => self.asked_row(ix, told, now, cx),
                        });
                    }
                    list = list.children(self.asked_notes(&root, cx));
                }
                None => {
                    list = list.child(heading("Earlier", theme)).child(
                        state_block(Phase::Loading, Room::Panel, "Looking\u{2026}", &theme).named("state-sessions-loading"),
                    )
                }
            }
        }
        // The way to a new one stays where it is: under the list, and not at the end of it.
        let new = div().flex_none().px(px(6.0)).pt(px(4.0)).pb(px(6.0)).child(self.new_session_row(cx));
        let list = widgets::scrolling(list, &self.files.card.scroll_sessions);
        let mut column = div().flex_1().min_h_0().flex().flex_col().child(list).child(new);
        if let Some(foot) = self.usage_foot(cx) {
            column = column.child(foot);
        }
        column.into_any_element()
    }

    /// What it came to, in tokens and, with prices, in money: `182k`, `182k · $1.20`.
    fn spent_said(&self, kinds: &sessions::Kinds) -> String {
        let tokens = sessions::tokens_said(kinds.total());
        match kinds.cost(self.config.usage.prices()) {
            Some(cost) => format!("{tokens} \u{b7} {}{cost:.2}", self.config.usage.currency),
            None => tokens,
        }
    }

    /// The foot of the sessions: what the agents have told of their limits, a line each, and what they used today and in
    /// the last days. Each is there only when there is something to tell, and the foot is not when there is nothing.
    fn usage_foot(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        match (self.limits_foot(), self.spend_foot(cx)) {
            (None, None) => None,
            (Some(only), None) | (None, Some(only)) => Some(only),
            (Some(limits), Some(spend)) => Some(div().flex_none().w_full().flex().flex_col().child(limits).child(spend).into_any_element()),
        }
    }

    /// The limits that the agents have told, a line each: what is used of the 5 hours and of the week, and when the
    /// next resets, or how old what was told is. No line for an agent that has not told, and no foot if none has. They
    /// are of this computer's agents: not there for a project on another computer.
    fn limits_foot(&self) -> Option<gpui_kit::AnyElement> {
        if self.machine.is_some() {
            return None;
        }
        let theme = self.theme;
        let (now, offset) = (limits::now(), sessions::utc_offset(SystemTime::now()));
        let shown = limits::shown();
        let rows: Vec<(&'static str, limits::Said)> =
            shown.each().into_iter().filter_map(|(name, told)| Some((name, limits::said(told, now, offset)?))).collect();
        if rows.is_empty() {
            return None;
        }
        Some(
            div()
                .flex_none()
                .w_full()
                .px(px(14.0))
                .pt(px(6.0))
                .pb(px(4.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .border_t_1()
                .border_color(theme.card_border)
                .children(rows.iter().enumerate().map(|(ix, (name, said))| limits_row(ix, name, said, theme)))
                .into_any_element(),
        )
    }

    /// What the agents used today and in the last days, which opens to each day and each project. Not there for another
    /// computer, or when nothing was used.
    fn spend_foot(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if self.machine.is_some() && self.far.is_none() {
            return None;
        }
        let theme = self.theme;
        let spent = self.files.card.spend.as_ref()?;
        // Another computer's Cursio that cannot tell it says so, in a line.
        if let Some(trouble) = &spent.trouble {
            return Some(
                div()
                    .flex_none()
                    .w_full()
                    .px(px(3.0))
                    .pt(px(6.0))
                    .pb(px(8.0))
                    .border_t_1()
                    .border_color(theme.card_border)
                    .child(said(trouble.clone(), theme))
                    .into_any_element(),
            );
        }
        let spend = &spent.spend;
        let all = spend.all();
        if all.total() == 0 {
            return None;
        }
        let open = self.files.card.spend_open;
        let head = probe::named(
            div()
                .id("card-usage")
                .w_full()
                .h(px(26.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(6.0))
                .cursor_pointer()
                .hover(|style| style.bg(theme.pill_hover))
                .active(|style| style.bg(theme.pill_active))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.files.card.spend_open = !this.files.card.spend_open;
                    cx.notify();
                }))
                .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text_faint).child("Usage"))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.0))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(format!(
                            "{} today \u{b7} {} in {} days",
                            sessions::tokens_said(spend.today().total()),
                            self.spent_said(&all),
                            spend.days.len()
                        ))),
                )
                .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_UP }, controls::ICON_SMALL, theme.text_faint)),
            || "card-usage".to_string(),
        );
        let mut foot = div()
            .flex_none()
            .w_full()
            .px(px(14.0))
            .pt(px(3.0))
            .pb(px(6.0))
            .flex()
            .flex_col()
            .gap(px(5.0))
            .border_t_1()
            .border_color(theme.card_border)
            .child(head);
        if open {
            let most = spend.days.iter().map(sessions::Kinds::total).max().unwrap_or(0).max(1);
            const LETTERS: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];
            let bars = spend.days.iter().enumerate().rev().map(|(ago, kinds)| {
                let total = kinds.total();
                let height = 3.0 + 30.0 * (total as f32 / most as f32);
                let letter = LETTERS[spend.weekday(ago)];
                let when = match ago {
                    0 => "Today".to_string(),
                    1 => "Yesterday".to_string(),
                    n => format!("{n} days ago"),
                };
                let said = if total == 0 { "nothing".to_string() } else { self.spent_said(kinds) };
                probe::named(
                    div()
                        .id(("card-usage-day", ago))
                        .flex_1()
                        .h_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_end()
                        .gap(px(2.0))
                        .tooltip(widgets::tip_with(when, said, theme))
                        .child(
                            div()
                                .w(px(14.0))
                                .h(px(height))
                                .rounded(px(3.0))
                                .bg(if ago == 0 { theme.accent } else { theme.text_faint.opacity(if total == 0 { 0.25 } else { 0.6 }) }),
                        )
                        .child(div().text_size(px(9.5)).text_color(theme.text_faint).child(letter)),
                    move || format!("card-usage-day-{ago}"),
                )
            });
            foot = foot.child(div().w_full().h(px(48.0)).flex().items_end().gap(px(4.0)).children(bars));
            for (root, kinds) in spend.projects.iter().take(4) {
                foot = foot.child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(2.0))
                        .text_size(px(11.5))
                        .child(div().flex_1().min_w_0().truncate().text_color(theme.text_dim).child(SharedString::from(projects::name_of(root))))
                        .child(div().flex_none().text_color(theme.text_faint).child(SharedString::from(self.spent_said(kinds)))),
                );
            }
        }
        Some(foot.into_any_element())
    }

    fn running_row(&self, ix: usize, agent: &rail::Agent, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let pane = agent.key.1;
        let ring = match agent.look {
            rail::Look::Working => Some(theme.accent),
            rail::Look::Waiting => Some(theme.waiting),
            rail::Look::Error => Some(theme.danger),
            _ => None,
        };
        let face = match agent.logo() {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(agent.monogram()),
        };
        let below = agent
            .message
            .clone()
            .or_else(|| agent.task.clone())
            .or_else(|| agent.activity.clone())
            .or_else(|| agent.place.clone())
            .unwrap_or_default();
        let mut state = agent.look.word().to_string();
        if matches!(agent.look, rail::Look::Working | rail::Look::Waiting) && agent.for_secs >= 5 {
            state = format!("{state} {}", short(agent.for_secs));
        }
        let color = match agent.look {
            rail::Look::Waiting => theme.waiting,
            rail::Look::Error => theme.danger,
            rail::Look::Working => theme.accent,
            _ => theme.text_faint,
        };
        // The tab it is in, when the user named it: that name is what the session is called, and what the
        // agent is is said in the line under it.
        let tab = self.tabs.iter().find(|tab| tab.root.leaves().contains(&pane));
        let tab_id = tab.map(|tab| tab.id);
        let named = tab.and_then(|tab| tab.name.clone());
        let (top, below) = match &named {
            Some(name) => (name.clone(), format!("{} \u{b7} {below}", agent.title())),
            None => (agent.title().to_string(), below),
        };
        let field = tab_id.and_then(|id| self.naming_field(&NameFor::Tab(id), cx));
        let naming = field.is_some();
        let group: SharedString = format!("running-row-{ix}").into();
        let lines = match field {
            Some(field) => two_lines_with(field, below, None, theme),
            None => two_lines(top, below, theme),
        };
        let shown = probe::named(
            row(("session-running", ix), theme)
                .relative()
                .group(group.clone())
                .child(widgets::disc(22.0, agent.tint(), face, ring, theme).rounded(px(7.0)))
                .child(lines)
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .text_size(px(11.0))
                        .text_color(color)
                        .child(widgets::dot(color, 5.0))
                        .child(SharedString::from(state)),
                )
                .when_some(tab_id.filter(|_| !naming), |this, id| {
                    let current = named.clone().unwrap_or_default();
                    this.child(probe::named(
                        pencil(("session-running-rename", ix), group, theme).on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.start_naming(NameFor::Tab(id), &current, window, cx);
                            },
                        )),
                        move || format!("session-running-rename-{ix}"),
                    ))
                })
                .when(!naming, |this| {
                    this.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.reveal(pane, window, cx);
                    }))
                }),
            move || format!("session-running-{ix}"),
        );
        // An agent that has come to work arrives in the list: the row fades in, once, where motion is wanted.
        widgets::eased(widgets::moves(), shown, ("session-running-in", pane as usize), widgets::FADE, |row, done| row.opacity(done))
    }

    /// A session of an agent that is over: its mark, what was asked first (or the name it was given), and under it which agent and
    /// when. The whole row goes back to it; while it is pointed at, the second line is the buttons that do that, as a terminal or as a
    /// chat, and the pencil that names it. What it used and how it ended is in the tooltip, with the whole of the title.
    fn earlier_row(&self, ix: usize, past: &sessions::Past, now: SystemTime, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let name = past.product.name();
        let face = match crate::mark::auto_logo(name) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(rail::monogram(name)),
        };
        let digest = self.files.card.earlier.as_ref().and_then(|earlier| earlier.digests.get(&past.id)).cloned();
        let key = sessions::name_key(past.product, &past.id);
        let given = self.files.card.names.get(&key).cloned();
        let target = NameFor::Session(key);
        let field = self.naming_field(&target, cx);
        let naming = field.is_some();
        let past = past.clone();
        let used = digest.as_ref().and_then(|digest| digest.usage).filter(|usage| usage.total() > 0);
        let below = format!("{name} \u{b7} {}", sessions::ago(now, past.at));
        let recap = digest.as_ref().and_then(|digest| digest.recap.clone());
        let title = given.clone().unwrap_or_else(|| past.title.clone());
        let (tip, hint) = earlier_tip(&title, &past.title, given.is_some(), recap.as_deref(), used);
        let group: SharedString = format!("earlier-row-{ix}").into();
        let top = match field {
            Some(field) => field,
            None => top_line(title, theme).into_any_element(),
        };
        let lines = two_lines_with(top, below, (!naming).then(|| group.clone()), theme);
        let (resume_from, chat_from, button_from) = (past.clone(), past.clone(), past.clone());
        let as_chat = past.product.resume_as_chat(&past.id).is_some();
        let current = given.clone().unwrap_or_default();
        // The second line becomes these while the row is pointed at: where the words were, the buttons are.
        let buttons = div()
            .absolute()
            .left(px(42.0))
            .right(px(6.0))
            .bottom(px(4.0))
            .h(px(20.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .opacity(0.0)
            .group_hover(group.clone(), |style| style.opacity(1.0))
            .child(probe::named(
                small_action(("session-resume", ix), assets::PLAY, "Resume", theme)
                    .tooltip(widgets::tip(
                        "Resume",
                        Some("A new tab in its folder, where the agent carries on from it"),
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.resume_session(&button_from, false, window, cx);
                    })),
                move || format!("session-resume-{ix}"),
            ))
            .when(as_chat, |this| {
                this.child(probe::named(
                    small_action(("session-chat", ix), assets::CHAT, "As chat", theme)
                        .tooltip(widgets::tip(
                            "Resume as a chat",
                            Some("The conversation is shown again as messages, and can be switched to the terminal at any time"),
                            None,
                            theme,
                        ))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.resume_session(&chat_from, true, window, cx);
                        })),
                    move || format!("session-chat-{ix}"),
                ))
            })
            .child(div().flex_1())
            .child(probe::named(
                round_button(("session-rename", ix), assets::PENCIL, theme, 20.0)
                    .tooltip(widgets::tip("Name it", Some("What it is called here; what was asked first stays in its tooltip"), None, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.start_naming(target.clone(), &current, window, cx);
                    })),
                move || format!("session-rename-{ix}"),
            ));
        probe::named(
            row(("session-earlier", ix), theme)
                .relative()
                .group(group.clone())
                .child(widgets::disc(22.0, crate::mark::auto_rgb(name), face, None, theme).rounded(px(7.0)))
                .child(lines)
                .when(!naming, |this| {
                    this.child(buttons)
                        .tooltip(widgets::tip_with(tip, hint, theme))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.resume_session(&resume_from, false, window, cx);
                        }))
                }),
            move || format!("session-earlier-{ix}"),
        )
        .into_any_element()
    }

    /// A session that an agent said it had: it is gone back to as a chat with that agent, which is all there is to click. Where
    /// the agent has a screen of its own that goes back to a session (Cursor Agent, OpenCode: see `sessions::Product`), the
    /// click is that, and the small button is the chat, as for the sessions that files tell of.
    fn asked_row(&self, ix: usize, told: &asked::Said, now: SystemTime, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let name = told.agent.as_str();
        let face = match crate::mark::auto_logo(name) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(rail::monogram(name)),
        };
        let below = match told.when() {
            Some(at) => format!("{name} \u{b7} {}", sessions::ago(now, at)),
            None => name.to_string(),
        };
        let title = told.title_said();
        // The agent's own screen goes back to it by the id it said, where the agent has one (and the id is one to type).
        let own = sessions::Product::named(name).filter(|product| product.resume(&told.id).is_some()).map(|product| told.past(product));
        let hint = match own {
            Some(_) => "Resume it: a new tab in its folder, where the agent carries on from it",
            None => "Resume it as a chat: a new tab in its folder, where the agent is asked to go back to it",
        };
        let (chosen, chat_from) = (told.clone(), told.clone());
        let group: SharedString = format!("asked-row-{ix}").into();
        // While it is pointed at, what a click does is said in the second line's place; where the agent has a screen of its own
        // (the click is that), the small button is the way back as a chat.
        let hover = div()
            .absolute()
            .left(px(42.0))
            .bottom(px(4.0))
            .h(px(20.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .opacity(0.0)
            .group_hover(group.clone(), |style| style.opacity(1.0));
        let hover = match own {
            Some(_) => hover.child(probe::named(
                small_action(("session-chat", ix), assets::CHAT, "As chat", theme)
                    .tooltip(widgets::tip(
                        "Resume as a chat",
                        Some("The conversation is shown again as messages, and can be switched to the terminal at any time"),
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.resume_asked(&chat_from, window, cx);
                    })),
                move || format!("session-chat-{ix}"),
            )),
            None => hover
                .px(px(7.0))
                .rounded(px(6.0))
                .bg(theme.chip)
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(theme.text_dim)
                .child(glyph(assets::CHAT, controls::ICON_SMALL, theme.text_dim))
                .child("Resume as chat"),
        };
        probe::named(
            row(("session-earlier", ix), theme)
                .relative()
                .group(group.clone())
                .child(widgets::disc(22.0, crate::mark::auto_rgb(name), face, None, theme).rounded(px(7.0)))
                .child(two_lines_and(title.clone(), below, Some(group), theme))
                .child(hover)
                .tooltip(widgets::tip_with(title, hint.to_string(), theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| match &own {
                    Some(past) => this.resume_session(past, false, window, cx),
                    None => this.resume_asked(&chosen, window, cx),
                })),
            move || format!("session-earlier-{ix}"),
        )
        .into_any_element()
    }

    /// What goes under the earlier sessions about the agents that were asked: how many sessions with no title are not
    /// shown, which agents are being asked, why one did not tell (one quiet line), and a row for each agent that is asked
    /// only when a click says so.
    fn asked_notes(&self, root: &Path, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let mut notes: Vec<gpui_kit::AnyElement> = Vec::new();
        let card = &self.files.card;
        // The sessions with no title that are not shown, said quietly: there are more of them than rows are worth.
        if let Some(shown) = self.asked_shown(root)
            && shown.folded > 0
        {
            notes.push(fold_row(format!("and {} more", shown.folded), theme).into_any_element());
        }
        // A computer whose Cursio is older says so in one line, for all its agents; one that is not reached has said so in the
        // list already (the sessions of its files are asked the same way), and is not said twice.
        if self.machine.is_some()
            && let Some(there) = card.there.as_ref()
            && let Some(why) = &there.said
            && (there.older || self.earlier_trouble(root).is_none())
        {
            notes.push(said(why.clone(), theme).into_any_element());
        }
        let askers = self.card_askers();
        let by_themselves = || askers.iter().filter(|asker| !asker.on_click);
        let busy = |name: &str| card.asking.iter().any(|asking| asking.name == name && asking.root == root);
        let asking: Vec<&str> = by_themselves().filter(|asker| busy(&asker.name)).map(|asker| asker.name.as_str()).collect();
        if !asking.is_empty() {
            notes.push(said(format!("Asking {}\u{2026}", asking.join(", ")), theme).into_any_element());
        }
        let unsaid = |name: &str| card.unsaid.get(&(name.to_string(), root.to_path_buf()));
        if let Some((name, why)) = by_themselves().find_map(|asker| unsaid(&asker.name).map(|why| (asker.name.as_str(), why))) {
            let (again, mono) = (name.to_string(), SharedString::from(self.config.font.family.clone()));
            notes.push(
                state_block(Phase::Failed, Room::Panel, format!("{name} did not list its sessions"), &theme)
                    .hint("Check that it starts in a terminal, then try again.")
                    .reason(why, mono)
                    .retry(
                        format!("sessions-ask-again-{}", probe::slug(name, || "agent".to_string())),
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.ask_by_click(&again, cx)),
                    )
                    .into_any_element(),
            );
        }
        for (ix, asker) in askers.iter().filter(|asker| asker.on_click).enumerate() {
            notes.push(self.ask_row(ix, asker, root, cx));
        }
        notes
    }

    /// The row of an agent that is asked when it is clicked (its program is fetched by a package runner, which is not done
    /// unless it is wanted): it says that it is being asked, and afterwards how it went.
    fn ask_row(&self, ix: usize, asker: &asked::Asker, root: &Path, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let card = &self.files.card;
        let name = asker.name.as_str();
        let kept = card.heard.as_ref().filter(|heard| heard.root == root).and_then(|heard| heard.caches.iter().find(|cache| cache.agent == name));
        let ask = format!("Ask {name} (ACP)\u{2026}");
        let (top, below) = if card.asking.iter().any(|asking| asking.name == name && asking.root == root) {
            (format!("Asking {name}\u{2026}"), "It can take a minute: its program may be fetched first".to_string())
        } else if let Some(why) = card.unsaid.get(&(name.to_string(), root.to_path_buf())) {
            (ask, format!("It did not say: {why}"))
        } else if let Some(kept) = kept {
            let at = SystemTime::UNIX_EPOCH + Duration::from_secs(kept.when);
            let count = kept.sessions.len();
            (ask, format!("Asked {} \u{b7} {count} session{}", sessions::ago(SystemTime::now(), at), if count == 1 { "" } else { "s" }))
        } else {
            (ask, "Starts it for a moment, to list its sessions of this project".to_string())
        };
        let face = match crate::mark::auto_logo(name) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(rail::monogram(name)),
        };
        let asked_name = asker.name.clone();
        probe::named(
            row(("session-ask", ix), theme)
                .child(widgets::disc(22.0, crate::mark::auto_rgb(name), face, None, theme).rounded(px(7.0)))
                .child(two_lines(top, below, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ask_by_click(&asked_name, cx))),
            move || format!("session-ask-{ix}"),
        )
        .into_any_element()
    }

    /// What the harness says of the agents that are asked which sessions they have: how each is asked, and how it went.
    fn asked_describe(&self, root: &Path) -> String {
        let card = &self.files.card;
        let mut out = String::new();
        // What the computer over there said of why it cannot tell which agents it can ask (see `asked_notes`).
        if self.machine.is_some()
            && let Some(why) = card.there.as_ref().and_then(|there| there.said.as_ref())
        {
            out.push_str(&format!("sessions asked: not told: {why}\n"));
        }
        let told: Vec<String> = self
            .card_askers()
            .iter()
            .map(|asker| {
                let how = if asker.on_click { "on click" } else { "by itself" };
                let state = if card.asking.iter().any(|asking| asking.name == asker.name && asking.root == root) {
                    ", asking".to_string()
                } else if let Some(why) = card.unsaid.get(&(asker.name.clone(), root.to_path_buf())) {
                    format!(", did not say: {why}")
                } else {
                    String::new()
                };
                format!("{} ({how}{state})", asker.name)
            })
            .collect();
        if !told.is_empty() {
            out.push_str(&format!("sessions asked: {}\n", told.join("; ")));
        }
        out
    }

    fn new_session_row(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let names: Vec<String> = agents::available(&self.candidates, &self.found)
            .into_iter()
            .map(|agent| agent.name.to_lowercase())
            .take(4)
            .collect();
        let below = if names.is_empty() { "Start an agent in a new tab".to_string() } else { names.join(" \u{b7} ") };
        probe::named(
            row("session-new", theme)
                .child(
                    div()
                        .size(px(22.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(7.0))
                        .bg(theme.chip)
                        .child(glyph(assets::PLUS, controls::ICON, theme.text_dim)),
                )
                .child(two_lines("New session".to_string(), below, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_palette(window, cx))),
            || "session-new".to_string(),
        )
        .into_any_element()
    }

    // ---- changes -----------------------------------------------------------

    /// Counts the lines of the changes, out of the way of the window, when they are not counted for the list there is
    /// or the count is old. `seen`: the files were seen to change, so the count is not believed whatever its age.
    fn card_count_changes(&mut self, root: &Path, seen: bool, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let changes = tree.changes();
        if changes.is_empty() {
            self.files.card.counted = None;
            return;
        }
        if self.files.card.counting.is_some() {
            // What is being counted may be from before: counted again when it is over.
            self.files.card.recount |= seen;
            return;
        }
        let believed = self.safety_net(COUNTED_FOR);
        let fresh = !seen
            && self
                .files
                .card
                .counted
                .as_ref()
                .is_some_and(|counted| counted.root == root && counted.of == changes && counted.at.elapsed() < believed);
        if fresh {
            return;
        }
        let list = changes.to_vec();
        let root = root.to_path_buf();
        let far = self.far.clone();
        self.files.card.recount = false;
        self.files.card.counting = Some(cx.spawn(async move |this, cx| {
            let (asked, of) = (root.clone(), list.clone());
            let counts = cx.background_executor().spawn(async move { count_in(far.as_ref(), &asked, &of) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.counting = None;
                let same = this.files.card.counted.as_ref().is_some_and(|counted| {
                    counted.root == root && counted.of == list && counted.counts == counts
                });
                this.files.card.counted = Some(Counted::new(root, list, counts));
                if !same {
                    cx.notify();
                }
                // The list moved, or the files were seen to change, while they were being counted: counted once more,
                // without waiting for something to look at the panel.
                let again = std::mem::take(&mut this.files.card.recount);
                let shown = this.files.tree.as_ref().map(|tree| tree.root().to_path_buf());
                if let Some(shown) = shown
                    && this.files.open
                    && this.files.card.view == View::Changes
                {
                    this.card_count_changes(&shown, again, cx);
                }
            });
        }));
    }

    /// What was counted for the project that is shown. A count is told of a change that is as it was when it was
    /// counted (see `Counted::count_of`), so that the list keeps its counts while it is counted again.
    fn counted_now(&self) -> Option<&Counted> {
        let tree = self.files.tree.as_ref()?;
        self.files.card.counted.as_ref().filter(|counted| counted.root == tree.root())
    }

    /// Whether the folder of the tree is in a git repository. On another computer it is not known from here: it is as if it were.
    fn in_repository(&self, tree: &files::Tree) -> bool {
        self.machine.is_some() || projects::find(tree.root(), crate::procinfo::home().as_deref()).is_some()
    }

    pub(super) fn card_changes(&self, width: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(tree) = self.files.tree.as_ref() else {
            return state_block(Phase::Empty, Room::Panel, "No folder is open", &theme)
                .icon(assets::FOLDER)
                .hint("Open one to see what has changed in it.")
                .named("state-changes-nofolder")
                .into_any_element();
        };
        let changes = tree.changes();
        if changes.is_empty() {
            let (title, hint) = nothing_changed(self.in_repository(tree));
            return state_block(Phase::Empty, Room::Panel, title, &theme)
                .icon(assets::GIT_BRANCH)
                .when_some(hint, |block, hint| block.hint(hint))
                .named("state-changes-empty")
                .into_any_element();
        }
        let counts = self.counted_now();
        let total = counts.map(|counted| {
            changes.iter().filter_map(|change| counted.count_of(change)).fold((0, 0), |(added, removed), count| {
                (added + count.added, removed + count.removed)
            })
        });
        let summary = format!("{} file{}", changes.len(), if changes.len() == 1 { "" } else { "s" });
        let folded = self.files.card.changes_folded;
        // What the change comes to, in one line: how many files, what they came to in lines, and the button that folds the list.
        let head = div()
            .flex_none()
            .h(px(GROUP))
            .pt(px(4.0))
            .pl(px(11.0))
            .pr(px(2.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(div().flex_none().text_size(px(12.0)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text_dim).child(SharedString::from(summary)))
            .children(total.and_then(|(added, removed)| counts_text(Some(&diff::Count { added, removed, binary: false }), theme)))
            .child(div().flex_1())
            .child(probe::named(
                small_action(
                    "changes-fold",
                    if folded { assets::CHEVRONS_DOWN } else { assets::CHEVRONS_UP },
                    if folded { "Expand all" } else { "Collapse all" },
                    theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.files.card.changes_folded = !this.files.card.changes_folded;
                    cx.notify();
                })),
                || "changes-fold".to_string(),
            ));
        let picked = self.files.card.peek.as_ref().map(|peek| peek.path.as_str());
        let mut list = div()
            .id("card-changes-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.files.card.scroll_changes)
            .px(px(6.0))
            .pb(px(8.0))
            .flex()
            .flex_col()
            .child(head);
        if let Some(banner) = self.review_banner(cx) {
            list = list.child(banner);
        }
        let review = self.files.card.review.as_ref().filter(|review| review.root == tree.root());
        for (ix, change) in changes.iter().enumerate().take(if folded { 0 } else { MOST_LISTED }) {
            let notes = review.map_or(0, |review| review.comments.iter().filter(|comment| comment.path == change.path).count());
            list = list.child(self.change_row(ix, change, counts, notes, (picked == Some(change.path.as_str()), width), cx));
        }
        if changes.len() > MOST_LISTED && !folded {
            let more = diff::thousands(changes.len() - MOST_LISTED);
            list = list.child(said(format!("and {more} more: the list is cut here"), theme));
        }
        widgets::scrolling(list, &self.files.card.scroll_changes).into_any_element()
    }

    fn change_row(
        &self,
        ix: usize,
        change: &crate::disk::Change,
        counts: Option<&Counted>,
        notes: usize,
        place: (bool, f32),
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // Whether it is the change that is looked at, and how wide the panel is.
        let (picked, width) = place;
        let tint = match change.mark {
            files::Mark::Modified => theme.warn,
            files::Mark::Added | files::Mark::Untracked => theme.ok,
            files::Mark::Deleted | files::Mark::Conflict => theme.danger,
            files::Mark::Renamed => theme.accent,
        };
        let plain = change.path.trim_end_matches('/');
        let slash = if change.path.ends_with('/') { "/" } else { "" };
        let (folders, name) = match plain.rsplit_once('/') {
            Some((folders, name)) => (format!("{folders}/"), format!("{name}{slash}")),
            None => (String::new(), format!("{plain}{slash}")),
        };
        let count = counts.and_then(|counted| counted.count_of(change));
        let clicked = change.clone();
        // The room there is for the folders after the name (what the panel is wide, less what is round the words and what is said
        // at the end of the row): they are cut from the middle to it, and not at their end, where the folder is.
        let spent = 120.0 + name.chars().count() as f32 * 6.6 + if notes > 0 { 22.0 } else { 0.0 } + if count.is_some() { 96.0 } else { 0.0 };
        let folders = middle(&folders, ((width - spent) / 5.6).max(8.0) as usize);
        let line = row(("change", ix), theme).min_h(px(34.0)).py(px(3.0));
        let line = if picked { picked_row(line, theme) } else { line };
        probe::named(
            line
                .child(
                    div()
                        .size(px(16.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.0))
                        .bg(tint.opacity(0.16))
                        .text_size(px(10.0))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(tint)
                        .child(change.mark.letter()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_baseline()
                        .gap(px(5.0))
                        .child(
                            div()
                                .flex_none()
                                .max_w_full()
                                .truncate()
                                .text_size(px(12.5))
                                .text_color(theme.text)
                                .child(SharedString::from(name)),
                        )
                        .when(!folders.is_empty(), |line| {
                            line.child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.0))
                                    .text_color(theme.text_faint)
                                    .child(SharedString::from(folders)),
                            )
                        }),
                )
                .when(notes > 0, |row| {
                    row.child(
                        div()
                            .flex_none()
                            .min_w(px(16.0))
                            .h(px(16.0))
                            .px(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(theme.accent.opacity(0.18))
                            .text_size(px(10.0))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(theme.accent)
                            .child(notes.to_string()),
                    )
                })
                .children(counts_text(count, theme))
                .tooltip(widgets::tip("Look at what changed", Some("It opens over the panes; Esc closes it"), None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.card_peek(clicked.clone(), window, cx);
                })),
            move || format!("change-{ix}"),
        )
        .into_any_element()
    }

    // ---- looking at a change ----------------------------------------------

    /// Opens a change over the panes. It is read where the project is: on another
    /// computer, by the Cursio there. A computer that cannot be asked (it is not
    /// in the config) gets a tab that runs `git diff`, as it did.
    fn card_peek(&mut self, change: crate::disk::Change, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let root = tree.root().to_path_buf();
        if self.machine.is_some() && self.far.is_none() {
            let path = root.join(change.path.trim_end_matches('/'));
            self.show_changes(&path, window, cx);
            return;
        }
        let far = self.far.clone();
        let (path, mark) = (change.path, change.mark);
        let (state, reading) = if path.ends_with('/') {
            (
                Looked::Said("A folder that git does not know yet: what is in it is not compared with anything.".to_string()),
                None,
            )
        } else {
            let (asked_root, asked_path) = (root.clone(), path.clone());
            let (kept_root, kept_path) = (root.clone(), path.clone());
            let task = cx.spawn(async move |this, cx| {
                let looked = cx
                    .background_executor()
                    .spawn(async move { look_in(far.as_ref(), &asked_root, &asked_path, mark) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if let Some(peek) = this.files.card.peek.as_mut()
                        && peek.root == kept_root
                        && peek.path == kept_path
                    {
                        peek.state = looked;
                        this.files.card.follow_comments();
                        cx.notify();
                    }
                    this.card_peek_catch_up(cx);
                });
            });
            (Looked::Reading, Some(task))
        };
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
        });
        self.files_menu = None;
        window.focus(&self.peek_focus, cx);
        cx.notify();
    }

    pub(super) fn close_peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.peek.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// A change that is looked at is read again now and then: what an agent writes while it is looked at is
    /// in it. Called with every frame; it does something only when it is time. `seen`: the file was seen to change,
    /// so it is time whenever it was last read.
    fn card_refresh_peek(&mut self, seen: bool, cx: &mut Context<Self>) {
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        let far = self.far.clone();
        let every = self.safety_net(PEEK_EVERY);
        let Some(peek) = self.files.card.peek.as_mut() else { return };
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
        let (root, path) = (peek.root.clone(), peek.path.clone());
        let (kept_root, kept_path) = (root.clone(), path.clone());
        let task = cx.spawn(async move |this, cx| {
            let looked = cx.background_executor().spawn(async move { look_in(far.as_ref(), &root, &path, mark) }).await;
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
        peek.state = looked;
        peek.updated = Some(Instant::now());
        // The comments, and the one that is being written, go with their lines when the lines moved.
        self.files.card.follow_comments();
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
        let field = cx.new(|cx| Field::new("Comment on this line", theme, 12.5, window, cx));
        self.files.card.field = Some(field.clone());
        field
    }

    /// A comment is to be written about this line of the change that is looked at: the place for it opens
    /// under the line, with what was written about the line before in it.
    fn comment_on(&mut self, hunk: usize, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_ref() else { return };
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
                "The comments written in another project were put away: a review is of one project at a time.".to_string(),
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
            (false, Some(at)) => review.comments[at].said = said,
            (false, None) if review.comments.len() >= diff::MOST_COMMENTS => {
                cx.emit(WorkspaceEvent::Tell(format!(
                    "{} comments are as many as go in one message: send them first.",
                    diff::MOST_COMMENTS
                )));
            }
            (false, None) => review.comments.push(diff::Comment { said, ..anchor }),
        }
        if review.comments.is_empty() {
            self.files.card.review = None;
        }
        window.focus(&self.peek_focus, cx);
        cx.notify();
    }

    /// The keyboard is not left in the place of a comment that is not there, and a comment that is being
    /// written is let go of when the keyboard went somewhere else. Called with every frame.
    pub(super) fn card_keep_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.files.card.field.clone() else { return };
        let here = field.read(cx).focus.is_focused(window);
        let writing = self.files.card.peek.as_ref().is_some_and(|peek| peek.writing.is_some());
        if here && !writing {
            if self.files.card.peek.is_some() {
                window.focus(&self.peek_focus, cx);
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
        window.focus(&self.peek_focus, cx);
        cx.notify();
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
            cx.emit(WorkspaceEvent::Tell(NOT_HERE.to_string()));
            return;
        }
        let Some(review) = self.files.card.review.as_ref() else { return };
        let mut comments = review.comments.clone();
        comments.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.new.or(a.old).cmp(&b.new.or(b.old))));
        let text = diff::review_for_agent(&comments);
        if target == Target::Agent {
            self.send_to_agent(Send::Review(text), window, cx);
        } else if self.paste_into_focused(&text, cx) {
            self.review_sent(window, cx);
        }
    }

    /// The comments were sent: they are taken off the change, and the keyboard goes back to the pane.
    pub(super) fn review_sent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.review = None;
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
            cx.emit(WorkspaceEvent::Tell(NOT_HERE.to_string()));
            return;
        }
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        let Looked::Shown(shown) = &peek.state else { return };
        let Some(hunk) = shown.hunks.get(ix) else { return };
        let text = hunk.for_agent(&peek.path);
        if target == Target::Agent {
            self.send_to_agent(Send::Hunk(text), window, cx);
        } else if self.paste_into_focused(&text, cx) {
            self.close_peek(window, cx);
        }
    }

    /// The keys of the change that is looked at: Esc puts it away, and the
    /// others read it.
    fn peek_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        let modifiers = event.keystroke.modifiers;
        if modifiers.platform || modifiers.control || modifiers.alt {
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
        let page = (f32::from(scroll.bounds().size.height) - 60.0).max(120.0);
        let line = 3.0 * LINE;
        let go = |to: f32| {
            let most = f32::from(scroll.max_offset().y);
            let y = to.clamp(0.0, most);
            scroll.set_offset(point(px(0.0), px(-y)));
        };
        let at = f32::from(scroll.offset().y).abs();
        match event.keystroke.key.as_str() {
            "escape" => self.close_peek(window, cx),
            "down" | "j" => go(at + line),
            "up" | "k" => go(at - line),
            "pagedown" | "space" => go(at + page),
            "pageup" => go(at - page),
            "home" => go(0.0),
            "end" => go(f32::MAX),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The change over the panes, with a button for each piece of it that
    /// hands the piece to the agent in front.
    pub(super) fn render_peek(&self, area: Rect, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(peek) = self.files.card.peek.as_ref() else {
            return div().into_any_element();
        };
        let mono = SharedString::from(self.config.font.family.clone());
        let size = (self.font_size - 1.0).clamp(10.5, 14.0);
        let tint = match peek.mark {
            files::Mark::Modified => theme.warn,
            files::Mark::Added | files::Mark::Untracked => theme.ok,
            files::Mark::Deleted | files::Mark::Conflict => theme.danger,
            files::Mark::Renamed => theme.accent,
        };
        let plain = peek.path.trim_end_matches('/');
        let (folders, name) = match plain.rsplit_once('/') {
            Some((folders, name)) => (format!("{folders}/"), name.to_string()),
            None => (String::new(), plain.to_string()),
        };
        let totals = match &peek.state {
            Looked::Shown(shown) => Some(shown.counts()),
            _ => None,
        };
        let target = self.hunk_target(cx);
        let label = self.send_label(target, cx);
        let (here, review_total) = match self.files.card.review.as_ref().filter(|review| review.root == peek.root) {
            Some(review) => (
                review.comments.iter().enumerate().filter(|(_, comment)| comment.path == peek.path).collect::<Vec<_>>(),
                review.comments.len(),
            ),
            None => (Vec::new(), 0),
        };
        let updated = peek.updated.is_some_and(|at| at.elapsed() < UPDATED_FOR);
        let readable = matches!(peek.state, Looked::Shown(_));
        let header = div()
            .flex_none()
            .h(px(40.0))
            .px(px(14.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .border_b_1()
            .border_color(theme.overlay_border)
            .child(
                div()
                    .size(px(18.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.0))
                    .bg(tint.opacity(0.16))
                    .text_size(px(10.5))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(tint)
                    .child(peek.mark.letter()),
            )
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(13.5))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(SharedString::from(name)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.0))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(folders)),
                    ),
            )
            .children(totals.and_then(|(added, removed)| {
                counts_text(Some(&diff::Count { added, removed, binary: false }), theme)
            }))
            .child(div().flex_1())
            .when(updated, |header| {
                header.child(div().flex_none().text_size(px(11.5)).text_color(theme.accent).child("Updated"))
            })
            .when(readable && review_total == 0, |header| {
                header.child(
                    div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child("Click a line to comment"),
                )
            })
            .when(review_total > 0, |header| header.child(self.review_controls(review_total, target, &label, cx)))
            .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child("Esc closes"))
            .child(probe::named(
                round_button("peek-close", assets::CLOSE, theme, 24.0)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_peek(window, cx))),
                || "peek-close".to_string(),
            ));
        let body: gpui_kit::AnyElement = match &peek.state {
            Looked::Reading => div().p(px(8.0)).child(said("Reading\u{2026}", theme)).into_any_element(),
            Looked::Said(text) => div().p(px(8.0)).child(said(text.clone(), theme)).into_any_element(),
            Looked::Shown(shown) => {
                let mut left = MOST_DRAWN;
                let mut flat = 0;
                let mut put = vec![false; here.len()];
                let mut column = div().flex_none().w_full().flex().flex_col().pb(px(12.0));
                for (hunk_ix, hunk) in shown.hunks.iter().enumerate() {
                    if left == 0 {
                        column = column.child(said("The rest of the change is not drawn.", theme));
                        break;
                    }
                    column = column.child(self.hunk_head(hunk_ix, hunk, (&mono, size), (target, &label), cx));
                    for (line_ix, line) in hunk.lines.iter().enumerate().take(left) {
                        column = column.child(self.diff_line((hunk_ix, line_ix, flat), line, &mono, size, cx));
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
                    left = left.saturating_sub(hunk.lines.len());
                }
                // What was written about lines that the change has not got now.
                if put.contains(&false) {
                    column = column.child(heading("Comments on lines that are not shown now", theme));
                    for (at, (ix, comment)) in here.iter().enumerate() {
                        if !put[at] {
                            column = column.child(self.comment_row(*ix, comment, cx));
                        }
                    }
                }
                column.into_any_element()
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
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.peek_key(event, window, cx)))
            .child(widgets::arrive(
                widgets::card(theme)
                    .size_full()
                    .child(header)
                    .child(widgets::scrolling(
                        probe::named(
                            div()
                                .id("peek-body")
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .overflow_y_scroll()
                                .track_scroll(&peek.scroll)
                                .child(body),
                            || "peek-body".to_string(),
                        ),
                        &peek.scroll,
                    )),
                "peek-card",
            ))
            .into_any_element()
    }

    /// The line over a piece of a change, with the button that hands it to the agent.
    fn hunk_head(
        &self,
        ix: usize,
        hunk: &diff::Hunk,
        (mono, size): (&SharedString, f32),
        (target, label): (Target, &str),
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (added, removed) = hunk.counts();
        let (help, more) = match target {
            Target::Agent => ("Hand this piece to the agent in front", "It is put on the line of that pane, for you to add to and send"),
            Target::Line => ("Put this piece on the line in front", "It is not run: it waits there for you"),
            Target::Nowhere => ("The pane in front does not take it", "Bring an agent in front: it would run there as lines that are typed"),
        };
        let button = div()
            .id(("peek-send", ix))
            .h(px(22.0))
            .px(px(9.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(5.0))
            .rounded_full()
            .cursor_pointer()
            .bg(theme.accent.opacity(0.14))
            .hover(|style| style.bg(theme.accent.opacity(0.26)))
            .active(|style| style.bg(theme.accent.opacity(0.4)))
            .text_size(px(11.5))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_color(theme.accent)
            .child(glyph(assets::SEND, controls::ICON, theme.accent))
            .when(target == Target::Nowhere, |button| button.opacity(0.5))
            .child(SharedString::from(label.to_string()))
            .tooltip(widgets::tip(help, Some(more), None, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.send_hunk(ix, window, cx)));
        div()
            .flex_none()
            .w_full()
            .h(px(30.0))
            .mt(px(if ix == 0 { 0.0 } else { 10.0 }))
            .px(px(14.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .bg(theme.chip)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(mono.clone())
                    .text_size(px(size - 0.5))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(hunk.head.clone())),
            )
            .children(counts_text(Some(&diff::Count { added, removed, binary: false }), theme))
            .child(probe::named(button, move || format!("peek-send-{ix}")))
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
        let theme = self.theme;
        let (sign, tint, ground) = match line.side {
            diff::Side::Added => ("+", Some(theme.ok), Some(theme.ok.opacity(0.13))),
            diff::Side::Removed => ("\u{2212}", Some(theme.danger), Some(theme.danger.opacity(0.13))),
            diff::Side::Context | diff::Side::Note => (" ", None, None),
        };
        let hovered = match line.side {
            diff::Side::Added => theme.ok.opacity(0.24),
            diff::Side::Removed => theme.danger.opacity(0.24),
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
        let row = div()
            .id(("peek-line", flat))
            .flex_none()
            .w_full()
            .h(px(size * 1.5))
            .flex()
            .items_center()
            .font_family(mono.clone())
            .text_size(px(size))
            .when_some(ground, |row, ground| row.bg(ground))
            .when(line.side != diff::Side::Note, |row| {
                row.cursor_pointer().hover(|style| style.bg(hovered)).on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| this.comment_on(hunk_ix, line_ix, window, cx),
                ))
            })
            .child(number(line.old))
            .child(number(line.new))
            .child(div().w(px(16.0)).flex_none().text_color(tint.unwrap_or(theme.text_faint)).child(sign))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .pr(px(12.0))
                    .text_color(if tint.is_some() { theme.text } else { theme.text_dim })
                    .child(SharedString::from(line.text.replace('\t', "    "))),
            );
        probe::named(row, move || format!("peek-line-{hunk_ix}-{line_ix}")).into_any_element()
    }

    /// What the button that hands something to the agent in front says: where it goes, when that is known.
    fn send_label(&self, target: Target, cx: &gpui_kit::App) -> String {
        let name = (target == Target::Agent)
            .then(|| {
                let pane = self.tabs.get(self.active)?.focused;
                self.agents(cx).into_iter().find(|agent| agent.key.1 == pane).map(|agent| agent.title().to_string())
            })
            .flatten();
        match name {
            Some(name) => format!("Send to {name}"),
            None => target.label().to_string(),
        }
    }

    /// The place for a comment, under the line it is about.
    fn comment_composer(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(field) = self.files.card.field.clone() else {
            return div().into_any_element();
        };
        div()
            .flex_none()
            .w_full()
            .pl(px(UNDER_TEXT))
            .pr(px(14.0))
            .py(px(4.0))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .pl(px(10.0))
                    .pr(px(6.0))
                    .py(px(6.0))
                    .border_l_2()
                    .border_color(theme.accent)
                    .bg(theme.accent.opacity(0.08))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(28.0))
                            .px(px(10.0))
                            .flex()
                            .items_center()
                            .rounded(px(7.0))
                            .bg(theme.chip)
                            .border_1()
                            .border_color(theme.accent.opacity(0.55))
                            .child(field),
                    )
                    .child(probe::named(
                        small_button("peek-comment-add", "Add", true, theme)
                            .tooltip(widgets::tip("Put the comment down", Some("Enter does the same"), None, theme))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.comment_down(window, cx))),
                        || "peek-comment-add".to_string(),
                    ))
                    .child(probe::named(
                        small_button("peek-comment-leave", "Cancel", false, theme)
                            .tooltip(widgets::tip("Let it go", Some("Esc does the same"), None, theme))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.comment_leave(window, cx))),
                        || "peek-comment-leave".to_string(),
                    )),
            )
            .into_any_element()
    }

    /// A comment that was put down, under its line, with a button to take it back.
    fn comment_row(&self, ix: usize, comment: &diff::Comment, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        div()
            .flex_none()
            .w_full()
            .pl(px(UNDER_TEXT))
            .pr(px(14.0))
            .py(px(3.0))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(px(8.0))
                    .pl(px(10.0))
                    .pr(px(6.0))
                    .py(px(5.0))
                    .border_l_2()
                    .border_color(theme.accent)
                    .bg(theme.accent.opacity(0.08))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .text_color(theme.text)
                            .child(SharedString::from(comment.said.clone())),
                    )
                    .child(probe::named(
                        div()
                            .id(("peek-comment-x", ix))
                            .size(px(18.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.pill_hover))
                            .active(|style| style.bg(theme.pill_active))
                            .child(glyph(assets::CLOSE, controls::ICON_SMALL, theme.text_faint))
                            .tooltip(widgets::tip("Take the comment back", None, None, theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.comment_remove(ix, cx))),
                        move || format!("peek-comment-x-{ix}"),
                    )),
            )
            .into_any_element()
    }

    /// In the header of the change: how many comments there are, the button that hands them to the agent in
    /// front (as the pane takes them), and the one that takes them all back.
    fn review_controls(&self, count: usize, target: Target, label: &str, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme.text_dim)
                    .child(format!("{count} comment{}", if count == 1 { "" } else { "s" })),
            )
            .child(probe::named(
                self.review_send_button("peek-review-send", target, label, cx),
                || "peek-review-send".to_string(),
            ))
            .child(probe::named(
                small_button("peek-review-discard", "Discard", false, theme)
                    .tooltip(widgets::tip("Take all the comments back", None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.review_discard(cx))),
                || "peek-review-discard".to_string(),
            ))
    }

    /// The button that hands the comments to the agent in front, or says that it cannot.
    fn review_send_button(
        &self,
        id: &'static str,
        target: Target,
        label: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui_kit::Div> {
        let theme = self.theme;
        let (help, more) = match target {
            Target::Agent => ("Hand the comments to the agent in front", "They are put on the line of that pane as one message, for you to add to and send"),
            Target::Line => ("Put the comments on the line in front", "They are not run: they wait there for you"),
            Target::Nowhere => ("The pane in front does not take them", "Bring an agent in front: it would run there as lines that are typed"),
        };
        small_button(id, label.to_string(), true, theme)
            .when(target == Target::Nowhere, |button| button.opacity(0.5))
            .tooltip(widgets::tip(help, Some(more), None, theme))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.review_send(window, cx)))
    }

    /// At the top of the changes: what was written, and the buttons that hand it over or take it back.
    fn review_banner(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let root = self.files.tree.as_ref()?.root();
        let review = self.files.card.review.as_ref().filter(|review| review.root == root)?;
        let count = review.comments.len();
        let mut files: Vec<&str> = review.comments.iter().map(|comment| comment.path.as_str()).collect();
        files.sort_unstable();
        files.dedup();
        let target = self.hunk_target(cx);
        let label = self.send_label(target, cx);
        let said = format!(
            "{count} comment{} in {} file{}",
            if count == 1 { "" } else { "s" },
            files.len(),
            if files.len() == 1 { "" } else { "s" }
        );
        Some(
            div()
                .flex_none()
                .mx(px(4.0))
                .my(px(4.0))
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .bg(theme.accent.opacity(0.08))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(div().text_size(px(12.0)).text_color(theme.text).child(said))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(probe::named(
                            self.review_send_button("review-send", target, &label, cx),
                            || "review-send".to_string(),
                        ))
                        .child(probe::named(
                            small_button("review-discard", "Discard", false, theme)
                                .tooltip(widgets::tip("Take all the comments back", None, None, theme))
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.review_discard(cx))),
                            || "review-discard".to_string(),
                        )),
                )
                .into_any_element(),
        )
    }

    // ---- the switch --------------------------------------------------------

    /// The two views of the panel at the right, as one row of choices in its head.
    pub(super) fn card_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let current = self.files.card.view;
        let changed = self.files.tree.as_ref().map_or(0, |tree| tree.changed());
        widgets::segments().bg(theme.chip).children(View::RIGHT.into_iter().map(|view| {
            let count = (view == View::Changes && changed > 0).then_some(changed);
            // The switch of the pane between Chat and Terminal (see `widgets::segment`), made to fit a head.
            probe::named(
                widgets::segment(("card-view", view as usize), view.label(), view == current, theme)
                    .h(px(22.0))
                    .px(px(10.0))
                    .justify_center()
                    .gap(px(4.0))
                    .when_some(count, |segment, count| {
                        segment.child(div().text_size(px(10.5)).text_color(theme.text_faint).child(count.to_string()))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.card_show(view, window, cx))),
                move || format!("card-{}", view.slug()),
            )
        }))
    }

    // ---- for the scripted runs ---------------------------------------------

    /// What a panel shows, in words, for the harness: the sessions of the panel at the left, or the view of the one at the
    /// right, which is the one that holds the review and the change that is looked at.
    pub(super) fn card_describe(&self, view: View, out: &mut String, cx: &gpui_kit::App) {
        out.push_str(&format!("card: {}\n", view.slug()));
        if view != View::Sessions {
            out.push_str(if self.files.live.listening() { "card live: listening\n" } else { "card live: on the timer\n" });
        }
        match view {
            View::Sessions => {
                if let Some(tree) = &self.files.tree {
                    let running = self.card_running(tree.root(), cx);
                    let told: Vec<String> =
                        running.iter().map(|agent| format!("{} ({})", agent.title(), agent.look.word())).collect();
                    out.push_str(&format!("sessions running: {}: {}\n", running.len(), told.join(", ")));
                }
                // What the agents have told of their limits: a line each, as the foot of the sessions has it.
                if self.machine.is_none() {
                    let (now, offset) = (limits::now(), sessions::utc_offset(SystemTime::now()));
                    for (name, told) in limits::shown().each() {
                        if let Some(said) = limits::said(told, now, offset) {
                            out.push_str(&format!("usage limits: {name}: {}\n", said.text()));
                        }
                    }
                }
                if let Some(spent) = &self.files.card.spend {
                    let spend = &spent.spend;
                    if let Some(trouble) = &spent.trouble {
                        out.push_str(&format!("usage: not told: {trouble}\n"));
                    } else if spend.all().total() > 0 {
                        out.push_str(&format!(
                            "usage: {} today, {} in {} days ({} sessions){}\n",
                            sessions::tokens_said(spend.today().total()),
                            self.spent_said(&spend.all()),
                            spend.days.len(),
                            spend.sessions,
                            if self.files.card.spend_open { ", open" } else { "" }
                        ));
                        let days: Vec<String> = spend
                            .days
                            .iter()
                            .map(|kinds| sessions::tokens_said(kinds.total()))
                            .collect();
                        out.push_str(&format!("usage days: {}\n", days.join(" ")));
                        for (root, kinds) in &spend.projects {
                            out.push_str(&format!("usage project: {} {}\n", projects::name_of(root), self.spent_said(kinds)));
                        }
                    }
                }
                if self.machine.is_some() && self.far.is_none() {
                    out.push_str("sessions earlier: not read over there\n");
                } else {
                    let earlier = self.files.tree.as_ref().and_then(|tree| self.earlier_all(tree.root(), cx));
                    let trouble = self.files.tree.as_ref().and_then(|tree| self.earlier_trouble(tree.root()));
                    match (earlier, trouble) {
                        (Some(_), Some(why)) => out.push_str(&format!("sessions earlier: trouble: {why}\n")),
                        (Some(earlier), None) => {
                            let digests = self.files.card.earlier.as_ref().map(|earlier| &earlier.digests);
                            let told: Vec<String> = earlier
                                .iter()
                                .map(|row| {
                                    let past = match row {
                                        Seen::File(past) => past,
                                        Seen::Said(told) => return format!("[{}] {}", told.agent, told.title_said()),
                                    };
                                    let digest = digests.and_then(|digests| digests.get(&past.id));
                                    let used = digest
                                        .and_then(|digest| digest.usage)
                                        .filter(|usage| usage.total() > 0)
                                        .map(|usage| format!(" {{{} tokens}}", sessions::tokens_said(usage.total())))
                                        .unwrap_or_default();
                                    let recap = digest
                                        .and_then(|digest| digest.recap.as_ref())
                                        .map(|recap| format!(" \u{21b3} {recap}"))
                                        .unwrap_or_default();
                                    let named = self.files.card.names.contains_key(&sessions::name_key(past.product, &past.id));
                                    format!(
                                        "[{}] {}{}{used}{recap}",
                                        past.product.name(),
                                        self.session_called(past),
                                        if named { " (named)" } else { "" },
                                    )
                                })
                                .collect();
                            out.push_str(&format!("sessions earlier: {}: {}\n", earlier.len(), told.join("; ")));
                            // When the rows that agents said they had are from, as the list says it.
                            let now = SystemTime::now();
                            let when: Vec<String> = earlier
                                .iter()
                                .filter_map(|row| match row {
                                    Seen::Said(told) => Some(told.when().map_or_else(|| "no time".to_string(), |at| sessions::ago(now, at))),
                                    Seen::File(_) => None,
                                })
                                .collect();
                            if !when.is_empty() {
                                out.push_str(&format!("sessions asked times: {}\n", when.join("; ")));
                            }
                            if let Some(shown) = self.files.tree.as_ref().and_then(|tree| self.asked_shown(tree.root()))
                                && shown.folded > 0
                            {
                                out.push_str(&format!("sessions folded: {}\n", shown.folded));
                            }
                        }
                        (None, _) => out.push_str("sessions earlier: reading\n"),
                    }
                    if let Some(tree) = &self.files.tree {
                        out.push_str(&self.asked_describe(tree.root()));
                    }
                }
            }
            View::Changes => {
                if let Some(tree) = &self.files.tree {
                    let counts = self.counted_now();
                    let told: Vec<String> = tree
                        .changes()
                        .iter()
                        .map(|change| {
                            let how = match counts.and_then(|counted| counted.count_of(change)) {
                                Some(count) if count.binary => " binary".to_string(),
                                Some(count) => format!(" +{} -{}", count.added, count.removed),
                                None => String::new(),
                            };
                            let notes = self
                                .files
                                .card
                                .review
                                .as_ref()
                                .filter(|review| review.root == tree.root())
                                .map_or(0, |review| review.comments.iter().filter(|c| c.path == change.path).count());
                            let notes = if notes > 0 { format!(" [{notes} comments]") } else { String::new() };
                            format!("{} {}{how}{notes}", change.path, change.mark.letter())
                        })
                        .collect();
                    out.push_str(&format!(
                        "changes: {}{}: {}\n",
                        tree.changed(),
                        if counts.is_some() { " (counted)" } else { "" },
                        told.join(", ")
                    ));
                    if tree.changed() == 0 {
                        out.push_str(&format!("changes state: {}\n", nothing_changed(self.in_repository(tree)).0));
                    }
                }
            }
            View::Files => {}
        }
        if view == View::Sessions {
            return;
        }
        if let Some(review) = &self.files.card.review {
            let told: Vec<String> =
                review.comments.iter().map(|comment| format!("{} {} \"{}\"", comment.path, comment.place(), comment.said)).collect();
            out.push_str(&format!("review: {}: {}\n", review.comments.len(), told.join("; ")));
        }
        if let Some(peek) = &self.files.card.peek {
            if peek.writing.is_some() {
                out.push_str("writing a comment\n");
            }
            out.push_str(&match &peek.state {
                Looked::Reading => format!("peek: {} reading\n", peek.path),
                Looked::Said(text) => format!("peek: {}: {text}\n", peek.path),
                Looked::Shown(shown) => {
                    let (added, removed) = shown.counts();
                    let target = self.hunk_target(cx);
                    format!(
                        "peek: {} {} +{added} -{removed}, {} hunk{}, scrolled {:.0}/{:.0}, button: {}, says {}{}\n",
                        peek.path,
                        peek.mark.letter(),
                        shown.hunks.len(),
                        if shown.hunks.len() == 1 { "" } else { "s" },
                        f32::from(peek.scroll.offset().y).abs(),
                        f32::from(peek.scroll.max_offset().y),
                        target.label(),
                        self.send_label(target, cx),
                        if peek.updated.is_some_and(|at| at.elapsed() < UPDATED_FOR) { ", updated" } else { "" },
                    )
                }
            });
        }
    }

    /// Whether a change is looked at, for the render.
    pub(super) fn card_peeking(&self) -> bool {
        self.files.card.peeking()
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_are_what_the_panel_at_the_right_shows_when_nothing_is_said_and_so_are_not_written() {
        assert_eq!(View::default(), View::Files);
        assert_eq!(View::Files.saved(), None);
        assert_eq!(View::Changes.saved().as_deref(), Some("changes"));
        // The sessions are not a view of the panel at the right: they are never written as one.
        assert_eq!(View::Sessions.saved(), None);
        for view in View::RIGHT {
            assert_eq!(View::from_saved(view.saved().as_deref()), view);
        }
        // Whatever a layout of another time says that is not a view of it is the files, and so is what an older Cursio wrote for
        // a card that showed the sessions: they have a panel of their own now.
        assert_eq!(View::from_saved(Some("rigs")), View::Files);
        assert_eq!(View::from_saved(Some("sessions")), View::Files);
        assert_eq!(View::from_saved(None), View::Files);
    }

    #[test]
    fn how_long_is_said_in_a_few_letters() {
        assert_eq!(short(0), "0s");
        assert_eq!(short(59), "59s");
        assert_eq!(short(60), "1m");
        assert_eq!(short(3599), "59m");
        assert_eq!(short(3600), "1h");
        assert_eq!(short(90_000), "25h");
    }

    #[test]
    fn a_piece_of_a_change_is_not_put_where_the_pane_does_not_keep_a_paste_in_one_piece() {
        assert_eq!(Target::Agent.label(), "Send to agent");
        assert_eq!(Target::Line.label(), "Put on the line");
        assert_eq!(Target::Nowhere.label(), "Not here");
    }

    #[test]
    fn a_list_that_moves_keeps_the_counts_of_the_files_that_are_as_they_were() {
        use crate::disk::Change;
        let change = |path: &str, mark| Change { path: path.to_string(), mark };
        let count = |added, removed| diff::Count { added, removed, binary: false };
        let counted = Counted::new(
            PathBuf::from("/project"),
            vec![change("a.rs", files::Mark::Modified), change("b.rs", files::Mark::Untracked)],
            HashMap::from([("a.rs".to_string(), count(3, 1)), ("b.rs".to_string(), count(10, 0))]),
        );
        // As they were counted: their counts.
        assert_eq!(counted.count_of(&change("a.rs", files::Mark::Modified)), Some(&count(3, 1)));
        assert_eq!(counted.count_of(&change("b.rs", files::Mark::Untracked)), Some(&count(10, 0)));
        // A file that is new to the list has none yet, and the rest keep theirs: no blank list while it is counted.
        assert_eq!(counted.count_of(&change("c.rs", files::Mark::Modified)), None);
        assert_eq!(counted.count_of(&change("a.rs", files::Mark::Modified)), Some(&count(3, 1)));
        // A file that git says another thing of (put in the index: it was new and is added) is counted again, and not
        // shown with what it had as another thing.
        assert_eq!(counted.count_of(&change("b.rs", files::Mark::Added)), None);
        // A file that git says nothing of any more has no row to show a count on, so it is not asked for; and one
        // that was listed and had no count (a folder that is new) has none.
        let folder = Counted::new(PathBuf::from("/project"), vec![change("new/", files::Mark::Untracked)], HashMap::new());
        assert_eq!(folder.count_of(&change("new/", files::Mark::Untracked)), None);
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
    fn a_computer_is_asked_for_its_agents_again_in_ten_minutes_and_one_that_was_not_reached_in_one_with_what_was_known_kept() {
        let at = Instant::now();
        let secs = Duration::from_secs;
        let cursor = asked::AskerTold {
            name: "Cursor Agent".into(),
            chat: "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- cursor-agent acp".into(),
            on_click: false,
        };
        // It said which agents it can be asked about: that is believed for ten minutes, to the second.
        let known = There::of(Ok(vec![cursor]), Vec::new(), "macmini", at);
        assert_eq!((known.askers.len(), known.said.is_none(), known.older), (1, true, false));
        assert!(!known.stale_after(secs(0)) && !known.stale_after(secs(599)) && known.stale_after(secs(600)));
        // It could not be reached: what was known stays, the panel says why, and it is not tried again every second but in a minute.
        let lost = There::of(Err("macmini did not answer".into()), known.askers.clone(), "macmini", at);
        assert_eq!((lost.askers.len(), lost.older), (1, false));
        assert_eq!(lost.said.as_deref(), Some("macmini did not answer"));
        assert!(!lost.stale_after(secs(1)) && !lost.stale_after(secs(59)) && lost.stale_after(secs(60)));
        // Nothing was known before, and nothing is now: no agent is asked about.
        assert!(There::of(Err("the connection was lost".into()), Vec::new(), "macmini", at).askers.is_empty());
        // A Cursio that does not know the question is an older one: one line for all its agents, none of them to ask, and
        // it is asked again in ten minutes (not sooner, for it will not know any better; not never, for it may be updated).
        let older = There::of(Err("this program does not know that question".into()), known.askers.clone(), "macmini", at);
        assert!(older.older && older.askers.is_empty());
        assert!(older.said.as_deref().is_some_and(|line| line.starts_with("Cursio on macmini is older than this one")));
        assert!(!older.stale_after(secs(599)) && older.stale_after(secs(600)));
    }

    #[test]
    fn earlier_sessions_are_grouped_by_the_calendar_day_of_the_one_who_looks() {
        // 2026-10-12 12:00:00 UTC, a Monday.
        let at = |secs: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
        let noon = 1_791_806_400;
        let now = at(noon);
        let hours = |count: u64| count * 3600;
        let day = |ago: u64, offset: i64| Day::of(now, at(noon - ago), offset);
        // This morning and a minute ago are today; the night before is yesterday, and so is the same hour a day back.
        assert_eq!(day(60, 0), Day::Today);
        assert_eq!(day(hours(11), 0), Day::Today);
        assert_eq!(day(hours(13), 0), Day::Yesterday);
        assert_eq!(day(hours(36), 0), Day::Yesterday);
        // Two to six days back is this week's, a week and more is older.
        assert_eq!(day(hours(36 + 1), 0), Day::ThisWeek);
        assert_eq!(day(hours(24 * 6), 0), Day::ThisWeek);
        assert_eq!(day(hours(24 * 7), 0), Day::Older);
        assert_eq!(day(hours(24 * 90), 0), Day::Older);
        // What is in the future (two clocks that differ) is today's.
        assert_eq!(Day::of(now, at(noon + hours(5)), 0), Day::Today);
        // At half past one in the night in Moscow (UTC+3) what was done at ten in the evening is yesterday's, though it is
        // three hours and a half old: the day is the one on the wall of the one who sits up, not 24 hours.
        let late = at(1_791_757_800); // 2026-10-12 01:30 on the clock of UTC+3 is 22:30 UTC the day before
        let before = at(1_791_745_200); // 22:00 on that wall, the 11th: 19:00 UTC
        assert_eq!(Day::of(late, before, 3 * 3600), Day::Yesterday);
        assert_eq!(Day::of(late, before, 0), Day::Today);
        // A file with no date at all (the epoch) is older, and is not a reason to panic.
        assert_eq!(Day::of(now, SystemTime::UNIX_EPOCH, 0), Day::Older);
    }

    #[test]
    fn the_headings_of_the_days_are_in_the_order_they_come_in_the_list() {
        let words: Vec<&str> = [Day::Today, Day::Yesterday, Day::ThisWeek, Day::Older].into_iter().map(Day::label).collect();
        assert_eq!(words, ["Today", "Yesterday", "Earlier this week", "Older"]);
    }

    #[test]
    fn the_tooltip_of_an_earlier_session_says_the_title_whole_and_then_what_else_there_is() {
        let title = "Refactor the session list so that the rows are grouped by the day on which the agent was last at work";
        // Nothing but a title: it, and what a click does.
        let (label, hint) = earlier_tip(title, title, false, None, None);
        assert_eq!(label, title);
        assert_eq!(hint, "Resume it: a new tab in its folder, where the agent carries on from it");
        // With what it used: two sentences.
        let used = sessions::Usage { fresh: 9_000, out: 3_100, cached: 40_000 };
        let (_, hint) = earlier_tip(title, title, false, None, Some(used));
        assert_eq!(
            hint,
            "Used 12k tokens (3.1k written, 9.0k read for the first time), and read 40k more from its cache. Resume it: a new tab in its folder, where the agent carries on from it"
        );
        // Named: the name is the label and what was asked first is under it; how it ended comes next, with a stop made.
        let (label, hint) = earlier_tip("Billing fix", title, true, Some("the tests pass"), None);
        assert_eq!(label, "Billing fix");
        assert!(hint.starts_with(&format!("First asked: {title}. It ended: the tests pass. Resume it")), "{hint}");
        // A sentence that has its stop is not given another.
        let (_, hint) = earlier_tip("x", "What now?", true, Some("Done\u{2026}"), None);
        assert!(hint.starts_with("First asked: What now? It ended: Done\u{2026} Resume it"), "{hint}");
    }

    #[test]
    fn a_path_that_is_too_long_is_cut_from_its_middle_so_that_its_start_and_its_end_stay() {
        // What fits is as it is.
        assert_eq!(middle("src/ui/", 20), "src/ui/");
        assert_eq!(middle("src/workspace/rail/panels/", 26), "src/workspace/rail/panels/");
        // Whole folders go from the middle, the first and the last stay.
        assert_eq!(middle("src/workspace/rail/panels/", 18), "src/\u{2026}/rail/panels/");
        assert_eq!(middle("src/workspace/rail/panels/", 13), "src/\u{2026}/panels/");
        assert_eq!(middle("a/b/c/d/e/f/", 9), "a/\u{2026}/e/f/");
        // Two folders have no middle to take: the letters of both ends stay, to the count asked for.
        assert_eq!(middle("a_very_long_folder_name/inside/", 12), "a_very\u{2026}side/");
        assert_eq!(middle("averyveryverylongfoldername/", 12).chars().count(), 12);
        assert_eq!(middle("averyveryverylongfoldername/", 12), "averyv\u{2026}name/");
        // The smallest room there is still gives something that is as long as it is asked to be, and no panic on any of it.
        for most in 0..30 {
            let cut = middle("src/workspace/rail/panels/", most);
            assert!(cut.chars().count() <= most.max(1), "{most}: {cut:?}");
        }
        assert_eq!(middle("src/workspace/", 1), "\u{2026}");
        // Letters that are more than a byte are cut as letters.
        assert_eq!(middle("\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}/\u{43a}\u{43e}\u{434}/\u{43c}\u{43e}\u{434}\u{443}\u{43b}\u{44c}/", 9).chars().count(), 9);
    }

    #[test]
    fn the_bar_of_a_change_has_a_cell_for_each_fifth_and_one_for_a_side_that_has_any_lines() {
        use Cell::{Added as A, Plain as P, Removed as R};
        assert_eq!(diff_cells(0, 0), [P; 5]);
        assert_eq!(diff_cells(10, 0), [A; 5]);
        assert_eq!(diff_cells(0, 3), [R; 5]);
        assert_eq!(diff_cells(47, 45), [A, A, A, R, R]);
        assert_eq!(diff_cells(50, 50), [A, A, R, R, R]);
        // A side with a line or two is not lost to the rounding: it has its cell, and the other side gives way.
        assert_eq!(diff_cells(1, 1000), [A, R, R, R, R]);
        assert_eq!(diff_cells(1000, 1), [A, A, A, A, R]);
        // Never more than five, never fewer than the sides there are.
        for added in 0..60 {
            for removed in 0..60 {
                let cells = diff_cells(added, removed);
                let (green, red) = (cells.iter().filter(|c| **c == A).count(), cells.iter().filter(|c| **c == R).count());
                assert!(green + red <= 5);
                assert_eq!(green > 0, added > 0, "{added} {removed}");
                assert_eq!(red > 0, removed > 0, "{added} {removed}");
            }
        }
    }

    #[test]
    fn a_folder_with_no_git_says_so_and_what_to_do_and_one_with_nothing_changed_says_that() {
        let (title, hint) = nothing_changed(true);
        assert_eq!((title, hint), ("Nothing has changed since the last commit", None));
        let (title, hint) = nothing_changed(false);
        assert_eq!(title, "This folder is not in a git repository");
        assert!(hint.is_some_and(|hint| hint.contains("git init")));
        assert!(!title.ends_with('.') && !title.contains('!'));
    }
}
