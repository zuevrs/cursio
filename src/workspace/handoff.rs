//! Forking a session and handing one off to another agent: what the window does for each. What a brief is, the file it is kept in,
//! the first message of the agent that gets it and how each agent forks are in `crate::handoff`.
//!
//! A fork goes on in the same agent: a tab of its own that begins as a session made from this one, which is left as it was. A
//! hand-off goes to another agent, with a brief in the place of the transcript: the first message of the new session says where
//! the brief is. The session it came from is left as it was too, with a line that says where it went.

use super::*;
use crate::chat;
use crate::handoff::{self, Brief, Capabilities, Extras, HandoffMode, Origin, Route, Where};
use crate::sessions::{self, Product};

/// What a line of a menu that carries a session on does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Carry {
    /// The same agent goes on from the end of it, in a session of its own.
    Fork,
    /// Another agent is given a brief of it, and goes on from that.
    HandOff(Product),
    /// The door of a hand-off opens (`handoff_door`): which agent, and how much of the conversation goes along, are chosen there.
    Door,
}

/// An agent that a session can be handed to, and how it is started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    pub product: Product,
    /// What the menu calls it.
    pub label: String,
    /// The line that starts it in a fresh shell.
    pub command: String,
    /// Whether that is a chat (told over ACP), and not the agent's own screen.
    pub chat: bool,
}

/// A session that is carried on: what is known of it where the menu was opened.
#[derive(Clone, Debug)]
pub(super) struct Source {
    pub product: Product,
    pub session: Option<String>,
    pub cwd: Option<PathBuf>,
    /// What its tab, or its row, is called.
    pub name: String,
    /// The pane it is in, when it is in one: a conversation there is left a note.
    pub pane: Option<PaneId>,
    /// The brief that is made of it is for the same agent to go on from, as a fork, and not for another agent: the new tab is called as a fork is, and the session it came from is not left a note.
    pub fork: bool,
}

/// How long a chat that was started for a hand-off is waited for before its first message is given up on.
const UP_WITHIN: Duration = Duration::from_secs(90);

/// What the store of accounts said lately of the account that an agent runs on in a folder, and when.
type AccountsSeen = std::collections::HashMap<(String, Option<PathBuf>), (std::time::Instant, Option<String>)>;

thread_local! {
    static ACCOUNTS_SEEN: std::cell::RefCell<AccountsSeen> = std::cell::RefCell::new(AccountsSeen::new());
}

/// How long the strips under the messages believe what the store of accounts said: they ask for every row that is drawn, and a press goes by the store as it is (`forget_accounts_seen`).
const ACCOUNTS_BELIEVED: Duration = Duration::from_millis(750);

/// The name of the account that the agent `who` runs under now in `folder` (`limit_go_on::account_of`), asked of the store at most once in a moment for each agent and folder.
fn account_in_use_lately(who: &str, folder: Option<&std::path::Path>) -> Option<String> {
    let key = (who.to_string(), folder.map(std::path::Path::to_path_buf));
    let now = std::time::Instant::now();
    let seen = ACCOUNTS_SEEN.with(|seen| seen.borrow().get(&key).filter(|(at, _)| now.saturating_duration_since(*at) < ACCOUNTS_BELIEVED).map(|(_, name)| name.clone()));
    if let Some(name) = seen {
        return name;
    }
    let name = limit_go_on::account_of(who, folder).map(|dir| crate::vendors::session_actions::Said::account_name(&dir));
    ACCOUNTS_SEEN.with(|seen| seen.borrow_mut().insert(key, (now, name.clone())));
    name
}

/// What the strips last read of the store of accounts is let go of, so that what asks next reads it again: a press goes by the account in use then, not by what a frame saw a moment before.
pub(super) fn forget_accounts_seen() {
    ACCOUNTS_SEEN.with(|seen| seen.borrow_mut().clear());
}

impl Workspace {
    /// The program that `cursor-agent` is on the computer that runs the panes of this window: this one's, or what the computer over ssh said of its own, and the older program while it has said nothing
    /// (`vendors::cursor::kind::on`). A fork word, the box of what is typed and the flag of the mode of a screen are the words of THAT program, and never those of the one on this computer.
    pub(super) fn cursor_kind(&self) -> crate::vendors::cursor::kind::ProgramKind {
        crate::vendors::cursor::kind::on(self.machine.as_deref(), &self.config.machines)
    }

    /// `cursor_kind` for a card that reads it, which is Cursor Agent's alone: a card of any other agent says the same words on every computer, so no computer is asked for it.
    pub(super) fn program_kind_for(&self, spec: &crate::vendors::VendorSpec) -> crate::vendors::cursor::kind::ProgramKind {
        if spec.id == crate::vendors::VendorId::Cursor { self.cursor_kind() } else { crate::vendors::cursor::kind::ProgramKind::Unknown }
    }

    // ---- who can be handed what ----------------------------------------------------------------------------------------------

    /// The agents that a session can be handed to: the ones that are installed and can start, but for the one it is with, each in
    /// the form that suits it (a chat where the agent has one, else its own screen). Installed is as the window's own place has it: this Mac's
    /// programs, and in the window of a Computer what that Computer said it has (`programs_there`), this Mac's until it has said.
    pub(super) fn hand_off_targets(&self, from: Option<Product>) -> Vec<Target> {
        targets_in(&agents::available(&self.candidates, self.programs_there().unwrap_or(&self.found), self.machine.is_none()), from)
    }

    /// What the agent in a pane is, and where: none for a pane with no agent in it.
    pub(super) fn source_of_pane(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Source> {
        let switch = self.switch_of(id, cx)?;
        let name = self
            .tabs
            .iter()
            .find(|tab| tab.focused == id)
            .and_then(|tab| tab.name.clone())
            .unwrap_or_else(|| switch.product.name().to_string());
        Some(Source { product: switch.product, session: switch.session, cwd: switch.cwd, name, pane: Some(id), fork: false })
    }

    /// How the agent in a pane forks its session, when it does: what a chat knows is what its agent said it can do.
    fn pane_fork_route(&self, id: PaneId, source: &Source, cx: &gpui_kit::App) -> Option<Route> {
        let session = source.session.as_deref()?;
        // What the agent said it can do counts while its session is up: a Thread whose program begins again has the words of the one before it until the new one says its own. An account that moved under the run
        // takes the fork away (`WindowFacts::account_moved`): the session is of the other account, and the next message begins the agent again in a new session.
        let moved = self.account_moved_lately(id, cx);
        // An agent that was asked for a fork of this session in a tab of this window and has no method for it is not asked again by a press that says nothing of it: a summary is what is left.
        let refused = self.fork_refused_for(id, cx);
        let chat = self.panes.get(&id)?.terminal.read(cx).chat().map(|log| Capabilities { fork: crate::chat_branch::Session::of(log).forks && !moved && !refused });
        handoff::fork_route_on(source.product, chat, session, self.program_kind_for(source.product.spec()))
    }

    /// Whether the agent of the Thread in `pane` was asked for a fork of its session in a tab of this window and has no method for it (`Said::refuses`, told by the program of that tab when it
    /// answered `no such method`). The tab is the evidence, read as it stands and kept nowhere: it was started to fork that session (`--fork ID` on the line it was started with, which the line it keeps to
    /// begin again leaves out: `fork_asked_by`), and it says so for as long as it is there. Asked again in its place (`Try again`) and made, or closed, the fork is the agent's own again; a Thread whose
    /// session is another one, as after a switch of agent, is no one's to be refused for.
    pub(super) fn fork_refused_for(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        let Some(session) = self.panes.get(&pane).and_then(|held| held.terminal.read(cx).session().map(str::to_string)) else { return false };
        self.panes.iter().any(|(other, held)| {
            let terminal = held.terminal.read(cx);
            *other != pane
                && terminal.initial_command().and_then(crate::agents::fork_asked_by).is_some_and(|(source, _)| source == session)
                && terminal.chat().is_some_and(|log| log.said_now().refuses(crate::vendors::session_actions::Action::Fork))
        })
    }

    /// `pane_fork_route` for a fork of the whole session. The session holds the Thread to its end word for word only where the last answer is the agent's own (`fork_at::is_own_history`): after a switch of agent
    /// it was told the other's answers in a brief, and the Thread is forked from a summary, as the strip under that answer says before the press.
    fn pane_fork_route_whole(&self, id: PaneId, source: &Source, cx: &gpui_kit::App) -> Option<Route> {
        let own = self.panes.get(&id)?.terminal.read(cx).chat().is_none_or(|log| crate::chat_restart::fork_at::is_own_history(log, log.items.len()));
        if own { self.pane_fork_route(id, source, cx) } else { None }
    }

    /// The account that will receive the next turn can differ from the one still named in the log.
    /// Draw from the same short-lived reading as the hand-off strip, but check again before dispatch.
    pub(crate) fn account_moved_for_send(terminal: &Terminal, fresh: bool) -> bool {
        let Some(log) = terminal.chat().filter(|log| log.watches_accounts()) else { return false };
        #[cfg(test)]
        if !crate::testkit::accounts::store_is_named_in_test() {
            return false;
        }
        let folder = terminal.cwd.as_deref();
        let now = if fresh {
            limit_go_on::account_of(&log.who, folder).map(|dir| crate::vendors::session_actions::Said::account_name(&dir))
        } else {
            account_in_use_lately(&log.who, folder)
        };
        log.account_moved_by(now.as_deref())
    }

    /// Whether the account in use is no longer the one that the run of the Thread in `pane` began on (`account_moved`), for what asks of every row that is drawn: the store is read at most once in a
    /// moment, and for a Thread whose engine looks at it at all.
    pub(super) fn account_moved_lately(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        if self.machine.is_some() {
            return false;
        }
        let Some(terminal) = self.panes.get(&pane).map(|found| found.terminal.read(cx)) else { return false };
        let Some(log) = terminal.chat().filter(|log| log.watches_accounts()) else { return false };
        log.account_moved_by(account_in_use_lately(&log.who, terminal.cwd.as_deref()).as_deref())
    }

    /// What only the window knows of the session in a pane, for the strip under the messages of its Thread (`chat_branch`): whether the agent forks at a message, whether there is a program to
    /// start it again with, and what goes along where the person chose nothing. None for a pane with no agent in it.
    pub(super) fn branch_facts(&self, id: PaneId, cx: &gpui_kit::App) -> Option<crate::chat_branch::WindowFacts> {
        let source = self.source_of_pane(id, cx)?;
        Some(crate::chat_branch::WindowFacts {
            at_a_message: self.can_fork_at(id, &source, cx),
            starts: self.restart_command(id, &source, cx).is_some(),
            default_mode: self.switch_default(),
            account_moved: self.account_moved_lately(id, cx),
            fork_refused: self.fork_refused_for(id, cx),
        })
    }

    /// The line that starts the agent of a Thread again in its pane's place (`restart_pane_from`, which says "cannot be started again here" where there is none): the one the Thread was started
    /// with, else the agent's own line for a chat, else the line of an agent of its kind that this window can start as a chat.
    fn restart_line(&self, started_with: Option<String>, source: Option<&Source>) -> Option<String> {
        started_with.or_else(|| {
            let source = source?;
            source.product.chat(None).or_else(|| self.hand_off_targets(None).into_iter().find(|target| target.product == source.product && target.chat).map(|target| target.command))
        })
    }

    /// `restart_line` for what a pane runs now.
    fn restart_command(&self, id: PaneId, source: &Source, cx: &gpui_kit::App) -> Option<String> {
        let started_with = self.panes.get(&id)?.terminal.read(cx).chat_command().map(str::to_string);
        self.restart_line(started_with, Some(source))
    }

    /// Whether the line `Fork this session` of the menu of a pane makes a new session from a summary of its Thread, and not from the agent's own session (`fork_pane`).
    pub(super) fn carry_forks_by_summary(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.source_of_pane(id, cx).is_some_and(|source| self.pane_fork_route_whole(id, &source, cx).is_none())
    }

    /// The lines that a menu of a pane has for carrying its session on: a fork where the agent has a way, or where a brief of the session can be read to begin one (the hand-off
    /// door is opened from the agent's name in the head or from the palette, not from the pane's menu). Nothing for a pane that has no agent in it.
    pub(super) fn carry_lines(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<(String, String, Carry)> {
        let Some(source) = self.source_of_pane(id, cx) else { return Vec::new() };
        let forks = self.pane_fork_route_whole(id, &source, cx).is_some() || self.can_fork_by_brief(id, &source, cx);
        carry_rows(forks.then_some(tr!("Fork this session")), false)
    }

    /// The same for the row of a session that is over: its agent's own ways to fork, which need no conversation to ask, a fork from a brief where the file that holds the session is
    /// on this computer to be read, and the door of a hand-off in the same case.
    pub(super) fn row_carry_lines(&self, product: Product, id: &str, readable: bool) -> Vec<(String, String, Carry)> {
        let by_brief = readable && self.machine.is_none() && self.can_start_here(product);
        let fork = (handoff::fork_route_on(product, None, id, self.program_kind_for(product.spec())).is_some() || by_brief).then_some(tr!("Fork this session"));
        let door = readable && self.machine.is_none() && !self.hand_off_targets(Some(product)).is_empty();
        carry_rows(fork, door)
    }

    /// Whether `product` is installed and can be started in a new tab here, in the form that suits it (`hand_off_targets`).
    fn can_start_here(&self, product: Product) -> bool {
        self.hand_off_targets(None).iter().any(|target| target.product == product)
    }

    /// Whether an agent that has no fork of its own can go on in a new tab that begins from a brief of this session: it can be started here, and there is something to make the brief
    /// of: what was said in its Thread, or the file that holds its session, where that is on this computer and the list of sessions has it.
    fn can_fork_by_brief(&self, id: PaneId, source: &Source, cx: &gpui_kit::App) -> bool {
        if !self.can_start_here(source.product) {
            return false;
        }
        match self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat()) {
            Some(log) => log.items.iter().any(|item| matches!(item, chat::Item::User { .. })),
            None => self.machine.is_none() && source.session.as_deref().and_then(|session| self.listed_session(source.product, session)).is_some_and(|past| past.file.is_some()),
        }
    }

    /// Does what a line of a menu of a pane that carries its session on says, and closes the menu. `at` is where the menu was: the door of
    /// a hand-off opens there.
    pub(super) fn carry_do(&mut self, what: Carry, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.close_pane_menu(window, cx);
        match what {
            Carry::Fork => self.fork_pane(id, window, cx),
            Carry::HandOff(to) => self.hand_off_pane(id, to, window, cx),
            Carry::Door => self.open_hand_off_door(id, at, window, cx),
        }
    }

    /// How much of the conversation the chat in a pane was told to carry when it is handed off or forked (the bar over its field), and what
    /// goes with it. A pane that is not a chat, or whose bar was never used, carries all of it, as a hand-off always did.
    pub(super) fn handoff_choice(&self, id: PaneId, cx: &gpui_kit::App) -> (HandoffMode, Extras) {
        let default = self.switch_default();
        self.panes.get(&id).and_then(|pane| pane.chat.as_ref()).map(|chat| chat.read(cx).handoff_choice_with(default, cx)).unwrap_or_default()
    }

    /// Whether the Thread that `line` starts in `cwd` has Cursio's tool that reads an earlier Thread (`thread_read`), so that the foot of the brief that is made for
    /// it names the tool only where it is there (b627, `fix179` t8). It is asked of the line as the pane will be given it: `spawn_pane_with_program` adds the level
    /// of tools that the settings say for the folder (`with_chat_tools`), and a Thread that is begun with none has no such tool.
    pub(super) fn thread_reads_threads(&self, line: &str, cwd: Option<&std::path::Path>) -> bool {
        crate::agents::chat_line_reads_threads(&crate::agents::with_chat_tools(line, self.tools_for_line(cwd, line)))
    }

    /// What goes along when a Thread is switched to another agent, or handed off, and nothing was chosen on the switch of the hand-off door for it: what
    /// Settings say (`switch_carries`, `When I switch agent, carry`), all of it unless the person changed that.
    pub(super) fn switch_default(&self) -> HandoffMode {
        self.config.switch_carries().mode()
    }

    // ---- fork ----------------------------------------------------------------------------------------------------------------

    /// The agent in a pane goes on in a session of its own that begins as a copy of this one: a tab beside it, in the same folder.
    /// The protocol has no way to say from which message, so it is from the end, and the button says so.
    pub(super) fn fork_pane(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        forget_accounts_seen();
        let Some(source) = self.source_of_pane(id, cx) else { return };
        if self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat()).is_some_and(chat_is_working) {
            self.say_why(id, working_notice(source.product), true, cx);
            return;
        }
        if !self.may_go_on_from(id, cx) {
            return;
        }
        let Some(route) = self.pane_fork_route_whole(id, &source, cx) else {
            self.fork_by_brief(id, source, window, cx);
            return;
        };
        self.fork_from(source, route, window, cx);
    }

    /// An agent that has no fork of its own goes on in a new tab that begins from a brief of this session, as a hand-off to another agent does, and nothing else changes: the session it
    /// came from is left as it was. A Thread is forked from its last turn, as `/fork` does it (its rows go along); the screen of an agent, and a Thread that nothing was said in, are read
    /// from the file that holds the session, where the list of sessions has it.
    fn fork_by_brief(&mut self, id: PaneId, source: Source, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.hand_off_targets(None).into_iter().find(|target| target.product == source.product) else {
            self.say_why(id, tr_f!("{} cannot be started here", source.product.name()), true, cx);
            return;
        };
        let last_said = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat()).and_then(|log| log.items.iter().rposition(|item| matches!(item, chat::Item::User { .. })));
        if let Some(ix) = last_said {
            self.fork_pane_from(id, ix, window, cx);
            return;
        }
        self.hand_off_pane_to(id, Source { fork: true, ..source }, target, window, cx);
    }

    /// Branches a new chat pane seeded up to turn `ix` (`Fork from here`). When `ix` is in the last turn and the agent supports native
    /// session forking (`pane_fork_route`), uses that route; otherwise seeds a new chat tab with the conversation up to turn `ix`.
    pub(super) fn fork_pane_from(&mut self, id: PaneId, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        forget_accounts_seen();
        let Some(source) = self.source_of_pane(id, cx) else { return };
        if self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat()).is_some_and(chat_is_working) {
            self.say_why(id, working_notice(source.product), true, cx);
            return;
        }
        if !self.may_go_on_from(id, cx) {
            return;
        }
        let (mode, extras) = self.handoff_choice(id, cx);
        let turn_info = self.panes.get(&id).and_then(|pane| {
            let log = pane.terminal.read(cx).chat()?;
            let end = crate::chat_ui::ChatView::turn_end_after(&log.items, ix);
            // The whole session is the history up to the end of the Thread only where the agent that answered last is the one it is with now (`pane_fork_route_whole`).
            let is_end = end >= log.items.len() && crate::chat_restart::fork_at::is_own_history(log, end);
            let folder = source.cwd.clone().unwrap_or_default();
            let origin = Origin {
                product: source.product.name().to_string(),
                session: log.session.clone(),
                folder: folder.to_string_lossy().into_owned(),
                branch: None,
            };
            let slice = &log.items[..end.min(log.items.len())];
            let view = handoff::View { origin, items: slice, changed: &[] };
            let brief = Brief::from(&view);
            // Each row goes with the agent that said it, as far as the rows of another agent than the Thread's own reach: a Thread that went on after another agent carries that one's answers, which the session
            // of the new tab was never told word for word (`fork_at::is_own_history`), and a tab that took them for its own would offer a fork at a message that its session has none of. A Thread that one agent
            // said all of carries no author at all, and what comes after the last row of another agent is the agent's own, as it is wherever the Thread keeps no voice for it.
            let carried = |item: &chat::Item| matches!(item, chat::Item::User { .. } | chat::Item::Said(_) | chat::Item::Footer { .. });
            let last_other = slice.iter().enumerate().rposition(|(at, item)| carried(item) && log.author_of(at).trim() != log.who.trim());
            let seeded: Vec<(chat::Item, String)> = slice
                .iter()
                .enumerate()
                .filter(|(_, item)| carried(item))
                .map(|(at, item)| (item.clone(), if last_other.is_some_and(|last| at <= last) { log.author_of(at).to_string() } else { String::new() }))
                .collect();
            Some((is_end, brief, seeded, crate::chat_restart::fork_at::point(log, end)))
        });
        // The agent's own fork is a copy of the whole session: where less was chosen to go along, the new tab is seeded with a brief.
        if let Some((true, _, _, _)) = &turn_info
            && mode == HandoffMode::Full
            && let Some(route) = self.pane_fork_route(id, &source, cx)
        {
            self.fork_from(source, route, window, cx);
            return;
        }
        // An earlier turn of an agent whose bridge forks at a message (`fork_at_a_message`): the new tab is a branch of the real session up to that turn's last answer, which the agent remembers as it was, where
        // the others begin a new session from a brief. Where less was chosen to go along, or the answer cannot be named, the brief is what is made.
        if let Some((_, _, seeded, Some(point))) = &turn_info
            && mode == HandoffMode::Full
            && self.can_fork_at(id, &source, cx)
            && self.fork_at_message(id, &source, point, seeded, ix, window, cx)
        {
            return;
        }
        let Some((_, brief, seeded, _)) = turn_info else {
            self.fork_pane(id, window, cx);
            return;
        };
        if !self.folder_is_there(source.cwd.as_deref(), cx) {
            return;
        }
        let command = source.product.chat(None).or_else(|| {
            self.hand_off_targets(None)
                .into_iter()
                .find(|t| t.product == source.product)
                .map(|t| t.command)
        });
        let extras = Extras { reads_threads: command.as_deref().is_some_and(|line| self.thread_reads_threads(line, source.cwd.as_deref())), ..extras };
        let markdown = brief.to_markdown_for(mode, &extras, handoff::DEFAULT_LIMIT);
        let folder = source.cwd.as_deref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        let prompt = handoff::first_prompt(source.product.name(), &folder, Where::Inline(&markdown));
        // The fork is the Thread going on in another tab (`fork_carry`): it is called as the parent is and asked for the options that the person had
        // chosen. Where the last turn ended well it does not speak at once either: the brief goes with the first words of the person, as a quiet
        // switch does (`quiet_switch`; `handoff_starts_at_once` brings the old way back).
        let parent = self.inheritance_of(id, cx);
        let quiet = !self.config.handoff_starts_at_once
            && self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat()).is_some_and(|log| super::quiet_switch::waits_for_the_person(log, false));
        self.open_tab(source.cwd.clone(), command.map(|cmd| format!("{cmd}\r")), window, cx);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.name = Some(handoff::forked_name(&source.name));
        }
        if let Some(new_pane) = self.tabs.get(self.active).map(|tab| tab.focused).filter(|new_pane| *new_pane != id) {
            self.give_fork_its_parent(new_pane, parent, window, cx);
            if let Some(pane) = self.panes.get(&new_pane) {
                pane.terminal.update(cx, |terminal, cx| {
                    for (item, by) in &seeded {
                        terminal.chat_put_said_by(item.clone(), by, cx);
                    }
                    // The new session is told them in a brief and holds none of them, whoever said them: no fork of it is made at one of them.
                    terminal.chat_told_in_a_brief();
                });
            }
            if brief.asks > 0 || !brief.last.is_empty() {
                if quiet {
                    self.keep_brief_for_first_words(new_pane, handoff::quiet_prelude(&prompt), window, cx);
                } else {
                    self.say_when_up(new_pane, prompt, unsent_brief_words(None), window, cx);
                }
            }
        }
        // Two whole sentences: what went along is part of the second, not a piece put after the first.
        let told = if mode == HandoffMode::Full {
            tr_f!("Forked {} into a new tab from turn {}", source.product.name(), ix + 1)
        } else {
            tr_f!("Forked {} into a new tab from turn {}, with {}", source.product.name(), ix + 1, tr!(mode.label()))
        };
        cx.emit(WorkspaceEvent::Tell(told));
    }

    /// Whether the agent in a pane forks its session at one message of it: its Thread has the way to fork over ACP, and its bridge reads the message that the fork is made at (`fork_at_a_message`).
    fn can_fork_at(&self, id: PaneId, source: &Source, cx: &gpui_kit::App) -> bool {
        source.product.spec().session.fork_at_a_message && self.pane_fork_route(id, source, cx).is_some_and(|route| route.is_chat())
    }

    /// The Thread in pane `id` goes on in a new tab that is a fork of its session at one message of the agent (`--fork-point`): the agent keeps what was said up to that message, the tab shows the same rows
    /// (`seeded`: the agent is not asked to tell them again), and what came after is in the session it came from only. False where the line that makes the fork cannot be written, and nothing was done.
    #[allow(clippy::too_many_arguments)]
    fn fork_at_message(&mut self, id: PaneId, source: &Source, point: &crate::acp::ForkPoint, seeded: &[(chat::Item, String)], turn: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(session) = source.session.as_deref() else { return false };
        let Some(command) = source.product.chat(Some(session)).and_then(|line| crate::chat_restart::fork_at::line(&line, session, point)) else { return false };
        if !self.folder_is_there(source.cwd.as_deref(), cx) {
            return true;
        }
        let parent = self.inheritance_of(id, cx);
        self.open_tab(source.cwd.clone(), Some(format!("{command}\r")), window, cx);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.name = Some(handoff::forked_name(&source.name));
        }
        if let Some(new_pane) = self.tabs.get(self.active).map(|tab| tab.focused).filter(|new_pane| *new_pane != id) {
            self.give_fork_its_parent(new_pane, parent, window, cx);
            if let Some(pane) = self.panes.get(&new_pane) {
                pane.terminal.update(cx, |terminal, cx| {
                    for (item, by) in seeded {
                        terminal.chat_put_said_by(item.clone(), by, cx);
                    }
                });
            }
        }
        cx.emit(WorkspaceEvent::Tell(tr_f!("Forked {} into a new tab at turn {}: the agent keeps what was said up to there and nothing after it", source.product.name(), turn + 1)));
        true
    }

    /// Goes back to before message `keep` by forking the agent's own session at the answer before it, for the agents that fork at a message (`fork_at_a_message`): the pane's Thread goes on in a branch that has the
    /// real history up to the cut, the rows before the cut stay as they were, and `say` (an edit's new words) goes to the branch as its first message with nothing told in its place. False where this is not the way (the
    /// agent does not fork at a message, less than all was chosen to go along, nothing was answered before the cut, or the line cannot be written): the caller starts the agent again with a brief, as it always did.
    /// What waited in the queue (`waiting`, `restart_pane_from`) is given back in the field of the branch and told to nobody.
    fn restart_by_fork(
        &mut self,
        id: PaneId,
        keep: usize,
        say: &Option<(String, Vec<String>)>,
        waiting: &[(String, Vec<String>)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(source) = self.source_of_pane(id, cx) else { return false };
        if !self.can_fork_at(id, &source, cx) || self.handoff_choice(id, cx).0 != HandoffMode::Full {
            return false;
        }
        let Some(session) = source.session.clone() else { return false };
        let Some((command, who, folder, rows)) = self.panes.get(&id).and_then(|pane| {
            let term = pane.terminal.read(cx);
            let log = term.chat()?;
            let point = crate::chat_restart::fork_at::point(log, keep)?;
            let command = crate::chat_restart::fork_at::line(term.chat_command()?, &session, &point)?;
            let rows = crate::chat_restart::seed(&log.items, keep).by_authors(log);
            // What the agent said it works in is words (`~/proj`): the folder of the disk is `ChatLog::folder`, taken while the log is in hand.
            let folder = source.cwd.clone().or_else(|| term.cwd.clone()).or_else(|| log.folder());
            Some((command, if log.who.is_empty() { source.product.name().to_string() } else { log.who.clone() }, folder, rows))
        }) else {
            return false;
        };
        let parent = self.inheritance_of(id, cx);
        match self.replace_chat_in_pane(id, &command, folder, who, &rows, crate::chat_restart::FORK_NOTE.to_string(), None, None, window, cx) {
            Some(new_pane) => {
                // The edit's words go to the branch as its first message once its agent is up, and what the person says meanwhile waits for them (`Terminal::pointer_waits`). Where the agent never takes them
                // (the fork is refused, or it does not come up), they are in the field of the Thread, with what is written there, and not said to anyone (`say_edit_when_up`).
                if let Some((words, files)) = say {
                    if let Some(pane) = self.panes.get(&new_pane) {
                        pane.terminal.update(cx, |terminal, _| terminal.pointer_waits = true);
                    }
                    self.say_edit_when_up(new_pane, words.clone(), files.clone(), window, cx);
                }
                self.carry_options_into(new_pane, parent.settings, window, cx);
                self.give_waiting_back(new_pane, waiting, window, cx);
            }
            None => self.restart_failed(id, say, waiting, window, cx),
        }
        true
    }

    /// Starts the agent of `id` again in-place as a new session, seeded with the turns before `keep` and told what was said before
    /// the cut (`say` is `None` for the arrow, where the prelude waits for the next message, and `Some((words, files))` for an inline
    /// edit's Send, where the brief and the new words go together in the first prompt). The list was cut before this is asked, and the messages that waited in the queue of the old
    /// agent (sent while it was busy, or held back after a turn that failed) went with the cut: `waiting` is the words and the files of each, in the order they were sent. The queue was
    /// that session's own and the new session knows none of it, so they come back in the field of the Thread that takes the pane's place, in front of what is written
    /// (`give_waiting_back`), and nothing is said to the new agent. Where the Thread cannot be put in a new pane they are put back in the old one (`restart_failed`).
    pub(super) fn restart_pane_from(
        &mut self,
        id: PaneId,
        keep: usize,
        say: Option<(String, Vec<String>)>,
        waiting: Vec<(String, Vec<String>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        forget_accounts_seen();
        if self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat()).is_some_and(chat_is_working) {
            let notice = self
                .source_of_pane(id, cx)
                .map(|s| working_notice(s.product))
                .unwrap_or_else(|| tr!("This agent is still at work: wait for the turn to end, or stop it first").to_string());
            self.say_why(id, notice, true, cx);
            return;
        }
        if let Some(pane) = self.panes.get(&id) {
            let term = pane.terminal.read(cx);
            if let Some(inputs) = term.chat().and_then(|log| rewind_in_place_inputs(log, keep, &say)) {
                for input in inputs {
                    let _ = term.send_chat(&input);
                }
                return;
            }
        }
        // A session of its own is made from here on, and nothing was made yet: where the access cannot be checked the Thread says so and goes on as it was, as it does where no new pane can be made.
        if !self.may_go_on_from(id, cx) {
            self.restart_failed(id, &say, &waiting, window, cx);
            return;
        }
        if self.restart_by_fork(id, keep, &say, &waiting, window, cx) {
            return;
        }
        let source = self.source_of_pane(id, cx);
        let Some((term_cmd, term_cwd, log_who, log_cwd, log_folder, log_session, mut seed, rows)) = self.panes.get(&id).and_then(|pane| {
            let term = pane.terminal.read(cx);
            let log = term.chat()?;
            let seed = crate::chat_restart::seed(&log.items, keep);
            // The rows that stay, each with the agent that said it (a Thread that went on with another agent has more than one).
            let rows = seed.by_authors(log);
            Some((term.chat_command().map(str::to_string), term.cwd.clone(), log.who.clone(), log.cwd.clone(), log.folder(), log.session.clone(), seed, rows))
        }) else {
            return;
        };
        let command = self.restart_line(term_cmd, source.as_ref());
        let who_name = source
            .as_ref()
            .map(|s| s.product.name().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| if log_who.is_empty() { tr!("This agent").to_string() } else { log_who.clone() });
        let Some(command) = command else {
            if let Some(pane) = self.panes.get(&id) {
                let term = pane.terminal.read(cx);
                let _ = term.send_chat(&chat::Input::Truncate { keep });
                if let Some((text, files)) = say {
                    let _ = term.send_chat(&chat::Input::Say { text, files });
                }
            }
            self.say_why(id, tr_f!("{who_name} cannot be started again here", who_name = who_name), true, cx);
            return;
        };
        let cwd = source
            .as_ref()
            .and_then(|s| s.cwd.clone())
            .or(term_cwd)
            // What the agent said it works in is words (`~/proj`): the folder of the disk is `ChatLog::folder`, taken while the log was in hand.
            .or(log_folder);
        let folder_str = cwd.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| log_cwd.clone());
        let (mode, extras) = self.handoff_choice(id, cx);
        let extras = Extras { reads_threads: self.thread_reads_threads(&command, cwd.as_deref()), ..extras };
        seed.brief.origin = Origin {
            product: who_name.clone(),
            session: log_session,
            folder: folder_str,
            branch: None,
        };
        let brief_markdown = if seed.brief.asks > 0 || !seed.brief.last.is_empty() {
            seed.brief.to_markdown_for(mode, &extras, handoff::DEFAULT_LIMIT)
        } else {
            String::new()
        };
        let said_again = say.clone();
        let (prelude, first_prompt) = match say {
            None => {
                let p = crate::chat_restart::restart_prompt(&brief_markdown, None);
                ((!p.is_empty()).then_some(p), None)
            }
            Some((words, files)) => {
                let prompt = crate::chat_restart::restart_prompt(&brief_markdown, Some(&words));
                (None, Some((prompt, files, unsent_brief_words(None))))
            }
        };
        // What the person chose in the Thread (the model, the effort, the mode) is not the new session's: it begins at the agent's own. The new session is asked for them once its agent is up,
        // as a fork is, and the words that go with Send wait for that: the flag is put in this same update, before any look is taken (`Terminal::picks_wait`).
        let parent = self.inheritance_of(id, cx);
        match self.replace_chat_in_pane(
            id,
            &command,
            cwd,
            if log_who.is_empty() { who_name } else { log_who },
            &rows,
            crate::chat_restart::RESTART_NOTE.to_string(),
            prelude,
            first_prompt,
            window,
            cx,
        ) {
            Some(new_pane) => {
                self.carry_options_into(new_pane, parent.settings, window, cx);
                self.give_waiting_back(new_pane, &waiting, window, cx);
            }
            None => self.restart_failed(id, &said_again, &waiting, window, cx),
        }
    }

    /// The messages that waited in the queue of the Thread that was let go of (`waiting`: the words and the files of each, in the order they were sent) come back in the field of the Thread in
    /// `pane`, which takes its place: the queue was the old session's own, and the new session knows none of it (`ChatView::take_back_waiting`, which a switch of agent uses as well). Nothing is said
    /// to the new agent, and what the person had written in the field stays after them.
    fn give_waiting_back(&mut self, pane: PaneId, waiting: &[(String, Vec<String>)], window: &mut Window, cx: &mut Context<Self>) {
        if waiting.is_empty() {
            return;
        }
        if let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) {
            chat.update(cx, |chat, cx| chat.take_back_waiting(waiting, window, cx));
        }
    }

    /// The Thread of `pane` could not be put in a new pane, so it goes on as it was, and nothing of the person's is lost with the try. Its agent still holds the queue whose rows the cut of the list
    /// took: the rows are put at the end again, where a message that waits stands, so that the person sees them wait and a second try finds them to take along (they go in the other way round,
    /// because what is put goes before the messages that wait). They are not put in the field as well: the agent would say them, and so would a Send. The words of an edit were not said and the box
    /// that held them is shut: they go to the end of the field with their files, to be said again, as they do where the agent cannot be told them.
    fn restart_failed(&mut self, pane: PaneId, say: &Option<(String, Vec<String>)>, waiting: &[(String, Vec<String>)], window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.panes.get(&pane) else { return };
        held.terminal.update(cx, |terminal, cx| {
            for (text, files) in waiting.iter().rev() {
                terminal.chat_put(chat::Item::User { text: text.clone(), queued: true, files: files.clone() }, cx);
            }
        });
        let (Some((words, files)), Some(chat)) = (say, held.chat.clone()) else { return };
        chat.update(cx, |chat, cx| {
            chat.add_text(words, window, cx);
            chat.attach(&files.iter().map(PathBuf::from).collect::<Vec<_>>(), cx);
        });
    }

    /// Replaces the chat program in `id` with `command`, seeding the new pane's conversation with `items` and `note`, preserving the
    /// composer state of the old view, and either arming `prelude` for the next user message or sending `first_prompt` once the new
    /// session is ready. Shared by `switch_agent_in_pane`, `restart_pane_from` and the first message of a Thread that is to run in a worktree
    /// (`isolation`). The pane the Thread is in now, when there was one to replace.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn replace_chat_in_pane(
        &mut self,
        id: PaneId,
        command: &str,
        cwd: Option<PathBuf>,
        who: String,
        items: &[(chat::Item, String)],
        note: String,
        prelude: Option<String>,
        first_prompt: Option<(String, Vec<String>, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        let old = self.panes.get(&id).and_then(|pane| pane.chat.clone());
        let carry = old.as_ref().map(|chat| chat.read(cx).carry_over(cx));
        // The Thread keeps its title: what the new agent names its session after (the pointer, or the first words) is not the Thread's name.
        let title = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).title.clone());
        let log_cwd = cwd.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        // The Thread goes on from the session of the old pane and from the ones that pane went on from: where rows go along, the new pane has all their talk, and the lists of
        // earlier sessions do not offer them while it is open (`Terminal::carries_sessions`).
        let carried = if items.is_empty() { Vec::new() } else { self.panes.get(&id).map(|pane| pane.terminal.read(cx).carried_if_replaced()).unwrap_or_default() };
        // The stays of the agents that were in the Thread go on with its rows (`handoff::back`): a switch back to one of them is made from them.
        let visits = if items.is_empty() { Default::default() } else { self.visits_of(id, cx) };
        // The Thread keeps the folders of its Project that it was begun with where it goes on in the same Project (`project_roots.rs`): a switch of the agent neither widens nor narrows what it was asked to work in, and
        // the new agent is told what it is given once it is up.
        let command = self.keep_project_folders(id, command, cwd.as_deref(), cx);
        let new_pane = self.replace_pane(id, format!("{command}\r"), cwd, None, window, cx)?;
        // The words in the field go on with the Thread, in memory (`restore_after_restart`, below), and the pane that was let go of saved its field as it went (`replace_pane`): no draft of
        // it may keep them. A restart numbers the panes again, so the first new tab after it is given the number of this pane and would show them in a Thread that is not there.
        if let Some(old) = old {
            old.read(cx).draft_forget(cx);
        }
        // The session that was gone back to in the old pane is not the one the new agent works in.
        self.card_left(new_pane);
        if let Some(pane) = self.panes.get(&new_pane) {
            pane.terminal.update(cx, |terminal, cx| {
                terminal.carries_title(title);
                terminal.carries_sessions(carried);
                terminal.carries_visits(visits);
                terminal.seed_chat_meta(who, log_cwd, cx);
                // Each row is put with the agent that said it: the Thread is with `who` now, and the rows before it may be another's.
                for (item, by) in items {
                    terminal.chat_put_by(item.clone(), by, cx);
                }
                // A switch of the agent in a Thread that has said nothing has no line to leave: there is nothing above it.
                if !note.is_empty() {
                    terminal.chat_put(chat::Item::Note { text: note, bad: false }, cx);
                }
                // A switch that kept the pointer back shows its card now, and the pointer goes with the person's next message (`quiet_switch`).
                if let Some(prelude) = prelude.as_deref() {
                    terminal.waits_with_pointer(prelude, cx);
                }
            });
        }
        self.chat_changed(new_pane, window, cx);
        if let Some(chat) = self.panes.get(&new_pane).and_then(|pane| pane.chat.clone()) {
            let carry = carry.unwrap_or_default();
            chat.update(cx, |chat, cx| chat.restore_after_restart(carry, prelude, window, cx));
        }
        if let Some((prompt, files, unsent)) = first_prompt {
            // What the person says while the new agent starts waits for this message (`Terminal::pointer_waits`): the agent reads the brief first.
            if let Some(pane) = self.panes.get(&new_pane) {
                pane.terminal.update(cx, |terminal, _| terminal.pointer_waits = true);
            }
            self.say_files_when_up(new_pane, prompt, files, unsent, window, cx);
        }
        Some(new_pane)
    }

    /// The same for a session that is over, from its row in the list.
    pub(super) fn fork_row(&mut self, past: &sessions::Past, window: &mut Window, cx: &mut Context<Self>) {
        let mut source = Source { product: past.product, session: Some(past.id.clone()), cwd: Some(past.cwd.clone()), name: past.title.clone(), pane: None, fork: false };
        let Some(route) = handoff::fork_route_on(past.product, None, &past.id, self.program_kind_for(past.product.spec())) else {
            // The agent has no fork of its own: a new tab of the same agent begins from a brief that is read from the file that holds the session.
            let Some(target) = self.hand_off_targets(None).into_iter().find(|target| target.product == past.product) else {
                cx.emit(WorkspaceEvent::Tell(tr_f!("{} cannot be started here", past.product.name())));
                return;
            };
            source.fork = true;
            self.hand_off_file(source, past.clone(), target, window, cx);
            return;
        };
        self.fork_from(source, route, window, cx);
    }

    fn fork_from(&mut self, source: Source, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        let Some(command) = source.session.as_deref().and_then(|id| route.command(source.product, id)) else { return };
        if !self.folder_is_there(source.cwd.as_deref(), cx) {
            return;
        }
        // The new tab is not the session it was made from: it is not marked as gone back to it (`pane_resumes`), and the agent says
        // which session it is in once it has made it.
        // A fork of a Thread that is in a pane is that Thread going on, with its title and the options its person chose (`fork_carry`).
        let parent = source.pane.filter(|_| route.is_chat()).map(|pane| self.inheritance_of(pane, cx));
        self.open_tab(source.cwd.clone(), Some(format!("{command}\r")), window, cx);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.name = Some(handoff::forked_name(&source.name));
        }
        if let Some(parent) = parent
            && let Some(new_pane) = self.tabs.get(self.active).map(|tab| tab.focused).filter(|new_pane| Some(*new_pane) != source.pane)
        {
            self.give_fork_its_parent(new_pane, parent, window, cx);
        }
        // One whole sentence for each way the fork goes on: the place it is in is not a word that another language puts into a sentence as it stands.
        let told = if route.is_chat() {
            tr_f!("Forked {} into a new tab, in a Thread: from the end of the session", source.product.name())
        } else {
            tr_f!("Forked {} into a new tab, in Terminal: from the end of the session", source.product.name())
        };
        cx.emit(WorkspaceEvent::Tell(told));
    }

    // ---- hand-off ------------------------------------------------------------------------------------------------------------

    /// The session of the agent in a pane is handed to another agent: a brief of it is made, and a new tab starts the other agent
    /// with the brief as its first message. A conversation knows what was said in it; an agent's own screen is read from the file
    /// it keeps the session in, where the list of sessions has it.
    pub(super) fn hand_off_pane(&mut self, id: PaneId, to: Product, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self.source_of_pane(id, cx) else { return };
        if self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat()).is_some_and(chat_is_working) {
            self.say_why(id, working_notice(source.product), true, cx);
            return;
        }
        let Some(target) = self.hand_off_targets(Some(source.product)).into_iter().find(|target| target.product == to) else {
            self.say_why(id, tr_f!("{} cannot be started here", to.name()), true, cx);
            return;
        };
        self.hand_off_pane_to(id, source, target, window, cx);
    }

    /// The brief of the session in pane `id` is made, for `target` to begin from: a hand-off to another agent, or (`source.fork`) a fork of the same agent that has none of its own.
    fn hand_off_pane_to(&mut self, id: PaneId, source: Source, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        let carry = self.handoff_choice(id, cx);
        let folder = source.cwd.clone().unwrap_or_default();
        let origin = |session: Option<String>| Origin {
            product: source.product.name().to_string(),
            session,
            folder: folder.to_string_lossy().into_owned(),
            branch: None,
        };
        let from_chat = self.panes.get(&id).and_then(|pane| {
            let log = pane.terminal.read(cx).chat()?;
            let view = handoff::View { origin: origin(log.session.clone()), items: &log.items, changed: &[] };
            Some(Brief::from(&view))
        });
        match from_chat {
            Some(brief) if brief.asks == 0 && brief.last.is_empty() => {
                let words = if source.fork { tr!("Nothing was said in this session yet: there is nothing to fork") } else { tr!("Nothing was said in this session yet: there is nothing to hand off") };
                self.say_why(id, words.to_string(), true, cx);
            }
            Some(brief) => self.hand_off_now(source, brief, true, carry, target, window, cx),
            None => match source.session.clone().and_then(|session| self.listed_session(source.product, &session)) {
                Some(past) => self.hand_off_file(source, past, target, window, cx),
                None => self.say_why(id, tr!("This session is not in the list of sessions yet, so there is nothing to read: say something to it first").to_string(), true, cx),
            },
        }
    }

    /// The same for a session that is over, from its row in the list: its file is read out of the way of the window.
    pub(super) fn hand_off_row(&mut self, past: &sessions::Past, to: Product, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.hand_off_targets(Some(past.product)).into_iter().find(|target| target.product == to) else {
            cx.emit(WorkspaceEvent::Tell(tr_f!("{} cannot be started here", to.name())));
            return;
        };
        let source = Source { product: past.product, session: Some(past.id.clone()), cwd: Some(past.cwd.clone()), name: past.title.clone(), pane: None, fork: false };
        self.hand_off_file(source, past.clone(), target, window, cx);
    }

    fn hand_off_file(&mut self, source: Source, past: sessions::Past, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = past.file.clone().filter(|_| self.machine.is_none()) else {
            cx.emit(WorkspaceEvent::Tell(session_file_missing_words()));
            return;
        };
        let mut origin = Origin {
            product: past.product.name().to_string(),
            session: Some(past.id.clone()),
            folder: past.cwd.to_string_lossy().into_owned(),
            branch: None,
        };
        let cwd = past.cwd.clone();
        let product = past.product;
        cx.spawn_in(window, async move |this, cx| {
            let brief = cx
                .background_executor()
                .spawn(async move {
                    origin.branch = handoff::branch_of(&cwd);
                    handoff::read_file(product, &file, origin, &[])
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match brief {
                Some(brief) => this.hand_off_now(source, brief, false, (HandoffMode::Full, Extras::default()), target, window, cx),
                None => cx.emit(WorkspaceEvent::Tell(hand_off_failed_words())),
            });
        })
        .detach();
    }

    /// The brief is there: it is kept in a file, a new tab starts the other agent in the same folder, and the first message tells it
    /// where the brief is (or has the brief in it, where the other agent is on another computer than the brief). A chat is told when
    /// it is up; an agent's own screen takes it as the first message it starts with, so that nothing is typed into a screen that has
    /// no prompt yet. The session it came from is left as it was, with a line. How much of it the brief has, and the changes and
    /// to-dos that go with it, are what the chat's bar chose (`handoff_choice`); a session read from a file has all of it.
    #[allow(clippy::too_many_arguments)]
    fn hand_off_now(
        &mut self,
        source: Source,
        mut brief: Brief,
        need_branch: bool,
        (mode, extras): (HandoffMode, Extras),
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.folder_is_there(source.cwd.as_deref(), cx) {
            return;
        }
        // The agent's own screen that takes the brief has no Cursio tools, and a Thread has them only as the line that starts it gives them.
        let extras = Extras { reads_threads: target.chat && self.thread_reads_threads(&target.command, source.cwd.as_deref()), ..extras };
        // What was written down for this work goes along as it does on a switch in place. No card is shown here, so nothing is left out: every rule and every note that applies is in the brief, and where
        // they cannot be read, or do not fit whole, no brief is made (`payload::brief_without_a_card`).
        let (ask, keeper) = (self.recall_ask_for(source.pane, Some(target.product), source.cwd.as_deref(), source.session.clone()), self.assistants.keeper.clone());
        let cwd = source.cwd.clone();
        let save_locally = self.machine.is_none();
        let handoffs_dir = crate::config::data_dir().join("handoffs");
        let from_name = source.product.name().to_string();
        let target_label = target.label.clone();
        cx.spawn_in(window, async move |this, cx| {
            let made = cx
                .background_executor()
                .spawn(async move {
                    if need_branch {
                        brief.origin.branch = cwd.as_deref().and_then(handoff::branch_of);
                    }
                    let made = handoff::payload::brief_without_a_card(&brief, mode, extras, &*keeper, &ask, handoff::DEFAULT_LIMIT)?;
                    let saved = if save_locally {
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0);
                        handoff::save(&handoffs_dir, &from_name, &target_label, &made.markdown, now).ok()
                    } else {
                        None
                    };
                    // The file is read by the new agent later, and what was written down for the work can be taken back before it is: it is kept with what it carried, for the one that gets the tab to hold it
                    // (`handoff_waiting.rs`). Nothing was left out of it, so nothing is kept out of it later.
                    let waiting = saved.as_deref().map(|path| {
                        let mut waiting = handoff::waiting::Waiting::new(ask.clone(), std::collections::BTreeSet::new(), made.recall.clone());
                        waiting.holds(path, &made.markdown);
                        waiting
                    });
                    Ok::<_, handoff::payload::Blocked>((made.markdown, saved, waiting))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match made {
                Ok((markdown, saved, waiting)) => this.finish_hand_off(source, target, (markdown, saved, waiting), window, cx),
                Err(held) => cx.emit(WorkspaceEvent::Tell(crate::chat_ui::handoff_preview::blocked_words(&held))),
            });
        })
        .detach();
    }

    fn finish_hand_off(
        &mut self,
        source: Source,
        target: Target,
        (markdown, saved, mut waiting): (String, Option<PathBuf>, Option<handoff::waiting::Waiting>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.folder_is_there(source.cwd.as_deref(), cx) {
            // No tab is opened, so nothing will read the brief that was just made for it, and nobody was told where it is: it is not left behind with what was written down in it.
            if let Some(path) = &saved {
                let _ = std::fs::remove_file(path);
            }
            return;
        }
        let from = source.product.name();
        let folder = source.cwd.as_deref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        let prompt = match &saved {
            Some(path) => handoff::first_prompt(from, &folder, Where::File(path)),
            None => handoff::first_prompt(from, &folder, Where::Inline(&markdown)),
        };
        let mut no_spelling = false;
        let line = if target.chat {
            target.command.clone()
        } else {
            // What is typed is spelt for the shell that the new tab starts with: a PowerShell reads a `'` doubled and not as sh writes it, and `cmd` reads a `"`.
            // Another computer's tab is what it always was, a POSIX one: this PC's shell says nothing of the shell there.
            let dialect = if self.machine.is_some() { crate::os_shell::Dialect::Posix } else { handoff::tab_dialect() };
            // The new tab is opened in the folder of the source; an agent that would leave the home folder is told to stay in it (`launch_folder`).
            let command = source.cwd.as_deref().map_or_else(|| target.command.clone(), |dir| handoff::command_kept_in_for(dialect, &target.command, dir));
            match handoff::terminal_with_prompt_for(dialect, target.product, &command, &prompt) {
                Some(line) => line,
                // A line break is a key to the line editor of PowerShell and `cmd`: the agent is started without the message, and the person is told below.
                None => {
                    no_spelling = true;
                    command
                }
            }
        };
        // The brief is a file that the agent of the new tab reads later, and what was written down for the work may have been taken back while it was made: the file is brought to what is written down
        // now, before there is an agent to read it, and held against what is written down after (`handoff_waiting.rs`).
        if let Some(held) = waiting.as_mut() {
            held.mend(self.assistants.keeper.as_ref());
        }
        self.open_tab(source.cwd.clone(), Some(format!("{line}\r")), window, cx);
        let pane = self.tabs.get(self.active).map(|tab| tab.focused);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.name = Some(if source.fork { handoff::forked_name(&source.name) } else { format!("{} \u{2190} {from}", target.label) });
        }
        if let (Some(pane), Some(waiting)) = (pane, waiting) {
            self.hold_hand_off(pane, waiting);
        }
        if let (true, Some(pane)) = (target.chat, pane) {
            // The level picked last for the agent is asked before the brief is said: what is said waits for the options that are chosen (`Terminal::picks_wait`).
            self.ask_the_last_level(pane, target.product.name(), &line, window, cx);
            self.say_when_up(pane, prompt, unsent_brief_words(saved.as_deref()), window, cx);
        }
        // The original keeps its conversation as it was: a line says where the work went. A fork says so in the window's own words and leaves the conversation as it is, as a fork of an agent that
        // has its own way is told (`fork_from`).
        let words = if source.fork { tr_f!("Forked {} into a new tab, from a brief of the session", from) } else { tr_f!("Handed off to {}", target.label) };
        let note = source.pane.filter(|_| !source.fork).and_then(|pane| self.panes.get(&pane)).map(|pane| pane.terminal.clone()).filter(|terminal| terminal.read(cx).chat().is_some());
        match note {
            Some(terminal) => {
                // A chat that cannot be told now (its link is down, or it is signing in) gets the line in the window's own words instead.
                if !terminal.read(cx).send_chat(&chat::Input::Note { text: words.clone() }) {
                    cx.emit(WorkspaceEvent::Tell(words));
                }
            }
            None => cx.emit(WorkspaceEvent::Tell(words)),
        }
        // Said last, so that it is what stays on the screen: the agent has no brief and the person has to give it one.
        if no_spelling {
            cx.emit(WorkspaceEvent::Tell(no_spelling_of_brief_words(&target.label)));
        }
        cx.notify();
    }

    /// Says `text` to the conversation in `pane` as soon as the agent there is up, which is waited for a minute and a half at most:
    /// a message said before it is ready would be lost, and the first prompt of a hand-off or a task is not to be.
    pub(super) fn say_when_up(&mut self, pane: PaneId, text: String, unsent: String, window: &mut Window, cx: &mut Context<Self>) {
        self.say_files_when_up(pane, text, Vec::new(), unsent, window, cx);
    }

    pub(super) fn say_files_when_up(
        &mut self,
        pane: PaneId,
        text: String,
        files: Vec<String>,
        unsent: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.say_when_up_or_give_back(pane, text, files, unsent, false, |_, _| Ok(()), window, cx);
    }

    /// `say_files_when_up` for the words of an edit that a branch was made for (`restart_by_fork`): they are the person's own, and where the agent never took them they are not lost with the note that
    /// says so. They go to the end of the field of the Thread, with their files, after whatever is written there, and are said when the person says so: nothing is sent in their place, and the Thread that
    /// is begun again in this one's place (`Try again`) has them in its field with the rest.
    pub(super) fn say_edit_when_up(&mut self, pane: PaneId, words: String, files: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let unsent = unsent_edit_words(&words);
        self.say_when_up_or_give_back(pane, words, files, unsent, true, |_, _| Ok(()), window, cx);
    }

    /// The words of an edit that was never said (`say_edit_when_up`) go to the end of the field of the Thread in `pane`, with their files: after what is written there, never over it, and with the keyboard
    /// where it is, since the person may be writing in another pane when the agent gives up.
    fn give_unsent_words_back(&mut self, pane: PaneId, words: &str, files: &[String], window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) else { return };
        chat.update(cx, |chat, cx| {
            chat.add_text_apart(words, window, cx);
            chat.attach(&files.iter().map(PathBuf::from).collect::<Vec<_>>(), cx);
        });
    }

    /// `say_files_when_up`, and where `give_back` is set the words that never went are put back in the field of the Thread as well (`give_unsent_words_back`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn say_when_up_or_give_back(
        &mut self,
        pane: PaneId,
        text: String,
        files: Vec<String>,
        unsent: String,
        give_back: bool,
        before_send: impl Fn(&Self, &crate::terminal::Terminal) -> Result<(), String> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let began = Instant::now();
            let mut unsent = unsent;
            loop {
                let elapsed = began.elapsed();
                let step = this.update_in(cx, |this, window, cx| {
                    let Some(terminal) = this.panes.get(&pane).map(|pane| pane.terminal.clone()) else {
                        return PromptPoll::Sent;
                    };
                    let (over, sent) = {
                        let terminal = terminal.read(cx);
                        match terminal.chat() {
                            Some(log) if log.over => (true, None),
                            // The options that the person chose are still to be asked of an agent that is up (`Terminal::picks_wait`): what is said goes after them.
                            Some(log) if log.ready && !terminal.picks_wait => {
                                match before_send(this, terminal) {
                                    Ok(()) => {
                                        let ok = terminal.send_chat(&chat::Input::Say { text: text.clone(), files: files.clone() });
                                        (false, Some(ok))
                                    }
                                    Err(why) => {
                                        unsent = why;
                                        (true, None)
                                    }
                                }
                            }
                            _ => (false, None),
                        }
                    };
                    let step = poll_prompt(over, sent, elapsed);
                    if step == PromptPoll::Expired {
                        this.say(pane, unsent.clone(), true, cx);
                        if give_back {
                            this.give_unsent_words_back(pane, &text, &files, window, cx);
                        }
                    }
                    // The message went or was given up: what a person said meanwhile (`Terminal::pointer_waits`) goes now, after it.
                    if step != PromptPoll::Wait
                        && let Some(terminal) = this.panes.get(&pane).map(|pane| pane.terminal.clone())
                    {
                        terminal.update(cx, |terminal, cx| {
                            if std::mem::take(&mut terminal.pointer_waits) {
                                cx.notify();
                            }
                        });
                    }
                    step
                });
                match step {
                    Ok(PromptPoll::Sent | PromptPoll::Expired) | Err(_) => return,
                    // A look at the agent is a few reads of memory: it is made often enough that the message is on its way in the frame after the
                    // agent said it is up (it was 200 ms, and the pointer to a brief reached the agent 115 to 298 ms late: `where_the_time_goes.md`).
                    Ok(PromptPoll::Wait) => cx.background_executor().timer(Duration::from_millis(50)).await,
                }
            }
        })
        .detach();
    }

    /// Whether the folder that a session was in is there to start another agent in: said where it is not. A folder on another
    /// computer is for its shell to say, in the tab that goes to it.
    pub(super) fn folder_is_there(&mut self, cwd: Option<&Path>, cx: &mut Context<Self>) -> bool {
        if self.machine.is_some() {
            return self.far.is_some();
        }
        // The folder is asked as a click asks it (`folder_asked`): one that does not answer is said so, and nothing is started in it.
        match cwd.and_then(super::project_follow::folder_cannot_be_gone_to) {
            Some(words) => {
                cx.emit(WorkspaceEvent::Tell(words));
                false
            }
            None => true,
        }
    }
}

/// The agents of a list that a session can be handed to: the ones that can start and that a session is read from, but for the one it is
/// with, each in the form that suits it (a chat where the agent has one, else its own screen).
fn targets_in(list: &[Agent], from: Option<Product>) -> Vec<Target> {
    let mut out: Vec<Target> = Vec::new();
    for agent in list {
        let Some(product) = Product::named(agents::plain(&agent.name)) else { continue };
        if Some(product) == from || out.iter().any(|target| target.product == product) {
            continue;
        }
        let forms = [Some(agent.command.as_str()), agent.twin.as_deref()];
        let command = |wanted: Form| forms.iter().flatten().find(|command| agents::form_of(command) == wanted).map(|command| command.to_string());
        let (command, chat) = match (command(Form::Chat), command(Form::Terminal)) {
            (Some(chat), _) => (chat, true),
            (None, Some(screen)) => (screen, false),
            (None, None) => continue,
        };
        out.push(Target { product, label: agents::plain(&agent.name).to_string(), command, chat });
    }
    out
}

/// What a menu says of carrying a session on: a fork where the agent has a way (named as that menu names it), and one line, however many
/// agents there are, that opens the door of a hand-off where there is one to give the session to.
fn carry_rows(fork: Option<&str>, door: bool) -> Vec<(String, String, Carry)> {
    let mut lines = Vec::new();
    if let Some(label) = fork {
        lines.push((label.to_string(), "fork".to_string(), Carry::Fork));
    }
    if door {
        lines.push((tr!("Hand off to\u{2026}").to_string(), "handoff".to_string(), Carry::Door));
    }
    lines
}

/// What a step of waiting to send the first prompt of a hand-off decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PromptPoll {
    /// The conversation took the prompt.
    Sent,
    /// The conversation is not ready yet, or refused the prompt for now: wait and try again.
    Wait,
    /// The conversation ended before taking the prompt, or `UP_WITHIN` is over.
    Expired,
}

fn poll_prompt(over: bool, sent: Option<bool>, elapsed: Duration) -> PromptPoll {
    if over {
        PromptPoll::Expired
    } else if sent == Some(true) {
        PromptPoll::Sent
    } else if elapsed >= UP_WITHIN {
        PromptPoll::Expired
    } else {
        PromptPoll::Wait
    }
}

/// A past session is handed on and its file is not on this computer (a session of another computer, or one the agent keeps out of reach): why nothing was
/// read, and the way that does work, which is to open the session in a tab and hand it off from there, where the agent itself reads it.
pub(super) fn session_file_missing_words() -> String {
    crate::io_words::with_next(
        tr!("The file of that session is not on this computer: it cannot be read for a brief"),
        tr!("Open the session in a tab, then hand it off from there"),
    )
}

/// The file of a past session was there and could not be read into a brief: nothing was handed off, and the same way on.
pub(super) fn hand_off_failed_words() -> String {
    crate::io_words::with_next(tr!("That session could not be read: nothing was handed off"), tr!("Open the session in a tab, then hand it off from there"))
}

/// The first message of a hand-off has no spelling in the shell of the new tab (a line break, in PowerShell or `cmd`): the agent was started without it.
fn no_spelling_of_brief_words(agent: &str) -> String {
    tr_f!("{agent} was started without the hand-off brief: this shell cannot take a message of several lines as its first one", agent = agent)
}

pub(super) fn unsent_brief_words(saved: Option<&Path>) -> String {
    match saved {
        Some(path) => tr_f!("The hand-off brief could not be sent in time: it is saved at {}", path.display()),
        None => tr!("The hand-off brief could not be sent in time").to_string(),
    }
}

/// What is said where an edited message never reached the branch that was made for it: the words are the person's, and are given back.
pub(super) fn unsent_edit_words(words: &str) -> String {
    tr_f!("The edited message was not sent. Its words: {words}", words = words)
}

pub(super) fn chat_is_working(log: &chat::ChatLog) -> bool {
    !log.over && (log.working.is_some() || log.asked().is_some())
}

/// When the active conversation supports native in-place DAG rewinding (`omp --mode rpc` `branch` command)
/// and has not exited, returns the `chat::Input` sequence to send in place (`Truncate { keep }`, followed
/// by `Say { text, files }` if a replacement message was submitted) instead of killing and replacing the pane.
fn rewind_in_place_inputs(
    log: &chat::ChatLog,
    keep: usize,
    say: &Option<(String, Vec<String>)>,
) -> Option<Vec<chat::Input>> {
    // What the agent said it can do counts while its session is up (`chat_branch::Session::of`): a program that has not come up has not said it can take its session back.
    if !crate::chat_branch::Session::of(log).rewinds {
        return None;
    }
    let mut inputs = vec![chat::Input::Truncate { keep }];
    if let Some((text, files)) = say {
        inputs.push(chat::Input::Say { text: text.clone(), files: files.clone() });
    }
    Some(inputs)
}

pub(super) fn working_notice(product: Product) -> String {
    tr_f!("{} is at work: wait for the turn to end, or stop it first", product.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_polling_waits_when_refused_and_expires_after_timeout_or_exit() {
        assert_eq!(poll_prompt(false, None, Duration::from_secs(1)), PromptPoll::Wait);
        assert_eq!(
            poll_prompt(false, Some(false), Duration::from_secs(5)),
            PromptPoll::Wait,
            "a refused send_chat while signing in or reconnecting must keep polling"
        );
        assert_eq!(poll_prompt(false, Some(true), Duration::from_secs(5)), PromptPoll::Sent);
        assert_eq!(poll_prompt(false, Some(false), UP_WITHIN), PromptPoll::Expired);
        assert_eq!(poll_prompt(false, None, UP_WITHIN + Duration::from_secs(1)), PromptPoll::Expired);
        assert_eq!(poll_prompt(true, None, Duration::from_secs(2)), PromptPoll::Expired);
        assert!(unsent_brief_words(Some(Path::new("/tmp/brief.md"))).contains("/tmp/brief.md"));
    }

    #[test]
    fn fork_and_handoff_refuse_while_chat_is_working() {
        let mut log = chat::ChatLog::default();
        assert!(!chat_is_working(&log));

        log.apply(chat::Event::Started);
        assert!(chat_is_working(&log), "a turn that has started is working");

        log.apply(chat::Event::Done { how: chat::How::Fine, words: "done".into(), secs: 1 });
        assert!(!chat_is_working(&log), "a finished turn can be forked or handed off");

        log.apply(chat::Event::Ask {
            id: 1,
            what: chat::AskKind::Question,
            title: "Which branch?".into(),
            details: Vec::new(),
            offers: vec!["main".into()],
            shape: chat::Shape::default(),
        });
        assert!(chat_is_working(&log), "an unanswered ask mid-turn still blocks fork and hand-off");

        log.apply(chat::Event::Over);
        assert!(!chat_is_working(&log), "an ended process is no longer working");
        assert_eq!(working_notice(Product::Claude), "Claude Code is at work: wait for the turn to end, or stop it first");
    }

    /// An agent of the config that is listed (so it counts whether or not its program is found here).
    fn listed(name: &str, command: &str) -> Agent {
        Agent { name: name.to_string(), command: command.to_string(), listed: true, twin: None }
    }

    #[test]
    fn the_door_has_each_agent_that_can_be_started_but_the_one_the_session_is_with() {
        let all = [
            listed("omp", "\"$CURSIO_BIN\" acp --name \"omp\" -- omp acp"),
            listed("Codex", "fakecodex"),
            listed("Claude Code", "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- fakeclaude"),
            // A program that no session is read from and no brief is made for is not an agent to hand a session to.
            listed("Something Else", "something"),
            // The same agent twice is one row.
            listed("Codex (terminal)", "fakecodex --again"),
        ];
        let names = |from: Option<Product>| targets_in(&all, from).into_iter().map(|target| target.label).collect::<Vec<_>>();
        assert_eq!(names(Some(Product::Omp)), ["Codex", "Claude Code"]);
        assert_eq!(names(Some(Product::Claude)), ["omp", "Codex"]);
        assert_eq!(names(Some(Product::Codex)), ["omp", "Claude Code"]);
        assert_eq!(names(None), ["omp", "Codex", "Claude Code"]);
        // Each is started in the form that suits it: a chat where it has one, else its own screen.
        let from_omp = targets_in(&all, Some(Product::Omp));
        assert_eq!((from_omp[0].chat, from_omp[0].command.as_str()), (false, "fakecodex"));
        assert!(from_omp[1].chat && from_omp[1].command.contains("fakeclaude"), "{:?}", from_omp[1]);
        // An agent that has both forms is given as its chat.
        let both = Agent { twin: Some("\"$CURSIO_BIN\" acp --name \"Codex\" -- fakecodex-acp".to_string()), ..listed("Codex", "fakecodex") };
        assert!(targets_in(&[both], None)[0].chat);
        // None to hand to: the door has no row, and the menus no line for it.
        assert!(targets_in(&all[..1], Some(Product::Omp)).is_empty());
    }

    #[test]
    fn a_menu_that_carries_a_session_on_has_one_line_for_a_hand_off_however_many_agents_there_are() {
        let line = |label: &str, key: &str, what: Carry| (label.to_string(), key.to_string(), what);
        assert_eq!(
            carry_rows(Some("Fork this session"), true),
            [line("Fork this session", "fork", Carry::Fork), line("Hand off to\u{2026}", "handoff", Carry::Door)]
        );
        assert_eq!(carry_rows(None, true), [line("Hand off to\u{2026}", "handoff", Carry::Door)]);
        assert_eq!(carry_rows(Some("Fork"), false), [line("Fork", "fork", Carry::Fork)]);
        assert!(carry_rows(None, false).is_empty(), "nothing to carry on: no lines, so no separator and no empty menu");
    }

    #[test]
    fn rewind_in_place_inputs_sends_truncate_and_say_without_restart_only_when_can_rewind_is_true() {
        let mut log = chat::ChatLog::default();
        assert_eq!(
            rewind_in_place_inputs(&log, 2, &Some(("new prompt".into(), vec!["a.rs".into()]))),
            None,
            "non-rewindable agents must fall back to pane replacement"
        );

        log.apply(chat::Event::Rewindable { can: true });
        // The new fact (`chat_branch::Session::of`): what the agent said it can do counts while its session is up, so a program that has not come up has not said it can take its session back.
        assert_eq!(rewind_in_place_inputs(&log, 2, &None), None, "a session that is not up is not rewound in place: it is started again");
        log.apply(chat::Event::Hello { who: "omp".into(), cwd: "/p".into(), ready: true, session: Some("s1".into()) });
        assert_eq!(
            rewind_in_place_inputs(&log, 2, &None),
            Some(vec![chat::Input::Truncate { keep: 2 }]),
            "delete-from-here on a rewindable agent sends Truncate in place"
        );
        assert_eq!(
            rewind_in_place_inputs(&log, 2, &Some(("new prompt".into(), vec!["a.rs".into()]))),
            Some(vec![
                chat::Input::Truncate { keep: 2 },
                chat::Input::Say { text: "new prompt".into(), files: vec!["a.rs".into()] },
            ]),
            "edit-and-submit on a rewindable agent sends Truncate then Say in place"
        );

        log.apply(chat::Event::Over);
        assert_eq!(
            rewind_in_place_inputs(&log, 2, &None),
            None,
            "an ended session cannot rewind in place and must fall back to pane replacement"
        );
    }

    #[test]
    fn a_thread_that_went_on_with_this_agent_after_another_is_not_rewound_in_place() {
        let mut log = chat::ChatLog::default();
        log.apply(chat::Event::Hello { who: "Claude Code".into(), cwd: "/p".into(), ready: true, session: Some("s0".into()) });
        log.apply(chat::Event::User { text: "one".into(), queued: false, files: Vec::new() });
        log.apply(chat::Event::Said { text: "ONE".into(), fresh: true });
        // omp comes up over those rows and says it takes its session back: it counts the messages that it was told from its first, and the Thread's first is not one of them.
        log.apply(chat::Event::Hello { who: "omp".into(), cwd: "/p".into(), ready: true, session: Some("s1".into()) });
        log.apply(chat::Event::Rewindable { can: true });
        assert_eq!(rewind_in_place_inputs(&log, 1, &None), None, "the rows above are Claude Code's: the agent is not told to take back a place that it does not have");
        // A Thread that was omp's all through is rewound in place, as it always was.
        let mut own = chat::ChatLog::default();
        own.apply(chat::Event::Hello { who: "omp".into(), cwd: "/p".into(), ready: true, session: Some("s1".into()) });
        own.apply(chat::Event::Rewindable { can: true });
        own.apply(chat::Event::User { text: "one".into(), queued: false, files: Vec::new() });
        own.apply(chat::Event::Said { text: "ONE".into(), fresh: true });
        assert_eq!(rewind_in_place_inputs(&own, 1, &None), Some(vec![chat::Input::Truncate { keep: 1 }]));
    }
}

// What the window says a session can do from a message: a full, a partial and an unavailable session, a switch of the agent and a program that begins again (`chat_branch`).
#[cfg(all(test, feature = "offscreen"))]
mod branch_capability_window_tests;
