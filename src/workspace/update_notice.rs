//! The notice that a newer Cursio is out: what the window learns from the check (`update_check.rs`), and what it keeps of it.
//!
//! The check is started once, by the window of this Mac, when the app starts (`start_update_check`, called from `start_listening`). It
//! reads `update.json` out of the way of the window, gives what was found at once, and, when the last answer is a day old or older, asks
//! (out of the way of the window too) as soon as no agent of this window is at work: it looks again after a minute, ten times at the
//! most, and then leaves the asking to the next start. The answer reaches the window through the task's own `update`, the way the answers
//! of the other background work do; nothing here is looked at by `render`.
//!
//! A window of another computer (`machine`) has nothing of it: the app is on this Mac, and so is its notice.
//!
//! What the person is told is a LIST of `Newer` rows, one for each thing that has a newer version out. Today the only row is Cursio's
//! own, and its button opens the page of the latest release; a row for an agent is a new `Newer` with a new `Action`, and nothing else
//! of the list changes.
//!
//! It is told in three places, one thing each, and never more than one of the card and the list at a time:
//! - the CARD, under the bar at the right, which comes ONCE for a version (the version it was drawn for is kept in `update.json`, so a
//!   restart does not bring it again). `Later` and `Update` put it away; neither takes the mark away.
//! - the MARK, a dot and the word `Update` at the right end of the bar, before its buttons; the dot alone where the bar has no room for
//!   the word (`dot_alone`). It stays while a newer version is out and the check is on.
//! - the LIST, a popover that the mark opens: a row for each newer thing, with its button, and one line of when it was looked.
//!
//! All three are drawn in the window's own layer, under the sheets that `Shell` draws (Settings, the first screen, the import), and the
//! card is not drawn while a pane asks the person something: it waits for the question to be answered. While one of those sheets is open
//! the shell says so (`set_update_covered`): the card waits under it, and comes when it is gone, and the list is put away, so that nothing
//! of the notice shows beside a sheet, dimmed and cut in half. The mark is the bar's, and stays.

use super::*;
use crate::design::{self, Surface as _, Tone, card as anatomy};
use crate::update_check::{self, Record, Step};
use crate::widgets::TipBeside as _;
use std::ffi::OsString;

/// How wide the card is, and the list; each is kept inside the window by the room of its right margin.
const CARD_WIDTH: f32 = 320.0;
const LIST_WIDTH: f32 = 344.0;
/// What the mark takes of the bar, with the gap that follows it: the dot alone is a button of the bar's own size; the dot with its word
/// is the dot (6), the room between (`XS`), the word `Update` at 12.5 points (41) and the room of its own on both sides (`SM`).
const MARK_DOT_ROOM: f32 = controls::ICON_BUTTON + controls::SM;
const MARK_WORD_ROOM: f32 = 6.0 + controls::XS + 41.0 + 2.0 * controls::SM + controls::SM;

/// The names of what the notice draws are known to a script only while they are drawn: each frame of the window says so first (a name
/// that is not drawn now stays where it was in the scripts' list until it is told to go). `update-check` and `about-update` are the
/// settings sheet's, which the shell draws, so the prefix is not `update-`.
pub(super) fn forget_names() {
    probe::forget_named("update-card");
    probe::forget_named("update-list");
    probe::forget_exact("update-mark");
}

/// Whether the mark is its dot alone in a window of this width: under the width at which the strip has the layout button
/// (`sidebar::WINDOW_LEAST`, 480 points). The word pushed the last two buttons of the bar out of a pane of 360 points.
pub(super) fn dot_alone(window_width: f32) -> bool {
    window_width < crate::sidebar::WINDOW_LEAST
}

/// What the mark takes of the bar at this window width, when it is drawn (0 when it is not): the bar keeps what is left (`bar_keeps`).
pub(super) fn mark_room(drawn: bool, window_width: f32) -> f32 {
    match (drawn, dot_alone(window_width)) {
        (false, _) => 0.0,
        (true, true) => MARK_DOT_ROOM,
        (true, false) => MARK_WORD_ROOM,
    }
}

/// What the button of a row does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
    /// Opens a page in the browser: the downloads of the latest release.
    OpenPage(String),
}

impl Action {
    /// The words on the button.
    pub(super) fn label(&self) -> &'static str {
        match self {
            Action::OpenPage(_) => "Update",
        }
    }

    /// What the button does, in the words of the card's second line.
    fn does(&self) -> &'static str {
        match self {
            Action::OpenPage(_) => "opens the download page",
        }
    }

    /// What a script knows the row by (`update-list-row-KEY`): the row of the app is `app`.
    fn key(&self) -> &'static str {
        match self {
            Action::OpenPage(_) => "app",
        }
    }
}

/// One thing that has a newer version out: its row in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Newer {
    /// What it is called: `Cursio`.
    pub(super) name: String,
    /// The version that runs.
    pub(super) installed: String,
    /// The newest there is.
    pub(super) newest: String,
    /// What the row's button does.
    pub(super) action: Action,
}

impl Newer {
    /// What the card says first, and the tooltip of the mark: `Cursio 0.1.0-alpha.2 is out`.
    pub(super) fn headline(&self) -> String {
        format!("{} {} is out", self.name, self.newest)
    }

    /// The line under it: what runs, and what the button does.
    pub(super) fn detail(&self) -> String {
        format!("You have {}. {} {}.", self.installed, self.action.label(), self.action.does())
    }

    /// The row's second line in the list: the version that runs, an arrow, and the newest.
    fn versions(&self) -> String {
        format!("{} \u{2192} {}", self.installed, self.newest)
    }
}

/// What the window knows of the notice.
pub(super) struct Notice {
    /// The rows of the list, none when nothing is newer (or the check is off): the mark is there while there is one.
    pub(super) rows: Vec<Newer>,
    /// The card that is up: a row whose version has not had its card yet. It goes when `Later` or `Update` is pressed, or the list is
    /// opened, and does not come again for that version (`Record::shown`).
    pub(super) card: Option<Newer>,
    /// Whether the list that the mark opens is open.
    pub(super) list: bool,
    /// What the list has the keyboard with, made when it is first opened.
    pub(super) focus: Option<FocusHandle>,
    /// When the answer that the rows come from was given (seconds since 1970): the list says how long ago.
    pub(super) looked: Option<u64>,
    /// What `update.json` holds, as this window last read or wrote it.
    pub(super) record: Record,
    /// The repository that is asked, once the check has started: none for a window that never asks.
    pub(super) repo: Option<String>,
    /// Where the record is kept.
    pub(super) path: PathBuf,
    /// The version that runs: the one of this build, and a test's own.
    pub(super) installed: String,
    /// The task that reads, waits and asks.
    pub(super) task: Option<Task<()>>,
    /// Whether a sheet of the shell (Settings, the Welcome, the import) is over the window: the card and the list wait under it, as a
    /// card beside a sheet would show half hidden and dimmed, and are there again when it is gone.
    pub(super) covered: bool,
}

impl Default for Notice {
    fn default() -> Self {
        Notice {
            rows: Vec::new(),
            card: None,
            list: false,
            focus: None,
            looked: None,
            record: Record::default(),
            repo: None,
            path: Record::path(),
            installed: env!("CARGO_PKG_VERSION").to_string(),
            task: None,
            covered: false,
        }
    }
}

impl Notice {
    /// Takes what a record says: the rows (one when its version is newer than the one that runs), and when the answer was given.
    /// What this window showed is its own: a record that comes from an ask keeps it.
    pub(super) fn learn(&mut self, mut record: Record) {
        if !self.record.shown.is_empty() {
            record.shown = std::mem::take(&mut self.record.shown);
        }
        self.looked = (record.answered != 0).then_some(record.answered);
        self.rows = match (record.newer_than(&self.installed), &self.repo) {
            (Some(newest), Some(repo)) => vec![Newer {
                name: "Cursio".to_string(),
                installed: self.installed.clone(),
                newest: newest.to_string(),
                action: Action::OpenPage(update_check::latest_url(repo)),
            }],
            _ => Vec::new(),
        };
        // The card is for a version that has not had it: the one that was drawn for is kept in the record, and one that was put away
        // stays away when the next answer is the same.
        let kept = self.card.take();
        self.card = self.rows.first().filter(|row| row.newest != record.shown).cloned().or(kept.filter(|row| self.rows.contains(row)));
        self.record = record;
    }

    /// The version `newest` has had its card (or was answered by the list): kept in the file, so that a restart does not bring it again.
    /// A window that asks nothing (no repository) has no file to keep it in.
    fn mark_shown(&mut self, newest: &str) {
        if self.record.shown != newest {
            self.record.shown = newest.to_string();
            if self.repo.is_some() {
                self.record.save(&self.path);
            }
        }
    }

    /// The check is turned off: nothing found is kept, in memory or in the file, and nothing is drawn.
    fn forget(&mut self) {
        self.rows.clear();
        self.card = None;
        self.list = false;
        self.looked = None;
        self.record = Record::default();
        if self.repo.is_some() {
            self.record.save(&self.path);
        }
    }
}

impl Workspace {
    /// Starts the check, when this window is the one of this Mac and a repository is told (`update_check::release_repo`): none is, for
    /// every build that is not a release, and then nothing runs and nothing is asked.
    pub(super) fn start_update_check(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        self.update_check_with(update_check::release_repo(), OsString::from("curl"), Record::path(), crate::agents::search_dirs(), cx);
    }

    /// `start_update_check` with the repository, the program, the file and the places that agents are searched in given: a test's stand-in
    /// for `curl`, its own folder and a folder of its own stand-ins for agents (a test that gives none looks at no agent, so that a real
    /// one on this Mac is never run by a test).
    pub(super) fn update_check_with(
        &mut self,
        repo: Option<String>,
        program: OsString,
        path: PathBuf,
        agent_dirs: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let Some(repo) = repo else { return };
        self.update.repo = Some(repo.clone());
        self.update.path = path.clone();
        if !self.config.check_updates() {
            // Off at the start: asks nothing, and what an earlier start found is let go.
            cx.background_executor()
                .spawn(async move {
                    if Record::load(&path) != Record::default() {
                        Record::default().save(&path);
                    }
                })
                .detach();
            return;
        }
        // A picture run has no time to wait for: it reads, asks and learns before the first frame.
        #[cfg(feature = "offscreen")]
        if crate::widgets::deterministic_clock() {
            let kept = Record::load(&path);
            self.update_learn(kept.clone(), false, cx);
            let asked = update_check::check(&program, &repo, kept, update_check::now());
            let asked = update_check::agents::check(&program, &agent_dirs, asked, update_check::now(), std::time::Duration::ZERO);
            self.update_learn(asked, true, cx);
            return;
        }
        self.update.task = Some(cx.spawn(async move |this, cx| {
            let kept = {
                let path = path.clone();
                cx.background_executor().spawn(async move { Record::load(&path) }).await
            };
            if this.update(cx, |this, cx| this.update_learn(kept, false, cx)).is_err() {
                return;
            }
            let mut waited = 0;
            let (app_due, agents_due) = loop {
                // The look: is the switch still on, is an ask still due (the app's, the agents', each with a day of its own), is an agent at
                // work in this window?
                let Ok((on, app, agents, working)) = this.update(cx, |this, cx| {
                    let (now, record) = (update_check::now(), &this.update.record);
                    (this.config.check_updates(), update_check::due(record, now), update_check::agents::due(record, now), this.any_agent_working(cx))
                }) else {
                    return;
                };
                if !on || !(app || agents) {
                    return;
                }
                match update_check::step(working, waited) {
                    Step::Ask => break (app, agents),
                    Step::Wait => {
                        waited += 1;
                        cx.background_executor().timer(update_check::WAIT).await;
                    }
                    Step::GiveUp => return,
                }
            };
            if app_due {
                let Ok(record) = this.update(cx, |this, _| this.update.record.clone()) else { return };
                let (curl, repo) = (program.clone(), repo.clone());
                let asked = cx.background_executor().spawn(async move { update_check::check(&curl, &repo, record, update_check::now()) }).await;
                let _ = this.update(cx, |this, cx| this.update_learn(asked, true, cx));
            }
            if agents_due {
                // The agents, one at a time: the places of the agents that are installed, each asked after the agent's own `--version`. An
                // agent may have started to work while the one before was looked at, so each look waits as the first did, out of the same
                // ten minutes; a pass that has to give up leaves no trace, and the next start makes it again.
                let candidates = cx.background_executor().spawn(async move { update_check::agents::candidates(&agent_dirs) }).await;
                let mut looks = Vec::new();
                for candidate in candidates {
                    if !looks.is_empty() {
                        cx.background_executor().timer(update_check::agents::PAUSE).await;
                    }
                    loop {
                        let Ok((on, working)) = this.update(cx, |this, cx| (this.config.check_updates(), this.any_agent_working(cx))) else {
                            return;
                        };
                        if !on {
                            return;
                        }
                        match update_check::step(working, waited) {
                            Step::Ask => break,
                            Step::Wait => {
                                waited += 1;
                                cx.background_executor().timer(update_check::WAIT).await;
                            }
                            Step::GiveUp => return,
                        }
                    }
                    let curl = program.clone();
                    looks.push(
                        cx.background_executor()
                            .spawn(async move {
                                let found = update_check::agents::look(&curl, &candidate);
                                (candidate.vendor, found)
                            })
                            .await,
                    );
                }
                // What was found is put into the record as the window has it now: what the person did while the looks went on (`Later`)
                // is theirs and stays.
                let _ = this.update(cx, |this, cx| {
                    let record = update_check::agents::learn(this.update.record.clone(), &looks, update_check::now());
                    this.update_learn(record, true, cx);
                });
            }
        }));
    }

    /// The window learns a record: what was kept (`asked` false) or what an ask came to (`asked` true: the file is written when it changed).
    pub(super) fn update_learn(&mut self, record: Record, asked: bool, cx: &mut Context<Self>) {
        // Turned off while the ask was out: what it found is not shown.
        if !self.config.check_updates() {
            return;
        }
        let changed = asked && record != self.update.record;
        self.update.learn(record);
        if changed {
            self.update.record.save(&self.update.path);
        }
        cx.notify();
    }

    /// The switch of Settings, About changed. Off: the mark goes at once and what was found is let go. On: nothing is asked before the
    /// next start, which is when the check is made.
    pub(super) fn update_switched(&mut self, on: bool, cx: &mut Context<Self>) {
        if !on {
            self.update.forget();
            cx.notify();
        }
    }

    /// What the notice tells: the rows of the list, none when the switch is off or this is the window of another computer.
    pub(super) fn update_rows(&self) -> &[Newer] {
        if self.machine.is_some() || !self.config.check_updates() { &[] } else { &self.update.rows }
    }

    /// Whether the bar has the mark.
    pub(super) fn update_mark_drawn(&self) -> bool {
        !self.update_rows().is_empty()
    }

    /// The mark: a dot and the word `Update`, or the dot alone in a narrow window. It is a button of the bar's own size and kind, lit when
    /// pointed at and while its list is open; its tooltip says what the card said.
    pub(super) fn render_update_mark(&self, window_width: f32, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let row = self.update_rows().first()?;
        let theme = self.theme;
        let open = self.update.list;
        let alone = dot_alone(window_width);
        let button = div()
            .id("update-mark")
            .h(px(controls::ICON_BUTTON))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(controls::XS))
            .rounded(px(controls::RADIUS))
            .cursor_pointer()
            .when(alone, |this| this.w(px(controls::ICON_BUTTON)))
            .when(!alone, |this| this.px(px(controls::SM)))
            .when(open, |this| this.selected_tone(&theme, Tone::Ground));
        let button = controls::lit_on(button, ElementId::from("update-mark"), open, controls::RADIUS, Tone::Ground, &theme, window, cx);
        Some(probe::named(
            button
                // The dot is how it stands, as the dots of the rail are: the quiet green of news that is good. The word is the bar's own ink.
                .child(widgets::dot(theme.done, if alone { 8.0 } else { 6.0 }))
                .when(!alone, |this| {
                    this.child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(if open { theme.text } else { theme.text_dim })
                            .child("Update"),
                    )
                })
                .tip_beside(widgets::tip_with(row.headline(), row.detail(), theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.toggle_update_list(window, cx);
                })),
            || "update-mark".to_string(),
        )
        .into_any_element())
    }

    /// The mark opens its list, or shuts it. Opening it answers the card, which says the same: the card is put away.
    pub(super) fn toggle_update_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.update.list {
            self.close_update_list(window, cx);
            return;
        }
        if self.update_rows().is_empty() {
            return;
        }
        self.update_card_done();
        self.update.list = true;
        let focus = self.update.focus.get_or_insert_with(|| cx.focus_handle()).clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The list is shut, and the keyboard goes back to the pane that had it.
    pub(super) fn close_update_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.update.list) {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// The card is over for the version it spoke of: put away, and kept as shown. The mark stays.
    fn update_card_done(&mut self) {
        if let Some(card) = self.update.card.take() {
            self.update.mark_shown(&card.newest);
        }
    }

    /// `Later`: the card goes, the mark stays.
    pub(super) fn update_later(&mut self, cx: &mut Context<Self>) {
        self.update_card_done();
        cx.notify();
    }

    /// The button of a row: what its action does, and the card and the list are put away (the mark stays until the version that runs is
    /// the newest).
    pub(super) fn update_press(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.update_rows().get(at).cloned() else { return };
        match &row.action {
            Action::OpenPage(url) => crate::links::open(url, cx),
        }
        self.update_card_done();
        self.close_update_list(window, cx);
        cx.notify();
    }

    /// What a script is told of the notice (`describe`): no line while nothing is newer (every window of a test and of a picture), else one
    /// line with each row and what is drawn of it: `card up`, `list open`, `card waits` (a card that a question, the overview or a sheet
    /// keeps back) or `mark only`.
    pub(super) fn describe_update(&self, cx: &gpui_kit::App) -> Option<String> {
        let rows = self.update_rows();
        if rows.is_empty() {
            return None;
        }
        let shown = if self.update.list {
            "list open"
        } else if self.update_card_now(cx).is_some() {
            "card up"
        } else if self.update.card.is_some() {
            "card waits"
        } else {
            "mark only"
        };
        let named: Vec<String> = rows.iter().map(|row| format!("{} {} -> {}", row.name, row.installed, row.newest)).collect();
        Some(format!("update: {} ({shown})\n", named.join("; ")))
    }

    /// Whether a sheet of the shell is over this window (the shell says so as it draws).
    pub fn update_covered(&self) -> bool {
        self.update.covered
    }

    /// A sheet of the shell came or went. Under one the card is not drawn and the list is put away (the keyboard is the sheet's); a card
    /// that was not drawn is not kept as shown, so it comes when the sheet is gone.
    pub fn set_update_covered(&mut self, covered: bool, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.update.covered, covered) != covered {
            if covered {
                self.update.list = false;
            }
            cx.notify();
        }
    }

    /// The card that is up, if it may be drawn now: not over the overview or a sheet of the shell, and not while a pane asks the person
    /// something (it waits, and is drawn when the question is answered).
    fn update_card_now(&self, cx: &gpui_kit::App) -> Option<Newer> {
        let card = self.update.card.clone().filter(|card| self.update_rows().contains(card))?;
        if self.overview.is_some() || self.update.list || self.update.covered {
            return None;
        }
        let agents = self.agents(cx);
        (!self.board_alerts(&agents, cx).urgent()).then_some(card)
    }

    /// What the notice draws over the window, under the sheets of the shell: the list that the mark opened, or else the card. A click
    /// anywhere else shuts the list, and so does Escape.
    pub(super) fn render_update_overlay(&mut self, size: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        // A list that was open when the switch went off is gone; the keyboard it held goes back to the pane.
        if !self.update.list && self.update.focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
            self.focus_current(window, cx);
        }
        let (width, _) = size;
        let wide = (width - 2.0 * INSET).max(0.0);
        let top = self.bar_height() + design::SM;
        if self.update.list {
            let rows = self.update_rows().to_vec();
            if rows.is_empty() {
                return None;
            }
            let focus = self.update.focus.clone()?;
            let mut list = anatomy::frame(&theme, Tone::Floating)
                .absolute()
                .top(px(top))
                .right(px(INSET))
                .w(px(wide.min(LIST_WIDTH)))
                .p(px(anatomy::PAD))
                .gap(px(anatomy::GAP))
                // What is inside is not "anywhere else".
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .child(anatomy::label(&theme, "Newer versions"));
            for (at, row) in rows.iter().enumerate() {
                if at > 0 {
                    list = list.child(design::divider(&theme, Tone::Floating));
                }
                let key = row.action.key();
                let press = probe::named(
                    widgets::button(("update-list-update", at), row.action.label(), widgets::Kind::Secondary, theme).on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.update_press(at, window, cx);
                        },
                    )),
                    move || format!("update-list-update-{key}"),
                );
                list = list.child(probe::named(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(design::MD))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(13.5))
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .text_color(theme.text)
                                        .child(SharedString::from(row.name.clone())),
                                )
                                .child(anatomy::sub(theme.text_dim).truncate().child(SharedString::from(row.versions()))),
                        )
                        .child(press),
                    move || format!("update-list-row-{key}"),
                ));
            }
            // When it was looked, in the words the app has for an age, and where the look is turned off.
            let looked = self
                .update
                .looked
                .map_or_else(String::new, |at| format!("Looked {}. ", crate::elapsed::ago(update_check::now().saturating_sub(at))));
            list = list.child(anatomy::sub(theme.text_faint).child(SharedString::from(format!("{looked}Settings, About turns the look off."))));
            let close = cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_update_list(window, cx));
            let close_again = cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_update_list(window, cx));
            return Some(
                div()
                    .id("update-list-layer")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .track_focus(&focus)
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" {
                            cx.stop_propagation();
                            this.close_update_list(window, cx);
                        }
                    }))
                    .on_mouse_down(MouseButton::Left, close)
                    .on_mouse_down(MouseButton::Right, close_again)
                    .child(controls::mount(probe::named(list, || "update-list".to_string()), "update-list"))
                    .into_any_element(),
            );
        }
        let card = self.update_card_now(cx)?;
        // The card is drawn for the first time now: the version is kept as shown once the frame is done.
        if self.update.record.shown != card.newest {
            cx.defer_in(window, |this, _, _| {
                if let Some(card) = this.update.card.clone() {
                    this.update.mark_shown(&card.newest);
                }
            });
        }
        let later = probe::named(
            widgets::button("update-card-later", "Later", widgets::Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.update_later(cx);
            })),
            || "update-card-later".to_string(),
        );
        let at = self.update_rows().iter().position(|row| *row == card).unwrap_or(0);
        let update = probe::named(
            widgets::button("update-card-update", card.action.label(), widgets::Kind::Secondary, theme).on_click(cx.listener(
                move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.update_press(at, window, cx);
                },
            )),
            || "update-card-update".to_string(),
        );
        Some(controls::mount(
            probe::named(
                anatomy::frame(&theme, Tone::Floating)
                    .absolute()
                    .top(px(top))
                    .right(px(INSET))
                    .w(px(wide.min(CARD_WIDTH)))
                    .p(px(anatomy::PAD))
                    .gap(px(anatomy::GAP))
                    // A press on the card is not a press on the pane under it.
                    .occlude()
                    .child(anatomy::head(&theme, card.headline(), [anatomy::sub(theme.text_dim).child(SharedString::from(card.detail()))]))
                    .child(anatomy::foot([later.into_any_element(), update.into_any_element()])),
                || "update-card".to_string(),
            ),
            "update-card",
        ))
    }

    /// Whether an agent is at work in a pane of this window: a Thread with a turn running, or a terminal whose agent says it works.
    fn any_agent_working(&self, cx: &gpui_kit::App) -> bool {
        self.panes.values().any(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.exited.is_none()
                && !terminal.lost
                && (terminal.chat().is_some_and(|log| log.working.is_some())
                    || terminal.status.as_ref().is_some_and(|status| status.state == AgentState::Working))
        })
    }
}
