//! The list of agents that a Thread can be with, in the shape of the library's menu: one row for each agent of the catalogue that speaks
//! to a Thread (`catalogue::Kind::Acp`), its mark and its name over a quiet second line that says how ready it is, the agent that is in use
//! ticked, the ones that are not here last with the line that installs them (text to copy: nothing is run). It is ONE list with three ways
//! in (`build77_thread_first`, the owner's "выбрал, какого агента ... просто переключил агента и продолжил с ним работать"): the row `Agent`
//! at the top of the first menu of the model's chip, the name of the agent in the head of the pane, and the row over the field of an empty
//! Thread. What the window knows (`catalogue::standing`, what the agents told of their plans) is told to the list as data
//! (`AgentList`); what a choice does is the window's (`ChatEvent::PickAgent`, `Workspace::pick_agent`).
//!
//! In a Thread that has said something the list also has what goes along (`HandoffMode`: Everything, Summary, Plan, the switch and the
//! note that were the hand-off door's), and a line at its foot that says that holding ⌥ for the click continues the work in a new tab, as
//! a hand-off always did.

use super::*;
use crate::handoff::{HandoffMode, door_note};
use std::rc::Rc;

/// How wide the list is.
pub(crate) const WIDTH: f32 = 264.0;
/// How wide what is in a row of it is: the menu pads its rows by 4 pt and a row pads what is in it by 8 pt, each side, and the menu keeps a column of 18 pt
/// on the left, for the tick of the agent in use, in front of every row (the switch of what goes along stood 3 points past the panel's edge without it).
const INNER: f32 = WIDTH - 24.0 - 18.0;
/// How tall a row of an agent is: its name and its second line.
const ROW: f32 = 40.0;

/// What a choice of the row `Terminal` is told as (`PickAgent`): not the id of an agent, and no agent of the catalogue has it.
pub(crate) const TERMINAL: &str = "terminal";
/// The key that the row `Terminal` says: New Terminal (a hint, as the menu of the plus has it; the window's own key does the work).
const TERMINAL_KEYS: &str = "\u{2325}\u{2318}T";
/// The second line of the row `Terminal`.
pub(crate) const TERMINAL_NOTE: &str = "a plain shell, no agent";

/// An agent of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AgentRow {
    /// What the catalogue and the config know it by (`claude-code`).
    pub id: String,
    pub name: String,
    /// The quiet second line: how ready it is (and that it is the default), how much of its plan is left where it has told, and the
    /// command that starts it; for an agent that is not here, that it is not and the line that installs it.
    pub detail: String,
    /// The Thread is with it now.
    pub in_use: bool,
    /// The line that installs it where it is not here: text to copy, never run. None for an agent that is here.
    pub install: Option<String>,
}

/// What the list shows, as the window knows it where the list is opened.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AgentList {
    pub rows: Vec<AgentRow>,
    /// The name of the agent the Thread is with now, for the row `Agent` of the menu (it is not always one of the rows: an agent that is not in the
    /// catalogue's picking order is still the one in use).
    pub current: String,
    /// Something was said in the Thread: a choice continues it, and the list has what goes along under the rows.
    pub carries: bool,
    /// The Thread is on this computer (what a brief is read from is read here).
    pub local: bool,
    /// The Thread has said nothing, so the list begins with the row `Terminal`: this tab becomes a plain shell, in the same pane and folder, for a
    /// person who opened a Thread and wants a shell. A Thread that has said something has no such row (its head has the `>_` that shows the
    /// agent's own screen).
    pub terminal: bool,
}

/// What a choice of a row does: which agent, and whether ⌥ was held for the click.
pub(crate) type PickAgent = Rc<dyn Fn(&str, bool, &mut Window, &mut App)>;
/// What is told when the switch of what goes along was used.
pub(crate) type Changed = Rc<dyn Fn(&mut App)>;
/// Where the window gets the list from, when the Thread asks for it. None where the Thread is not to be switched (it is on another computer, or it
/// is a Manager's).
pub(crate) type AgentsSource = Rc<dyn Fn(&App) -> Option<AgentList>>;

/// A quiet heading of a part of the list: a few words in the faintest ink.
fn heading(words: &'static str, theme: Theme) -> Div {
    div().w_full().h(px(24.0)).flex().items_center().text_size(px(11.0)).text_color(theme.text_faint).child(words)
}

/// The mark of an agent, as the rail has it: its logo where it has one, else its two letters.
pub(crate) fn face_of(name: &str) -> widgets::Face {
    match crate::mark::auto_logo(name) {
        Some(path) => widgets::Face::Logo(path),
        None => widgets::Face::Initials(crate::rail::monogram(name)),
    }
}

/// An agent of the list: its tile and its name over its quiet second line. An agent that is not here is in the dimmer ink.
fn agent_row(ix: usize, row: &AgentRow, theme: Theme) -> AnyElement {
    let here = row.install.is_none();
    let slug = crate::probe::slug(&row.name, || "agent".to_string());
    let words = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(div().truncate().text_size(px(12.5)).text_color(if here { theme.text } else { theme.text_dim }).child(SharedString::from(row.name.clone())))
        .child(div().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(row.detail.clone())));
    named(
        div()
            // As wide as what is in a row may be and no wider: a second line that is longer (the whole line that installs an agent) ends in an
            // ellipsis, and does not make the row wider than its card.
            .w(px(INNER))
            .h(px(ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(crate::mark::tile(20.0, crate::mark::auto_rgb(&row.name), face_of(&row.name), None, theme, ("agent-list-mark", ix)))
            .child(words),
        move || format!("agent-list-{slug}"),
    )
    .into_any_element()
}

/// The row `Terminal` of an empty Thread: the mark that a shell has in the head of a pane (`>_` on the shell's grey) and its name over a quiet second
/// line, with the key of New Terminal at its right edge. It is named for a script (`chat-agent-terminal`).
fn terminal_row(theme: Theme) -> AnyElement {
    let shell = crate::mark::head_tile(None, None);
    let words = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(div().truncate().text_size(px(12.5)).text_color(theme.text).child("Terminal"))
        .child(div().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(TERMINAL_NOTE));
    named(
        div()
            .w(px(INNER))
            .h(px(ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(crate::mark::tile(20.0, shell.tint, shell.face, None, theme, "agent-list-terminal-mark"))
            .child(words)
            .child(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(TERMINAL_KEYS)),
        || "chat-agent-terminal".to_string(),
    )
    .into_any_element()
}

/// The three levels as one switch: the one that is chosen is a raised pill in the track. A click on one is `choose`. The names of its parts
/// are the hand-off door's (`handoff-door-mode-full`), so the scripts that knew the switch know it here.
fn level_row(mode: HandoffMode, choose: impl Fn(HandoffMode, &mut Window, &mut App) + Clone + 'static, theme: Theme) -> Div {
    let mut track = crate::controls::segmented(theme).w(px(INNER));
    for (ix, level) in HandoffMode::ALL.into_iter().enumerate() {
        let choose = choose.clone();
        let segment = crate::controls::segment(("handoff-door-mode", ix), level.word(), level == mode, theme)
            .flex_1()
            .justify_center()
            .on_click(move |_, window, cx| choose(level, window, cx));
        track = track.child(named(segment, move || format!("handoff-door-mode-{}", level.key())));
    }
    track
}

/// What the chosen level carries, in a few quiet lines under the switch.
fn note_row(words: String, theme: Theme) -> Div {
    div().w(px(INNER)).pb(px(design::XS)).text_size(px(11.5)).line_height(relative(1.4)).text_color(theme.text_dim).child(SharedString::from(words))
}

/// The one quiet line at the foot of the list of a Thread that has said something: what ⌥ does.
const FOOT: &str = "Hold \u{2325} to continue in a new tab instead";

/// The level that a Thread carries when it is continued with another agent: what its switch says, and all of it where it has none.
fn level_of(chat: Option<&Entity<ChatView>>, cx: &App) -> HandoffMode {
    chat.map_or(HandoffMode::Full, |chat| chat.read(cx).handoff_choice(cx).0)
}

/// The list as the items of a menu of the library. `chat` is the Thread whose switch of what goes along is shown (none: not shown). A row is
/// a choice: `pick` is told which agent and whether ⌥ was held (`Window::modifiers`: the library gives a row's handler no click to read it
/// from). The captions, the switch, the note and the foot are rows that are not to be chosen, which is what keeps a click on the switch from
/// putting the list away.
pub(crate) fn fill_menu(mut menu: PopupMenu, list: &AgentList, chat: Option<Entity<ChatView>>, pick: PickAgent, changed: Changed, theme: Theme) -> PopupMenu {
    // Fixed, so that a long line wraps and does not widen the list; and it scrolls where the window cannot hold it (the catalogue is thirty agents and
    // more: the library's own height is half of the window, 450 points at most).
    menu = menu.min_w(px(WIDTH)).max_w(px(WIDTH)).scrollable(true);
    // `agent-list` is the head of the list: the scripts know it by it.
    menu = menu.item(PopupMenuItem::element(move |_, _| named(heading("Agent", theme), || "agent-list".to_string())).disabled(true));
    // A Thread that has said nothing can be a shell instead: the row comes first, so that the first thing a key lights is what a person who wanted a
    // Terminal came for, and the agents follow as they always did.
    if list.terminal {
        let pick = pick.clone();
        menu = menu.item(PopupMenuItem::element(move |_, _| terminal_row(theme)).on_click(move |_, window, cx| pick(TERMINAL, window.modifiers().alt, window, cx)));
    }
    for (ix, row) in list.rows.iter().enumerate() {
        let (id, shown, pick) = (row.id.clone(), row.clone(), pick.clone());
        menu = menu.item(
            PopupMenuItem::element(move |_, _| agent_row(ix, &shown, theme))
                .checked(row.in_use)
                .on_click(move |_, window, cx| pick(&id, window.modifiers().alt, window, cx)),
        );
    }
    if list.carries {
        menu = menu.separator();
        menu = menu.item(PopupMenuItem::element(move |_, _| heading("What goes along", theme)).disabled(true));
        if let Some(chat) = chat.clone() {
            let choose = {
                let chat = chat.clone();
                move |level: HandoffMode, _: &mut Window, cx: &mut App| {
                    chat.update(cx, |chat, cx| chat.set_handoff_mode(level, cx));
                    changed(cx);
                }
            };
            menu = menu.item(PopupMenuItem::element(move |_, cx| level_row(level_of(Some(&chat), cx), choose.clone(), theme)).disabled(true));
        }
        let (chat, local) = (chat.clone(), list.local);
        menu = menu.item(PopupMenuItem::element(move |_, cx| note_row(door_note(level_of(chat.as_ref(), cx), local), theme)).disabled(true));
        menu = menu.item(
            PopupMenuItem::element(move |_, _| {
                named(div().w(px(INNER)).pb(px(design::XS)).text_size(px(11.0)).text_color(theme.text_faint).child(FOOT), || "agent-list-foot".to_string())
            })
            .disabled(true),
        );
    }
    menu
}

/// What a script is told of the list (`describe`): the agents in order, each with its second line in brackets and the one in use marked, and for a
/// Thread that has said something the level that its switch is on. The rows are told apart by `; ` (a second line has commas of its own).
pub(crate) fn describe(list: &AgentList, level: Option<HandoffMode>) -> String {
    let shell = list.terminal.then(|| format!("Terminal [{TERMINAL_NOTE}]"));
    let rows: Vec<String> = shell.into_iter().chain(list.rows.iter().map(|row| format!("{}{} [{}]", row.name, if row.in_use { " (in use)" } else { "" }, row.detail))).collect();
    let goes = match (list.carries, level) {
        (true, Some(level)) => format!("; goes along: {}", level.word()),
        (true, None) => "; goes along: Everything (no switch)".to_string(),
        (false, _) => String::new(),
    };
    format!("{}{goes}", rows.join("; "))
}
