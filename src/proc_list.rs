//! One row of a list of processes, drawn once (`build157`, Pack 1 item 5). A Terminal pane's head and a Thread's foot both list what runs, and
//! they know it from two places: the head's card from the window's own sample of the pane's processes (`workspace::proc_rows::ProcRow`), the
//! foot's from what the agent's own watch told (`running::Left`). The two know different things (the sample has the memory a process holds,
//! the watch how long it has been there and the last lines it printed), so each makes a `Row` of what it knows and this is the one place that
//! draws it: the mark, the name with the folder and the time quietly under it, the last lines it printed, how a Stop that was pressed has come
//! to, and at its end what the card puts there (a Stop, the memory). The hover card of a tab draws its rows in the kit of cards (`controls::card_kit`), with the mark of this
//! one (`mark_at`) and an end of its own.

use crate::design;
use crate::probe;
use crate::scale::px;
use crate::theme::Theme;
use crate::vendors::VendorId;
use crate::{controls, mark, widgets};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Div, ElementId, FontWeight, Hsla, InteractiveElement as _, ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, div,
};
use crate::design::{Form, Shaped};

/// How tall the first line of a row is: two lines of words, the name and the folder under it. It is the one other height a row of a list has.
pub(crate) const ROW_HEIGHT: f32 = controls::ROW_TWO;
/// How large the mark at the start of a row is.
pub(crate) const MARK: f32 = 20.0;

/// What the mark at the start of a row is: an agent's own, or, for any other program, the picture of what it runs on (Node's hexagon, the prompt).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lead {
    Agent(VendorId),
    Program,
}

/// What a row says under its name of how a Stop that was pressed stands, and the colour it says it in: the colour is the card's, as it knows the
/// ground the words are on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Said {
    pub(crate) words: String,
    pub(crate) ink: Hsla,
}

/// A process in a list, as the two cards know it. What a source does not know is `None` or empty, and is not drawn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    /// The process the row stands for: the names of its parts end with it.
    pub(crate) pid: u32,
    pub(crate) name: String,
    pub(crate) lead: Lead,
    /// The folder it runs in, as a person reads it (`~/web`).
    pub(crate) folder: Option<String>,
    /// How long it has been there (`42s`), where whoever listed it knows. The window's own sample of a pane has no start time to say.
    pub(crate) since: Option<String>,
    /// The last lines it printed, where it prints to a file the watch reads (the sample cannot).
    pub(crate) tail: Vec<String>,
    /// How a Stop that was pressed has come to, under the rest.
    pub(crate) said: Option<Said>,
    /// The row stands for Cursio's helper too, and says so when it is rested on.
    pub(crate) helper: bool,
}

/// The names that scripts and tests know the parts of a row by: `{prefix}-{part}-{scope}{pid}`. The head's are `pane-proc-name-61-300` (its
/// scope is the pane and a dash); a place that has no pane has no scope (`{prefix}-name-300`). The parts are `row`, `name`, `facts`, `tail` and `state`.
pub(crate) struct Names {
    pub(crate) prefix: &'static str,
    pub(crate) scope: String,
}

impl Names {
    pub(crate) fn of(&self, part: &str, pid: u32) -> String {
        format!("{}-{part}-{}{pid}", self.prefix, self.scope)
    }
}

/// The line under a name: the folder and how long, whichever the row has.
pub(crate) fn facts_line(folder: Option<&str>, since: Option<&str>) -> Option<String> {
    match (folder, since) {
        (Some(folder), Some(since)) => Some(format!("{folder} \u{b7} {since}")),
        (Some(only), None) | (None, Some(only)) => Some(only.to_string()),
        (None, None) => None,
    }
}

/// The part of a row that goes by `part` when the place gave names to its parts.
fn named_as<E: gpui_kit::ParentElement>(element: E, names: Option<&Names>, part: &str, pid: u32) -> E {
    match names {
        Some(names) => probe::named(element, || names.of(part, pid)),
        None => element,
    }
}

/// The mark at the start of a row.
fn mark_of(item: &Row, theme: Theme, id: ElementId) -> Div {
    mark_at(item, MARK, theme, id)
}

/// The same mark at another size: the hover card of a tab draws its rows in the kit of cards (`controls::card_kit`), whose picture is a tile of 24 points.
pub(crate) fn mark_at(item: &Row, size: f32, theme: Theme, id: ElementId) -> Div {
    let (tint, face) = match item.lead {
        Lead::Agent(vendor) => {
            let spec = vendor.spec();
            (widgets::Tint { rgb: mark::auto_rgb(spec.key), chosen: false }, widgets::Face::Logo(spec.logo))
        }
        Lead::Program => {
            let program = item.name.split_whitespace().next();
            (widgets::Tint { rgb: crate::workspace::SHELL_GREY, chosen: false }, widgets::Face::Glyph(mark::program_glyph(program).path()))
        }
    };
    mark::tile(size, tint, face, None, theme, id)
}

/// One row: the mark, the name with the folder and how long quietly under it (`quiet` is the colour of the quiet words on the card's ground), and
/// at the end what the place puts there (`end`: the memory and a Stop, a Stop alone, the memory and the words of how it stands); under them,
/// aligned with the name, the last lines it printed (in `mono`, where the place has the font) and what a Stop has come to. A row that stands for
/// Cursio's helper too says so when it is rested on. `names` is given where the place has parts that a script presses or reads.
pub(crate) fn row(
    item: &Row,
    quiet: Hsla,
    theme: Theme,
    id: impl Into<ElementId>,
    names: Option<&Names>,
    mono: Option<&SharedString>,
    end: Option<AnyElement>,
) -> Stateful<Div> {
    let id = id.into();
    let pid = item.pid;
    let facts = facts_line(item.folder.as_deref(), item.since.as_deref());
    let words = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .justify_center()
        .child(named_as(
            div().truncate().text_size(px(12.5)).line_height(px(16.0)).text_color(theme.text).child(SharedString::from(item.name.clone())),
            names,
            "name",
            pid,
        ))
        .children(facts.map(|facts| {
            named_as(div().truncate().text_size(px(11.0)).line_height(px(14.0)).text_color(quiet).child(SharedString::from(facts)), names, "facts", pid)
        }));
    let first = div()
        .w_full()
        .min_h(px(ROW_HEIGHT))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .child(mark_of(item, theme, ElementId::from((id.clone(), "mark"))))
        .child(words)
        .children(end);
    // The padding is the wrapper's, not the named line's: the box that a script reads begins where the words do, in line with the name.
    let under = |line: Div| div().w_full().min_w_0().pl(px(MARK + design::SM)).child(line);
    let tail = (!item.tail.is_empty()).then(|| {
        let lines = item.tail.iter().map(|line| {
            let line = div().w_full().min_w_0().truncate().text_size(px(11.0)).line_height(px(14.0)).text_color(theme.text_faint).child(SharedString::from(line.clone()));
            match mono {
                Some(font) => line.font_family(font.clone()),
                None => line,
            }
        });
        under(named_as(div().w_full().min_w_0().flex().flex_col().children(lines), names, "tail", pid))
    });
    let said = item.said.as_ref().map(|said| {
        under(named_as(
            div().w_full().min_w_0().text_size(px(11.0)).line_height(px(14.0)).text_color(said.ink).child(SharedString::from(said.words.clone())),
            names,
            "state",
            pid,
        ))
    });
    let line = div()
        .id(id)
        .w_full()
        .px(px(design::SM))
        .shaped(Form::Chip)
        .flex()
        .flex_col()
        .child(first)
        .children(tail)
        .children(said)
        .when(item.helper, |el| el.tooltip(widgets::tip(tr!("Includes Cursio's helper"), None, None, theme)));
    named_as(line, names, "row", pid)
}

/// A word that is a button, in the calm way's recipe for one (`widgets::Kind::Quiet`): nothing round it at rest, the wash of the design when it
/// is pointed at and the deeper one when it is pressed. It is `HIT` tall, so that it is found and pressed without aim, and it is a word and not a
/// picture that has to be guessed. The place gives it what a press does and the name that scripts know it by. Both cards have their Stop in
/// this one, so that a Stop is the same button wherever the row is.
pub(crate) fn word_button(id: impl Into<ElementId>, label: &'static str, ink: Hsla, theme: Theme) -> Stateful<Div> {
    let (wash, press) = (design::wash(&theme), design::press(&theme));
    div()
        .id(id)
        .h(px(controls::HIT))
        .px(px(design::SM))
        .flex()
        .flex_none()
        .items_center()
        .shaped(Form::Control)
        .map(|button| crate::controls::fade_fill_with_press(button, wash))
        .active(move |style| style.bg(press))
        .cursor_pointer()
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_under_a_name_has_the_folder_and_how_long_whichever_a_row_has() {
        assert_eq!(facts_line(Some("~/web"), Some("42s")).as_deref(), Some("~/web \u{b7} 42s"));
        assert_eq!(facts_line(Some("~/web"), None).as_deref(), Some("~/web"));
        assert_eq!(facts_line(None, Some("5m")).as_deref(), Some("5m"));
        assert_eq!(facts_line(None, None), None);
    }

    #[test]
    fn the_parts_of_a_row_are_named_by_the_place_that_draws_it() {
        let head = Names { prefix: "pane-proc", scope: "61-".to_string() };
        let foot = Names { prefix: "chat-running", scope: String::new() };
        assert_eq!(head.of("name", 300), "pane-proc-name-61-300");
        assert_eq!(foot.of("state", 4101), "chat-running-state-4101");
    }
}
