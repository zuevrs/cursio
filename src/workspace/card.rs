//! The card beside the panes has three views of the project that the pane in
//! front is in: the sessions that agents had in it, its files, and what has
//! changed in it since the last commit.
//!
//! The files are the card as it was (`render_files`). Here are the other two,
//! and what goes with them: going back to a session that an agent had before,
//! and reading a change over the panes, with a piece of it that can be handed
//! to the agent in front.

use super::*;
use crate::{diff, sessions};
use std::time::SystemTime;

/// How many earlier sessions are listed.
const MOST_EARLIER: usize = 12;
/// How long what was read of the sessions is believed.
const EARLIER_FOR: Duration = Duration::from_secs(20);
/// How long what was counted of the changes is believed.
const COUNTED_FOR: Duration = Duration::from_secs(6);
/// How many bytes of a file that is new are read to show it.
const NEW_FILE: u64 = 400 * 1024;
/// How many files that are new have their lines counted, and how much of each is read for it.
const MOST_NEW_COUNTED: usize = 200;
const NEW_COUNTED: u64 = 256 * 1024;
/// The most files of the changes that are listed.
const MOST_LISTED: usize = 500;
/// The most lines of a change that are drawn.
const MOST_DRAWN: usize = 1500;
/// How far the keys scroll a change, a line at a time.
const LINE: f32 = 20.0;

/// What the card shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum View {
    Sessions,
    #[default]
    Files,
    Changes,
}

impl View {
    const ALL: [View; 3] = [View::Sessions, View::Files, View::Changes];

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

    /// How it is written in the layout that is kept: the files are what the
    /// card shows when nothing is said.
    pub(super) fn saved(self) -> Option<String> {
        (self != View::Files).then(|| self.slug().to_string())
    }

    fn from_saved(saved: Option<&str>) -> View {
        match saved {
            Some("sessions") => View::Sessions,
            Some("changes") => View::Changes,
            _ => View::Files,
        }
    }
}

/// What the card knows beyond the files.
#[derive(Default)]
pub(super) struct Card {
    pub(super) view: View,
    /// The sessions of the project that are over, as they were last read.
    earlier: Option<Earlier>,
    reading: Option<Task<()>>,
    /// The sessions that were gone back to from here, and the panes they are in. An agent that is at work
    /// in one is not an earlier session, whether or not it has written to its files lately.
    resumed: Vec<(String, PaneId)>,
    /// How many lines each changed file has put in and taken out.
    counted: Option<Counted>,
    counting: Option<Task<()>>,
    /// The change that is looked at over the panes.
    peek: Option<Peek>,
    scroll_sessions: ScrollHandle,
    scroll_changes: ScrollHandle,
}

impl Card {
    /// The card as the layout that was kept left it.
    pub(super) fn saved(saved: Option<&str>) -> Card {
        Card { view: View::from_saved(saved), ..Card::default() }
    }

    /// Nothing is looked at.
    pub(super) fn put_away(&mut self) {
        self.peek = None;
    }

    fn peeking(&self) -> bool {
        self.peek.is_some()
    }
}

struct Earlier {
    root: PathBuf,
    list: Vec<sessions::Past>,
    at: Instant,
}

struct Counted {
    root: PathBuf,
    /// The changes that were counted: when the list is another, they are counted again.
    of: Vec<crate::disk::Change>,
    counts: HashMap<String, diff::Count>,
    at: Instant,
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
}

enum Looked {
    Reading,
    Shown(diff::Diff),
    /// There is nothing to show, and why.
    Said(String),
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

/// Reads what changed in a file: what git says of it, and for a file that git
/// does not know yet, the file as all put in.
fn look(root: &Path, path: &str, mark: files::Mark) -> Looked {
    if mark == files::Mark::Untracked {
        return match crate::disk::new_file(root, path, NEW_FILE) {
            Some((text, _)) => {
                let all = diff::all_added(&text, diff::MOST_NEW);
                if all.is_empty() { Looked::Said("The file is empty.".to_string()) } else { Looked::Shown(all) }
            }
            None => Looked::Said("It is not text, or it cannot be read: there is nothing to show.".to_string()),
        };
    }
    match crate::disk::diff_of(root, path) {
        Ok(text) => {
            let parsed = diff::parse(&text);
            if parsed.binary {
                Looked::Said("It is not text: git says only that it differs.".to_string())
            } else if parsed.is_empty() {
                Looked::Said("It does not differ from the last commit any more.".to_string())
            } else {
                Looked::Shown(parsed)
            }
        }
        Err(why) => Looked::Said(why),
    }
}

/// How many lines the changes put in and took out: what git counts for the
/// files it knows, and the lines of the files it does not know yet.
fn count(root: &Path, changes: &[crate::disk::Change]) -> HashMap<String, diff::Count> {
    let mut counts = crate::disk::numstat(root).unwrap_or_default();
    let new = changes.iter().filter(|change| change.mark == files::Mark::Untracked && !change.path.ends_with('/'));
    for change in new.take(MOST_NEW_COUNTED) {
        if let Some((_, lines)) = crate::disk::new_file(root, &change.path, NEW_COUNTED) {
            counts.insert(change.path.clone(), diff::Count { added: lines, removed: 0, binary: false });
        }
    }
    counts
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
    Some(line)
}

/// One choice of the three, in the switch at the top of the card.
fn segment(view: View, active: bool, count: Option<usize>, theme: Theme) -> Stateful<gpui_kit::Div> {
    div()
        .id(("card-view", view as usize))
        .flex_1()
        .min_w_0()
        .h(px(24.0))
        .px(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .rounded(px(widgets::RADIUS - 2.0))
        .cursor_pointer()
        .text_size(px(12.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .when(active, |segment| {
            segment
                .bg(theme.pill_active)
                .border_1()
                .border_color(theme.pill_active_border)
                .text_color(theme.text)
                .shadow(soft_shadow(theme.card_shadow, 4.0))
        })
        .when(!active, |segment| {
            segment
                .border_1()
                .border_color(gpui_kit::transparent_black())
                .text_color(theme.text_dim)
                .hover(|style| style.bg(theme.pill_hover))
        })
        .child(view.label())
        .when_some(count, |segment, count| {
            segment.child(div().text_size(px(10.5)).text_color(theme.text_faint).child(count.to_string()))
        })
}

/// The words over a group of rows.
fn heading(text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    div()
        .flex_none()
        .px(px(10.0))
        .pt(px(8.0))
        .pb(px(3.0))
        .text_size(px(11.0))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(theme.text_faint)
        .child(text.into())
}

/// A line that says something, where there is nothing to list.
fn said(text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    div().flex_none().px(px(12.0)).py(px(6.0)).text_size(px(12.0)).text_color(theme.text_faint).child(text.into())
}

/// A row of the card that is clicked.
fn row(id: impl Into<ElementId>, theme: Theme) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .w_full()
        .flex_none()
        .min_h(px(40.0))
        .px(px(8.0))
        .py(px(5.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .rounded(px(7.0))
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover))
}

/// Two lines in a row: what it is, and a word more.
fn two_lines(top: String, below: String, theme: Theme) -> gpui_kit::Div {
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
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(SharedString::from(top)),
        )
        .child(div().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(below)))
}

impl Workspace {
    // ---- which view --------------------------------------------------------

    /// The card is shown, and shows this.
    pub(super) fn card_open(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if !self.files.open {
            self.files.open = true;
        }
        self.card_show(view, window, cx);
    }

    /// The card shows this from now on.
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
            match view {
                View::Sessions => self.files.card.earlier = None,
                View::Changes => self.files.card.counted = None,
                View::Files => {}
            }
            self.touch(cx);
        }
        self.card_follow(cx);
        cx.notify();
    }

    /// Keeps what the view shows up to date: the sessions that are over are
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
        let Some(root) = root else { return };
        match self.files.card.view {
            View::Sessions if self.machine.is_none() => self.card_read_earlier(&root, cx),
            View::Changes if self.machine.is_none() => self.card_count_changes(&root, cx),
            _ => {}
        }
    }

    // ---- sessions ----------------------------------------------------------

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
        let homes = sessions::Homes::here();
        self.files.card.reading = Some(cx.spawn(async move |this, cx| {
            let asked = root.clone();
            let list = cx
                .background_executor()
                .spawn(async move {
                    match homes {
                        Some(homes) => sessions::earlier(&asked, &homes, MOST_EARLIER, SystemTime::now()),
                        None => Vec::new(),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.reading = None;
                let same = this
                    .files
                    .card
                    .earlier
                    .as_ref()
                    .is_some_and(|earlier| earlier.root == root && earlier.list == list);
                this.files.card.earlier = Some(Earlier { root, list, at: Instant::now() });
                if !same {
                    cx.notify();
                }
            });
        }));
    }

    /// Goes back to a session that an agent had: a tab in the folder it was
    /// in, which says to the agent to carry on from it.
    fn resume_session(&mut self, past: &sessions::Past, window: &mut Window, cx: &mut Context<Self>) {
        let Some(command) = past.product.resume(&past.id) else { return };
        if self.machine.is_some() {
            return;
        }
        if !past.cwd.is_dir() {
            let shown = projects::shown(&past.cwd, crate::procinfo::home().as_deref());
            cx.emit(WorkspaceEvent::Tell(format!("{shown} is not there any more.")));
            return;
        }
        self.open_tab(Some(past.cwd.clone()), Some(format!("{command}\r")), window, cx);
        if let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.files.card.resumed.push((past.id.clone(), pane));
        }
    }

    /// The sessions of the project that are over: what was read of them, less the ones that were gone back
    /// to from here and are in a pane that is still there.
    fn earlier_now(&self, root: &Path, cx: &gpui_kit::App) -> Option<Vec<&sessions::Past>> {
        let earlier = self.files.card.earlier.as_ref().filter(|earlier| earlier.root == root)?;
        let at_work: Vec<&str> = self
            .files
            .card
            .resumed
            .iter()
            .filter(|(_, pane)| self.panes.get(pane).is_some_and(|pane| pane.terminal.read(cx).exited.is_none()))
            .map(|(id, _)| id.as_str())
            .collect();
        Some(earlier.list.iter().filter(|past| !at_work.contains(&past.id.as_str())).collect())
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
            return said("There is no folder to show.", theme).into_any_element();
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
            .child(heading("Running", theme));
        if running.is_empty() {
            list = list.child(said("No agent is at work in this project.", theme));
        }
        for (ix, agent) in running.iter().enumerate() {
            list = list.child(self.running_row(ix, agent, cx));
        }
        list = list.child(heading("Earlier", theme));
        if self.machine.is_some() {
            list = list.child(said("Earlier sessions are read on this Mac only.", theme));
        } else {
            match self.earlier_now(&root, cx) {
                Some(earlier) => {
                    if earlier.is_empty() {
                        list = list.child(said("No earlier session of Claude Code or Codex in this project.", theme));
                    }
                    let now = SystemTime::now();
                    for (ix, past) in earlier.into_iter().enumerate() {
                        list = list.child(self.earlier_row(ix, past, now, cx));
                    }
                }
                None => list = list.child(said("Looking\u{2026}", theme)),
            }
        }
        list = list.child(self.new_session_row(cx));
        list.into_any_element()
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
        probe::named(
            row(("session-running", ix), theme)
                .child(widgets::disc(22.0, agent.tint(), face, ring, theme))
                .child(two_lines(agent.title().to_string(), below, theme))
                .child(div().flex_none().text_size(px(11.0)).text_color(color).child(SharedString::from(state)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.reveal(pane, window, cx);
                })),
            move || format!("session-running-{ix}"),
        )
        .into_any_element()
    }

    fn earlier_row(&self, ix: usize, past: &sessions::Past, now: SystemTime, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let name = past.product.name();
        let face = match crate::mark::auto_logo(name) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(rail::monogram(name)),
        };
        let past = past.clone();
        let below = format!("{name} \u{b7} {}", sessions::ago(now, past.at));
        let title = past.title.clone();
        probe::named(
            row(("session-earlier", ix), theme)
                .child(widgets::disc(22.0, crate::mark::auto_rgb(name), face, None, theme))
                .child(two_lines(title, below, theme))
                .child(div().flex_none().text_size(px(11.0)).text_color(theme.accent).child("Resume"))
                .tooltip(widgets::tip_of(
                    past.title.clone(),
                    Some("Resume it: a new tab in its folder, where the agent carries on from it"),
                    theme,
                ))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.resume_session(&past, window, cx);
                })),
            move || format!("session-earlier-{ix}"),
        )
        .into_any_element()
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
                .mt(px(4.0))
                .child(
                    div()
                        .size(px(22.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(theme.chip)
                        .child(glyph(assets::PLUS, 12.0, theme.text_dim)),
                )
                .child(two_lines("New session".to_string(), below, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_palette(window, cx))),
            || "session-new".to_string(),
        )
        .into_any_element()
    }

    // ---- changes -----------------------------------------------------------

    fn card_count_changes(&mut self, root: &Path, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let changes = tree.changes();
        if changes.is_empty() {
            self.files.card.counted = None;
            return;
        }
        let fresh = self
            .files
            .card
            .counted
            .as_ref()
            .is_some_and(|counted| counted.root == root && counted.of == changes && counted.at.elapsed() < COUNTED_FOR);
        if fresh || self.files.card.counting.is_some() {
            return;
        }
        let list = changes.to_vec();
        let root = root.to_path_buf();
        self.files.card.counting = Some(cx.spawn(async move |this, cx| {
            let (asked, of) = (root.clone(), list.clone());
            let counts = cx.background_executor().spawn(async move { count(&asked, &of) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.counting = None;
                let same = this.files.card.counted.as_ref().is_some_and(|counted| {
                    counted.root == root && counted.of == list && counted.counts == counts
                });
                this.files.card.counted = Some(Counted { root, of: list, counts, at: Instant::now() });
                if !same {
                    cx.notify();
                }
            });
        }));
    }

    /// What was counted for the project that is shown, when it is for the changes that there are.
    fn counted_now(&self) -> Option<&HashMap<String, diff::Count>> {
        let tree = self.files.tree.as_ref()?;
        let counted = self.files.card.counted.as_ref()?;
        (counted.root == tree.root() && counted.of == tree.changes()).then_some(&counted.counts)
    }

    pub(super) fn card_changes(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(tree) = self.files.tree.as_ref() else {
            return said("There is no folder to show.", theme).into_any_element();
        };
        let changes = tree.changes();
        if changes.is_empty() {
            return said("Nothing has changed since the last commit.", theme).into_any_element();
        }
        let counts = self.counted_now();
        let total = counts.map(|counts| {
            changes.iter().filter_map(|change| counts.get(change.path.as_str())).fold((0, 0), |(added, removed), count| {
                (added + count.added, removed + count.removed)
            })
        });
        let mut summary = format!("{} file{}", changes.len(), if changes.len() == 1 { "" } else { "s" });
        if let Some((added, removed)) = total.filter(|(added, removed)| added + removed > 0) {
            summary.push_str(&format!(" \u{b7} +{} \u{2212}{}", diff::thousands(added), diff::thousands(removed)));
        }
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
            .child(heading(summary, theme));
        for (ix, change) in changes.iter().enumerate().take(MOST_LISTED) {
            list = list.child(self.change_row(ix, change, counts, picked == Some(change.path.as_str()), cx));
        }
        if changes.len() > MOST_LISTED {
            let more = diff::thousands(changes.len() - MOST_LISTED);
            list = list.child(said(format!("and {more} more: the list is cut here"), theme));
        }
        list.into_any_element()
    }

    fn change_row(
        &self,
        ix: usize,
        change: &crate::disk::Change,
        counts: Option<&HashMap<String, diff::Count>>,
        picked: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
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
        let count = counts.and_then(|counts| counts.get(change.path.as_str()));
        let clicked = change.clone();
        probe::named(
            row(("change", ix), theme)
                .min_h(px(30.0))
                .py(px(3.0))
                .when(picked, |this| this.bg(theme.row_selected))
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

    /// Opens a change over the panes. On another computer the change is not
    /// read here: it is a tab that runs `git diff`, as it was.
    fn card_peek(&mut self, change: crate::disk::Change, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let root = tree.root().to_path_buf();
        if self.machine.is_some() {
            let path = root.join(change.path.trim_end_matches('/'));
            self.show_changes(&path, window, cx);
            return;
        }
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
                let looked = cx.background_executor().spawn(async move { look(&asked_root, &asked_path, mark) }).await;
                let _ = this.update(cx, |this, cx| {
                    if let Some(peek) = this.files.card.peek.as_mut()
                        && peek.root == kept_root
                        && peek.path == kept_path
                    {
                        peek.state = looked;
                        cx.notify();
                    }
                });
            });
            (Looked::Reading, Some(task))
        };
        self.files.card.peek = Some(Peek { root, path, mark, state, scroll: ScrollHandle::new(), _reading: reading });
        self.files_menu = None;
        window.focus(&self.peek_focus, cx);
        cx.notify();
    }

    fn close_peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.peek.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// Where a piece of a change would go: it is a few lines of text, and it
    /// is put in the pane in front only where that keeps it as one paste.
    fn hunk_target(&self, cx: &gpui_kit::App) -> Target {
        let Some(pane) = self.focused_pane() else {
            return Target::Nowhere;
        };
        if !pane.terminal.read(cx).mode().contains(alacritty_terminal::term::TermMode::BRACKETED_PASTE) {
            return Target::Nowhere;
        }
        if self.focused_runs_agent(cx) { Target::Agent } else { Target::Line }
    }

    /// Puts a piece of the change on the line of the pane in front, for the
    /// agent in it to be told of it, and goes back to the pane.
    fn send_hunk(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.hunk_target(cx) == Target::Nowhere {
            cx.emit(WorkspaceEvent::Tell(
                "The pane in front does not keep pasted text in one piece: the lines would run there as commands. \
                 Bring an agent in front, and send it again."
                    .to_string(),
            ));
            return;
        }
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        let Looked::Shown(shown) = &peek.state else { return };
        let Some(hunk) = shown.hunks.get(ix) else { return };
        let text = hunk.for_agent(&peek.path);
        if self.paste_into_focused(&text, cx) {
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
            .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child("Esc closes"))
            .child(probe::named(
                round_button("peek-close", assets::CLOSE, theme, 24.0)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_peek(window, cx))),
                || "peek-close".to_string(),
            ));
        let body: gpui_kit::AnyElement = match &peek.state {
            Looked::Reading => said("Reading\u{2026}", theme).into_any_element(),
            Looked::Said(text) => said(text.clone(), theme).into_any_element(),
            Looked::Shown(shown) => {
                let mut left = MOST_DRAWN;
                let mut column = div().flex_none().w_full().flex().flex_col().pb(px(12.0));
                for (hunk_ix, hunk) in shown.hunks.iter().enumerate() {
                    if left == 0 {
                        column = column.child(said("The rest of the change is not drawn.", theme));
                        break;
                    }
                    column = column.child(self.hunk_head(hunk_ix, hunk, &mono, size, target, cx));
                    for line in hunk.lines.iter().take(left) {
                        column = column.child(self.diff_line(line, &mono, size));
                    }
                    left = left.saturating_sub(hunk.lines.len());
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
                    .child(probe::named(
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
        mono: &SharedString,
        size: f32,
        target: Target,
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
            .text_size(px(11.5))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_color(theme.accent)
            .child(glyph(assets::SEND, 12.0, theme.accent))
            .when(target == Target::Nowhere, |button| button.opacity(0.5))
            .child(target.label())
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

    /// One line of a change: where it was, where it is, and what it says.
    fn diff_line(&self, line: &diff::Line, mono: &SharedString, size: f32) -> gpui_kit::Div {
        let theme = self.theme;
        let (sign, tint, ground) = match line.side {
            diff::Side::Added => ("+", Some(theme.ok), Some(theme.ok.opacity(0.13))),
            diff::Side::Removed => ("\u{2212}", Some(theme.danger), Some(theme.danger.opacity(0.13))),
            diff::Side::Context | diff::Side::Note => (" ", None, None),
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
            .flex_none()
            .w_full()
            .h(px(size * 1.5))
            .flex()
            .items_center()
            .font_family(mono.clone())
            .text_size(px(size))
            .when_some(ground, |row, ground| row.bg(ground))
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
            )
    }

    // ---- the switch --------------------------------------------------------

    /// The three views, as one row of choices at the top of the card.
    pub(super) fn card_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let current = self.files.card.view;
        let changed = self.files.tree.as_ref().map_or(0, |tree| tree.changed());
        div().flex_none().px(px(10.0)).pb(px(6.0)).child(
            widgets::segments().w_full().bg(theme.chip).children(View::ALL.into_iter().map(|view| {
                let count = (view == View::Changes && changed > 0).then_some(changed);
                probe::named(
                    segment(view, view == current, count, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.card_show(view, window, cx))),
                    move || format!("card-{}", view.slug()),
                )
            })),
        )
    }

    // ---- for the scripted runs ---------------------------------------------

    /// What the card shows, in words, for the harness.
    pub(super) fn card_describe(&self, out: &mut String, cx: &gpui_kit::App) {
        out.push_str(&format!("card: {}\n", self.files.card.view.slug()));
        match self.files.card.view {
            View::Sessions => {
                if let Some(tree) = &self.files.tree {
                    let running = self.card_running(tree.root(), cx);
                    let told: Vec<String> =
                        running.iter().map(|agent| format!("{} ({})", agent.title(), agent.look.word())).collect();
                    out.push_str(&format!("sessions running: {}: {}\n", running.len(), told.join(", ")));
                }
                if self.machine.is_some() {
                    out.push_str("sessions earlier: not read over there\n");
                } else {
                    let earlier = self.files.tree.as_ref().and_then(|tree| self.earlier_now(tree.root(), cx));
                    match earlier {
                        Some(earlier) => {
                            let told: Vec<String> =
                                earlier.iter().map(|past| format!("[{}] {}", past.product.name(), past.title)).collect();
                            out.push_str(&format!("sessions earlier: {}: {}\n", earlier.len(), told.join("; ")));
                        }
                        None => out.push_str("sessions earlier: reading\n"),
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
                            let how = match counts.and_then(|counts| counts.get(change.path.as_str())) {
                                Some(count) if count.binary => " binary".to_string(),
                                Some(count) => format!(" +{} -{}", count.added, count.removed),
                                None => String::new(),
                            };
                            format!("{} {}{how}", change.path, change.mark.letter())
                        })
                        .collect();
                    out.push_str(&format!(
                        "changes: {}{}: {}\n",
                        tree.changed(),
                        if counts.is_some() { " (counted)" } else { "" },
                        told.join(", ")
                    ));
                }
            }
            View::Files => {}
        }
        if let Some(peek) = &self.files.card.peek {
            out.push_str(&match &peek.state {
                Looked::Reading => format!("peek: {} reading\n", peek.path),
                Looked::Said(text) => format!("peek: {}: {text}\n", peek.path),
                Looked::Shown(shown) => {
                    let (added, removed) = shown.counts();
                    format!(
                        "peek: {} {} +{added} -{removed}, {} hunk{}, scrolled {:.0}/{:.0}, button: {}\n",
                        peek.path,
                        peek.mark.letter(),
                        shown.hunks.len(),
                        if shown.hunks.len() == 1 { "" } else { "s" },
                        f32::from(peek.scroll.offset().y).abs(),
                        f32::from(peek.scroll.max_offset().y),
                        self.hunk_target(cx).label(),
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
    fn the_files_are_what_the_card_shows_when_nothing_is_said_and_so_are_not_written() {
        assert_eq!(View::default(), View::Files);
        assert_eq!(View::Files.saved(), None);
        assert_eq!(View::Sessions.saved().as_deref(), Some("sessions"));
        assert_eq!(View::Changes.saved().as_deref(), Some("changes"));
        for view in View::ALL {
            assert_eq!(View::from_saved(view.saved().as_deref()), view);
        }
        // Whatever a layout of another time says that is not a view is the files.
        assert_eq!(View::from_saved(Some("rigs")), View::Files);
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
