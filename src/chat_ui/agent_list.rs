//! The list of agents that a Thread can be with, in the shape of the library's menu. It shows the agents that are HERE and that Cursio has a card for
//! (`workspace::agent_switch::is_a_row`; the agent of a person's own config too, and the one in use): ONE line for each, its mark and its name at the left, how
//! many panes run it and, only where there is something to do or something wrong, one word at the right (`Sign in`, `Failed`); the agent in use ticked. What is
//! known of an agent is under the pointer, in the row's tip: the command that starts it, what it lacks (`lack_sentence`) and the rest. The agents that are not here
//! are not in the list, and a program that no card knows is not either (the owner's A610, `build162_agent_list_plain`: "зачем все 22 агента еще если мы под них
//! ничего не настраивали и не тестили"); the last line, `Add an agent…`, takes a person to the Agents page of Settings, where the whole catalogue stands with the line
//! that installs each (a press there copies it; nothing is run). It is ONE list with three ways in (`build77_thread_first`, the owner's "выбрал, какого агента ...
//! просто переключил агента и продолжил с ним работать"): the row `Agent` at the top of the first menu of the model's chip, the name of the agent in the head of the
//! pane, and the row over the field of an empty Thread. What the window knows (`catalogue::standing`, what the agents told of their plans) is told to the list as
//! data (`AgentList`); what a choice does is the window's (`ChatEvent::PickAgent`, `Workspace::pick_agent`).
//!
//! In a Thread that has said something a choice goes on with the whole Thread by default, and the list says so in ONE quiet line at its foot, with what
//! holding ⌥ does (a new tab, as a hand-off always did). How much goes along is chosen at the hand-off door and in Settings (`switch_carries`), not in this
//! list: its three-part switch and its note were a block of the list that said what the door says.

use super::*;
use crate::handoff::HandoffMode;
use std::rc::Rc;

/// How wide the list is: wide enough for the foot of a Thread that has said something (`Carries this Thread. Hold ⌥ for a new tab.`, 11.5 pt) to stand in ONE
/// line (it needs about 232 points; at 264 the last word `tab.` stood alone on a second line).
pub(crate) const WIDTH: f32 = 280.0;
/// How wide what is in a row of it is: the menu pads its rows by 4 pt and a row pads what is in it by 8 pt, each side, and the menu keeps a column of 18 pt
/// on the left, for the tick of the agent in use, in front of every row (the foot stood 3 points past the panel's edge without it).
const INNER: f32 = WIDTH - 24.0 - 18.0;

/// How wide what is in a row is in a list that is `width` wide (`INNER` for the list at its own `WIDTH`): the list is narrower in a pane under 300 points
/// (`model_menu::room_of`).
fn inner_of(width: f32) -> f32 {
    width - (WIDTH - INNER)
}
/// How tall a row of an agent that is here is: one line, as the rows of the model's menu are.
const ROW: f32 = MENU_ROW;
/// How tall the row `Terminal` is: its name over a quiet second line.
const ROW_MORE: f32 = 40.0;

/// What a choice of the row `Terminal` is told as (`PickAgent`): not the id of an agent, and no agent of the catalogue has it.
pub(crate) const TERMINAL: &str = "terminal";
/// The key that the row `Terminal` says: New Terminal (a hint, as the menu of the plus has it; the window's own key does the work), as the key map says it: a Mac's as it always was,
/// a PC's as the window binds it there, and nothing where a person took it away.
pub(super) fn terminal_keys() -> Option<&'static str> {
    crate::keymap::live::keys_or("new-terminal", "\u{2325}\u{2318}T")
}
/// The second line of the row `Terminal`.
pub(crate) const TERMINAL_NOTE: &str = tr_const!("a plain shell, no agent");
/// What a choice of the tile `Browser` of the new tab's page is told as (`PageEvent::Chose`): not the id of an agent, and no agent of the catalogue has it. The tab becomes a
/// Browser, the other kind of tab that is no agent's (`Workspace::open_browser_tab`).
pub(crate) const BROWSER: &str = "browser";
/// The second line of the tile `Browser`: it is the one browser of the window, which an agent drives with its browser tool as well.
pub(crate) const BROWSER_NOTE: &str = tr_const!("the web, in a tab that an agent can use too");
/// `TERMINAL_NOTE` in the language of the window, for the places that show it besides this list's own row: the `+` tab of the model menu and the tile of the first screen, which said the English key.
pub(super) fn terminal_note() -> &'static str {
    tr!(TERMINAL_NOTE)
}
/// `BROWSER_NOTE` in the language of the window, for the tile of the first screen, which said the English key.
pub(super) fn browser_note() -> &'static str {
    tr!(BROWSER_NOTE)
}
/// What a choice of the tile `New assistant…` of the new tab's page is told as (`PageEvent::Chose`): not the id of an agent, and no agent of the catalogue has it. It makes no tab by
/// itself: the sheet that makes an assistant opens over the page (`Workspace::open_assistant_sheet`), and the assistant's Thread takes the place of the page's tab once it is made.
pub(crate) const ASSISTANT: &str = "assistant";
/// The second line of the tile `New assistant…`: what an assistant is, as the tile's tip says it.
pub(crate) const ASSISTANT_NOTE: &str = tr_const!("a named assistant with a Thread of its own");
/// `ASSISTANT_NOTE` in the language of the window, for the tile of the new tab's page.
pub(super) fn assistant_note() -> &'static str {
    tr!(ASSISTANT_NOTE)
}

/// What `New Thread on computer...` asks a window to start (b3539, `WorkspaceEvent::StartOnComputer`): no agent of the catalogue has this id. The window of that computer starts the Thread
/// that its New Thread starts (`Workspace::start_choice`).
pub(crate) const NEW_THREAD: &str = "new-thread";
/// What `New tab on <Computer>`, the verb at the heading of a computer in the list, asks a window to start (`WorkspaceEvent::StartOnComputer`): no agent of the catalogue has this id. The window of
/// that computer is brought to the front and makes the tab that its own plus makes (`Workspace::start_choice`).
pub(crate) const NEW_TAB: &str = "new-tab";
/// What a choice of the last line, `Add an agent…`, is told as (`PickAgent`): not the id of an agent, and no agent of the catalogue has it. The window opens
/// the Agents page of Settings with the whole catalogue on it (`WorkspaceEvent::AgentCatalogue`); nothing is installed or run by it.
pub(crate) const ADD_AGENT: &str = "add-an-agent";
/// The words of the last line of the list.
const ADD_WORDS: &str = tr_const!("Add an agent\u{2026}");

/// An agent of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AgentRow {
    /// What the catalogue and the config know it by (`claude-code`).
    pub id: String,
    pub name: String,
    /// The one quiet word at the right of the row, said only where there is something to do or something wrong: `Sign in`, `Failed`, and `Not installed` for the
    /// agent in use that the person uninstalled under an open Thread. Empty for an agent that is ready or only found (that it can be started is what a row of the
    /// list IS: `Ready` and `Found` told a person nothing to act on, the owner's A610) and for the agent in use that no card of the catalogue is.
    pub word: String,
    /// The line that starts the agent: the first line of the row's tip. Nothing is run by it. Empty for an agent that is not here and for one that is not a
    /// row of the catalogue.
    pub command: String,
    /// What the tip says under the command, where there is something: that the agent is the default, how much of its plan it has told it has left, why its
    /// check failed. Empty where there is nothing.
    pub note: String,
    /// What the agent lacks of what the window offers for the others, in a few words (`lacks_line`): DATA, which a script is told (`describe`) and which the
    /// row's tip says as sentences (`AgentRow::tip_lines`). The row itself says none of it: it was one quiet line under the name, on five of seven rows, and
    /// the owner did not understand it (A610, `build162_agent_list_plain`). Empty for an agent that lacks nothing its card knows of, for an agent that no
    /// card knows and for one that is not here.
    pub lacks: String,
    /// The Thread is with it now.
    pub in_use: bool,
    /// How many panes of this window run it now (a Thread with it, or its own screen): the row says so, quietly, beside its word (`open_words`). Zero
    /// says nothing.
    pub open: usize,
}

/// What the row of an agent says of the panes that run it now: `2 open`, and nothing for none.
pub(crate) fn open_words(open: usize) -> Option<String> {
    (open > 0).then(|| tr_f!("{open} open", open = open))
}

impl AgentRow {
    /// The rows of the row's tip, which is where what is known of the agent is said and the row is not: the command that starts it, and under it each thing the
    /// agent lacks as a sentence (`lack_sentence`). Empty where nothing is known (an agent in use that no card of the catalogue is, and lacks nothing).
    pub(crate) fn tip_lines(&self) -> Vec<String> {
        let command = (!self.command.is_empty()).then(|| self.command.clone());
        command.into_iter().chain(self.lacks.split(LACKS_JOIN).filter_map(|fact| lack_sentence(fact, &self.name))).collect()
    }
}

/// What the list shows, as the window knows it where the list is opened.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AgentList {
    /// The agents that are here and that Cursio has a card for, in the order of use: the one in use, the default, the one used last in the folder, then the ones
    /// that are ready, those that wait for a sign-in and those that are only found. An agent in use that is not in the catalogue stands first. The agents that
    /// are not here, and the programs that no card knows, are not rows: `Add an agent…` is the way to them.
    pub rows: Vec<AgentRow>,
    /// The name of the agent the Thread is with now, for the row `Agent` of the menu (it is not always one of the rows: an agent that is not in the
    /// catalogue's picking order is still the one in use).
    pub current: String,
    /// Something was said in the Thread: a choice continues it, and the list has a line at its foot that says what goes along.
    pub carries: bool,
    /// What a choice carries when something was said in the Thread (`HandoffMode`, as the Thread has it: Everything unless the door or Settings said more).
    pub level: HandoffMode,
    /// The Thread has said nothing, so the list begins with the row `Terminal`: this tab becomes a plain shell, in the same pane and folder, for a
    /// person who opened a Thread and wants a shell. A Thread that has said something has no such row (its head has the `>_` that shows the
    /// agent's own screen).
    pub terminal: bool,
    /// The tile `Terminal` of the new tab's page is the lit one, and no agent is: the page of a split of a Terminal, where what is new is the kind of the pane that was split.
    /// Only the page's tiles read it (`start_page::tiles`); the list of the head's menu does not.
    pub shell_lit: bool,
    /// The page has the tile `Browser`, which stands before `Terminal`: the two kinds of tab that are no agent's. Only the page's tiles read it (`start_page::tiles`); the list of the
    /// head's menu has no row for it.
    pub browser: bool,
    /// The page has the tile `New assistant…`, which stands after `Terminal` and opens the sheet that makes an assistant. An assistant is this Mac's, so the window of another computer has none,
    /// and a page that stands in a pane that shares its tab (`split`) has none either: what is chosen there fills that pane, and an assistant's Thread opens in a tab of its own. Only the page's
    /// tiles read it (`start_page::tiles`); the list of the head's menu has no row for it.
    pub assistant: bool,
    /// The page stands in a pane that shares its tab with other panes (the new pane of a split): choosing on it makes no tab, so it calls itself `New pane` and not `New tab`. Only the page's title
    /// reads it (`StartPage`); the list of the head's menu does not.
    pub split: bool,
    /// How each agent's tile opens it, by the id of its row (`Opens`): an agent that has no entry opens as a Thread and offers no other form. Only the page's tiles read it (`start_page::tiles`).
    pub opens: std::collections::BTreeMap<String, Opens>,
}

/// How an agent opens from its tile of the page: where a press on the tile opens it, and whether the tile has the other form to offer as its quiet second action. The choice is the person's
/// (`agents::opens_in`, the row `Opens as` of the agent's page in Settings); the tile only shows it and a press asks the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Opens {
    /// A press on the tile opens the agent's own screen in a Terminal and not its Thread.
    pub terminal: bool,
    /// The agent has a screen that can be started here, so the tile offers the form it does not open in: the Terminal for a Thread, the Thread for a Terminal.
    pub other: bool,
}

/// What a choice of a row does: which agent, and whether ⌥ was held for the click.
pub(crate) type PickAgent = Rc<dyn Fn(&str, bool, &mut Window, &mut App)>;
/// Where the window gets the list from, when the Thread asks for it. None where the Thread is not to be switched (it is on another computer, or it
/// is a Manager's).
pub(crate) type AgentsSource = Rc<dyn Fn(&App) -> Option<AgentList>>;

/// What an agent does not have of what the window offers for the others (`fix186` t6, b766, research29 F5: the owner found `Ask on the side` by pressing it
/// and being refused, and `Send now` by seeing the turn he had running end). Three facts, each read from the agent's card and never from its name, and what is
/// not known (an agent with no card) is not said. They are DATA, in a few words each: a script is told them (`describe`) and the row's tip says each as a
/// sentence (`lack_sentence`); since `build162_agent_list_plain` (the owner's A610: "какие то непонятные надписи хз для чего") no row shows them.
const NO_SIDE_QUESTIONS: &str = "no side questions";
/// `Send now` ends the turn that runs and sends the message as a turn of its own (`vendors::SendNow::StopsAndSends`).
const STOPS_TO_SEND: &str = "stops to send";
/// The agent tells no numbers of its plan that the window could show (`limits::reads_plan_usage`).
const NO_USAGE_NUMBERS: &str = "no usage numbers";
/// What stands between the words of `AgentRow::lacks`.
const LACKS_JOIN: &str = " \u{b7} ";

/// One of the three facts (`lacks_in`) as the sentence that the tip of the agent's row says, with the agent's name `who` in it: what the person would meet if
/// they went to the thing, said before they go (the refusal of the key says the same of the side, `side::Why::NoWay`). A word that is none of the three says nothing.
fn lack_sentence(fact: &str, who: &str) -> Option<String> {
    Some(match fact {
        NO_SIDE_QUESTIONS => tr_f!("Ask on the side is not offered for {who}", who = who),
        STOPS_TO_SEND => tr_f!("Send now stops {who}'s turn and sends the message as a new one", who = who),
        NO_USAGE_NUMBERS => tr_f!("{who} does not tell how much of its plan is left", who = who),
        _ => return None,
    })
}

/// What the card `spec` says its agent lacks, in the order of the line: side questions, the way `Send now` goes, the numbers of the plan. `tells_usage` is
/// whether the window can read how much of the agent's plan is used (the card has no slice for it: `limits.rs` reads the agents' files and asks the ones that tell when asked).
pub(crate) fn lacks_in(spec: &crate::vendors::VendorSpec, tells_usage: bool) -> Vec<&'static str> {
    let mut lacks = Vec::new();
    if spec.side.is_none() {
        lacks.push(NO_SIDE_QUESTIONS);
    }
    if spec.send_now() == crate::vendors::SendNow::StopsAndSends {
        lacks.push(STOPS_TO_SEND);
    }
    if !tells_usage {
        lacks.push(NO_USAGE_NUMBERS);
    }
    lacks
}

/// What the agent named `name` lacks, by its card (`vendors::by_name`, the one lookup for a name an agent or a person wrote). An agent that no card knows
/// lacks nothing that is said: nothing is known of it.
pub(crate) fn lacks_of(name: &str) -> Vec<&'static str> {
    match crate::vendors::by_name(name) {
        Some(vendor) => lacks_in(vendor.spec(), crate::limits::reads_plan_usage(name)),
        None => Vec::new(),
    }
}

/// The line of a row: the words of `lacks_of` with a dot between them, empty where the agent lacks nothing.
pub(crate) fn lacks_line(name: &str) -> String {
    lacks_of(name).join(LACKS_JOIN)
}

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

/// An agent that is here: ONE line, its tile and its name, and at the right, quiet, how many panes run it (`2 open`) and the word that says where it stands where
/// there is something to do or something wrong (`Sign in`, `Failed`); the agent in use is ticked by the menu. Nothing else stands in the row: the pointer
/// resting on it says the command that starts the agent, what it lacks as sentences (`AgentRow::tip_lines`) and under them what else is known (`AgentRow::note`).
fn agent_row(ix: usize, row: &AgentRow, theme: Theme, inner: f32) -> AnyElement {
    let slug = crate::probe::slug(&row.name, || "agent".to_string());
    let word = (!row.word.is_empty()).then(|| div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(row.word.clone())));
    // How many panes run it now, quiet and before the word: the same size and ink as the word, so that the two read as one line of facts.
    let open = open_words(row.open).map(|words| {
        let slug = slug.clone();
        named(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(words)), move || format!("agent-list-{slug}-open"))
    });
    let lines = row.tip_lines();
    let tip = (!lines.is_empty()).then(|| {
        let note = (!row.note.is_empty()).then(|| SharedString::from(row.note.clone()));
        widgets::tip_rows_of(lines.into_iter().map(|line| (SharedString::from(line), None)).collect(), note, theme)
    });
    named(
        div()
            .id(("agent-list-row", ix))
            // As wide as what is in a row may be and no wider: a name that is longer ends in an ellipsis, and does not make the row wider than its card.
            .w(px(inner))
            .h(px(ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(crate::mark::tile(20.0, crate::mark::auto_rgb(&row.name), face_of(&row.name), None, theme, ("agent-list-mark", ix)))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(row.name.clone())))
            .children(open)
            .children(word)
            .when_some(tip, |this, tip| this.tooltip(tip)),
        move || format!("agent-list-{slug}"),
    )
    .into_any_element()
}

/// The last line of the list: a plus in the column of the marks and `Add an agent…` in the quiet ink. It is a row to be chosen, as the others are (the menu puts
/// the list away at a choice and the window goes to the Agents page of Settings: `ADD_AGENT`). It is named for a script (`chat-agent-add`).
fn add_row(theme: Theme, inner: f32) -> AnyElement {
    named(
        div()
            .w(px(inner))
            .h(px(ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .text_size(px(12.5))
            .text_color(theme.text_dim)
            .child(div().flex_none().w(px(20.0)).flex().justify_center().child(glyph(assets::PLUS, crate::controls::ICON_SMALL, theme.text_dim)))
            .child(div().flex_1().min_w_0().truncate().child(tr!(ADD_WORDS))),
        || "chat-agent-add".to_string(),
    )
    .into_any_element()
}

/// The row `Terminal` of an empty Thread: the mark that a shell has in the head of a pane (`>_` on the shell's grey) and its name over a quiet second
/// line, with the key of New Terminal at its right edge. It is named for a script (`chat-agent-terminal`).
fn terminal_row(theme: Theme, inner: f32) -> AnyElement {
    let shell = crate::mark::head_tile(None, None);
    let words = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(div().truncate().text_size(px(12.5)).text_color(theme.text).child(tr!("Terminal")))
        .child(div().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(tr!(TERMINAL_NOTE)));
    named(
        div()
            .w(px(inner))
            .h(px(ROW_MORE))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(crate::mark::tile(20.0, shell.tint, shell.face, None, theme, "agent-list-terminal-mark"))
            .child(words)
            .child(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).children(terminal_keys())),
        || "chat-agent-terminal".to_string(),
    )
    .into_any_element()
}

/// The words of the foot of the list of a Thread that has said something: what a choice carries, and what holding ⌥ does. Two short sentences that the
/// list says in a line or two of its own width.
pub(crate) fn foot_words(level: HandoffMode) -> String {
    let carries = match level {
        HandoffMode::Full => tr!("Carries this Thread."),
        HandoffMode::SummaryAndDiff => tr!("Carries a summary and the changes."),
        HandoffMode::PlanOnly => tr!("Carries the plan and the to-dos."),
    };
    let option = crate::keymap::chord::Mods { alt: true, ..crate::keymap::chord::Mods::NONE };
    tr_f!("{carries} Hold {} for a new tab.", option.glyphs(), carries = carries)
}

/// Whether a press on a row of the list is a look at what the agent would receive and no switch: Shift held on a row that is an agent. The press is a click or Enter, so the key is read from
/// the window, as ⌥ is.
pub(crate) fn looks_first(id: &str, alt: bool, window: &Window) -> bool {
    window.modifiers().shift && !alt && id != TERMINAL && id != ADD_AGENT
}

/// The items of the list on `menu`: the head, the row `Terminal` for an empty Thread, the agents that are here (or the words that say that none is), the last line
/// `Add an agent…`, and the foot of a Thread that has said something. `width` is how wide the list is: `WIDTH`, or less in a pane under 300 points.
fn items(mut menu: PopupMenu, list: &AgentList, pick: &PickAgent, theme: Theme, width: f32) -> PopupMenu {
    let inner = inner_of(width);
    // `agent-list` is the head of the list: the scripts know it by it.
    menu = menu.item(crate::controls::menu_item(move |_, _| named(heading(tr!("Agent"), theme), || "agent-list".to_string())).disabled(true));
    // A Thread that has said nothing can be a shell instead: the row comes first, so that the first thing a key lights is what a person who wanted a
    // Terminal came for, and the agents follow as they always did.
    if list.terminal {
        let pick = pick.clone();
        menu = menu.item(crate::controls::menu_item(move |_, _| terminal_row(theme, inner)).on_click(move |_, window, cx| pick(TERMINAL, window.modifiers().alt, window, cx)));
    }
    for (ix, row) in list.rows.iter().enumerate() {
        let (id, shown, pick) = (row.id.clone(), row.clone(), pick.clone());
        menu = menu.item(
            crate::controls::menu_item(move |_, _| agent_row(ix, &shown, theme, inner))
                .checked(row.in_use)
                .on_click(move |_, window, cx| pick(&id, window.modifiers().alt, window, cx)),
        );
    }
    if list.rows.is_empty() {
        // Where no agent is here the list says it in the one voice of every place that says it (`controls::no_agent_found`); `Add an agent…` is the line under it. The list is only ever of this
        // Mac's agents: a Thread of another computer has none (`is_switchable_thread`).
        let none = SharedString::from(crate::controls::no_agent_found(crate::controls::AgentKind::Thread, crate::controls::Host::ThisMac));
        menu = menu.item(
            crate::controls::menu_item(move |_, _| {
                named(div().w(px(inner)).pb(px(design::XS)).text_size(px(11.5)).line_height(relative(1.4)).text_color(theme.text_dim).child(none.clone()), || "agent-list-none".to_string())
            })
            .disabled(true),
        );
    }
    // The way to the agents that are not here: the last line of the choices, quiet, and the foot (a note about what a choice carries) stays under it.
    let add = pick.clone();
    menu = menu.item(crate::controls::menu_item(move |_, _| add_row(theme, inner)).on_click(move |_, window, cx| add(ADD_AGENT, false, window, cx)));
    if list.carries {
        menu = menu.separator();
        let look = crate::keymap::chord::Mods { shift: true, ..crate::keymap::chord::Mods::NONE };
        let words = format!("{} {}", foot_words(list.level), tr_f!("Hold {} to see what it gets first.", look.glyphs()));
        menu = menu.item(
            crate::controls::menu_item(move |_, _| {
                named(
                    div().w(px(inner)).pb(px(design::XS)).text_size(px(11.5)).line_height(relative(1.4)).text_color(theme.text_dim).child(SharedString::from(words.clone())),
                    || "agent-list-foot".to_string(),
                )
            })
            .disabled(true),
        );
    }
    menu
}

/// The list as the items of a menu of the library. A row is a choice: `pick` is told which agent and whether ⌥ was held (`Window::modifiers`: the library
/// gives a row's handler no click to read it from). The head, the words of a list with no agent in it and the foot are rows that are not to be chosen.
pub(crate) fn fill_menu(menu: PopupMenu, list: &AgentList, pick: PickAgent, theme: Theme) -> PopupMenu {
    fill_menu_in(menu, list, pick, theme, WIDTH)
}

/// The same, `width` points wide: `WIDTH`, or the room of a pane under 300 points (`model_menu::room_of`), where the rows cut their words to it.
pub(crate) fn fill_menu_in(menu: PopupMenu, list: &AgentList, pick: PickAgent, theme: Theme, width: f32) -> PopupMenu {
    // Fixed, so that a long line wraps and does not widen the list; it scrolls where the window cannot hold it (`controls::build_menu`).
    let menu = menu.min_w(px(width)).max_w(px(width));
    items(menu, list, &pick, theme, width)
}

/// What a script is told of the list (`describe`): the agents that are here in order, each with its word in brackets where it has one (`Sign in`, `Failed`) and the
/// one in use marked, and for a Thread that has said something what a choice carries. The rows are told apart by `; ` (a line has commas of its own).
pub(crate) fn describe(list: &AgentList) -> String {
    let shell = list.terminal.then(|| format!("Terminal [{TERMINAL_NOTE}]"));
    // What an agent lacks stands after its brackets, so that a script that looks for `Name [Word]` still finds it.
    let here = list.rows.iter().map(|row| {
        let word = if row.word.is_empty() { String::new() } else { format!(" [{}]", row.word) };
        let lacks = if row.lacks.is_empty() { String::new() } else { format!(" (lacks: {})", row.lacks) };
        let open = open_words(row.open).map(|words| format!(" ({words})")).unwrap_or_default();
        format!("{}{}{word}{lacks}{open}", row.name, if row.in_use { " (in use)" } else { "" })
    });
    let rows: Vec<String> = shell.into_iter().chain(here).collect();
    let goes = if list.carries { format!("; goes along: {}", list.level.word()) } else { String::new() };
    format!("{}{goes}", rows.join("; "))
}
