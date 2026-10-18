//! The checkpoints of the project in front, in a popover that hangs from the bar: the turns that agents took and that changed files,
//! the newest first, each with when it ended and what it changed. A click on a turn shows its files, a click on a file shows what the
//! turn did to it, and Restore puts the files back to what they were before the turn, after saying what that would do. It never
//! writes over what somebody changed since the turn (the Undo of a chat is the same, and uses the same words: `chat_checkpoint`), and
//! it does not start while an agent is at work in the project, since the files would be moving under it.
//!
//! What a checkpoint is, is `checkpoint`. Reading and writing are git's, on another thread, and go through `Asks`, so that the popover
//! can be drawn and clicked in a test over stand-ins and nothing of this Mac is looked at. A checkpoint keeps no prompt, so a turn is
//! told by its number, when it ended and the files it changed.

use super::*;
use crate::chat_checkpoint::{self, Reading};
use crate::checkpoint::{self, ChangeKind, Checkpoint, FileChange, Report};
use crate::diff;
use gpui_kit::{AnyElement, FontWeight};

/// How many turns the list names: the older ones are for `cursio checkpoint list`.
const MOST_TURNS: usize = 25;
/// How many files of a turn are named before the list says how many more there are.
const MOST_FILES: usize = 12;
/// How many lines of a file's change are drawn.
const MOST_LINES: usize = 60;
/// How wide the popover is, and how much of the window's height it leaves to the bar and the margin under it.
const WIDTH: f32 = 480.0;
const MARGIN: f32 = 24.0;

/// A turn by where its checkpoints are kept: the scope (a pane, or a chat) and its number there.
type Key = (String, u32);

/// A turn of the list: the two checkpoints that bound it, and what it changed (none when git could not say).
#[derive(Clone, Debug, PartialEq)]
struct Row {
    scope: String,
    n: u32,
    start: Checkpoint,
    end: Checkpoint,
    files: Option<Vec<FileChange>>,
}

fn key_of(row: &Row) -> Key {
    (row.scope.clone(), row.n)
}

/// What reading the checkpoints came to.
#[derive(Clone, Debug, PartialEq)]
struct Turns {
    /// The newest first, no more than `MOST_TURNS`.
    rows: Vec<Row>,
    /// How many turns that changed no files were left out of the list.
    quiet: usize,
    /// Why checkpoints are not being made in the project, when git was told so: it is too big.
    off: Option<String>,
}

/// What the popover has of the list.
#[derive(Clone, Debug, PartialEq)]
enum Listing {
    Reading,
    Read(Turns),
    Failed(String),
}

/// What is shown of the change a file of the open turn made.
#[derive(Clone, Debug, PartialEq)]
enum Patch {
    None,
    Reading(Key, usize),
    Ready(Key, usize, diff::Diff),
    Failed(Key, usize, String),
}

/// How putting a turn back is going.
#[derive(Clone, Debug, PartialEq)]
enum Restore {
    /// Nothing is being put back.
    Idle,
    /// Git is asked what putting the turn back would do.
    Reading(Key),
    /// What it would do; the person says yes or no. Boxed because the reading is much larger than the other states.
    Asked(Key, Box<Reading>),
    /// The files are being written.
    Writing(Key),
    /// What was done, in a line, and the way back from it when it wrote anything.
    Done(Key, String, Option<Box<(Checkpoint, Checkpoint)>>),
    /// Why it could not be done.
    Failed(Key, String),
}

/// What the popover asks of git. Plain functions, so that a test gives it others that read nothing.
#[derive(Clone, Copy)]
struct Asks {
    /// The turns of the project that changed files.
    list: fn(&Path) -> Result<Turns, String>,
    /// What the turn did to one of its files.
    patch: fn(&Path, &Row, &FileChange) -> Result<diff::Diff, String>,
    /// What putting the turn back would do now.
    plan: fn(&Path, &Row) -> Result<Reading, String>,
    /// Puts it back, leaving what was changed since.
    restore: fn(&Path, &Reading) -> Result<Report, String>,
    /// Takes back what a restore did.
    bring_back: fn(&Path, &(Checkpoint, Checkpoint)) -> Result<Report, String>,
}

impl Asks {
    const GIT: Asks = Asks { list: read_turns, patch: read_patch, plan: read_plan, restore: write_back, bring_back: write_again };
}

/// The turns of a project that ended and changed files, from the refs git keeps. This asks git a few times for each turn: it is for
/// another thread than the window's.
fn read_turns(root: &Path) -> Result<Turns, String> {
    let scopes = checkpoint::scopes(root).map_err(|error| error.to_string())?;
    let mut ended = Vec::new();
    for scope in scopes {
        for turn in checkpoint::turns(root, &scope).map_err(|error| error.to_string())? {
            if let (Some(start), Some(end)) = (turn.start, turn.end) {
                ended.push((scope.clone(), turn.n, start, end));
            }
        }
    }
    // The newest first: by when it ended, and among those that ended in the same second by where it stands.
    ended.sort_by(|a, b| (b.3.at, &b.0, b.1).cmp(&(a.3.at, &a.0, a.1)));
    let (mut rows, mut quiet) = (Vec::new(), 0);
    for (scope, n, start, end) in ended {
        if rows.len() >= MOST_TURNS {
            break;
        }
        let files = checkpoint::turn_diff(root, &start.tree, &end.tree).ok();
        match files {
            Some(ref changed) if changed.is_empty() => quiet += 1,
            files => rows.push(Row { scope, n, start, end, files }),
        }
    }
    Ok(Turns { rows, quiet, off: checkpoint::why_off(root) })
}

fn read_patch(root: &Path, row: &Row, change: &FileChange) -> Result<diff::Diff, String> {
    let text = checkpoint::patch(root, &row.start.tree, &row.end.tree, change).map_err(|error| error.to_string())?;
    Ok(diff::parse(&text))
}

fn read_plan(root: &Path, row: &Row) -> Result<Reading, String> {
    chat_checkpoint::read(&chat_checkpoint::Turn { root: root.to_path_buf(), scope: row.scope.clone(), n: row.n })
}

/// Puts the files back, and not the ones that were changed since: none is named to be overwritten.
fn write_back(root: &Path, plan: &Reading) -> Result<Report, String> {
    chat_checkpoint::undo(root, &plan.start, &plan.end, &[])
}

fn write_again(root: &Path, back: &(Checkpoint, Checkpoint)) -> Result<Report, String> {
    chat_checkpoint::undo(root, &back.0, &back.1, &[])
}

// ---- the words -------------------------------------------------------------------------------------------------------

/// What a file is called: the last part of its path.
fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// "3 files", "1 file".
fn count_words(count: usize) -> String {
    format!("{count} {}", chat_checkpoint::files(count))
}

/// The files of a turn in a line: the names of the first two, and how many more there are.
fn files_line(files: &[FileChange]) -> String {
    let named: Vec<&str> = files.iter().take(2).map(|change| base(&change.path)).collect();
    match files.len().saturating_sub(2) {
        0 => named.join(", "),
        more => format!("{}, and {more} more", named.join(", ")),
    }
}

/// Where a turn was taken, in words: a pane of the window, or a chat.
fn scope_words(scope: &str) -> String {
    if let Some(pane) = scope.strip_prefix("pane-") {
        format!("pane {pane}")
    } else if scope.starts_with("chat-") {
        "chat".to_string()
    } else {
        scope.to_string()
    }
}

/// What a turn is called in the list: its number, and where it was taken when the list has turns of more than one place.
fn title_of(row: &Row, places: usize) -> String {
    if places > 1 { format!("Turn {} \u{b7} {}", row.n, scope_words(&row.scope)) } else { format!("Turn {}", row.n) }
}

/// How long ago, as the sessions say it: "just now", "5m ago", "2h ago", "yesterday".
fn ago_words(now: i64, at: i64) -> String {
    let moment = |seconds: i64| std::time::UNIX_EPOCH + Duration::from_secs(seconds.max(0) as u64);
    crate::sessions::ago(moment(now), moment(at))
}

/// What putting a turn back would do, a line for each kind of thing: the question before it is done.
fn plan_lines(reading: &Reading) -> Vec<String> {
    let mut lines = Vec::new();
    let (put, taken, kept, left) = (reading.put_back.len(), reading.delete.len(), reading.conflicts.len(), reading.left);
    if put > 0 {
        lines.push(format!("Puts {} back to what {} before the turn", count_words(put), if put == 1 { "it was" } else { "they were" }));
    }
    if taken > 0 {
        lines.push(format!("Takes away {} that the turn made", count_words(taken)));
    }
    if kept > 0 {
        lines.push(format!("Keeps {} that you changed since the turn", count_words(kept)));
    }
    if left > 0 {
        lines.push(format!("Leaves {} that cannot be put back", count_words(left)));
    }
    if lines.is_empty() {
        lines.push("The files are as they were before the turn".to_string());
    }
    lines
}

// ---- the popover -----------------------------------------------------------------------------------------------------

/// What the popover tells the window.
pub(super) enum CheckpointsEvent {
    /// Put it away.
    Close,
    /// Go to the setting that keeps checkpoints.
    Settings,
}

impl EventEmitter<CheckpointsEvent> for CheckpointsView {}

pub(super) struct CheckpointsView {
    theme: Theme,
    mono: SharedString,
    root: PathBuf,
    /// The project's name, in the head.
    project: String,
    /// Whether the config keeps checkpoints of new turns.
    keeps: bool,
    /// How many agents are at work in the project: files are not put back under them.
    busy: usize,
    /// Where the popover hangs: the bar's height, and a little more.
    top: f32,
    list: Listing,
    /// The turn that is open, and the file of it whose change is shown.
    open: Option<Key>,
    file: usize,
    patch: Patch,
    restore: Restore,
    asks: Asks,
    focus: FocusHandle,
    scroll: ScrollHandle,
    reading: Option<Task<()>>,
    reading_patch: Option<Task<()>>,
    restoring: Option<Task<()>>,
}

impl CheckpointsView {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        root: PathBuf,
        keeps: bool,
        busy: usize,
        top: f32,
        theme: Theme,
        mono: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self::with(root, keeps, busy, top, theme, mono, Asks::GIT, cx);
        view.read(cx);
        window.focus(&view.focus, cx);
        view
    }

    #[allow(clippy::too_many_arguments)]
    fn with(root: PathBuf, keeps: bool, busy: usize, top: f32, theme: Theme, mono: SharedString, asks: Asks, cx: &mut Context<Self>) -> Self {
        CheckpointsView {
            theme,
            mono,
            project: projects::name_of(&root),
            root,
            keeps,
            busy,
            top,
            list: Listing::Reading,
            open: None,
            file: 0,
            patch: Patch::None,
            restore: Restore::Idle,
            asks,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            reading: None,
            reading_patch: None,
            restoring: None,
        }
    }

    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    /// How many agents are at work in the project now. Putting files back waits for them: what was asked already is let be.
    pub(super) fn set_busy(&mut self, busy: usize, cx: &mut Context<Self>) {
        if busy != self.busy {
            self.busy = busy;
            cx.notify();
        }
    }

    /// Asks git for the turns, away from the window. What is shown stays until the answer comes.
    fn read(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.list, Listing::Read(_)) {
            self.list = Listing::Reading;
        }
        let (root, list) = (self.root.clone(), self.asks.list);
        self.reading = Some(cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { list(&root) }).await;
            let _ = this.update(cx, |this, cx| {
                this.list = match found {
                    Ok(turns) => Listing::Read(turns),
                    Err(why) => Listing::Failed(why),
                };
                this.reading = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn rows(&self) -> &[Row] {
        match &self.list {
            Listing::Read(turns) => &turns.rows,
            _ => &[],
        }
    }

    fn row_of(&self, key: &Key) -> Option<&Row> {
        self.rows().iter().find(|row| key_of(row) == *key)
    }

    /// A click on a turn: its files, or put away when it is open already.
    fn toggle(&mut self, key: Key, cx: &mut Context<Self>) {
        if self.open.as_ref() == Some(&key) {
            self.open = None;
            self.patch = Patch::None;
            self.reading_patch = None;
        } else {
            self.open = Some(key);
            self.patch = Patch::None;
            self.show_file(0, cx);
        }
        cx.notify();
    }

    /// Shows what the open turn did to its file number `at`, asked of git on another thread.
    fn show_file(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(key) = self.open.clone() else { return };
        let Some(row) = self.row_of(&key).cloned() else { return };
        let Some(change) = row.files.as_ref().and_then(|files| files.get(at)).cloned() else {
            self.patch = Patch::None;
            return;
        };
        self.file = at;
        self.patch = Patch::Reading(key.clone(), at);
        let (root, patch) = (self.root.clone(), self.asks.patch);
        self.reading_patch = Some(cx.spawn(async move |this, cx| {
            let said = cx.background_executor().spawn(async move { patch(&root, &row, &change) }).await;
            let _ = this.update(cx, |this, cx| {
                // The person may have gone to another file or another turn while git was asked: what came is not put over that.
                if matches!(&this.patch, Patch::Reading(waiting, ix) if *waiting == key && *ix == at) {
                    this.patch = match said {
                        Ok(change) => Patch::Ready(key, at, change),
                        Err(why) => Patch::Failed(key, at, why),
                    };
                    this.reading_patch = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    /// "Restore": what putting the turn back would do is read first, and shown.
    fn ask_restore(&mut self, key: Key, cx: &mut Context<Self>) {
        if self.busy > 0 || matches!(self.restore, Restore::Reading(_) | Restore::Writing(_)) {
            return;
        }
        let Some(row) = self.row_of(&key).cloned() else { return };
        self.restore = Restore::Reading(key.clone());
        let (root, plan) = (self.root.clone(), self.asks.plan);
        self.restoring = Some(cx.spawn(async move |this, cx| {
            let said = cx.background_executor().spawn(async move { plan(&root, &row) }).await;
            let _ = this.update(cx, |this, cx| {
                if matches!(&this.restore, Restore::Reading(waiting) if *waiting == key) {
                    this.restore = match said {
                        Ok(reading) => Restore::Asked(key, Box::new(reading)),
                        Err(why) => Restore::Failed(key, why),
                    };
                    this.restoring = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    /// "Put back": the files are written, except those that were changed since the turn.
    fn restore_now(&mut self, cx: &mut Context<Self>) {
        let Restore::Asked(key, reading) = &self.restore else { return };
        // An agent that began to work while the question was open: the files are not moved under it.
        if self.busy > 0 || reading.would_write(false) == 0 {
            return;
        }
        let (key, reading) = (key.clone(), reading.clone());
        self.restore = Restore::Writing(key.clone());
        let (root, restore) = (self.root.clone(), self.asks.restore);
        self.restoring = Some(cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { restore(&root, &reading) }).await;
            let _ = this.update(cx, |this, cx| {
                this.restore = match done {
                    Ok(report) => Restore::Done(key, chat_checkpoint::done_words(&report, false), chat_checkpoint::way_back(&report)),
                    Err(why) => Restore::Failed(key, why),
                };
                this.restoring = None;
                // What the files are now is for the next question, and what the turn changed is not read again.
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// "Undo this": what the restore did is taken back, from the checkpoints it made around itself.
    fn bring_back(&mut self, cx: &mut Context<Self>) {
        let Restore::Done(key, _, Some(back)) = &self.restore else { return };
        if self.busy > 0 {
            return;
        }
        let (key, back) = (key.clone(), back.clone());
        self.restore = Restore::Writing(key.clone());
        let (root, again) = (self.root.clone(), self.asks.bring_back);
        self.restoring = Some(cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { again(&root, &back) }).await;
            let _ = this.update(cx, |this, cx| {
                this.restore = match done {
                    Ok(report) => Restore::Done(key, chat_checkpoint::done_words(&report, true), None),
                    Err(why) => Restore::Failed(key, why),
                };
                this.restoring = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// "Cancel", or "Close" on what was said: nothing is being put back.
    fn let_go(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.restore, Restore::Writing(_) | Restore::Reading(_)) {
            self.restore = Restore::Idle;
            cx.notify();
        }
    }

    /// What the popover shows, in words, for a test and for a script (`Workspace::describe` has it while the popover is open).
    pub(super) fn describe(&self) -> String {
        let mut said = String::new();
        match &self.list {
            Listing::Reading => said.push_str("list: reading\n"),
            Listing::Failed(why) => said.push_str(&format!("list: failed ({why})\n")),
            Listing::Read(turns) => {
                said.push_str(&format!("list: {} turns, {} that changed no files, off: {:?}\n", turns.rows.len(), turns.quiet, turns.off));
                if turns.rows.is_empty() && self.keeps {
                    said.push_str(&format!("empty: {}\n", empty_words(turns.quiet)));
                }
                for row in &turns.rows {
                    let files = row.files.as_ref().map_or("?".to_string(), |files| files.len().to_string());
                    said.push_str(&format!("  {}#{} {files} files{}\n", row.scope, row.n, if self.open.as_ref() == Some(&key_of(row)) { " (open)" } else { "" }));
                }
            }
        }
        said.push_str(&format!("patch: {}\nrestore: {}\nbusy: {}\nkeeps: {}\n", patch_word(&self.patch), restore_word(&self.restore), self.busy, self.keeps));
        said
    }
}

/// What is being done about the change of a file, in a line that a test or a script can look for.
fn patch_word(patch: &Patch) -> String {
    match patch {
        Patch::None => "none".to_string(),
        Patch::Reading(key, at) => format!("reading {}#{} file {}", key.0, key.1, at + 1),
        Patch::Ready(key, at, change) => {
            let (added, removed) = change.counts();
            format!("ready {}#{} file {} +{added} -{removed}", key.0, key.1, at + 1)
        }
        Patch::Failed(key, at, why) => format!("failed {}#{} file {} ({why})", key.0, key.1, at + 1),
    }
}

/// How putting a turn back is going, in a line that a test or a script can look for.
fn restore_word(restore: &Restore) -> String {
    match restore {
        Restore::Idle => "idle".to_string(),
        Restore::Reading(key) => format!("reading {}#{}", key.0, key.1),
        Restore::Asked(key, reading) => format!("asked {}#{}: {}", key.0, key.1, plan_lines(reading).join(" / ")),
        Restore::Writing(key) => format!("writing {}#{}", key.0, key.1),
        Restore::Done(key, said, back) => format!("done {}#{}: {said}{}", key.0, key.1, if back.is_some() { " (can be undone)" } else { "" }),
        Restore::Failed(key, why) => format!("failed {}#{}: {why}", key.0, key.1),
    }
}

// ---- what is drawn ----------------------------------------------------------------------------------------------------

impl CheckpointsView {
    fn quiet_line(&self, text: impl Into<SharedString>) -> gpui_kit::Div {
        div().text_size(px(11.5)).text_color(self.theme.text_faint).child(text.into())
    }

    /// What is drawn when there is no list: a word, a line under it, and when one thing can be done about it, that.
    fn message(&self, title: &'static str, hint: String, action: Option<AnyElement>) -> AnyElement {
        let theme = self.theme;
        div()
            .w_full()
            .px(px(16.0))
            .py(px(22.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.0))
            .child(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(title))
            .child(div().text_size(px(12.0)).text_color(theme.text_dim).text_center().child(SharedString::from(hint)))
            .children(action.map(|action| div().pt(px(6.0)).child(action)))
            .into_any_element()
    }

    /// What is drawn when there is nothing to list and nothing to do about it: one line, with no second line under it.
    fn one_line(&self, text: String) -> AnyElement {
        let line = div()
            .w_full()
            .px(px(16.0))
            .py(px(22.0))
            .flex()
            .justify_center()
            .text_size(px(13.0))
            .text_color(self.theme.text_dim)
            .child(SharedString::from(text));
        probe::named(line, || "checkpoints-empty".to_string()).into_any_element()
    }

    fn settings_button(&self, cx: &mut Context<Self>) -> AnyElement {
        probe::named(
            widgets::button("checkpoints-settings", "Open Settings", widgets::Kind::Secondary, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(CheckpointsEvent::Settings))),
            || "checkpoints-settings".to_string(),
        )
        .into_any_element()
    }

    fn head(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        div()
            .h(px(36.0))
            .px(px(8.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(glyph(assets::HISTORY, controls::ICON, theme.text_dim))
            .child(div().flex_none().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child("Checkpoints"))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(self.project.clone())))
            .child(probe::named(
                widgets::round_button("checkpoints-close", assets::CLOSE, theme, 22.0)
                    .tooltip(widgets::tip("Close", None, Some("Esc".to_string()), theme))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(CheckpointsEvent::Close))),
                || "checkpoints-close".to_string(),
            ))
            .into_any_element()
    }

    fn body(&self, now: i64, room: f32, cx: &mut Context<Self>) -> AnyElement {
        let content: Vec<AnyElement> = match &self.list {
            Listing::Reading => vec![self.message("Reading the checkpoints\u{2026}", "Git is asked what it kept of the turns.".to_string(), None)],
            Listing::Failed(why) => vec![self.message("The checkpoints could not be read", why.clone(), None)],
            Listing::Read(turns) if turns.rows.is_empty() && !self.keeps => vec![self.message(
                "Checkpoints are off",
                "Turn on Keep checkpoints to save each turn, so its files can be put back.".to_string(),
                Some(self.settings_button(cx)),
            )],
            Listing::Read(turns) if turns.rows.is_empty() => vec![self.one_line(empty_words(turns.quiet))],
            Listing::Read(turns) => self.turn_rows(turns, now, cx),
        };
        let area = div()
            .id("checkpoints-body")
            .max_h(px(room))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .children(content);
        div().relative().flex().flex_col().child(area.into_any_element()).into_any_element()
    }

    fn turn_rows(&self, turns: &Turns, now: i64, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let places = turns.rows.iter().map(|row| row.scope.as_str()).collect::<HashSet<_>>().len();
        let mut drawn = Vec::new();
        for (ix, row) in turns.rows.iter().enumerate() {
            drawn.push(self.turn_head(ix, row, places, now, cx));
            if self.open.as_ref() == Some(&key_of(row)) {
                drawn.push(self.turn_detail(ix, row, cx));
            }
        }
        drawn
    }

    fn turn_head(&self, ix: usize, row: &Row, places: usize, now: i64, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let key = key_of(row);
        let open = self.open.as_ref() == Some(&key);
        let (count, line) = match &row.files {
            Some(files) => (count_words(files.len()), files_line(files)),
            None => ("Unknown".to_string(), "Git could not say what it changed".to_string()),
        };
        let head = div()
            .id(("checkpoint-turn", ix))
            .w_full()
            .px(px(8.0))
            .py(px(6.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .rounded(px(crate::design::R_SMALL))
            .cursor_pointer()
            .hover(|style| style.bg(theme.pill_hover))
            .when(open, |head| head.bg(theme.pill_active))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle(key.clone(), cx)))
            .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, controls::ICON_SMALL, theme.text_faint))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(title_of(row, places))),
                    )
                    .child(div().truncate().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(line))),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(1.0))
                    .child(div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(count)))
                    .child(div().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(ago_words(now, row.end.at)))),
            );
        probe::named(head, move || format!("checkpoint-turn-{}", ix + 1)).into_any_element()
    }

    /// What is under an open turn: its files, the change of the one that is chosen, and the way to put the turn back.
    fn turn_detail(&self, ix: usize, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let mut detail = div().w_full().flex().flex_col().gap(px(6.0)).pl(px(28.0)).pr(px(8.0)).pb(px(10.0));
        match &row.files {
            None => detail = detail.child(self.quiet_line("Git could not say what this turn changed.")),
            Some(files) => {
                for (at, change) in files.iter().take(MOST_FILES).enumerate() {
                    detail = detail.child(self.file_row(ix, at, change, cx));
                }
                if files.len() > MOST_FILES {
                    detail = detail.child(self.quiet_line(format!("and {} more", files.len() - MOST_FILES)));
                }
            }
        }
        detail.children(self.patch_block()).child(self.restore_area(ix, row, cx)).into_any_element()
    }

    fn file_row(&self, turn: usize, at: usize, change: &FileChange, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let chosen = at == self.file;
        let tone = match change.kind {
            ChangeKind::Added => theme.ok,
            ChangeKind::Deleted => theme.danger,
            _ => theme.text_dim,
        };
        let path = match &change.from {
            Some(from) => format!("{} (was {})", change.path, from),
            None => change.path.clone(),
        };
        let row = div()
            .id(("checkpoint-file", turn * 1000 + at))
            .w_full()
            .h(px(24.0))
            .px(px(6.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .rounded(px(crate::design::R_SMALL))
            .cursor_pointer()
            .hover(|style| style.bg(theme.pill_hover))
            .when(chosen, |row| row.bg(theme.chip))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.show_file(at, cx)))
            .child(
                div()
                    .w(px(12.0))
                    .flex_none()
                    .text_size(px(11.0))
                    .font_family(self.mono.clone())
                    .text_color(tone)
                    .child(change.kind.letter().to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.0))
                    .text_color(if chosen { theme.text } else { theme.text_dim })
                    .child(SharedString::from(path)),
            );
        probe::named(row, move || format!("checkpoint-file-{}-{}", turn + 1, at + 1)).into_any_element()
    }

    /// The change that the chosen file of the open turn made, as lines of a diff.
    fn patch_block(&self) -> Option<AnyElement> {
        let theme = self.theme;
        let block = || div().w_full().rounded(px(6.0)).bg(theme.chip).p(px(6.0)).flex().flex_col().overflow_hidden();
        let said = |text: String, color: Hsla| block().child(div().text_size(px(11.5)).text_color(color).child(SharedString::from(text)));
        match &self.patch {
            Patch::None => None,
            Patch::Reading(..) => Some(said("Reading the change\u{2026}".to_string(), theme.text_faint).into_any_element()),
            Patch::Failed(_, _, why) => Some(said(why.clone(), theme.danger).into_any_element()),
            Patch::Ready(_, _, change) if change.binary => Some(said("Not text: git says only that it differs.".to_string(), theme.text_faint).into_any_element()),
            Patch::Ready(_, _, change) if change.is_empty() => Some(said("No line changed: the file's mode did.".to_string(), theme.text_faint).into_any_element()),
            Patch::Ready(_, _, change) => {
                let mut lines = Vec::new();
                let mut left = MOST_LINES;
                let total: usize = change.hunks.iter().map(|hunk| hunk.lines.len() + 1).sum();
                'hunks: for hunk in &change.hunks {
                    for (at, line) in std::iter::once(None).chain(hunk.lines.iter().map(Some)).enumerate() {
                        if left == 0 {
                            break 'hunks;
                        }
                        left -= 1;
                        lines.push(self.diff_line(hunk.head.as_str(), line, at));
                    }
                }
                let shown = MOST_LINES.min(total);
                let rest = total - shown;
                Some(block().children(lines).children((rest > 0).then(|| self.quiet_line(format!("and {rest} more lines: the rest is in the Changes panel and in git")))).into_any_element())
            }
        }
    }

    /// A line of a change: the head of its hunk (`line` is none), or one of its lines, coloured by what it did.
    fn diff_line(&self, head: &str, line: Option<&diff::Line>, at: usize) -> AnyElement {
        let theme = self.theme;
        let (text, color, fill) = match line {
            None => (head.to_string(), theme.text_faint, None),
            Some(line) => {
                let (sign, color, fill) = match line.side {
                    diff::Side::Added => ('+', theme.ok, Some(theme.ok.opacity(0.10))),
                    diff::Side::Removed => ('-', theme.danger, Some(theme.danger.opacity(0.10))),
                    diff::Side::Context => (' ', theme.text_dim, None),
                    diff::Side::Note => (' ', theme.text_faint, None),
                };
                (format!("{sign}{}", line.text.replace('\t', "    ")), color, fill)
            }
        };
        div()
            .id(("checkpoint-line", at))
            .w_full()
            .px(px(4.0))
            .truncate()
            .text_size(px(11.0))
            .font_family(self.mono.clone())
            .text_color(color)
            .when_some(fill, |line, fill| line.bg(fill))
            .child(SharedString::from(text))
            .into_any_element()
    }

    /// The way to put a turn back, and where it stands: the button, the question and its two answers, what was done and the way to
    /// undo that, or why it could not be done.
    fn restore_area(&self, ix: usize, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let key = key_of(row);
        let here = |other: &Key| *other == key;
        let said = |text: String, color: Hsla| div().text_size(px(12.0)).text_color(color).child(SharedString::from(text));
        let buttons = || div().flex().items_center().gap(px(8.0));
        let mut area = div().w_full().flex().flex_col().gap(px(6.0)).pt(px(4.0));
        match &self.restore {
            Restore::Reading(other) if here(other) => area = area.child(said("Reading what it would change\u{2026}".to_string(), theme.text_faint)),
            Restore::Writing(other) if here(other) => area = area.child(said("Putting the files back\u{2026}".to_string(), theme.text_faint)),
            Restore::Asked(other, reading) if here(other) => {
                for line in plan_lines(reading) {
                    area = area.child(said(line, theme.text_dim));
                }
                // An agent that began to work while the question was open: the files are not put back under it.
                if self.busy > 0 {
                    area = area.child(said(
                        format!("{} at work in this project now: put the files back when it is done.", if self.busy == 1 { "An agent is" } else { "Agents are" }),
                        theme.warn,
                    ));
                }
                let writes = reading.would_write(false) > 0 && self.busy == 0;
                let cancel = probe::named(
                    widgets::button("checkpoint-restore-cancel", if writes { "Cancel" } else { "Close" }, widgets::Kind::Secondary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.let_go(cx))),
                    || "checkpoint-restore-cancel".to_string(),
                );
                let confirm = writes.then(|| {
                    probe::named(
                        widgets::button("checkpoint-restore-confirm", "Put back", widgets::Kind::Primary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.restore_now(cx))),
                        || "checkpoint-restore-confirm".to_string(),
                    )
                });
                area = area.child(buttons().children(confirm).child(cancel));
            }
            Restore::Done(other, line, back) if here(other) => {
                area = area.child(said(line.clone(), theme.ok));
                if back.is_some() {
                    area = area.child(buttons().child(probe::named(
                        widgets::button("checkpoint-restore-undo", "Undo this", widgets::Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.bring_back(cx))),
                        || "checkpoint-restore-undo".to_string(),
                    )));
                }
            }
            Restore::Failed(other, why) if here(other) => {
                area = area.child(said(why.clone(), theme.danger)).child(buttons().child(probe::named(
                    widgets::button("checkpoint-restore-cancel", "Close", widgets::Kind::Secondary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.let_go(cx))),
                    || "checkpoint-restore-cancel".to_string(),
                )));
            }
            _ if self.busy > 0 => {
                area = area.child(said(
                    format!("{} at work in this project: put the files back when it is done, or stop it first.", if self.busy == 1 { "An agent is" } else { "Agents are" }),
                    theme.warn,
                ));
            }
            _ => {
                area = area.child(buttons().child(probe::named(
                    widgets::button(("checkpoint-restore", ix), "Restore", widgets::Kind::Secondary, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ask_restore(key.clone(), cx))),
                    move || format!("checkpoint-restore-{}", ix + 1),
                )));
            }
        }
        area.into_any_element()
    }

    /// What is under the list: how it is to be read, and what is left out of it.
    fn foot(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut lines: Vec<String> = Vec::new();
        let mut settings = false;
        if let Listing::Read(turns) = &self.list {
            if !turns.rows.is_empty() {
                lines.push("Restore puts the files of a turn back as they were before it. Files you changed since are kept.".to_string());
            }
            if turns.quiet > 0 && !turns.rows.is_empty() {
                lines.push(format!("{} of this project changed no files and {} not listed.", count_turns(turns.quiet), if turns.quiet == 1 { "is" } else { "are" }));
            }
            if let Some(why) = &turns.off {
                lines.push(format!("Not kept here: {why}"));
            }
            if !self.keeps && !turns.rows.is_empty() {
                lines.push("Checkpoints are off, so new turns are not kept.".to_string());
                settings = true;
            }
        }
        div()
            .w_full()
            .px(px(10.0))
            .pt(px(6.0))
            .pb(px(4.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .children(lines.into_iter().map(|line| self.quiet_line(line)))
            .children(settings.then(|| div().flex().child(self.settings_button(cx))))
            .into_any_element()
    }
}

/// "1 turn", "3 turns".
fn count_turns(count: usize) -> String {
    format!("{count} {}", if count == 1 { "turn" } else { "turns" })
}

/// The one line of a list with no turn in it. A project whose turns changed no files says so in the same line, and not in a second one
/// that takes back the first ("No turns yet" over "1 turn changed no files" said that there were none and that there was one).
fn empty_words(quiet: usize) -> String {
    match quiet {
        0 => "Nothing to put back yet".to_string(),
        quiet => format!("Nothing to put back yet \u{b7} {} changed no files", count_turns(quiet)),
    }
}

impl Render for CheckpointsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let viewport = crate::scale::viewport(window);
        let size = (f32::from(viewport.width), f32::from(viewport.height));
        let now = crate::schedule_words::unix_now();
        // What the list may have of the height: the rest of the window under the bar, less the head, the foot and a margin.
        let room = (size.1 - self.top - 120.0 - MARGIN).clamp(120.0, 460.0);
        let rows = vec![self.head(cx), self.body(now, room, cx), self.foot(cx)];
        let this = cx.entity();
        let dismiss: widgets::MenuDismiss = Rc::new(move |_, cx| this.update(cx, |_, cx| cx.emit(CheckpointsEvent::Close)));
        popover_kit::overlay("checkpoints", &self.focus, (size.0 - WIDTH - 10.0, self.top), size, WIDTH, room + 120.0, rows, None, dismiss, theme)
    }
}

// ---- the window's side -----------------------------------------------------------------------------------------------

/// The popover while it is open, and what listens to it.
pub(super) struct Open {
    view: Entity<CheckpointsView>,
    _events: Subscription,
}

impl Open {
    pub(super) fn view(&self) -> &Entity<CheckpointsView> {
        &self.view
    }
}

impl Workspace {
    /// The bar's button: the checkpoints of the project in front are shown, or put away when they are shown.
    pub(super) fn toggle_checkpoints(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.checkpoints_open.is_some() {
            self.close_checkpoints(window, cx);
        } else {
            self.open_checkpoints(None, window, cx);
        }
    }

    /// Shows the checkpoints of the project that a pane is in (the pane in front when none is named). They are read from this Mac's
    /// folders: a window of another computer has none to show.
    pub(super) fn open_checkpoints(&mut self, pane: Option<PaneId>, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            self.say_here("Checkpoints are read from the folders of this Mac, and this tab is on another computer".to_string(), true, cx);
            return;
        }
        let found = match pane {
            Some(id) => self.panes.get(&id).and_then(|pane| pane.project.clone()),
            None => self.bar_project(),
        };
        let Some(found) = found else {
            self.say_here("This tab is not in a project, so there are no checkpoints to show".to_string(), true, cx);
            return;
        };
        // One popover at a time.
        self.schedules_open = None;
        let (theme, mono) = (self.theme, SharedString::from(self.config.font.family.clone()));
        let (keeps, top) = (self.config.checkpoints_in_chats(), self.bar_height() + 4.0);
        let busy = self.working_in(&found.root, cx);
        let view = cx.new(|cx| CheckpointsView::new(found.root, keeps, busy, top, theme, mono, window, cx));
        let events = cx.subscribe_in(&view, window, |this, _, event: &CheckpointsEvent, window, cx| match event {
            CheckpointsEvent::Close => this.close_checkpoints(window, cx),
            CheckpointsEvent::Settings => {
                this.close_checkpoints(window, cx);
                cx.emit(WorkspaceEvent::CheckpointSettings);
            }
        });
        self.checkpoints_open = Some(Open { view, _events: events });
        cx.notify();
    }

    pub(super) fn close_checkpoints(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.checkpoints_open.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// How many agents of this window are at work in the project at `root`.
    fn working_in(&self, root: &Path, cx: &gpui_kit::App) -> usize {
        self.agents(cx)
            .iter()
            .filter(|agent| agent.look == rail::Look::Working)
            .filter(|agent| self.panes.get(&agent.key.1).and_then(|pane| pane.project.as_ref()).is_some_and(|found| found.root == root))
            .count()
    }

    /// While the popover is open it is told, at each frame, how many agents are at work in its project.
    pub(super) fn keep_checkpoints(&mut self, cx: &mut Context<Self>) {
        let Some(open) = &self.checkpoints_open else { return };
        let busy = self.working_in(open.view.read(cx).root(), cx);
        open.view.update(cx, |view, cx| view.set_busy(busy, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(path: &str, kind: ChangeKind) -> FileChange {
        FileChange { path: path.to_string(), from: None, kind, old: None, new: None, utf8: true }
    }

    fn mark(scope: &str, n: u32, kind: checkpoint::Kind, at: i64) -> Checkpoint {
        Checkpoint {
            scope: scope.to_string(),
            n: n * 2,
            label: format!("{n}-{}", kind.word()),
            kind,
            turn: Some(n),
            commit: "a".repeat(40),
            tree: "b".repeat(40),
            at,
            left_out: Vec::new(),
            notes: Vec::new(),
        }
    }

    fn row(scope: &str, n: u32, files: Option<Vec<FileChange>>) -> Row {
        Row { scope: scope.to_string(), n, start: mark(scope, n, checkpoint::Kind::Start, 100), end: mark(scope, n, checkpoint::Kind::End, 160), files }
    }

    #[test]
    fn a_turn_is_told_by_its_number_and_by_where_it_was_taken_only_when_there_is_more_than_one_place() {
        let one = row("pane-3", 4, None);
        assert_eq!(title_of(&one, 1), "Turn 4");
        assert_eq!(title_of(&one, 2), "Turn 4 \u{b7} pane 3");
        assert_eq!(title_of(&row("chat-9f2c", 1, None), 2), "Turn 1 \u{b7} chat");
        assert_eq!(title_of(&row("nightly", 1, None), 3), "Turn 1 \u{b7} nightly");
    }

    #[test]
    fn the_files_of_a_turn_are_named_two_at_a_time_and_the_rest_are_counted() {
        let files = |names: &[&str]| names.iter().map(|name| change(name, ChangeKind::Modified)).collect::<Vec<_>>();
        assert_eq!(files_line(&files(&["src/a.rs"])), "a.rs");
        assert_eq!(files_line(&files(&["src/a.rs", "b/c/d.txt"])), "a.rs, d.txt");
        assert_eq!(files_line(&files(&["a", "b", "c"])), "a, b, and 1 more");
        assert_eq!(files_line(&files(&["a", "b", "c", "d", "e"])), "a, b, and 3 more");
        assert_eq!(count_words(1), "1 file");
        assert_eq!(count_words(3), "3 files");
        assert_eq!(count_turns(1), "1 turn");
    }

    #[test]
    fn a_list_with_nothing_in_it_is_one_line_that_also_says_how_many_turns_changed_no_files() {
        assert_eq!(empty_words(0), "Nothing to put back yet");
        assert_eq!(empty_words(1), "Nothing to put back yet \u{b7} 1 turn changed no files");
        assert_eq!(empty_words(4), "Nothing to put back yet \u{b7} 4 turns changed no files");
        for quiet in 0..3 {
            assert!(!empty_words(quiet).contains('\n'), "one line, whatever the count");
            assert!(!empty_words(quiet).starts_with("No turns"), "it does not say that there are no turns when there is one that changed no files");
        }
    }

    #[test]
    fn how_long_ago_is_said_as_the_sessions_say_it() {
        assert_eq!(ago_words(1000, 990), "just now");
        assert_eq!(ago_words(1000, 700), "5m ago");
        assert_eq!(ago_words(10_000, 2_000), "2h ago");
        assert_eq!(ago_words(200_000, 100_000), "yesterday");
        // A clock that is behind the checkpoint's is not an error: it is just now.
        assert_eq!(ago_words(100, 5_000), "just now");
    }

    #[test]
    fn the_question_before_a_restore_says_each_kind_of_thing_it_would_do() {
        let reading = |put: &[&str], taken: &[&str], kept: &[&str], left: usize| Reading {
            start: mark("pane-1", 1, checkpoint::Kind::Start, 1),
            end: mark("pane-1", 1, checkpoint::Kind::End, 2),
            put_back: put.iter().map(|path| path.to_string()).collect(),
            delete: taken.iter().map(|path| path.to_string()).collect(),
            conflicts: kept.iter().map(|path| path.to_string()).collect(),
            left,
        };
        assert_eq!(
            plan_lines(&reading(&["a"], &["b", "c"], &["d"], 2)),
            [
                "Puts 1 file back to what it was before the turn",
                "Takes away 2 files that the turn made",
                "Keeps 1 file that you changed since the turn",
                "Leaves 2 files that cannot be put back"
            ]
        );
        assert_eq!(plan_lines(&reading(&["a", "b"], &[], &[], 0)), ["Puts 2 files back to what they were before the turn"]);
        assert_eq!(plan_lines(&reading(&[], &[], &[], 0)), ["The files are as they were before the turn"]);
    }

    /// A project of its own in a folder of the temp directory, with git in it and these files.
    fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
        use std::sync::atomic::{AtomicU32, Ordering};
        static MADE: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("cursio-checkpoints-view-{name}-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success());
        for (path, text) in files {
            std::fs::write(dir.join(path), text).unwrap();
        }
        dir
    }

    /// A turn: what `change` does to the folder, between a start and an end.
    fn take_turn(dir: &Path, scope: &str, change: impl FnOnce()) {
        checkpoint::on_turn_start(scope, dir).unwrap().expect("a start");
        change();
        checkpoint::on_turn_end(scope, dir).unwrap().expect("an end");
    }

    #[test]
    fn the_turns_that_changed_files_are_listed_newest_first_and_those_that_changed_none_are_only_counted() {
        let dir = project("list", &[("a.txt", "one\n"), ("keep.txt", "same\n")]);
        take_turn(&dir, "pane-1", || std::fs::write(dir.join("a.txt"), "two\n").unwrap());
        take_turn(&dir, "pane-1", || {});
        take_turn(&dir, "pane-1", || {
            std::fs::write(dir.join("new.txt"), "x\n").unwrap();
            std::fs::remove_file(dir.join("keep.txt")).unwrap();
        });

        let turns = read_turns(&dir).unwrap();
        let numbers: Vec<u32> = turns.rows.iter().map(|row| row.n).collect();
        assert_eq!(numbers, [3, 1], "the turn that changed nothing is not a row: {turns:?}");
        assert_eq!(turns.quiet, 1);
        let kinds: Vec<(String, ChangeKind)> = turns.rows[0].files.as_ref().unwrap().iter().map(|file| (file.path.clone(), file.kind)).collect();
        assert_eq!(kinds, [("keep.txt".to_string(), ChangeKind::Deleted), ("new.txt".to_string(), ChangeKind::Added)]);
        assert_eq!(turns.rows[1].files.as_ref().map(Vec::len), Some(1));
        assert_eq!(turns.off, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_with_no_checkpoints_has_an_empty_list_and_a_folder_that_is_no_project_says_so() {
        let dir = project("empty", &[("a.txt", "one\n")]);
        let turns = read_turns(&dir).unwrap();
        assert!(turns.rows.is_empty() && turns.quiet == 0, "{turns:?}");
        let _ = std::fs::remove_dir_all(&dir);

        let nowhere = std::env::temp_dir().join(format!("cursio-checkpoints-view-nowhere-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&nowhere);
        std::fs::create_dir_all(&nowhere).unwrap();
        // Git is asked about a folder that is in none: whatever it says is the answer, and it is not a list.
        let said = read_turns(&nowhere);
        assert!(said.as_ref().map_or(true, |turns| turns.rows.is_empty()), "{said:?}");
        let _ = std::fs::remove_dir_all(&nowhere);
    }

    #[test]
    fn the_change_of_a_file_is_what_the_turn_did_to_it_as_lines_of_a_diff() {
        let dir = project("patch", &[("a.txt", "one\ntwo\nthree\n")]);
        take_turn(&dir, "pane-2", || std::fs::write(dir.join("a.txt"), "one\nTWO\nthree\n").unwrap());
        let turns = read_turns(&dir).unwrap();
        let row = &turns.rows[0];
        let file = &row.files.as_ref().unwrap()[0];
        let change = read_patch(&dir, row, file).unwrap();
        assert_eq!(change.counts(), (1, 1), "{change:?}");
        let lines: Vec<(diff::Side, &str)> = change.hunks[0].lines.iter().map(|line| (line.side, line.text.as_str())).collect();
        assert!(lines.contains(&(diff::Side::Removed, "two")) && lines.contains(&(diff::Side::Added, "TWO")), "{lines:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_restore_puts_the_files_back_and_keeps_what_was_changed_since_and_can_be_undone() {
        let dir = project("restore", &[("a.txt", "one\n"), ("b.txt", "bee\n")]);
        take_turn(&dir, "pane-3", || {
            std::fs::write(dir.join("a.txt"), "two\n").unwrap();
            std::fs::write(dir.join("b.txt"), "BEE\n").unwrap();
            std::fs::write(dir.join("made.txt"), "x\n").unwrap();
        });
        // Somebody changes b.txt after the turn: it is theirs.
        std::fs::write(dir.join("b.txt"), "mine\n").unwrap();

        let turns = read_turns(&dir).unwrap();
        let row = &turns.rows[0];
        let reading = read_plan(&dir, row).unwrap();
        assert_eq!((reading.put_back.as_slice(), reading.delete.as_slice(), reading.conflicts.as_slice()), (&["a.txt".to_string()][..], &["made.txt".to_string()][..], &["b.txt".to_string()][..]));
        assert_eq!(reading.would_write(false), 2);
        // Asking changed nothing.
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "two\n");

        let report = write_back(&dir, &reading).unwrap();
        assert_eq!(chat_checkpoint::done_words(&report, false), "Put back 2 files, kept 1 you changed");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "one\n");
        assert!(!dir.join("made.txt").exists());
        assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "mine\n", "what was changed since stays");

        let back = chat_checkpoint::way_back(&report).expect("a restore that wrote has a way back");
        let again = write_again(&dir, &back).unwrap();
        assert_eq!(chat_checkpoint::done_words(&again, true), "Brought back 2 files");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "two\n");
        assert!(dir.join("made.txt").exists());
        assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "mine\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
    /// The popover in a window of GPUI's test platform, over stand-ins for git: nothing of this Mac is looked at, and what a click asks
    /// of git is written down in `ASKED`.
    #[cfg(feature = "offscreen")]
    mod windows {
        use super::*;
        use crate::checkpoint::{Skipped, Why};
        use crate::workspace::popover_kit as kit;
        use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
        use std::cell::RefCell;
        use std::sync::Mutex;

        /// What the stand-ins were asked, in order. The popovers' tests take turns (`kit::WINDOW_LOCK`), so the list is one test's.
        static ASKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

        fn asked() -> Vec<String> {
            ASKED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
        }

        fn note(what: String) {
            ASKED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(what);
        }

        fn row_ended(scope: &str, n: u32, files: Option<Vec<FileChange>>, ago: i64) -> Row {
            let now = crate::schedule_words::unix_now();
            Row {
                scope: scope.to_string(),
                n,
                start: mark(scope, n, checkpoint::Kind::Start, now - ago - 60),
                end: mark(scope, n, checkpoint::Kind::End, now - ago),
                files,
            }
        }

        fn stand_list(root: &Path) -> Result<Turns, String> {
            note(format!("list {}", projects::name_of(root)));
            Ok(Turns {
                rows: vec![
                    row_ended("pane-7", 2, Some(vec![change("src/a.rs", ChangeKind::Modified), change("notes/new.txt", ChangeKind::Added)]), 310),
                    row_ended("pane-7", 1, Some(vec![change("old.txt", ChangeKind::Deleted)]), 7300),
                ],
                quiet: 1,
                off: None,
            })
        }

        fn stand_patch(_: &Path, _: &Row, change: &FileChange) -> Result<diff::Diff, String> {
            note(format!("patch {}", change.path));
            let line = |side, text: &str| diff::Line { side, text: text.to_string(), old: Some(1), new: Some(1) };
            Ok(diff::Diff {
                hunks: vec![diff::Hunk {
                    head: "@@ -1,2 +1,2 @@".to_string(),
                    lines: vec![line(diff::Side::Context, "keep"), line(diff::Side::Removed, "old"), line(diff::Side::Added, "new")],
                }],
                binary: false,
            })
        }

        fn stand_plan(_: &Path, row: &Row) -> Result<Reading, String> {
            note(format!("plan {}#{}", row.scope, row.n));
            Ok(Reading {
                start: row.start.clone(),
                end: row.end.clone(),
                put_back: vec!["src/a.rs".to_string()],
                delete: vec!["notes/new.txt".to_string()],
                conflicts: vec!["mine.txt".to_string()],
                left: 0,
            })
        }

        fn stand_restore(_: &Path, plan: &Reading) -> Result<Report, String> {
            note("restore".to_string());
            Ok(Report {
                restored: plan.put_back.clone(),
                deleted: plan.delete.clone(),
                skipped: vec![Skipped { path: "mine.txt".to_string(), why: Why::Changed }],
                before: Some(mark("pane-7", 90, checkpoint::Kind::BeforeUndo, 1)),
                after: Some(mark("pane-7", 90, checkpoint::Kind::AfterUndo, 2)),
            })
        }

        fn stand_bring_back(_: &Path, _: &(Checkpoint, Checkpoint)) -> Result<Report, String> {
            note("bring-back".to_string());
            Ok(Report { restored: vec!["src/a.rs".to_string()], ..Report::default() })
        }

        fn stand_empty(_: &Path) -> Result<Turns, String> {
            note("list".to_string());
            Ok(Turns { rows: Vec::new(), quiet: 0, off: None })
        }

        fn stand_quiet(_: &Path) -> Result<Turns, String> {
            note("list".to_string());
            Ok(Turns { rows: Vec::new(), quiet: 1, off: None })
        }

        fn stand_failed(_: &Path) -> Result<Turns, String> {
            Err("git said no".to_string())
        }

        fn stand_unknown(_: &Path) -> Result<Turns, String> {
            Ok(Turns { rows: vec![row_ended("pane-4", 5, None, 90)], quiet: 0, off: None })
        }

        fn stand_in() -> Asks {
            Asks { list: stand_list, patch: stand_patch, plan: stand_plan, restore: stand_restore, bring_back: stand_bring_back }
        }

        /// The popover of a project, with its list read.
        fn popover(cx: &mut TestAppContext, keeps: bool, busy: usize, asks: Asks) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<CheckpointsView>) {
            let (guard, handle, view) = kit::window(cx, |_, cx| {
                CheckpointsView::with(PathBuf::from("/stand-in/project"), keeps, busy, 40.0, kit::theme(), "Menlo".into(), asks, cx)
            });
            ASKED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clear();
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.read(cx))).expect("the window is open");
            cx.run_until_parked();
            (guard, handle, view)
        }

        fn listen(cx: &mut TestAppContext, view: &Entity<CheckpointsView>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
            let heard = Rc::new(RefCell::new(Vec::new()));
            let told = heard.clone();
            let listening = cx.update(|cx| {
                cx.subscribe(view, move |_, event: &CheckpointsEvent, _| {
                    told.borrow_mut().push(match event {
                        CheckpointsEvent::Close => "close".to_string(),
                        CheckpointsEvent::Settings => "settings".to_string(),
                    })
                })
            });
            (heard, listening)
        }

        fn restore_of(cx: &mut TestAppContext, view: &Entity<CheckpointsView>) -> Restore {
            cx.update(|cx| view.read(cx).restore.clone())
        }

        fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
            kit::click(cx, handle, "checkpoint", name);
        }

        fn names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
            kit::drawn(cx, handle, "checkpoint")
        }

        fn drawn_all(cx: &mut TestAppContext, handle: AnyWindowHandle, wanted: &[&str]) {
            let drawn = names(cx, handle);
            for name in wanted {
                assert!(drawn.iter().any(|one| one == name), "{name} is not drawn; what is: {drawn:?}");
            }
        }

        #[gpui_kit::test]
        fn the_turns_are_listed_newest_first_and_a_click_opens_one_to_its_files_and_the_change_of_the_first(cx: &mut TestAppContext) {
            let (_guard, handle, view) = popover(cx, true, 0, stand_in());
            let said = cx.update(|cx| view.read(cx).describe());
            assert!(said.contains("list: 2 turns, 1 that changed no files, off: None\n"), "{said}");
            assert!(said.contains("  pane-7#2 2 files\n  pane-7#1 1 files\n"), "the newest turn first: {said}");
            assert_eq!(asked(), ["list project"], "the list was asked of git once, for the folder of the project");
            drawn_all(cx, handle, &["checkpoints-close", "checkpoint-turn-1", "checkpoint-turn-2"]);
            assert!(!names(cx, handle).iter().any(|name| name.starts_with("checkpoint-file-") || name.starts_with("checkpoint-restore")), "no turn is open");

            click(cx, handle, "checkpoint-turn-1");
            drawn_all(cx, handle, &["checkpoint-file-1-1", "checkpoint-file-1-2", "checkpoint-restore-1"]);
            assert_eq!(asked(), ["list project", "patch src/a.rs"], "what the turn did to its first file is read when it is opened, and not to the others");
            let said = cx.update(|cx| view.read(cx).describe());
            assert!(said.contains("  pane-7#2 2 files (open)\n"), "{said}");
            assert!(matches!(cx.update(|cx| view.read(cx).patch.clone()), Patch::Ready(key, 0, change) if key == ("pane-7".to_string(), 2) && change.counts() == (1, 1)));

            click(cx, handle, "checkpoint-file-1-2");
            assert_eq!(asked().last().map(String::as_str), Some("patch notes/new.txt"));
            assert!(matches!(cx.update(|cx| view.read(cx).patch.clone()), Patch::Ready(_, 1, _)));

            // Another turn: the first is put away, and the second shows its own file.
            click(cx, handle, "checkpoint-turn-2");
            drawn_all(cx, handle, &["checkpoint-file-2-1", "checkpoint-restore-2"]);
            assert!(!names(cx, handle).iter().any(|name| name.starts_with("checkpoint-file-1-")), "{:?}", names(cx, handle));
            // And a click on the open turn puts it away.
            click(cx, handle, "checkpoint-turn-2");
            assert!(!names(cx, handle).iter().any(|name| name.starts_with("checkpoint-file-")));
            assert_eq!(cx.update(|cx| view.read(cx).patch.clone()), Patch::None);
        }

        #[gpui_kit::test]
        fn a_restore_asks_what_it_would_do_first_and_writes_only_when_it_is_said_yes_and_can_be_undone(cx: &mut TestAppContext) {
            let (_guard, handle, view) = popover(cx, true, 0, stand_in());
            click(cx, handle, "checkpoint-turn-1");
            click(cx, handle, "checkpoint-restore-1");
            let key = ("pane-7".to_string(), 2);
            match restore_of(cx, &view) {
                Restore::Asked(asked_key, reading) => {
                    assert_eq!(asked_key, key);
                    assert_eq!(plan_lines(&reading).len(), 3, "what it puts back, what it takes away, what it keeps");
                }
                other => panic!("{other:?}"),
            }
            drawn_all(cx, handle, &["checkpoint-restore-confirm", "checkpoint-restore-cancel"]);
            let said = cx.update(|cx| view.read(cx).describe());
            assert!(said.contains("restore: asked pane-7#2: "), "a script can see that the question is open: {said}");
            assert!(asked().contains(&"plan pane-7#2".to_string()));
            assert!(!asked().contains(&"restore".to_string()), "to ask is not to do: {:?}", asked());

            // No: nothing is written, and the button is back.
            click(cx, handle, "checkpoint-restore-cancel");
            assert_eq!(restore_of(cx, &view), Restore::Idle);
            assert!(!asked().contains(&"restore".to_string()));
            drawn_all(cx, handle, &["checkpoint-restore-1"]);

            // Yes: the files are written, and what was done is said, with the way back.
            click(cx, handle, "checkpoint-restore-1");
            click(cx, handle, "checkpoint-restore-confirm");
            assert_eq!(asked().iter().filter(|one| *one == "restore").count(), 1);
            match restore_of(cx, &view) {
                Restore::Done(done_key, said, back) => {
                    assert_eq!(done_key, key);
                    assert_eq!(said, "Put back 2 files, kept 1 you changed");
                    assert!(back.is_some(), "a restore that wrote something has a way back");
                }
                other => panic!("{other:?}"),
            }
            drawn_all(cx, handle, &["checkpoint-restore-undo"]);
            assert!(!names(cx, handle).contains(&"checkpoint-restore-confirm".to_string()));
            let said = cx.update(|cx| view.read(cx).describe());
            assert!(said.contains("restore: done pane-7#2: Put back 2 files, kept 1 you changed (can be undone)\n"), "{said}");

            // And the way back takes it back.
            click(cx, handle, "checkpoint-restore-undo");
            assert_eq!(asked().last().map(String::as_str), Some("bring-back"));
            assert!(matches!(restore_of(cx, &view), Restore::Done(_, said, None) if said == "Brought back 1 file"));
            assert!(!names(cx, handle).contains(&"checkpoint-restore-undo".to_string()), "it is not undone twice");
        }

        #[gpui_kit::test]
        fn nothing_is_put_back_under_an_agent_that_is_at_work_in_the_project(cx: &mut TestAppContext) {
            let (_guard, handle, view) = popover(cx, true, 1, stand_in());
            click(cx, handle, "checkpoint-turn-1");
            assert!(!names(cx, handle).contains(&"checkpoint-restore-1".to_string()), "there is no button while an agent works");
            // The model refuses as well as the button: a script or a key cannot get past it.
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.ask_restore(("pane-7".to_string(), 2), cx))).expect("the window is open");
            cx.run_until_parked();
            assert_eq!(restore_of(cx, &view), Restore::Idle);
            assert!(!asked().iter().any(|one| one.starts_with("plan")), "{:?}", asked());

            // The agent is done: the button comes.
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_busy(0, cx))).expect("the window is open");
            click(cx, handle, "checkpoint-restore-1");
            assert!(matches!(restore_of(cx, &view), Restore::Asked(..)));
            drawn_all(cx, handle, &["checkpoint-restore-confirm"]);

            // One begins while the question is open: the yes goes, and the model would not take it from anywhere else.
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_busy(1, cx))).expect("the window is open");
            assert!(!names(cx, handle).contains(&"checkpoint-restore-confirm".to_string()));
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.restore_now(cx))).expect("the window is open");
            cx.run_until_parked();
            assert!(matches!(restore_of(cx, &view), Restore::Asked(..)));
            assert!(!asked().contains(&"restore".to_string()), "{:?}", asked());
        }

        #[gpui_kit::test]
        fn a_project_with_no_turns_says_why_and_when_checkpoints_are_off_the_way_to_the_setting(cx: &mut TestAppContext) {
            let empty = Asks { list: stand_empty, ..stand_in() };
            let (_guard, handle, view) = popover(cx, false, 0, empty);
            let (heard, _listening) = listen(cx, &view);
            drawn_all(cx, handle, &["checkpoints-close", "checkpoints-settings"]);
            click(cx, handle, "checkpoints-settings");
            assert_eq!(*heard.borrow(), ["settings"]);
            drop(_guard);
            drop(view);

            // Where they are on, there is nothing to switch on: it is only that no turn has changed files.
            let (_guard, handle, view) = popover(cx, true, 0, empty);
            drawn_all(cx, handle, &["checkpoints-close"]);
            assert!(!names(cx, handle).contains(&"checkpoints-settings".to_string()), "{:?}", names(cx, handle));
            // And it says that in ONE line, with nothing under it that takes it back.
            drawn_all(cx, handle, &["checkpoints-empty"]);
            let said = cx.update(|cx| view.read(cx).describe());
            assert!(said.contains("empty: Nothing to put back yet\n"), "{said}");
        }

        #[gpui_kit::test]
        fn a_project_whose_turns_changed_no_files_says_so_in_the_same_one_line(cx: &mut TestAppContext) {
            let quiet = Asks { list: stand_quiet, ..stand_in() };
            let (_guard, handle, view) = popover(cx, true, 0, quiet);
            drawn_all(cx, handle, &["checkpoints-close", "checkpoints-empty"]);
            let said = cx.update(|cx| view.read(cx).describe());
            assert!(said.contains("empty: Nothing to put back yet \u{b7} 1 turn changed no files\n"), "{said}");
            assert!(!said.contains("No turns yet"), "the card does not say that there are none and that there is one: {said}");
        }

        #[gpui_kit::test]
        fn a_list_that_could_not_be_read_says_so_and_a_turn_git_could_not_describe_can_still_be_put_back(cx: &mut TestAppContext) {
            let failing = Asks { list: stand_failed, ..stand_in() };
            let (_guard, handle, view) = popover(cx, true, 0, failing);
            let said = cx.update(|cx| view.read(cx).describe());
            assert!(said.starts_with("list: failed (git said no)\n"), "{said}");
            assert!(!names(cx, handle).iter().any(|name| name.starts_with("checkpoint-turn-")));
            drop(_guard);
            drop(view);

            let unknown = Asks { list: stand_unknown, ..stand_in() };
            let (_guard, handle, _view) = popover(cx, true, 0, unknown);
            click(cx, handle, "checkpoint-turn-1");
            let drawn = names(cx, handle);
            assert!(!drawn.iter().any(|name| name.starts_with("checkpoint-file-")), "{drawn:?}");
            assert!(drawn.contains(&"checkpoint-restore-1".to_string()), "{drawn:?}");
        }

        #[gpui_kit::test]
        fn it_is_put_away_by_its_button_by_escape_and_by_a_click_anywhere_else(cx: &mut TestAppContext) {
            let (_guard, handle, view) = popover(cx, true, 0, stand_in());
            let (heard, _listening) = listen(cx, &view);
            click(cx, handle, "checkpoints-close");
            assert_eq!(*heard.borrow(), ["close"]);

            let focus = cx.update(|cx| view.read(cx).focus.clone());
            cx.update_window(handle, |_, window, cx| window.focus(&focus, cx)).expect("the window is open");
            cx.simulate_keystrokes(handle, "escape");
            assert_eq!(*heard.borrow(), ["close", "close"]);

            // The card is at the right, under the bar: the top left of the window is "anywhere else".
            kit::click_at(cx, handle, 4.0, 4.0);
            assert_eq!(*heard.borrow(), ["close", "close", "close"]);
            // And a click on the card itself is not.
            click(cx, handle, "checkpoint-turn-1");
            assert_eq!(heard.borrow().len(), 3, "{:?}", heard.borrow());
        }
    }
}
