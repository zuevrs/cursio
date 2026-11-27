//! The past sessions of the list of tabs (his A1089a, the form `sessions_way`, way b, «как у курсора»): where the group `Earlier` of `build130_tab_list_one_list` stood. The sessions that are
//! over are plain rows of the list, in the group of the project they belong to and after the live rows of that group: newest first, each with its agent's mark, its title and its age at the
//! right, in a quieter ink than a live row. A click on one goes back to it exactly as a click on the same row did in the card (`session_rows::session_row`, not a copy of it, so the
//! buttons, the menu, the note and the naming are the same), and the foot's words narrow them as they narrow the tabs. The list shows twelve and `Show 8 more` lists the next
//! batch, the cap that the card has.
//!
//! One switch puts them in or out: the line `Past sessions` of the funnel's menu (`SidebarState::past`, kept with the window). The live rows are there either way. What the rows have no
//! place for is the CARD's: the group's word and its fold, the field and the funnel of their own, the person's own groups, the fold of the sessions with no title and the choices of agent,
//! state and pull request. The card is the body that hangs from the clock of the strip where the tabs are along the top (`sessions_door.rs`), with the whole head of the old panel
//! (`earlier_card_body`).
//!
//! There is ONE flag for a door to the sessions, `Sessions open`: ⌥⌘S and the palette's `Sessions` set it, turn the switch on, scroll the list to the first of the rows
//! (`ask_to_see_the_sessions`) and take the keyboard to the foot's filter (`focus_sessions_panel`), from which Down walks the rows (`enter_session_rows`).
//!
//! The sessions are read while the list is drawn even when no door was asked (`earlier_follow`), by the files only and once a minute, and so is what the agents that keep no file of their
//! own (Cursor Agent, OpenCode, dsh) said they had the last time they were asked: that is on the disk as they left it, and is read from there. Asking them is a door's, as it was the open
//! panel's.

use super::session_note_rows::{run_height, visible_run};
use super::session_rows::{Sight, SessionsCache, folds_back, next_batch, scroll_to_show_clear, seen_of_section};
use super::*;
use crate::workspace::sessions_door::Door;
use crate::workspace::sidebar::SIDE;
use crate::workspace::sidebar::fade::Fade;

/// How long what was read of the sessions is believed while no door asked for them: the rows say what there is, so a minute is soon enough.
const LIST_EARLIER_FOR: Duration = Duration::from_secs(60);

/// What the head of the card's body keeps at least between its top and the first row of sessions: the one row of the filter (its well and the air under it). The accounts'
/// chips that stand under it where accounts are set up make it taller, which `earlier_section` is told of as a floor and its overscan covers.
const HEAD_FLOOR: f32 = crate::design::rhythm::CONTROL + crate::design::SM;

/// The line at the foot of the past rows, when it has a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Foot {
    /// Every row there is is listed: no line.
    None,
    /// `Show N more`: N is what a press lists.
    More(usize),
    /// Some presses listed all the rest: `Show fewer` folds the list back to its first rows.
    Fewer,
}

/// The past sessions of the project as one frame has them: the rows in the order they are drawn, how tall each is and the whole is, and the line at the foot.
pub(in crate::workspace) struct PastBlock {
    /// The project the rows are of: the group of its own tabs is where they stand (`sidebar::past_place`).
    pub(in crate::workspace) root: PathBuf,
    /// What was read and arranged (the items and what each was told by), as the rows are built from.
    cached: SessionsCache,
    /// The rows that are listed (places in `cached.items`): the pinned ones first, then the first of the others, newest first.
    rows: Vec<usize>,
    /// How tall each row is: the row, the room of its quiet line where the list has one, and the note under it.
    heights: Vec<f32>,
    foot: Foot,
    /// How many sessions the read kept where it was stopped by that number with more behind it: a quiet line under the rows says it (`cut_words`). None where nothing was left out.
    cut: Option<usize>,
    /// How tall the block is as the list counts it, and as it is drawn.
    pub(in crate::workspace) height: f32,
}

impl PastBlock {
    /// How tall the part is that a door to the sessions brings into view: the first two rows.
    pub(in crate::workspace) fn first_look(&self) -> f32 {
        self.height.min(2.0 * super::calm::session_row_height())
    }

    /// How far under the top of the block a stop of the walk is, and how tall it is: a row, or the line at the foot (the one stop after the rows).
    fn stop_place(&self, stop: usize) -> Option<(f32, f32)> {
        let rows = self.rows.len();
        if stop < rows {
            Some((run_height(&self.heights, 0, stop), self.heights[stop]))
        } else if stop == rows && self.foot != Foot::None {
            Some((run_height(&self.heights, 0, rows), super::FOLD_ROW_H))
        } else {
            None
        }
    }
}

impl Workspace {
    /// Whether the sessions in view are the past rows of the list of tabs (in the layout or in its drawer) and not the card of the strip: the rows ask for the words of the foot alone,
    /// stand in one run, have no fold of the archived or the untitled ones and no row of an agent's own to press, and are dimmer than a live row. Where the list is not in the window the
    /// card is what there is (`sessions_door`, as of the last frame).
    pub(super) fn sessions_are_rows(&self) -> bool {
        self.files.pop.door.get() != Door::Card
    }

    /// The project whose past sessions the list shows: the one of the pane in front, found from the pane and not from the files' tree,
    /// which is followed only while a panel is open. A computer's project comes from its tree.
    pub(in crate::workspace) fn earlier_root(&self) -> Option<PathBuf> {
        if self.machine.is_none()
            && let Some(found) = self.focused_pane().and_then(|pane| pane.project.as_ref())
        {
            return Some(found.root.clone());
        }
        self.sessions_root()
    }

    /// Has the sessions read for the list, out of the way of the window, while the list is there (in the layout, put away or hiding: its drawer has the rows too), the switch is on and no
    /// door asked for them (an asked door's own `card_follow` does it, and asks the agents as well). Called with every frame; it does something only when the reading is due.
    pub(in crate::workspace) fn earlier_follow(&mut self, cx: &mut Context<Self>) {
        if !self.vertical() || self.files.sessions.open || !self.sidebar.past {
            return;
        }
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        let Some(root) = self.earlier_root() else { return };
        self.card_read_marks(cx);
        self.card_read_earlier_within(&root, LIST_EARLIER_FOR, cx);
        // What the agents said the last time is read from the disk, and no agent is asked: the rows count those sessions as the card does.
        // (A computer's agents are known by asking the computer, which the list does not do.)
        if self.machine.is_none() {
            self.card_hear(&root, LIST_EARLIER_FOR, false, cx);
        }
    }

    /// The past sessions as this frame has them: none while the switch is off, while the sessions are not read yet, or while the project has no row to list (the foot's words let none
    /// through, or it has only archived ones and no switch for them). They are rows of the list and say nothing of what is not there.
    pub(in crate::workspace) fn past_block(&self, cx: &gpui_kit::App) -> Option<PastBlock> {
        if !self.sidebar.past || (self.machine.is_some() && self.far.is_none()) {
            return None;
        }
        let root = self.earlier_root()?;
        let cached = self.cached_sessions(&root, cx)?;
        let layout = self.earlier_layout(&cached);
        if layout.rows.is_empty() {
            return None;
        }
        let (row_h, quiet) = (super::calm::session_row_height(), self.session_quiet_room());
        let heights: Vec<f32> = layout.rows.iter().map(|&at| row_h + quiet + self.note_room(&cached.items[at].key)).collect();
        let (more, filter, rest) = (self.files.card.more, &cached.filter, cached.arranged.rest.len());
        let foot = if layout.hidden > 0 {
            Foot::More(next_batch(more, filter, rest))
        } else if folds_back(more, filter, rest) {
            Foot::Fewer
        } else {
            Foot::None
        };
        let cut = self.read_cut(&root);
        let height = heights.iter().sum::<f32>() + if foot == Foot::None { 0.0 } else { super::FOLD_ROW_H } + if cut.is_some() { super::CUT_ROW_H } else { 0.0 };
        Some(PastBlock { root, cached, rows: layout.rows, heights, foot, cut, height })
    }

    /// How many sessions the project has put away that the rows would list, for the line `Show archived` of the funnel's menu. Zero while the sessions are not read.
    pub(in crate::workspace) fn archived_in_list(&self, cx: &gpui_kit::App) -> usize {
        self.earlier_root().and_then(|root| self.cached_sessions(&root, cx)).map_or(0, |cached| cached.arranged.archived)
    }

    /// The line `Show archived` of the funnel's menu was picked: the sessions that were put away are listed among the others, dimmed where they were, or are left out again.
    pub(in crate::workspace) fn toggle_show_archived(&mut self, cx: &mut Context<Self>) {
        self.files.card.show_archived = !self.files.card.show_archived;
        self.files.card.more = 0;
        self.touch(cx);
        cx.notify();
    }

    /// The keyboard goes from the filter into the rows, at the first of them, where the keys of the Sessions list are heard (`sessions_list_key`). Where no row is listed (the switch is
    /// off, the words let none through) the keyboard stays where it was, and the answer is no.
    pub(in crate::workspace) fn enter_session_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Rows that the switch has put away are no rows of the list; the card of a strip draws its rows whatever the switch says.
        let listed = !self.sessions_are_rows() || self.sidebar.past;
        let any = listed && self.sessions_root().is_some_and(|root| !self.shown_earlier_rows(&root, cx).is_empty());
        if !any {
            return false;
        }
        self.areas.let_go();
        self.files.card.session_pick = 0;
        self.ask_to_see_the_sessions(window);
        self.focus_session_rows(window, cx);
        true
    }

    /// A door to the sessions was used: the list of tabs is scrolled once to the first of the rows (`reveal_past`). Asked only where the sessions are rows of the list (in the layout or in its
    /// drawer); the press of the pointer on the list never asks, and the list keeps its scroll.
    pub(in crate::workspace) fn ask_to_see_the_sessions(&self, window: &Window) {
        if self.sessions_in_list(f32::from(crate::scale::viewport(window).width)) {
            self.sidebar.reveal_past.set(true);
        }
    }

    /// Where the sessions that were put away are listed: they are listed among the past rows (the card's own fold in a strip), and the door to the sessions is used, so that
    /// they stand dimmed where they were (`build201_tabs_calm` t4, A670: he archived some and did not know where to look at them again). The palette's `Archived sessions` does it.
    pub(in crate::workspace) fn open_archived_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.show_archived = true;
        self.show_sessions(window, cx);
        cx.notify();
    }

    /// The past rows as text, for a scripted run: whether the switch has them, how many rows stand in the list, and what the line at its foot says.
    pub(in crate::workspace) fn describe_past(&self, cx: &gpui_kit::App) -> String {
        if !self.sidebar.past {
            return "  past: off\n".to_string();
        }
        let Some(block) = self.past_block(cx) else {
            return "  past: on | none\n".to_string();
        };
        let foot = match block.foot {
            Foot::None => String::new(),
            Foot::More(count) => format!(" | {count} more"),
            Foot::Fewer => " | fewer".to_string(),
        };
        let cut = block.cut.map(|bound| format!(" | {}", cut_words(bound))).unwrap_or_default();
        format!("  past: on | {} rows{foot}{cut}\n", block.rows.len())
    }

    /// The place the rows of the Sessions list are heard in, a stop of the Tab key (`sessions-list`): the keys of the list (`sessions_list_key`) and the pointer's move (the buttons of the
    /// rows come back once the pointer has left the spot where a press moved the rows, `pointer_over_rows`). The card's body and the list's rows are both made on it.
    fn sessions_list_div(&self, focus: &FocusHandle, cx: &mut Context<Self>) -> Stateful<gpui_kit::Div> {
        div()
            .id("card-sessions-list")
            .key_context(controls::stop_context("sessions-list"))
            .track_focus(focus)
            .tab_stop(true)
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                this.sessions_list_key(event, window, cx);
            }))
            .on_mouse_move(cx.listener(|this, event: &gpui_kit::MouseMoveEvent, _, cx| this.pointer_over_rows(event.position, cx)))
            .flex()
            .flex_col()
    }

    /// The past rows in the column: the rows that the list's window shows (and a space for the rest), and under them the line `Show N more` or `Show fewer`. `width` is how wide the column
    /// is, `top` how far down the list's content the block begins and `view` how tall the list's window is (both in the sizes the sidebar is laid out in), which say which of the rows are seen.
    /// `fade` is which edges of the list's window fade, for the rows to be as clear as the rows of the tabs over them (`sidebar_fade.rs`).
    #[allow(clippy::too_many_arguments)]
    pub(in crate::workspace) fn side_past(&self, past: &PastBlock, width: f32, top: f32, view: f32, fade: Fade, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let card = &self.files.card;
        let (items, seen) = (&past.cached.items, &past.cached.rows);
        let count = past.rows.len();
        let row_h = super::calm::session_row_height();
        // The rows tell the room they have from the width of the column: the list's rows stand 8 points in from the column's edge, so it is told 4 less. A tip that clears the column at
        // its right clears a list at the right edge at the left instead (`calm::beside` is told where the edge is).
        let rect = Rect::new(if self.list_at_right() { -width } else { 0.0 }, 0.0, width - 4.0, view);
        let focus = self.card_stop_handle("sessions-list", cx);
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        let mut scroll_top = crate::scale::design((-f32::from(self.sidebar.scroll.offset().y)).max(0.0));
        // A key walked to a row or to the line at the foot (`walked_to`): the list is turned by the least that shows it whole and clear of the fade at the list's edge (`scroll_to_show_clear`). The
        // place of the row is worked out from the heights laid out above, because only this frame knows where it is.
        if let Some(pick) = card.bring_pick.take()
            && let Some((from, high)) = past.stop_place(pick)
            && let Some(to) = scroll_to_show_clear(scroll_top, view, top + from, high)
        {
            self.sidebar.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-to * crate::scale::factor())));
            scroll_top = to;
        }
        let (vis_top, vis_bottom) = seen_of_section(scroll_top, view, Some(top), 2.0 * row_h);
        let (first, last) = visible_run(&past.heights, vis_top, vis_bottom);
        let now = sessions::wall_now();
        let mut list = self.sessions_list_div(&focus, cx).px(px(SIDE));
        if first > 0 {
            list = list.child(div().h(px(run_height(&past.heights, 0, first))).flex_none());
        }
        for ix in first..last {
            let at = past.rows[ix];
            let row = self.session_row(ix, &items[at], &seen[at], now, rect, ringed && card.session_pick == ix, window, cx);
            list = list.child(fade.wrap(top + run_height(&past.heights, 0, ix), past.heights[ix], row));
        }
        if last < count {
            list = list.child(div().h(px(run_height(&past.heights, last, count))).flex_none());
        }
        card.sessions_rows_drawn.set(last - first);
        let foot_top = top + run_height(&past.heights, 0, count);
        let on_foot = ringed && card.session_pick == count;
        match past.foot {
            Foot::None => {}
            Foot::More(more) => list = list.child(fade.wrap(foot_top, super::FOLD_ROW_H, self.more_row(more, on_foot, cx))),
            Foot::Fewer => list = list.child(fade.wrap(foot_top, super::FOLD_ROW_H, self.fewer_row(on_foot, cx))),
        }
        // Under the rows and their foot: the list is the newest of what the files have, and says so where the read stopped at its bound.
        if let Some(bound) = past.cut {
            let cut_top = foot_top + if past.foot == Foot::None { 0.0 } else { super::FOLD_ROW_H };
            let line = probe::named(super::cut_row(bound, self.theme), || "side-past-cut".to_string()).into_any_element();
            list = list.child(fade.wrap(cut_top, super::CUT_ROW_H, line));
        }
        probe::named(div().w_full().flex_none().child(probe::named(list, || "card-sessions-list".to_string())), || "side-past".to_string()).into_any_element()
    }

    /// The body of the sessions as the card of the tabs along the top holds it (`sessions_door.rs`): the head (the filter and its funnel, the accounts' chips) and the rows, in a scroll
    /// area that is the list's own handle, `view` tall (the clock that opened the card says what it is). `width` is how wide the card is.
    pub(in crate::workspace) fn earlier_card_body(&self, width: f32, view: f32, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let fade = Fade::of_scroll(&self.sidebar.scroll, view);
        self.earlier_body(width, HEAD_FLOOR, view, fade, window, cx)
    }

    /// The body of the card: the panel's head (the filter and its funnel, the accounts' chips) and its rows, one list of the stop `sessions-list` that the keys of the panel are heard at.
    /// The rows are built for what the scroll area shows (`Sight`): `above` is how far down that area's content the first row of sessions begins at least, so a few too many rows are
    /// built and never too few. The head is a sibling of the list and not inside it, so that a space or an Enter typed in the filter is no press of the list's row.
    fn earlier_body(&self, width: f32, above: f32, view: f32, fade: Fade, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(root) = self.sessions_root() else {
            return div().mx(px(SIDE)).child(self.sessions_nofolder(cx)).into_any_element();
        };
        let scroll_top = crate::scale::design((-f32::from(self.sidebar.scroll.offset().y)).max(0.0));
        let sight = Sight { scroll_top, viewport_h: view, fade, placed: above };
        // The rows tell the room they have from the width of the card, as the rows of the list do (`side_past`).
        let rect = Rect::new(if self.list_at_right() { -width } else { 0.0 }, 0.0, width - 4.0, view);
        let focus = self.card_stop_handle("sessions-list", cx);
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        let rows = self.sessions_list_div(&focus, cx).px(px(SIDE)).pb(px(8.0));
        let (rows, items) = if self.machine.is_some() && self.far.is_none() {
            let machine = self.machine.clone().unwrap_or_default();
            (rows.child(computer_gone(&machine, "sessions", "sessions-open-computers", theme, cx)), std::rc::Rc::new(Vec::new()))
        } else {
            self.earlier_section(rows, &root, rect, 0, Some(above), ringed, Some(sight), window, cx)
        };
        let head = self.sessions_head(&items, window, cx);
        // While rows are chosen the bar that does one thing to all of them stands between the head and the rows.
        let bar = self.sessions_chosen_bar(&root, cx);
        probe::named(
            div().key_context("SessionsBody").w_full().flex_none().flex().flex_col().child(head).children(bar).child(probe::named(rows, || "card-sessions-list".to_string())),
            || "side-past-body".to_string(),
        )
        .into_any_element()
    }
}
