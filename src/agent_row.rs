//! The one row of an agent's panel (`build159_one_agent_row`; `research34`, Q6 of his A544a: "ONE row for every agent panel").
//!
//! Six panels said an agent in six ways: the card of a tab (a plain mark, the name over its folder, a word), the family card over the
//! field (a dot, the name, its words, Open and Stop), the roster of subagents (a dot, a handle and `0 tools · 0 tokens`), the helpers of
//! the rail's card (a name with no door), the Board's cards and the Agent list. The same agent was a tile in one, a dot in another and a
//! name with two zeros in a third, and a person had to learn each. A row has ONE anatomy:
//!
//! ```text
//! [mark]  Name   state word · age                          [Open] [Stop]
//!         what it says now, one line
//!         folder · branch · model · level
//! ```
//!
//! `lines` is what a row SAYS, a function of its facts and of the room it has, so that one table pins it at three widths; `draw` is how
//! it STANDS, the shape that the card of a tab had since `build147` (the mark and the right end stand in the middle of the lines, a row
//! is `anatomy::ROW` high at the least and grows with its lines). The caller keeps what is its own: the mark (a tile, a plain glyph, a
//! dot: the look of its place), the buttons, the probe names of its pieces and what a press does. Nothing here knows a pane.
//!
//! What gives way when the row is narrow is what stands BESIDE the name: the age first, then the word (the mark says how the agent
//! stands, in its colour). What stands UNDER the name never gives way, it is cut at its end by the box.

use crate::design::card as anatomy;
use crate::facts::Tone;
use crate::mark::Status;
use crate::rail::Look;
use crate::scale::px;
use crate::theme::Theme;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{AnyElement, Div, Hsla, IntoElement, ParentElement, SharedString, Styled, div};
use gpui_kit::{ElementId, InteractiveElement as _, Stateful, StatefulInteractiveElement as _};
use crate::design::{Form, Lit, Shaped};

/// The box of a row's mark, in points: the card's plain glyph and the 16 point tile both fit it.
pub const MARK: f32 = 16.0;
/// How far in a program that another one began stands. Nothing comes before its mark: it is no git branch, and its mark already says which agent it is.
pub const KID: f32 = 10.0;
/// The size of the dot that tells how a row stands (`Row::dot`), before the state word.
pub const STATE_DOT: f32 = 6.0;
/// What that dot takes of the room at the row's end: its size and the gap that it keeps to the word.
pub const DOT_ROOM: f32 = STATE_DOT + 5.0;
/// The box of a button at the end of a row (`action_button`): the icon button's.
pub const BUTTON: f32 = crate::controls::ICON_BUTTON;
/// The room (in points, what the words have: the row less its mark and its buttons) from which a row says the age after the word.
pub const AGE_AT: f32 = 200.0;
/// The room from which a row says its state word at all.
pub const WORD_AT: f32 = 140.0;
/// The size of the line under the name that says where the agent is and what it runs on, and of the word and the age at the right of the row. A panel that fits the facts to the room it has
/// (the card of a tab: `tab_facts::fit`) measures them at these sizes, so that the box and the measure are one.
pub const PLACE_SIZE: f32 = 11.0;
pub const END_SIZE: f32 = 11.5;
/// The size of a row's name, and what stands between it and the place that stands beside it (`Row::beside`): a panel that puts the place on the name's line fits it to the
/// room that is left after the name, so it measures the name at this size.
pub const NAME_SIZE: f32 = 12.0;
pub const BESIDE_GAP: f32 = 6.0;

/// What a row is made of: the facts of ONE agent, or of a program, as a panel knows them. Every piece but the name may be unknown, and a
/// piece that is unknown is not drawn (nothing is made up, no `0 tools`).
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// What it is called: its name, or for a subagent what it was asked to do.
    pub name: String,
    /// How it stands, in a word of `activity::state_word` (`Working`, `Needs you`, `Done`, `Failed`); none for a program that has no state.
    pub word: Option<String>,
    /// For how many seconds it has stood so. It is said from a minute: under that it is not news, and a row that nothing redraws is never
    /// wrong by it (the state line of a tab is told the same way).
    pub held: Option<u64>,
    /// What it says or does now, one line: what an agent said last, what a subagent runs, why it failed.
    pub says: Option<String>,
    /// Where it is and what it runs on, each as it is known: the folder, the branch, the model with its level.
    pub folder: Option<String>,
    pub branch: Option<String>,
    pub how: Option<String>,
    /// How the word is set: the colour of what waits, of what failed, else the quiet one.
    pub tone: Tone,
    /// How the mark says it stands (`mark::Status`): when it is known its colour, `word_colour`, is the word's.
    pub status: Option<Status>,
    /// A program that another one began, as an agent began a helper: an indent comes first.
    pub kid: bool,
    /// The state is told with a dot before its word, in the colour of the dot of the mark (`Status::colour`), when the row has a state and says its word: the look of
    /// the card of the agents over a Thread, which the rows of the rail and of the tab's card may take too. A row that does not ask has the word alone, as it had.
    pub dot: bool,
    /// The place (the folder, the branch, the model) stands on the line of the name, after it in the quietest ink, and not on a line under it: the look of the tab's card, where a pane is ONE
    /// line and a second line is only for what its agent says while it works (his A1013d). The panel that asks for it fits the place to what the line has left after the name
    /// (`NAME_SIZE`, `BESIDE_GAP`); a row that does not ask has it under the name, as it had.
    pub beside: bool,
    /// How many lines what it says may take before it is cut: one, as every panel has it, and more for the words that are the point of a row (a stack's card puts the latest reply of the
    /// stack under the name of whoever said it).
    pub says_lines: usize,
}

impl Default for Row {
    fn default() -> Row {
        Row {
            name: String::new(),
            word: None,
            held: None,
            says: None,
            folder: None,
            branch: None,
            how: None,
            tone: Tone::Calm,
            status: None,
            kid: false,
            dot: false,
            beside: false,
            says_lines: 1,
        }
    }
}

impl Row {
    /// The row of an agent that stands as `look` says, whose finish has not been looked at if `unseen`: the word of the look, its tone and the
    /// mark it has in a tab. Every panel that has a look asks this, so the word and the colour of one state are the same in all of them.
    pub fn standing(name: impl Into<String>, look: Look, unseen: bool) -> Row {
        Row {
            name: name.into(),
            word: Some(look.word().to_string()),
            tone: tone_of(look),
            status: Status::of(look, unseen),
            ..Row::default()
        }
    }
}

impl Row {
    /// The row of a program of a tab (`facts::ProgramRow`): what the card of a tab has always said of it, and now its age and its model where its
    /// agent is known to have them. `status` is how the mark of its pane says it stands, where the card draws one. It is one line (`beside`: the folder stands after the name), with a
    /// second one only for an agent that works, which says there what it does (`ProgramRow::said_line`).
    pub fn of_program<M>(row: &crate::facts::ProgramRow<M>, status: Option<Status>) -> Row {
        Row {
            name: row.name.clone(),
            word: row.word.clone(),
            held: row.held,
            says: row.said_line().map(str::to_string),
            folder: row.folder.clone(),
            branch: None,
            how: row.how.clone(),
            tone: row.tone,
            status,
            kid: row.kid,
            dot: false,
            beside: true,
            says_lines: 1,
        }
    }
}

/// How a look sets its word: what asks in the colour of waiting and what failed in the colour of failing; the rest is quiet.
pub fn tone_of(look: Look) -> Tone {
    match look {
        Look::Waiting => Tone::Waiting,
        Look::Error => Tone::Failing,
        Look::Working | Look::Done | Look::Idle => Tone::Calm,
    }
}

/// How long an agent has been as it is, in the one ladder of the window (`elapsed::span`: `1m`, `4m`, `2h`), from a minute: none under it.
pub fn age_words(held: u64) -> Option<String> {
    (held >= 60).then(|| crate::elapsed::span(held))
}

/// What a row says, line by line, once the room is known (`lines`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lines {
    pub name: String,
    pub word: Option<String>,
    pub age: Option<String>,
    pub says: Option<String>,
    /// `folder · branch · model`, whatever of it is known.
    pub place: Option<String>,
}

impl Lines {
    /// The row as its words read, a line for each: `Name  Word · age`, what it says, where it is. A panel of another shape (the Board's card)
    /// that says the same facts reads the same, which is what its table pins: only the tables ask for it.
    #[cfg(test)]
    pub fn text(&self) -> String {
        let mut first = self.name.clone();
        if let Some(word) = &self.word {
            first.push_str("  ");
            first.push_str(word);
            if let Some(age) = &self.age {
                first.push_str(" \u{b7} ");
                first.push_str(age);
            }
        }
        [Some(first), self.says.clone(), self.place.clone()].into_iter().flatten().collect::<Vec<_>>().join("\n")
    }
}

/// What a row says in `room` points: the name and what it says and where it is always (a line under the name is cut at its end by its box),
/// the state word from `WORD_AT` and the age after it from `AGE_AT`.
pub fn lines(row: &Row, room: f32) -> Lines {
    let word = row.word.clone().filter(|_| room >= WORD_AT);
    let age = row.held.and_then(age_words).filter(|_| word.is_some() && room >= AGE_AT);
    let place = [row.folder.as_deref(), row.branch.as_deref(), row.how.as_deref()]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .collect::<Vec<_>>();
    Lines {
        name: row.name.clone(),
        word,
        age,
        says: row.says.clone().filter(|says| !says.trim().is_empty()),
        place: (!place.is_empty()).then(|| place.join(" \u{b7} ")),
    }
}

/// The ink of the words of a fact from its tone, the one place that says it: `calm` for what is quiet, `warn` for what changed and for what
/// waits for the person, `danger` for what failed. These are words, read at 4.5 to 1, so what waits is not in `waiting`, the colour of its
/// dot (which is made to be seen at 3 to 1); `look_rules` refuses it to `text_color`.
pub fn tone_ink(tone: Tone, calm: Hsla, theme: &Theme) -> Hsla {
    match tone {
        Tone::Calm => calm,
        Tone::Dirty => theme.warn,
        Tone::Failing => theme.danger,
        Tone::Waiting => theme.warn,
    }
}

/// The ink of a row's state word: the colour of the words of its mark where it has one, else its tone's.
pub fn word_ink(row: &Row, theme: &Theme) -> Hsla {
    match row.status {
        Some(status) => status.word_colour(*theme),
        None => tone_ink(row.tone, crate::widgets::tip_hint(*theme), theme),
    }
}

/// A mark at the corner of a panel, with nothing to see, that says how wide the panel is (in points of the design), so that the next frame draws
/// its rows for that room (`lines`). A panel that was made wider or narrower asks for the frame at once through `changed`. Until it has been
/// drawn once the room is none, and a caller takes a wide one: the first frame is the whole anatomy.
pub fn width_mark(seen: &std::rc::Rc<std::cell::Cell<f32>>, changed: impl Fn(&mut gpui_kit::App) + Clone + 'static) -> AnyElement {
    let seen = seen.clone();
    gpui_kit::canvas(
        move |bounds, _, cx| {
            let wide = crate::scale::design(f32::from(bounds.size.width));
            if (seen.get() - wide).abs() >= 1.0 {
                seen.set(wide);
                let changed = changed.clone();
                cx.defer(move |cx| changed(cx));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The names a script knows the pieces of a row by; a piece with no name is not named. A caller keeps the names its panel always had.
#[derive(Default)]
pub struct Names {
    pub word: Option<String>,
    pub age: Option<String>,
    pub says: Option<String>,
    pub place: Option<String>,
}

/// What a row is drawn with that only its caller can make.
pub struct Parts {
    /// The mark, in a box of `MARK` that the caller makes (its look is the panel's: a tile, a plain glyph).
    pub mark: AnyElement,
    /// What stands at the right end when the row has no state word to say: the memory of a program.
    pub tail: Option<AnyElement>,
    /// The buttons at the right end, in the order they are given.
    pub actions: Vec<AnyElement>,
    pub names: Names,
}

/// A piece with its name, where it has one.
fn named(piece: Div, name: Option<String>) -> Div {
    match name {
        Some(name) => crate::probe::named(piece, move || name),
        None => piece,
    }
}

/// The row, drawn: the mark, the lines (the name, what it says, where it is), the state word with its age, and the buttons, all in the middle
/// of the height of the lines. `room` is what the words have (see `AGE_AT`). A row is `anatomy::ROW` high at the least and grows with its lines.
pub fn draw(row: &Row, room: f32, theme: Theme, parts: Parts) -> Div {
    let Parts { mark, tail, actions, names } = parts;
    let said = lines(row, room);
    let loud = matches!(row.tone, Tone::Failing | Tone::Waiting);
    let ink = word_ink(row, &theme);
    let says = said.says.map(|says| {
        let words = div().text_size(px(11.0)).line_height(px(13.0)).text_color(theme.text_dim).child(SharedString::from(says));
        // One line is cut at its end by its box; the words that are the point of a row may take more, and the last of them is cut.
        let words = if row.says_lines > 1 { words.line_clamp(row.says_lines).text_ellipsis() } else { words.truncate() };
        named(words, names.says)
    });
    let place = said.place.map(|place| {
        named(div().truncate().text_size(px(PLACE_SIZE)).line_height(px(13.0)).text_color(theme.text_faint).child(SharedString::from(place)), names.place)
    });
    let name = div().truncate().text_size(px(NAME_SIZE)).line_height(px(15.0)).text_color(theme.text).child(SharedString::from(said.name));
    // The place beside the name takes what the line has left after it (the panel fitted it to that room); under the name it has the width of the words.
    let (first, under) = if row.beside {
        (div().flex().items_center().gap(px(BESIDE_GAP)).child(name.min_w_0()).children(place.map(|place| place.flex_1().min_w_0())), None)
    } else {
        (name, place)
    };
    let words = div().flex_1().min_w_0().flex().flex_col().justify_center().child(first).children(says).children(under);
    // The word and its age are one piece at the right: the word in the colour of how the agent stands and, medium where it is loud, then
    // how long it has been so, quiet.
    let end = match said.word {
        Some(word) => {
            // The dot of how it stands comes before the word, in the colour of the mark's dot: the word is read in `word_colour`, which is the ink that reads as text.
            let dot = row.dot.then_some(row.status).flatten();
            if let Some(name) = names.word.as_deref() {
                note_inks(name, ink, None);
                if let Some(status) = dot {
                    note_inks(&format!("{name}-dot"), status.colour(theme), None);
                }
            }
            let work_id = format!("{}-work", names.word.as_deref().unwrap_or(&row.name));
            let dot = dot.map(|status| match status {
                // An agent at work has the sign of work before its word, as it has at the corner of its tile, and not a dot.
                Status::Working => crate::work_motion::mark(crate::work_motion::Place::Elsewhere, crate::work_motion::Size::Row, false, status.colour(theme), crate::work_motion::Beat::own(work_id)),
                other => crate::widgets::dot(other.colour(theme), STATE_DOT).into_any_element(),
            });
            let word = named(
                div().flex_none().text_size(px(END_SIZE)).text_color(ink).when(loud, |this| this.font_weight(crate::theme::medium())).child(SharedString::from(word)),
                names.word,
            );
            let age = said.age.map(|age| named(div().flex_none().text_size(px(END_SIZE)).text_color(theme.text_faint).child(SharedString::from(age)), names.age));
            Some(div().flex_none().flex().items_center().gap(px(5.0)).children(dot).child(word).children(age).into_any_element())
        }
        None => tail,
    };
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .min_h(px(anatomy::ROW))
        .shaped(Form::Chip)
        .when(row.kid, |this| this.pl(px(KID)))
        .child(mark)
        .child(words)
        .children(end)
        .children(actions)
}

/// The picture of `Open` in a row's button: the arrow out of a box, in the ink it is given.
pub fn open_mark(ink: Hsla) -> gpui_kit::Svg {
    crate::workspace::glyph(crate::assets::OPEN, crate::controls::ICON, ink)
}

/// A button at the end of a row (`Open`, `Stop`): ONE look wherever a row of this anatomy has one. A picture of `BUTTON` points in the quiet ink at rest, with the ground of a
/// sunken thing under it while the pointer is on it or it is pressed, and the word it stands for as its tip. `picture` draws it in the ink it is given (`open_mark`, and for
/// Stop the one square that stops anything, `controls::stop_mark`). `harm` is the ink that the picture takes only while the pointer is on it (`Stop` is in `danger` then, and
/// quiet before); a button that does no harm has none. The caller gives the press, which does what the word says at once and asks nothing more, and the name a script knows the
/// button by.
pub fn action_button(id: impl Into<ElementId>, picture: fn(Hsla) -> gpui_kit::Svg, word: &'static str, harm: Option<Hsla>, theme: Theme) -> Stateful<Div> {
    use crate::design::Surface as _;
    let id = id.into();
    let group = SharedString::from(format!("{id}-pointed"));
    note_inks(&id.to_string(), theme.text_dim, harm);
    let picture = picture(theme.text_dim);
    let picture = match harm {
        Some(ink) => picture.group_hover(group.clone(), move |style| style.text_color(ink)),
        None => picture,
    };
    div()
        .id(id)
        .group(group)
        .size(px(BUTTON))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .lit(&theme, Lit::IconButton)
        .tab_stop(false)
        .tooltip(crate::widgets::tip_for_icon(word, None, theme))
        .child(picture)
}

#[cfg(test)]
thread_local! {
    /// What each named piece of a row was drawn in, last: the ink at rest and, where it has one, the ink while the pointer is on it.
    static INKS: std::cell::RefCell<std::collections::BTreeMap<String, (Hsla, Option<Hsla>)>> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// Says what a piece of a row is drawn in. The window keeps the ink of a text and of a picture to itself, so a window test asks what the row said it drew (`inks_drawn`),
/// the way `controls::pictures_drawn` is asked for pictures; in the app it is nothing.
#[cfg(test)]
pub(crate) fn note_inks(name: &str, at_rest: Hsla, pointed: Option<Hsla>) {
    INKS.with(|inks| {
        inks.borrow_mut().insert(name.to_string(), (at_rest, pointed));
    });
}

#[cfg(not(test))]
#[inline]
pub(crate) fn note_inks(_name: &str, _at_rest: Hsla, _pointed: Option<Hsla>) {}

/// What the pieces of the rows drawn so far on this thread said they were drawn in, by name.
#[cfg(test)]
pub(crate) fn inks_drawn() -> std::collections::BTreeMap<String, (Hsla, Option<Hsla>)> {
    INKS.with(|inks| inks.borrow().clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, word: Option<&str>, held: Option<u64>, says: Option<&str>, place: [Option<&str>; 3]) -> Row {
        Row {
            name: name.into(),
            word: word.map(str::to_string),
            held,
            says: says.map(str::to_string),
            folder: place[0].map(str::to_string),
            branch: place[1].map(str::to_string),
            how: place[2].map(str::to_string),
            ..Row::default()
        }
    }

    /// The three widths a row is drawn at in a window: a card of the Board or of a tab (room for everything), the Agents card of a Thread in a
    /// pane of a medium width, and the same card in the narrowest pane, where Open and Stop leave the words 86 points.
    const WIDE: f32 = 260.0;
    const MEDIUM: f32 = 170.0;
    const TIGHT: f32 = 86.0;

    #[test]
    fn the_row_at_three_widths() {
        let working = row(
            "builder",
            Some("Working"),
            Some(4 * 60),
            Some("Reading src/lib.rs"),
            [Some("~/code/cursio"), Some("main"), Some("Sonnet 5.5 \u{b7} high")],
        );
        let shell = row("zsh", None, None, None, [Some("~/code/cursio"), None, None]);
        let fresh = row("scout", Some("Needs you"), Some(40), None, [None, None, Some("GPT-5.5")]);
        let table = [
            // The whole anatomy: the word and the age beside the name, what it says, then folder, branch and model.
            (&working, WIDE, "builder  Working \u{b7} 4m\nReading src/lib.rs\n~/code/cursio \u{b7} main \u{b7} Sonnet 5.5 \u{b7} high"),
            // The age gives way first: it is the last thing said and the least needed.
            (&working, MEDIUM, "builder  Working\nReading src/lib.rs\n~/code/cursio \u{b7} main \u{b7} Sonnet 5.5 \u{b7} high"),
            // Then the word: the mark stands for it. What is under the name is still there, cut at its end by the box.
            (&working, TIGHT, "builder\nReading src/lib.rs\n~/code/cursio \u{b7} main \u{b7} Sonnet 5.5 \u{b7} high"),
            // A program with no state has no word and no age at any width, and its folder is what it says.
            (&shell, WIDE, "zsh\n~/code/cursio"),
            (&shell, TIGHT, "zsh\n~/code/cursio"),
            // Under a minute the age is not news; a piece that is unknown is not made up.
            (&fresh, WIDE, "scout  Needs you\nGPT-5.5"),
            (&fresh, TIGHT, "scout\nGPT-5.5"),
        ];
        for (row, room, text) in table {
            assert_eq!(lines(row, room).text(), text, "{} at {room}", row.name);
        }
    }

    #[test]
    fn an_age_is_said_from_a_minute_in_the_ladder_of_the_window() {
        assert_eq!([59, 60, 4 * 60, 80 * 60, 26 * 3600].map(age_words), [None, Some("1m".into()), Some("4m".into()), Some("1h".into()), Some("1d".into())]);
    }

    #[test]
    fn a_look_gives_a_row_its_word_its_tone_and_its_mark() {
        let asking = Row::standing("reviewer", Look::Waiting, false);
        assert_eq!((asking.word.as_deref(), asking.tone, asking.status), (Some("Needs you"), Tone::Waiting, Some(Status::Needs)));
        let failed = Row::standing("tests", Look::Error, true);
        assert_eq!((failed.word.as_deref(), failed.tone, failed.status), (Some("Failed"), Tone::Failing, Some(Status::Failed)));
        // What finished and was seen has no mark and the quiet word, as its tab has.
        let done = Row::standing("builder", Look::Done, false);
        assert_eq!((done.word.as_deref(), done.tone, done.status), (Some("Done"), Tone::Calm, None));
    }
}
