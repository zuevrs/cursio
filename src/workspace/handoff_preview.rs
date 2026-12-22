//! The window's half of what another agent would receive (`chat_ui::handoff_preview` is the card). A switch of agent makes its payload in one place (`handoff::payload::prepare`, asked
//! from `continue_in_place`), and the card and the switch both go through it: a press with Shift held makes the payload and shows it and writes nothing, and `Switch to ...` on the card makes
//! it again, holds it against what the person saw (its fingerprint, which covers the words, the way the agent is begun, what was pinned or left out, the folder, the account, the permission,
//! the session and the line that starts the agent) and goes on only if it is the same. If it is not, nothing is switched and the card stands again with what it is now.

use super::agent_switch::is_at_work;
use super::*;
use crate::catalogue;
use crate::chat_ui::handoff_preview::{PreviewAsk, Switch};
use crate::chat_ui::handoff_request::Request;
use crate::handoff::payload::{Choices, Payload};
use crate::sessions::Product;

/// What a switch of agent does with the payload that it made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Then {
    /// Goes on with it: the files that the new agent reads are written, and the pane is given the agent.
    Switch,
    /// Shows it on the card over the field. Nothing is written, no model is asked and the agent of the pane stays.
    Show,
}

impl Workspace {
    /// A press on the card of what an agent would receive, or on its row with Shift held (`ChatEvent::HandoffPreview`): the same door that a plain choice of the agent goes through, with what it
    /// does at the end told (`Then`), so that every refusal of that door (an agent that is at work, one that cannot be started, a Thread that is a Manager's) is said as it always was.
    pub(super) fn handoff_preview_ask(&mut self, pane: PaneId, switch: Switch, ask: PreviewAsk, window: &mut Window, cx: &mut Context<Self>) {
        let chat = self.panes.get(&pane).and_then(|held| held.chat.clone());
        let look = ask == PreviewAsk::Open;
        if look && let Some(chat) = &chat {
            // A card that is asked for anew begins with nothing pinned and nothing left out. A card that stands and is pointed at another agent or model is the same request, so what was pinned or left out of it,
            // the parts and the notes, stays so. That is held here and taken where the ask for the card begins (`continue_in_place`): a look that the door refuses (the agent that the Thread is with already,
            // one that is at work) is no ask, and what was chosen on the card that stands is as it was.
            chat.update(cx, |chat, _| chat.handoff_look_begins());
        }
        let then = if matches!(ask, PreviewAsk::Go(_)) { Then::Switch } else { Then::Show };
        self.pick_agent_then(pane, &switch.id, switch.model.as_deref(), switch.from_tabs, false, then, window, cx);
        if look && let Some(chat) = &chat {
            chat.update(cx, |chat, _| chat.handoff_look_over());
        }
        if then == Then::Switch
            && let Some(chat) = chat
        {
            // A switch that the door refused (it was said in the Thread) leaves nothing approved behind for a later one.
            chat.update(cx, |chat, _| chat.drop_unused_handoff_approval());
        }
    }

    /// The payload was made for a card: it stands over the field of the Thread in `pane`, or says that nothing goes along (`payload` is none then). `request` is the ask that it answers.
    /// It is shown only if it is still wanted: not where the card was put away while the payload was made, not where the person asked for another card since (the answers of two asks come back in either order,
    /// and the older one that comes last is for what is no longer asked), and not where a turn began meanwhile.
    pub(super) fn handoff_preview_ready(&mut self, pane: PaneId, request: Request, switch: Switch, payload: Option<Payload>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.panes.get(&pane) else { return };
        let busy = held.terminal.read(cx).chat().is_some_and(is_at_work);
        let Some(chat) = held.chat.clone() else { return };
        if chat.update(cx, |chat, _| chat.handoff_answer_wanted(request)) && !busy {
            chat.update(cx, |chat, cx| chat.show_handoff_preview(switch, payload, None, window, cx));
        }
    }

    /// The switch that the person approved was made again at the moment of the switch and was not the same payload (the Thread, the agent, the account, the folder or what was chosen had changed):
    /// nothing was switched or written, and the card stands again with what it is now and a line that says so. That is the answer of the switch's own ask (`request`): where the person asked for another card
    /// since, or the card was put away because a turn began, it is not shown, and what was chosen for it is not taken back over what is chosen now.
    pub(super) fn handoff_preview_changed(&mut self, pane: PaneId, request: Request, switch: Switch, payload: Payload, choices: Choices, window: &mut Window, cx: &mut Context<Self>) {
        let words = tr!("Something changed since you looked, so this is the list as it is now. Look it over, then switch.").to_string();
        if let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) {
            chat.update(cx, |chat, cx| {
                // The switch that was begun is over whatever was asked for since, so that the next may begin.
                chat.end_handoff_switch();
                if chat.handoff_answer_wanted(request) {
                    chat.restore_handoff_choices(choices);
                    chat.show_handoff_preview(switch, Some(payload), Some(words), window, cx);
                }
            });
        }
    }

    /// A switch that was begun ended without replacing the Thread in `pane`: the next one may begin.
    pub(super) fn handoff_switch_over(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        if let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) {
            chat.update(cx, |chat, _| chat.end_handoff_switch());
        }
    }

    /// Where the work that a switch hands over goes on, as the notes that were written down for it are held to it (`handoff::recall`): the Project of the pane (else the folder that the next agent
    /// starts in), the account that the next agent starts with, and the conversation that the pane's Thread says (what tells a Project with more than one assistant of its own whose work this is). A Project
    /// that cannot be told is none, and then only what belongs to no Project is carried: it is never guessed.
    pub(super) fn recall_ask(&self, pane: PaneId, entry: &catalogue::Entry, cwd: Option<&Path>, cx: &gpui_kit::App) -> crate::handoff::recall::Ask {
        let thread = self.panes.get(&pane).and_then(|held| held.terminal.read(cx).session().map(str::to_string));
        self.recall_ask_for(Some(pane), Product::named(&entry.name), cwd, thread)
    }

    /// The same for a hand-off that is made without a card, where the agent that receives the work is known by its product and the Thread that it comes from may be none (a session that is over, from its
    /// row in the list): the folder that the next agent starts in says the Project then, and `thread` is the conversation of the session that the work comes from, where it has one.
    pub(super) fn recall_ask_for(&self, pane: Option<PaneId>, product: Option<Product>, cwd: Option<&Path>, thread: Option<String>) -> crate::handoff::recall::Ask {
        let account = product
            .and_then(|product| crate::accounts::active_env_kept(&crate::accounts::accounts_dir(), product, cwd))
            .and_then(|(_, dir)| dir.file_name().map(|name| name.to_string_lossy().into_owned()))
            .unwrap_or_default();
        let root = pane.and_then(|pane| self.panes.get(&pane)).and_then(|held| held.project.as_ref().map(|found| found.root.clone())).or_else(|| cwd.map(Path::to_path_buf));
        let host = self.machine.clone().unwrap_or_default();
        let project = root.map(|root| {
            let place = if host.is_empty() { crate::os_fs::canonical(&root).unwrap_or(root) } else { root };
            crate::assistants::id::ProjectId::of(&host, &place)
        });
        crate::handoff::recall::Ask { project, account, thread }
    }

    /// What else must be the same between the look at a payload and the switch that is made with it, as lines of words: the agent and the line that starts it, the folder, the account that
    /// the agent would start with (by the name of its profile, never its contents), the settings of the Thread that the new agent is asked to repeat (the permission among them), the session
    /// that the brief is made from and the project the folder is in.
    pub(super) fn switch_context(&self, pane: PaneId, entry: &catalogue::Entry, line: &str, cwd: Option<&Path>, cx: &gpui_kit::App) -> Vec<String> {
        let account = Product::named(&entry.name)
            .and_then(|product| crate::accounts::active_env_kept(&crate::accounts::accounts_dir(), product, cwd))
            .and_then(|(var, dir)| dir.file_name().map(|name| format!("{var}={}", name.to_string_lossy())))
            .unwrap_or_default();
        let (settings, session, project) = self
            .panes
            .get(&pane)
            .map(|held| {
                let project = held.project.as_ref().map(|found| format!("{}|{}", found.root.display(), found.branch.as_deref().unwrap_or_default())).unwrap_or_default();
                let (settings, session) = held
                    .terminal
                    .read(cx)
                    .chat()
                    .map(|log| (log.settings.iter().map(|setting| format!("{}={}", setting.id, setting.current)).collect::<Vec<_>>().join(","), log.session.clone().unwrap_or_default()))
                    .unwrap_or_default();
                (settings, session, project)
            })
            .unwrap_or_default();
        vec![
            format!("agent:{}", entry.id),
            format!("line:{line}"),
            format!("folder:{}", cwd.map(|dir| dir.display().to_string()).unwrap_or_default()),
            format!("account:{account}"),
            format!("settings:{settings}"),
            format!("session:{session}"),
            format!("project:{project}"),
        ]
    }
}
