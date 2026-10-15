//! The list of the sessions that are over, the way the person arranges it: the ones they pinned over the others, the ones they hid
//! out of it, a filter by words and by agent, and the folders of all projects when "All folders" is asked for. A row can be
//! named (a double click, or the pencil), and has a menu (the three dots, or the right button).
//!
//! What the person did is in `session_marks` (a file of Cursio's own, never in a folder of an agent); here is what the list
//! makes of it: the pure part first (`arrange`: which rows, in which order, how many hidden), and under it what is drawn.

use super::session_marks::{self, Edit, Marks};
use super::*;
use std::collections::BTreeSet;

/// How many sessions are read of a project, and of all folders (the newest ones): more than the list shows at first, so that
/// a pin or a filter has something to work on.
pub(super) const READ_PROJECT: usize = 60;
pub(super) const READ_ALL: usize = 120;
/// How many of the rows under the days show before "More sessions": a filter looks through all that were read.
const SHOWN: usize = 12;
/// How many of them are read for what they used and how they ended: the newest ones, which are the ones that are seen.
pub(super) const DIGESTS: usize = 24;
/// How long a click on a row waits to see whether it is the first of two: a double click names the session, and a click goes back to it.
const DOUBLE: Duration = Duration::from_millis(250);
/// How long what was read of the marks file is believed: another window may have written to it since.
pub(super) const MARKS_FOR: Duration = Duration::from_secs(3);

// ---- the pure part: which rows, in which order ---------------------------------------------------------------------------

/// One row of the list as the arranging sees it: what a session is, whichever way it was told of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Item {
    /// What it is kept under in the marks (`session_marks::key_of`).
    pub key: String,
    /// The agent, as the row calls it ("Claude Code").
    pub agent: String,
    /// What the agent calls it: what was asked first, or the title it gave.
    pub title: String,
    pub cwd: PathBuf,
    pub at: Option<SystemTime>,
}

impl Item {
    fn of(seen: &Seen) -> Item {
        match seen {
            Seen::File(past) => Item {
                key: sessions::name_key(past.product, &past.id),
                agent: past.product.name().to_string(),
                title: past.title.clone(),
                cwd: past.cwd.clone(),
                at: Some(past.at),
            },
            Seen::Said(said) => Item {
                key: session_marks::key_of(&said.agent, &said.id),
                agent: said.agent.clone(),
                title: said.title_said(),
                cwd: PathBuf::from(&said.cwd),
                at: said.when(),
            },
        }
    }
}

/// What an agent is told by in the chips and the filter: the same for the names it is known by.
pub(super) fn agent_key(agent: &str) -> String {
    match sessions::Product::named(agent) {
        Some(product) => product.key().to_string(),
        None => agent.trim().to_ascii_lowercase(),
    }
}

/// What the head of the list asks to be shown.
#[derive(Clone, Debug, Default)]
pub(super) struct Filter {
    /// Words that all have to be in the name, the title, the folder or the agent of a session (in any case).
    pub text: String,
    /// The agents that are shown (`agent_key`): none is all of them.
    pub agents: BTreeSet<String>,
    /// The sessions that were hidden are listed too.
    pub hidden: bool,
}

impl Filter {
    /// Whether it leaves some of the sessions out (the hidden ones aside).
    pub(super) fn narrows(&self) -> bool {
        !self.text.trim().is_empty() || !self.agents.is_empty()
    }
}

/// The rows of the list, by their place in the items: the pinned ones, the others, and how many were hidden.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Arranged {
    pub pinned: Vec<usize>,
    pub rest: Vec<usize>,
    /// How many of the sessions that the filter lets through are hidden.
    pub hidden: usize,
}

/// Which of the items are listed and in which order: the pinned ones first, then the others, each group the newest first (the
/// order the items come in is kept for sessions of one time). What the person named is what is looked through, as well as the
/// title the agent gave and the folder.
pub(super) fn arrange(items: &[Item], marks: &Marks, filter: &Filter, home: Option<&Path>) -> Arranged {
    let words: Vec<String> = filter.text.split_whitespace().map(str::to_lowercase).collect();
    let mut out = Arranged::default();
    for (at, item) in items.iter().enumerate() {
        if !filter.agents.is_empty() && !filter.agents.contains(&agent_key(&item.agent)) {
            continue;
        }
        if !words.is_empty() {
            let hay = format!(
                "{} {} {} {}",
                marks.name(&item.key).unwrap_or_default(),
                item.title,
                projects::shown(&item.cwd, home),
                item.agent
            )
            .to_lowercase();
            if !words.iter().all(|word| hay.contains(word.as_str())) {
                continue;
            }
        }
        if marks.hidden(&item.key) {
            out.hidden += 1;
            if !filter.hidden {
                continue;
            }
        }
        if marks.pinned(&item.key) {
            out.pinned.push(at);
        } else {
            out.rest.push(at);
        }
    }
    // Stable: sessions of one time stay as they came.
    out.pinned.sort_by_key(|&at| std::cmp::Reverse(items[at].at));
    out.rest.sort_by_key(|&at| std::cmp::Reverse(items[at].at));
    out
}

/// The agents that have a row, for the chips: what each is told by, what the chip says, and how many rows it has.
pub(super) fn agents_of(items: &[Item]) -> Vec<(String, String, usize)> {
    let mut by: std::collections::BTreeMap<String, (String, usize)> = std::collections::BTreeMap::new();
    for item in items {
        by.entry(agent_key(&item.agent)).or_insert_with(|| (item.agent.clone(), 0)).1 += 1;
    }
    by.into_iter().map(|(key, (name, count))| (key, name, count)).collect()
}

/// The agents that have a chip in the head of the list whether or not a session of theirs is in it, in the order the chips stand: a
/// place that does not move while the list is read, and that does not depend on which agents the person has used.
const CHIP_AGENTS: [sessions::Product; 6] = [
    sessions::Product::Claude,
    sessions::Product::Codex,
    sessions::Product::Cursor,
    sessions::Product::Omp,
    sessions::Product::Pi,
    sessions::Product::OpenCode,
];

/// What the chip of an agent says. A chip has little room, and the row names the agent in full ("Claude Code", "Cursor Agent").
fn chip_word(product: sessions::Product) -> &'static str {
    match product {
        sessions::Product::Claude => "Claude",
        sessions::Product::Codex => "Codex",
        sessions::Product::Cursor => "Cursor",
        sessions::Product::Omp => "omp",
        sessions::Product::Pi => "pi",
        sessions::Product::OpenCode => "OpenCode",
    }
}

/// A chip of the head of the list: "All", or an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Chip {
    /// What the filter knows the agent by (`agent_key`); none for the chip of all of them.
    pub key: Option<String>,
    /// What it says.
    pub word: String,
    /// How many of the sessions that were read are the agent's (for "All", all of them).
    pub count: usize,
    /// Whether it is chosen: "All" when no agent is, an agent when it is one of those that are.
    pub on: bool,
    /// What the scripted runs call it, after `sessions-filter-` (`ctl sessions-filter-claude`).
    pub slug: String,
}

/// The chips of the head of the list: "All", then each agent Cursio can list sessions of (so that one click is enough to look at
/// one agent's), then any other agent that has a row (one that an ACP agent said it had) or is chosen still, so that it can be let
/// go of. `on` is the agents that are chosen: none is all of them.
pub(super) fn chips_of(items: &[Item], on: &BTreeSet<String>) -> Vec<Chip> {
    let present = agents_of(items);
    let count_of = |key: &str| present.iter().find(|(have, ..)| have == key).map_or(0, |(_, _, count)| *count);
    let slug_of = |word: &str| probe::slug(word, || "agent".to_string());
    let mut chips = vec![Chip { key: None, word: "All".to_string(), count: items.len(), on: on.is_empty(), slug: "all".to_string() }];
    for product in CHIP_AGENTS {
        let (key, word) = (product.key(), chip_word(product));
        chips.push(Chip { key: Some(key.to_string()), word: word.to_string(), count: count_of(key), on: on.contains(key), slug: slug_of(word) });
    }
    let others = present.iter().map(|(key, name, count)| (key.as_str(), name.as_str(), *count));
    let gone = on.iter().map(|key| (key.as_str(), key.as_str(), 0));
    for (key, word, count) in others.chain(gone) {
        if chips.iter().all(|chip| chip.key.as_deref() != Some(key)) {
            chips.push(Chip { key: Some(key.to_string()), word: word.to_string(), count, on: on.contains(key), slug: slug_of(word) });
        }
    }
    chips
}

/// The chips the head draws: `chips_of`, less the agents that have no session in the list and are not chosen (drawn, they wrapped
/// the row onto a second and a third line of chips that lead to nothing). "All", an agent that has a session and one that is
/// chosen (so that it can be let go of) stay. While nothing is listed (it is still being read, or there is none) every chip is
/// drawn, so that the row is not left with a lone "All".
fn shown_chips(items: &[Item], on: &BTreeSet<String>) -> Vec<Chip> {
    chips_of(items, on).into_iter().filter(|chip| items.is_empty() || chip.key.is_none() || chip.count > 0 || chip.on).collect()
}

/// The agents that are chosen after a click on a chip: "All" (no key) lets go of them, an agent is chosen when it was not, and let
/// go of when it was (so the chips add up, and letting go of the last one is "All" again).
pub(super) fn after_click(on: &BTreeSet<String>, key: Option<&str>) -> BTreeSet<String> {
    let mut on = on.clone();
    match key {
        None => on.clear(),
        Some(key) => {
            if !on.remove(key) {
                on.insert(key.to_string());
            }
        }
    }
    on
}

/// What a row says of how much there was to a session, in a few letters, from what was read of its file (`sessions::digest`): the
/// tokens it used. Nothing when the file was not read yet, when it used none, or when the agent keeps no file of its own to read.
pub(super) fn badge_of(digest: Option<&sessions::Digest>) -> Option<String> {
    let usage = digest?.usage.filter(|usage| usage.total() > 0)?;
    Some(format!("{} tok", sessions::tokens_said(usage.total())))
}

/// What the menu of a session offers: the label, the name the probes know it by, and what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SessionDo {
    Resume,
    Chat,
    Rename,
    Pin,
    Hide,
    CopyId,
    CopyCommand,
    Reveal,
    /// Fork it, or hand it to another agent (see `workspace::handoff`).
    Carry(crate::workspace::handoff::Carry),
}

/// The lines of the menu of a session, in order. What a session cannot do is not offered: a chat only where the agent can be
/// gone back to as one, the agent's own screen only where it has one, the command only where there is one to type, and the file
/// only where it is on this computer.
pub(super) fn menu_lines(
    terminal: bool,
    chat: bool,
    command: bool,
    file: bool,
    pinned: bool,
    hidden: bool,
) -> Vec<(&'static str, &'static str, SessionDo)> {
    let mut lines = Vec::new();
    if terminal {
        lines.push(("Resume in terminal", "resume", SessionDo::Resume));
    }
    if chat {
        lines.push(("Resume as chat", "chat", SessionDo::Chat));
    }
    lines.push(("Rename\u{2026}", "rename", SessionDo::Rename));
    lines.push((if pinned { "Unpin" } else { "Pin to the top" }, "pin", SessionDo::Pin));
    lines.push((if hidden { "Show in the list" } else { "Hide from the list" }, "hide", SessionDo::Hide));
    lines.push(("Copy session id", "copy-id", SessionDo::CopyId));
    if command {
        lines.push(("Copy resume command", "copy-command", SessionDo::CopyCommand));
    }
    if file {
        lines.push(("Reveal the file in Finder", "reveal", SessionDo::Reveal));
    }
    lines
}

// ---- what is drawn -----------------------------------------------------------------------------------------------------

/// The menu of a session, open where it was asked for.
pub(super) struct SessionMenu {
    at: (f32, f32),
    popup: Entity<PopupMenu>,
    _let_go: Subscription,
}

/// Where a click on a row goes.
#[derive(Clone)]
enum Go {
    /// A session that has a command of the agent's own: in a terminal, or as a chat.
    Past(sessions::Past, bool),
    /// A session an agent said it had, which goes back as a chat only.
    Asked(asked::Said),
}

impl Workspace {
    // ---- reading the marks ---------------------------------------------------------------------------------------------

    /// What the person named a session, when they did: the marks first, and the names an older layout kept for a session that
    /// has none there (they are moved to the file the first time it is read).
    pub(super) fn session_given(&self, key: &str) -> Option<String> {
        let card = &self.files.card;
        card.marks.name(key).map(str::to_string).or_else(|| card.names.get(key).cloned())
    }

    /// Whether the list is of all folders. A project on another computer is of that computer's folder only: it has no question
    /// for the others.
    pub(super) fn session_all(&self) -> bool {
        self.files.card.all_folders && self.machine.is_none()
    }

    /// Reads the marks file again when what was read is old, and takes the names of an older layout into it (once). Called
    /// where the panels are kept up to date.
    pub(super) fn card_read_marks(&mut self, cx: &mut Context<Self>) {
        if self.files.card.marks_at.is_some_and(|at| at.elapsed() < MARKS_FOR) {
            return;
        }
        let (marks, safe) = session_marks::import(&session_marks::path(), &self.files.card.names);
        let card = &mut self.files.card;
        let changed = card.marks != marks;
        card.marks = marks;
        card.marks_at = Some(Instant::now());
        if safe && !card.names.is_empty() {
            card.names.clear();
            self.touch(cx);
        }
        if changed {
            cx.notify();
        }
    }

    /// Changes one mark of one session, on what the file says now (see `session_marks::edit`).
    pub(super) fn mark_session(&mut self, key: &str, edit: Edit, cx: &mut Context<Self>) {
        let (marks, saved) = session_marks::edit(&session_marks::path(), key, &edit, session_marks::now_ms());
        let card = &mut self.files.card;
        if let Some(marks) = marks {
            card.marks = marks;
            card.marks_at = Some(Instant::now());
            // A name an older layout kept is not the name any more, whatever the file says.
            if matches!(edit, Edit::Name(_)) {
                card.names.remove(key);
            }
        }
        if let Err(why) = saved {
            cx.emit(WorkspaceEvent::Tell(format!("What was done to the sessions could not be saved: {why}")));
        }
        cx.notify();
    }

    // ---- the head: the filter, the scope, the agents ---------------------------------------------------------------------

    /// What was typed to filter the sessions.
    pub(super) fn session_query(&self, cx: &gpui_kit::App) -> String {
        self.files.card.filter.as_ref().map(|field| field.read(cx).text().trim().to_string()).unwrap_or_default()
    }

    /// What the head of the list asks for.
    fn session_filter(&self, cx: &gpui_kit::App) -> Filter {
        let card = &self.files.card;
        Filter { text: self.session_query(cx), agents: card.chips.clone(), hidden: card.show_hidden }
    }

    /// The place the filter is typed in, made the first time the panel is drawn; and the keyboard is given back from a menu
    /// that is not there any more. Called with every frame.
    pub(in crate::workspace) fn session_tend(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.sessions.open && self.files.card.filter.is_none() {
            let theme = self.theme;
            let field = cx.new(|cx| Field::new("Filter sessions", theme, 12.5, window, cx));
            cx.subscribe_in(&field, window, |_, _, _: &FieldEvent, _, cx| cx.notify()).detach();
            self.files.card.filter = Some(field);
        }
        let card = &mut self.files.card;
        if card.menu.is_none() && card.menu_focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
            card.menu_focus = None;
            self.focus_current(window, cx);
        }
    }

    /// The keyboard goes to the filter.
    fn session_filter_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.files.card.filter.clone() {
            let focus = field.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// What is typed in the filter is taken back, and the keyboard is the pane's again.
    fn session_filter_clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.files.card.filter.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// The list is of this project, or of all folders.
    fn set_session_scope(&mut self, all: bool, cx: &mut Context<Self>) {
        if self.files.card.all_folders == all {
            return;
        }
        self.files.card.all_folders = all;
        self.files.card.more = false;
        self.touch(cx);
        self.card_follow(cx);
        cx.notify();
    }

    /// A chip was clicked: an agent is shown, or not shown, in the list; "All" (no key) shows every agent again. What is chosen is
    /// kept with the other choices of the window.
    fn choose_session_agent(&mut self, key: Option<&str>, cx: &mut Context<Self>) {
        let chosen = after_click(&self.files.card.chips, key);
        if chosen == self.files.card.chips {
            return;
        }
        self.files.card.chips = chosen;
        self.touch(cx);
        cx.notify();
    }

    /// The head of the list: the place to filter, the choice between this project and all folders, and the chips of the agents
    /// (`chips_of`: "All" and each agent that Cursio lists sessions of).
    pub(super) fn sessions_head(&self, items: &[Item], window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let card = &self.files.card;
        let field = card.filter.clone();
        let focused = field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window));
        let typed = !self.session_query(cx).is_empty();
        let search = probe::named(
            div()
                .id("session-filter")
                .h(px(controls::CONTROL))
                .px(px(9.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.0))
                .rounded(px(widgets::RADIUS))
                .bg(theme.chip)
                .border_1()
                .border_color(if focused { theme.text_faint } else { theme.card_border })
                .cursor_text()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        this.session_filter_focus(window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(glyph(assets::SEARCH, controls::ICON, theme.text_dim))
                .child(match field {
                    Some(field) => div()
                        .flex_1()
                        .min_w_0()
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            if matches!(event.keystroke.key.as_str(), "escape" | "enter") {
                                cx.stop_propagation();
                                if event.keystroke.key == "escape" {
                                    this.session_filter_clear(window, cx);
                                } else {
                                    this.focus_current(window, cx);
                                }
                            }
                        }))
                        .child(field)
                        .into_any_element(),
                    None => div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.5))
                        .text_color(theme.text_faint)
                        .child("Filter sessions")
                        .into_any_element(),
                })
                .when(typed, |row| {
                    row.child(probe::named(
                        round_button("session-filter-clear", assets::CLOSE, theme, 18.0)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.session_filter_clear(window, cx))),
                        || "session-filter-clear".to_string(),
                    ))
                }),
            || "session-filter".to_string(),
        );
        let mut head = div()
            .flex_none()
            .w_full()
            .px(px(10.0))
            .pt(px(4.0))
            .pb(px(8.0))
            .border_b_1()
            .border_color(theme.card_border.opacity(0.65))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(search);
        // On another computer the list is of its project: it has no question for the other folders.
        if self.machine.is_none() {
            let all = self.session_all();
            head = head.child(widgets::segments().bg(theme.chip).children([false, true].map(|every| {
                probe::named(
                    widgets::segment(
                        ("session-scope", usize::from(every)),
                        if every { "All folders" } else { "This project" },
                        all == every,
                        theme,
                    )
                    .h(px(22.0))
                    .px(px(10.0))
                    .flex_1()
                    .justify_center()
                    .text_size(px(11.5))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.set_session_scope(every, cx))),
                    move || if every { "session-scope-all" } else { "session-scope-project" }.to_string(),
                )
            })));
        }
        // "All" and an agent each: one click on an agent shows only its sessions, one on "All" shows every agent's. An agent that has
        // no session in the list is not drawn (`shown_chips`) unless it is chosen, and until something is listed all of them are, quieter.
        head = head.child(div().flex().flex_wrap().gap(px(4.0)).children(shown_chips(items, &card.chips).into_iter().enumerate().map(
            |(ix, chip)| {
                let on = chip.on;
                let quiet = chip.count == 0 && chip.key.is_some();
                let key = chip.key.clone();
                let (name, old) = (
                    format!("sessions-filter-{}", chip.slug),
                    chip.key.as_deref().map(|key| format!("session-chip-{}", probe::slug(key, || "agent".to_string()))),
                );
                let brand = chip.key.as_deref().map(|k| {
                    let rgb: gpui_kit::Hsla = gpui_kit::rgb(crate::mark::auto_rgb(k)).into();
                    widgets::brand_ink(rgb, widgets::quiet_tile(theme), theme.text)
                });
                let active_color = brand.unwrap_or(theme.accent);
                let element = probe::named(
                    div()
                        .id(("session-chip", ix))
                        .h(px(21.0))
                        .px(px(7.5))
                        .flex()
                        .items_center()
                        .gap(px(4.5))
                        .rounded(px(6.0))
                        .border_1()
                        .cursor_pointer()
                        .text_size(px(11.0))
                        .font_weight(if on { gpui_kit::FontWeight::SEMIBOLD } else { gpui_kit::FontWeight::MEDIUM })
                        .when(on, |chip_div| {
                            chip_div
                                .bg(active_color.opacity(0.16))
                                .border_color(active_color.opacity(0.45))
                                .text_color(active_color)
                        })
                        .when(!on, |chip_div| {
                            chip_div
                                .bg(theme.chip)
                                .border_color(theme.card_border.opacity(0.55))
                                .text_color(if quiet { theme.text_faint } else { theme.text_dim })
                                .hover(|style| style.bg(theme.pill_hover))
                        })
                        .when_some(brand, |chip_div, dot| {
                            chip_div.child(div().size(px(5.0)).rounded_full().bg(dot.opacity(if quiet { 0.45 } else { 0.9 })))
                        })
                        .child(SharedString::from(chip.word.clone()))
                        .when(chip.count > 0, |this| {
                            this.child(div().text_color(if on { active_color } else { theme.text_faint }).child(chip.count.to_string()))
                        })
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.choose_session_agent(key.as_deref(), cx))),
                    move || name,
                );
                // The name that the scripts knew an agent's chip by (`session-chip-claude`) is kept, next to the new one.
                match old {
                    Some(old) => probe::named(element, move || old).into_any_element(),
                    None => element.into_any_element(),
                }
            },
        )));
        if self.machine.is_none() && crate::accounts::any_configured() {
            let account_chips: Vec<_> = crate::accounts::PRODUCTS
                .into_iter()
                .filter_map(|product| {
                    let profiles = crate::accounts::list(Some(product));
                    if profiles.is_empty() {
                        return None;
                    }
                    let current = profiles.iter().find(|p| p.active).unwrap_or(&profiles[0]);
                    let slug = crate::accounts::product_slug(product);
                    let label = format!("{slug}: {}", current.profile);
                    let tone = match current.status {
                        crate::accounts::QuotaStatus::Exhausted { .. } => theme.danger,
                        crate::accounts::QuotaStatus::Warning => theme.warn,
                        crate::accounts::QuotaStatus::Ok => theme.text_dim,
                    };
                    let probe_name = format!("account-switch-{slug}");
                    Some(probe::named(
                        div()
                            .id(SharedString::from(probe_name.clone()))
                            .h(px(20.0))
                            .px(px(8.0))
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.chip)
                            .hover(|style| style.bg(theme.pill_hover))
                            .text_size(px(11.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(tone)
                            .child(SharedString::from(label))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                let _ = crate::accounts::cycle_profile(product);
                                this.files.card.earlier = None;
                                cx.notify();
                            })),
                        move || probe_name,
                    ))
                })
                .collect();
            if !account_chips.is_empty() {
                head = head.child(div().flex().flex_wrap().gap(px(4.0)).children(account_chips));
            }
        }
        head.into_any_element()
    }

    // ---- the section: the rows under "Earlier" ---------------------------------------------------------------------------

    /// The sessions that are over, as the list shows them: the pinned ones, then the days, and at the foot the hidden ones, and
    /// what the agents that are asked have to say. The rows are what was read (`earlier_all`) arranged by the marks and the filter.
    pub(super) fn earlier_section(
        &self,
        mut list: Stateful<gpui_kit::Div>,
        root: &Path,
        cx: &mut Context<Self>,
    ) -> (Stateful<gpui_kit::Div>, Vec<Item>) {
        let theme = self.theme;
        let card = &self.files.card;
        let Some(rows) = self.earlier_all(root, cx) else {
            let looking = state_block(Phase::Loading, Room::Panel, "Looking\u{2026}", &theme).named("state-sessions-loading");
            return (list.child(heading("Earlier", theme)).child(looking), Vec::new());
        };
        let items: Vec<Item> = rows.iter().map(Item::of).collect();
        let filter = self.session_filter(cx);
        let home = crate::procinfo::home();
        let arranged = arrange(&items, &card.marks, &filter, home.as_deref());
        if let Some(trouble) = self.earlier_trouble(root) {
            let mono = SharedString::from(self.config.font.family.clone());
            list = list.child(heading("Earlier", theme)).child(
                state_block(Phase::Failed, Room::Panel, "Could not read the earlier sessions", &theme)
                    .hint("Check that they can be read, then try again.")
                    .reason(&trouble, mono)
                    .retry("sessions-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.card_again(cx)))
                    .named("state-sessions-failed"),
            );
        } else if rows.is_empty() && !card.asking.iter().any(|asking| asking.root == root) {
            let others = !self.card_askers().is_empty();
            list = list.child(heading("Earlier", theme)).child(quiet(
                assets::CHAT,
                match (self.session_all(), others) {
                    (true, _) => "No earlier session of Claude Code, Codex, omp or pi in any folder",
                    (false, true) => "No earlier session in this project",
                    (false, false) => "No earlier session of Claude Code, Codex, omp or pi here",
                },
                theme,
            ));
        } else if arranged.pinned.is_empty() && arranged.rest.is_empty() && !items.is_empty() {
            list = list.child(heading("Earlier", theme)).child(quiet(
                assets::SEARCH,
                if filter.narrows() { "No session goes with that" } else { "Every session here is hidden" },
                theme,
            ));
        }
        let now = sessions::wall_now();
        let offset = sessions::utc_offset(now);
        let mut ix = 0;
        if !arranged.pinned.is_empty() {
            list = list.child(heading_with(Some(div().flex_none().child(glyph(assets::PIN, controls::ICON_SMALL, theme.text_faint))), "Pinned", theme));
            for &at in &arranged.pinned {
                list = list.child(self.session_row(ix, &items[at], &rows[at], now, cx));
                ix += 1;
            }
        }
        // What was before is under the day it was last at work (the rows are the newest first, so a day is a run). Only the
        // first rows show until more are asked for, unless the filter is at work: it looks through all.
        let most = if card.more || filter.narrows() { arranged.rest.len() } else { SHOWN };
        let mut under = None;
        for &at in arranged.rest.iter().take(most) {
            let day = items[at].at.map_or(Day::Older, |at| Day::of(now, at, offset));
            if under != Some(day) {
                list = list.child(heading(day.label(), theme));
                under = Some(day);
            }
            list = list.child(self.session_row(ix, &items[at], &rows[at], now, cx));
            ix += 1;
        }
        if arranged.rest.len() > most {
            list = list.child(self.more_row(arranged.rest.len() - most, cx));
        }
        list = list.children(self.asked_notes(root, cx));
        if arranged.hidden > 0 {
            list = list.child(self.hidden_row(arranged.hidden, filter.hidden, cx));
        }
        (list, items)
    }

    /// The row that stands for the sessions that are not listed until it is clicked.
    fn more_row(&self, count: usize, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            div()
                .id("session-more")
                .cursor_pointer()
                .rounded(px(10.0))
                .hover(|style| style.bg(theme.pill_hover))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.files.card.more = true;
                    cx.notify();
                }))
                .child(fold_row(format!("More sessions ({count})"), theme)),
            || "session-more".to_string(),
        )
        .into_any_element()
    }

    /// The foot of the list: the sessions that were hidden are counted there, and a click lists them, dimmed, where they were.
    /// Hiding takes a session out of this list and does nothing else: the agent keeps it.
    fn hidden_row(&self, count: usize, shown: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let words = if shown { format!("Hide the hidden ({count})") } else { format!("Show hidden ({count})") };
        let row = probe::named(
            div()
                .id("session-hidden")
                .cursor_pointer()
                .rounded(px(10.0))
                .hover(|style| style.bg(theme.pill_hover))
                .tooltip(widgets::tip(
                    "Hidden sessions",
                    Some("Hiding takes a session out of this list. It is not deleted: the agent keeps it, and it comes back from here"),
                    None,
                    theme,
                ))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.files.card.show_hidden = !this.files.card.show_hidden;
                    cx.notify();
                }))
                .child(fold_row(words, theme)),
            || "session-hidden".to_string(),
        );
        div()
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .child(row)
            .when(shown, |this| this.child(said("Hiding is not deleting: the agent keeps these sessions.", theme)))
            .into_any_element()
    }

    // ---- a row -------------------------------------------------------------------------------------------------------------

    /// A session of an agent that is over: its mark, what was asked first (or the name it was given), and under it which agent
    /// and when (and the folder, when the list is of all of them, and how much it used when its file has been read: `badge_of`).
    /// The whole row goes back to it; while it is pointed at, the
    /// second line is the buttons that do that, as a terminal or as a chat, and in the corner are the pin, the pencil that names it
    /// and the menu. What it used and how it ended is in the tooltip, with the whole of the title.
    fn session_row(&self, ix: usize, item: &Item, seen: &Seen, now: SystemTime, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let card = &self.files.card;
        let name = item.agent.as_str();
        let face = match crate::mark::auto_logo(name) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(rail::monogram(name)),
        };
        let given = self.session_given(&item.key);
        let (pinned, hidden) = (card.marks.pinned(&item.key), card.marks.hidden(&item.key));
        let target = NameFor::Session(item.key.clone());
        let field = self.naming_field(&target, cx);
        let naming = field.is_some();
        let title = given.clone().unwrap_or_else(|| item.title.clone());
        let home = crate::procinfo::home();
        let folder = projects::name_of(&item.cwd);
        // What was read of the session's file, when it has been: it comes a little after the list, and an agent that keeps no
        // file of its own (Cursor Agent, OpenCode) has none.
        let digest = match seen {
            Seen::File(past) => card.earlier.as_ref().and_then(|earlier| earlier.digests.get(&past.id)),
            Seen::Said(_) => None,
        };
        let mut below = Vec::new();
        if self.session_all() {
            below.push(folder);
        }
        below.push(name.to_string());
        below.extend(item.at.map(|at| sessions::ago(now, at)));
        below.extend(badge_of(digest));
        let below = below.join(" \u{b7} ");
        // What a click does, and what the other buttons do: from the file, a terminal or a chat; from an agent's answer, a chat
        // (or the agent's own screen, where it has one).
        let (go, chat) = match seen {
            Seen::File(past) => {
                let chat = past.product.resume_as_chat(&past.id).is_some().then(|| Go::Past(past.clone(), true));
                (Go::Past(past.clone(), false), chat)
            }
            Seen::Said(told) => match sessions::Product::named(&told.agent).filter(|product| product.resume(&told.id).is_some()) {
                Some(product) => (Go::Past(told.past(product), false), Some(Go::Asked(told.clone()))),
                None => (Go::Asked(told.clone()), None),
            },
        };
        let (tip, hint) = match seen {
            Seen::File(past) => {
                let used = digest.and_then(|digest| digest.usage).filter(|usage| usage.total() > 0);
                let recap = digest.and_then(|digest| digest.recap.clone());
                earlier_tip(&title, &past.title, given.is_some(), recap.as_deref(), used)
            }
            Seen::Said(told) => {
                let hint = match &go {
                    Go::Past(..) => "Resume it: a new tab in its folder, where the agent carries on from it",
                    Go::Asked(_) => "Resume it as a chat: a new tab in its folder, where the agent is asked to go back to it",
                };
                let first = if given.is_some() { format!("First called: {}. ", told.title_said()) } else { String::new() };
                (title.clone(), format!("{first}{hint}"))
            }
        };
        let hint = format!("{hint}. In {}.", projects::shown(&item.cwd, home.as_deref()));
        let group: SharedString = format!("session-row-{ix}").into();
        let top = match field {
            Some(field) => field,
            None => div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .when(pinned, |line| line.child(div().flex_none().child(glyph(assets::PIN, controls::ICON_SMALL, theme.accent))))
                .child(top_line(title, theme).flex_1().min_w_0())
                .into_any_element(),
        };
        let lines = two_lines_with(top, below, (!naming).then(|| group.clone()), theme);
        let current = given.clone().unwrap_or_default();
        let key = item.key.clone();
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
            .child(match &go {
                Go::Past(..) => {
                    let go = go.clone();
                    probe::named(
                        small_action(("session-resume", ix), assets::PLAY, "Resume", theme)
                            .tooltip(widgets::tip(
                                "Resume",
                                Some("A new tab in its folder, where the agent carries on from it"),
                                None,
                                theme,
                            ))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.session_go(&go, window, cx);
                            })),
                        move || format!("session-resume-{ix}"),
                    )
                    .into_any_element()
                }
                Go::Asked(_) => div()
                    .h(px(20.0))
                    .px(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .rounded(px(6.0))
                    .bg(theme.chip)
                    .text_size(px(11.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text_dim)
                    .child(glyph(assets::CHAT, controls::ICON_SMALL, theme.text_dim))
                    .child("Resume as chat")
                    .into_any_element(),
            })
            .when_some(chat, |this, chat| {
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
                            this.session_go(&chat, window, cx);
                        })),
                    move || format!("session-chat-{ix}"),
                ))
            });
        // In the corner, over the end of the first line: the pin, the pencil that names it and the menu, on a ground of their own so
        // that no word of the title shows between them, and none of them under the buttons of the second line.
        let (pin_key, menu_item, menu_seen) = (item.key.clone(), item.clone(), seen.clone());
        let pin = probe::named(
            round_button(("session-pin", ix), assets::PIN, theme, 20.0)
                .tooltip(widgets::tip(if pinned { "Unpin" } else { "Pin to the top" }, Some("Pinned sessions are listed first"), None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    let pinned = this.files.card.marks.pinned(&pin_key);
                    this.mark_session(&pin_key, Edit::Pin(!pinned), cx);
                })),
            move || format!("session-pin-{ix}"),
        );
        let rename = probe::named(
            round_button(("session-rename", ix), assets::PENCIL, theme, 20.0)
                .tooltip(widgets::tip(
                    "Name it",
                    Some("What it is called here; what the agent calls it stays in its tooltip"),
                    None,
                    theme,
                ))
                .on_click({
                    let target = target.clone();
                    let current = current.clone();
                    cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.start_naming(target.clone(), &current, window, cx);
                    })
                }),
            move || format!("session-rename-{ix}"),
        );
        let menu = probe::named(
            round_button(("session-menu", ix), assets::MORE, theme, 20.0)
                .tooltip(widgets::tip("More", Some("Resume, rename, pin, hide, copy"), None, theme))
                .on_click({
                    let (item, seen) = (menu_item.clone(), menu_seen.clone());
                    cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_session_menu(item.clone(), seen.clone(), event.position(), window, cx);
                    })
                }),
            move || format!("session-menu-{ix}"),
        );
        let actions = div()
            .absolute()
            .top(px(4.0))
            .right(px(6.0))
            .flex()
            .items_center()
            .gap(px(2.0))
            .rounded_full()
            .bg(theme.card)
            .opacity(0.0)
            .group_hover(group.clone(), |style| style.opacity(1.0))
            .child(pin)
            .child(rename)
            .child(menu);
        let row = row(("session-earlier", ix), theme)
            .relative()
            .group(group.clone())
            .when(hidden, |row| row.opacity(0.55))
            .child(super::session_badge(crate::mark::auto_rgb(name), face, None, theme))
            .child(lines)
            .when(!naming, |row| {
                row.child(buttons)
                    .child(actions)
                    .tooltip(widgets::tip_with(tip, hint.clone(), theme))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_session_menu(menu_item.clone(), menu_seen.clone(), event.position, window, cx);
                        }),
                    )
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        // Two clicks name it; one goes back to it, when it is seen to be one.
                        if event.click_count() >= 2 {
                            this.files.card.pending = None;
                            this.start_naming(NameFor::Session(key.clone()), &current, window, cx);
                        } else {
                            this.session_go_soon(go.clone(), window, cx);
                        }
                    }))
            });
        probe::named(probe::named(row, move || format!("session-earlier-{ix}")), move || format!("session-row-{ix}")).into_any_element()
    }

    /// A click on a row goes back to its session when no second click came to make it a double one.
    fn session_go_soon(&mut self, go: Go, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.pending = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(DOUBLE).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.files.card.pending = None;
                this.session_go(&go, window, cx);
            });
        }));
    }

    /// Goes back to the session.
    fn session_go(&mut self, go: &Go, window: &mut Window, cx: &mut Context<Self>) {
        match go {
            Go::Past(past, as_chat) => self.resume_session(past, *as_chat, window, cx),
            Go::Asked(said) => self.resume_asked(said, window, cx),
        }
    }

    // ---- the menu of a row ---------------------------------------------------------------------------------------------------

    /// The session of this agent that has this id, when the list of sessions has read it: where a hand-off from a pane finds the file.
    pub(in crate::workspace) fn listed_session(&self, product: sessions::Product, id: &str) -> Option<sessions::Past> {
        self.files.card.earlier.as_ref()?.list.iter().find(|past| past.product == product && past.id == id).cloned()
    }

    /// Opens the menu of a session where it was asked for. The keyboard goes to it, to be given back when it is closed.
    fn open_session_menu(&mut self, item: Item, seen: Seen, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let card = &self.files.card;
        let (pinned, hidden) = (card.marks.pinned(&item.key), card.marks.hidden(&item.key));
        let (product, id, file) = match &seen {
            Seen::File(past) => (Some(past.product), past.id.clone(), past.file.clone()),
            Seen::Said(told) => (sessions::Product::named(&told.agent), told.id.clone(), None),
        };
        let own = product.filter(|product| product.resume(&id).is_some());
        let terminal = own.is_some();
        let chat = match &seen {
            Seen::File(past) => past.product.resume_as_chat(&past.id).is_some(),
            Seen::Said(_) => true,
        };
        let local = self.machine.is_none();
        let mut lines: Vec<(String, String, SessionDo)> =
            menu_lines(terminal, chat, own.is_some(), file.is_some() && local, pinned, hidden).into_iter().map(|(label, key, what)| (label.to_string(), key.to_string(), what)).collect();
        // What carries the session on (a fork, a hand-off to another agent) comes after the rest, apart.
        let first_carry = lines.len();
        if let Some(product) = product {
            lines.extend(self.row_carry_lines(product, &id, file.is_some()).into_iter().map(|(label, key, what)| (label, key, SessionDo::Carry(what))));
        }
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(216.0));
            for (ix, (label, key, what)) in lines.into_iter().enumerate() {
                let (this, item, seen) = (this.clone(), item.clone(), seen.clone());
                // A line that gives or takes something away, and a line that only copies, sit apart from the first ones.
                if matches!(what, SessionDo::CopyId) || ix == first_carry {
                    menu = menu.separator();
                }
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        let key = key.clone();
                        probe::named(controls::menu_line(label.clone(), controls::MenuLook::default(), true, theme), move || {
                            format!("session-menu-{key}")
                        })
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.session_do(what, &item, &seen, window, cx)).ok();
                    }),
                );
            }
            menu
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_session_menu(window, cx));
        let focus = popup.focus_handle(cx);
        // When the press is over: the panel takes the keyboard on a press that is on it, and the menu is to have it, for Esc and the arrows.
        window.defer(cx, {
            let focus = focus.clone();
            move |window, cx| window.focus(&focus, cx)
        });
        let card = &mut self.files.card;
        card.menu_focus = Some(focus);
        card.menu = Some(SessionMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.files_menu = None;
        cx.notify();
    }

    pub(super) fn close_session_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.menu.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// The menu of a session, drawn over the window when it is open.
    pub(in crate::workspace) fn session_menu_layer(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let menu = self.files.card.menu.as_ref()?;
        let this = cx.entity();
        let away: widgets::MenuDismiss = Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_session_menu(window, cx));
        });
        Some(controls::popup_layer("session-menu", &menu.popup, menu.at, away))
    }

    /// Does what was picked in the menu of a session, and closes the menu.
    fn session_do(&mut self, what: SessionDo, item: &Item, seen: &Seen, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.menu = None;
        self.focus_current(window, cx);
        let (product, id) = match seen {
            Seen::File(past) => (Some(past.product), past.id.clone()),
            Seen::Said(told) => (sessions::Product::named(&told.agent), told.id.clone()),
        };
        match what {
            SessionDo::Resume => match seen {
                Seen::File(past) => self.resume_session(past, false, window, cx),
                Seen::Said(told) => match product {
                    Some(product) => self.resume_session(&told.past(product), false, window, cx),
                    None => self.resume_asked(told, window, cx),
                },
            },
            SessionDo::Chat => match seen {
                Seen::File(past) => self.resume_session(past, true, window, cx),
                Seen::Said(told) => self.resume_asked(told, window, cx),
            },
            SessionDo::Rename => {
                let current = self.session_given(&item.key).unwrap_or_default();
                self.start_naming(NameFor::Session(item.key.clone()), &current, window, cx);
            }
            SessionDo::Pin => {
                let pinned = self.files.card.marks.pinned(&item.key);
                self.mark_session(&item.key, Edit::Pin(!pinned), cx);
            }
            SessionDo::Hide => {
                let hidden = self.files.card.marks.hidden(&item.key);
                self.mark_session(&item.key, Edit::Hide(!hidden), cx);
                if !hidden {
                    cx.emit(WorkspaceEvent::Tell(
                        "Hidden from the list, not deleted: Show hidden at the foot of the list brings it back.".to_string(),
                    ));
                }
            }
            SessionDo::CopyId => {
                cx.write_to_clipboard(ClipboardItem::new_string(id));
                cx.emit(WorkspaceEvent::Tell("Copied the session id".to_string()));
            }
            SessionDo::CopyCommand => {
                if let Some(command) = product.and_then(|product| product.resume(&id)) {
                    cx.write_to_clipboard(ClipboardItem::new_string(command));
                    cx.emit(WorkspaceEvent::Tell("Copied the command that resumes it".to_string()));
                }
            }
            SessionDo::Carry(carry) => {
                if let Seen::File(past) = seen {
                    match carry {
                        crate::workspace::handoff::Carry::Fork => self.fork_row(past, window, cx),
                        crate::workspace::handoff::Carry::HandOff(to) => self.hand_off_row(past, to, window, cx),
                    }
                }
            }
            SessionDo::Reveal => {
                if let Seen::File(past) = seen
                    && let Some(file) = &past.file
                {
                    files::open(file, files::Open::Show);
                }
            }
        }
        cx.notify();
    }

    // ---- for the scripted runs ---------------------------------------------------------------------------------------------

    /// What the list of sessions is, in words, for the harness: how it is asked to be (scope, words, agents), how many rows
    /// are listed, pinned and hidden, and a line for each row with what was done to it.
    pub(super) fn sessions_describe(&self, out: &mut String, cx: &gpui_kit::App) {
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else { return };
        let card = &self.files.card;
        let filter = self.session_filter(cx);
        out.push_str(&format!(
            "sessions list: scope {}; filter \"{}\"; agents {}; hidden {}\n",
            if self.session_all() { "all folders" } else { "this project" },
            filter.text,
            if filter.agents.is_empty() { "all".to_string() } else { filter.agents.iter().cloned().collect::<Vec<_>>().join(",") },
            if filter.hidden { "listed" } else { "not listed" },
        ));
        let Some(rows) = self.earlier_all(&root, cx) else { return };
        let items: Vec<Item> = rows.iter().map(Item::of).collect();
        // Every chip there is, also those the head leaves out while their agent has no session (`shown_chips`): a star after the
        // ones that are chosen, and how many sessions each has.
        let chips = chips_of(&items, &card.chips)
            .iter()
            .map(|chip| format!("{}{} {}", chip.word, if chip.on { "*" } else { "" }, chip.count))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("sessions chips: {chips}\n"));
        let arranged = arrange(&items, &card.marks, &filter, crate::procinfo::home().as_deref());
        out.push_str(&format!(
            "sessions listed: {} ({} pinned, {} more hidden)\n",
            arranged.pinned.len() + arranged.rest.len(),
            arranged.pinned.len(),
            arranged.hidden
        ));
        for (ix, &at) in arranged.pinned.iter().chain(arranged.rest.iter()).enumerate() {
            let item = &items[at];
            let mark = card.marks.get(&item.key);
            out.push_str(&format!(
                "session {ix}: {}{}{} \"{}\" ({}, {})\n",
                if mark.is_some_and(|mark| mark.pinned) { "pinned " } else { "" },
                if mark.is_some_and(|mark| mark.hidden) { "hidden " } else { "" },
                if mark.is_some_and(|mark| mark.name.is_some()) { "named " } else { "" },
                self.session_given(&item.key).unwrap_or_else(|| item.title.clone()),
                item.agent,
                projects::name_of(&item.cwd),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    fn item(agent: &str, id: &str, title: &str, cwd: &str, secs: u64) -> Item {
        Item {
            key: session_marks::key_of(agent, id),
            agent: agent.to_string(),
            title: title.to_string(),
            cwd: PathBuf::from(cwd),
            at: Some(UNIX_EPOCH + Duration::from_secs(secs)),
        }
    }

    fn items() -> Vec<Item> {
        vec![
            item("Claude Code", "c1", "Fix the loader", "/work/api", 900),
            item("Codex", "x1", "Write the changelog", "/work/api", 800),
            item("Claude Code", "c2", "Add the cache", "/work/web", 700),
            item("omp", "o1", "Tune the build", "/work/web", 600),
        ]
    }

    fn marked(edits: &[(&Item, Edit)]) -> Marks {
        let mut marks = Marks::default();
        for (item, edit) in edits {
            marks.apply(&item.key, edit, 1);
        }
        marks
    }

    fn ids(items: &[Item], at: &[usize]) -> Vec<String> {
        at.iter().map(|&at| items[at].title.clone()).collect()
    }

    #[test]
    fn with_no_marks_and_no_filter_the_rows_are_the_newest_first() {
        let items = items();
        let out = arrange(&items, &Marks::default(), &Filter::default(), None);
        assert!(out.pinned.is_empty());
        assert_eq!(out.rest, vec![0, 1, 2, 3]);
        assert_eq!(out.hidden, 0);
    }

    #[test]
    fn the_pinned_come_first_each_group_newest_first() {
        let items = items();
        let marks = marked(&[(&items[3], Edit::Pin(true)), (&items[1], Edit::Pin(true))]);
        let out = arrange(&items, &marks, &Filter::default(), None);
        assert_eq!(ids(&items, &out.pinned), ["Write the changelog", "Tune the build"]);
        assert_eq!(ids(&items, &out.rest), ["Fix the loader", "Add the cache"]);
    }

    #[test]
    fn what_comes_in_another_order_is_put_in_the_order_of_time() {
        let mut items = items();
        items.reverse();
        let out = arrange(&items, &Marks::default(), &Filter::default(), None);
        assert_eq!(ids(&items, &out.rest), ["Fix the loader", "Write the changelog", "Add the cache", "Tune the build"]);
    }

    #[test]
    fn a_hidden_session_is_out_of_the_list_and_counted_until_the_hidden_are_asked_for() {
        let items = items();
        let marks = marked(&[(&items[0], Edit::Hide(true)), (&items[2], Edit::Hide(true)), (&items[2], Edit::Pin(true))]);
        let out = arrange(&items, &marks, &Filter::default(), None);
        assert_eq!(ids(&items, &out.rest), ["Write the changelog", "Tune the build"]);
        assert!(out.pinned.is_empty());
        assert_eq!(out.hidden, 2);
        // Asked for, they are in their places (a pinned one stays pinned) and are still counted.
        let all = arrange(&items, &marks, &Filter { hidden: true, ..Filter::default() }, None);
        assert_eq!(ids(&items, &all.pinned), ["Add the cache"]);
        assert_eq!(ids(&items, &all.rest), ["Fix the loader", "Write the changelog", "Tune the build"]);
        assert_eq!(all.hidden, 2);
    }

    #[test]
    fn the_filter_looks_for_every_word_in_the_name_the_title_the_folder_and_the_agent() {
        let items = items();
        let by = |text: &str| arrange(&items, &Marks::default(), &Filter { text: text.into(), ..Filter::default() }, None);
        assert_eq!(ids(&items, &by("CACHE").rest), ["Add the cache"]);
        assert_eq!(ids(&items, &by("web").rest), ["Add the cache", "Tune the build"]);
        assert_eq!(ids(&items, &by("web tune").rest), ["Tune the build"]);
        assert_eq!(ids(&items, &by("codex").rest), ["Write the changelog"]);
        assert!(by("no such thing").rest.is_empty());
        // Words are not a phrase, and spaces around them do not count.
        assert_eq!(ids(&items, &by("  tune   build ").rest), ["Tune the build"]);
        // A name that was given is looked through, and the title it replaced still is.
        let marks = marked(&[(&items[1], Edit::Name(Some("the release notes".into())))]);
        let filter = |text: &str| Filter { text: text.into(), ..Filter::default() };
        assert_eq!(ids(&items, &arrange(&items, &marks, &filter("release"), None).rest), ["Write the changelog"]);
        assert_eq!(ids(&items, &arrange(&items, &marks, &filter("changelog"), None).rest), ["Write the changelog"]);
    }

    #[test]
    fn the_chips_leave_the_agents_that_are_not_chosen_out_and_a_hidden_session_stays_hidden_through_them() {
        let items = items();
        let marks = marked(&[(&items[0], Edit::Hide(true))]);
        let only = |keys: &[&str]| Filter { agents: keys.iter().map(|key| key.to_string()).collect(), ..Filter::default() };
        let out = arrange(&items, &marks, &only(&["claude"]), None);
        assert_eq!(ids(&items, &out.rest), ["Add the cache"]);
        assert_eq!(out.hidden, 1);
        let two = arrange(&items, &marks, &only(&["claude", "omp"]), None);
        assert_eq!(ids(&items, &two.rest), ["Add the cache", "Tune the build"]);
        // Only the agents that have a row get a chip, each with its count.
        assert_eq!(
            agents_of(&items),
            vec![
                ("claude".to_string(), "Claude Code".to_string(), 2),
                ("codex".to_string(), "Codex".to_string(), 1),
                ("omp".to_string(), "omp".to_string(), 1),
            ]
        );
        assert!(agents_of(&[]).is_empty());
    }

    /// The chips as (what it says, how many, whether it is chosen).
    fn seen(chips: &[Chip]) -> Vec<(&str, usize, bool)> {
        chips.iter().map(|chip| (chip.word.as_str(), chip.count, chip.on)).collect()
    }

    fn chosen(keys: &[&str]) -> BTreeSet<String> {
        keys.iter().map(|key| key.to_string()).collect()
    }

    #[test]
    fn the_chips_are_all_and_every_agent_cursio_lists_in_one_order_each_with_how_many_sessions_it_has() {
        let chips = chips_of(&items(), &chosen(&[]));
        assert_eq!(
            seen(&chips),
            [
                ("All", 4, true),
                ("Claude", 2, false),
                ("Codex", 1, false),
                ("Cursor", 0, false),
                ("omp", 1, false),
                ("pi", 0, false),
                ("OpenCode", 0, false),
            ]
        );
        // The scripts click them by these names, and the list is filtered by these keys.
        let slugs: Vec<&str> = chips.iter().map(|chip| chip.slug.as_str()).collect();
        assert_eq!(slugs, ["all", "claude", "codex", "cursor", "omp", "pi", "opencode"]);
        let keys: Vec<Option<&str>> = chips.iter().map(|chip| chip.key.as_deref()).collect();
        assert_eq!(keys, [None, Some("claude"), Some("codex"), Some("cursor-agent"), Some("omp"), Some("pi"), Some("opencode")]);
        // With no session at all (the list is still being read) the row of chips is the same, with nothing counted.
        let empty = chips_of(&[], &chosen(&[]));
        assert_eq!(empty.len(), 7);
        assert!(empty.iter().all(|chip| chip.count == 0));
        assert!(empty[0].on, "no agent chosen is All");
    }

    #[test]
    fn a_chip_is_the_one_the_filter_knows_its_agent_by() {
        for product in CHIP_AGENTS {
            assert_eq!(agent_key(product.name()), product.key(), "{}", product.name());
            assert_eq!(agent_key(product.key()), product.key(), "{}", product.key());
        }
        let mut keys: Vec<&str> = CHIP_AGENTS.iter().map(|product| product.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), CHIP_AGENTS.len());
        // A session that an agent said it had is counted under the chip of that agent, whichever way it names itself.
        let said = vec![item("Cursor Agent", "u1", "Tidy the docs", "/work/api", 5), item("OpenCode", "u2", "Port the cli", "/work/api", 4)];
        assert_eq!(seen(&chips_of(&said, &chosen(&[])))[3..], [("Cursor", 1, false), ("omp", 0, false), ("pi", 0, false), ("OpenCode", 1, false)]);
    }

    #[test]
    fn the_agents_that_are_chosen_are_on_and_all_is_on_only_when_none_is() {
        let some = chips_of(&items(), &chosen(&["codex", "omp"]));
        assert_eq!(seen(&some)[..5], [("All", 4, false), ("Claude", 2, false), ("Codex", 1, true), ("Cursor", 0, false), ("omp", 1, true)]);
    }

    #[test]
    fn an_agent_that_is_not_one_of_the_six_has_a_chip_after_them_while_it_has_a_row_or_is_chosen() {
        let mut items = items();
        items.push(item("Gemini CLI", "g1", "Plan the release", "/work/api", 500));
        let listed = chips_of(&items, &chosen(&[]));
        assert_eq!(seen(&listed)[7..], [("Gemini CLI", 1, false)]);
        assert_eq!(listed[7].key.as_deref(), Some("gemini cli"));
        assert_eq!(listed[7].slug, "gemini-cli");
        // One that was chosen and has no row any more (the setting is kept between runs) still has its chip, to be let go of: else
        // the list would be empty and nothing in the head would say why.
        let stale = chips_of(&items[..4], &chosen(&["gemini cli"]));
        assert_eq!(seen(&stale)[7..], [("gemini cli", 0, true)]);
        assert!(!stale[0].on);
        assert_eq!(chips_of(&items[..4], &chosen(&[])).len(), 7);
    }

    #[test]
    fn the_head_draws_all_and_the_agents_that_have_a_session_or_are_chosen_and_all_of_them_while_nothing_is_listed() {
        let words = |chips: Vec<Chip>| chips.into_iter().map(|chip| chip.word).collect::<Vec<_>>();
        // Four sessions of three agents: one row of chips, and not seven that wrap onto three lines.
        let listed = items();
        assert_eq!(words(shown_chips(&listed, &chosen(&[]))), ["All", "Claude", "Codex", "omp"]);
        // The counts and the choice are the ones of `chips_of`.
        assert_eq!(seen(&shown_chips(&listed, &chosen(&["codex"]))), [("All", 4, false), ("Claude", 2, false), ("Codex", 1, true), ("omp", 1, false)]);
        // An agent that is chosen stays though it has no session, so that it can be let go of.
        assert_eq!(words(shown_chips(&listed, &chosen(&["pi"]))), ["All", "Claude", "Codex", "omp", "pi"]);
        // One of another agent that has a row is after them, and a chosen one that has none any more is there too.
        let mut more = items();
        more.push(item("Gemini CLI", "g1", "Plan the release", "/work/api", 500));
        assert_eq!(words(shown_chips(&more, &chosen(&[]))), ["All", "Claude", "Codex", "omp", "Gemini CLI"]);
        assert_eq!(words(shown_chips(&listed, &chosen(&["gemini cli"]))), ["All", "Claude", "Codex", "omp", "gemini cli"]);
        // Nothing listed (it is still being read, or there is none): every chip, as `chips_of` makes them.
        assert_eq!(words(shown_chips(&[], &chosen(&[]))), ["All", "Claude", "Codex", "Cursor", "omp", "pi", "OpenCode"]);
        assert_eq!(seen(&shown_chips(&[], &chosen(&["pi"])))[5], ("pi", 0, true));
        // `chips_of` itself is not cut: the harness and the scripts read all of them.
        assert_eq!(chips_of(&listed, &chosen(&[])).len(), 7);
    }

    #[test]
    fn a_click_on_a_chip_chooses_its_agent_or_lets_go_of_it_and_all_lets_go_of_every_one() {
        let none = chosen(&[]);
        let claude = after_click(&none, Some("claude"));
        assert_eq!(claude, chosen(&["claude"]), "one click on an agent shows only its sessions");
        let both = after_click(&claude, Some("omp"));
        assert_eq!(both, chosen(&["claude", "omp"]), "the chips add up");
        assert_eq!(after_click(&both, Some("claude")), chosen(&["omp"]));
        assert_eq!(after_click(&claude, Some("claude")), none, "letting go of the last one is All again");
        assert_eq!(after_click(&both, None), none, "All lets go of every agent");
        assert_eq!(after_click(&none, None), none, "and is not a change when none is chosen");
    }

    #[test]
    fn the_list_follows_the_chips_one_click_on_an_agent_leaves_the_others_out_and_all_brings_them_back() {
        let items = items();
        let list = |on: &BTreeSet<String>| {
            let filter = Filter { agents: on.clone(), ..Filter::default() };
            ids(&items, &arrange(&items, &Marks::default(), &filter, None).rest)
        };
        let mut on = chosen(&[]);
        assert_eq!(list(&on).len(), 4);
        on = after_click(&on, Some("codex"));
        assert_eq!(list(&on), ["Write the changelog"]);
        on = after_click(&on, Some("claude"));
        assert_eq!(list(&on), ["Fix the loader", "Write the changelog", "Add the cache"]);
        // An agent without a session is a click that shows an empty list, which the list says (`Filter::narrows`).
        let pi = after_click(&chosen(&[]), Some("pi"));
        assert!(list(&pi).is_empty());
        assert!(Filter { agents: pi, ..Filter::default() }.narrows());
        on = after_click(&on, None);
        assert_eq!(list(&on).len(), 4);
        assert!(!Filter { agents: on, ..Filter::default() }.narrows());
    }

    #[test]
    fn a_row_has_a_badge_of_what_the_session_used_when_its_file_has_been_read_and_nothing_else() {
        let digest = |fresh, out, cached| sessions::Digest { usage: Some(sessions::Usage { fresh, out, cached }), recap: None };
        assert_eq!(badge_of(Some(&digest(9_000, 900, 5_000_000))).as_deref(), Some("9.9k tok"), "what it cost: not what the cache gave back");
        assert_eq!(badge_of(Some(&digest(812, 0, 0))).as_deref(), Some("812 tok"));
        assert_eq!(badge_of(Some(&digest(120_000, 3_400, 0))).as_deref(), Some("123k tok"));
        assert_eq!(badge_of(Some(&digest(0, 0, 400))), None, "a session that only read its cache used nothing worth a badge");
        assert_eq!(badge_of(Some(&sessions::Digest { usage: None, recap: Some("Done.".to_string()) })), None);
        assert_eq!(badge_of(Some(&sessions::Digest::default())), None);
        assert_eq!(badge_of(None), None, "the file has not been read yet, or the agent keeps none");
    }

    #[test]
    fn a_folder_is_looked_through_as_the_row_shows_it() {
        let items = vec![item("Codex", "x9", "Something", "/Users/me/code/app", 5)];
        let home = Path::new("/Users/me");
        let by = |text: &str| arrange(&items, &Marks::default(), &Filter { text: text.into(), ..Filter::default() }, Some(home));
        assert_eq!(by("~/code").rest, vec![0]);
        assert_eq!(by("app").rest, vec![0]);
        assert!(by("other").rest.is_empty());
    }

    #[test]
    fn the_menu_offers_what_the_session_can_do_and_says_what_it_would_undo() {
        let all = menu_lines(true, true, true, true, false, false);
        let keys: Vec<&str> = all.iter().map(|line| line.1).collect();
        assert_eq!(keys, ["resume", "chat", "rename", "pin", "hide", "copy-id", "copy-command", "reveal"]);
        let marked = menu_lines(true, true, true, true, true, true);
        assert_eq!(marked.iter().find(|line| line.1 == "pin").map(|line| line.0), Some("Unpin"));
        assert_eq!(marked.iter().find(|line| line.1 == "hide").map(|line| line.0), Some("Show in the list"));
        // An agent that has to be asked has no screen of its own, no command to type and no file.
        let asked = menu_lines(false, true, false, false, false, false);
        let keys: Vec<&str> = asked.iter().map(|line| line.1).collect();
        assert_eq!(keys, ["chat", "rename", "pin", "hide", "copy-id"]);
    }
}
