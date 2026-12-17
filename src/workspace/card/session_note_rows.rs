//! The note on a session in the list at the left (`session_notes`): the quiet line under the title, the field that writes it, the room
//! the line takes, the way to it from the row's menu and from the palette, and how the list counts rows that are not all of one height.
//!
//! A row with no note is the row it always was, the one line of `calm::session_row_height()`. Only a row that has a note, or whose note is
//! being typed, is taller, by the line. The list is one scroll area that builds only the rows that are seen, so what it counts is the
//! height of each row (`visible_run`); with no note in the list that is the old count of rows of one height (`ship_view::visible_group_rows`).
//!
//! The note is the person's own. It is kept in a file of Cursio's (`session_notes`), found by the Sessions search and by the one search,
//! and told to no agent.

use super::session_marks;
use super::session_rows::Item;
use super::*;
use crate::session_notes;

/// How tall the line of a note is under the title of its row.
pub(super) const NOTE_LINE: f32 = 14.0;
/// How far the line is drawn up into the foot of the row it belongs to: a row centres its title, and its own foot would hold the note a
/// whole gap away from it.
pub(super) const NOTE_PULL: f32 = 4.0;
/// The room under the line, so that the next row does not touch it.
pub(super) const NOTE_FOOT: f32 = 6.0;
/// What a note costs its row: the line, less what it is drawn up, and the foot.
pub(super) const NOTE_ROOM: f32 = NOTE_LINE - NOTE_PULL + NOTE_FOOT;
/// What the field costs its row while the note is typed: a field and a little air under it.
pub(super) const NOTE_FIELD_ROOM: f32 = 30.0;
/// What the field says while it is empty.
pub(super) const ADD_NOTE: &str = tr_const!("Add a note");
/// How the menu's line says what it does to a session that has no note, and to one that has.
const ADD_WORDS: &str = tr_const!("Add note\u{2026}");
const EDIT_WORDS: &str = tr_const!("Edit note\u{2026}");
const REMOVE_WORDS: &str = tr_const!("Remove note");

/// The lines of a session's menu that are about its note, in order: the one that writes it and, for a session that has one, the one that
/// takes it away. They stand under `Rename`, which is the other thing a person writes about a session.
pub(super) fn note_lines(noted: bool) -> Vec<(&'static str, &'static str, super::session_rows::SessionDo)> {
    use super::session_rows::SessionDo;
    let mut lines = vec![(if noted { tr!(EDIT_WORDS) } else { tr!(ADD_WORDS) }, "note", SessionDo::Note)];
    if noted {
        lines.push((tr!(REMOVE_WORDS), "note-remove", SessionDo::RemoveNote));
    }
    lines
}

/// The rows (`first..last`) of a run whose rows are `heights` high that meet the part from `top` to `bottom` (both counted from the top of
/// the run), as `ship_view::visible_group_rows` finds them for rows of one height: the rows that are seen, and none outside them. A run
/// whose rows are all one height has the same answer from both.
pub(super) fn visible_run(heights: &[f32], top: f32, bottom: f32) -> (usize, usize) {
    let count = heights.len();
    if count == 0 || bottom <= 0.0 {
        return (0, 0);
    }
    // The same widening as the other count has, for a window that is scaled.
    let factor = crate::scale::factor();
    let top = top.min(top / factor).max(0.0);
    let bottom = bottom.max(bottom / factor);
    let (mut first, mut last, mut edge) = (None, count, 0.0f32);
    for (at, height) in heights.iter().enumerate() {
        let start = edge;
        edge += height;
        if first.is_none() && edge > top {
            first = Some(at);
        }
        if start >= bottom {
            last = at;
            break;
        }
    }
    let first = first.unwrap_or(count);
    (first, last.max(first))
}

/// How high the rows `from..to` of a run are, all together: the room that stands for the ones that are not built.
pub(super) fn run_height(heights: &[f32], from: usize, to: usize) -> f32 {
    heights[from.min(heights.len())..to.min(heights.len())].iter().sum()
}

/// The same, each row counted as the screen holds it (`scale::laid`): the room that stands for the rows of the list at the side that are not built is made of these, so that the rows built
/// under it are where the list counted them.
pub(super) fn run_laid(heights: &[f32], from: usize, to: usize) -> f32 {
    heights[from.min(heights.len())..to.min(heights.len())].iter().map(|&height| crate::scale::laid(height)).sum()
}

impl Workspace {
    /// The note of a session, when it has one: what this window knows of the file (it is read again every few seconds with the marks,
    /// `card_read_marks`, so a note written in another window comes here too).
    pub(in crate::workspace) fn session_note(&self, key: &str) -> Option<&str> {
        self.files.card.notes.get(self.machine.as_deref(), key)
    }

    /// Whether the note of this session is being typed.
    fn noting(&self, key: &str) -> bool {
        matches!(self.files.card.naming.as_ref().map(|naming| &naming.target), Some(NameFor::Note(typing)) if typing == key)
    }

    /// How much taller than one line the row of a session is: by its note, or by the field while the note is typed.
    pub(super) fn note_room(&self, key: &str) -> f32 {
        if self.noting(key) {
            NOTE_FIELD_ROOM
        } else if self.session_note(key).is_some() {
            NOTE_ROOM
        } else {
            0.0
        }
    }

    /// What stands under the row of a session: its note in one quiet line (the whole note is in a tip when the line cuts it), or the field
    /// the note is typed in. Nothing for a session that has no note and none is being written. A click on the line writes it again.
    pub(super) fn note_under_row(&self, ix: usize, item: &Item, rect: Rect, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        // The note begins where the title does: the row's own edge, the picture, and the gap after it.
        let lead = design::SM + calm::TILE + calm::ROW_GAP;
        if let Some(field) = self.naming_field(&NameFor::Note(item.key.clone()), cx) {
            let held = div().w_full().flex_none().h(px(NOTE_FIELD_ROOM)).pl(px(lead)).pr(px(design::SM)).pb(px(4.0)).flex().items_center().child(field);
            return Some(held.into_any_element());
        }
        let text = self.session_note(&item.key)?.to_string();
        let room = rect.w - 2.0 * calm::LIST_EDGE - lead - design::SM;
        let cut = calm::text_width(window, &text, 11.0, gpui_kit::FontWeight::NORMAL) > room;
        let menu_open = self.files.card.has_menu() || self.pane_menu.is_some();
        let key = item.key.clone();
        let line = div()
            .id(("session-note", ix))
            .w_full()
            .flex_none()
            .h(px(NOTE_LINE))
            .mt(px(-NOTE_PULL))
            .mb(px(NOTE_FOOT))
            .pl(px(lead))
            .pr(px(design::SM))
            .flex()
            .items_center()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.start_session_note(&key, window, cx)))
            .child(div().flex_1().min_w_0().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(text.clone())));
        let line = line.when(cut && !menu_open, |line| line.tooltip(calm::beside(rect.x + rect.w, widgets::tip_with(tr!("Note").to_string(), text, theme))));
        Some(probe::named(line, move || format!("session-note-{ix}")).into_any_element())
    }

    /// Puts the field where the note is, with what it says selected so that typing replaces it. Return keeps what was typed and Escape does not
    /// (as the field of a name does, `start_naming`): a note with nothing in it takes the note away.
    pub(super) fn start_session_note(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.session_note(key).unwrap_or_default().to_string();
        self.start_naming(NameFor::Note(key.to_string()), &current, window, cx);
    }

    /// Writes the note of a session, or takes it away (`None`), on what the file says now (`session_notes::edit`). The window keeps what it
    /// was given even when the file could not be written, and says so.
    pub(super) fn write_session_note(&mut self, key: &str, text: Option<String>, cx: &mut Context<Self>) {
        let machine = self.machine.clone();
        let (notes, saved) = session_notes::edit(&session_notes::path(), machine.as_deref(), key, text.as_deref(), session_notes::now_ms());
        let card = &mut self.files.card;
        if let Some(notes) = notes {
            card.notes = notes;
            card.marks_version = card.marks_version.wrapping_add(1);
        }
        if let Err(why) = saved {
            cx.emit(WorkspaceEvent::TellError(tr_f!("The note could not be saved: {why}", why = crate::io_words::why(&why))));
        }
        cx.notify();
    }

    /// What the session in the pane in front is kept under (`session_marks::key_of`), when the pane has one: the Thread's session, or the one
    /// that the agent in its own screen told through its hooks or that the pane was started to go back to. None until the agent has said.
    pub(in crate::workspace) fn focused_session_key(&self, cx: &gpui_kit::App) -> Option<String> {
        self.pane_session_key(self.tabs.get(self.active)?.focused, cx)
    }

    /// What the session in a pane is kept under (`session_marks::key_of`), when the pane has one: what `focused_session_key` says of the pane in front, and what an agent's state is
    /// told to a snooze by (`session_sleep`).
    pub(in crate::workspace) fn pane_session_key(&self, pane_id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let pane = self.panes.get(&pane_id)?;
        let terminal = pane.terminal.read(cx);
        let id = terminal.session()?.trim();
        if id.is_empty() {
            return None;
        }
        // The Thread says who it is; an agent in its own screen says it through its hooks (`agent_name`, which is what its status says).
        let told_by = terminal.chat().map(|chat| chat.who.as_str()).filter(|who| !who.trim().is_empty());
        let said = terminal.status.as_ref().and_then(|status| status.agent.as_deref());
        let agent = told_by.or(terminal.agent_name()).or(said)?;
        Some(session_marks::key_of(agent, id))
    }

    /// Whether the pane in front is in a session that is at work: the list shows such a session as an agent that runs and no more among the
    /// earlier ones (`sessions_at_work`: the session of any pane that has not ended, and the ones gone back to from the list), so it has no row
    /// for a note until the pane has ended.
    fn focused_session_at_work(&self, cx: &gpui_kit::App) -> bool {
        let Some(pane) = self.tabs.get(self.active).and_then(|tab| self.panes.get(&tab.focused)) else {
            return false;
        };
        let at_work = self.sessions_at_work(cx);
        pane.terminal.read(cx).session().map(str::trim).is_some_and(|id| at_work.contains(&id))
    }

    /// The palette's `Session note`: the note of the session in the pane in front is typed in its row of the Sessions panel, which opens.
    /// A session that is not in the list (its agent has not written it down yet, or it is put away) has no row to write in, and the window
    /// says so; so does a list that is still being read.
    pub(in crate::workspace) fn session_note_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.focused_session_key(cx) else {
            cx.emit(WorkspaceEvent::Tell(tr!("This pane has no session yet to put a note on").to_string()));
            return;
        };
        self.card_open(super::View::Sessions, window, cx);
        let Some(root) = self.sessions_root() else { return };
        if self.cached_sessions(&root, cx).is_none() {
            cx.emit(WorkspaceEvent::Tell(tr!("The Sessions list is being read: try again in a moment").to_string()));
            return;
        }
        if !self.shown_earlier_rows(&root, cx).iter().any(|(item, _)| item.key == key) {
            let words = if self.focused_session_at_work(cx) {
                tr!("This session is running in its pane: its row takes a note when it has ended")
            } else {
                tr!("This session is not in the Sessions list yet: its agent has not saved it")
            };
            cx.emit(WorkspaceEvent::Tell(words.to_string()));
            return;
        }
        self.start_session_note(&key, window, cx);
    }
}
