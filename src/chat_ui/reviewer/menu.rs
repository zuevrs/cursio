//! The list of `Ask an agent to review…`, in the shape of the library's menu as the list of agents of a Thread is (`agent_list`): a quiet heading, then a row for each agent
//! that is ready, its mark and its name at the left, and at the right, quiet, `same agent` on the Thread's own. An agent that cannot be offered is a row that cannot
//! be chosen, and the pointer resting on it says why (the tip).
//!
//! What the list says of a turn that was asked already is `plan`, as data: ONE review at a time for a turn, so while one is reading the list says it is under way
//! and offers nobody; once one has answered the list says `Reviewed already`, and the agent that did stays a row that cannot be chosen (its card stands under the turn; dismissing
//! the card asks it again), while another agent may be chosen and its card stands under the first. `fill` draws the plan.

use super::offer::{Candidate, SAME_AGENT};
use super::verdicts::Asked;
use super::*;
use std::rc::Rc;

/// How wide the list is.
const WIDTH: f32 = 264.0;
/// How wide what is in a row is: the menu pads its rows by 4 pt and a row pads what is in it by 8 pt, each side, and the menu keeps a column of 18 pt on the left in
/// front of every row (as the list of agents has it).
const INNER: f32 = WIDTH - 24.0 - 18.0;
/// What the heading says.
pub(super) const HEADING: &str = tr_const!("Ask an agent to review");
/// What the heading says of a turn that was reviewed.
pub(super) const ALREADY: &str = tr_const!("Reviewed already");
/// What the heading says of a turn whose review is still reading.
pub(super) const UNDER_WAY: &str = tr_const!("Review under way");
/// What the list says where no agent is ready.
pub(super) const NONE_READY: &str = tr_const!("No agent is ready to review; Settings, Agents shows which are installed and signed in");
/// What the row of an agent whose card stands under the turn says at its right.
pub(super) const REVIEWED: &str = tr_const!("reviewed");

/// What a choice does: which agent was picked. The menu is put away first.
pub(super) type Pick = Rc<dyn Fn(Candidate, &mut Window, &mut App)>;

/// How a row stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// It can be chosen.
    Open,
    /// It cannot be chosen, and the tip says why (its card has no way that only reads, `Candidate::refused`).
    Refused(String),
    /// Its card stands under the turn, so it is not asked again: the tip says so, and how to ask it again.
    Reviewed(String),
}

/// One row of the list: an agent, and how it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    pub candidate: Candidate,
    pub way: Way,
}

/// What the list says, as data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Plan {
    /// The heading, a few words in the faintest ink.
    pub heading: &'static str,
    /// The name a script knows the heading's state by, where the turn was asked already (`chat-review-already`, `chat-review-busy`); none for the plain list.
    pub state: Option<&'static str>,
    /// A sentence under the heading, where the turn has something to say of itself.
    pub note: Option<String>,
    /// The agents, in the order they are listed. None while a review is reading: nobody is asked then.
    pub rows: Vec<Row>,
    /// Whether the list has nobody to list because no agent is ready (and not because a review is reading): it says so in a line.
    pub none: bool,
}

/// The names of some agents as a sentence says them: `Codex`, `Codex and Claude Code`, `Codex, Pi and Claude Code`.
fn names_of(names: &[String]) -> String {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    crate::firstrun::and_list(&names)
}

/// What the list says of the turn, and which agents it offers: `list` is the candidates in the order of the menu, `asked` what has been asked of the turn already.
pub(super) fn plan(list: Vec<Candidate>, asked: &Asked) -> Plan {
    let way_of = |candidate: &Candidate, reviewed: &[(String, String)]| -> Way {
        if let Some(why) = &candidate.refused {
            Way::Refused(why.clone())
        } else if reviewed.iter().any(|(agent, _)| *agent == candidate.id) {
            Way::Reviewed(tr_f!("{} reviewed this turn already: its card is under the answer. Dismiss the card to ask it again.", candidate.name))
        } else {
            Way::Open
        }
    };
    let none = list.is_empty();
    match asked {
        Asked::Not => Plan { heading: tr!(HEADING), state: None, note: None, rows: list.into_iter().map(|candidate| Row { way: way_of(&candidate, &[]), candidate }).collect(), none },
        Asked::Reading(names) => Plan {
            heading: tr!(UNDER_WAY),
            state: Some("chat-review-busy"),
            note: Some(tr_n!(
                names.len(),
                "{names} is reading this turn. One review at a time: wait for its card, or dismiss it.",
                "{names} are reading this turn. One review at a time: wait for its card, or dismiss it.",
                names = names_of(names)
            )),
            rows: Vec::new(),
            none: false,
        },
        Asked::Done(done) => {
            let names: Vec<String> = done.iter().map(|(_, name)| name.clone()).collect();
            Plan {
                heading: tr!(ALREADY),
                state: Some("chat-review-already"),
                note: Some(tr_f!("{} reviewed this turn. Ask another agent, and its card stands under the first.", names_of(&names))),
                rows: list.into_iter().map(|candidate| Row { way: way_of(&candidate, done), candidate }).collect(),
                none,
            }
        }
    }
}

/// The heading of the list. It is the part of the list that a script knows it by (`chat-review-menu`), and by its state where the turn was asked already.
fn heading(words: &'static str, state: Option<&'static str>, theme: Theme) -> AnyElement {
    let line = named(div().w_full().h(px(24.0)).flex().items_center().text_size(px(11.0)).text_color(theme.text_faint).child(words), || "chat-review-menu".to_string());
    match state {
        Some(state) => named(line, move || state.to_string()).into_any_element(),
        None => line.into_any_element(),
    }
}

/// A sentence under the heading, in the quiet ink of the line that says no agent is ready.
fn note(words: String, name: &'static str, theme: Theme) -> AnyElement {
    named(div().w(px(INNER)).pb(px(design::XS)).text_size(px(11.5)).line_height(relative(1.4)).text_color(theme.text_dim).child(SharedString::from(words)), move || name.to_string())
        .into_any_element()
}

/// One agent: its mark and its name, and at the right `same agent` where it is the Thread's own, or `reviewed` where its card stands. A row that cannot be chosen is dim and
/// has its reason in its tip.
fn row(ix: usize, row: &Row, theme: Theme) -> AnyElement {
    let candidate = &row.candidate;
    let slug = crate::probe::slug(&candidate.name, || "agent".to_string());
    let (ink, tip) = match &row.way {
        Way::Open => (theme.text, None),
        Way::Refused(why) | Way::Reviewed(why) => (theme.text_faint, Some(widgets::tip_of(why.clone(), None, theme))),
    };
    let tag = match &row.way {
        Way::Reviewed(_) => Some(tr!(REVIEWED)),
        _ => candidate.same.then_some(tr!(SAME_AGENT)),
    };
    let tag = tag.map(|words| div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(words));
    named(
        div()
            .id(("chat-review-row", ix))
            .w(px(INNER))
            .h(px(MENU_ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(crate::mark::tile(20.0, crate::mark::auto_rgb(&candidate.name), agent_list::face_of(&candidate.name), None, theme, ("chat-review-mark", ix)))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(ink).child(SharedString::from(candidate.name.clone())))
            .children(tag)
            .when_some(tip, |this, tip| this.tooltip(tip)),
        move || format!("chat-review-agent-{slug}"),
    )
    .into_any_element()
}

/// The plan as the items of a menu of the library: the heading, its sentence where it has one, and a row for each agent. A row that cannot be chosen is not to be chosen.
/// Where no agent is ready, the list says so in one line.
pub(super) fn fill(menu: PopupMenu, plan: Plan, pick: Pick, theme: Theme) -> PopupMenu {
    let Plan { heading: words, state, note: sentence, rows, none } = plan;
    let mut menu = menu.min_w(px(WIDTH)).max_w(px(WIDTH)).item(crate::controls::menu_item(move |_, _| heading(words, state, theme)).disabled(true));
    if let Some(sentence) = sentence {
        menu = menu.item(crate::controls::menu_item(move |_, _| note(sentence.clone(), "chat-review-note", theme)).disabled(true));
    }
    if none {
        return menu.item(crate::controls::menu_item(move |_, _| note(tr!(NONE_READY).to_string(), "chat-review-none", theme)).disabled(true));
    }
    for (ix, each) in rows.into_iter().enumerate() {
        let shown = each.clone();
        let pick = pick.clone();
        let item = crate::controls::menu_item(move |_, _| row(ix, &shown, theme));
        menu = menu.item(if each.way != Way::Open {
            item.disabled(true)
        } else {
            let candidate = each.candidate.clone();
            item.on_click(move |_, window, cx| pick(candidate.clone(), window, cx))
        });
    }
    menu
}
