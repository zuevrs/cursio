//! The group `Running` of the Sessions panel (design41): the sessions that run on this computer right now and that no pane of this window
//! holds, whoever started them, standing over the earlier ones. What each source says is `sessions::running` (plain data, tested apart);
//! this file keeps what was read, reads it again every `RUNNING_FOR` while the panel is open and not at all while it is closed, and draws
//! the rows with the row kit of the panel (`calm`): the row of an earlier session with the folder as a chip and `since 12m` at its end.
//!
//! Nothing here stops, attaches to or asks an agent. A press does what a press on an earlier row does (`session_default_go`): the agent's
//! own screen where it has one here, a Thread where it has not, and the tip says which. The rows are for the pointer: they are not in the
//! keyboard's walk of the list (`session_pick`), which stays what it was.

use super::session_rows::Item;
use super::*;
use crate::sessions::{Memory, Running};

/// How long what was read of the running sessions is believed while the panel is open. A closed panel reads nothing (`card_follow` asks for
/// the open one only) and draws nothing.
pub(super) const RUNNING_FOR: Duration = Duration::from_secs(5);
/// How long what was read is believed when the group is DRAWN: three readings. A Mac that slept, or a reading that failed, leaves what is older than this
/// unsaid: a session is never said to run on what was true half a minute ago.
const RUNNING_BELIEVED: Duration = Duration::from_secs(15);
/// How many of the projects worked in last are looked into for the list of every folder, besides the one that is open.
const RUNNING_PROJECTS: usize = SPEND_PROJECTS;
/// The word over the group.
const RUNNING_WORD: &str = "Running";
/// The word over the rows that stand under it, drawn only while the group is: a list with no running session is one run of rows with no
/// word over any part of it, as it was (`empty_sessions_tests`).
const EARLIER_WORD: &str = "Earlier";
/// The widest the folder chip of a row is, the room it keeps round its words, and the least a title has before the chip is left out.
const CHIP_MOST: f32 = 96.0;
const CHIP_PAD: f32 = 12.0;
const TITLE_LEAST: f32 = 96.0;

/// What the panel keeps of the group.
#[derive(Default)]
pub(super) struct Group {
    /// What the sources said the last time they were read.
    pub(super) found: Option<Found>,
    /// The reading that is out, so that there are never two.
    pub(super) reading: Option<Task<()>>,
    /// The little loop that asks for a new reading every `RUNNING_FOR` while the panel is open: in a quiet window no frame is drawn, and
    /// the folder's own timer is slower than that.
    pub(super) watching: Option<Task<()>>,
    /// The loop's tick has come: the next call reads whatever the age of what was read (a reading that ends a hair under `RUNNING_FOR` before the tick
    /// would otherwise make the group wait for the tick after it).
    due: bool,
    /// Since when each session was first seen, for the agents that do not say when one began.
    memory: Memory,
}

/// What was read, for which project, and when.
pub(super) struct Found {
    pub(super) root: PathBuf,
    pub(super) all: bool,
    pub(super) list: Vec<Running>,
    /// What the end of each row said when this was read (`since_words`): a reading that changes one of them asks for a frame, so that a row nobody
    /// else redraws is wrong by five seconds at most, not by minutes.
    pub(super) words: Vec<String>,
    pub(super) at: Instant,
}

/// What the end of a row says of how long the session has run: `since <1m`, `since 12m`, `since 3h`. A minute at a time and no finer: a reading that
/// finds one of the words changed asks for a frame, so a row that nothing else redraws is wrong by five seconds at most.
pub(super) fn since_words(now: SystemTime, since: Option<SystemTime>) -> String {
    let held = since.and_then(|since| now.duration_since(since).ok()).map_or(0, |held| held.as_secs());
    format!("since {}", crate::sidebar::age(held))
}

/// What the tip of a row says under the title: where the session is, and where a press goes.
pub(super) fn running_hint(folder: &str, agent: &str, screen: bool) -> String {
    if screen {
        format!("In {folder}. Press to open it in {agent}\u{2019}s own screen.")
    } else {
        format!("In {folder}. Press to open it as a Thread.")
    }
}

impl Workspace {
    /// Has the sessions that run now read, out of the way of the window, unless what was read is not older than `RUNNING_FOR`. Called with
    /// `card_follow` for the open panel only. What runs on another computer is for its own Cursio to say: this one has no question for it.
    pub(super) fn card_read_running(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        self.card_watch_running(cx);
        let all = self.session_all();
        let group = &mut self.files.card.running;
        let fresh = !group.due && group.found.as_ref().is_some_and(|found| found.root == root && found.all == all && found.at.elapsed() < RUNNING_FOR);
        if fresh || group.reading.is_some() {
            return;
        }
        group.due = false;
        // The seam of the files of the agents: in a test it is the homes the test said, and none otherwise, never a person's own.
        let Some(homes) = sessions::homes_here() else { return };
        let (root, now) = (root.to_path_buf(), sessions::wall_now());
        let mut roots = vec![root.clone()];
        if all {
            roots.extend(self.projects.recents.list().iter().take(RUNNING_PROJECTS).cloned());
        }
        // What the agents said they had is a list that is kept for minutes: it names the sessions, and the clock of a session is the one of
        // its own files (`sessions::file_clock`), so an answer that is old tells nothing wrong.
        let caches: Vec<asked::Cache> = self.files.card.heard.as_ref().map(|heard| heard.caches.clone()).unwrap_or_default();
        self.files.card.running.reading = Some(cx.spawn(async move |this, cx| {
            let asked = root.clone();
            let found = cx
                .background_executor()
                .spawn(async move {
                    let mut folders: Vec<PathBuf> = roots.iter().flat_map(|root| sessions::roots_of(root)).collect();
                    folders.sort();
                    folders.dedup();
                    let mut found = sessions::read_running(&homes, &folders, now);
                    found.extend(sessions::by_asked(&caches, now, |product, said| sessions::file_clock(&homes, product, said)));
                    let scope = if all { sessions::Scope::Everywhere } else { sessions::Scope::Folders(&folders) };
                    sessions::merge(found, &[], scope)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let group = &mut this.files.card.running;
                group.reading = None;
                let mut list = found;
                let now = sessions::wall_now();
                group.memory.settle(&mut list, now);
                let words: Vec<String> = list.iter().map(|one| since_words(now, one.since)).collect();
                // What is on the screen was true when it was drawn: a frame is asked for when the rows or what they say changed, and when what was
                // on the screen was too old to be believed (`running_now` left it out).
                let same = group.found.as_ref().is_some_and(|known| {
                    known.root == asked && known.all == all && known.list == list && known.words == words && known.at.elapsed() < RUNNING_BELIEVED
                });
                group.found = Some(Found { root: asked, all, list, words, at: Instant::now() });
                if !same {
                    cx.notify();
                }
            });
        }));
    }

    /// The loop that keeps the group fresh while the panel is open: every `RUNNING_FOR` it asks `card_follow`, which reads when a reading is
    /// due, and it ends with the panel. Nothing animates and no frame is asked for: a reading that changes the rows asks for one.
    fn card_watch_running(&mut self, cx: &mut Context<Self>) {
        if self.files.card.running.watching.is_some() {
            return;
        }
        self.files.card.running.watching = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(RUNNING_FOR).await;
                let kept = this.update(cx, |this, cx| {
                    if !this.files.sessions.open {
                        this.files.card.running.watching = None;
                        return false;
                    }
                    this.files.card.running.due = true;
                    this.card_follow(cx);
                    true
                });
                if !kept.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// The sessions of the group as the panel shows them now: what was read for this project and scope, less what a pane of this window
    /// holds (the rail and the tab are the row of that one), the one that began first at the top. None on another computer.
    pub(super) fn running_now(&self, root: &Path, cx: &gpui_kit::App) -> Vec<Running> {
        // A closed panel has no group, and what it read when it was last open is never told to the other lists (the earlier sessions of the tab list
        // are what they were while the panel is shut).
        if self.machine.is_some() || !self.files.sessions.open {
            return Vec::new();
        }
        let all = self.session_all();
        let Some(found) =
            self.files.card.running.found.as_ref().filter(|found| found.root == root && found.all == all && found.at.elapsed() < RUNNING_BELIEVED)
        else {
            return Vec::new();
        };
        let held: Vec<&str> = self.sessions_at_work(cx).into_iter().collect();
        sessions::merge(found.list.clone(), &held, sessions::Scope::Everywhere)
    }

    /// The ids of the sessions of the group: the list of the earlier ones does not tell them again (a file that was written to a moment
    /// ago is going on, and a session that an agent said it had is the same one).
    pub(super) fn running_ids(&self, root: &Path, cx: &gpui_kit::App) -> Vec<String> {
        self.running_now(root, cx).into_iter().map(|running| running.id).collect()
    }

    /// The group, to stand over the earlier sessions: its words, with how many there are, and a row for each. None when nothing runs (no
    /// group and no `0`).
    pub(super) fn running_group(&self, root: &Path, rect: Rect, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let list = self.running_now(root, cx);
        if list.is_empty() {
            return None;
        }
        let theme = self.theme;
        let now = sessions::wall_now();
        let rows: Vec<gpui_kit::AnyElement> =
            list.iter().enumerate().map(|(ix, running)| self.running_session_row(ix, running, now, rect, window, cx)).collect();
        let count = probe::named(div().child(list.len().to_string()), || "sessions-running-count".to_string());
        let head = probe::named(heading(RUNNING_WORD, theme).child(count), || "sessions-running-head".to_string());
        let group = div().w_full().flex_none().flex().flex_col().child(head).children(rows);
        Some(probe::named(group, || "sessions-running-group".to_string()).into_any_element())
    }

    /// The words that stand over the earlier sessions while the group is over them.
    pub(super) fn earlier_under_running(&self) -> gpui_kit::AnyElement {
        probe::named(heading(EARLIER_WORD, self.theme), || "sessions-earlier-head".to_string()).into_any_element()
    }

    /// A session that runs: the row of an earlier one (the agent's tile, the title, the end) with the folder as a chip before `since`.
    fn running_session_row(&self, ix: usize, running: &Running, now: SystemTime, rect: Rect, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let seen = Seen::File(running.past());
        let item = Item::of(&seen);
        let name = item.agent.as_str();
        let face = match crate::mark::auto_logo(name) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(rail::monogram(name)),
        };
        // The name a person gave the session is its name here too, as in the list of earlier ones.
        let given = self.session_given(&item.key);
        let title = tabs::first_non_empty([given.as_deref(), Some(item.title.as_str())], &item.agent);
        let home = crate::procinfo::home();
        let folder_name = projects::name_of(&running.folder);
        let since = since_words(now, running.since);
        // The room of the title: what is left of the row when the end and, if it fits, the chip are taken. A chip that would leave the
        // title less than `TITLE_LEAST` is not drawn: the tip says where the session is.
        let rest = calm::slot_width(window, &since);
        let chip_w = (calm::text_width(window, &folder_name, 11.0, gpui_kit::FontWeight::NORMAL) + CHIP_PAD).min(CHIP_MOST);
        let chip = !folder_name.is_empty() && calm::title_room(rect.w, rest, chip_w + design::SM) >= TITLE_LEAST;
        let screen = running.product.has_screen(self.machine.is_none());
        let hint = running_hint(&projects::shown(&running.folder, home.as_deref()), name, screen);
        let menu_open = self.files.card.has_menu() || self.pane_menu.is_some();
        let title_line = probe::named(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(SharedString::from(title.clone())),
            move || format!("sessions-running-title-{ix}"),
        );
        let chip_view = probe::named(
            div()
                .flex_none()
                .max_w(px(CHIP_MOST))
                .truncate()
                .px(px(CHIP_PAD / 2.0))
                .py(px(1.0))
                .rounded(px(design::R_SMALL))
                .bg(design::fill(&theme, design::Tone::Sunken))
                .text_size(px(11.0))
                .text_color(theme.text_faint)
                .child(SharedString::from(folder_name)),
            move || format!("sessions-running-folder-{ix}"),
        );
        let end = probe::named(
            div().flex_none().w(px(rest)).flex().justify_end().child(calm::meta_words(since, theme.text_faint)),
            move || format!("sessions-running-since-{ix}"),
        );
        let row = calm::list_row(("session-running", ix), calm::session_row_height(), theme)
            .child(super::session_badge(crate::mark::auto_rgb(name), face, None, theme))
            .child(title_line)
            .when(chip, |row| row.child(chip_view))
            .child(end)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                let go = this.session_default_go(&seen);
                this.session_go(&go, window, cx);
            }));
        let row = if menu_open { row } else { row.tooltip(calm::beside(rect.x + rect.w, widgets::tip_with(title, hint, theme))) };
        probe::named(row, move || format!("sessions-running-row-{ix}")).into_any_element()
    }

    /// What a script is told of the group: how many rows, and each one's agent, title, folder, since when and how it is known.
    pub(super) fn running_describe(&self, root: &Path, out: &mut String, cx: &gpui_kit::App) {
        let now = sessions::wall_now();
        let list = self.running_now(root, cx);
        // Nothing is said of a group that is not there: the report of a panel with no running session is what it was.
        if list.is_empty() {
            return;
        }
        out.push_str(&format!("sessions running group: {}\n", list.len()));
        for (ix, running) in list.iter().enumerate() {
            let folder = projects::name_of(&running.folder);
            let line = format!(
                "sessions running row {ix}: {} \"{}\" in {folder}, {} ({})\n",
                running.product.name(),
                running.title,
                since_words(now, running.since),
                running.known.word()
            );
            out.push_str(&line);
        }
    }
}
