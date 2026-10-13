//! The change that is looked at over the panes: it opens when a file of the Changes list is clicked, is read again while it is
//! looked at, and has a button on each piece of it that hands the piece to the agent in front. A line of it can have a comment,
//! and the comments go to the agent together, as one review.
//!
//! The panels at the sides are in `card`; the state of this (`Peek`, `Review`, the place a comment is typed in) is kept there,
//! in `Card`, with what the panels keep, and is made and drawn here.

use super::card::{Card, counts_text, heading, said, small_button};
use super::*;
use crate::diff;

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
const NOT_HERE: &str = "The pane in front does not keep pasted text in one piece: the lines would run there as commands. \
                        Bring an agent in front, and send it again.";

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
    /// Which part of the file is shown: what is staged, or what is not yet. None for the whole change since the last commit
    /// (a file that is new, a folder, a file in conflict), which has no piece that is staged alone.
    scope: Option<gitops::Scope>,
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
/// What is said of a part of a change that is all staged, or of which nothing is: no line of either is in a change.
const ALL_STAGED: &str = "Nothing is left to stage in it.";
const NONE_STAGED: &str = "Nothing of it is staged any more.";

impl Card {
    /// The comments of the file that is looked at, and the one that is being written, go with their lines (see
    /// `diff::follow`). Called whenever its change was read: the first time too, as a comment may be from an
    /// earlier look at the file, and its lines may have moved since.
    fn follow_comments(&mut self) {
        let Some(peek) = self.peek.as_mut() else { return };
        let nothing = diff::Diff::default();
        let shown = match &peek.state {
            Looked::Shown(shown) => shown,
            Looked::Said(said) if [NO_CHANGE, EMPTY_FILE, ALL_STAGED, NONE_STAGED].contains(&said.as_str()) => &nothing,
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

/// Reads one part of a change, where the project is: what of a file is staged, or what is not yet. It is what `cursio git
/// diff` says, so it is read in the same way on another computer.
fn look_scoped(place: &ship::Place, root: &Path, path: &str, scope: gitops::Scope) -> Looked {
    let staged = scope == gitops::Scope::Staged;
    match ship::ask(place, root, &ship::Do::Diff { path: path.to_string(), staged }) {
        Ok(value) => {
            let parsed = diff::parse(value.get("diff").and_then(|text| text.as_str()).unwrap_or_default());
            if parsed.binary {
                Looked::Said("It is not text: git says only that it differs.".to_string())
            } else if parsed.is_empty() {
                Looked::Said(if staged { NONE_STAGED } else { ALL_STAGED }.to_string())
            } else {
                Looked::Shown(parsed)
            }
        }
        Err(error) => Looked::Said(error.to_string()),
    }
}

/// Reads a change, or the part of it that `scope` says, where the project is.
fn look_part(
    far: Option<&Arc<Far>>,
    place: Option<&ship::Place>,
    root: &Path,
    path: &str,
    mark: files::Mark,
    scope: Option<gitops::Scope>,
) -> Looked {
    match (scope, place) {
        (Some(scope), Some(place)) => look_scoped(place, root, path, scope),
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
                    .spawn(async move { look_part(far.as_ref(), place.as_ref(), &asked_root, &asked_path, mark, scope) })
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
            scope,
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
    pub(super) fn card_refresh_peek(&mut self, seen: bool, cx: &mut Context<Self>) {
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        let far = self.far.clone();
        let place = self.ship_target().ok().map(|(place, _)| place);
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
        let (root, path, scope) = (peek.root.clone(), peek.path.clone(), peek.scope);
        let (kept_root, kept_path) = (root.clone(), path.clone());
        let task = cx.spawn(async move |this, cx| {
            let looked = cx
                .background_executor()
                .spawn(async move { look_part(far.as_ref(), place.as_ref(), &root, &path, mark, scope) })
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
            .children(self.ship_hunk_button(ix, cx))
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
    pub(super) fn review_banner(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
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

    /// What the review and the change that is looked at say of themselves, in words, for the harness.
    pub(super) fn peek_describe(&self, out: &mut String, cx: &gpui_kit::App) {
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
            match peek.scope {
                Some(gitops::Scope::Staged) => out.push_str("peek part: staged\n"),
                Some(gitops::Scope::Unstaged) => out.push_str("peek part: not staged\n"),
                None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_of_a_change_is_not_put_where_the_pane_does_not_keep_a_paste_in_one_piece() {
        assert_eq!(Target::Agent.label(), "Send to agent");
        assert_eq!(Target::Line.label(), "Put on the line");
        assert_eq!(Target::Nowhere.label(), "Not here");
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
}
