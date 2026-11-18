//! A manager: an agent that the person marked as the lead of the panes it started. The mark is the person's word, and the server keeps it
//! (`wire::Request::Manager`, told to every window), so the mark itself changes nothing about the pane but what is shown of it: a small badge in the
//! head of the pane, a feed of what its panes do (a section of its row in the Sessions panel and a strip over the field of its chat), and a
//! card in the Board that counts them. Any agent can be one: it is a Claude, a Codex or whatever else, with the `cursio` skill.
//!
//! What it is to do is told by the brief, and the person's to send: the words that say where to read how (`cursio --skill`), put on the agent's
//! line and never sent with Enter (see `manager::brief_words`). "Make this agent a Manager" marks it and puts the brief on its line in one press,
//! as "New Manager" does for a Thread of its own, so that marking an agent that already runs gives it more than a badge; "Brief this Manager"
//! puts the words there again.
//!
//! A pane that was not started by the manager can be put under it after the fact (`wire::Request::Adopt`): by carrying a row of the Sessions
//! panel, a tab or the head of a pane onto the row of the manager, or by "Add to Manager" in the menu of the pane, which lists the managers.
//! From then on the pane is the manager's as if it had started it: its turns are reported to it and counted in its feed. The window checks
//! what it can see itself (a circle); the caps are the server's to say, from the settings of the computer it is on.

use super::*;
use crate::{asked, design, family};
use gpui_kit::Div;
use std::time::Duration;

/// How long after it asked the window says what the server did with a pane it was asked to put under a manager.
pub(super) const ADOPT_WAIT: Duration = Duration::from_secs(10);

/// What a line of managers says when it is greyed because the server cannot read what managers send (`Session::serves_managers`): it
/// was started by an older Cursio that outlived the update, and the way out is the person's own, so it is said where they look.
pub(super) const OLDER_SERVER: &str = "This Cursio server was started by an older app. Quit Cursio with \u{201c}Quit and End All Panes\u{201d} and open it again to use managers.";

/// The same for a place that has room for a line only (the note in the corner of a pane).
pub(super) const OLDER_SERVER_SHORT: &str = "Needs a newer server: Quit and End All Panes, then open Cursio again";

/// How the list "Add to Manager..." calls a manager whose tab the person named: the name of the tab first, then the agent and the folder it
/// is in (`lead two · Claude Code · alpha`), so that managers that are alike are told apart by what the person called them. A part that
/// says what an earlier one said (a tab that was named for its agent) is not said twice. None when the tab was not named: the manager is
/// called as everywhere else then, by its agent, with its folder beside it.
fn manager_label(given: Option<&str>, agent: &str, folder: Option<&str>) -> Option<String> {
    let given = given.map(str::trim).filter(|name| !name.is_empty())?;
    let mut parts: Vec<&str> = Vec::new();
    for part in [Some(given), Some(agent), folder] {
        let Some(part) = part.map(str::trim).filter(|part| !part.is_empty()) else { continue };
        if !parts.iter().any(|said| said.eq_ignore_ascii_case(part)) {
            parts.push(part);
        }
    }
    Some(parts.join(" \u{b7} "))
}

/// What the menu of a pane offers about its being a manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ManagerDo {
    /// The mark, and the brief on the agent's line (`make_manager`).
    Make,
    Unmake,
    Brief,
    /// A list of the managers opens, and the pane goes under the one that is picked.
    Adopt,
}

/// A line of the menu of a pane about its being a manager.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ManagerLine {
    pub label: String,
    /// What a script calls it: `pane-menu-KEY`.
    pub key: &'static str,
    pub what: ManagerDo,
    /// Why it cannot be used now: the line is greyed, takes no click, and this is what it says when it is rested on.
    pub why_not: Option<&'static str>,
}

/// What the menu of an agent's pane says about managers, from what is known of it. With a server that cannot read what managers send,
/// the two lines that would send it are there all the same, greyed and with the reason (a menu that quietly lacked them would leave a
/// person looking for a thing that was said to be there).
pub(super) fn manager_menu(served: bool, is_manager: bool, can_make: bool, has_agent: bool, managers_to_join: bool) -> Vec<ManagerLine> {
    let line = |label: &str, key: &'static str, what| ManagerLine { label: label.to_string(), key, what, why_not: (!served).then_some(OLDER_SERVER) };
    if !served {
        return if has_agent {
            vec![line("Make this agent a Manager", "manager-make", ManagerDo::Make), line("Add to Manager\u{2026}", "manager-adopt", ManagerDo::Adopt)]
        } else {
            Vec::new()
        };
    }
    let mut lines = if is_manager {
        vec![line("Brief this Manager", "manager-brief", ManagerDo::Brief), line("Unmark this Manager", "manager-unmark", ManagerDo::Unmake)]
    } else if can_make {
        vec![line("Make this agent a Manager", "manager-make", ManagerDo::Make)]
    } else {
        Vec::new()
    };
    if has_agent && managers_to_join {
        lines.push(line("Add to Manager\u{2026}", "manager-adopt", ManagerDo::Adopt));
    }
    lines
}

/// The row of an agent in the Sessions panel, carried: dropped on the row of a manager, the agent goes under it.
#[derive(Clone)]
pub(super) struct DraggedAgent {
    pub id: PaneId,
    pub label: SharedString,
}

/// For a command that starts a Thread (`cursio acp ... -- ...`), whether its `--tools` flag gives the agent the `panes`
/// MCP tools (`panes` or `all`). `None` when `command` is not an `acp` command.
fn command_has_panes_tools(command: &str) -> Option<bool> {
    crate::agents::acp_command_of(command)?;
    let head = command.split_once(" -- ").map_or(command, |(head, _)| head);
    let mut words = head.split_whitespace();
    while let Some(word) = words.next() {
        let val = if word == "--tools" {
            words.next()
        } else {
            word.strip_prefix("--tools=")
        };
        if let Some(level) = val.and_then(crate::config::ChatTools::parse) {
            return Some(matches!(level, crate::config::ChatTools::Panes | crate::config::ChatTools::All));
        }
    }
    Some(false)
}

/// What the server is asked to do with the brief of an agent that runs in a terminal: type the words and press nothing (Enter is the person's),
/// and wait until the agent is idle, as its typing guard does for anything that is typed on a person's behalf.
pub(super) fn typed_brief(pane: PaneId, words: String) -> Request {
    Request::Say { pane, text: words, enter: false, from: None, when_idle: true, force: false }
}

impl Workspace {
    /// Whether the Thread in `pane` has the `panes` MCP tools (`ChatTools::Panes` or `ChatTools::All`), from the `cursio acp`
    /// command it was started with (so a Thread started before `Panes` was default, or under `chat_tools = "none"|"read"`, is
    /// known as having none even if the config was changed since) or from the level that holds in its folder (`chat_tools`, as a project
    /// may say it) when no `acp` command was recorded.
    fn thread_has_panes_tools(&self, pane: &Pane, cx: &gpui_kit::App) -> bool {
        let terminal = pane.terminal.read(cx);
        if terminal
            .chat()
            .is_some_and(|log| log.quiet_of(crate::chat::QuietKey::Tools).is_some())
        {
            return false;
        }
        terminal
            .initial_command()
            .and_then(command_has_panes_tools)
            .or_else(|| terminal.chat_command().and_then(command_has_panes_tools))
            .unwrap_or_else(|| {
                matches!(
                    self.settings_in(terminal.cwd.as_deref()).chat_tools,
                    crate::config::ChatTools::Panes | crate::config::ChatTools::All
                )
            })
    }

    /// Whether the pane has an agent in it that runs, as the rail counts agents.
    pub(super) fn has_agent(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        let key = (self.machine.clone(), id);
        self.agents(cx).iter().any(|agent| agent.key == key)
    }

    /// Whether the pane has an agent in it that can be marked: one that runs, and that is no manager yet.
    pub(super) fn can_make_manager(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        !self.session.is_manager(id) && self.has_agent(id, cx)
    }

    /// The managers that the agent in a pane could be put under, in the order that agents are offered: the other agents that are marked,
    /// but not the one that it is under already.
    pub(super) fn managers_for(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<Recipient> {
        let under = self.session.parent_pane(id);
        let managers = self.agent_choices(cx);
        managers
            .into_iter()
            .filter(|who| who.pane != id && Some(who.pane) != under && self.session.is_manager(who.pane))
            .map(|who| self.named_first(who, cx))
            .collect()
    }

    /// A manager as the list "Add to Manager..." calls it: by the name the person gave its tab when it has one (`manager_label`). The
    /// other lists that name agents keep calling them by their agent, with the tab's name beside it.
    fn named_first(&self, who: Recipient, cx: &gpui_kit::App) -> Recipient {
        let given = self
            .tabs
            .iter()
            .find(|tab| self.float.holds(tab, who.pane))
            .and_then(|tab| tabs::non_empty(tab.name.as_deref()).map(str::to_string));
        let folder = self.panes.get(&who.pane).and_then(|pane| pane.terminal.read(cx).folder());
        match manager_label(given.as_deref(), &who.name, folder.as_deref()) {
            // The tab's name is in the label now, and the number of the row is all that is left to say beside it.
            Some(label) => Recipient { name: label, place: None, ..who },
            None => who,
        }
    }

    /// Marks the agent in a pane as a manager, or takes the mark away. It changes nothing about the pane but what is shown of it, and
    /// it is kept with the layout.
    pub(super) fn mark_manager(&mut self, id: PaneId, on: bool, cx: &mut Context<Self>) {
        if self.mark_quietly(id, on, cx) {
            let said = if on { "Marked as a Manager" } else { "Manager mark taken away" };
            self.say(id, said.to_string(), false, cx);
            cx.notify();
        }
    }

    /// The mark of `mark_manager` with no word said of it: true when this call changed it. A pane that is gone, or is as asked already,
    /// changes nothing; a server that cannot keep the mark says so and nothing is marked; a mark that did not take is no change.
    fn mark_quietly(&mut self, id: PaneId, on: bool, cx: &mut Context<Self>) -> bool {
        if !self.panes.contains_key(&id) || self.session.is_manager(id) == on {
            return false;
        }
        // A server that does not read it cannot keep the mark: nothing is marked, and nothing is said to have been.
        if !self.session.serves_managers() {
            self.say_here(OLDER_SERVER_SHORT.to_string(), true, cx);
            return false;
        }
        self.session.set_manager(id, on);
        if self.session.is_manager(id) != on {
            return false;
        }
        self.touch(cx);
        true
    }

    /// "Make this agent a Manager" of the menu of a pane: the mark, and the brief on the agent's line as `New Manager` leaves it, so that one
    /// press gives the agent what a Manager is told and not a badge alone. Nothing is sent: Enter is the person's. ONE note says both, since a
    /// second would take the first one's place. A pane that is a Manager already is left as it is (the menu offers it `Brief this Manager`),
    /// and where the mark does not take (`mark_quietly`: a server that cannot keep it) nothing is briefed.
    pub(super) fn make_manager(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if self.mark_quietly(id, true, cx) {
            self.brief_saying(id, tr!("Marked as a Manager. The brief is on its line: read it, then send").to_string(), window, cx);
        }
    }

    /// Puts the words that tell a manager how to lead on its line, for the person to read and send: where to read how (`cursio --skill`).
    /// Nothing is sent. A conversation takes them in its field; a program in a terminal is typed them by the
    /// server, which does so through its typing guard: not over a question that waits for the person, and not while the agent is at work
    /// (it waits for it to be idle).
    pub(super) fn brief_manager(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.brief_saying(id, "The brief is on its line: read it, then send".to_string(), window, cx);
    }

    /// `brief_manager` with the note that is said once the words are on the line: `make_manager` has it say the mark too.
    fn brief_saying(&mut self, id: PaneId, said: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.session.is_manager(id) {
            return;
        }
        let Some(pane) = self.panes.get(&id) else {
            return;
        };
        let words = crate::manager::brief_words();
        let chat = pane.chat.clone().filter(|_| pane.shows_chat());
        let words = if chat.is_some() && !self.thread_has_panes_tools(pane, cx) {
            format!("{words} {}", crate::hint::ACT_LINE)
        } else {
            words
        };
        self.reveal(id, window, cx);
        match chat {
            Some(chat) => chat.update(cx, |chat, cx| chat.add_text(&format!("{words} "), window, cx)),
            None => self.session.request(&typed_brief(id, words)),
        }
        self.say(id, said, false, cx);
    }

    /// New Manager: a new Thread of the agent that New Thread takes (`new_chat`), marked as a Manager, with the words that tell a Manager how to lead on its line
    /// (`brief_manager`) for the person to read and send. Nothing is sent: Enter is the person's. Where no agent is found nothing opens (`open_thread_tab` says
    /// so), and where the server cannot keep the mark nothing opens either, since a Thread that was meant to lead and does not would be a surprise.
    pub(super) fn new_manager(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.session.serves_managers() {
            self.say_here(OLDER_SERVER_SHORT.to_string(), true, cx);
            return;
        }
        let Some(pane) = self.open_thread_tab(false, window, cx) else {
            return;
        };
        self.mark_manager(pane, true, cx);
        if !self.session.is_manager(pane) {
            self.say(pane, "It could not be marked as a Manager".to_string(), true, cx);
            return;
        }
        self.brief_manager(pane, window, cx);
    }

    /// What the menu of a pane offers about its being a manager: the mark, or the brief and the taking away of the mark; and, for an agent
    /// when there is a manager it is not under, the way to put it under one.
    pub(super) fn manager_lines(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<ManagerLine> {
        manager_menu(
            self.session.serves_managers(),
            self.session.is_manager(id),
            self.can_make_manager(id, cx),
            self.has_agent(id, cx),
            !self.managers_for(id, cx).is_empty(),
        )
    }

    /// Does what was picked in the menu of a pane about its being a manager, and closes the menu.
    pub(super) fn manager_do(&mut self, what: ManagerDo, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.pane_menu = None;
        self.focus_current(window, cx);
        match what {
            ManagerDo::Make => self.make_manager(id, window, cx),
            ManagerDo::Unmake => self.mark_manager(id, false, cx),
            ManagerDo::Brief => self.brief_manager(id, window, cx),
            ManagerDo::Adopt => self.pick_manager_for(id, window, cx),
        }
        cx.notify();
    }

    /// Opens the list of the managers that the agent in `id` could go under: the pane goes under the one that is picked (`Send::Adopt`).
    pub(super) fn pick_manager_for(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let managers = self.managers_for(id, cx);
        if managers.is_empty() {
            self.say_here("There is no Manager to add it to".to_string(), true, cx);
            return;
        }
        self.open_pick(Send::Adopt(id), managers, window, cx);
    }

    /// Puts the agent in `pane` under the manager in `manager`, as if the manager had started it: the person carried it onto the manager,
    /// or picked the manager from the list. What the window can see is wrong is said at once (a circle: the manager is under the pane
    /// already); the caps of the settings are the server's to say, and it is asked. Nothing changes here until the server tells that it did
    /// (`adoption_heard`), or refused (`adoption_refused`).
    pub(super) fn adopt_under(&mut self, pane: PaneId, manager: PaneId, cx: &mut Context<Self>) {
        if pane == manager {
            return;
        }
        // A pane or a manager that was closed while the list was open, or a mark that was taken away: the person is told, and nothing is sent.
        if !self.panes.contains_key(&pane) {
            self.say_here("Not added: that agent is gone".to_string(), true, cx);
            return;
        }
        if !self.panes.contains_key(&manager) {
            self.say_here("Not added: that Manager is gone".to_string(), true, cx);
            return;
        }
        if !self.session.is_manager(manager) {
            self.say_here(format!("Not added: {} is not a Manager any more", self.pane_name(manager, cx)), true, cx);
            return;
        }
        // No manager can be there on a server that does not read the requests, but the request is never made on a hope.
        if !self.session.serves_managers() {
            self.say_here(OLDER_SERVER_SHORT.to_string(), true, cx);
            return;
        }
        if !matches!(self.session.condition(), crate::session::Condition::Up) {
            return;
        }
        let (child, lead) = (self.pane_name(pane, cx), self.pane_name(manager, cx));
        if self.session.parent_pane(pane) == Some(manager) {
            self.say_here(format!("{child} is under {lead} already"), false, cx);
            return;
        }
        if family::is_under(manager, pane, |id| self.session.parent_pane(id)) {
            self.say_here(format!("Not added: {lead} is under {child}"), true, cx);
            return;
        }
        self.hook_asked(pane, manager);
        self.adopting = Some((pane, manager, std::time::Instant::now()));
        self.session.adopt(pane, manager);
    }

    /// A tab was carried onto a manager: the pane that has the keyboard in it goes under it.
    pub(super) fn adopt_tab_under(&mut self, tab: u64, manager: PaneId, cx: &mut Context<Self>) {
        if let Some(pane) = self.tabs.iter().find(|found| found.id == tab).map(|found| found.focused) {
            self.adopt_under(pane, manager, cx);
        }
    }

    /// The server says that `pane` has a parent. When this window asked for it a moment ago, it says so where the person is looking; what
    /// other windows or the agents do is drawn, and not said.
    pub(super) fn adoption_heard(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let Some((asked, manager, at)) = self.adopting else { return };
        if asked != pane || self.session.parent_pane(pane) != Some(manager) {
            return;
        }
        self.adopting = None;
        if at.elapsed() < ADOPT_WAIT {
            let said = format!("{} is under {} now", self.pane_name(pane, cx), self.pane_name(manager, cx));
            self.say_here(said, false, cx);
        }
    }

    /// The server refused to start counting a pane that this window asked to put under `manager` as that manager's: the caps are said
    /// where the person is looking, as the row of the manager says them (`family::refusal_note`).
    pub(super) fn adoption_refused(&mut self, manager: PaneId, cx: &mut Context<Self>) {
        let Some((pane, asked, at)) = self.adopting else { return };
        if asked != manager {
            return;
        }
        self.adopting = None;
        // A drop of the list of the tabs that made the agent a Manager for this add: when the refusal has no reason to name, the mark is not
        // left behind for nothing.
        let made = self.hook_refused(pane, manager);
        let lead = self.pane_name(manager, cx);
        match asked::refusal_of(manager).filter(|_| at.elapsed() < ADOPT_WAIT) {
            Some(message) => {
                let note = family::refusal_note(&message);
                self.say_here(format!("Not added to {lead}: {}", note.strip_prefix("refused: ").unwrap_or(&note)), true, cx);
            }
            None if made => {
                self.mark_manager(manager, false, cx);
                self.say_here(format!("Not added to {lead}, so it is no Manager again"), true, cx);
            }
            None => {}
        }
    }

    /// Makes the row of an agent in the Sessions panel carry the agent (`DraggedAgent`) and, when the agent is a manager, take what is
    /// carried onto it: another agent's row, a tab (its pane that has the keyboard), or the head of a pane.
    pub(super) fn family_drag(&self, row: Stateful<Div>, pane: PaneId, label: SharedString, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let lit = move |style: gpui_kit::StyleRefinement| style.bg(design::selected(&theme, design::Tone::Ground));
        let row = row.on_drag(DraggedAgent { id: pane, label }, move |carried, _, _, cx| {
            cx.new(|_| TabGhost::new(carried.label.clone(), theme))
        });
        if !self.session.is_manager(pane) {
            return row;
        }
        row.drag_over::<DraggedAgent>(move |style, carried, _, _| if carried.id == pane { style } else { lit(style) })
            .on_drop(cx.listener(move |this, carried: &DraggedAgent, _, cx| {
                cx.stop_propagation();
                this.adopt_under(carried.id, pane, cx);
            }))
            .drag_over::<DraggedTab>(move |style, _, _, _| lit(style))
            .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                cx.stop_propagation();
                this.adopt_tab_under(carried.id, pane, cx);
            }))
            .drag_over::<DraggedPane>(move |style, carried, _, _| if carried.id == pane { style } else { lit(style) })
            .on_drop(cx.listener(move |this, carried: &DraggedPane, _, cx| {
                cx.stop_propagation();
                this.adopt_under(carried.id, pane, cx);
            }))
    }

    /// The small badge of a manager: a crown and its word, or the crown alone where there is no room for the word. It is in the head of
    /// the pane after the name, and what a script clicks to find out whether the pane is one is `pane-manager-N`.
    pub(super) fn manager_badge(&self, id: PaneId, icon_only: bool) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let quiet = design::quiet(&theme);
        probe::named(
            div()
                .id(("pane-manager", id))
                .flex_none()
                .h(px(18.0))
                .px(px(if icon_only { 5.0 } else { 7.0 }))
                .flex()
                .items_center()
                .gap(px(4.0))
                .rounded(px(crate::controls::RADIUS))
                .bg(quiet.fill)
                .text_size(px(11.0))
                .text_color(theme.text_dim)
                .tooltip(widgets::tip("Manager", Some("The agents it starts report to it"), None, theme))
                .child(glyph(assets::CROWN, controls::ICON_SMALL, theme.text_dim))
                .when(!icon_only, |badge| badge.child("Manager")),
            move || format!("pane-manager-{id}"),
        )
        .into_any_element()
    }

    /// The crown before the name of a manager's row in the Sessions panel, as big as the other glyph of a row and in the colour of the
    /// crowns of the Board. It says what the row is whether or not the manager began anything: the family line and the feed under the row
    /// say what it began. A script clicks it by `session-manager-crown` (and `session-manager-crown-N` for the row N).
    pub(super) fn session_crown(&self, ix: usize) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let crown = div()
            .id(("session-manager-crown", ix))
            .flex_none()
            .w(px(ROW_CROWN))
            .flex()
            .items_center()
            .justify_center()
            .tooltip(widgets::tip_for_icon("Manager", None, theme))
            .child(glyph(assets::CROWN, crate::controls::ICON_SMALL, theme.text_faint));
        let crown = probe::named(crown, move || format!("session-manager-crown-{ix}"));
        probe::named(crown, || "session-manager-crown".to_string()).into_any_element()
    }
}

/// The crown of a manager's row in the Sessions panel is as big as the glyph that stands before the tile of a pane that another one began.
const ROW_CROWN: f32 = crate::controls::ICON_SMALL;

#[cfg(test)]
mod tests {
    use super::*;

    /// What a script sees of the lines: the name each is called by, and whether it can be used.
    fn seen(lines: &[ManagerLine]) -> Vec<(&'static str, bool)> {
        lines.iter().map(|line| (line.key, line.why_not.is_none())).collect()
    }

    #[test]
    fn the_list_of_managers_calls_a_manager_by_the_name_of_its_tab_first_when_the_person_gave_it_one() {
        // Named: the tab's name, the agent, and the folder.
        assert_eq!(
            manager_label(Some("lead two"), "Claude Code", Some("alpha")).as_deref(),
            Some("lead two \u{b7} Claude Code \u{b7} alpha")
        );
        assert_eq!(manager_label(Some("lead two"), "Codex", None).as_deref(), Some("lead two \u{b7} Codex"), "no folder, no part for it");
        assert_eq!(manager_label(Some("  lead  "), "Codex", Some("  ")).as_deref(), Some("lead \u{b7} Codex"), "blanks are no names");
        // Not named: it is called as everywhere else, by its agent, with the folder beside it; the label is not made.
        assert_eq!(manager_label(None, "Claude Code", Some("alpha")), None);
        assert_eq!(manager_label(Some("   "), "Claude Code", Some("alpha")), None);
    }

    #[test]
    fn a_name_that_says_what_another_part_said_is_not_said_twice_and_two_tabs_with_one_name_are_told_apart_by_the_rest() {
        // A tab named for its agent, or for its folder, however the letters are cased.
        assert_eq!(manager_label(Some("Claude Code"), "Claude Code", Some("alpha")).as_deref(), Some("Claude Code \u{b7} alpha"));
        assert_eq!(manager_label(Some("alpha"), "Claude Code", Some("Alpha")).as_deref(), Some("alpha \u{b7} Claude Code"));
        assert_eq!(manager_label(Some("claude code"), "Claude Code", None).as_deref(), Some("claude code"));
        // Two tabs that were given one name: the folder they are in and the agent in them still say which is which.
        let one = manager_label(Some("lead"), "Claude Code", Some("alpha"));
        let other = manager_label(Some("lead"), "Claude Code", Some("beta"));
        let third = manager_label(Some("lead"), "Codex", Some("alpha"));
        assert!(one != other && one != third && other != third, "{one:?} {other:?} {third:?}");
    }

    #[test]
    fn the_palette_says_the_three_manager_lines_in_the_words_of_the_menu_of_a_pane() {
        // One door, one set of words: the palette's `Brief this manager` is the menu's `Brief this Manager`. They differ in the one capital
        // only because each follows its own rule: the palette's rows are in sentence case with Thread and Terminal for the only names
        // (`palette/titles_tests.rs`), and the menu keeps Manager as a name (`rules_tests/menus_tests.rs`).
        use crate::palette::Command;
        let menu = manager_menu(true, true, false, true, false);
        assert_eq!(Command::BriefManager.title().to_lowercase(), menu[0].label.to_lowercase());
        assert_eq!(Command::UnmakeManager.title().to_lowercase(), menu[1].label.to_lowercase());
        assert_eq!(Command::MakeManager.title().to_lowercase(), manager_menu(true, false, true, true, false)[0].label.to_lowercase());
    }

    #[test]
    fn a_server_that_reads_managers_is_offered_what_the_agent_can_do_and_nothing_is_greyed() {
        // `manager_menu(served, is_manager, can_make, has_agent, managers_to_join)`
        assert!(manager_menu(true, false, false, false, true).is_empty(), "a pane that is no agent is offered nothing");
        assert_eq!(seen(&manager_menu(true, false, true, true, false)), [("manager-make", true)]);
        assert_eq!(seen(&manager_menu(true, false, true, true, true)), [("manager-make", true), ("manager-adopt", true)]);
        assert_eq!(seen(&manager_menu(true, true, false, true, false)), [("manager-brief", true), ("manager-unmark", true)]);
        assert_eq!(
            seen(&manager_menu(true, true, false, true, true)),
            [("manager-brief", true), ("manager-unmark", true), ("manager-adopt", true)]
        );
    }

    #[test]
    fn a_server_that_does_not_say_it_reads_managers_has_the_two_lines_greyed_with_the_way_out() {
        let lines = manager_menu(false, false, true, true, false);
        assert_eq!(seen(&lines), [("manager-make", false), ("manager-adopt", false)]);
        assert_eq!((lines[0].label.as_str(), lines[1].label.as_str()), ("Make this agent a Manager", "Add to Manager\u{2026}"));
        assert!(lines.iter().all(|line| line.why_not == Some(OLDER_SERVER)));
        // Said as the owner worded it: where to quit, and that it is opened again.
        assert_eq!(
            OLDER_SERVER,
            "This Cursio server was started by an older app. Quit Cursio with \u{201c}Quit and End All Panes\u{201d} and open it again to use managers."
        );
        // It is no matter what else is known of the pane: nothing can be a manager there, and what is shown is the same.
        assert_eq!(seen(&manager_menu(false, true, false, true, true)), seen(&lines));
        // A pane that is no agent has no line to grey.
        assert!(manager_menu(false, false, false, false, false).is_empty());
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn briefing_a_thread_without_panes_tools_appends_the_cli_act_line_in_the_composer(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use crate::config::ChatTools;
        use crate::workspace::door_tests::{quiet_workspace, tab_of};
        use crate::workspace::popover_kit;

        assert_eq!(command_has_panes_tools("claude"), None);
        assert_eq!(
            command_has_panes_tools("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude-agent-acp"),
            Some(false)
        );
        assert_eq!(
            command_has_panes_tools("\"$CURSIO_BIN\" acp --tools none -- claude-agent-acp"),
            Some(false)
        );
        assert_eq!(
            command_has_panes_tools("\"$CURSIO_BIN\" acp --tools read -- claude-agent-acp"),
            Some(false)
        );
        assert_eq!(
            command_has_panes_tools("\"$CURSIO_BIN\" acp --tools panes -- claude-agent-acp"),
            Some(true)
        );
        assert_eq!(
            command_has_panes_tools("\"$CURSIO_BIN\" acp --tools=all -- claude-agent-acp"),
            Some(true)
        );

        let (_guard, handle, workspace) = popover_kit::window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[10, 11, 12], "threads", window, cx);
            for id in [10_u32, 11, 12] {
                let terminal = ws.panes[&id].terminal.clone();
                terminal.update(cx, |terminal, cx| {
                    terminal.hears(
                        &[
                            crate::chat::Event::Reset,
                            crate::chat::Event::Hello {
                                who: "Claude Code".into(),
                                cwd: "/tmp".into(),
                                ready: true,
                                session: None,
                            },
                        ],
                        cx,
                    );
                });
                let chat = cx.new(|cx| ChatView::new(terminal.clone(), ws.theme, "Menlo".into(), true, window, cx));
                ws.panes.get_mut(&id).unwrap().chat = Some(chat);
                ws.session.set_manager(id, true);
            }
            // Pane 10: started with `--tools panes`
            ws.panes[&10].terminal.update(cx, |terminal, _| {
                terminal.remember_chat_command(Some(
                    "\"$CURSIO_BIN\" acp --name \"Claude Code\" --tools panes -- claude-agent-acp".into(),
                ));
            });
            // Pane 11: started before `Panes` was default (no `--tools` flag in its command), even though config now defaults to `Panes`
            ws.panes[&11].terminal.update(cx, |terminal, _| {
                terminal.remember_chat_command(Some(
                    "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude-agent-acp".into(),
                ));
            });
            // Pane 12: started with `--tools read`
            ws.panes[&12].terminal.update(cx, |terminal, _| {
                terminal.remember_chat_command(Some(
                    "\"$CURSIO_BIN\" acp --name \"Claude Code\" --tools read -- claude-agent-acp".into(),
                ));
            });
            ws.config.chat_tools = Some(ChatTools::Panes);
            ws
        });

        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.brief_manager(10, window, cx);
                let text_10 = ws.panes[&10].chat.as_ref().unwrap().read(cx).draft(cx);
                assert_eq!(text_10, format!("{} ", crate::manager::brief_words()));
                assert!(!text_10.contains(crate::hint::ACT_LINE));

                ws.brief_manager(11, window, cx);
                let text_11 = ws.panes[&11].chat.as_ref().unwrap().read(cx);
                let text_11 = text_11.draft(cx);
                assert_eq!(
                    text_11,
                    format!("{} {} ", crate::manager::brief_words(), crate::hint::ACT_LINE)
                );
                assert!(!text_11.contains('\n'));

                ws.brief_manager(12, window, cx);
                let text_12 = ws.panes[&12].chat.as_ref().unwrap().read(cx).draft(cx);
                assert_eq!(
                    text_12,
                    format!("{} {} ", crate::manager::brief_words(), crate::hint::ACT_LINE)
                );
            });
        });
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn concurrent_draft_writes_for_pane_12_never_leak_into_a_fresh_chat_view_for_pane_12(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use crate::workspace::door_tests::{quiet_workspace, tab_of};
        use crate::workspace::popover_kit;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};

        // Even if the process-wide data_dir has a draft file for pane 12 written on another thread (or by a test
        // with its own isolated draft dir), a test that opens a ChatView for pane 12 without opting into a shared
        // draft folder must always start with an empty composer across 300 rounds.
        let keys = vec!["chat-pane:12".to_string(), "chat-cwd:/tmp".to_string()];
        let stop = Arc::new(AtomicBool::new(false));
        let stop_writer = stop.clone();
        let keys_writer = keys.clone();
        let writer = std::thread::spawn(move || {
            let _isolated = crate::scrollsave::use_test_draft_dir("concurrent-writer-12");
            let mut round = 0usize;
            while !stop_writer.load(Ordering::Relaxed) || round < 300 {
                if let Some(dir) = crate::scrollsave::draft_state_dir() {
                    let _ = crate::scrollsave::write_draft_in(
                        &dir,
                        &keys_writer,
                        "```text\nalpha line\nbeta line\n```\n",
                    );
                }
                let _ = crate::scrollsave::write_draft_in(
                    &crate::config::data_dir(),
                    &keys_writer,
                    "```text\nalpha line\nbeta line\n```\n",
                );
                round += 1;
            }
        });

        let (_guard, handle, workspace) = popover_kit::window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[12], "threads", window, cx);
            let terminal = ws.panes[&12].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        crate::chat::Event::Reset,
                        crate::chat::Event::Hello {
                            who: "Claude Code".into(),
                            cwd: "/tmp".into(),
                            ready: true,
                            session: None,
                        },
                    ],
                    cx,
                );
            });
            ws
        });

        let _ = handle.update(cx, |_, window, cx| {
            let terminal = workspace.read(cx).panes[&12].terminal.clone();
            let theme = workspace.read(cx).theme;
            for round in 0..300 {
                let chat = cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx));
                chat.update(cx, |view, cx| {
                    view.type_text("```text\nalpha line\nbeta line\n```\n", window, cx);
                    view.draft_save_now(cx);
                });
                let fresh = cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx));
                assert_eq!(
                    fresh.read(cx).draft(cx),
                    "",
                    "round {round}: fresh ChatView for pane 12 must not inherit draft from another test or thread"
                );
            }
        });

        stop.store(true, Ordering::Relaxed);
        writer.join().expect("writer thread");
        crate::scrollsave::clear_draft_in(&crate::config::data_dir(), &keys);
    }
}
