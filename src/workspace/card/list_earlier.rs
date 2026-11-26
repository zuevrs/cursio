//! The last group of the list of tabs, `Earlier` (`build130_tab_list_one_list`): where the Sessions section that shared the column with the tabs went. The list is
//! ONE list and its last group is the project's earlier sessions, the one door to them. Closed it is one row, the word `Earlier` and how many there are; open it takes
//! the BODY OF THE SESSIONS PANEL in place (`build297_sessions_in_the_list`, his A857, the study `research95`, R3; `design61_sessions_one_column`, his A904, way C): the
//! filter and its funnel, the rows with their buttons and menus, `Show N more` and `No title (N)`, the very rows the panel draws (`session_rows::earlier_section` and
//! `sessions_head`, not a copy of them), and the list scrolls as one: the body is a part of the tab list's own scroll area and the rows that are built are the ones
//! that area shows (`Sight`). What the panel's foot says besides, the funnel says here: its menu holds the two places (`This project` and `All folders`) and the switch
//! `Show archived`, so the group has no row of the other place and no `Archived (N)`. There is no group `Running` in it (his A904: «активные вряд ли нужны»): a session
//! that runs on this computer and that no pane of this window holds is no row while it runs (`running_now`), and an ordinary one when it stops.
//!
//! There is ONE flag for it, `Sessions open`: the word opens and closes the group, ⌥⌘S and the palette's `Archived sessions` open it, ⌥⌘S takes the keyboard to its filter
//! (`focus_sessions_panel`), and the panel at the left is not drawn beside a list of tabs at all (`files_panel::docks`). Where the list is not on the screen (the strip,
//! a list that is put away, a window too narrow for it, the drawer of a hidden list) the flag opens the panel as it always did.
//!
//! The sessions are read while the list is drawn even when the group is shut (`earlier_follow`), by the files only and once a minute, and so is what the agents that keep
//! no file of their own (Cursor Agent, OpenCode, dsh) said they had the last time they were asked: that is on the disk as they left it, and is read from there with the
//! group shut (build164 s9). Asking them is the open group's, as it was the open panel's, and a shut group asks no agent.

use super::session_rows::{Filter, Item, Sight, arrange_noted, section_top_placed};
use super::*;
use crate::design;
use crate::sidebar as model;
use crate::workspace::sidebar::fade::Fade;
use crate::workspace::sidebar::{HEADING, HEADING_TOP, SIDE};
use model::EarlierRow;

/// How long what was read of the sessions is believed while the group is shut: the word says how many there are, so a minute is soon enough.
const LIST_EARLIER_FOR: Duration = Duration::from_secs(60);

/// What the head of the list's body keeps at least between the word and the first row of sessions: the one row of the filter (its well and the air under it). The accounts'
/// chips that stand under it where accounts are set up make it taller, which `earlier_section` is told of as a floor and its overscan covers for the rows that are built, and which
/// `section_top_placed` measures for the fade and the turn to a row.
const HEAD_FLOOR: f32 = crate::design::rhythm::CONTROL + crate::design::SM;

/// What the group `Earlier` is in a frame: whether it is open, and how many sessions the project has to list and to count among the archived.
pub(in crate::workspace) struct EarlierList {
    /// The group is open: `Sessions open`, the one flag the panel has.
    open: bool,
    /// How many sessions there are to list (those the person did not archive): what the word says, shut or open.
    total: usize,
    /// How many are archived and have not been worked on since.
    archived: usize,
}

impl EarlierList {
    /// The rows of the group as a key walks them (`sidebar::earlier_rows`): the word.
    pub(in crate::workspace) fn rows(&self) -> Vec<EarlierRow> {
        model::earlier_rows(self.open, self.total, self.archived)
    }

    /// How tall a row of the walk is: the word is a heading of the list.
    pub(in crate::workspace) fn row_height(&self, row: EarlierRow) -> f32 {
        match row {
            EarlierRow::Head => HEADING,
        }
    }

    /// How tall the group is as the list counts it: its word. The body is not counted: its height is what its rows and the foot make, which `earlier_section` keeps
    /// whole with the spaces of the rows that are out of sight, and the scroll area takes it from the layout. What is counted along is the tabs.
    pub(in crate::workspace) fn height(&self) -> f32 {
        self.rows().into_iter().map(|row| self.row_height(row)).sum()
    }

    /// Whether the group is open: its body is under the word.
    pub(in crate::workspace) fn is_open(&self) -> bool {
        self.open
    }

    /// How far under the top of the group the first row of sessions begins at least: the word and the one row of the filter.
    pub(in crate::workspace) fn section_top(&self) -> f32 {
        HEADING + HEAD_FLOOR
    }

    /// How tall the word and the first two rows of the body are, the part that a key brings into view when it opens the group.
    pub(in crate::workspace) fn first_look(&self) -> f32 {
        self.section_top() + 2.0 * super::calm::session_row_height()
    }
}

/// What `earlier_counts` reads: how many sessions are to be listed and how many were put away.
type EarlierCounts = (usize, usize);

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

    /// Has the sessions read for the list, out of the way of the window, while the list is there (in the layout, put away or hiding: its drawer has the group too) and the group is
    /// shut (an open group's own `card_follow` does it, and asks the agents as well). Called with every frame; it does something only when the reading is due.
    pub(in crate::workspace) fn earlier_follow(&mut self, cx: &mut Context<Self>) {
        if !self.vertical() || self.files.sessions.open {
            return;
        }
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        let Some(root) = self.earlier_root() else { return };
        self.card_read_marks(cx);
        self.card_read_earlier_within(&root, LIST_EARLIER_FOR, cx);
        // What the agents said the last time is read from the disk, and no agent is asked: the group counts those sessions as the panel's list does.
        // (A computer's agents are known by asking the computer, which a shut group does not do.)
        if self.machine.is_none() {
            self.card_hear(&root, LIST_EARLIER_FOR, false, cx);
        }
    }

    /// How many sessions the project has to list and how many were put away: what files told of, and what the agents said they had once the panel has heard them.
    /// None while they are not read. The filter's words do not narrow it (a word typed in the body is for the body's rows). A session that runs where no pane of the
    /// window holds it is no row of the open body while it runs (`earlier_all`), so the number that stands over the open body leaves it out too.
    fn earlier_counts(&self, root: &Path, cx: &gpui_kit::App) -> Option<EarlierCounts> {
        let files = self.earlier_now(root, cx)?;
        let running = self.running_ids(root, cx);
        let mut rows: Vec<Seen> = files.into_iter().filter(|past| !running.contains(&past.id)).cloned().map(Seen::File).collect();
        if !self.card_askers().is_empty()
            && let Some(told) = self.asked_shown(root)
        {
            let at_work = self.sessions_at_work(cx);
            rows.extend(told.rows.into_iter().filter(|said| !at_work.contains(&said.id.as_str()) && !running.contains(&said.id)).map(Seen::Said));
        }
        let items: Vec<Item> = rows.iter().map(Item::of).collect();
        let home = crate::procinfo::home();
        let arranged = arrange_noted(&items, &self.files.card.marks, &self.files.card.notes, self.machine.as_deref(), &Filter::default(), home.as_deref());
        Some((arranged.pinned.len() + arranged.rest.len(), arranged.archived))
    }

    /// The group `Earlier` as this frame has it: none while it is shut and there is nothing to open (the sessions are not read yet, or the project has none to list or
    /// to count among the archived). Open it is there whatever the project holds, for the body says what there is.
    pub(in crate::workspace) fn earlier_list(&self, cx: &gpui_kit::App) -> Option<EarlierList> {
        let open = self.files.sessions.open;
        let (total, archived) = self.earlier_root().and_then(|root| self.earlier_counts(&root, cx)).unwrap_or((0, 0));
        if !open && total == 0 && archived == 0 {
            return None;
        }
        Some(EarlierList { open, total, archived })
    }

    /// The rows of the group as the keys see them: none where the list has no group.
    pub(in crate::workspace) fn earlier_rows_now(&self, cx: &gpui_kit::App) -> Vec<EarlierRow> {
        self.earlier_list(cx).map(|list| list.rows()).unwrap_or_default()
    }

    /// The word was pressed: the group opens, or folds, where it stands (the word is in the list or in its drawer, which the pointer is in), as the Sessions flag does. The keyboard is not
    /// moved to the filter by a press of the pointer, and a drawer that the pointer brought is not held up for it.
    pub(in crate::workspace) fn toggle_earlier(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.sessions.open {
            self.hide_sessions(window, cx);
        } else {
            self.board_gives_way(window, cx);
            self.board_gives_way(window, cx);
            self.card_open(View::Sessions, window, cx);
        }
    }

    /// What a press, or Return, on the word does: the group opens or closes.
    pub(in crate::workspace) fn earlier_enter(&mut self, row: EarlierRow, window: &mut Window, cx: &mut Context<Self>) {
        match row {
            EarlierRow::Head => self.toggle_earlier(window, cx),
        }
    }

    /// The keyboard goes from the word into the rows of the open group, where the keys of the Sessions list are heard (`sessions_list_key`), at the first row.
    pub(in crate::workspace) fn enter_earlier_body(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.areas.let_go();
        self.files.card.session_pick = 0;
        self.ask_to_see_the_sessions(window);
        self.focus_session_rows(window, cx);
    }

    /// A key opened the group, or its fold of the archived sessions: the list of tabs is scrolled once to its word and the first rows of its body
    /// (`reveal_earlier_body`). Asked only where the sessions are that group's; the press of the pointer on the word never asks, and the list keeps its scroll.
    pub(in crate::workspace) fn ask_to_see_the_sessions(&self, window: &Window) {
        if self.sessions_in_list(f32::from(crate::scale::viewport(window).width)) {
            self.sidebar.reveal_body.set(true);
        }
    }

    /// Where the sessions that were put away are listed: the group opens where it is shut, and its fold of the archived ones is opened, so that they
    /// stand dimmed where they were (`build201_tabs_calm` t4, A670: he archived some and did not know where to look at them again). The palette's `Archived sessions` does it.
    pub(in crate::workspace) fn open_archived_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.show_archived = true;
        self.card_open(View::Sessions, window, cx);
        self.ask_to_see_the_sessions(window);
        cx.notify();
    }

    /// The group as text, for a scripted run: closed or open, how many sessions there are, and where the body stands.
    pub(in crate::workspace) fn describe_earlier(&self, cx: &gpui_kit::App) -> String {
        let Some(list) = self.earlier_list(cx) else {
            return "  earlier: none\n".to_string();
        };
        format!(
            "  earlier: {} | {} sessions | {} archived | {} rows{}\n",
            if list.open { "open" } else { "closed" },
            list.total,
            list.archived,
            list.rows().len(),
            self.areas.earlier().map(|place| format!(" | picked {place}")).unwrap_or_default()
        )
    }

    /// The group in the column: the word, and under it, when it is open, the body of the Sessions panel. `width` is how wide the column is, `top` how far down the
    /// list's content the group begins and `view` how tall the list's window is (both in the sizes the sidebar is laid out in), which say which of the rows are seen.
    /// `fade` is which edges of the list's window fade, for the word and the rows of the body to be as clear as the rows of the tabs over them (`sidebar_fade.rs`).
    #[allow(clippy::too_many_arguments)]
    pub(in crate::workspace) fn side_earlier(&self, list: &EarlierList, width: f32, top: f32, view: f32, fade: Fade, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let keyed = window.last_input_was_keyboard() && self.rail_has_keys(window, cx);
        let ringed = keyed && self.areas.earlier() == Some(0);
        // The word says how many sessions are behind it, shut or open (the task's `Earlier 37`); a project with none to list says the word alone.
        let head = fade.wrap(top, HEADING, self.earlier_head(list.open, (list.total > 0).then_some(list.total), ringed, cx));
        let body = list.open.then(|| self.earlier_body(width, top + list.section_top(), view, fade, window, cx));
        probe::named(div().w_full().flex_none().flex().flex_col().child(head).children(body), || "side-earlier".to_string()).into_any_element()
    }

    /// What the keyboard stands on when it is on the word `Earlier`: a handle kept with the card's stops, but not one of the Tab key (`card_stop_handle` makes those), for the
    /// word is reached by the arrow keys of the list and by the Escape of the open group's filter, never by Tab.
    pub(in crate::workspace) fn earlier_stop(&self, cx: &gpui_kit::App) -> FocusHandle {
        self.files.card.stops.borrow_mut().entry("side-earlier-head".to_string()).or_insert_with(|| cx.focus_handle()).clone()
    }

    /// The word `Earlier` as a heading of the list that is pressed: small and quiet, with the chevron that says which way it goes, and `count` of the sessions it
    /// has in the word's own quiet ink.
    fn earlier_head(&self, open: bool, count: Option<usize>, ringed: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // The word is a stop for the keyboard as the row of a tab is (not one of the Tab key): the Escape of the open group's filter gives the keyboard to it, and it hears the
        // keys of the list (`rail_key`) from there, however far the list is scrolled from the row of the tab in front.
        let focus = self.earlier_stop(cx);
        let head = div()
            .id("side-earlier-head")
            .track_focus(&focus)
            .key_context(controls::stop_context("side-earlier-head"))
            // A press of the pointer does not move the keyboard to the word, as it does not to the row of a tab.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.rail_key(event, window, cx)))
            .relative()
            .mx(px(SIDE))
            // The word starts where the marks of the rows do.
            .px(px(controls::MD))
            .h(px(HEADING))
            .pt(px(HEADING_TOP))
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
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.earlier_enter(EarlierRow::Head, window, cx)));
        probe::named(head, || "side-earlier-head".to_string()).into_any_element()
    }

    /// The body of the group as the card of the tabs along the top holds it (`sessions_door.rs`): the same head and rows, in a scroll area that is the list's own handle, `view` tall, with no
    /// word over it (the clock that opened the card says what it is). `width` is how wide the card is.
    pub(in crate::workspace) fn earlier_card_body(&self, width: f32, view: f32, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let fade = Fade::of_scroll(&self.sidebar.scroll, view);
        self.earlier_body(width, HEAD_FLOOR, view, fade, window, cx)
    }

    /// The body of the open group: the panel's head (the filter and its funnel, the accounts' chips) and its rows, one list of the stop `sessions-list` that the keys
    /// of the panel are heard at. The rows are built for what the tab list's scroll area shows (`Sight`): `above` is how far down that area's content the first row of
    /// sessions begins at least, so a few too many rows are built and never too few. The head is a sibling of the list and not inside it, so that a space or an
    /// Enter typed in the filter is no press of the list's row.
    fn earlier_body(&self, width: f32, above: f32, view: f32, fade: Fade, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(root) = self.sessions_root() else {
            return div().mx(px(SIDE)).child(self.sessions_nofolder(cx)).into_any_element();
        };
        let scroll_top = crate::scale::design((-f32::from(self.sidebar.scroll.offset().y)).max(0.0));
        let placed = section_top_placed(above, HEAD_FLOOR, self.files.card.earlier_head_height());
        let sight = Sight { scroll_top, viewport_h: view, fade, placed };
        // The rows tell the room they have from the width of the panel: the list's rows stand 8 points in from the column's edge, where the panel's stand 6 in, so
        // it is told 4 less. A tip that clears the panel at its right clears a list at the right edge at the left instead (`calm::beside` is told where the edge is).
        let rect = Rect::new(if self.list_at_right() { -width } else { 0.0 }, 0.0, width - 4.0, view);
        let focus = self.card_stop_handle("sessions-list", cx);
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        let rows = div()
            .id("card-sessions-list")
            .key_context(controls::stop_context("sessions-list"))
            .track_focus(&focus)
            .tab_stop(true)
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                this.sessions_list_key(event, window, cx);
            }))
            // The buttons of the rows come back once the pointer has left the spot where a press moved the rows (`pointer_over_rows`).
            .on_mouse_move(cx.listener(|this, event: &gpui_kit::MouseMoveEvent, _, cx| this.pointer_over_rows(event.position, cx)))
            .px(px(SIDE))
            .pb(px(8.0))
            .flex()
            .flex_col();
        let (rows, items) = if self.machine.is_some() && self.far.is_none() {
            let machine = self.machine.clone().unwrap_or_default();
            (rows.child(computer_gone(&machine, "sessions", "sessions-open-computers", theme, cx)), std::rc::Rc::new(Vec::new()))
        } else {
            self.earlier_section(rows, &root, rect, 0, Some(above), ringed, Some(sight), window, cx)
        };
        let head = self.sessions_head(&items, window, cx);
        // While rows are chosen the bar that does one thing to all of them stands between the head and the rows.
        let bar = self.sessions_chosen_bar(&root, cx);
        // The body tracks a scroll handle that it never scrolls, for the places of its parts in the frame (`Card::earlier_head_height`).
        probe::named(
            div()
                .id("sessions-body")
                .track_scroll(&self.files.card.earlier_body)
                .key_context("SessionsBody")
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .child(head)
                .children(bar)
                .child(probe::named(rows, || "card-sessions-list".to_string())),
            || "side-earlier-body".to_string(),
        )
        .into_any_element()
    }
}
