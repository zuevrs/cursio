//! What the list of models lists for a query, and the field that a long list has at its head.
//!
//! `plan` is the whole of the list (the models, each group under its label) as plain data, so that what a query leaves
//! of it is tested without a window; `levels_plan` and `context_plan` are the two shorter lists beside it. `model_menu` turns each line
//! of them into a row.
//!
//! The search is a field that is a ROW of the same menu that lists the models (`with_field`), not a `Popover` that holds the library's
//! `Command`. One menu draws the models with three and with thirty and the field is all that differs: the rows, the check, the hover and
//! the frame are the menu of the mode's and of every other setting's, and Escape closes it as it closes every menu, where a `Command`
//! has rows, a check at the other end and a frame of its own, and clears its query before it closes. The price is that the field scrolls
//! with the rows (a menu has no head that stays) and that a menu cannot be told which row to light: `highlight` says how that is done
//! without, and a list that opens with the model in use far down it is walked to that row the same way (`presses_to_in_use`).
//!
//! What a word is looked for in is the NAME of a row, its PROVIDER and its ROUTE (`matches`), each in the one form of letters, and a word that joins them (`openai/gpt-5`) is
//! looked for as its pieces. The row that is lit when the list is made again (a word typed, the models read anew, a star pressed) is told by its identity, its value, which
//! `presses_to` finds wherever the list has put it, and not by the place it had or by its name.

use super::*;
use std::cell::{Cell, OnceCell};
use std::rc::Rc;

/// How high the row of the field is: a row of the card that holds it, as high as a row of its list is without the room between rows.
pub(crate) const FIELD: f32 = 28.0;

/// The field of a list of models, said once for the list that opens in the menu's own frame and for the one under the row of tabs: a ROW of the card with the magnifier before the words and
/// a hairline under it, not a hole in it. A well of the darkest tone in a card that is the lightest of the window was the one black place of every floating card (the palette's field has
/// no well either); Cursor's header of a menu is a row of the menu, `menuHeaderRow` of 30 with no fill (`components.tsv:399-400`, `m2492 menu-input-header.tsx`).
pub(crate) fn field_row(theme: &Theme, field: &Entity<Field>, cx: &App) -> Div {
    div()
        .w_full()
        .h(px(FIELD))
        .px(px(S2))
        .flex()
        .items_center()
        .gap(px(S2 - 2.0))
        .child(glyph(assets::SEARCH, crate::controls::ICON, theme.text_faint))
        .child(div().flex_1().min_w_0().child(field.clone()))
        .children(clear_button(field, theme, cx))
}

/// The hairline under the row of the field, drawn at the foot of the room the row has (`room` points high, the row and the room round it), so that the list's height is the same with it.
pub(super) fn under_field(theme: &Theme, room: f32, row: AnyElement) -> Div {
    div()
        .w_full()
        .h(px(room))
        .relative()
        .flex()
        .items_center()
        .child(row)
        .child(div().absolute().left_0().right_0().bottom_0().h(px(1.0)).bg(crate::design::line(theme, crate::design::Tone::Floating)))
}

/// How many rows of a list that opens at its top are surely in sight, whatever stands between them (a label of a group, the field): a model in use among them is seen as the list opens,
/// and nothing needs to move for it.
const FIRST_SCREEN: usize = 6;

/// One line of a list of the menu of the model, in the order it is drawn.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Line<'a> {
    /// The name of a group of models, before the first of its rows.
    Group(&'a str),
    Model(&'a chat_options::ModelRow),
    /// A level of how much the model thinks, in the list of `Effort`.
    Level(&'a chat_options::LevelRow),
    /// A size of the window, in the list of `Context`.
    Context(&'a chat_options::LevelRow),
    /// What the agent cannot say with a level, in small print: it cannot be chosen.
    Note(&'a str),
    /// What a query that no model has says.
    Nothing,
    /// How many models the list leaves out (`capped`), as its last line.
    More(usize),
}

/// The words of a query: lower case, apart at any space. A query of nothing but spaces has none, and every row stays.
pub(super) fn words_of(query: &str) -> Vec<String> {
    query.split_whitespace().map(crate::fold::lower).collect()
}

/// Whether the menu is being searched: some word is typed.
pub(super) fn searching(query: &str) -> bool {
    !words_of(query).is_empty()
}

/// The marks that join a provider, a model and a route in a word that is typed with no space in it: `openai/gpt-5`, `anthropic:sonnet`, `gpt-5@openai`, `provider,model`.
const JOINS: [char; 5] = ['/', '\\', ':', '@', ','];

/// The most pieces that a word with joins in it is read as. An id has two or three; a word of more is no id, and each piece is looked for in the texts of every row.
const MOST_PIECES: usize = 8;

/// What the value of a row says, as a person reads it, and nothing that a window may not say. A value that is JSON text of two words, `["provider","model"]` (the pair that dsh's router
/// knows a model by), is the provider and the model; JSON text of other words is those words; any other JSON says nothing; every other value is the id as the agent has it, `provider/id`
/// whole, for the provider is not guessed from the front of an id. A part that holds an address (`://`) or has the shape of a key (`report::is_key_shape`, the one list of them) is left
/// out: a search that found a row by a word that no row says would tell what the row keeps, and so would a second line that said it.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Route {
    /// The provider that the value names, where it names one; none for an id that is only text.
    pub(super) provider: String,
    /// The model, or the id: what the agent knows the row by, beside the provider.
    pub(super) id: String,
}

impl Route {
    /// The route in one text, `provider / id`, as the second line of a row says it: what a person reads off the menu is what they can type into its field.
    pub(super) fn text(&self) -> String {
        [self.provider.as_str(), self.id.as_str()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" / ")
    }
}

/// `text`, or nothing where it has an address in it or a word that is the shape of a key.
fn safe(text: &str) -> String {
    let word_ends = |ch: char| ch.is_whitespace() || ch == '=' || JOINS.contains(&ch);
    if text.contains("://") || text.split(word_ends).any(crate::report::is_key_shape) { String::new() } else { text.to_string() }
}

/// The `Route` of a value, as the agent worded it.
pub(super) fn route_of(value: &str) -> Route {
    let text = value.trim();
    // A value that begins like JSON text is never given back as it stands: it is read, and text that only looks like JSON (`[unclosed`) is a plain value.
    if text.starts_with(['[', '{']) {
        match serde_json::from_str::<serde_json::Value>(text) {
            Ok(serde_json::Value::Array(items)) => {
                let words: Option<Vec<&str>> = items.iter().map(|item| item.as_str().map(str::trim)).collect();
                return match words.as_deref() {
                    Some([provider, model]) => Route { provider: safe(provider), id: safe(model) },
                    Some(words) => Route { provider: String::new(), id: words.iter().map(|word| safe(word)).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" / ") },
                    None => Route::default(),
                };
            }
            Ok(_) => return Route::default(),
            Err(_) => {}
        }
    }
    Route { provider: String::new(), id: safe(text) }
}

/// The provider of a row and its route, each in the one form of letters, for the words that its name has not got: the provider is the group the agent lists the row under and the
/// provider that its value names, and the route is what its value says (`Route`).
fn provider_and_route(row: &chat_options::ModelRow) -> (String, String) {
    let route = route_of(&row.value);
    (crate::fold::lower(&format!("{} {}", row.group, route.provider)), crate::fold::lower(&route.text()))
}

/// Whether a word with joins in it is the pieces it is made of, each somewhere in the row: `anthropic/sonnet` is `anthropic` and `sonnet`, so a person need not know which of the name,
/// the provider and the route says each. A word that is only joins has no piece and is nothing.
fn pieces_found(word: &str, has: &dyn Fn(&str) -> bool) -> bool {
    let mut count = 0;
    for piece in word.split(JOINS).filter(|piece| !piece.is_empty()) {
        count += 1;
        if count > MOST_PIECES || !has(piece) {
            return false;
        }
    }
    count > 0
}

/// Whether a model is one that the words ask for: every word is somewhere in its name, its provider or its route (`Route`), so that `anthropic` finds the models of a group,
/// `4.5 son` finds a Sonnet and `sonnet bedrock` a Sonnet by the route. A word that has joins in it and is not found whole (`openai/gpt-5` where the route is `openai / gpt-5`) is found as its
/// pieces. The name is looked in first, and the provider and the route are read only for a word that it has not got: a search by name costs what it always did. A row that says
/// none of the three is found by no word.
pub(super) fn matches(row: &chat_options::ModelRow, words: &[String]) -> bool {
    // A list that is drawn at every frame asks this of every row with nothing typed: it must not build and fold a text for each of six hundred.
    if words.is_empty() {
        return true;
    }
    let name = crate::fold::lower(&row.title);
    let beyond = OnceCell::new();
    let has = |piece: &str| {
        name.contains(piece) || {
            let (provider, route) = beyond.get_or_init(|| provider_and_route(row));
            provider.contains(piece) || route.contains(piece)
        }
    };
    // A catalogue may join the family and version (HY4) or separate
    // them (HY 4). Keep literal punctuation queries working too.
    let compact = OnceCell::new();
    let joined = |text: &str| text.replace(['-', '_', ' ', '.'], "");
    words.iter().all(|word| {
        if has(word) || (word.contains(JOINS) && pieces_found(word, &has)) {
            return true;
        }
        if !word.contains(|c: char| c.is_ascii_digit()) {
            return false;
        }
        let key = joined(word);
        !key.is_empty() && compact.get_or_init(|| joined(&name)).contains(&key)
    })
}

/// What the list of models lists for `query`: the models that stay, in the order the agent has them (a group is told once, before the first of
/// its rows that stay, and told again when the agent lists its rows apart: the label is for the rows under it). Only models are lines of it, so
/// that a list that scrolls scrolls models and nothing else: Fast mode is a button of the fixed row under the list (`model_menu::foot_row`), the same
/// with a query typed and with none. A list that is narrowed has the rows that match and nothing else. A part that the agent has nothing for is not there.
pub(super) fn plan<'a>(control: &'a chat_options::ModelControl, query: &str) -> Vec<Line<'a>> {
    plan_rows(&control.rows, query)
}

/// `plan` for rows that are no control's: the list of models that stands where there is no Thread to ask (the sheet of an assistant, which lists what the window knows of an agent).
pub(crate) fn plan_rows<'a>(rows: &'a [chat_options::ModelRow], query: &str) -> Vec<Line<'a>> {
    let words = words_of(query);
    let mut out = Vec::with_capacity(rows.len() + 4);
    let mut under = "";
    for row in rows.iter().filter(|row| matches(row, &words)) {
        if row.group != under && !row.group.is_empty() {
            out.push(Line::Group(&row.group));
        }
        under = &row.group;
        out.push(Line::Model(row));
    }
    if !words.is_empty() && out.is_empty() {
        out.push(Line::Nothing);
    }
    out
}

/// The most models that a list draws at once. A row of the list is an element of the window like any other (about 0.07 ms of a frame each), and a catalogue of six hundred models (what OpenRouter
/// lists, behind OpenCode or pi) made the frame that draws the open list 36 ms where five rows take 6, and a key typed into its field 50 ms where five take 15 (b4282): the rows past these are not
/// drawn, so that the frame stays under the 16.7 ms of a display's refresh with room to spare, the list says how many it left out, and a word typed into its field finds them. A list that has no
/// more than this is drawn whole, as it always was.
pub(crate) const MOST_DRAWN: usize = 80;

/// `lines` with no more than `MOST_DRAWN` models, and how many were left out: the first of them in the order they are drawn, and wherever they stand the rows that `keep` says must stay (the
/// model in use, the starred ones, the row that is lit by its value: a person who looks for them must find them, and a light on a row that the cut left out would be a light on nothing).
/// A label of a group goes with the first of its rows that stays, and is not told for a group that has none.
pub(crate) fn capped<'a>(lines: Vec<Line<'a>>, keep: &dyn Fn(&chat_options::ModelRow) -> bool) -> (Vec<Line<'a>>, usize) {
    if lines.iter().filter(|line| matches!(line, Line::Model(_))).count() <= MOST_DRAWN {
        return (lines, 0);
    }
    let (mut out, mut drawn, mut left) = (Vec::with_capacity(lines.len().min(MOST_DRAWN * 2)), 0, 0);
    let mut label = None;
    for line in lines {
        match line {
            Line::Group(_) => label = Some(line),
            Line::Model(row) if drawn < MOST_DRAWN || keep(row) => {
                out.extend(label.take());
                drawn += 1;
                out.push(line);
            }
            Line::Model(_) => left += 1,
            other => out.push(other),
        }
    }
    (out, left)
}

/// What the last line of a list says where `capped` left `left` models out.
pub(crate) fn more_words(left: usize) -> String {
    tr_n!(left, "{n} more model; type to narrow the list", "{n} more models; type to narrow the list", n = crate::diff::thousands(left))
}

/// The presses of the arrow down that a walk to a row has besides one for each row on the way: the first goes to the field, which a menu begins at, and one more lights the row.
const PRESSES_BESIDES_ROWS: usize = 2;

/// How many presses of the arrow down light the first model that `which` picks, in a list that opens with no row lit: the first press goes to the field, which a menu begins at, and then one for
/// each row that can be chosen up to the model, and one more to light it. A label of a group is passed by, and the field is the one row that is not in `lines`.
///
/// A row is picked by what it is known by while the list is made again under it (a word typed, the agent's models read anew, a star pressed): its value, `row.value == lit`, and not its name or
/// the place it had. Two routes of one name are two rows, and a light that followed the name would move to the other route; a row that is no longer in the list (searched away, or not listed
/// any more) is None, and no other row is lit in its place, so that the key that takes the light's row never takes another. A row that `capped` leaves out is not in `lines`: `keep` of it says
/// that the row that is lit stays.
pub(super) fn presses_to(lines: &[Line<'_>], which: &dyn Fn(&chat_options::ModelRow) -> bool) -> Option<usize> {
    let mut before = 0;
    for line in lines {
        match line {
            Line::Model(row) if which(row) => return Some(before + PRESSES_BESIDES_ROWS),
            Line::Model(_) => before += 1,
            _ => {}
        }
    }
    None
}

/// How many presses of the arrow down light the model in use in a list that opens with no row lit and the model in use out of the first rows (`FIRST_SCREEN`; `presses_to`). None where no
/// model is in use, or it is among the first rows: the list opens at its top and there is nothing to walk to.
pub(super) fn presses_to_in_use(lines: &[Line<'_>]) -> Option<usize> {
    presses_to(lines, &|row| row.current).filter(|presses| presses - PRESSES_BESIDES_ROWS >= FIRST_SCREEN)
}

/// What the list of `Effort` lists: the levels the agent has for how much the model thinks, in its own order, and under them in small
/// print what the agent says of them where it says something (omp, of a model that has no levels of its own to choose).
pub(super) fn levels_plan(control: &chat_options::ModelControl) -> Vec<Line<'_>> {
    control.levels.iter().map(Line::Level).chain(control.levels_note.as_deref().map(Line::Note)).collect()
}

/// What the list of `Context` lists: the sizes of the window that the model has, as the agent has them.
pub(super) fn context_plan(control: &chat_options::ModelControl) -> Vec<Line<'_>> {
    control.context.iter().flat_map(|context| context.rows.iter()).map(Line::Context).collect()
}

/// A menu that begins with a field to search in. `fill` puts the rest of the menu in for what is typed so far (nothing, when it opens);
/// it is the same for every query, so that the menu has one shape and the field is all that is added. When the words change the menu is
/// made again, with the field the same one, and the first row that is left is the one that is lit: Enter takes it. `view` is the chat,
/// which is told where the field is as the menu is made, for a script's `type` to say its words there while the keyboard is in it. `walk` is how many presses of the arrow down
/// light the model in use where it is far down the list (`presses_to_in_use`): the menu is walked to it as it is first drawn, so that it opens with that row
/// in sight, and the keyboard is on that row and not on the field.
pub(super) fn with_field(
    menu: PopupMenu,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
    live: LiveTheme,
    view: WeakEntity<ChatView>,
    walk: Option<usize>,
    fill: impl Fn(PopupMenu, &str) -> PopupMenu + 'static,
) -> PopupMenu {
    with_field_asking(tr!("Search models"), Takes::AtOpen, menu, window, cx, live, view, walk, fill)
}

/// When the field of a list takes the keyboard (`with_field_asking`).
#[derive(Clone, Copy)]
pub(super) enum Takes {
    /// The list is a menu of its own: the field has the keyboard as the menu opens.
    AtOpen,
    /// The list is a row of another menu, which makes it when that menu is made and draws it only while its row is lit: the field has the keyboard when the keyboard goes into the list (the arrow
    /// to the right on its row), and not when the row is only passed by or pointed at, or the menu opens. The draw of the field's row sees the keyboard come in (`Arrival`).
    OnEntry,
}

/// `with_field` for a list of another kind (the voices of a call): `ask` is what the empty field says, and `takes` when the field has the keyboard. The field, its row, its keys and the way the
/// list is made again for what is typed are the same.
#[allow(clippy::too_many_arguments)]
pub(super) fn with_field_asking(
    ask: &'static str,
    takes: Takes,
    menu: PopupMenu,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
    live: LiveTheme,
    view: WeakEntity<ChatView>,
    walk: Option<usize>,
    fill: impl Fn(PopupMenu, &str) -> PopupMenu + 'static,
) -> PopupMenu {
    let field = cx.new(|cx| Field::new(ask, live.get(), 12.5, window, cx));
    let focus = field.read(cx).focus.clone();
    let known = field.downgrade();
    // The walk is made once, by the first draw of the field's row: it is the first time that the menu is on the screen to take the presses.
    let (walks, walk) = (walk.is_some(), Rc::new(Cell::new(walk)));
    // A list that is a row of another menu is not given the keyboard as it is made: the draw of its field's row gives it when the key that enters the list has put it there.
    let arrival = matches!(takes, Takes::OnEntry).then(|| Arrival { own: gpui_kit::Focusable::focus_handle(&menu, cx), field: focus.clone(), taken: Rc::new(Cell::new(false)) });
    // The field is given to what makes the menu each time, not kept by it: what the field's listener holds lives as long as the field, and
    // a field that held itself would never be let go of when its menu is shut.
    let build = Rc::new(move |menu: PopupMenu, query: &str, field: &Entity<Field>| fill(menu.item(field_item(field, live.clone(), walk.clone(), arrival.clone())), query));
    {
        let build = build.clone();
        cx.subscribe_in(&field, window, move |menu: &mut PopupMenu, field, _: &FieldEvent, window, cx| {
            let query = field.read(cx).text().to_string();
            menu.rebuild(window, cx, |menu, _, _| build(menu, &query, field));
            highlight(searching(&query), window, cx);
        })
        .detach();
    }
    // After the menu is made, whatever way the keyboard comes to the field: the chat is told where the field is, for a script's `type` to say its words there (`type_text` asks whether the field has the
    // keyboard, so a list that is not the one in use is not typed into). A menu of its own takes the keyboard for itself here: the field has it after that, so that what is typed is what is searched
    // for, and the first press of the arrow down begins at the first row.
    window.defer(cx, move |window, cx| {
        if matches!(takes, Takes::AtOpen) {
            focus.focus(window, cx);
            // A menu that is walked to the model in use (`walk`) is walked from where it begins, with no row lit.
            if !walks {
                press_down(1, window, cx);
            }
        }
        view.update(cx, |chat, _| chat.model_search = Some(known)).ok();
    });
    build(menu, "", &field)
}

/// What gives the keyboard to the field of a list that is a row of another menu (`Takes::OnEntry`). The row of the field asks it as it is drawn, which is only while the list is lit: the key
/// that enters the list (the arrow to the right on its row) gives the keyboard to the list's own handle, and the next draw sees it there and sends it on to the field, once. A focus event would
/// say the same, but the window drops the focus paths of its frames while it is not in front (`Window::draw`), and in a scripted run the key to the right left the keyboard on the list for good:
/// the draw is what every frame has.
#[derive(Clone)]
struct Arrival {
    /// The handle of the list: the keyboard is in it or in what is in it (the field) once the list is entered.
    own: FocusHandle,
    field: FocusHandle,
    /// Whether the keyboard was sent on since the list was entered, so that a key that moves it off the field is not undone by the next draw. The list is not entered while the keyboard is
    /// elsewhere (the menu's own rows have it while the list is only lit or pointed at), which is how it is let go of.
    taken: Rc<Cell<bool>>,
}

impl Arrival {
    /// Asked by each draw of the field's row. A focus is not moved inside a draw, so the move is made when the draw is over.
    fn asked(&self, window: &mut Window, cx: &mut App) {
        if !self.own.contains_focused(window, cx) {
            self.taken.set(false);
        } else if !self.field.contains_focused(window, cx) && !self.taken.replace(true) {
            let field = self.field.clone();
            window.defer(cx, move |window, cx| field.focus(window, cx));
        }
    }
}

/// Lights the first row that is left, as the arrows would. The menu cannot be told which row to light, and it starts at its first item
/// when the arrow down is pressed with none lit, which here is the row of the field, that cannot be chosen: the second press goes to the
/// first row. With nothing typed no row is lit for the user: the field's row is where the arrows begin.
fn highlight(has_words: bool, window: &mut Window, cx: &mut Context<PopupMenu>) {
    let presses = if has_words { 2 } else { 1 };
    window.defer(cx, move |window, cx| press_down(presses, window, cx));
}

fn press_down(times: usize, window: &mut Window, cx: &mut App) {
    for _ in 0..times {
        window.dispatch_action(Box::new(gpui_kit::base::actions::SelectDown), cx);
    }
}

/// The row of the field (`field_row`), with a hairline under it. It cannot be chosen and is not lit when it is pointed at; it is `chat-model-search` to a script.
fn field_item(field: &Entity<Field>, live: LiveTheme, walk: Rc<Cell<Option<usize>>>, arrival: Option<Arrival>) -> PopupMenuItem {
    let field = field.clone();
    crate::controls::menu_item(move |window, cx| {
        // An action reaches only what has been drawn: the arrows are pressed when this draw is over, and the menu scrolls to the row that the last of them lights.
        if let Some(presses) = walk.take() {
            window.defer(cx, move |window, cx| press_down(presses, window, cx));
        }
        if let Some(arrival) = &arrival {
            arrival.asked(window, cx);
        }
        let theme = live.get();
        let row = named(field_row(&theme, &field, cx), || "chat-model-search".to_string());
        under_field(&theme, FIELD + S1, row.into_any_element())
    })
    .disabled(true)
    // An icon that shows nothing: a menu keeps the place before its words that a check takes only while some row is checked, and the
    // row that is checked may be searched away. With this one the rows stay where they are as the words are typed.
    .icon(gpui_kit::component::Icon::empty())
}

/// The button that empties the search, at the end of its row while there are words in it (`chat-model-search-clear` to a script): a press empties the field, so the list comes
/// back whole, and the keyboard stays in the field for the next words. The field of the menu's own list and the one under the row of tabs have the one button.
pub(super) fn clear_button(field: &Entity<Field>, theme: &Theme, cx: &App) -> Option<AnyElement> {
    if field.read(cx).text().is_empty() {
        return None;
    }
    let field = field.clone();
    let button = crate::controls::small_button("chat-model-search-clear", assets::CLOSE, *theme).on_click(move |_: &ClickEvent, window, cx| {
        field.update(cx, |field, cx| field.clear(window, cx));
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    Some(named(button, || "chat-model-search-clear".to_string()).into_any_element())
}

#[cfg(test)]
mod cap_tests;
#[cfg(test)]
mod lit_tests;
#[cfg(test)]
mod real_lists_tests;
#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod text_folding_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use chat_options::{LevelRow, ModelControl, ModelRow};

    fn row(value: &str, title: &str, group: &str) -> ModelRow {
        ModelRow { value: value.into(), title: title.into(), tip: None, thinks: false, group: group.into(), current: false }
    }

    #[test]
    fn joined_versions_keep_the_selection_key_in_the_filter() {
        let mut pick = row("opus", "GLM 5.3 Flash · opus", "");
        let words = words_of("glm-5.3-flash opus");
        assert!(matches(&pick, &words));
        pick.value = "haiku".into();
        pick.title = "GLM 5.3 Flash · haiku".into();
        assert!(!matches(&pick, &words));
        assert!(matches(&pick, &words_of("glm5.3")));
    }

    fn level(value: &str) -> LevelRow {
        LevelRow { value: value.into(), label: value.into(), tip: None, current: false }
    }

    /// The levels of a list, the one at `at` the level that is on.
    fn levels(words: &[&str], at: usize) -> Vec<LevelRow> {
        words.iter().enumerate().map(|(place, word)| LevelRow { current: place == at, ..level(word) }).collect()
    }

    fn control(rows: Vec<ModelRow>, levels: Vec<LevelRow>, note: Option<&str>) -> ModelControl {
        ModelControl {
            id: "model".into(),
            chip: String::new(),
            level: None,
            mark: String::new(),
            searchable: rows.len() > 8,
            rows,
            levels_id: (!levels.is_empty() || note.is_some()).then(|| "effort".to_string()),
            levels_title: "Thinking".into(),
            levels,
            levels_note: note.map(str::to_string),
            fast: None,
            context: None,
            forced: None,
            ran: None,
            recommended: Vec::new(),
            efforts: Vec::new(),
        }
    }

    /// The same, for an agent that has a Fast mode that is off.
    fn with_fast(control: ModelControl) -> ModelControl {
        let fast = chat_options::OtherControl {
            id: "fast-mode".into(),
            name: "Fast mode".into(),
            kind: chat_options::OtherKind::Switch { on: false, on_value: "true".into(), off_value: "false".into() },
            note: Some("1.5x speed".into()),
            rows: Vec::new(),
            chip: None,
            marked: false,
        };
        ModelControl { fast: Some(fast), ..control }
    }

    fn models() -> Vec<ModelRow> {
        vec![
            row("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5", "Anthropic"),
            row("anthropic/claude-haiku-4-5", "Claude Haiku 4.5", "Anthropic"),
            row("openai/gpt-5.2", "GPT-5.2", "OpenAI"),
            row("openai/o3", "o3", "OpenAI"),
            row("deepseek/deepseek-reasoner", "DeepSeek R1", "DeepSeek"),
        ]
    }

    /// The plan in words: `[Group]` for a label, the title of a model, `>level` for a level, `#size` for a size of the
    /// window, `"note"` for the note, `<none>` for what is said when nothing matches.
    fn told(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|line| match line {
                Line::Group(name) => format!("[{name}]"),
                Line::Model(row) => row.title.clone(),
                Line::Level(level) => format!(">{}", level.value),
                Line::Context(size) => format!("#{}", size.value),
                Line::Note(note) => format!("\"{note}\""),
                Line::Nothing => "<none>".to_string(),
                Line::More(left) => format!("+{left}"),
            })
            .collect()
    }

    #[test]
    fn with_nothing_typed_every_model_stays_and_each_group_is_told_once_before_its_first_row() {
        let control = control(models(), Vec::new(), None);
        let all = ["[Anthropic]", "Claude Sonnet 4.5", "Claude Haiku 4.5", "[OpenAI]", "GPT-5.2", "o3", "[DeepSeek]", "DeepSeek R1"];
        assert_eq!(told(&plan(&control, "")), all);
        assert_eq!(told(&plan(&control, "   ")), all, "a query of spaces is no query");
    }

    #[test]
    fn a_group_that_has_no_row_left_is_not_told_and_one_that_has_keeps_its_label() {
        let control = control(models(), Vec::new(), None);
        assert_eq!(told(&plan(&control, "sonnet")), ["[Anthropic]", "Claude Sonnet 4.5"]);
        assert_eq!(told(&plan(&control, "5")), ["[Anthropic]", "Claude Sonnet 4.5", "Claude Haiku 4.5", "[OpenAI]", "GPT-5.2"]);
        assert_eq!(told(&plan(&control, "zzz")), ["<none>"], "nothing matches: no label stands alone, and the menu says so");
    }

    #[test]
    fn every_word_must_be_somewhere_in_the_name_the_value_or_the_group() {
        let control = control(models(), Vec::new(), None);
        assert_eq!(told(&plan(&control, "claude 4.5")), ["[Anthropic]", "Claude Sonnet 4.5", "Claude Haiku 4.5"]);
        assert_eq!(told(&plan(&control, "haiku sonnet")), ["<none>"], "both words are asked for");
        assert_eq!(told(&plan(&control, "OPENAI")), ["[OpenAI]", "GPT-5.2", "o3"], "the case does not matter, and the group is searched too");
        assert_eq!(told(&plan(&control, "reasoner")), ["[DeepSeek]", "DeepSeek R1"], "the value is searched, not only the name");
    }

    #[test]
    fn rows_without_a_group_have_no_label_and_a_group_that_comes_back_is_told_again() {
        let plain = control(vec![row("a", "A", ""), row("b", "B", "")], Vec::new(), None);
        assert_eq!(told(&plan(&plain, "")), ["A", "B"]);
        let apart = control(vec![row("a", "A", "One"), row("b", "B", "Two"), row("c", "C", "One")], Vec::new(), None);
        assert_eq!(told(&plan(&apart, "")), ["[One]", "A", "[Two]", "B", "[One]", "C"]);
    }

    #[test]
    fn the_list_of_models_has_nothing_of_how_much_it_thinks_that_is_the_list_of_effort() {
        // Before the first menu, the levels and the note of omp stood under the models, set apart by a rule: now they have a list of their own.
        let omp = control(vec![row("a", "A", ""), row("b", "B", "")], levels(&["off", "auto"], 0), Some("not a reasoning model"));
        assert_eq!(told(&plan(&omp, "")), ["A", "B"]);
        assert_eq!(told(&levels_plan(&omp)), [">off", ">auto", "\"not a reasoning model\""], "the note ends the list and is no row to choose");
        let claude = control(vec![row("a", "A", "")], levels(&["default", "low", "medium", "high", "max"], 3), None);
        assert_eq!(told(&plan(&claude, "")), ["A"]);
        assert_eq!(told(&levels_plan(&claude)), [">default", ">low", ">medium", ">high", ">max"], "every level is a row, whatever their number or their order");
        let odd = control(vec![row("a", "A", "")], levels(&["high", "low", "medium", "slow"], 0), None);
        assert_eq!(told(&levels_plan(&odd)), [">high", ">low", ">medium", ">slow"], "the agent's own order, nothing made up or put in another");
        assert!(levels_plan(&control(vec![row("a", "A", "")], Vec::new(), None)).is_empty(), "no levels, no list");
    }

    #[test]
    fn the_list_of_context_is_the_sizes_the_agent_has_and_nothing_where_it_has_none() {
        let size = |value: &str, current: bool| LevelRow { current, ..level(value) };
        let mut with = control(vec![row("a", "A", "")], Vec::new(), None);
        assert!(context_plan(&with).is_empty());
        with.context = Some(chat_options::ContextControl { id: "context".into(), rows: vec![size("standard", true), size("1m", false)] });
        assert_eq!(told(&context_plan(&with)), ["#standard", "#1m"]);
        assert_eq!(told(&plan(&with, "")), ["A"], "the sizes are not among the models");
    }

    #[test]
    fn fast_mode_is_no_line_of_the_list_of_models_so_that_a_list_that_scrolls_scrolls_models_and_nothing_else() {
        // MENDED to the new fact: Fast mode stood first in this list with a rule under it; it is a button of the fixed row under the list now (`model_menu::foot_row`).
        let models = || vec![row("a", "A", ""), row("b", "B", "")];
        let fast = with_fast(control(models(), levels(&["low", "high"], 0), None));
        assert_eq!(told(&plan(&fast, "")), ["A", "B"], "the levels are not in this list, and Fast mode is not either");
        assert_eq!(told(&plan(&fast, "")), told(&plan(&control(models(), levels(&["low", "high"], 0), None), "")), "an agent that has a Fast mode lists what one that has none lists");
        // With no model to list nothing is listed.
        assert!(plan(&with_fast(control(Vec::new(), Vec::new(), None)), "").is_empty());
        let grouped = with_fast(control(vec![row("a", "A", "One"), row("b", "B", "Two")], Vec::new(), None));
        assert_eq!(told(&plan(&grouped, "")), ["[One]", "A", "[Two]", "B"]);
    }

    #[test]
    fn fast_mode_is_not_listed_while_a_query_is_typed_it_is_not_what_is_searched_for() {
        let fast = with_fast(control(models(), levels(&["low", "medium", "high"], 1), None));
        assert_eq!(told(&plan(&fast, "sonnet")), ["[Anthropic]", "Claude Sonnet 4.5"], "a narrowed list has the rows that match and nothing else");
        assert_eq!(told(&plan(&fast, "fast")), ["<none>"], "no model has these words: Fast mode is not found by searching the models");
        assert_eq!(told(&plan(&with_fast(control(Vec::new(), Vec::new(), None)), "fast")), ["<none>"]);
    }

    #[test]
    fn an_agent_with_nothing_to_choose_has_an_empty_plan() {
        assert!(plan(&control(Vec::new(), Vec::new(), None), "").is_empty(), "no models and no Fast mode: nothing is listed");
        assert_eq!(told(&plan(&control(Vec::new(), levels(&["low"], 0), None), "low")), ["<none>"], "levels are not searched");
    }

    /// Sixty models with the one at `at` in use (none where `at` is past the list), in groups of ten under labels where `grouped` says so.
    fn sixty(at: usize, grouped: bool) -> ModelControl {
        let rows = (0..60).map(|place| ModelRow { current: place == at, ..row(&format!("m{place}"), &format!("Model {place}"), if grouped { ["Ten", "Twenty", "Thirty"][place / 20] } else { "" }) }).collect();
        control(rows, Vec::new(), None)
    }

    #[test]
    fn a_list_with_the_model_in_use_far_down_it_is_walked_to_that_row_and_one_with_it_among_the_first_rows_is_not() {
        // From a menu with no row lit: a press for the field, one for each row that can be chosen on the way, and one that lights the model.
        assert_eq!(presses_to_in_use(&plan(&sixty(59, false), "")), Some(61));
        assert_eq!(presses_to_in_use(&plan(&sixty(6, false), "")), Some(8));
        // Among the first rows the list opens in sight of it, and nothing is walked.
        assert_eq!(presses_to_in_use(&plan(&sixty(5, false), "")), None);
        assert_eq!(presses_to_in_use(&plan(&sixty(0, false), "")), None);
        assert_eq!(presses_to_in_use(&plan(&sixty(60, false), "")), None, "no model in use, nothing to walk to");
        // A label of a group is no row that can be chosen, so it is not pressed on the way.
        assert_eq!(presses_to_in_use(&plan(&sixty(30, true), "")), Some(32));
        // MENDED to the new fact: Fast mode was a row that could be chosen at the top of this list, one press more on the way; it is under the list now and no press of the list's walk.
        let fast = with_fast(sixty(5, false));
        assert_eq!(told(&plan(&fast, ""))[..2], ["Model 0", "Model 1"]);
        assert_eq!(presses_to_in_use(&plan(&fast, "")), None, "the sixth model is among the first rows with or without Fast mode");
        assert_eq!(presses_to_in_use(&plan(&with_fast(sixty(6, false)), "")), Some(8), "and the seventh is walked to in the presses that it takes without it");
    }

    #[test]
    fn the_menu_is_searched_only_where_a_word_is_typed() {
        assert!(!searching("") && !searching("  \t "));
        assert!(searching("gpt") && searching(" gpt "));
    }
}
