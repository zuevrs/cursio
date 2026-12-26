//! What the window tells window control, and its one start: which Threads have an agent running here, in which pane and whether a person began each, and which of them is in front of the person.
//!
//! Window control (`screen::attended_host::station`) opens nothing by itself: the person's Go in the Thread that is in front is what opens it, for that Thread alone, and the station checks
//! that Go against what is told here. This file only tells, once a frame, and never lends: a Thread that has no agent with a card is not told as one, a Thread that is not told to be a person's
//! (`Began`) is refused the Go, and a window that is not the one in use does not change which Thread is in front (the person is in the window that is lent, and that is no reason to let the lease go).
//! Where the Thread's agent, pane or beginning changed since the frame before, the station ends what was lent to it.

use super::*;
use crate::screen::{attended, attended_ui};
use crate::screen::attended_host::station::{self, Station, ThreadFacts};

/// How the pane of a Thread began, as far as the window can tell. Window control is for a Thread that a person began and for no other: where the window cannot tell, it is not a person's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Began {
    /// Nothing the window knows says that a program or an Automation began it.
    Person,
    /// Another pane's program began it: an agent's helper, or the Thread of work that a Thread handed out.
    Child,
    /// An Automation's run made it, or the name it was given is the name of a run's pane and the history does not have the run (yet).
    Automation,
    /// The window cannot say who began it: it is not a pane of this Mac that this window has.
    Unknown,
}

/// Whether a name that a program gave a pane has the shape of the name that the scheduler gives the pane of a run: the schedule, the number of the run and the seat (`nightly-7/run`).
pub(super) fn names_a_run(name: &str) -> bool {
    let Some((head, seat)) = name.rsplit_once('/') else { return false };
    let Some((schedule, number)) = head.rsplit_once('-') else { return false };
    !seat.is_empty() && !schedule.is_empty() && !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
}

impl Workspace {
    /// Asked once for each frame. What is told again as it is costs a comparison in the station.
    pub(super) fn tell_window_control(&self, window: &Window, cx: &gpui_kit::App) {
        let Some(station) = station::the_app() else { return };
        self.tell_station(&station, notify::window_active(window), cx);
    }

    /// What this window says to `station`: its Threads with the agent and the pane of each and whether a person began it, and, while this window is the one in use (`active`), the Thread in front.
    pub(super) fn tell_station(&self, station: &Station, active: bool, cx: &gpui_kit::App) {
        self.runs.keep_made_among(|id| self.panes.contains_key(&id));
        // The entity can survive an agent switch. Check the recipient even before
        // the first grant, when the station has no running task to revoke.
        let owner = attended_ui::with(|ui| ui.owner().map(str::to_owned));
        for (&id, pane) in &self.panes {
            // Every pane is looked at, a Thread that is not ready yet too: its program may name it otherwise before it is, and what is seen of a run's pane stays seen.
            let began = self.began(id);
            let Some(chat) = pane.chat.as_ref() else { continue };
            let name = attended::thread_name(chat.entity_id().as_u64());
            let agent = chat.read(cx).attended_agent(cx);
            if owner.as_deref() == Some(name.as_str()) {
                let recipient = agent.and_then(crate::vendors::by_key).map(|id| id.spec().display_name);
                if let Some(stop) = attended_ui::with(|ui| ui.check_recipient(&name, recipient)) {
                    attended_ui::send(stop);
                }
            }
            match agent {
                // The window says of the agent what the program of its pane told it (`ChatLog::said_now`): whether it takes a picture, and a word in the middle of a turn. The answer itself stays in that program.
                Some(agent) => station.thread_began(
                    &name,
                    ThreadFacts {
                        agent: agent.to_string(),
                        initialize: chat.read(cx).attended_initialize(cx),
                        a_person_is_at_it: began == Began::Person,
                        pane: Some(id),
                    },
                ),
                None => station.thread_ended(&name),
            }
        }
        if active {
            station.select(self.focused_thread_name().as_deref());
        }
    }

    /// How the pane `id` began. Only a pane that nothing says another program or an Automation began is a person's: a pane that has a parent or is a task's Thread is a child, one that a run
    /// made (by the history of the runs, by the name that only a run's pane has, or because it was seen to be one) is an Automation's, and a pane that this window cannot judge, a Computer's
    /// or one it has not, is unknown.
    pub(super) fn began(&self, id: PaneId) -> Began {
        let Some(pane) = self.panes.get(&id) else { return Began::Unknown };
        // The parents and the runs that this window reads are those of this Mac: what it holds of another Computer's panes says nothing of how they began.
        if self.machine.is_some() {
            return Began::Unknown;
        }
        if self.session.parent_pane(id).is_some() || self.is_a_task_thread(id) {
            return Began::Child;
        }
        if pane.own_name.as_deref().is_some_and(names_a_run) || self.automation_of_pane(id).is_some() {
            self.runs.note_made(id);
        }
        if self.runs.was_made(id) {
            return Began::Automation;
        }
        Began::Person
    }

    /// The Thread that the person has in front of them in this window: the one that has the keyboard in the tab that is shown, while this window is the Computer that is shown and no Board lies
    /// over the tabs. None where the keyboard is in no Thread, and so none of them is the one to go on.
    pub(crate) fn focused_thread_name(&self) -> Option<String> {
        if !self.in_front || self.overview.is_some() {
            return None;
        }
        let tab = self.tabs.get(self.active)?;
        let chat = self.panes.get(&tab.focused).filter(|pane| pane.shows_chat())?.chat.as_ref()?;
        Some(attended::thread_name(chat.entity_id().as_u64()))
    }
}

/// Window control's one start, at the start of the app: the station, the door at which the tool's calls are answered, and the strip joined to both. Nothing here lends a window: that is the
/// person's Go, in a Thread, and the app begins with everything closed. The strip is joined only where the door stands, so that a Go that nothing could answer is not offered.
#[cfg(target_os = "macos")]
pub(crate) fn start(session: &Session) {
    use crate::screen::attended_host::relay::{Panes, Relay};
    use crate::screen::attended_host::relay_system;
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let Some(station) = station::start() else { return };
        // The microphone on the strip asks the Thread's own dictation for a talk, and the window answers where its voice is (`shell/strip_voice.rs`).
        station.join_talks(std::sync::Arc::new(crate::shell::strip_voice::Port));
        let shells = session.clone();
        let seats = Panes::new(station.clone(), std::sync::Arc::new(move |pane| shells.shell_pid(pane)));
        let relay = Relay::new(station.clone(), std::sync::Arc::new(relay_system::System), std::sync::Arc::new(seats));
        if relay_system::start(relay, &relay_system::socket_path()).is_ok() {
            station.plug();
        }
    });
}

/// Window control's one start on a PC: the station and nothing more. A PC has no door yet at which the tool's calls of a Thread's panes are answered (the Mac's is a private socket of a Unix,
/// `relay_system`), so the strip is not joined to the station here, no screen button is offered that a Go could not be answered for, and nothing is lent. The station itself is made only where
/// window control is offered on a PC (`attended_win::OFFERED`), which it is not yet: the app begins as it did, with nothing of it running.
#[cfg(windows)]
pub(crate) fn start(_session: &Session) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        station::start();
    });
}
