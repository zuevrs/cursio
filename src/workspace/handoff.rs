//! Forking a session and handing one off to another agent: what the window does for each. What a brief is, the file it is kept in,
//! the first message of the agent that gets it and how each agent forks are in `crate::handoff`.
//!
//! A fork goes on in the same agent: a tab of its own that begins as a session made from this one, which is left as it was. A
//! hand-off goes to another agent, with a brief in the place of the transcript: the first message of the new session says where
//! the brief is. The session it came from is left as it was too, with a line that says where it went.

use super::*;
use crate::chat;
use crate::handoff::{self, Brief, Capabilities, Origin, Route, Where};
use crate::sessions::{self, Product};

/// What a line of a menu that carries a session on does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Carry {
    /// The same agent goes on from the end of it, in a session of its own.
    Fork,
    /// Another agent is given a brief of it, and goes on from that.
    HandOff(Product),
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
}

/// How long a chat that was started for a hand-off is waited for before its first message is given up on.
const UP_WITHIN: Duration = Duration::from_secs(90);

impl Workspace {
    // ---- who can be handed what ----------------------------------------------------------------------------------------------

    /// The agents that a session can be handed to: the ones that are installed and can start, but for the one it is with, each in
    /// the form that suits it (a chat where the agent has one, else its own screen).
    pub(super) fn hand_off_targets(&self, from: Option<Product>) -> Vec<Target> {
        let mut out: Vec<Target> = Vec::new();
        for agent in agents::available(&self.candidates, &self.found) {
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

    /// What the agent in a pane is, and where: none for a pane with no agent in it.
    pub(super) fn source_of_pane(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Source> {
        let switch = self.switch_of(id, cx)?;
        let name = self
            .tabs
            .iter()
            .find(|tab| tab.focused == id)
            .and_then(|tab| tab.name.clone())
            .unwrap_or_else(|| switch.product.name().to_string());
        Some(Source { product: switch.product, session: switch.session, cwd: switch.cwd, name, pane: Some(id) })
    }

    /// How the agent in a pane forks its session, when it does: what a chat knows is what its agent said it can do.
    fn pane_fork_route(&self, id: PaneId, source: &Source, cx: &gpui_kit::App) -> Option<Route> {
        let session = source.session.as_deref()?;
        let chat = self.panes.get(&id)?.terminal.read(cx).chat().map(|log| Capabilities { fork: log.can_fork });
        handoff::fork_route(source.product, chat, session)
    }

    /// The lines that a menu of a pane has for carrying its session on: a fork where the agent has a way, and a hand-off to each of
    /// the other agents that can be started. Nothing for a pane that has no agent in it.
    pub(super) fn carry_lines(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<(String, String, Carry)> {
        let Some(source) = self.source_of_pane(id, cx) else { return Vec::new() };
        let mut lines = Vec::new();
        if self.pane_fork_route(id, &source, cx).is_some() {
            lines.push(("Fork this session".to_string(), "fork".to_string(), Carry::Fork));
        }
        lines.extend(self.hand_off_lines(source.product));
        lines
    }

    /// The same for the row of a session that is over: its agent's own ways to fork, which need no conversation to ask, and a hand-off
    /// where the file that holds it is on this computer to be read.
    pub(super) fn row_carry_lines(&self, product: Product, id: &str, readable: bool) -> Vec<(String, String, Carry)> {
        let mut lines = Vec::new();
        if handoff::fork_route(product, None, id).is_some() {
            lines.push(("Fork".to_string(), "fork".to_string(), Carry::Fork));
        }
        if readable && self.machine.is_none() {
            lines.extend(self.hand_off_lines(product));
        }
        lines
    }

    fn hand_off_lines(&self, from: Product) -> Vec<(String, String, Carry)> {
        self.hand_off_targets(Some(from))
            .into_iter()
            .map(|target| {
                let key = format!("handoff-{}", probe::slug(&target.label, || "agent".into()));
                (format!("Hand off to {}", target.label), key, Carry::HandOff(target.product))
            })
            .collect()
    }

    /// Does what a line of a menu of a pane that carries its session on says, and closes the menu.
    pub(super) fn carry_do(&mut self, what: Carry, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.close_pane_menu(window, cx);
        match what {
            Carry::Fork => self.fork_pane(id, window, cx),
            Carry::HandOff(to) => self.hand_off_pane(id, to, window, cx),
        }
    }

    // ---- fork ----------------------------------------------------------------------------------------------------------------

    /// The agent in a pane goes on in a session of its own that begins as a copy of this one: a tab beside it, in the same folder.
    /// The protocol has no way to say from which message, so it is from the end, and the button says so.
    pub(super) fn fork_pane(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self.source_of_pane(id, cx) else { return };
        let Some(route) = self.pane_fork_route(id, &source, cx) else {
            self.say(id, format!("{} cannot fork this session", source.product.name()), true, cx);
            return;
        };
        self.fork_from(source, route, window, cx);
    }

    /// The same for a session that is over, from its row in the list.
    pub(super) fn fork_row(&mut self, past: &sessions::Past, window: &mut Window, cx: &mut Context<Self>) {
        let Some(route) = handoff::fork_route(past.product, None, &past.id) else {
            cx.emit(WorkspaceEvent::Tell(format!("{} cannot fork a session that is over", past.product.name())));
            return;
        };
        let source = Source { product: past.product, session: Some(past.id.clone()), cwd: Some(past.cwd.clone()), name: past.title.clone(), pane: None };
        self.fork_from(source, route, window, cx);
    }

    fn fork_from(&mut self, source: Source, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        let Some(command) = source.session.as_deref().and_then(|id| route.command(source.product, id)) else { return };
        if !self.folder_is_there(source.cwd.as_deref(), cx) {
            return;
        }
        // The new tab is not the session it was made from: it is not marked as gone back to it (`pane_resumes`), and the agent says
        // which session it is in once it has made it.
        self.open_tab(source.cwd.clone(), Some(format!("{command}\r")), window, cx);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.name = Some(handoff::forked_name(&source.name));
        }
        let how = if route.is_chat() { "a chat" } else { "its own screen" };
        cx.emit(WorkspaceEvent::Tell(format!("Forked {} into a new tab, in {how}: from the end of the session", source.product.name())));
    }

    // ---- hand-off ------------------------------------------------------------------------------------------------------------

    /// The session of the agent in a pane is handed to another agent: a brief of it is made, and a new tab starts the other agent
    /// with the brief as its first message. A conversation knows what was said in it; an agent's own screen is read from the file
    /// it keeps the session in, where the list of sessions has it.
    pub(super) fn hand_off_pane(&mut self, id: PaneId, to: Product, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self.source_of_pane(id, cx) else { return };
        let Some(target) = self.hand_off_targets(Some(source.product)).into_iter().find(|target| target.product == to) else {
            self.say(id, format!("{} cannot be started here", to.name()), true, cx);
            return;
        };
        let folder = source.cwd.clone().unwrap_or_default();
        let origin = |session: Option<String>| Origin {
            product: source.product.name().to_string(),
            session,
            folder: folder.to_string_lossy().into_owned(),
            branch: handoff::branch_of(&folder),
        };
        let from_chat = self.panes.get(&id).and_then(|pane| {
            let log = pane.terminal.read(cx).chat()?;
            let view = handoff::View { origin: origin(log.session.clone()), items: &log.items, changed: &[] };
            Some(Brief::from(&view))
        });
        match from_chat {
            Some(brief) if brief.asks == 0 && brief.last.is_empty() => {
                self.say(id, "Nothing was said in this session yet: there is nothing to hand off".to_string(), true, cx);
            }
            Some(brief) => self.hand_off_now(source, brief, target, window, cx),
            None => match source.session.clone().and_then(|session| self.listed_session(source.product, &session)) {
                Some(past) => self.hand_off_file(source, past, target, window, cx),
                None => self.say(id, "This session is not in the list of sessions yet, so there is nothing to read: say something to it first".to_string(), true, cx),
            },
        }
    }

    /// The same for a session that is over, from its row in the list: its file is read out of the way of the window.
    pub(super) fn hand_off_row(&mut self, past: &sessions::Past, to: Product, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.hand_off_targets(Some(past.product)).into_iter().find(|target| target.product == to) else {
            cx.emit(WorkspaceEvent::Tell(format!("{} cannot be started here", to.name())));
            return;
        };
        let source = Source { product: past.product, session: Some(past.id.clone()), cwd: Some(past.cwd.clone()), name: past.title.clone(), pane: None };
        self.hand_off_file(source, past.clone(), target, window, cx);
    }

    fn hand_off_file(&mut self, source: Source, past: sessions::Past, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = past.file.clone().filter(|_| self.machine.is_none()) else {
            cx.emit(WorkspaceEvent::Tell("The file of that session is not on this computer: it cannot be read for a brief".to_string()));
            return;
        };
        let origin = Origin {
            product: past.product.name().to_string(),
            session: Some(past.id.clone()),
            folder: past.cwd.to_string_lossy().into_owned(),
            branch: handoff::branch_of(&past.cwd),
        };
        let product = past.product;
        cx.spawn_in(window, async move |this, cx| {
            let brief = cx.background_executor().spawn(async move { handoff::read_file(product, &file, origin, &[]) }).await;
            let _ = this.update_in(cx, |this, window, cx| match brief {
                Some(brief) => this.hand_off_now(source, brief, target, window, cx),
                None => cx.emit(WorkspaceEvent::Tell("That session could not be read: nothing was handed off".to_string())),
            });
        })
        .detach();
    }

    /// The brief is there: it is kept in a file, a new tab starts the other agent in the same folder, and the first message tells it
    /// where the brief is (or has the brief in it, where the other agent is on another computer than the brief). A chat is told when
    /// it is up; an agent's own screen takes it as the first message it starts with, so that nothing is typed into a screen that has
    /// no prompt yet. The session it came from is left as it was, with a line.
    fn hand_off_now(&mut self, source: Source, brief: Brief, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        if !self.folder_is_there(source.cwd.as_deref(), cx) {
            return;
        }
        let markdown = brief.to_markdown(handoff::DEFAULT_LIMIT);
        let from = source.product.name();
        let folder = source.cwd.as_deref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        // The file is on this computer; where the tab is on another one, what the other agent reads is the brief itself.
        let saved = if self.machine.is_none() {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0);
            handoff::save(&crate::config::data_dir().join("handoffs"), from, &target.label, &markdown, now).ok()
        } else {
            None
        };
        let prompt = match &saved {
            Some(path) => handoff::first_prompt(from, &folder, Where::File(path)),
            None => handoff::first_prompt(from, &folder, Where::Inline(&markdown)),
        };
        let line = if target.chat { target.command.clone() } else { handoff::terminal_with_prompt(target.product, &target.command, &prompt) };
        self.open_tab(source.cwd.clone(), Some(format!("{line}\r")), window, cx);
        let pane = self.tabs.get(self.active).map(|tab| tab.focused);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.name = Some(format!("{} \u{2190} {from}", target.label));
        }
        if let (true, Some(pane)) = (target.chat, pane) {
            self.say_when_up(pane, prompt, window, cx);
        }
        // The original keeps its conversation as it was: a line says where the work went.
        let words = format!("Handed off to {}", target.label);
        let note = source.pane.and_then(|pane| self.panes.get(&pane)).map(|pane| pane.terminal.clone()).filter(|terminal| terminal.read(cx).chat().is_some());
        match note {
            Some(terminal) => {
                // A chat that cannot be told now (its link is down, or it is signing in) gets the line in the window's own words instead.
                if !terminal.read(cx).send_chat(&chat::Input::Note { text: words.clone() }) {
                    cx.emit(WorkspaceEvent::Tell(words));
                }
            }
            None => cx.emit(WorkspaceEvent::Tell(words)),
        }
        cx.notify();
    }

    /// Says `text` to the conversation in `pane` as soon as the agent there is up, which is waited for a minute and a half at most:
    /// a message said before it is ready would be lost, and the first prompt of a hand-off is not to be.
    fn say_when_up(&mut self, pane: PaneId, text: String, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let began = Instant::now();
            while began.elapsed() < UP_WITHIN {
                let said = this.update_in(cx, |this, _, cx| {
                    let terminal = this.panes.get(&pane)?.terminal.clone();
                    let terminal = terminal.read(cx);
                    match terminal.chat() {
                        Some(log) if log.over => Some(false),
                        Some(log) if log.ready => {
                            terminal.send_chat(&chat::Input::Say { text: text.clone(), files: Vec::new() });
                            Some(true)
                        }
                        _ => None,
                    }
                });
                match said {
                    Ok(Some(_)) => return,
                    Ok(None) => cx.background_executor().timer(Duration::from_millis(200)).await,
                    Err(_) => return,
                }
            }
        })
        .detach();
    }

    /// Whether the folder that a session was in is there to start another agent in: said where it is not. A folder on another
    /// computer is for its shell to say, in the tab that goes to it.
    fn folder_is_there(&mut self, cwd: Option<&Path>, cx: &mut Context<Self>) -> bool {
        if self.machine.is_some() {
            return self.far.is_some();
        }
        match cwd {
            Some(dir) if !dir.is_dir() => {
                let shown = projects::shown(dir, crate::procinfo::home().as_deref());
                cx.emit(WorkspaceEvent::Tell(format!("{shown} is not there any more.")));
                false
            }
            _ => true,
        }
    }

    /// The menu of a pane with only the lines that carry its session on, in the middle of the window: what the palette's "Hand Off
    /// This Session" opens.
    pub(super) fn open_carry_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        if self.carry_lines(id, cx).is_empty() {
            self.say(id, "No agent session here to fork or hand off".to_string(), true, cx);
            return;
        }
        let size = crate::scale::viewport(window);
        let at = gpui_kit::point(gpui_kit::px(f32::from(size.width) / 2.0 - 130.0), gpui_kit::px(f32::from(size.height) * 0.28));
        self.open_pane_menu_of(id, at, true, window, cx);
    }
}
