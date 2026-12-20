//! The list of Threads at the side that a plugin gives, as the window asks for it, keeps it and puts its own back (`plugin_list_view.rs` draws it).
//!
//! A person who chose a list from a plugin (`[plugin.ID] sidebar_list`, written by the plugin's card in Settings and nowhere else) has it in the place of the rows of the window's own list as long
//! as the plugin runs and answers. The window never lets the plugin near what is the window's: it tells the plugin, in a bounded picture (`plugin_list::snapshot`), only what the list shows of each
//! Thread, asks only when that picture changed (never once for each frame, one question at a time, not sooner than a quarter of a second after the last: `plugin_list::provider`), and draws what comes
//! back as its own rows. The foot of the list, its search, its funnel, its plus and the strips under it, the menus of the rows, the keys and the Tab key are the window's and stand as they stand.
//!
//! Where the plugin fails (an error, a document that is not made as the guide says, no answer in four seconds, the code gone, the plugin turned off or taken away) the window's own rows are drawn
//! in that very frame, with the scroll, the folds and the filter that they had, because they were never touched; and for a failure a strip under the rows says why, with `Try again` and `Use the
//! standard list` (the second takes the choice back out of the file). Nothing here starts a plugin, turns one on, or asks twice for a thing that failed: that is the person's, or the breaker's.

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

use super::*;
use crate::config_edit::{Change, Setting};
use crate::plugin_host::{board_sections, sidebar_list};
use crate::plugin_list::document;
use crate::plugin_list::provider::{Fault, Kind, Next, PATIENCE, Provider};
use crate::plugin_list::snapshot::{self, PaneFact, Snapshot, State, ThreadFact};
use crate::plugin_proto::{PluginStatus, PluginSummary};
use crate::rail::Look;
use crate::sidebar::{self as model, Row};

/// Where an answer goes: the list at the side, or a section of the Board (`plugin_board.rs`). The two are asked for by one machinery and chosen apart.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Place {
    Side { plugin: String, list: String },
    Board { plugin: String, section: String },
}

impl Place {
    pub(super) fn plugin(&self) -> &str {
        match self {
            Place::Side { plugin, .. } | Place::Board { plugin, .. } => plugin,
        }
    }

    /// The function of the plugin that is asked for it (`sidebar_<id>` or `board_<id>`, `-` as `_`).
    pub(super) fn function(&self) -> String {
        match self {
            Place::Side { list, .. } => sidebar_list::function_of(list),
            Place::Board { section, .. } => board_sections::function_of(section),
        }
    }
}

/// What the window keeps of the lists that plugins give.
#[derive(Default)]
pub(crate) struct Lists {
    /// One for each place that is asked for now: what was asked, what stands, and how it failed if it did.
    pub(super) providers: BTreeMap<Place, Provider>,
    /// The question that is out and where its answer goes.
    tokens: HashMap<u64, Place>,
    last_token: u64,
    /// What a person pressed on the headings of a plugin's list: a group of a list, folded or open, over what the plugin said.
    folds: HashMap<(Place, String), bool>,
    /// The scroll of the plugin's list, which is its own: the window's list keeps the place it had.
    pub(super) scroll: ScrollHandle,
    /// The scroll of the well of each section of the Board, made when it is first drawn.
    pub(super) board_scrolls: std::cell::RefCell<BTreeMap<Place, ScrollHandle>>,
    /// The row last scrolled into view for the tab in front and for the one the keys picked, so that it is done once for each change and a person who scrolled away is left alone.
    pub(super) shown_front: Cell<Option<u64>>,
    pub(super) shown_pick: Cell<Option<u64>>,
    /// The time the window looks at the lists again by itself, and the task that waits for it.
    wake: Option<(Instant, Task<()>)>,
}

/// How a Thread of the window stands in the words of the picture.
fn state_of(look: Look) -> State {
    match look {
        Look::Working => State::Working,
        Look::Waiting => State::Waiting,
        Look::Done => State::Done,
        Look::Error => State::Failed,
        Look::Idle => State::Idle,
    }
}

/// How a pane stands, from the dot that its card has.
fn pane_state_of(status: Option<crate::mark::Status>) -> State {
    use crate::mark::Status;
    match status {
        Some(Status::Needs) => State::Waiting,
        Some(Status::Failed | Status::Limit) => State::Failed,
        Some(Status::Unseen) => State::Done,
        Some(Status::Working) => State::Working,
        None => State::Idle,
    }
}

/// The id that the plugin is given for the Thread of tab `tab`, and the one for a pane: the window's own numbers behind a letter, so that they say nothing else.
pub(super) fn thread_id(tab: u64) -> String {
    format!("t{tab}")
}

pub(super) fn pane_id(pane: u32) -> String {
    format!("p{pane}")
}

/// The tab that a Thread id names.
pub(super) fn tab_of(thread: &str) -> Option<u64> {
    thread.strip_prefix('t')?.parse().ok()
}

/// The pane that a pane id names.
pub(super) fn pane_of(pane: &str) -> Option<u32> {
    pane.strip_prefix('p')?.parse().ok()
}

/// What a plugin is told of one row of the list: only what the list shows of it.
pub(super) fn fact_of(row: &Row, name_of: &dyn Fn(&Path) -> String) -> ThreadFact {
    ThreadFact {
        id: thread_id(row.tab),
        title: row.title.clone(),
        project: row.project.as_deref().filter(|_| !row.pinned).map(snapshot::project_key),
        project_name: row.project.as_deref().filter(|_| !row.pinned).map(name_of),
        state: state_of(row.look),
        limit: row.limit,
        unread: row.unread,
        pinned: row.pinned,
        front: row.front,
        agents: u32::try_from(row.agents).unwrap_or(u32::MAX),
        minutes: row.held.map(|seconds| seconds / 60),
        parent: row.parent.map(|parent| thread_id(parent.tab)),
        panes: row.marks.iter().map(|mark| PaneFact { id: pane_id(mark.pane), state: pane_state_of(mark.status), focused: mark.focused }).collect(),
    }
}

/// What the lists of this window have to look at, worked out once for a frame from the rows that the window's own list holds: the rows, the tabs that the strip's scope and the funnel leave in the list,
/// and the ones among them that what is typed in the foot keeps.
pub(super) struct Frame {
    pub(super) rows: Vec<Row>,
    pub(super) by_tab: HashMap<u64, usize>,
    /// The tabs that the list shows, in the order that the window's own list has them.
    pub(super) in_list: Vec<u64>,
    /// Of those, the tabs that what is typed in the foot keeps (all of them where nothing is typed).
    pub(super) kept: HashSet<u64>,
    pub(super) filtering: bool,
}

impl Workspace {
    /// The place of the list at the side that a person chose and that can be asked for now: the plugin is code that runs in this window, it offers the list, and the window's list is the one that stands
    /// for the whole of the window (the tabs are in the column, and this Mac is the only computer in it: the rows of other computers are the window's and no plugin's).
    pub(super) fn plugin_side_place(&self, cx: &gpui_kit::App) -> Option<Place> {
        let chosen = self.plugin_side_chosen(cx)?;
        let plugin = self.plugins.iter().find(|plugin| plugin.id == chosen.plugin)?;
        (plugin.status == PluginStatus::Running).then_some(Place::Side { plugin: chosen.plugin, list: chosen.list })
    }

    /// The choice that the file holds, as far as the window can honour it at all: the plugin is code of this computer that offers the list, whether it runs or not (a failed one says so in a strip).
    pub(super) fn plugin_side_chosen(&self, cx: &gpui_kit::App) -> Option<sidebar_list::Chosen> {
        if self.machine.is_some() || !self.vertical() || self.config.plugin.is_empty() || self.machines.read(cx).chips.len() > 1 {
            return None;
        }
        sidebar_list::chosen(&self.config).into_iter().find(|chosen| {
            self.plugins.iter().any(|plugin| {
                plugin.id == chosen.plugin
                    && plugin.kind == crate::plugin_proto::PluginKind::Luau
                    && !matches!(plugin.status, PluginStatus::Off)
                    && plugin.sidebar_lists.iter().any(|list| list.id == chosen.list)
            })
        })
    }

    /// The plugin's list is what the window draws now, and the keys walk: asked for, answered, not failed. A list that is not drawn (the tabs along the top, the Board over the column) is not.
    pub(super) fn plugin_list_stands(&self, cx: &gpui_kit::App) -> bool {
        self.plugin_side_place(cx).and_then(|place| self.plugin_state.lists.providers.get(&place)).is_some_and(|provider| provider.active().is_some())
    }

    /// The rows of the window's own list as the plugin's list is made from them. The tabs that the strip's scope puts out of the list, or the funnel's filter, are not there, so that a plugin sees what the
    /// person sees and no other project's Thread; what is typed in the foot narrows the rows afterwards and is not told.
    pub(super) fn plugin_frame(&self, cx: &gpui_kit::App) -> Frame {
        let rows = self.sidebar_rows(cx);
        let scope = self.strip_scope.as_deref().filter(|_| self.list_narrowed_now());
        let sections = model::sections_named(scope, &rows, self.sidebar.activity, &[], &|root| self.config.project_label(root));
        let in_list: Vec<u64> = sections.iter().flat_map(|section| &section.groups).flat_map(|group| &group.rows).map(|at| rows[*at].tab).collect();
        let typed = self.foot_text(cx);
        let filtering = !typed.is_empty();
        let kept: HashSet<u64> = if filtering {
            let narrowed = super::foot_narrow::narrowed_by(&rows, sections, &typed, &self.foot_computer(cx));
            narrowed.iter().flat_map(|section| &section.groups).flat_map(|group| &group.rows).map(|at| rows[*at].tab).collect()
        } else {
            in_list.iter().copied().collect()
        };
        let by_tab = rows.iter().enumerate().map(|(at, row)| (row.tab, at)).collect();
        Frame { rows, by_tab, in_list, kept, filtering }
    }

    /// The picture that the plugin is told, from the frame.
    pub(super) fn plugin_snapshot(&self, frame: &Frame) -> Snapshot {
        let name_of = |root: &Path| self.config.project_label(root);
        Snapshot::of(frame.in_list.iter().filter_map(|tab| frame.by_tab.get(tab)).map(|at| fact_of(&frame.rows[*at], &name_of)).collect())
    }

    /// Looks at what the lists need and does it: the places that are asked for are known, a place that is no longer one is let go at once (and the window's own rows are drawn again in this very
    /// frame), a picture that is not the one that was asked of is asked for, and the next look is arranged for the time that something is due. Called when the window is drawn, and cheap
    /// where nothing is chosen: it reads the file's choice and returns.
    pub(super) fn plugin_lists_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.config.plugin.is_empty() && self.plugin_state.lists.providers.is_empty() {
            return;
        }
        let now = Instant::now();
        if self.plugin_state.lists.wake.as_ref().is_some_and(|(at, _)| *at <= now) {
            self.plugin_state.lists.wake = None;
        }
        // The list at the side is asked for only while it can be drawn: the tabs are in the column and nothing covers it. The sections of the Board are asked for only while the Board is open, which is
        // also when the list is covered: the two are never asked for together.
        let wanted: Option<Place> = self.plugin_side_place(cx).filter(|_| bar::sidebar_rows_drawn(true, self.overview.is_some(), self.gallery));
        let board: Vec<Place> = if self.overview.is_some() {
            self.plugin_board_places().into_iter().filter(|place| self.plugin_runs(place.plugin())).collect()
        } else {
            Vec::new()
        };
        let lists = &mut self.plugin_state.lists;
        let held = lists.providers.len();
        let wanted_now = |place: &Place| wanted.as_ref() == Some(place) || board.contains(place);
        lists.providers.retain(|place, _| wanted_now(place));
        lists.tokens.retain(|_, place| wanted_now(place));
        if lists.providers.len() != held {
            cx.notify();
        }
        let mut due: Option<Instant> = None;
        if let Some(place) = wanted {
            let frame = self.plugin_frame(cx);
            let snapshot = self.plugin_snapshot(&frame);
            due = self.plugin_place_follow(&place, &snapshot, now, cx);
        }
        if !board.is_empty() {
            let frame = self.plugin_board_frame(cx);
            let snapshot = self.plugin_snapshot(&frame);
            for place in &board {
                let next = self.plugin_place_follow(place, &snapshot, now, cx);
                due = [due, next].into_iter().flatten().min();
            }
        }
        self.plugin_lists_wake(due, window, cx);
    }

    /// One place: the question that is due is sent, the one that was not answered in time is given up, and the time that the window has to look again is given back.
    fn plugin_place_follow(&mut self, place: &Place, snapshot: &Snapshot, now: Instant, cx: &mut Context<Self>) -> Option<Instant> {
        let fingerprint = snapshot.fingerprint();
        let lists = &mut self.plugin_state.lists;
        let provider = lists.providers.entry(place.clone()).or_default();
        let gave_up = provider.expire(now);
        let next = provider.next(fingerprint, now);
        if gave_up {
            lists.tokens.retain(|_, held| held != place);
            cx.notify();
        }
        match next {
            Next::Nothing => None,
            Next::Later(at) => Some(at),
            Next::Ask => {
                lists.last_token += 1;
                let token = lists.last_token;
                let sent = self.luau_ask(token, place.plugin(), &place.function(), snapshot.to_json());
                let lists = &mut self.plugin_state.lists;
                let provider = lists.providers.get_mut(place)?;
                if sent {
                    lists.tokens.insert(token, place.clone());
                    provider.sent(token, fingerprint, snapshot.known(), now);
                    Some(now + PATIENCE)
                } else {
                    provider.refused("its code does not run in this window".to_string());
                    cx.notify();
                    None
                }
            }
        }
    }

    /// The window looks at the lists again at `at`, by a draw of its own: a timer that stands replaces any earlier one that is later, and none is kept where nothing is due.
    fn plugin_lists_wake(&mut self, at: Option<Instant>, window: &mut Window, cx: &mut Context<Self>) {
        let lists = &mut self.plugin_state.lists;
        let Some(at) = at else {
            lists.wake = None;
            return;
        };
        if lists.wake.as_ref().is_some_and(|(held, _)| *held <= at) {
            return;
        }
        let wait = at.saturating_duration_since(Instant::now());
        lists.wake = Some((
            at,
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            }),
        ));
    }

    /// What the half of Luau said to a question: the document is held to what the question told, and what is not a document is a failure with its words.
    pub(super) fn plugin_list_answered(&mut self, token: u64, plugin: &str, answer: Result<serde_json::Value, (String, String)>, cx: &mut Context<Self>) {
        let lists = &mut self.plugin_state.lists;
        let Some(place) = lists.tokens.remove(&token) else { return };
        if place.plugin() != plugin {
            return;
        }
        let Some(provider) = lists.providers.get_mut(&place) else { return };
        let Some(known) = provider.known_of(token) else { return };
        let taken = match answer {
            Ok(value) => document::parse(&value, &known).map_err(|why| Fault { kind: Kind::Malformed, why }),
            Err((code, words)) => Err(Fault { kind: if code == crate::plugin_proto::ERR_TIMEOUT { Kind::Slow } else { Kind::Error }, why: words }),
        };
        if provider.answered(token, taken) {
            cx.notify();
        }
    }

    /// The plugin's state changed (it was turned off or on, it failed or was started again, the file changed): a plugin that is not running has no list, so the window's own rows are drawn at once, and
    /// one that runs again is asked afresh. The choice stays in the file whatever happens here. `before` is the list of plugins that the window held until now.
    pub(super) fn plugin_lists_changed(&mut self, before: &[PluginSummary], cx: &mut Context<Self>) {
        let up: Vec<String> = self.plugins.iter().filter(|plugin| plugin.status == PluginStatus::Running).map(|plugin| plugin.id.clone()).collect();
        // The plugins whose own entry is not what it was. A list that failed is forgiven for a change of its own plugin and for no other: a second plugin that goes, comes back or fails (an add-on in the rows,
        // a line of its own in a Thread) is no news of the code that failed, and asking that code again for it would run what nobody said to run again.
        let changed: Vec<String> = self.plugins.iter().filter(|now| before.iter().find(|old| old.id == now.id).is_none_or(|old| old != *now)).map(|now| now.id.clone()).collect();
        let lists = &mut self.plugin_state.lists;
        let held = lists.providers.len();
        lists.providers.retain(|place, _| up.iter().any(|id| id == place.plugin()));
        lists.tokens.retain(|_, place| up.iter().any(|id| id == place.plugin()));
        if held != lists.providers.len() {
            cx.notify();
        }
        // A plugin whose code started again (the breaker did it, or a person turned it off and on) is not trusted with what the code before it said, and what it failed at is no reason to stay away.
        for (place, provider) in lists.providers.iter_mut() {
            if provider.fault().is_some() && changed.iter().any(|id| id == place.plugin()) {
                provider.restarted();
            }
        }
    }

    /// The fold of a group of the plugin's list: what a person pressed, else what the document said.
    pub(super) fn plugin_fold(&self, place: &Place, group: &str, said: bool) -> bool {
        self.plugin_state.lists.folds.get(&(place.clone(), group.to_string())).copied().unwrap_or(said)
    }

    /// A press on the heading of a group of the plugin's list folds it or opens it.
    pub(super) fn plugin_toggle_fold(&mut self, place: &Place, group: &str, now: bool, cx: &mut Context<Self>) {
        self.plugin_state.lists.folds.insert((place.clone(), group.to_string()), !now);
        cx.notify();
    }

    /// The tabs in the order that the plugin's list draws them, for the keys: none when the plugin's list is not what is drawn.
    pub(super) fn plugin_list_order(&self, cx: &gpui_kit::App) -> Option<Vec<usize>> {
        let place = self.plugin_side_place(cx)?;
        let standing = self.plugin_state.lists.providers.get(&place)?.active()?;
        let frame = self.plugin_frame(cx);
        let doc = super::plugin_list_view::shown_doc(&standing.doc, &frame);
        let stops = doc.stops(&|id, said| self.plugin_fold(&place, id, said));
        let mut order: Vec<usize> = Vec::new();
        for stop in stops {
            if let Some(at) = tab_of(&stop.thread).and_then(|tab| frame.by_tab.get(&tab)) {
                let place = frame.rows[*at].place;
                if !order.contains(&place) {
                    order.push(place);
                }
            }
        }
        // The Threads that came after the question are drawn after the plugin's own, and the keys go to them too.
        for tab in super::plugin_list_view::newcomers(&standing.known, &frame) {
            if let Some(at) = frame.by_tab.get(&tab) {
                let place = frame.rows[*at].place;
                if !order.contains(&place) {
                    order.push(place);
                }
            }
        }
        Some(order)
    }

    /// The pane that a press on the row of `tab` brings to the front, when the plugin named one for it: the exact jump of a row that is about a pane.
    pub(super) fn plugin_list_pane_of(&self, tab: u64, cx: &gpui_kit::App) -> Option<PaneId> {
        let place = self.plugin_side_place(cx)?;
        let standing = self.plugin_state.lists.providers.get(&place)?.active()?;
        let wanted = thread_id(tab);
        standing.doc.stops(&|_, said| said).into_iter().find(|stop| stop.thread == wanted).and_then(|stop| stop.pane).and_then(|pane| pane_of(&pane))
    }

    /// `Try again` was pressed: the failure is forgotten and the list is asked for as the window stands.
    pub(super) fn plugin_list_try_again(&mut self, cx: &mut Context<Self>) {
        for provider in self.plugin_state.lists.providers.values_mut() {
            provider.retry();
        }
        cx.notify();
    }

    /// `Use the standard list` was pressed: the choice is taken out of the file, so the window's own rows are what is drawn, now and after.
    pub(super) fn plugin_list_put_aside(&mut self, plugin: &str, cx: &mut Context<Self>) {
        let change = Change::SetPluginSetting { id: plugin.to_string(), key: sidebar_list::CHOICE_KEY.to_string(), value: Setting::Text(String::new()) };
        if let Err(problem) = crate::config_edit::save(&[change]) {
            eprintln!("cursio: {problem}");
        }
        self.plugin_list_left(plugin, cx);
    }

    /// The window's own side of putting a list aside: what it knows of the plugin's list is let go and the choice stands empty here, without waiting for the file watcher to hear what the window wrote
    /// itself, so the window's own rows are what is drawn from the next frame.
    pub(super) fn plugin_list_left(&mut self, plugin: &str, cx: &mut Context<Self>) {
        self.plugin_state.lists.providers.clear();
        self.plugin_state.lists.tokens.clear();
        if let Some(entry) = self.config.plugin.get_mut(plugin) {
            entry.settings.insert(sidebar_list::CHOICE_KEY.to_string(), serde_json::Value::String(String::new()));
        }
        cx.notify();
    }
}
