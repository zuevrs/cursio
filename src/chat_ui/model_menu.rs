//! The menu that the chip of the model opens, in the shape of Cursor's: a short menu of rows (`Context`, `Effort`, `Model`), each with what
//! is on now and a chevron, and beside the row that is lit the list of what it chooses among, as the library's own menus have it. A pane that has no
//! room for the list beside the menu (`side_place`: the menu's width and the list's, so under some 540 points for the narrowest list and under some
//! 700 for the list of the models with its field) has it stand UNDER the lit row, over the rows below it, or ABOVE the row where there is no room
//! under it, and never over the row itself (`stand`, `fix84_menu_narrow`).
//!
//! `rows` is the plan as plain data (which rows an agent has, and what each says is on), so that every agent of `chat_options::fixtures` is
//! tested without a window. `ModelMenu` is the first menu, which the library has no item for: its submenu is a plain label and a chevron,
//! it cannot say what is on at the right of the row, and Escape closes the whole chain at once, where this closes the list first and the
//! menu next. The lists are the library's `PopupMenu` (`list_menu`), the same rows, check, field and frame as the menu of every other setting.
//! An agent that has ONE row to show has no menu of one row: its chip opens that list at once.
//!
//! Below a second hairline are the rows that the bar does not have at rest (`calm`, `Extra`): the other options, how full the context is, how much of the plan is
//! left and the buttons of plugins. A row of them either opens a list beside it as the rows above do (`How::List`) or does what it says and shuts the menu
//! (`How::Press`). Fast mode, how freely the agent acts and the door to the agent's settings are not rows of that kind: they are the three buttons of ONE fixed row over the
//! levels (`foot_row`, `Foot`), which a list that scrolls and a search never take away.
//!
//! An agent whose levels go from less to more (`effort_card::takes_a_card`) has no row of `Effort`: its levels stand UNDER the rows, after one
//! more hairline, as a block of the same panel (`block`, the owner's "Перенести внутрь меню", the second way of `design17_first_run_and_menu`,
//! as Synara's). The block is the body of what was a card beside the row (`effort_card`), and the panel is as wide as it needs. An agent whose
//! levels are not such an order keeps the row and its list.
//!
//! Under the tab of ANOTHER agent the foot is made by the same functions from what that agent said the last time (`next_foot`): its levels, and a choice is the word that its next Thread starts with. The
//! Thread's own foot is put aside while it stands (`Parked`) and comes back with its tab.

mod foot_row;
mod inside;
pub(in crate::chat_ui) mod next_foot;
mod repeats;
pub(in crate::chat_ui) use repeats::{chip_route, chip_route_for};
#[cfg(test)]
mod repeats_tests;
#[cfg(test)]
mod route_trace_tests;
#[cfg(test)]
mod route_words_tests;
#[cfg(test)]
mod dsh_rows_tests;
#[cfg(test)]
mod foot_words_tests;
mod stand;
mod tabs_view;

use super::agent_list::AgentsSource;
pub(in crate::chat_ui) use foot_row::{Foot, fixed_height, ordinary};
use foot_row::FootButton;
use super::effort_card::{self, Aim, CardEvent, EffortCard};
use super::*;
use crate::chat::setting_notes::{Called, WHAT_CONTEXT, WHAT_MODEL, WHAT_THINKING};
use inside::Inside;
use stand::{Flank, Stands};
use tabs_view::TabsEvent;
pub(super) use tabs_view::AgentTabs;
use gpui_kit::base::actions::{Cancel, Confirm, SelectDown, SelectLeft, SelectRight, SelectUp};
use gpui_kit::component::popover::Popover;
use gpui_kit::{Bounds, DismissEvent, Edges, ElementId, Focusable, MouseDownEvent, Pixels, RenderOnce, Task, anchored, canvas, deferred};
use std::rc::Rc;

/// What the first menu has a row for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Part {
    /// How big a window of what was said the model reads.
    Context,
    /// How much the model thinks.
    Effort,
    /// Which model.
    Model,
    /// Which agent the Thread is with (`agent_list`): the first row of the menu where the window can switch the agent. It is no row of `rows`, which is
    /// the plan of the agent's own settings; `ModelMenu` puts it at the top.
    Agent,
}

impl Part {
    /// What the row says it is.
    pub(super) fn label(self) -> &'static str {
        match self {
            Part::Context => tr!("Context"),
            Part::Effort => tr!("Effort"),
            Part::Model => tr!("Model"),
            Part::Agent => tr!("Agent"),
        }
    }

    /// What a script knows the row by: `chat-model-row-{probe}`.
    pub(super) fn probe(self) -> &'static str {
        match self {
            Part::Context => "context",
            Part::Effort => "effort",
            Part::Model => "model",
            Part::Agent => "agent",
        }
    }
}

/// A row of the first menu, and what is on now in the words that the agent has for it (nothing, where none of its values is on).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    pub(super) part: Part,
    pub(super) value: String,
}

/// The rows of the first menu of an agent, from the top: the window where it has a choice of it (more than one value), how much the model
/// thinks where it has levels, and the model, which is every agent that has a model to choose. None where the agent has nothing to choose,
/// and then the chip is a label (or the first menu, where a row below the second hairline is left: `opens_with`).
pub(super) fn rows(control: &chat_options::ModelControl) -> Vec<Row> {
    let mut rows = Vec::new();
    if let Some(context) = control.context.as_ref().filter(|context| context.rows.len() > 1) {
        let value = context.rows.iter().find(|row| row.current).map(|row| row.label.clone()).unwrap_or_default();
        rows.push(Row { part: Part::Context, value });
    }
    if !control.levels.is_empty() {
        // Where no level of the list is the one in use (a word that the agent never listed), the row says what the chip says: the agent's word for its default.
        let value = control.levels.iter().find(|level| level.current).map(|level| level.label.clone()).or_else(|| super::cards::level_words(control)).unwrap_or_default();
        rows.push(Row { part: Part::Effort, value });
    }
    // Fast mode is no part of the model's list: it is a button of the fixed row above the levels (`Foot::Fast`), so an agent with no model to choose has no row of it.
    if !control.rows.is_empty() {
        let value = control.rows.iter().find(|row| row.current).map_or_else(|| control.chip.clone(), |row| {
            // The first menu clips on the right. Keep the model first on spaced provider
            // paths, using the same sibling rules as the chip with room for the full name.
            if let Some((provider, model)) = row.title.split_once(" / ") {
                let compact = chat_options::chip_name(&row.title, &control.names(), row.title.chars().count());
                if compact == model.trim() || compact.strip_prefix(model.trim()).is_some_and(|tail| tail.starts_with(" · ")) {
                    return format!("{} · {}", model.trim(), provider.trim());
                }
            }
            if let Some(route) = repeats::chip_route_for(&control.rows, &row.value) {
                return format!("{} · {}", row.title, route.short);
            }
            row.title.clone()
        });
        rows.push(Row { part: Part::Model, value });
    }
    rows
}

/// What the first menu says in the block's place where the agent's own settings force the level of effort (`ModelControl::forced`, `build176_switch_keeps_the_picks` s3): the level in
/// the agent's own name for it, and under it where it is set. The menu has no row of Effort and no slider then (the control has no levels), and this one quiet line is all it says of it.
/// None where nothing is forced.
pub(super) fn quiet_line(control: &chat_options::ModelControl) -> Option<(String, String)> {
    control.forced.as_ref().map(|forced| (forced.name.clone(), forced.words.clone()))
}

/// What the chip of the model opens, for the rows that `rows` says: nothing, one list at once, or the first menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Opens {
    Nothing,
    List(Part),
    Menu,
}

pub(super) fn opens(rows: &[Row]) -> Opens {
    match rows {
        [] => Opens::Nothing,
        [only] => Opens::List(only.part),
        _ => Opens::Menu,
    }
}

/// What the chip opens when the menu also has `extras` rows below its second hairline: any of them makes it the first menu (a list of one
/// part has no room for them), and an agent that has none and nothing to choose keeps its chip a label.
pub(super) fn opens_with(rows: &[Row], extras: usize) -> Opens {
    if extras > 0 { Opens::Menu } else { opens(rows) }
}

/// What the chip opens in a Thread that the window can switch to another agent (`ChatView::chip_opens`; his A994 on b2224, b2257 and b2320): where more than one agent is ready (`tabbed`,
/// what the button of the chip last found: none before it was asked, which leaves the chip as it is on its own) an agent that has one list to show has the first menu with its row of tabs,
/// as every other agent has, and an agent with nothing to choose has it while the window wishes it opened (`wished`: the first menu opens by itself after a switch, for every agent), and is
/// a label again once it is shut. The rule that one list is a chip of its own gives way where the tabs are; where they are not (one agent is ready) it stands.
pub(super) fn opens_in_thread(own: Opens, tabbed: Option<bool>, wished: bool) -> Opens {
    match (own, tabbed) {
        (Opens::List(_), Some(true)) => Opens::Menu,
        (Opens::Nothing, Some(true)) if wished => Opens::Menu,
        (other, _) => other,
    }
}

/// What makes the list that opens beside a row.
type SideList = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;
/// What a press on a row does.
type PressDoes = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a row below the second hairline does.
#[derive(Clone)]
pub(super) enum How {
    /// A list beside the row, as the rows above have it, and how wide it is at least.
    List(SideList, f32),
    /// A press does it and the menu is done: a switch is turned over, a door is opened, a plugin runs.
    Press(PressDoes),
    /// A press turns Fast mode over, as the agent has it now (`ModelMenu::flip_fast`): the menu is done, and with Shift held it stays for what is chosen next.
    Fast,
}

/// A row below the second hairline (`calm::Lower`): what it says (`calm::row_words`) and what it does.
#[derive(Clone)]
pub(super) struct Extra {
    pub(super) words: calm::RowWords,
    pub(super) how: How,
    /// The button of the fixed row above the levels that the row is, where it is one (Fast mode, how freely the agent acts, the door to the agent's settings sheet): it stands in that row
    /// and not among the rows, and the rows that are not one come first in the list of extras, so that the arrows walk the menu in the order it is drawn.
    pub(super) foot: Option<Foot>,
}

/// How wide a list of levels or of window sizes is at least: their words are short.
const CHOICE_MENU_MIN: f32 = 180.0;
/// How near the edge of the window a list may come: the margin that a menu is kept inside the window by.
const EDGE: f32 = 4.0;
/// How wide the first menu is, whatever the agent says in it: the value of a row (a model's name) is cut with an ellipsis at the end, so
/// that the menu does not widen and narrow as the model is changed, and the lists beside it are always in the same place.
const PANEL: f32 = 264.0;
/// A Thread narrower than this has no room for the menu at the width it has: under it the menu, the block of the levels and the lists beside it are made as wide
/// as the pane's room (`room_of`, `build160_thread_narrow_rest` item 8); from here up they keep the widths and the places that `fix84_menu_narrow` and
/// `build43_effort_in_menu` gave them.
const NARROW: f32 = 300.0;
/// The least that the room of a pane under `NARROW` is taken to be: a pane that is measured at less (a sliver, or a frame that is not laid out yet) does not squeeze
/// the menu to nothing.
const SQUEEZED: f32 = 120.0;
/// How far a list stands from the first menu when it stands beside it.
const GAP_SIDE: f32 = 2.0;
/// How far the rows stand inside the first menu (its padding): a list that begins at the menu's left edge begins this far left of its row.
const PAD: f32 = 4.0;
/// How far over the top of its row the box that holds a list stands, so that the first line of the list (it has the same padding) is level with the row.
const REACH: f32 = 4.0;
/// How long the pointer rests on a row before its list opens, where motion is wanted: a pointer that is on its way to the list that is open
/// goes over the rows between and opens none of theirs. A press opens it at once.
pub(super) const REST: Duration = Duration::from_millis(140);

/// What the list of models lists for `query`, in the order it is drawn: the models the person starred stand first in their group (`model_stars`), and each row of the list has the star's place.
fn model_lines<'a>(control: &'a chat_options::ModelControl, query: &str, stars: Option<&model_stars::StarList>) -> Vec<model_search::Line<'a>> {
    let lines = model_search::plan(control, query);
    let starred = stars.map(|stars| stars.values()).unwrap_or_default();
    let lines = if starred.is_empty() { lines } else { model_stars::starred_first(lines, &starred) };
    // A catalogue of hundreds draws its first rows, the model in use and the starred ones, and says how many it left out (`model_search::capped`).
    let (mut lines, left) = model_search::capped(lines, &|row| row.current || starred.contains(&row.value));
    if left > 0 {
        lines.push(model_search::Line::More(left));
    }
    lines
}

/// How many presses of the arrow down walk the list of models to the model in use, where the list has a field and opens with that model far down it (`model_search::presses_to_in_use`):
/// a list that is not searched is short, and shows all of its rows.
fn in_use_walk(control: &chat_options::ModelControl, stars: Option<&model_stars::StarList>) -> Option<usize> {
    if !control.searchable {
        return None;
    }
    model_search::presses_to_in_use(&model_lines(control, "", stars))
}

/// What a list lists for what is typed in its field, as the rows of a library menu. The rows that are chosen are numbered from the first
/// (`chat-model-side-row-N`), whatever is among them (a label of a group, Fast mode); a row is also `chat-setting-{id}-{value}`.
#[allow(clippy::too_many_arguments)]
fn list_items(
    mut menu: PopupMenu,
    part: Part,
    control: &chat_options::ModelControl,
    query: &str,
    live: &LiveTheme,
    view: &WeakEntity<ChatView>,
    stars: Option<&model_stars::StarList>,
    card: Option<&dyn crate::vendors::VendorAcpQuirks>,
    most: f32,
    next: Option<&'static str>,
) -> PopupMenu {
    use model_search::Line;
    let lines = match part {
        Part::Model => model_lines(control, query, stars),
        Part::Effort => model_search::levels_plan(control),
        Part::Context => model_search::context_plan(control),
        // The list of agents is not made here (`agent_list`): this arm is only for the match to be whole.
        Part::Agent => Vec::new(),
    };
    let levels_id = control.levels_id.as_deref().unwrap_or("effort");
    let context_id = control.context.as_ref().map_or("context", |context| context.id.as_str());
    // The company of each model, read over ALL the rows of the agent and not over the ones a search leaves: a search that is down to the models of
    // one company must not lose the marks that told them apart (`model_marks::marks_for`).
    let all_marks = model_marks::marks_for(&control.rows);
    let has_marks = model_marks::any_mark(&all_marks);
    let marks: HashMap<&str, model_marks::Provider> = control.rows.iter().zip(all_marks).filter_map(|(row, mark)| Some((row.value.as_str(), mark?))).collect();
    // The names that two models of the agent share are told apart by the id after the name (`repeats`), read over all the rows for the same reason.
    let repeating = repeats::repeating(&control.rows);
    let mut place = 0;
    let mut chosen = |what: &'static str,
                      id: &str,
                      value: &str,
                      title: &str,
                      tip: Option<&str>,
                      current: bool,
                      thinks: bool,
                      lead: model_marks::Lead,
                      id_note: Option<repeats::Second>,
                      range: Option<&chat_options::ModelRange>,
                      starred: Option<&model_stars::StarList>| {
        place += 1;
        side_item(view, what, id, value, title, tip, current, thinks, lead, id_note, range, live.clone(), place - 1, starred, most, next)
    };
    for line in &lines {
        let item = match line {
            Line::Group(name) => quiet_label(name, format!("chat-model-group-{}", crate::probe::slug(name, || "group".to_string())), live.clone()),
            Line::Model(row) => {
                let lead = model_marks::lead_of(marks.get(row.value.as_str()).copied(), has_marks);
                chosen(WHAT_MODEL, &control.id, &row.value, &row.title, row.tip.as_deref(), row.current, row.thinks, lead, repeats::second_of(&repeating, row, card), control.range_of(&row.value), stars)
            }
            Line::Level(level) => chosen(WHAT_THINKING, levels_id, &level.value, &level.label, level.tip.as_deref(), level.current, false, model_marks::Lead::Nothing, None, None, None),
            Line::Context(row) => chosen(WHAT_CONTEXT, context_id, &row.value, &row.label, row.tip.as_deref(), row.current, false, model_marks::Lead::Nothing, None, None, None),
            Line::Note(note) => note_item(note, live.clone()),
            Line::Nothing => quiet_label(tr!("No model matches"), "chat-model-nothing".to_string(), live.clone()),
            Line::More(left) => quiet_label(&model_search::more_words(*left), "chat-model-more".to_string(), live.clone()),
        };
        menu = menu.item(item);
    }
    menu
}

/// A value of a list: the row of a setting's menu (`choice_row_element`), also known as the `place`th row that is chosen in the list. A row whose
/// name another row has too (`repeats`) says on a line under its name what tells it from the other, so that the two can be told apart.
#[allow(clippy::too_many_arguments)]
fn side_item(
    view: &WeakEntity<ChatView>,
    what: &'static str,
    id: &str,
    value: &str,
    title: &str,
    tip: Option<&str>,
    current: bool,
    thinks: bool,
    lead: model_marks::Lead,
    id_note: Option<repeats::Second>,
    range: Option<&chat_options::ModelRange>,
    live: LiveTheme,
    place: usize,
    stars: Option<&model_stars::StarList>,
    most: f32,
    next: Option<&'static str>,
) -> PopupMenuItem {
    let (view, id, value) = (view.clone(), id.to_string(), value.to_string());
    let called = Called { what, title: title.to_string() };
    crate::controls::menu_item(side_row(&view, &id, &value, title, tip, thinks, lead, id_note, range, live, place, stars, most))
        .checked(current)
        .on_click(move |_, _, cx| match next {
            // A level in the foot of another agent's tab: the word that its next Thread starts with, and nobody is asked.
            Some(agent) => {
                view.update(cx, |this, cx| this.start_effort(agent, value.clone(), cx)).ok();
            }
            None => {
                view.update(cx, |this, cx| this.set(id.clone(), value.clone(), Some(called.clone()), cx)).ok();
            }
        })
}

/// What a value's row draws, without the menu's item round it: the name, the second text where another row has the name too, the mark of the company, the brain, the levels of effort
/// that the agent says the model has (`range`, at the right end of the line) and the star. The library's list puts it in an item (`side_item`); the first menu's tab puts it in a line of
/// its own (`tabs_view`), so that the two lists look as one.
#[allow(clippy::too_many_arguments)]
fn side_row(
    view: &WeakEntity<ChatView>,
    id: &str,
    value: &str,
    title: &str,
    tip: Option<&str>,
    thinks: bool,
    lead: model_marks::Lead,
    id_note: Option<repeats::Second>,
    range: Option<&chat_options::ModelRange>,
    live: LiveTheme,
    place: usize,
    stars: Option<&model_stars::StarList>,
    most: f32,
) -> impl Fn(&mut Window, &mut App) -> gpui::Stateful<Div> + 'static {
    let (id, value) = (id.to_string(), value.to_string());
    let probe = id_note.as_ref().map(|_| format!("chat-menu-{id}-{}-id", crate::probe::slug(&value, || "value".to_string())));
    // The levels that the model says it has stand at the right end of its line, quiet, and the one that the agent recommends is said in the row's tooltip. The words are made once; the room
    // they take is taken off the name's each time the row is drawn, in the window's own font.
    let levels = range.map(|range| (SharedString::from(range.words()), range.recommended_line(), format!("chat-menu-{id}-{}-efforts", crate::probe::slug(&value, || "value".to_string()))));
    // Whether the card says that the row is only another spelling of a twin: its second text is in the quietest ink.
    let alias = id_note.as_ref().is_some_and(|second| second.quiet);
    let quiet = live;
    // The row is made each time it is drawn: the name is cut to the room of the row and the second text, which stands on a line of its own under the name, is
    // cut to the same room, both measured in the window's own font (`repeats::told`, `name_width`, `meta_width`, b920, b1889).
    let (title, tip) = (title.to_string(), tip.map(str::to_string));
    // The star of a row is a control of its own: its press is its own and never picks the model (`model_stars::with_star`).
    let star = stars.map(|stars| (stars.clone(), value.clone(), title.clone(), view.clone()));
    let (row_id, row_value) = (id.clone(), value.clone());
    move |window, cx| {
        // What the levels take of the line: their words and the gap before them.
        let spare = levels.as_ref().map_or(0.0, |(words, ..)| meta_width(window, words) + 2.0 * RANGE_GAP);
        let room = (name_room(most, !matches!(lead, model_marks::Lead::Nothing), thinks, star.is_some()) - spare).max(0.0);
        let told = repeats::told(&title, tip.as_deref(), &row_value, id_note.as_ref().map(|second| second.words.as_str()), room, &|text| name_width(window, text), &|text| meta_width(window, text));
        let under = match (&told.second, &probe) {
            (Some(words), Some(name)) => Some(SecondLine { words: SharedString::from(words.clone()), probe: name.clone(), ink: repeats::second_ink(&quiet.get(), alias) }),
            _ => None,
        };
        let trailing = levels.as_ref().map(|(words, _, probe)| Trailing { words: words.clone(), probe: probe.clone(), ink: quiet.get().text_dim });
        // The tooltip says the level that the agent recommends for the model after what it says of the row already.
        let tip_said = match (&told.tip, &levels) {
            (Some(said), Some((_, recommended, _))) => Some(format!("{said}\n{recommended}")),
            (None, Some((_, recommended, _))) => Some(recommended.clone()),
            (said, None) => said.clone(),
        };
        let row = choice_row_marked(&row_id, &row_value, &told.name.text, tip_said.as_deref(), thinks, lead, under, trailing, quiet.clone())(window, cx);
        let row = match &star {
            Some((stars, value, title, view)) => model_stars::with_star(row, stars, value, title, view, quiet.get()),
            None => row,
        };
        named(row, move || format!("chat-model-side-row-{place}"))
    }
}

/// How wide a text is in points at `size`, in the face of a row of a list (the window's own).
fn words_width(window: &Window, text: &str, size: f32) -> f32 {
    let run = window.text_style().to_run(text.len());
    f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width)
}

/// How wide a name is in points in the font of a row of a list (`MENU_WORDS`, the window's own face).
fn name_width(window: &Window, text: &str) -> f32 {
    words_width(window, text, MENU_WORDS)
}

/// How wide the second text of a row is in points (`META`, the small size of the ladder, the size that `choice_row_marked` draws it at).
fn meta_width(window: &Window, text: &str) -> f32 {
    words_width(window, text, META)
}

/// How wide the menu, or a list beside it, may be in a pane whose sides are `pane` (`Marks::pane_span`): the pane less the margin that is kept from each of its
/// edges, where the pane is under `NARROW`. None for any other pane, and for one that no frame has measured yet: no limit. The list that a chip of the bar opens by
/// itself (the mode's, an option's: `cards::mode_menu`, `cards::other_menu`) is held to it too (b973). The pane is measured in real points and the menus are laid out in points of
/// design (`scale::px` makes them real), so the pane is turned into design before it is held to `NARROW` and before the margin comes off it: at a larger interface size the room
/// would otherwise be counted too wide, and a menu in a narrow pane stood out of the window.
pub(super) fn room_of(pane: Option<(f32, f32)>) -> Option<f32> {
    let width = pane.map(|(left, right)| crate::scale::design(right - left))?;
    (width < NARROW).then(|| (width - 2.0 * EDGE).max(SQUEEZED))
}

/// `width`, kept within `room` where there is one.
pub(super) fn within(width: f32, room: Option<f32>) -> f32 {
    room.map_or(width, |room| width.min(room))
}

/// How wide the first menu's panel is: as wide as the block of the levels needs where there is one (`card`, and under a row of tabs where any tab has one), else `PANEL`, kept within the pane's `room`.
/// The menu draws itself at this width and its plan (`newroom::menus`) counts the lines of its fixed row at it, so there is one place that says it.
pub(super) fn panel_width(card: bool, room: Option<f32>) -> f32 {
    within(if card { effort_card::CARD_W + 8.0 } else { PANEL }, room)
}

/// A list that a row below the second hairline builds (`How::List`, which says how wide it asks to be) as it is, or, in a pane that has a `room`, as wide as that room at most:
/// the Mode list, the other settings', the context's and what is left each ask for 260 to 330 points of their own.
fn squeezed(list: SideList, width: f32, room: Option<f32>) -> SideList {
    match room {
        Some(room) => Rc::new(move |menu, window, cx| list(menu, window, cx).min_w(px(width.min(room))).max_w(px(room))),
        None => list,
    }
}

/// How far the levels of a model stand from what comes before them on its line: the gap that a row's own children are set apart by (`choice_row_marked`), which they have twice, for the
/// spacer that keeps them at the right end of the row stands between them and the name.
const RANGE_GAP: f32 = S2 - 2.0;

/// How many points the name has in a row of a list, at most (b920): a list is as wide as a list gets once a name is too long for it (`most`, `MODEL_MENU_MAX`, or the
/// room of a pane under 300: `room_of`), less what stands round the name in the row: the library's padding of the list and of its item, the place of the check and
/// the gap after it, the mark of the company, the brain and the star's place, each with the gap that follows it. The second text of a row is on a line of its own, so it is not
/// taken off: it has the same room (`repeats::told`).
fn name_room(most: f32, lead: bool, thinks: bool, star: bool) -> f32 {
    // The library's list edges (4 each side), its item's padding (8 each side), the check's place (12) and the gap after it (4).
    const LIBRARY: f32 = 2.0 * 4.0 + 2.0 * 8.0 + 12.0 + 4.0;
    // What a row's own children are set apart by (`choice_row_marked`), and how far from the next a name is kept so that a stroke never touches an edge.
    const GAP: f32 = S2 - 2.0;
    const SAFETY: f32 = 4.0;
    let mut room = most - LIBRARY - SAFETY;
    if lead {
        room -= crate::controls::ICON_SMALL + GAP;
    }
    if thinks {
        room -= BRAIN_SIZE + GAP;
    }
    if star {
        room -= model_stars::STAR_BOX + GAP;
    }
    room.max(0.0)
}

/// How wide the list of a part is at least. A list of models that is searched is as wide as it may be from the start, so that it does
/// not narrow and widen as words are typed; the lists of levels and of window sizes are short.
fn least_width(part: Part, control: &chat_options::ModelControl) -> f32 {
    match part {
        Part::Model if control.searchable => MODEL_MENU_MAX,
        Part::Model => MODEL_MENU_MIN,
        // Levels that have an order stand as a block under the rows of the first menu (`effort_card`), which is as wide as it is: where they are the
        // whole menu of a chip (the agent has no other row), their list is as wide.
        Part::Effort if effort_card::takes_a_card(control) => effort_card::CARD_W,
        Part::Context | Part::Effort => CHOICE_MENU_MIN,
        Part::Agent => agent_list::WIDTH,
    }
}

/// What the agent says of the model now, as the Thread's footer makes of it: what the first menu that is open is read against. It holds what the agent says its last turn ran at
/// too (`footer_ran`, as `ChatView::setup` makes the footer): a control made without it is another one than the menu was opened with, so the menu would take it for a change, put it in
/// the place of its own and lose the line that says which level ran (`chat-effort-ran`).
fn live_control(chat: &Entity<ChatView>, cx: &App) -> Option<chat_options::ModelControl> {
    let terminal = chat.read(cx).terminal.clone();
    let terminal = terminal.read(cx);
    let log = terminal.chat()?;
    let here = chat.read(cx).agent_is_here();
    let mut footer = chat_options::footer_ran(&log.who, &log.settings, log.folder_text_here(here).as_deref(), terminal.ran());
    footer.recommend(&log.recommended);
    footer.efforts(&log.efforts);
    footer.model
}

/// The setting that a list of `part` is made of: the agent's own list of its models, of its levels or of the sizes of the window (none for the list of the agents, which is another's).
fn setting_of(part: Part, control: &chat_options::ModelControl) -> Option<String> {
    match part {
        Part::Model => Some(control.id.clone()),
        Part::Effort => control.levels_id.clone(),
        Part::Context => control.context.as_ref().map(|context| context.id.clone()),
        Part::Agent => None,
    }
}

/// The values that the agent lists now for the setting `id`, as it says them (what a control is made of is no part of it, so that a list is read the same however its control was made).
fn listed_in(id: &str, chat: &Entity<ChatView>, cx: &App) -> Option<Vec<String>> {
    let terminal = chat.read(cx).terminal.clone();
    let log = terminal.read(cx).chat()?;
    log.settings.iter().find(|setting| setting.id == id).map(|setting| setting.choices.iter().map(|choice| choice.value.clone()).collect())
}

/// A list is made of what the agent said when it was opened. Where the agent says other values for its setting while it is open (an account that is switched, a session that is
/// loaded) a row of it would ask for a value that the agent no longer lists, and the engine leaves such a value alone: a press would do nothing. The list shuts instead, and the
/// next one that a hand opens is made of what the agent says now.
fn shut_for_other_lists(part: Part, control: &chat_options::ModelControl, view: &WeakEntity<ChatView>, cx: &mut Context<PopupMenu>) {
    let (Some(chat), Some(id)) = (view.upgrade(), setting_of(part, control)) else { return };
    let was = listed_in(&id, &chat, cx);
    cx.observe(&chat, move |_, chat, cx| {
        if listed_in(&id, &chat, cx) != was {
            cx.emit(DismissEvent);
        }
    })
    .detach();
}

/// The list of one part as a library menu: a long list of models has a field at its head to search it with, and Fast mode is its first
/// row (`model_search::plan`). It is the whole menu of a chip that has one row to show, and the list beside a row of the first menu.
pub(super) fn list_menu(
    part: Part,
    control: &chat_options::ModelControl,
    live: LiveTheme,
    view: &WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    list_menu_for(part, control, live, view, None)
}

/// The words of the quiet line under a tab that has models and no Effort row: the reason that its card gives (`why`), else, for an agent that a Thread has already heard (`heard_none`: it listed no
/// level), that it offered none, else that the settings are not known until a Thread of it opens. Nothing is made up: the second is what was heard and the third is what is not yet.
fn foot_words_of(why: Option<&'static str>, heard_none: bool) -> String {
    match (why, heard_none) {
        (Some(words), _) => tr!(words).to_string(),
        (None, true) => tr!("It offered no effort setting last time.").to_string(),
        (None, false) => tr!("Settings appear when a Thread opens.").to_string(),
    }
}

/// `list_menu`, for the foot of another agent's tab where `next` is the key of its card (`next_foot`): a choice in the list is the word that the agent's next Thread starts with, and no setting of the
/// Thread that is open is asked for or watched.
fn list_menu_for(
    part: Part,
    control: &chat_options::ModelControl,
    live: LiveTheme,
    view: &WeakEntity<ChatView>,
    next: Option<&'static str>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let control = Arc::new(control.clone());
    let view = view.clone();
    move |menu, window, cx| {
        if next.is_none() {
            shut_for_other_lists(part, &control, &view, cx);
        }
        // In a pane under 300 points the list is as wide as the pane's room, and its rows cut their words to it (`room_of`).
        let room = room_of(view.upgrade().and_then(|chat| chat.read(cx).rest.marks.pane_span()));
        let (least, most) = (within(least_width(part, &control), room), within(MODEL_MENU_MAX, room));
        if part != Part::Model {
            let menu = menu.min_w(px(least)).max_w(px(most)).max_h(px(360.0)).scrollable(true);
            return list_items(menu, part, &control, "", &live, &view, None, None, most, next);
        }
        let menu = menu.min_w(px(least)).max_w(px(most)).max_h(px(360.0)).scrollable(true);
        // The stars of the agent that this Thread is with, read once as the list is made: the rows are drawn from the same shared list, so a press shows at once.
        let stars = view.upgrade().and_then(|chat| chat.read(cx).stars_here(cx));
        // What the card of the agent says of the rows of its models, read once as the list is made (`VendorAcpQuirks::is_spelling_of_another`).
        let card = view.upgrade().and_then(|chat| chat.read(cx).model_card_here(cx));
        // A long list opens scrolled to the model in use where that is past its first rows, so that it is seen (the list is walked to it, `with_field`).
        let walk = in_use_walk(&control, stars.as_ref());
        let fill = {
            let (control, live, view) = (control.clone(), live.clone(), view.clone());
            move |menu: PopupMenu, query: &str| list_items(menu, part, &control, query, &live, &view, stars.as_ref(), card, most, next)
        };
        if control.searchable { model_search::with_field(menu, window, cx, live.clone(), view.clone(), walk, fill) } else { fill(menu, "") }
    }
}

/// How near the edge of the window the library keeps a popup it opens: its own margin, on every side (`gpui_base::popup`). A list that is as tall as the room between its chip and the edge of the pane
/// is pushed back from that edge, and so reaches into its chip (measured in a pane that is the whole window: four points into it, whether the list opens up or down, as the gap that a menu keeps
/// from its chip is four and the margin is eight), so a list held to the room is made that much shorter. Where the pane has a bar above it the list is shorter than it needs to be by the
/// bar's share of the margin, which nobody sees.
const LIBRARY_WINDOW_MARGIN: f32 = 8.0;

/// The one list that the model's chip opens at once where the agent has nothing else to show (`Opens::List`): `list_menu`, held to the room that the chip's menu was clamped to when the pane
/// has less than the 360 points of the list over the chip and under it (`ChatView::menu_clamped`, which the Thread was told before the library makes the panel), less the library's own margin
/// (`LIBRARY_WINDOW_MARGIN`), so that the list is cut there and scrolls, and the field of an empty Thread does not come down for it. The list that opens beside a row of the first menu is not held
/// to it, and the list of a failure card has no room to keep.
pub(super) fn chip_list_menu(
    part: Part,
    control: &chat_options::ModelControl,
    live: LiveTheme,
    view: &WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let (list, view) = (list_menu(part, control, live, view), view.clone());
    move |menu, window, cx| {
        let menu = list(menu, window, cx);
        match view.upgrade().and_then(|chat| chat.read(cx).open_limit()) {
            Some(limit) => menu.max_h(px((limit - LIBRARY_WINDOW_MARGIN).max(0.0))),
            None => menu,
        }
    }
}

/// The list of agents as the list that opens beside the row `Agent` (`agent_list::fill_menu`): what the window says of the agents now, and a pick told to the
/// Thread as `ChatEvent::PickAgent` (the window does the rest). The list is given its own menu.
fn agent_side(source: AgentsSource, live: LiveTheme, view: &WeakEntity<ChatView>) -> SideList {
    let view = view.clone();
    Rc::new(move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| -> PopupMenu {
        let Some(list) = source(cx) else { return menu };
        let pick: agent_list::PickAgent = {
            let view = view.clone();
            Rc::new(move |id: &str, alt: bool, window: &mut Window, cx: &mut App| {
                // Shift on a row is a look at what the agent would receive (`handoff_preview`): the card stands over the field and nothing is switched.
                let look = agent_list::looks_first(id, alt, window);
                view.update(cx, |_, cx| {
                    if look {
                        cx.emit(ChatEvent::HandoffPreview { switch: super::handoff_preview::Switch::asked(id), ask: super::handoff_preview::PreviewAsk::Open })
                    } else {
                        cx.emit(ChatEvent::PickAgent { id: id.to_string(), alt })
                    }
                })
                .ok();
            })
        };
        let menu = menu.max_h(px(360.0)).scrollable(true);
        // In a pane under 300 points the list is as wide as the pane's room (`room_of`), and the rows cut their words to it.
        let room = room_of(view.upgrade().and_then(|chat| chat.read(cx).rest.marks.pane_span()));
        agent_list::fill_menu_in(menu, &list, pick, live.get(), within(agent_list::WIDTH, room))
    })
}

impl ChatView {
    /// What the card of the agent that this Thread is with says of the rows of its models (`VendorAcpQuirks`). None where the agent is none of the cards: no row
    /// is quiet then.
    pub(super) fn model_card_here(&self, cx: &App) -> Option<&'static dyn crate::vendors::VendorAcpQuirks> {
        let who = &self.terminal.read(cx).chat()?.who;
        Some(crate::vendors::by_name(who)?.spec().acp_quirks)
    }
}

/// The list that is open beside a row.
struct Side {
    /// Which row of the first menu it belongs to.
    at: usize,
    menu: Entity<PopupMenu>,
    _dismissed: Subscription,
}

/// The Thread's own foot, put aside while the foot of another agent's tab stands in its place.
struct Parked {
    control: Arc<chat_options::ModelControl>,
    rows: Vec<Row>,
    extras: Rc<Vec<Extra>>,
    block: Option<Entity<EffortCard>>,
    block_events: Option<Subscription>,
}

/// The first menu: its rows, which one is lit, and the list that is open beside it. A row is numbered from the top: the rows of the parts
/// first, then the `extras` below the second hairline.
pub(super) struct ModelMenu {
    focus: FocusHandle,
    control: Arc<chat_options::ModelControl>,
    /// The rows of the parts. An agent that has a block for its levels has no row of `Effort` among them, and a Thread that can be switched to
    /// another agent has the row `Agent` first.
    rows: Vec<Row>,
    /// Where the list of agents comes from, where the window can switch the agent of this Thread (`agent_list`), and the agent the Thread was with when
    /// the row said its name last: the list is read again only when that changes, not at each draw.
    agents: Option<AgentsSource>,
    agent_who: String,
    extras: Rc<Vec<Extra>>,
    /// The levels of an agent that has an order for them (`effort_card::takes_a_card`), which stand under all the rows as one block of the panel:
    /// the body of the card that stood beside the row of `Effort`. It is made with the menu and lasts as long as the menu is open.
    block: Option<Entity<EffortCard>>,
    _block_events: Option<Subscription>,
    /// The agent whose foot stands under the lit tab where that is not the Thread's own (`light_foot`): the key and the name of its card. None while the Thread's own agent's tab is lit.
    next: Option<(&'static str, String)>,
    /// The Thread's own foot while another agent's stands in its place: it comes back with its tab (`restore_own`).
    parked: Option<Parked>,
    /// Nothing is known of the levels of the agent whose foot stands (`NextFoot::unknown`): one quiet line says that they appear when a Thread opens, on a tab that has models (a tab that has none says its own sentence and no second one).
    unknown: bool,
    /// The head, where more than one agent is ready (`agent_tabs`): the row of tabs, the field and the lit tab's models, above all the rows. The keyboard is in
    /// it (`in_head`) or in the rows; the rows are then without the row `Model`, which the lit tab's list is.
    head: Option<Entity<AgentTabs>>,
    in_head: bool,
    _head_events: Option<Subscription>,
    /// Whether the rows under the head are drawn: they are the Thread's own agent's (its access, its levels, its window), so they stand under its tab only; under the tab of another
    /// agent, the star or the plus the menu is as tall as the head's list is (it follows its rows, `AgentTabs::list`) and the plan of the menu is its tallest state.
    foot_shown: bool,
    /// The panel is as wide as the block of the levels needs under EVERY tab, once the Thread's own foot or the foot of another agent has a block: the row of tabs would move sideways each
    /// time the lit tab gained or lost its block, and the pointer that walks along the row would miss the next tab.
    wide: bool,
    live: LiveTheme,
    view: WeakEntity<ChatView>,
    /// The row that the pointer or the arrows are on. The list that is open is always the lit row's.
    lit: Option<usize>,
    side: Option<Side>,
    /// Where the rows were drawn last, and where the list was, for what a press that is outside of both means.
    bounds: Bounds<Pixels>,
    side_bounds: Bounds<Pixels>,
    /// The pointer resting on a row, for as long as the list of that row is not open yet.
    _rest: Option<Task<()>>,
    /// The list that the keys opened is waiting to have its first row lit: it is not drawn yet, and an action reaches only what has been
    /// drawn, so the next draw (`render`) asks for it.
    light_first: bool,
    /// Where the menu first stood sideways, for as long as it is open (`inside::keep`): the chip that it opens over is as wide as the words it shows, and the menu does not follow it
    /// when a level of the effort that is worded longer or shorter is chosen.
    kept: inside::Kept,
    /// A choice was made with Shift held (`TabsEvent::Kept`): the menu was left open on purpose, and where what the agent says then has other parts than the menu was made for, it is made again
    /// (`shut_for_new_shape`) and not only shut.
    stay: bool,
    /// Shift and Return came while the keyboard is in the rows: what Return does next leaves the menu where it is (`keep_the_next`), as it does where the head's field has the keyboard.
    keep_row: bool,
    /// What hears the Tab key before any key binding does (`tab_chooses`): it lives as long as the menu.
    _tab: Subscription,
}

impl EventEmitter<DismissEvent> for ModelMenu {}

impl ChatView {
    /// The first menu is to open again by itself, once, when the chip is drawn, with the keyboard in it as a key opens it: it shut because what the agent says now has other parts than it was made for, after a
    /// choice that was made to be followed by others (`TabsEvent::Kept`). Where the Thread has gone elsewhere by then the wish is no use and goes with the chip's next draw (`Wish`).
    fn menu_again(&self) {
        self.row.model_by_key.set(true);
        self.want_model_menu();
    }
}

impl Focusable for ModelMenu {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match (&self.head, self.in_head) {
            // The keyboard is in the head's field while the head is where the menu is: what is typed there is searched.
            (Some(head), true) => head.read(cx).focus_handle(cx),
            _ => self.focus.clone(),
        }
    }
}

impl ModelMenu {
    /// `list_rows` is how many rows tall the head's list is made where the menu was planned for fewer than the agent lists (`newroom::menu_fit`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        control: Arc<chat_options::ModelControl>,
        extras: Rc<Vec<Extra>>,
        agents: Option<AgentsSource>,
        list_rows: Option<usize>,
        live: LiveTheme,
        view: WeakEntity<ChatView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let list = agents.as_ref().and_then(|source| source(cx));
        // Where more than one agent is ready the menu has a head of tabs (`agent_tabs`): the lit tab's models stand in the place of the row `Model`, for every agent.
        let tabs = list.as_ref().and_then(agent_tabs::tabs);
        let mut rows = agent_tabs::rows_for(&control, tabs.is_some());
        // The row of the agent is the first of all: it says who the Thread is with, and its list is the one that switches it. A menu with the row of tabs has no such row (the
        // owner's A871: `All agents` said the tab row again): the tabs are the agents, and the `+` tab has what they have no place for.
        let mut agent_who = String::new();
        if let Some(list) = list {
            if tabs.is_none() {
                rows.insert(0, Row { part: Part::Agent, value: list.current });
            }
            agent_who = view.upgrade().and_then(|chat| chat.read(cx).terminal.read(cx).chat().map(|log| log.who.clone())).unwrap_or_default();
        }
        // Levels that go from less to more stand under the rows as a slider and are no row: the plan (`rows`) says Effort, and the menu leaves it out.
        let (block, _block_events) = Self::levels_block(&control, Aim::Thread, &live, &view, window, cx);
        if block.is_some() {
            rows.retain(|row| row.part != Part::Effort);
        }
        let (head, _head_events) = match tabs {
            Some(tabs) => {
                let head = cx.new(|cx| AgentTabs::new(tabs, control.clone(), live.clone(), view.clone(), list_rows, window, cx));
                let events = cx.subscribe_in(&head, window, |this: &mut Self, _, event: &TabsEvent, window, cx| this.head_event(event, window, cx));
                (Some(head), Some(events))
            }
            None => (None, None),
        };
        // Tab is Return's twin (`build96`, t9): the action that Return makes is made from where the keyboard is, in a row, in a list or in the field
        // that searches one, and Tab does nothing else. It is asked for before the key bindings are, as the library binds Tab (to indent a line, to
        // walk the keyboard on) and would use the key up first. A modifier makes it another key, which is not touched.
        let (mine, this) = (window.window_handle(), cx.weak_entity());
        // Shift and Return is Return as well, with a hand that stays: the choice is made once and the menu stays (`AgentTabs::press`). It is the menu's only while the menu has the keyboard; in the Thread's
        // field the key is the field's, and no other modifier makes it this one.
        let tab = cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            let held = key.modifiers;
            let kept = key.key == "enter" && held.shift && !held.control && !held.alt && !held.platform && !held.function;
            if (!kept && (key.key != "tab" || held.modified())) || window.window_handle() != mine {
                return;
            }
            let Ok(focus) = this.read_with(cx, |menu, _| menu.focus.clone()) else { return };
            if focus.contains_focused(window, cx) {
                cx.stop_propagation();
                if kept {
                    this.update(cx, |menu, cx| menu.keep_the_next(window, cx)).ok();
                }
                window.dispatch_action(Box::new(Confirm { secondary: false }), cx);
            }
        });
        ModelMenu {
            focus: cx.focus_handle(),
            control,
            rows,
            agents,
            agent_who,
            extras,
            block,
            _block_events,
            next: None,
            parked: None,
            unknown: false,
            in_head: head.is_some(),
            head,
            _head_events,
            foot_shown: true,
            wide: false,
            live,
            view,
            lit: None,
            side: None,
            bounds: Bounds::default(),
            side_bounds: Bounds::default(),
            _rest: None,
            light_first: false,
            kept: Default::default(),
            stay: false,
            keep_row: false,
            _tab: tab,
        }
    }

    /// Shift and Return came while the menu has the keyboard: where the head's field has it, the choice that Return makes next leaves the menu where it is.
    fn keep_the_next(&mut self, window: &Window, cx: &mut Context<Self>) {
        // In a row of the menu (not in the head's field, not in a list that is open beside a row, which has its own Shift): what Return does next is kept.
        if (self.head.is_none() || !self.in_head) && self.side.is_none() {
            self.keep_row = true;
        }
        if let Some(head) = self.head.clone().filter(|_| self.in_head) {
            head.update(cx, |head, cx| head.keep_the_next(window, cx));
        }
    }

    /// The menu cannot go on as it is, for what the agent lists now has other parts than it was made for: it shuts, and the next one is made of what the agent says now. A menu that was left open by a
    /// choice made with Shift held is asked for again at once, so that the choice of the model is followed by the choice of its levels and its mode where the person was.
    fn shut_for_new_shape(&mut self, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        if self.stay {
            // After the shutting is told: the wish is for the menu that is drawn next, and the Thread may be in the middle of an update of its own where this is called.
            let view = self.view.clone();
            cx.defer(move |cx| {
                if let Some(chat) = view.upgrade() {
                    chat.update(cx, |chat, cx| {
                        chat.menu_again();
                        cx.notify();
                    });
                }
            });
        }
    }

    /// Says what is on now in each row again, from the agent's settings as they are at this draw: a choice that is made on the block of the
    /// levels leaves the menu open (so that the choice and the show of the top stop are seen), and a choice in a list of the agent's own can
    /// change what a row says as well. Only the values change: the rows are the same ones while the menu is open (where the agent lists other parts the menu shuts).
    fn read_values(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The foot of another agent's tab is made of what that agent said, and is read on its own (`read_next`).
        if self.next.is_some() {
            self.read_next(window, cx);
            return;
        }
        let Some(chat) = self.view.upgrade() else { return };
        let Some(live) = live_control(&chat, cx) else { return };
        // The block was made for levels that go from less to more. Where the agent lists others now (two of them, none, or no order) it has no track to show, and the row that
        // such levels have is not in this menu: the menu shuts rather than keep a rule over nothing, and the next one is made of what the agent says now.
        if self.block.is_some() && !effort_card::takes_a_card(&live) {
            self.shut_for_new_shape(cx);
            return;
        }
        // A list that a hand opens from now on is made of what the agent says now (one that is open shuts itself where that is other lists: `shut_for_other_lists`).
        if *self.control != live {
            self.control = Arc::new(live.clone());
        }
        let Some(log) = chat.read(cx).terminal.read(cx).chat() else { return };
        let mut fresh = agent_tabs::rows_for(&live, self.head.is_some());
        if self.block.is_some() {
            fresh.retain(|row| row.part != Part::Effort);
        }
        if self.rows.first().is_some_and(|row| row.part == Part::Agent) {
            // The agent can change while the menu is open (a pick in an empty Thread switches the pane): the name is read again then, and the row stays.
            let mut name = self.rows[0].value.clone();
            if log.who != self.agent_who {
                if let Some(list) = self.agents.as_ref().and_then(|source| source(cx)) {
                    name = list.current;
                }
                self.agent_who = log.who.clone();
            }
            fresh.insert(0, Row { part: Part::Agent, value: name });
        }
        if fresh.len() == self.rows.len() && fresh.iter().zip(&self.rows).all(|(now, was)| now.part == was.part) {
            self.rows = fresh;
        } else {
            // The agent lists other parts now (levels that went or came, a choice of the window that went or came): a row that is left would open a list that the agent no longer has,
            // and a part that has no row cannot be reached from this menu. The menu shuts, and the next one is made of what the agent says now.
            self.shut_for_new_shape(cx);
            return;
        }
        // The head's own list says what the agent says now, too.
        if let Some(head) = self.head.clone() {
            head.update(cx, |head, cx| head.set_control(&live, cx));
        }
    }

    /// The block of the levels where they go from less to more (`effort_card::takes_a_card`): its card for `aim`, and what the card says to the menu. None for levels that have no such order.
    fn levels_block(
        control: &chat_options::ModelControl,
        aim: Aim,
        live: &LiveTheme,
        view: &WeakEntity<ChatView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Option<Entity<EffortCard>>, Option<Subscription>) {
        if !effort_card::takes_a_card(control) {
            return (None, None);
        }
        let (card_view, card_live, stops) = (view.clone(), live.clone(), control.levels.len());
        let card = cx.new(|cx| EffortCard::new(card_view, card_live, stops, aim, cx));
        let events = cx.subscribe_in(&card, window, |this: &mut Self, _, event: &CardEvent, window, cx| match event {
            // Return: the choice is made and the whole menu is done, as it is on a row of a list.
            CardEvent::Done => cx.emit(DismissEvent),
            // Up or Down: the keyboard goes back to the rows, and the lit row is the next one in that direction.
            CardEvent::Walk(step) => {
                this.focus.focus(window, cx);
                this.walk(*step, window, cx);
            }
        });
        (Some(card), Some(events))
    }

    /// The tab that is lit changed (`TabsEvent::Lit`): under the Thread's own agent's tab stands the Thread's own foot, under another agent's what that agent said last (`next_foot`), and under the
    /// star, the `+` and the tab of an agent that is no card none. The Thread's own foot is put aside for the other tabs and comes back with its own.
    fn light_foot(&mut self, own: bool, who: Option<&agent_tabs::Who>, window: &mut Window, cx: &mut Context<Self>) {
        if own {
            self.foot_shown = true;
            self.restore_own();
            return;
        }
        let Some((key, who)) = who.and_then(|who| Some((who.key?, who))) else {
            self.foot_shown = false;
            return;
        };
        self.foot_shown = true;
        self.next = Some((key, who.name.clone()));
        self.make_next(window, cx);
    }

    /// What the quiet line under the lit tab's models says (`unknown`): why the agent has no Effort row where its card says so (`MenuNotes::no_effort`: Cursor Agent, Gemini CLI, Devin, Droid), else
    /// that it offered none the last time a Thread of it opened, else that its settings appear when a Thread opens.
    fn foot_words(&self) -> SharedString {
        let key = self.next.as_ref().map(|(key, _)| *key);
        let why = key.and_then(crate::vendors::by_key).and_then(|vendor| vendor.spec().menu_notes().no_effort);
        let heard_none = key.is_some_and(|key| matches!(crate::small_jobs::levels_of(key), Some(None)));
        SharedString::from(foot_words_of(why, heard_none))
    }

    /// The Thread's own foot comes back where its tab is lit again.
    fn restore_own(&mut self) {
        self.next = None;
        self.unknown = false;
        if let Some(own) = self.parked.take() {
            self.control = own.control;
            self.rows = own.rows;
            self.extras = own.extras;
            self.block = own.block;
            self._block_events = own.block_events;
        }
    }

    /// The foot of the agent whose tab is lit, made from what it said last (`ChatView::next_foot`) by the plan that makes the Thread's own: its rows, the block of its levels where they go from less to
    /// more, and the one quiet line where nothing is known of them. The Thread's own is put aside the first time.
    fn make_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((key, name)) = self.next.clone() else { return };
        let Some(chat) = self.view.upgrade() else { return };
        let foot = chat.read(cx).next_foot(key, &name, cx);
        if self.parked.is_none() {
            self.parked = Some(Parked {
                control: self.control.clone(),
                rows: std::mem::take(&mut self.rows),
                extras: self.extras.clone(),
                block: self.block.take(),
                block_events: self._block_events.take(),
            });
        }
        let mut rows = agent_tabs::rows_for(&foot.control, true);
        let (block, events) = Self::levels_block(&foot.control, Aim::Next { key, name }, &self.live, &self.view, window, cx);
        if block.is_some() {
            rows.retain(|row| row.part != Part::Effort);
        }
        self.rows = rows;
        self.extras = Rc::new(Vec::new());
        self.block = block;
        self._block_events = events;
        self.unknown = foot.unknown;
        self.control = Arc::new(foot.control);
    }

    /// Says what the foot of the lit agent says now (a level was chosen, a Thread or a read said more of the agent): where its shape is the one that was made the values are changed in place, as a
    /// card that is open keeps its hand, and where it is another the foot is made again.
    fn read_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((key, name)) = self.next.clone() else { return };
        let Some(chat) = self.view.upgrade() else { return };
        let foot = chat.read(cx).next_foot(key, &name, cx);
        if *self.control == foot.control && self.unknown == foot.unknown {
            return;
        }
        let card = effort_card::takes_a_card(&foot.control);
        let mut rows = agent_tabs::rows_for(&foot.control, true);
        if card {
            rows.retain(|row| row.part != Part::Effort);
        }
        let same = card == self.block.is_some()
            && self.control.levels.len() == foot.control.levels.len()
            && rows.len() == self.rows.len()
            && rows.iter().zip(&self.rows).all(|(now, was)| now.part == was.part);
        if same {
            self.rows = rows;
            self.unknown = foot.unknown;
            self.control = Arc::new(foot.control);
        } else {
            self.make_next(window, cx);
        }
    }

    /// How many places the arrows walk to in all: the rows of the parts, then the rows below the second hairline, then the block of the levels
    /// where the agent has one, which is ONE place however many stops it has (its own keys move the handle).
    fn count(&self) -> usize {
        self.rows.len() + self.extras.len() + usize::from(self.block.is_some())
    }

    /// The place of the block of the levels among the places that the arrows walk to: the last, under all the rows.
    fn block_at(&self) -> Option<usize> {
        self.block.as_ref().map(|_| self.rows.len() + self.extras.len())
    }

    /// The row `at` as a row below the second hairline, where it is one.
    fn extra_at(&self, at: usize) -> Option<&Extra> {
        at.checked_sub(self.rows.len()).and_then(|place| self.extras.get(place))
    }

    /// The part that row `at` is the list of, where it is one of the first rows.
    fn part_at(&self, at: usize) -> Option<Part> {
        self.rows.get(at).map(|row| row.part)
    }

    /// Whether row `at` is the row of the model in the Thread of omp, where it opens omp's model window and no list (`build72_omp_windows_2` q1):
    /// the window has the models, what omp says of each and the roles, and the menu keeps the other rows (the levels, the window, the mode). A menu with the row of tabs has no
    /// such row, as the tab lists the models (`agent_tabs::rows_for`), so only a menu with no tabs, where omp is the one agent ready, comes here.
    fn opens_the_model_window(&self, at: usize, cx: &App) -> bool {
        self.part_at(at) == Some(Part::Model) && self.view.upgrade().is_some_and(|view| view.read(cx).is_omp_thread(cx))
    }

    /// How wide the list of row `at` is at least.
    fn list_width(&self, at: usize) -> f32 {
        match (self.part_at(at), self.extra_at(at)) {
            (Some(part), _) => least_width(part, &self.control),
            (None, Some(Extra { how: How::List(_, width), .. })) => *width,
            _ => CHOICE_MENU_MIN,
        }
    }

    /// The row of the mode is lit and its list is open with the keyboard in it, the way the key of the access opens this menu. A menu that has no such row stays as it opened.
    fn open_the_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = self.extras.iter().position(|extra| extra.words.key == "mode") {
            self.open_side(self.rows.len() + place, true, window, cx);
        }
    }

    /// Opens the list of row `at`, and shuts the one that was open. `keys` takes the keyboard into it (Right, Return), where a pointer
    /// that rests on a row leaves the keyboard where it was. A row that has no list (a press) only shuts the one that was open.
    fn open_side(&mut self, at: usize, keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        self._rest = None;
        if keys {
            self.leave_head(window, cx);
        } else {
            self.unlight_head(cx);
        }
        self.lit = Some(at);
        // The row of the model in the Thread of omp has no list: a press opens the window of models.
        if self.opens_the_model_window(at, cx) {
            self.close_side(window, cx);
            cx.notify();
            return;
        }
        // The room of a pane under 300 points (`room_of`): the lists of the rows below the second hairline build their own widths, so each is kept within it here.
        let room = room_of(self.view.upgrade().and_then(|view| view.read(cx).rest.marks.pane_span()));
        let build: SideList = match (self.part_at(at), self.extra_at(at)) {
            (Some(Part::Agent), _) => match &self.agents {
                Some(source) => agent_side(source.clone(), self.live.clone(), &self.view),
                None => {
                    self.close_side(window, cx);
                    cx.notify();
                    return;
                }
            },
            (Some(part), _) => Rc::new(list_menu_for(part, &self.control, self.live.clone(), &self.view, self.next.as_ref().map(|(key, _)| *key))),
            (None, Some(Extra { how: How::List(menu, width), .. })) => squeezed(menu.clone(), *width, room),
            _ => {
                self.close_side(window, cx);
                cx.notify();
                return;
            }
        };
        if self.side.as_ref().is_none_or(|side| side.at != at) {
            let menu = crate::controls::build_menu(window, cx, None, move |menu, window, cx| build(menu, window, cx));
            let dismissed = cx.subscribe_in(&menu, window, |this: &mut Self, _, _: &DismissEvent, window, cx| this.side_dismissed(window, cx));
            self.side = Some(Side { at, menu, _dismissed: dismissed });
            self.side_bounds = Bounds::default();
        }
        if keys {
            self.take_keys(window, cx);
        }
        cx.notify();
    }

    /// The keyboard's place in the field that searches the list that is open, where that list has one.
    fn search_focus(&self, cx: &App) -> Option<FocusHandle> {
        let side = self.side.as_ref()?;
        if self.part_at(side.at) != Some(Part::Model) || !self.control.searchable {
            return None;
        }
        let field = self.view.upgrade()?.read(cx).model_search.clone()?.upgrade()?;
        Some(field.read(cx).focus.clone())
    }

    /// Takes the keyboard into the list that is open: a list that has a field to search in has it there, for what is typed, and any other
    /// list has its first row lit.
    fn take_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.side.as_ref().map(|side| side.menu.clone()) else { return };
        match self.search_focus(cx) {
            Some(focus) => focus.focus(window, cx),
            None => {
                menu.focus_handle(cx).focus(window, cx);
                // A list of models that walks itself to the model in use has that row lit by the walk (`list_menu`), and the first would be one press too many.
                let stars = self.view.upgrade().and_then(|chat| chat.read(cx).stars_here(cx));
                let walks = self.side.as_ref().is_some_and(|side| self.part_at(side.at) == Some(Part::Model)) && in_use_walk(&self.control, stars.as_ref()).is_some();
                self.light_first = !walks;
            }
        }
    }

    /// The block of the levels is the place the arrows came to (or that the pointer rests on): the list of a row is shut, the block is lit as a
    /// place (no row is) and, where `keys` says the keyboard is wanted there, it has the keyboard, with the ring of its focus drawn round the
    /// track: Left, Right, Home and End move the handle, Return ends the menu, Up and Down leave it for the rows.
    fn hold_block(&mut self, keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        self._rest = None;
        if keys {
            self.leave_head(window, cx);
        } else {
            self.unlight_head(cx);
        }
        self.lit = self.block_at();
        self.close_side(window, cx);
        if keys && let Some(block) = self.block.clone() {
            block.update(cx, |block, cx| block.hold(cx));
            block.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    /// Shuts the list, and the keyboard is the first menu's again.
    fn close_side(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.side.take().is_some() {
            self.side_bounds = Bounds::default();
            self.home(window, cx);
            cx.notify();
        }
    }

    /// The keyboard is the menu's own again: in the head's field where the keyboard is in the head, else on the menu's rows.
    fn home(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = Focusable::focus_handle(self, cx);
        focus.focus(window, cx);
    }

    /// The pointer is on a row of the menu: no row of the head's list is lit, and the keyboard stays where it was. A pointer that rests on a row never moves it, and in a Thread
    /// that has said nothing the menu opens under the pointer, because the field drops to make room: the field of the head must still hear what is typed.
    fn unlight_head(&mut self, cx: &mut Context<Self>) {
        if let Some(head) = self.head.clone() {
            head.update(cx, |head, cx| head.leave(cx));
        }
    }

    /// The keyboard leaves the head for the menu's rows (a key takes it to a row, a list or the block of the levels): no row of the head's list is lit.
    fn leave_head(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.in_head) {
            return;
        }
        if let Some(head) = self.head.clone() {
            head.update(cx, |head, cx| head.leave(cx));
        }
        self.focus.focus(window, cx);
    }

    /// What the head tells the menu (`tabs_view`).
    fn head_event(&mut self, event: &TabsEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            TabsEvent::Done => cx.emit(DismissEvent),
            // A choice with Shift held: the menu stays, and what the agent says of the model now is read at the next draw (`read_values`).
            TabsEvent::Kept => {
                self.stay = true;
                // The press that chose the model took the keyboard to the card's own handle; where it was in the head's field it goes back there, so that the words typed next are searched.
                if let Some(head) = self.head.clone().filter(|_| self.in_head) {
                    head.update(cx, |head, cx| head.retake_keyboard(window, cx));
                }
                cx.notify();
            }
            // The arrows came off an end of the head's list: the keyboard is the rows', and the walk goes on from where it came. Where the rows are not drawn there is nowhere to go.
            TabsEvent::Walk(_) if !self.foot_shown || self.count() == 0 => {}
            TabsEvent::Walk(step) => {
                self.lit = None;
                self.leave_head(window, cx);
                self.walk(*step, window, cx);
            }
            // The pointer is over the head: the list beside a row shuts, and no row of the menu is lit.
            TabsEvent::Hovered => {
                self._rest = None;
                self.lit = None;
                self.in_head = true;
                self.close_side(window, cx);
                cx.notify();
            }
            // A model of another agent, or the row that goes on with it: the Thread is switched (the window does it), and the menu is done.
            TabsEvent::Switch { who, model, alt, preview } => {
                // A tab and the agent list must agree on Shift. Keep the chosen model through the preview.
                let event = if *preview {
                    let switch = super::handoff_preview::Switch { model: model.clone(), from_tabs: true, ..super::handoff_preview::Switch::asked(&who.id) };
                    ChatEvent::HandoffPreview { switch, ask: super::handoff_preview::PreviewAsk::Open }
                } else {
                    ChatEvent::PickAgentModel { id: who.id.clone(), model: model.clone(), alt: *alt }
                };
                self.view.update(cx, |_, cx| cx.emit(event)).ok();
                cx.emit(DismissEvent);
            }
            // A row of the `+` tab: the window does what the row of the list of agents did (a sign-in, the Terminal, the page that adds an agent), and the menu is done.
            TabsEvent::Door { id, alt } => {
                let event = ChatEvent::PickAgent { id: id.clone(), alt: *alt };
                self.view.update(cx, |_, cx| cx.emit(event)).ok();
                cx.emit(DismissEvent);
            }
            // The tab that is lit changed: the rows under the head are the lit agent's (the Thread's own, or what another agent said last: `light_foot`). A list that is open beside one is shut with them.
            TabsEvent::Lit { own, who } => {
                self.light_foot(*own, who.as_ref(), window, cx);
                self.lit = None;
                self.close_side(window, cx);
                cx.notify();
            }
        }
    }

    /// The pointer is on row `at`: it is the lit one, and its list opens once the pointer has rested there (at once where no motion is wanted).
    fn point_at(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.unlight_head(cx);
        if self.lit != Some(at) {
            self.lit = Some(at);
            self._rest = None;
            cx.notify();
        }
        if self.side.as_ref().is_some_and(|side| side.at == at) {
            return;
        }
        if !widgets::moves() {
            self.open_side(at, false, window, cx);
            return;
        }
        self._rest = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(REST).await;
            this.update_in(cx, |this, window, cx| {
                if this.lit == Some(at) {
                    this.open_side(at, false, window, cx);
                }
            })
            .ok();
        }));
    }

    /// A press on row `at`, or Return on it: its list opens. A press on the row of a long list of models also puts the keyboard in the field
    /// of that list, as the one menu of the models had it: what is typed next is searched. A press lights no row of the other lists, because
    /// the pointer is where it is; a pointer that only rests leaves the keyboard where it was.
    fn press(&mut self, at: usize, keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        let keep = std::mem::take(&mut self.keep_row) || window.modifiers().shift;
        // The block of the levels is no row with a list: where the keyboard is wanted it takes it, and that is all.
        if Some(at) == self.block_at() {
            self.hold_block(keys, window, cx);
            return;
        }
        // Fast mode is turned over, and the menu is done, or stays where a hand holds Shift (a choice that is followed by another).
        if matches!(self.extra_at(at), Some(Extra { how: How::Fast, .. })) {
            self.flip_fast(keep, cx);
            return;
        }
        // A row that does what it says does it, and the menu is done.
        if let Some(Extra { how: How::Press(act), .. }) = self.extra_at(at) {
            let act = act.clone();
            act(window, cx);
            cx.emit(DismissEvent);
            return;
        }
        // omp's window of models stands in the place of the list: the menu is done, and the window opens after the menu has let go of the
        // keyboard (a window opened in the same breath would have it taken back by the menu's end).
        if self.opens_the_model_window(at, cx) {
            cx.emit(DismissEvent);
            let view = self.view.clone();
            window.defer(cx, move |window, cx| {
                view.update(cx, |this, cx| this.open_model_sheet("", window, cx)).ok();
            });
            return;
        }
        self.open_side(at, keys, window, cx);
        if !keys && let Some(focus) = self.search_focus(cx) {
            focus.focus(window, cx);
        }
    }

    /// Fast mode is sent the other value of its switch, as the agent has it now (`control` is read at each draw), and the menu is done; `keep` leaves it open for what is chosen next, where the agent took the choice.
    fn flip_fast(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(fast) = self.control.fast.as_ref() else { return };
        let chat_options::OtherKind::Switch { on, on_value, off_value } = &fast.kind else { return };
        let (id, next) = (fast.id.clone(), if *on { off_value.clone() } else { on_value.clone() });
        // Fast mode is said by its own button and by `/fast`; the Thread keeps no note of it from here.
        let told = self.view.update(cx, |chat, cx| chat.change(&id, &next, None, false, cx)).unwrap_or(false);
        if keep && told {
            self.stay = true;
            cx.notify();
        } else {
            cx.emit(DismissEvent);
        }
    }

    /// The list says it is done: a choice was made in it, or a press was made away from it. A press on the first menu itself only shuts the
    /// list (the row that was pressed opens its own); anything else is the end of the whole menu. Escape and Left never get here: they
    /// are taken before the list sees them (`cancel_side`, `left`).
    fn side_dismissed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = window.mouse_position();
        let pressed_here = !window.last_input_was_keyboard() && self.bounds.contains(&at) && !self.side_bounds.contains(&at);
        // A value chosen in the list with Shift held (a press inside it, or Return): the list is done and the menu stays, for the level and the mode that are chosen next.
        let kept = window.modifiers().shift && (window.last_input_was_keyboard() || self.side_bounds.contains(&at));
        if pressed_here || kept {
            self.stay = self.stay || kept;
            self.close_side(window, cx);
        } else {
            cx.emit(DismissEvent);
        }
    }

    /// A press that is on neither the menu nor its list ends it.
    fn pressed_away(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.side.is_some() && self.side_bounds.contains(&event.position) {
            return;
        }
        cx.emit(DismissEvent);
    }

    /// Escape, before the list sees it: a list that is open is shut, and the menu stays.
    fn cancel_side(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if self.side.is_some() {
            cx.stop_propagation();
            self.close_side(window, cx);
        }
    }

    /// Escape, where no list is open: the menu is shut.
    fn cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
    }

    /// The arrows up and down walk the rows and then the block of the levels, which is one stop, and come round at the ends, as they do in every
    /// menu; a list that is open goes with the lit row. Where the walk comes to the block the keyboard is the block's.
    fn walk(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_row = false;
        let count = self.count() as isize;
        // A foot with no place in it (the tab of an agent whose levels are not known) has nowhere to walk to.
        if count == 0 {
            return;
        }
        // Where there is a head, the arrows come round through it: up from the first place is the end of the head's list, down from the last is its field.
        if let (Some(head), Some(at)) = (self.head.clone(), self.lit)
            && (step < 0 && at == 0 || step > 0 && at as isize + 1 == count)
        {
            self.lit = None;
            self._rest = None;
            self.close_side(window, cx);
            self.in_head = true;
            head.update(cx, |head, cx| head.enter(step < 0, window, cx));
            cx.notify();
            return;
        }
        let next = match self.lit {
            None if step > 0 => 0,
            None => count - 1,
            Some(at) => (at as isize + step).rem_euclid(count),
        } as usize;
        self.lit = Some(next);
        if Some(next) == self.block_at() {
            self.hold_block(true, window, cx);
            return;
        }
        if self.side.is_some() {
            self.open_side(next, false, window, cx);
        }
        cx.notify();
    }

    fn select_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.walk(1, window, cx);
    }

    fn select_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.walk(-1, window, cx);
    }

    /// Right (or Return) opens the list of the lit row and takes the keyboard into it.
    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        // A row that is pressed and has no list has nothing at its right.
        if let Some(at) = self.lit.filter(|&at| !matches!(self.extra_at(at), Some(Extra { how: How::Press(_) | How::Fast, .. }))) {
            self.press(at, true, window, cx);
        }
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        match self.lit {
            // The block of the levels has taken its choice already, as a pointer's does: Return is the end of the menu, as it is on a row of a list.
            Some(at) if Some(at) == self.block_at() => cx.emit(DismissEvent),
            Some(at) => self.press(at, true, window, cx),
            None => {}
        }
    }

    /// Left shuts the list that is open and gives the keyboard back to the rows: from the list it comes here as it would in a menu that has
    /// a parent.
    fn left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.close_side(window, cx);
    }

    /// Where the list of a row, which is `width` wide at least, stands: beside the first menu, to the right of it, and to the left of it where the window has no room
    /// at its right for the list at its least width and has at its left (the library keeps it inside the window); and where the window has room on neither side
    /// (a pane of some 540 to 700 points and under, by the list's width) `Place::Over`, which `stand` puts under the lit row, above it where there is no
    /// room under, and never over the row itself.
    /// The offset of a place beside is from the left edge of the row, which stands `PAD` points inside the menu.
    fn side_place(&self, width: f32, window: &Window) -> Place {
        let menu = (f32::from(self.bounds.origin.x), f32::from(self.bounds.origin.x + self.bounds.size.width));
        match stand::beside(menu, width + GAP_SIDE, f32::from(window.bounds().size.width), EDGE) {
            Some(Flank::Right) => Place::Beside(Anchor::TopLeft, self.bounds.size.width + px(GAP_SIDE - PAD)),
            Some(Flank::Left) => Place::Beside(Anchor::TopRight, px(-(PAD + GAP_SIDE))),
            None => Place::Over,
        }
    }
}

/// Where the list of the lit row stands in relation to the first menu.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    /// Beside the menu: the corner of the list that is held at the box that holds it, and how far that box stands from the row's left edge.
    Beside(Anchor, Pixels),
    /// The window has no room for it beside the menu: it stands over the menu's rows (`stand`).
    Over,
}

/// The list that opens beside a row, as the box with no size that holds it: the row centres what is in it, a child that has no place of its own, and the list would stand level with the middle of its
/// row and not with its top. The box is where the list's corner is to be (the top of the row that it is a child of, beside the menu: the menu's left edge where the list stands over the menu), so that where
/// the window has no room the list is moved to fit by what the window knows of it. The list is the library's own menu, which draws its fill, its ring and two thin shadows: it stands in the wrapper that
/// every such menu has (`pop_wrapper`) and comes in as a menu does. The row's left edge is the menu's, inside its padding (`PAD`).
fn side_anchor(list: AnyElement, theme: &Theme, place: Place, pane: Option<(f32, f32)>, menu: &Entity<ModelMenu>) -> Div {
    let list = named(crate::controls::pop_wrapper(crate::design::edge(theme, crate::design::Tone::Floating)).id("chat-model-side").occlude().child(list).child(bounds_mark(menu.clone(), true)), || "chat-model-side".to_string());
    let list = crate::controls::mount(list, "chat-model-side-mount");
    let (left, held) = match place {
        Place::Beside(anchor, left) => (left, deferred(anchored().anchor(anchor).child(list).snap_to_window_with_margin(Edges::all(gpui_kit::px(EDGE))))),
        Place::Over => (px(-PAD), deferred(Stands::new(REACH, MENU_ROW, pane, EDGE, list))),
    };
    div().absolute().top(px(-REACH)).left(left).size_0().child(held.with_priority(crate::layers::Layer::PopupOver.level()))
}

/// A mark with nothing to see, at the corner of what it is in and as big as it, that says where that is.
fn bounds_mark(menu: Entity<ModelMenu>, side: bool) -> AnyElement {
    canvas(
        move |bounds, _, cx| {
            menu.update(cx, |this, _| if side { this.side_bounds = bounds } else { this.bounds = bounds });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The first menu's frame: step 1 of what floats (`design::POP`) with the room of a list of rows (`list`: 4 round the rows, which carry their own room across): its corner, its fill, its three tight
/// layers and the one ring after them. The root of the menu says nothing else of its look and never asks the library for a frame of its own (the library's is a ring outside and two thin
/// shadows, a second frame on the menu, which this menu wore until `build166_surfaces_halo_menus`).
pub(in crate::chat_ui) fn frame(theme: &Theme) -> Div {
    div().flex().flex_col().elevated(theme, design::POP.list())
}

impl Render for ModelMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.light_first) && self.side.is_some() {
            // Dispatched from the draw, it is run when the draw is over, and the list that this draw has put on the screen is there to take it.
            window.dispatch_action(Box::new(SelectDown), cx);
        }
        self.read_values(window, cx);
        let theme = self.live.get();
        // The room the menu was clamped to where it fits neither over its chip nor under it (`ChatView::menu_clamped`): it is held to it and scrolls, and the field stays.
        let limit = self.view.upgrade().and_then(|view| view.read(cx).open_limit());
        // A menu with a row of tabs is at least as tall under every tab as it was planned (`ChatView::open_tall`: the Thread's own tab with the rows under its head), and never taller than the room it was clamped to:
        // under the tabs of agents that list no more than that the row of tabs is the head of the menu and stays where it was when another tab is lit, and a body that is shorter leaves air at its foot, as the
        // list of a picker that scrolls inside has. A tab that lists more makes the list taller (`AgentTabs::list_rows`, up to `agent_tabs::GROW_ROWS`) and the menu with it, upward from its chip.
        // The tab that says it has no list (or that its read failed) is the one that is not held to it (b5341): a sentence and one row are as tall as they are, and the air under them was a box with
        // nothing in it. The menu is bottom-anchored over its chip, so the strip is lower under such a tab, as the reference's picker moves its top with its content.
        let least = self
            .head
            .as_ref()
            .filter(|head| !head.read(cx).lit_has_no_field(cx))
            .and_then(|_| self.view.upgrade())
            .and_then(|view| view.read(cx).open_tall())
            .map(|tall| limit.map_or(tall, |limit| tall.min(limit)));
        // The rows have the corner of the rows of every menu (`Form::of_height`) and the wash of the library's own, so that this menu and the lists beside it read as one.
        let wash = design::wash(&theme);
        // The menu stands inside the PANE, which is less than the window where a rail, a panel or another pane is beside it (`inside`). A pane that no
        // frame has drawn yet is no limit: the library keeps the menu inside the window.
        let pane = self.view.upgrade().and_then(|view| view.read(cx).rest.marks.pane_span());
        // In a pane under 300 points the menu, its block of the levels and the lists beside it are made as wide as the pane's room (`room_of`).
        let room = room_of(pane);
        // The panel is as wide as the block needs (it is as wide as the card was, and the air of the panel at each side of it) where there is one. A menu with tabs is that wide under every tab as soon
        // as one of them has a block (`wide`): the Thread's own, or another agent's that has said its levels (`ChatView::other_feet`).
        if self.head.is_some() && !self.wide {
            self.wide = self.block.is_some() || self.view.upgrade().is_some_and(|view| view.read(cx).other_feet(cx).iter().any(|(foot, _)| effort_card::takes_a_card(foot)));
        }
        let panel = panel_width(self.block.is_some() || self.wide, room);
        let list_place = match &self.side {
            Some(side) => self.side_place(within(self.list_width(side.at), room), window),
            None => Place::Beside(Anchor::TopLeft, px(0.0)),
        };
        let menu = cx.entity();
        // What each row says, the parts first and then the rows below the second hairline, with the rule that goes before it.
        struct Shown {
            key: String,
            also: Option<String>,
            label: SharedString,
            value: SharedString,
            /// The agent whose mark stands before the value: the row `Agent` only.
            mark: Option<String>,
            chevron: bool,
            rule: bool,
        }
        let mut shown: Vec<Shown> = Vec::with_capacity(self.count());
        // The rows under the head are the Thread's own agent's: another tab has none of them (`foot_shown`), and its menu is that much shorter.
        let foot = self.foot_shown;
        // The quiet line that says the settings of the lit agent are not known yet stands under a tab that has models. A tab with none (no list, a read going on, one that failed) says its own sentence
        // and no second one.
        let unknown = self.unknown && foot && self.head.as_ref().is_none_or(|head| head.read(cx).lit_lists_models(cx));
        for (ix, row) in self.rows.iter().enumerate().filter(|_| foot) {
            shown.push(Shown {
                key: format!("chat-model-row-{}", row.part.probe()),
                also: None,
                label: SharedString::from(row.part.label()),
                value: SharedString::from(row.value.clone()),
                mark: (row.part == Part::Agent).then(|| row.value.clone()),
                chevron: true,
                // The rule that sets the model apart from what is chosen about it.
                rule: ix > 0 && row.part == Part::Model,
            });
        }
        // The ordinary rows below the second hairline; the buttons of the fixed row (`foot_row`) stand after them, in a row of their own.
        for (place, extra) in self.extras.iter().enumerate().filter(|(_, extra)| extra.foot.is_none()).filter(|_| foot) {
            shown.push(Shown {
                key: format!("chat-model-row-{}", extra.words.key),
                also: extra.words.also.clone(),
                label: SharedString::from(extra.words.label.clone()),
                value: SharedString::from(extra.words.value.clone()),
                mark: None,
                chevron: matches!(extra.how, How::List(..)),
                // The second hairline: what the agent is set to besides the model, apart from the model.
                rule: place == 0 && !self.rows.is_empty(),
            });
        }
        let buttons: Vec<FootButton> = self
            .extras
            .iter()
            .enumerate()
            .filter(|_| foot)
            .filter_map(|(place, extra)| {
                Some(FootButton {
                    at: self.rows.len() + place,
                    part: extra.foot?,
                    key: extra.words.key.clone(),
                    also: extra.words.also.clone(),
                    words: SharedString::from(extra.words.value.clone()),
                })
            })
            .collect();
        let mut items: Vec<AnyElement> = Vec::with_capacity(shown.len() + 3);
        // The head: the row of tabs, the field and the lit tab's models, as one place that the arrows walk to first.
        if let Some(head) = &self.head {
            head.update(cx, |head, _| head.set_width(panel, window));
            items.push(head.clone().into_any_element());
            if !shown.is_empty() || !buttons.is_empty() || (foot && self.block.is_some()) || unknown {
                items.push(named(crate::controls::menu_rule_line(&theme).my(gpui_kit::px(2.0)), || "chat-model-head-rule".to_string()).into_any_element());
            }
        }
        // Whether a row stands between the head and what comes after the rows: an agent with no row of its own has the head's hairline and then its strip, with no second hairline between.
        let rows_stand = !shown.is_empty() || !buttons.is_empty();
        // How many ordinary rows stand below the second hairline: where there are any, the fixed row has a hairline of its own over it.
        let ordinary_rows = if foot { ordinary(&self.extras) } else { 0 };
        for (ix, row) in shown.into_iter().enumerate() {
            if row.rule {
                items.push(crate::controls::menu_rule_line(&theme).my(gpui_kit::px(2.0)).into_any_element());
            }
            let Shown { key, also, label, value, mark, chevron, .. } = row;
            let open = self.side.as_ref().filter(|side| side.at == ix).map(|side| crate::controls::PopupCorner::new(side.menu.clone()).into_any_element());
            let lit = self.lit == Some(ix);
            // A row with no value draws no empty box, which would take a gap of the row's own.
            let value = (!value.is_empty()).then(|| div().min_w_0().truncate().text_color(theme.text_dim).child(value));
            // The agent's own mark, as the chip over the field has it, stands before its name.
            let mark = mark.map(|name| {
                let tile = widgets::disc(14.0, crate::mark::auto_rgb(&name), agent_list::face_of(&name), None, theme);
                named(div().flex_none().child(tile), || "chat-model-row-agent-mark".to_string())
            });
            let tail = div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(S1))
                .children(mark)
                .children(value)
                .when(chevron, |this| this.child(div().flex_none().child(glyph(assets::CHEVRON_RIGHT, crate::controls::ICON_SMALL, theme.text_faint))));
            let line = div()
                .id(SharedString::from(key.clone()))
                .relative()
                .w_full()
                .h(px(MENU_ROW))
                .px(gpui_kit::px(8.0))
                .shaped(Form::of_height(MENU_ROW))
                .flex()
                .items_center()
                .gap(px(S2))
                .cursor_pointer()
                .text_size(px(MENU_WORDS))
                .text_color(theme.text)
                .hover(move |this| this.bg(wash))
                .when(lit, |this| this.bg(wash))
                .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                    if *hovered {
                        this.point_at(ix, window, cx);
                    }
                }))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.press(ix, false, window, cx)))
                .child(div().flex_none().child(label))
                .child(tail)
                .when_some(open, |this, list| this.child(side_anchor(list, &theme, list_place, pane, &menu)));
            // The row that is lit is also known as `chat-model-row-{part}-lit`: the lit row is the one whose list is open, and a script reads that.
            let line = named(line, {
                let key = key.clone();
                move || key
            });
            // A row that took the place of a control of the bar is known by that control's name as well, so that a script finds it.
            let line = match also {
                Some(also) => named(line, move || also),
                None => line,
            };
            items.push(if lit { named(line, move || format!("{key}-lit")) } else { line }.into_any_element());
        }
        // The fixed row: Fast mode, the access in words and the door to the settings, over the levels (`foot_row`). A hairline stands over it where an ordinary row or a part of the menu is over it.
        if !buttons.is_empty() {
            if ordinary_rows > 0 || !self.rows.is_empty() {
                items.push(crate::controls::menu_rule_line(&theme).my(gpui_kit::px(2.0)).into_any_element());
            }
            let list = buttons
                .iter()
                .find(|button| button.part == Foot::Access)
                .and_then(|button| self.side.as_ref().filter(|side| side.at == button.at))
                .map(|side| side_anchor(crate::controls::PopupCorner::new(side.menu.clone()).into_any_element(), &theme, list_place, pane, &menu));
            items.push(self.foot_row(&buttons, panel, &theme, wash, list, cx));
        }
        // The levels of an agent that has an order for them stand under all the rows, after one hairline more, in the panel (a script knows the
        // hairline as `chat-effort-rule`: it is where the block begins).
        if let Some(block) = self.block.as_ref().filter(|_| foot) {
            if !items.is_empty() && (rows_stand || self.head.is_none()) {
                items.push(named(crate::controls::menu_rule_line(&theme).my(gpui_kit::px(2.0)), || "chat-effort-rule".to_string()).into_any_element());
            }
            // The pointer on the block shuts the list that is open beside a row, as it does on a row that has none.
            items.push(
                div()
                    .id("chat-model-block")
                    .w_full()
                    .on_hover(cx.listener(|this, hovered: &bool, window, cx| {
                        if *hovered && let Some(at) = this.block_at() {
                            this.point_at(at, window, cx);
                        }
                    }))
                    .child(block.clone())
                    .into_any_element(),
            );
        } else if let Some((name, words)) = quiet_line(&self.control).filter(|_| foot && self.block.is_none()) {
            // A level that the agent's own settings force is no slider: ONE quiet line stands in the block's place, the level's name and under it where it is set
            // (`quiet_line`; a script knows the hairline as `chat-effort-forced-rule` and the line as `chat-effort-forced`).
            if !items.is_empty() {
                items.push(named(crate::controls::menu_rule_line(&theme).my(gpui_kit::px(2.0)), || "chat-effort-forced-rule".to_string()).into_any_element());
            }
            let said = div()
                .id("chat-effort-forced")
                .w_full()
                .px(gpui_kit::px(8.0))
                .py(px(S1))
                .flex()
                .flex_col()
                .gap(px(S1 / 2.0))
                .child(named(div().text_size(px(MENU_WORDS)).text_color(theme.text).child(SharedString::from(name)), || "chat-effort-forced-name".to_string()))
                .child(named(div().text_size(px(META)).text_color(theme.text_dim).child(SharedString::from(words)), || "chat-effort-forced-words".to_string()));
            items.push(named(said, || "chat-effort-forced".to_string()).into_any_element());
        }
        // Where the agent's own report says its last turn ran at another level than the one that was set (`ModelControl::ran`, `Claude ran max`), ONE quiet line says so under the block, or under
        // the line of a forced level: in the ink of the small print that says where a level is set, with no colour of its own and no hairline over it (a script knows it as `chat-effort-ran`).
        if let Some(words) = self.control.ran.as_ref().filter(|_| foot) {
            let said = div()
                .id("chat-effort-ran")
                .w_full()
                .px(gpui_kit::px(8.0))
                .py(px(S1))
                .text_size(px(META))
                .text_color(theme.text_dim)
                .child(SharedString::from(words.clone()));
            items.push(named(said, || "chat-effort-ran".to_string()).into_any_element());
        }
        // Where nothing is known of the levels of the agent whose tab is lit (no Thread of it has said them and no read of it opened a session), ONE quiet line says when they will be: nothing is made up.
        if unknown {
            let said = div()
                .id("chat-model-foot-unknown")
                .w_full()
                .px(gpui_kit::px(8.0))
                .py(px(S1))
                .text_size(px(META))
                .text_color(theme.text_dim)
                .child(self.foot_words());
            items.push(named(said, || "chat-model-foot-unknown".to_string()).into_any_element());
        }
        if let Some(block) = &self.block {
            block.update(cx, |block, _| block.set_width(panel - 8.0));
        }
        let panel = px(panel);
        let menu = named(
            frame(&theme)
                .id("chat-model-menu")
                .key_context("PopupMenu")
                .track_focus(&self.focus)
                .capture_action(cx.listener(Self::cancel_side))
                .on_action(cx.listener(Self::cancel))
                .on_action(cx.listener(Self::select_up))
                .on_action(cx.listener(Self::select_down))
                .on_action(cx.listener(Self::left))
                .on_action(cx.listener(Self::select_right))
                .on_action(cx.listener(Self::confirm))
                .on_mouse_down_out(cx.listener(Self::pressed_away))
                .w(panel)
                .when_some(limit, |this, limit| this.max_h(px(limit)))
                .when_some(least, |this, least| this.min_h(px(least)))
                .relative()
                .occlude()
                .child({
                    div()
                        .flex()
                        .flex_col()
                        .flex_grow(1.0)
                        .gap_y(gpui_kit::px(2.0))
                        .w_full()
                        .children(items)
                        .id("chat-model-items")
                        // The panel's padding (4) and its edge (1) at both ends are not the items' room.
                        .when_some(limit, |this, limit| this.max_h(px((limit - 10.0).max(0.0))).overflow_y_scroll())
                })
                // The mark is the ROOT's: the padding of the frame is the root's (the list beside the menu stands from the menu's own edge, not from the rows').
                .child(bounds_mark(menu.clone(), false)),
            || "chat-model-menu".to_string(),
        );
        Inside::new(pane, EDGE, crate::controls::mount(menu, "chat-model-mount")).keeping(self.kept.clone()).into_any_element()
    }
}

/// The state of the chip that opens the first menu, kept while the chip is drawn: the menu that is open.
#[derive(Default)]
struct HostState {
    menu: Option<Entity<ModelMenu>>,
}

/// What is told when the menu opens or shuts: whether it is open now.
type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
/// What the button of the first menu keeps of whether its menu had a row of agent tabs, and when it learned it (`ChatView::menu_tabbed` reads it).
pub(super) type TabbedMemo = Rc<std::cell::Cell<Option<(std::time::Instant, bool)>>>;
/// What the button keeps of the other agents that have a tab, as the key of the card and the name (`ChatView::other_feet` plans the menu for the tallest of their feet).
pub(super) type OthersMemo = Rc<std::cell::RefCell<Vec<(&'static str, String)>>>;

/// Asks the list of agents whether the first menu has its row of tabs (`agent_tabs::tabs`: two agents are ready) and which agents the other tabs are, and keeps the answer for `TABS_KEEP`, since the list
/// is a look at the disk and a chip is drawn at every frame. A change is a reason to draw the Thread again with the new plan. The list reads every Thread of the window, so this is asked where none is
/// being drawn: by the button of a chip that is the first menu when it is drawn, and, for a chip that is not (`ChatView::chip_opens`), after the draw.
pub(super) fn refresh_tabbed(memo: &TabbedMemo, others: &OthersMemo, source: &AgentsSource, view: &WeakEntity<ChatView>, cx: &mut App) {
    if memo.get().is_some_and(|(at, _)| at.elapsed() < super::newroom::TABS_KEEP) {
        return;
    }
    let was = memo.get().map(|(_, tabbed)| tabbed);
    let list = source(cx);
    let tabs = list.as_ref().and_then(agent_tabs::tabs);
    let tabbed = tabs.is_some();
    let now = tabs.as_ref().map(agent_tabs::others_of).unwrap_or_default();
    let moved = *others.borrow() != now;
    *others.borrow_mut() = now;
    memo.set(Some((std::time::Instant::now(), tabbed)));
    if was != Some(tabbed) || moved {
        view.update(cx, |_, cx| cx.notify()).ok();
    }
}

/// A button that opens the first menu over itself, as the library's `dropdown_menu` does for a `PopupMenu`: the menu is made when it opens
/// and again every time, so that it says what the agent says now, and it is let go of when it shuts.
#[derive(IntoElement)]
pub(super) struct ModelMenuButton {
    id: ElementId,
    button: Button,
    anchor: Anchor,
    control: Arc<chat_options::ModelControl>,
    extras: Rc<Vec<Extra>>,
    agents: Option<AgentsSource>,
    /// Where the button tells whether the menu has its row of tabs, and which agents the other tabs are (`ChatView::menu_tabbed` and `other_feet` read them for the plan of the menu's height).
    tabbed: Option<(TabbedMemo, OthersMemo)>,
    /// Whether the menu is to open by itself (`agent_tabs::Wish`), and whether the person has begun to write in the field, which a menu that opens by itself must not interrupt.
    wish: Option<(Rc<std::cell::Cell<agent_tabs::Wish>>, bool)>,
    /// How many rows tall the head's list is made, where the plan of the menu gave it fewer than the agent lists (`newroom::menu_fit`).
    list_rows: Option<usize>,
    /// Whether the menu that is made now opens with the list of the mode open (the key of the access, `ChatView::open_access_by_key`): the frame's ask, taken once by the menu that it makes.
    mode_list: Option<Rc<std::cell::Cell<bool>>>,
    /// How far from the chip the menu is held, where it is not the library's own four: the chip stands inside the card of the field and the menu clears the card's edge (`newroom::model_menu_gap`).
    gap: Option<f32>,
    live: LiveTheme,
    view: WeakEntity<ChatView>,
    on_open_change: Option<OpenChange>,
}

impl ModelMenuButton {
    pub(super) fn new(
        id: impl Into<ElementId>,
        button: Button,
        anchor: Anchor,
        control: &chat_options::ModelControl,
        extras: Rc<Vec<Extra>>,
        live: LiveTheme,
        view: &WeakEntity<ChatView>,
    ) -> Self {
        ModelMenuButton { id: id.into(), button, anchor, control: Arc::new(control.clone()), extras, agents: None, tabbed: None, wish: None, list_rows: None, mode_list: None, gap: None, live, view: view.clone(), on_open_change: None }
    }

    /// How far from the chip the menu is held, in points of the design (`newroom::model_menu_gap`).
    pub(super) fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Where the list of agents comes from, for a Thread that the window can switch to another agent: the menu has the row `Agent` first, or the row of tabs.
    pub(super) fn agents(mut self, source: Option<AgentsSource>) -> Self {
        self.agents = source;
        self
    }

    /// How many rows tall the head's list is made (a menu that the room over its chip holds only with a shorter list).
    pub(super) fn list_rows(mut self, rows: Option<usize>) -> Self {
        self.list_rows = rows;
        self
    }

    /// Where the ask of the key of the access is kept for this frame (`field_row::Kept::mode_list`): the menu that is made while it is set opens with the list of the mode beside its row.
    pub(super) fn mode_list_in(mut self, ask: Rc<std::cell::Cell<bool>>) -> Self {
        self.mode_list = Some(ask);
        self
    }

    pub(super) fn on_open_change(mut self, callback: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(callback));
        self
    }

    /// Where to tell whether the menu has its row of tabs and which agents the other tabs are: the button asks the list of agents when it is drawn (once a second at most), which the Thread's own
    /// draw cannot do.
    pub(super) fn tabbed_in(mut self, memo: TabbedMemo, others: OthersMemo) -> Self {
        self.tabbed = Some((memo, others));
        self
    }

    /// Where the window's wish that this menu open by itself is kept (`ChatView::want_model_menu`), and whether the person has begun to write: the first draw after the wish opens the
    /// menu, as a press on the chip does (the Thread is told it is open), and the button holds it open until it is dismissed.
    pub(super) fn wish_in(mut self, wish: Rc<std::cell::Cell<agent_tabs::Wish>>, typing: bool) -> Self {
        self.wish = Some((wish, typing));
        self
    }
}

impl RenderOnce for ModelMenuButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| HostState::default());
        let (control, extras, agents, list_rows, live, view) = (self.control, self.extras, self.agents, self.list_rows, self.live, self.view);
        let mode_list = self.mode_list;
        // Whether there is a row of tabs is told to the Thread, for the plan of the menu's height. The list of agents reads every Thread of the window, so it is asked here, where the
        // Thread's own draw is over, and once a second at most; a change is a reason to draw the chip again with the new plan.
        if let (Some((memo, others)), Some(source)) = (&self.tabbed, &agents) {
            refresh_tabbed(memo, others, source, &view, cx);
        }
        // A menu the window wished open opens at this draw (the Thread is told, as a press tells it, so that the room makes way) and is held open until it is dismissed.
        let mut held = false;
        if let Some((wish, typing)) = &self.wish {
            let (next, starts) = wish.get().at_draw(std::time::Instant::now(), *typing);
            wish.set(next);
            held = next.held();
            if starts && let Some(callback) = &self.on_open_change {
                callback(&true, window, cx);
            }
        }
        let wish = self.wish.map(|(wish, _)| wish);
        let told = self.on_open_change;
        Popover::new(SharedString::from(format!("popover:{:?}", self.id)))
            .appearance(false)
            .overlay_closable(false)
            .trigger(self.button)
            .anchor(self.anchor)
            .when_some(self.gap, |this, gap| this.offset(px(gap)))
            .when(held, |this| this.open(true))
            .on_open_change(move |open, window, cx| {
                // Shut, by a press, a key or the menu's own choice: it is not held open any more.
                if !*open && let Some(wish) = &wish {
                    wish.set(agent_tabs::Wish::Idle);
                }
                if let Some(callback) = &told {
                    callback(open, window, cx);
                }
            })
            .content(move |_, window, cx| {
                // The content is asked for on every frame: the menu is made once, and again after it was dismissed.
                if let Some(menu) = state.read(cx).menu.clone() {
                    // The rows below the second hairline say what the Thread says at this draw: a menu that a choice with Shift held left open would stand over the words it was made with.
                    menu.update(cx, |menu, cx| menu.take_extras(&extras, cx));
                    return menu;
                }
                let menu = cx.new(|cx| ModelMenu::new(control.clone(), extras.clone(), agents.clone(), list_rows, live.clone(), view.clone(), window, cx));
                state.update(cx, |state, _| state.menu = Some(menu.clone()));
                menu.focus_handle(cx).focus(window, cx);
                // The row of tabs at the head of the menu puts the keyboard into its field when the menu is made, but after the draw (`AgentTabs::new`), so the list of the mode is opened after
                // that and not now: the keyboard that it takes would be the head's again.
                if mode_list.as_ref().is_some_and(|ask| ask.replace(false)) {
                    let menu = menu.clone();
                    window.defer(cx, move |window, cx| menu.update(cx, |menu, cx| menu.open_the_mode(window, cx)));
                }
                // Weak handles: the listener lives as long as the menu, which the state owns, and a strong one would close a cycle.
                let popover = cx.entity().downgrade();
                let held = state.downgrade();
                window
                    .subscribe(&menu, cx, move |_, _: &DismissEvent, window, cx| {
                        if let Some(popover) = popover.upgrade() {
                            popover.update(cx, |popover, cx| popover.dismiss(window, cx));
                        }
                        held.update(cx, |state, _| state.menu = None).ok();
                    })
                    .detach();
                menu
            })
    }
}
