//! The last group of the list of tabs, `Earlier` (`build130_tab_list_one_list`): where the Sessions section that shared the column with the tabs
//! went. The list is ONE list now and its last group is the project's earlier sessions: closed it is one row, the word `Earlier`; open it is
//! that row, the five newest sessions in the grammar of a tab (the agent's tile, the name on one line, the age only under the pointer) and one
//! more row, `All sessions`, which opens the Sessions panel (a press on it again, with the panel open, puts the keyboard in the panel's filter), and, when some
//! sessions are archived, one last row, `Archived (N)`, which opens the Sessions panel with its fold of them open (`build201_tabs_calm` t4). A press on a session
//! goes back to it as the panel's row does (`session_default_go`), a right press has the panel's menu for that session (`open_session_menu`), and the keys walk on
//! into the rows from the last tab (`focus_areas.rs`). The panel at the left (filter, funnel, pins, the archive) is not touched: this is its door, not a copy of it
//! (`design26_sessions_door` s1, his A668 and A682): while the panel is open it lists the sessions, so the open group lists none, keeps its word with how many
//! there are, `All sessions` and `Archived (N)`, and a session is never drawn twice on the screen.
//!
//! The sessions are read while the list is drawn even when no panel is open (`earlier_follow`), by the files only and once a minute, and so is
//! what the agents that keep no file of their own (Cursor Agent, OpenCode, dsh) said they had the last time they were asked: that is on the disk as
//! they left it, and is read from there with no panel open (build164 s9). Asking them is the open panel's, and a closed panel asks no agent.

use super::session_rows::{Filter, Item, arrange_noted, foot_words};
use super::*;
use crate::design::{self, Tone};
use crate::sidebar as model;
use crate::workspace::sidebar::{HEADING, SIDE};
use model::EarlierRow;

/// How long what was read of the sessions is believed while no panel is open: the group lists five, so a minute is soon enough.
const LIST_EARLIER_FOR: Duration = Duration::from_secs(60);

/// How long ago a session was, in the short words of a tab's age (`<1m`, `5m`, `2h`, `3d`), read against `now`: the caller gives it
/// `sessions::wall_now()`, the clock the Sessions panel's own rows read, which a scripted run freezes. The real clock would put another
/// age into the picture of a session pointed at every week, and the golden check would fail on a picture nobody had changed.
fn earlier_age(item: &Item, now: SystemTime) -> String {
    item.at.map(|at| model::age(now.duration_since(at).map_or(0, |gone| gone.as_secs()))).unwrap_or_default()
}

/// What `earlier_arranged` reads: the sessions as rows and as items, the order they are listed in, and how many were put away (a type of its own so that the tuple is
/// no `clippy::type_complexity`, `build201_tabs_calm` t4).
type EarlierRead = (Vec<Seen>, Vec<Item>, Vec<usize>, usize);

/// What the group `Earlier` is in a frame: whether it is open, how many sessions the project has to list, and the ones it lists.
pub(in crate::workspace) struct EarlierList {
    open: bool,
    /// The Sessions panel is open: it lists the sessions, so the open group lists none (`sidebar::earlier_rows`) and its word says how many there are.
    panel: bool,
    /// How many sessions there are to list (those the person did not archive): what the closed word stands for.
    total: usize,
    /// How many are archived and have not been worked on since: what the last row says. The panel's foot counts the same ones (`Arranged::archived`).
    archived: usize,
    /// The newest ones, the pinned first, at most `EARLIER_SESSIONS` and only while the group is open and the panel is not.
    shown: Vec<(Item, Seen)>,
    /// How much taller than a tab's row a session of the group is: the room of the line of its agent and model (`session_model_room`), which every one of
    /// them has with `list_rows = "with_model"` as the sessions of the panel do (b885), and none otherwise.
    room: f32,
}

impl EarlierList {
    /// The rows of the group, top to bottom (`sidebar::earlier_rows`).
    pub(in crate::workspace) fn rows(&self) -> Vec<EarlierRow> {
        model::earlier_rows(self.open, self.panel, self.total, self.archived)
    }

    /// How tall a row of the group is: the word is a heading of the list, the others are the rows of a tab, and a session is taller by the room of its line
    /// of the model where the list says it.
    pub(in crate::workspace) fn row_height(&self, row: EarlierRow) -> f32 {
        match row {
            EarlierRow::Head => HEADING,
            EarlierRow::Session(_) => crate::scale::row_height(crate::scale::Row::Tab) + self.room,
            EarlierRow::All | EarlierRow::Archived => crate::scale::row_height(crate::scale::Row::Tab),
        }
    }

    /// How tall the whole group is.
    pub(in crate::workspace) fn height(&self) -> f32 {
        self.rows().into_iter().map(|row| self.row_height(row)).sum()
    }
}

impl Workspace {
    /// The project whose earlier sessions the list ends with: the one of the pane in front, found from the pane and not from the files' tree,
    /// which is followed only while a panel is open. A computer's project comes from its tree.
    pub(in crate::workspace) fn earlier_root(&self) -> Option<PathBuf> {
        if self.machine.is_none()
            && let Some(found) = self.focused_pane().and_then(|pane| pane.project.as_ref())
        {
            return Some(found.root.clone());
        }
        self.sessions_root()
    }

    /// Has the sessions read for the list, out of the way of the window, while the list is drawn and no panel is open to read them (an open
    /// panel's own `card_follow` does it, and asks the agents as well). Called with every frame; it does something only when the reading is due.
    pub(in crate::workspace) fn earlier_follow(&mut self, cx: &mut Context<Self>) {
        if !self.vertical() || self.sidebar.away || self.files.sessions.open {
            return;
        }
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        let Some(root) = self.earlier_root() else { return };
        self.card_read_marks(cx);
        self.card_read_earlier_within(&root, LIST_EARLIER_FOR, cx);
        // What the agents said the last time is read from the disk, and no agent is asked: the group lists those sessions as the panel's list does.
        // (A computer's agents are known by asking the computer, which a closed panel does not do.)
        if self.machine.is_none() {
            self.card_hear(&root, LIST_EARLIER_FOR, false, cx);
        }
    }

    /// The sessions the list can offer in this project, the newest first with the pinned ones over the others and the archived left out: what files
    /// told of, and what the agents said they had once the panel has heard them, and how many were put away. None while they are not read. The panel's filter
    /// does not narrow them (a word typed there is for the panel).
    fn earlier_arranged(&self, root: &Path, cx: &gpui_kit::App) -> Option<EarlierRead> {
        let files = self.earlier_now(root, cx)?;
        let mut rows: Vec<Seen> = files.into_iter().cloned().map(Seen::File).collect();
        if !self.card_askers().is_empty()
            && let Some(told) = self.asked_shown(root)
        {
            let at_work = self.sessions_at_work(cx);
            rows.extend(told.rows.into_iter().filter(|said| !at_work.contains(&said.id.as_str())).map(Seen::Said));
        }
        // Stable: a file and an agent that tie have the file first.
        rows.sort_by_key(|row| std::cmp::Reverse(row.when()));
        let items: Vec<Item> = rows.iter().map(Item::of).collect();
        let home = crate::procinfo::home();
        let arranged = arrange_noted(&items, &self.files.card.marks, &self.files.card.notes, self.machine.as_deref(), &Filter::default(), home.as_deref());
        let archived = arranged.archived;
        let order: Vec<usize> = arranged.pinned.into_iter().chain(arranged.rest).collect();
        Some((rows, items, order, archived))
    }

    /// The group `Earlier` as this frame has it: none while the project's sessions are not read or there is not one to list or to count among the archived.
    pub(in crate::workspace) fn earlier_list(&self, cx: &gpui_kit::App) -> Option<EarlierList> {
        let root = self.earlier_root()?;
        let (rows, items, order, archived) = self.earlier_arranged(&root, cx)?;
        if order.is_empty() && archived == 0 {
            return None;
        }
        let open = self.sidebar.earlier_open;
        // The panel lists the sessions when it is open: the group is its door and lists none (`design26_sessions_door` s1).
        let panel = self.files.sessions.open;
        let shown = if open && !panel {
            order.iter().take(model::EARLIER_SESSIONS).map(|&at| (items[at].clone(), rows[at].clone())).collect()
        } else {
            Vec::new()
        };
        Some(EarlierList { open, panel, total: order.len(), archived, shown, room: self.session_model_room() })
    }

    /// What was read of the file of a session, when it has been (it comes a little after the list): the line of the model is told by it. An agent that keeps no
    /// file of its own (Cursor Agent, OpenCode) has none.
    fn earlier_digest(&self, seen: &Seen) -> Option<&crate::sessions::Digest> {
        match seen {
            Seen::File(past) => self.files.card.earlier.as_ref().and_then(|earlier| earlier.digests.get(&past.id)),
            Seen::Said(_) => None,
        }
    }

    /// The rows of the group as the keys see them: none where the list has no group.
    pub(in crate::workspace) fn earlier_rows_now(&self, cx: &gpui_kit::App) -> Vec<EarlierRow> {
        self.earlier_list(cx).map(|list| list.rows()).unwrap_or_default()
    }

    /// The word was pressed: the group opens, or closes. It is kept for the next window (`State::earlier_open`).
    pub(in crate::workspace) fn toggle_earlier(&mut self, cx: &mut Context<Self>) {
        self.sidebar.earlier_open = !self.sidebar.earlier_open;
        // A key that had picked a session of the group has the word when it closes.
        if !self.sidebar.earlier_open && self.areas.earlier().is_some() {
            self.areas.pick_earlier(0);
        }
        self.touch(cx);
        cx.notify();
    }

    /// What a press, or Return, on a row of the group does: the word opens or closes the group, a session is gone back to as the panel's row does it,
    /// and `All sessions` opens the Sessions panel (and, with it open, puts the keyboard in its filter).
    pub(in crate::workspace) fn earlier_enter(&mut self, row: EarlierRow, window: &mut Window, cx: &mut Context<Self>) {
        match row {
            EarlierRow::Head => self.toggle_earlier(cx),
            EarlierRow::Session(place) => {
                let seen = self.earlier_list(cx).and_then(|list| list.shown.get(place).map(|(_, seen)| seen.clone()));
                if let Some(seen) = seen {
                    self.earlier_enter_seen(&seen, window, cx);
                }
            }
            EarlierRow::All => {
                self.areas.let_go();
                // The door: a press opens the Sessions panel, and a press on it again, with the panel open, puts the keyboard in its filter.
                if self.files.sessions.open {
                    self.session_filter_focus(window, cx);
                } else {
                    self.card_open(View::Sessions, window, cx);
                }
                cx.notify();
            }
            EarlierRow::Archived => {
                self.areas.let_go();
                self.open_archived_sessions(window, cx);
            }
        }
    }

    /// Where the sessions that were put away are listed: the Sessions panel is opened where it is shut, and its fold of the archived ones is opened, so that they
    /// stand dimmed where they were (`build201_tabs_calm` t4, A670: he archived some and did not know where to look at them again). The row `Archived (N)` of the group
    /// and the palette's `Archived sessions` do it.
    pub(in crate::workspace) fn open_archived_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.show_archived = true;
        self.card_open(View::Sessions, window, cx);
        cx.notify();
    }

    /// The group as text, for a scripted run: closed or open, how many sessions there are and how many are listed, and for each row what it says.
    pub(in crate::workspace) fn describe_earlier(&self, cx: &gpui_kit::App) -> String {
        let Some(list) = self.earlier_list(cx) else {
            return "  earlier: none\n".to_string();
        };
        let mut out = format!(
            "  earlier: {} | {} sessions | {} rows{}{}\n",
            if list.open { "open" } else { "closed" },
            list.total,
            list.rows().len(),
            // Said only with the panel open, so that every report with it shut is what it was.
            if list.panel { " | panel open" } else { "" },
            self.areas.earlier().map(|place| format!(" | picked {place}")).unwrap_or_default()
        );
        let now = sessions::wall_now();
        for (place, (item, seen)) in list.shown.iter().enumerate() {
            // The line under the title is said only for `list_rows = "with_model"`, so that every other report is what it was.
            let model = self.session_model_words(&item.agent, self.earlier_digest(seen)).map(|line| format!(" [model line: {line}]")).unwrap_or_default();
            out.push_str(&format!("      earlier {place}: {} | {} | {}{model}\n", item.agent, item.title, earlier_age(item, now)));
        }
        // The last row, said only where some are archived, so that every other report is what it was.
        if list.open && list.archived > 0 {
            out.push_str(&format!("      earlier archived: {}\n", foot_words(list.archived, false)));
        }
        out
    }

    /// The group in the column: the word, and under it, when it is open, the sessions and `All sessions`. `width` is how wide the column is, which
    /// says how much room a title has before it is cut.
    pub(in crate::workspace) fn side_earlier(&self, list: &EarlierList, width: f32, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let keyed = window.last_input_was_keyboard() && self.rail_has_keys(window, cx);
        let ringed = |place: usize| keyed && self.areas.earlier() == Some(place);
        let now = sessions::wall_now();
        let mut rows: Vec<gpui_kit::AnyElement> = Vec::new();
        for (place, row) in list.rows().into_iter().enumerate() {
            rows.push(match row {
                // With the panel open the sessions are in the panel and the word says how many there are.
                EarlierRow::Head => self.earlier_head(list.open, (list.open && list.panel).then_some(list.total), ringed(place), cx),
                EarlierRow::Session(at) => {
                    let (item, seen) = &list.shown[at];
                    self.earlier_row(at, item, seen, now, width, ringed(place), window, cx)
                }
                EarlierRow::All => self.earlier_all_row(ringed(place), window, cx),
                EarlierRow::Archived => self.earlier_archived_row(list.archived, ringed(place), window, cx),
            });
        }
        probe::named(div().w_full().flex_none().flex().flex_col().children(rows), || "side-earlier".to_string()).into_any_element()
    }

    /// The word `Earlier` as a heading of the list that is pressed: small and quiet, with the chevron that says which way it goes, and, while the Sessions panel
    /// lists the sessions that the open group does not, `count` of them in the word's own quiet ink.
    fn earlier_head(&self, open: bool, count: Option<usize>, ringed: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let head = div()
            .id("side-earlier-head")
            .relative()
            .mx(px(SIDE))
            // The word starts where the marks of the rows do.
            .px(px(controls::MD))
            .h(px(HEADING))
            .pt(px(8.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::XS))
            .cursor_pointer()
            .text_size(px(11.0))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_color(theme.text_faint)
            .hover(move |style| style.text_color(theme.text_dim))
            .child(div().min_w_0().truncate().child("Earlier"))
            .children(count.map(|count| probe::named(div().flex_none().child(count.to_string()), || "side-earlier-count".to_string())))
            .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, controls::ICON_SMALL, theme.text_faint))
            .when(ringed, |this| {
                this.child(div().absolute().top_0().left_0().size_full().rounded(px(design::R_CONTROL)).shadow(design::focus_ring(&theme)))
            })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_earlier(cx)));
        probe::named(head, || "side-earlier-head".to_string()).into_any_element()
    }

    /// The box of a row of the group: a tab's row without what only a tab has, `taller` than it for the line of a model under a session. The fill under the
    /// pointer is the one the tabs have, and the pointer is told by the box that holds the row (the row's own `on_hover` is `lit_on`'s).
    fn earlier_box(&self, name: &'static str, place: usize, taller: f32, ringed: bool, window: &mut Window, cx: &mut Context<Self>) -> Stateful<gpui_kit::Div> {
        let theme = self.theme;
        let body = div()
            .id((name, place))
            .relative()
            .w_full()
            .pl(px(controls::MD))
            .pr(px(controls::SM))
            .h(px(crate::scale::row_height(crate::scale::Row::Tab) + taller))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.0))
            .rounded(px(design::R_CONTROL))
            .cursor_pointer();
        let body = controls::lit_on(body, ElementId::from((name, place)), false, design::R_CONTROL, Tone::Ground, &theme, window, cx);
        body.when(ringed, |this| {
            this.child(div().absolute().top_0().left_0().size_full().rounded(px(design::R_CONTROL)).shadow(design::focus_ring(&theme)))
        })
    }

    /// A session of the group: the agent's tile, its name on one line, and the age at the end while the pointer is on the row.
    #[allow(clippy::too_many_arguments)]
    fn earlier_row(
        &self,
        place: usize,
        item: &Item,
        seen: &Seen,
        now: SystemTime,
        width: f32,
        ringed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let pointed = window.use_keyed_state(("side-earlier-pointed", place), cx, |_, _| false);
        let under_pointer = *pointed.read(cx);
        let agent = item.agent.as_str();
        let face = match crate::mark::auto_logo(agent) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(rail::monogram(agent)),
        };
        let given = self.session_given(&item.key);
        let title = tabs::first_non_empty([given.as_deref(), Some(item.title.as_str())], &item.agent);
        let age = earlier_age(item, now);
        // A name that does not fit is told whole when the row is rested on (never while a menu is open: the menu and the tip are never up together).
        let menu_open = self.files.card.has_menu() || self.pane_menu.is_some();
        let room = width - 2.0 * SIDE - controls::MD - controls::SM - crate::tabs::DISC - 10.0;
        let cut = super::calm::text_width(window, &title, 13.0, gpui_kit::FontWeight::NORMAL) > room;
        let (click, menu) = (seen.clone(), (item.clone(), seen.clone()));
        // For `list_rows = "with_model"` (b885): the agent and the model that used most, as one quiet line under the title, as the sessions of the panel have it
        // (`session_row`). The row is taller by the room of it whether or not the words are there, as the list counted it (`EarlierList::row_height`).
        let words = match self.session_model_words(&item.agent, self.earlier_digest(seen)) {
            None => probe::named(
                div().flex_1().min_w_0().truncate().text_size(px(13.0)).text_color(theme.text_dim).child(SharedString::from(title.clone())),
                move || format!("side-earlier-title-{place}"),
            )
            .into_any_element(),
            Some(said) => div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(probe::named(
                    div().min_w_0().truncate().text_size(px(13.0)).text_color(theme.text_dim).child(SharedString::from(title.clone())),
                    move || format!("side-earlier-title-{place}"),
                ))
                .child(probe::named(
                    div().min_w_0().truncate().text_size(px(11.0)).line_height(px(15.0)).text_color(theme.text_faint).child(SharedString::from(said)),
                    move || format!("side-earlier-model-{place}"),
                ))
                .into_any_element(),
        };
        let body = self
            .earlier_box("side-earlier-row", place, self.session_model_room(), ringed, window, cx)
            .child(widgets::brand_tile(crate::tabs::DISC, design::R_SMALL, crate::mark::auto_rgb(agent), face, None, theme))
            .child(words)
            .when(under_pointer && !age.is_empty(), |this| {
                this.child(probe::named(
                    div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(age)),
                    move || format!("side-earlier-age-{place}"),
                ))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.earlier_enter_seen(&click, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_session_menu(menu.0.clone(), menu.1.clone(), event.position, window, cx);
                }),
            )
            .when(cut && !menu_open, |this| this.tooltip(widgets::tip_of(title, None, theme)));
        let body = probe::named(body, move || format!("side-earlier-row-{place}"));
        self.earlier_pointer(("side-earlier-pointer", place), pointed, body)
    }

    /// `All sessions`: the row under the sessions that opens the one search in its Sessions mode.
    fn earlier_all_row(&self, ringed: bool, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let pointed = window.use_keyed_state(("side-earlier-pointed", usize::MAX), cx, |_, _| false);
        let body = self
            .earlier_box("side-earlier-all-row", 0, 0.0, ringed, window, cx)
            // The sign stands in the room of a tile, so that the words begin where the names above do.
            .child(div().flex_none().size(px(crate::tabs::DISC)).flex().items_center().justify_center().child(glyph(
                assets::HISTORY,
                controls::ICON_SMALL,
                theme.text_faint,
            )))
            .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).text_color(theme.text_faint).child("All sessions"))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.earlier_enter(EarlierRow::All, window, cx)));
        let body = probe::named(body, || "side-earlier-all".to_string());
        self.earlier_pointer(("side-earlier-pointer", usize::MAX), pointed, body)
    }

    /// `Archived (N)`: the last row of the group, as quiet as `All sessions` and of the same shape, with the sign of the archive in the room of a tile. A press opens the
    /// Sessions panel with its fold of the archived sessions open (`open_archived_sessions`).
    fn earlier_archived_row(&self, count: usize, ringed: bool, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let pointed = window.use_keyed_state(("side-earlier-pointed", usize::MAX - 1), cx, |_, _| false);
        let body = self
            .earlier_box("side-earlier-archived-row", 0, 0.0, ringed, window, cx)
            .child(div().flex_none().size(px(crate::tabs::DISC)).flex().items_center().justify_center().child(glyph(
                assets::ARCHIVE,
                controls::ICON_SMALL,
                theme.text_faint,
            )))
            .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).text_color(theme.text_faint).child(foot_words(count, false)))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.earlier_enter(EarlierRow::Archived, window, cx)));
        let body = probe::named(body, || "side-earlier-archived".to_string());
        self.earlier_pointer(("side-earlier-pointer", usize::MAX - 1), pointed, body)
    }

    /// The box that holds a row and tells whether the pointer is on it.
    fn earlier_pointer(&self, id: (&'static str, usize), pointed: Entity<bool>, body: impl IntoElement) -> gpui_kit::AnyElement {
        div()
            .id(id)
            .mx(px(SIDE))
            .flex_none()
            .on_hover(move |now, _, cx| {
                pointed.update(cx, |pointed, cx| {
                    if *pointed != *now {
                        *pointed = *now;
                        cx.notify();
                    }
                });
            })
            .child(body)
            .into_any_element()
    }

    /// A press on a session of the group: the same as Return on it.
    pub(in crate::workspace) fn earlier_enter_seen(&mut self, seen: &Seen, window: &mut Window, cx: &mut Context<Self>) {
        self.areas.let_go();
        let go = self.session_default_go(seen);
        self.session_go(&go, window, cx);
        cx.notify();
    }
}
