//! The choice of what the Board shows (`view_filter`), in the header row of the Board: a `Filter` button that has a list under it of the projects, agents and Computers that the cards are of and of
//! the three lanes, each a row that a press (or Space) chooses and lets go of; what the view takes off the Board in words beside the button (`3 hidden`, and of them how many `need you`);
//! one `Clear` that lets everything go; and the views that the person keeps (`view_sets`): the one that stands is kept under a name, a kept one is recalled by a press, renamed and deleted.
//!
//! The button is there only where there is something to choose between (two projects, two agents) or a view stands, so that a person with one project and one agent sees no change. The list is a
//! popup of the kind that the crumbs of a file have, and the Board's keys are the list's while it is open: the arrows and J and K move the lit row, Space and Return choose it, `R` renames and
//! Delete takes away a kept view, Esc puts the list away and not the Board. What the rows are for what the Board has and what stands is data in and data out (`rows`, `stops`), so that a test
//! needs no window; the rest is the methods of the window.

use super::view_filter::{Facet, Hidden, Known, Lane, View};
use super::view_sets::{self, Change, Done, Saved};
use super::*;
use crate::design::{Form, Shaped};
use std::path::PathBuf;

/// How wide the list is, in points.
const WIDTH: f32 = 272.0;
/// The height of a row of the list: the height that the other lists of the window have (the files beside a crumb).
const ROW: f32 = 28.0;
/// The list is never taller than this, nor than the Board leaves it.
const LIST_MOST: f32 = 360.0;
/// The least height that the list keeps in a Board that is very short.
const LIST_LEAST: f32 = 160.0;
/// How far under the button the list stands.
const BELOW: f32 = 4.0;
/// The most letters of a name that a row says; a longer one is cut with an ellipsis.
const NAME_MOST: usize = 40;

/// The list, while it is open.
pub(super) struct Menu {
    /// The row that the keys are on, counted among the rows that can be chosen (`stops`).
    pub(super) row: usize,
    /// The name of a view that is being typed, in the place of the row that it is for.
    pub(super) naming: Option<Naming>,
    /// What the last recall could not bring back, or why a view was not kept: said under the rows until the list goes.
    pub(super) note: Option<String>,
    /// How far the rows are taken up: the list shows at most `LIST_MOST` points, and the lit row is brought into them (`reveal`).
    pub(super) scroll: ScrollHandle,
}

impl Menu {
    /// The list as it opens: on its first row, nothing being typed, nothing said.
    fn opened() -> Self {
        Menu { row: 0, naming: None, note: None, scroll: ScrollHandle::new() }
    }

    /// The row at `at` of the rows (the heads and the kept views among them) is brought into the list, by as little as it takes: a row that is in sight does not move it, and one above or below
    /// it is the first or the last that the list shows. Nothing before the list has been drawn once, since it is the last frame that says where the rows lie. The layout says where a row lies
    /// before the list is taken up, so where it is shown is that and how far the rows are taken up now: a row that was taken out of sight above is found there and brought back.
    fn reveal(&self, at: usize) {
        let Some(item) = self.scroll.bounds_for_item(at) else { return };
        let view = self.scroll.bounds();
        let offset = self.scroll.offset();
        let (top, bottom) = (item.top() + offset.y, item.bottom() + offset.y);
        let moved = if top < view.top() {
            view.top() - top
        } else if bottom > view.bottom() {
            view.bottom() - bottom
        } else {
            return;
        };
        self.scroll.set_offset(gpui_kit::point(offset.x, offset.y + moved));
    }
}

/// A name that is being typed: for the view that stands (`of` none) or for one that is kept (`of` its place).
pub(super) struct Naming {
    pub(super) field: Entity<crate::field::Field>,
    pub(super) of: Option<usize>,
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Row {
    /// The word over a kind of choice.
    Head(String),
    /// A value to choose, with how many cards have it; `on` when it is chosen.
    Pick { facet: Facet, key: String, name: String, cards: usize, on: bool },
    /// A view that is kept at `at`: a press brings it back.
    Kept { at: usize, name: String, count: usize },
    /// Keeps the view that stands under a name.
    Keep,
    /// Lets every choice go.
    Clear,
}

impl Row {
    /// Whether the keys can be on the row: a heading is not a row to choose.
    fn is_stop(&self) -> bool {
        !matches!(self, Row::Head(_))
    }
}

/// The rows of the list for what the Board has (`known`), what is chosen (`now`) and the views that are kept. A kind of choice with one value that is not chosen is left out, since there is
/// nothing to choose in it; the lanes are always there; the kept views and the way to keep one stand after them, and `Clear` ends the list while any choice stands.
pub(super) fn rows(known: &Known, now: &View, kept: &[Saved]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for (head, facet, values) in [(tr!("Project"), Facet::Project, &known.projects), (tr!("Computer"), Facet::Computer, &known.computers), (tr!("Agent"), Facet::Agent, &known.agents)] {
        if values.len() < 2 && !values.iter().any(|value| now.has(facet, &value.key)) {
            continue;
        }
        rows.push(Row::Head(head.to_string()));
        rows.extend(values.iter().map(|value| Row::Pick { facet, key: value.key.clone(), name: value.name.clone(), cards: value.cards, on: now.has(facet, &value.key) }));
    }
    rows.push(Row::Head(tr!("Status").to_string()));
    rows.extend(Lane::ALL.iter().map(|lane| Row::Pick {
        facet: Facet::Lane,
        key: lane.key().to_string(),
        name: lane.label().to_string(),
        cards: known.lanes[lane.index()],
        on: now.has(Facet::Lane, lane.key()),
    }));
    if !kept.is_empty() {
        rows.push(Row::Head(tr!("Saved views").to_string()));
        rows.extend(kept.iter().enumerate().map(|(at, set)| Row::Kept { at, name: set.name.clone(), count: set.count() }));
    }
    if !now.is_empty() {
        rows.push(Row::Keep);
        rows.push(Row::Clear);
    }
    rows
}

/// Where the rows that the keys can be on are, in `rows`.
pub(super) fn stops(rows: &[Row]) -> Vec<usize> {
    rows.iter().enumerate().filter(|(_, row)| row.is_stop()).map(|(at, _)| at).collect()
}

/// What the header says beside the button of what the view takes off the Board: how many cards are hidden and, of them, how many call for the person. Empty where nothing is hidden.
pub(super) fn hidden_words(hidden: &Hidden) -> (String, String) {
    let cards = if hidden.cards > 0 { tr_f!("{n} hidden", n = hidden.cards) } else { String::new() };
    let asking = if hidden.asking > 0 { tr_n!(hidden.asking, "{n} needs you", "{n} need you") } else { String::new() };
    (cards, asking)
}

impl Workspace {
    /// The choices that stand, as the last drawing of the Board found them (`board_layout`): the base of any change, so that a value that is gone is not carried on.
    fn view_standing(&self) -> Option<View> {
        self.overview.as_ref().map(|overview| overview.seen.borrow().now.clone())
    }

    /// Puts `view` in the place of the choices: the cards are laid out again, and the keys are on a card that is still there.
    fn view_put(&mut self, view: View, cx: &mut Context<Self>) {
        let Some(overview) = self.overview.as_mut() else { return };
        overview.view = view;
        self.view_seat(cx);
        cx.notify();
    }

    /// The keys' card is one that the Board still shows: the Board is laid out under the choices that stand, and a card that was taken off is let go of for the first card there is.
    pub(super) fn view_seat(&mut self, cx: &mut Context<Self>) {
        let agents = self.agents(cx);
        let laid = self.board_layout(&agents, cx);
        let lanes = trays::lanes_of(&laid.by_col);
        if let Some(overview) = self.overview.as_mut()
            && !laid.shows(overview.cursor)
        {
            overview.cursor = step_board(&lanes, overview.cursor, Way::Down);
        }
    }

    /// A value is chosen, or let go of when it was.
    pub(super) fn view_choose(&mut self, facet: Facet, key: &str, cx: &mut Context<Self>) {
        if let Some(now) = self.view_standing() {
            self.view_put(now.toggled(facet, key), cx);
        }
    }

    /// Every choice is let go of: the Board shows every card again.
    pub(super) fn view_clear(&mut self, cx: &mut Context<Self>) {
        if self.view_standing().is_some_and(|now| !now.is_empty()) {
            self.view_put(View::default(), cx);
        }
    }

    /// The list opens under the button, or goes away when it was open; the keyboard is the Board's, so that the list's keys are heard. Nothing where there is nothing to choose between.
    pub(super) fn view_menu_toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(overview) = self.overview.as_mut() else { return };
        if overview.menu.take().is_none() {
            let choice = {
                let seen = overview.seen.borrow();
                seen.known.offers_choice() || seen.on() || !overview.sets.sets.is_empty()
            };
            if !choice {
                return;
            }
            overview.menu = Some(Menu::opened());
        }
        let focus = overview.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The list goes away, and the keyboard is the Board's again.
    pub(super) fn view_menu_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(overview) = self.overview.as_mut()
            && overview.menu.take().is_some()
        {
            let focus = overview.focus.clone();
            window.focus(&focus, cx);
            cx.notify();
        }
    }

    /// The rows as they stand now, with the stops of the keys among them.
    fn view_menu_rows(&self) -> Vec<Row> {
        let Some(overview) = self.overview.as_ref() else { return Vec::new() };
        let seen = overview.seen.borrow();
        rows(&seen.known, &seen.now, &overview.sets.sets)
    }

    /// The row that the keys are on is the `stop`th of the rows that can be chosen (the pointer lights a row the same way).
    fn view_menu_point(&mut self, stop: usize, cx: &mut Context<Self>) {
        if let Some(menu) = self.overview.as_mut().and_then(|overview| overview.menu.as_mut())
            && menu.row != stop
        {
            menu.row = stop;
            cx.notify();
        }
    }

    /// The keys take the lit row to the `stop`th of the rows that can be chosen (`places` are where they lie among the rows), and the list shows it: a row below the 360 points that the list
    /// shows was lit and out of sight.
    fn view_menu_step(&mut self, stop: usize, places: &[usize], cx: &mut Context<Self>) {
        self.view_menu_point(stop, cx);
        if let (Some(menu), Some(&at)) = (self.overview.as_ref().and_then(|overview| overview.menu.as_ref()), places.get(stop)) {
            menu.reveal(at);
        }
    }

    /// Whether a name is being typed for a view: the keyboard is in the line that stands in the list over the Board, and `view_name_finish` gives it back.
    pub(super) fn view_naming(&self) -> bool {
        self.view_name_field().is_some()
    }

    /// The line that the name of a view is typed in, while one is (the keyboard of a script's `type` goes there).
    pub(in crate::workspace) fn view_name_field(&self) -> Option<Entity<crate::field::Field>> {
        self.overview.as_ref()?.menu.as_ref()?.naming.as_ref().map(|naming| naming.field.clone())
    }

    /// A row of the list is pressed: a value is chosen or let go of, a kept view is brought back, the standing view begins to be named, and the choices are cleared.
    pub(super) fn view_menu_press(&mut self, row: &Row, window: &mut Window, cx: &mut Context<Self>) {
        match row {
            Row::Pick { facet, key, .. } => self.view_choose(*facet, key, cx),
            Row::Kept { at, .. } => {
                // A name that was being typed is let go of first, which gives the keyboard back to the Board: the recall may put the list away, and a keyboard that was in its line would be nowhere.
                self.view_name_finish(false, window, cx);
                self.view_recall(*at, cx);
            }
            Row::Keep => self.view_name_begin(None, window, cx),
            Row::Clear => self.view_clear(cx),
            Row::Head(_) => {}
        }
    }

    /// Where the file of the views is written, where a window keeps its layout (none in a window that keeps nothing, unless a test has given it a file: `view_sets::kept_for_test`).
    pub(super) fn view_file(&self) -> Option<PathBuf> {
        if !self.persist && !view_sets::given_by_a_test() {
            return None;
        }
        view_sets::file_of(self.machine.as_deref())
    }

    /// A kept view is brought back as far as the Board has what it chose: the rest is let go of and said under the list, which then stays up to say it.
    pub(super) fn view_recall(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(overview) = self.overview.as_mut() else { return };
        let Some(set) = overview.sets.sets.get(at).cloned() else { return };
        let back = view_sets::recall(&set, &overview.seen.borrow().known);
        let said = (!back.gone.is_empty()).then(|| tr_f!("Not on the Board now: {names}", names = back.gone.join(", ")));
        if let Some(menu) = overview.menu.as_mut() {
            let stays = said.is_some();
            menu.note = said;
            if !stays {
                overview.menu = None;
            }
        }
        self.view_put(back.view, cx);
    }

    /// The name of a view begins to be typed: for the one that stands (`of` none), or for the kept one at `of`, which a rename changes. The field is in the place of the row, with a name in it.
    pub(super) fn view_name_begin(&mut self, of: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme;
        let Some(overview) = self.overview.as_mut() else { return };
        let Some(menu) = overview.menu.as_mut() else { return };
        let name = match of {
            Some(at) => match overview.sets.sets.get(at) {
                Some(set) => set.name.clone(),
                None => return,
            },
            None => overview.sets.fresh_name(tr!("View")),
        };
        let field = cx.new(|cx| {
            let mut field = crate::field::Field::new(tr!("View name"), theme, 12.5, window, cx);
            field.preset(&name, window, cx);
            field
        });
        field.update(cx, |field, cx| field.select_all(window, cx));
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        menu.note = None;
        menu.naming = Some(Naming { field, of });
        cx.notify();
    }

    /// The name that was typed is kept, or the typing is dropped (`keep` false): the keyboard is the Board's again. A name that cannot be kept (nothing in it, taken by another view, a list that is
    /// full) is said under the list and the typing goes on. The change is said by the names of the views and made in the file as it is now (`view_sets::Change`), since another window may have changed
    /// it since this one read it; the list of this window is what the file has after.
    pub(super) fn view_name_finish(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let file = self.view_file();
        let Some(overview) = self.overview.as_mut() else { return };
        let Some(menu) = overview.menu.as_mut() else { return };
        let Some(naming) = menu.naming.as_ref() else { return };
        let typed = naming.field.read(cx).text().to_string();
        let mut said: Option<String> = None;
        if keep {
            let standing = overview.seen.borrow().now.clone();
            let change = match naming.of {
                None => Some(Change::Keep { name: typed, view: standing.clone() }),
                Some(at) => overview.sets.sets.get(at).map(|set| Change::Rename { from: set.name.clone(), to: typed }),
            };
            match change.map(|change| overview.sets.change(file.as_deref(), &change)) {
                Some(Done::Made(Some(at))) => {
                    // The view that was just kept is the lit row, and the list shows it: it lies under the rows of the choices, which a long list has below its fold.
                    let all = rows(&overview.seen.borrow().known, &standing, &overview.sets.sets);
                    let kept = |row: &Row| matches!(row, Row::Kept { at: place, .. } if *place == at);
                    menu.row = all.iter().filter(|row| row.is_stop()).position(kept).unwrap_or(menu.row);
                    if let Some(place) = all.iter().position(kept) {
                        menu.reveal(place);
                    }
                }
                Some(Done::Full) => said = Some(tr_f!("{n} views are kept: delete one first", n = view_sets::MOST)),
                // The view that was being renamed is not kept any more, since another window let go of it: the typing is over, and the list shows what is kept now.
                Some(Done::Gone | Done::Made(None)) => {}
                Some(Done::Refused) | None => said = Some(tr!("That name is taken or has nothing in it").to_string()),
            }
        }
        if said.is_some() {
            menu.note = said;
            cx.notify();
            return;
        }
        menu.naming = None;
        let focus = overview.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// A name that is typed for the view that stands is let go of once no choice stands: the last was let go of by a press on its row or on `Clear`, or its value is not on the Board any more. The line of
    /// the name is drawn in the row that keeps the view (`Row::Keep`), which a Board with nothing chosen has no row for, so the keyboard would be in a line that nobody sees, where Return keeps nothing. The
    /// keyboard is the Board's again, as when Esc drops the name; the list and the Board stay. A rename stands in the row of its own view and goes on. Asked before each frame (`overview_settle`).
    pub(super) fn view_name_needs_a_choice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let for_the_view = self.overview.as_ref().is_some_and(|overview| {
            overview.menu.as_ref().and_then(|menu| menu.naming.as_ref()).is_some_and(|naming| naming.of.is_none()) && overview.seen.borrow().now.is_empty()
        });
        if for_the_view {
            self.view_name_finish(false, window, cx);
        }
    }

    /// The kept view at `at` is let go of, and the file says so. The view is let go of by its name, in the file as it is now: another window may have moved the views or let go of this one.
    pub(super) fn view_delete(&mut self, at: usize, cx: &mut Context<Self>) {
        let file = self.view_file();
        let Some(overview) = self.overview.as_mut() else { return };
        let Some(name) = overview.sets.sets.get(at).map(|set| set.name.clone()) else { return };
        overview.sets.change(file.as_deref(), &Change::Delete { name });
        if let Some(menu) = overview.menu.as_mut() {
            menu.note = None;
            menu.row = menu.row.saturating_sub(1);
        }
        cx.notify();
    }

    /// The keys of the Board while its list is open (`overview_key` asks first). Whether the key was taken. The arrows and J and K move the lit row, Space and Return choose it, `R` renames the
    /// kept view that is lit, Delete takes it away, Esc and `F` put the list away, and no other bare key reaches the Board under it; a key with Cmd, Ctrl or Alt is none of the list's.
    pub(super) fn view_menu_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(overview) = self.overview.as_ref() else { return false };
        let Some(menu) = overview.menu.as_ref() else { return false };
        let key = event.keystroke.key.as_str();
        let bare = !event.keystroke.modifiers.modified();
        // A name that is being typed: Return keeps it and Esc drops it; every other key is the field's.
        if menu.naming.is_some() {
            return match key {
                "enter" => {
                    cx.stop_propagation();
                    self.view_name_finish(true, window, cx);
                    true
                }
                "escape" => {
                    cx.stop_propagation();
                    self.view_name_finish(false, window, cx);
                    true
                }
                _ => false,
            };
        }
        if key == "escape" {
            cx.stop_propagation();
            self.view_menu_close(window, cx);
            return true;
        }
        // The list's keys are heard while the Board has the keyboard; a field over it has its own.
        if !overview.focus.is_focused(window) || !bare {
            return false;
        }
        let rows = self.view_menu_rows();
        let places = stops(&rows);
        let lit = menu.row.min(places.len().saturating_sub(1));
        cx.stop_propagation();
        match key {
            "up" | "k" if !places.is_empty() => self.view_menu_step((lit + places.len() - 1) % places.len(), &places, cx),
            "down" | "j" if !places.is_empty() => self.view_menu_step((lit + 1) % places.len(), &places, cx),
            "enter" | "space" => {
                if let Some(row) = places.get(lit).and_then(|&at| rows.get(at)).cloned() {
                    self.view_menu_press(&row, window, cx);
                }
            }
            "r" => {
                if let Some(Row::Kept { at, .. }) = places.get(lit).and_then(|&at| rows.get(at)).cloned() {
                    self.view_name_begin(Some(at), window, cx);
                }
            }
            "delete" | "backspace" => {
                if let Some(Row::Kept { at, .. }) = places.get(lit).and_then(|&at| rows.get(at)).cloned() {
                    self.view_delete(at, cx);
                }
            }
            "f" => self.view_menu_close(window, cx),
            _ => {}
        }
        true
    }

    /// The row of the header that holds the choice: the `Filter` button (with how many choices stand), what the view takes off the Board in words, and `Clear`. The list hangs under the button.
    /// Nothing where there is nothing to choose between and no view stands.
    pub(super) fn view_chips(&self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let Some(overview) = self.overview.as_ref() else { return Vec::new() };
        let seen = overview.seen.borrow().clone();
        if !seen.known.offers_choice() && !seen.on() && overview.sets.sets.is_empty() {
            return Vec::new();
        }
        let theme = self.theme;
        let open = overview.menu.is_some();
        let label = if seen.on() { format!("{} \u{b7} {}", tr!("Filter"), seen.now.count()) } else { tr!("Filter").to_string() };
        let kind = if seen.on() || open { widgets::Kind::Secondary } else { widgets::Kind::Quiet };
        let button = probe::named(
            widgets::button("overview-view", label, kind, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.view_menu_toggle(window, cx);
            })),
            || "overview-view".to_string(),
        );
        // The list is held by a zero-sized box at the button's foot, so that it moves with the button and the library fits it into the window.
        let held = div().relative().flex_none().child(button).children(self.view_menu_list(cx));
        let mut row = vec![held.into_any_element()];
        let (cards, asking) = hidden_words(&seen.hidden);
        if !cards.is_empty() {
            let words = div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(design::SM))
                .text_size(px(12.0))
                .child(div().min_w_0().truncate().text_color(theme.text_faint).child(SharedString::from(cards)))
                .children((!asking.is_empty()).then(|| div().flex_none().text_color(theme.warn).child(SharedString::from(asking))));
            row.push(probe::named(words, || "overview-view-hidden".to_string()).into_any_element());
        }
        if seen.on() {
            let clear = widgets::button("overview-view-clear", tr!("Clear"), widgets::Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.view_clear(cx);
            }));
            row.push(probe::named(clear, || "overview-view-clear".to_string()).into_any_element());
        }
        row
    }

    /// The list that is open, as a popup under the button: None while it is not open.
    fn view_menu_list(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let overview = self.overview.as_ref()?;
        let menu = overview.menu.as_ref()?;
        let theme = self.theme;
        let rows = self.view_menu_rows();
        let places = stops(&rows);
        let lit = places.get(menu.row.min(places.len().saturating_sub(1))).copied();
        // The words under the rows take the room of a row from them, so that the list with the words is as tall as the list without.
        let under = if menu.note.is_some() { ROW } else { 0.0 };
        let height = LIST_MOST.min(overview.room - trays::HEADER_H - ROW - under).max(LIST_LEAST);
        let naming = menu.naming.as_ref();
        let line = |at: usize| -> gpui_kit::Stateful<gpui_kit::Div> {
            div()
                .id(("overview-view-row", at))
                .flex_none()
                .w_full()
                .h(px(ROW))
                .px(px(design::SM))
                .flex()
                .items_center()
                .gap(px(design::SM))
                .shaped(Form::Chip)
                .text_size(px(12.5))
        };
        let elements: Vec<gpui_kit::AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(at, row)| {
                let stop = places.iter().position(|&place| place == at).unwrap_or(0);
                let lit_here = lit == Some(at);
                match row {
                    Row::Head(words) => probe::named(
                        div().flex_none().w_full().h(px(ROW)).px(px(design::SM)).flex().items_center().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(words.clone())),
                        move || format!("overview-view-head-{at}"),
                    )
                    .into_any_element(),
                    Row::Pick { name, cards, on, .. } => {
                        let (on, press) = (*on, row.clone());
                        let check = div().w(px(controls::ICON_SMALL)).flex_none().when(on, |check| check.child(glyph(assets::CHECK, controls::ICON_SMALL, theme.text)));
                        let shown = crate::graphemes::head(name, NAME_MOST).to_string();
                        probe::named(
                            line(at)
                                .cursor_pointer()
                                .text_color(if on { theme.text } else { theme.text_dim })
                                .when(lit_here, |row| row.bg(design::selected(&theme, Tone::Floating)))
                                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                    if *hovered {
                                        this.view_menu_point(stop, cx);
                                    }
                                }))
                                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.view_menu_press(&press, window, cx);
                                }))
                                .child(check)
                                .child(div().min_w_0().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().child(SharedString::from(shown)))
                                .child(div().flex_none().text_color(theme.text_faint).child(SharedString::from(cards.to_string()))),
                            move || format!("overview-view-pick-{stop}"),
                        )
                        .into_any_element()
                    }
                    Row::Kept { at: place, name, count } => {
                        let place = *place;
                        if let Some(field) = naming.filter(|naming| naming.of == Some(place)).map(|naming| naming.field.clone()) {
                            return probe::named(line(at).child(div().min_w_0().flex_1().child(field)), move || format!("overview-view-naming-{stop}")).into_any_element();
                        }
                        let press = row.clone();
                        let shown = crate::graphemes::head(name, NAME_MOST).to_string();
                        probe::named(
                            line(at)
                                .cursor_pointer()
                                .text_color(theme.text_dim)
                                .when(lit_here, |row| row.bg(design::selected(&theme, Tone::Floating)))
                                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                    if *hovered {
                                        this.view_menu_point(stop, cx);
                                    }
                                }))
                                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.view_menu_press(&press, window, cx);
                                }))
                                .child(div().min_w_0().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().child(SharedString::from(shown)))
                                .child(div().flex_none().text_color(theme.text_faint).child(SharedString::from(count.to_string())))
                                .child(probe::named(
                                    controls::small_button(("overview-view-rename", place), assets::PENCIL, theme)
                                        .tooltip(widgets::tip_for_icon(tr!("Rename"), None, theme))
                                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                            cx.stop_propagation();
                                            this.view_name_begin(Some(place), window, cx);
                                        })),
                                    move || format!("overview-view-rename-{place}"),
                                ))
                                .child(probe::named(
                                    controls::small_button(("overview-view-delete", place), assets::TRASH, theme)
                                        .tooltip(widgets::tip_for_icon(tr!("Delete"), None, theme))
                                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                            cx.stop_propagation();
                                            // A name that was being typed is for a place among the views, which a view taken away moves: it is let go of, and the keyboard is the Board's.
                                            this.view_name_finish(false, window, cx);
                                            this.view_delete(place, cx);
                                        })),
                                    move || format!("overview-view-delete-{place}"),
                                )),
                            move || format!("overview-view-kept-{stop}"),
                        )
                        .into_any_element()
                    }
                    Row::Keep => {
                        if let Some(field) = naming.filter(|naming| naming.of.is_none()).map(|naming| naming.field.clone()) {
                            return probe::named(line(at).child(div().min_w_0().flex_1().child(field)), move || format!("overview-view-naming-{stop}")).into_any_element();
                        }
                        let press = row.clone();
                        probe::named(
                            line(at)
                                .cursor_pointer()
                                .text_color(theme.text_dim)
                                .when(lit_here, |row| row.bg(design::selected(&theme, Tone::Floating)))
                                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                    if *hovered {
                                        this.view_menu_point(stop, cx);
                                    }
                                }))
                                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.view_menu_press(&press, window, cx);
                                }))
                                .child(div().min_w_0().flex_1().child(tr!("Save this view\u{2026}"))),
                            move || format!("overview-view-keep-{stop}"),
                        )
                        .into_any_element()
                    }
                    Row::Clear => {
                        let press = row.clone();
                        probe::named(
                            line(at)
                                .cursor_pointer()
                                .text_color(theme.text_dim)
                                .when(lit_here, |row| row.bg(design::selected(&theme, Tone::Floating)))
                                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                    if *hovered {
                                        this.view_menu_point(stop, cx);
                                    }
                                }))
                                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.view_menu_press(&press, window, cx);
                                }))
                                .child(div().min_w_0().flex_1().child(tr!("Clear filters"))),
                            move || format!("overview-view-clear-row-{stop}"),
                        )
                        .into_any_element()
                    }
                }
            })
            .collect();
        let note = menu.note.clone().map(|words| {
            probe::named(
                div().flex_none().px(px(design::SM)).py(px(6.0)).text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(words)),
                || "overview-view-note".to_string(),
            )
        });
        let list = div().id("overview-view-list").flex().flex_col().max_h(px(height)).overflow_y_scroll().track_scroll(&menu.scroll).children(elements);
        // The words stand under the rows and not among them: a list that has more rows than it shows would keep them below its fold, where nobody reads that a choice was not brought back.
        let card = widgets::card_of(theme, design::POP)
            .w(px(WIDTH))
            .p(px(design::HALF))
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(list)
            .children(note);
        let card = controls::mount(probe::named(card, || "overview-view-menu".to_string()), "overview-view-mount");
        let held = gpui_kit::deferred(gpui_kit::anchored().child(card).snap_to_window_with_margin(px(design::SM))).with_priority(crate::layers::Layer::PopupOver.level());
        Some(div().absolute().top(px(controls::HIT + BELOW)).left_0().size_0().child(held).into_any_element())
    }

    /// What puts the list away when the pointer is pressed anywhere else: a layer over the whole Board, under the list. None when no list is open.
    pub(super) fn view_menu_scrim(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        self.overview.as_ref()?.menu.as_ref()?;
        let put_away = |this: &mut Self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>| this.view_menu_close(window, cx);
        let scrim = div()
            .id("overview-view-scrim")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(put_away))
            .on_mouse_down(MouseButton::Right, cx.listener(put_away));
        Some(gpui_kit::deferred(probe::named(scrim, || "overview-view-scrim".to_string())).with_priority(crate::layers::Layer::Popup.level()).into_any_element())
    }
}

#[cfg(test)]
#[path = "view_menu_tests.rs"]
mod tests;
