//! What the window tells window control, and its one start: which Threads have an agent running here and in which pane, and which of them is in front of the person.
//!
//! Window control (`screen::attended_host::station`) opens nothing by itself: the person's Go in the Thread that is in front is what opens it, for that Thread alone, and the station checks
//! that Go against what is told here. This file only tells, once a frame, and never lends: a Thread that has no agent with a card is not told as one, a Thread that an agent started is not
//! one a person is at, and a window that is not the one in use does not change which Thread is in front (the person is in the window that is lent, and that is no reason to let the lease go).
//! Where the Thread's agent or pane changed since the frame before, the station ends what was lent to it.

use super::*;
use crate::screen::attended;
use crate::screen::attended_host::station::{self, ThreadFacts};
use serde_json::json;

impl Workspace {
    /// Asked once for each frame. What is told again as it is costs a comparison in the station.
    pub(super) fn tell_window_control(&self, window: &Window, cx: &gpui_kit::App) {
        let Some(station) = station::the_app() else { return };
        for (&id, pane) in &self.panes {
            let Some(chat) = pane.chat.as_ref() else { continue };
            let name = attended::thread_name(chat.entity_id().as_u64());
            match chat.read(cx).attended_agent(cx) {
                // The window cannot say more of the agent than its card does: what it said at its start stays in the pane's own program.
                Some(agent) => station.thread_began(
                    &name,
                    ThreadFacts { agent: agent.to_string(), initialize: json!({}), a_person_is_at_it: self.session.parent_pane(id).is_none(), pane: Some(id) },
                ),
                None => station.thread_ended(&name),
            }
        }
        if notify::window_active(window) {
            let front = self.tabs.get(self.active).and_then(|tab| self.panes.get(&tab.focused)).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.as_ref());
            station.select(front.map(|chat| attended::thread_name(chat.entity_id().as_u64())).as_deref());
        }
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
        let shells = session.clone();
        let seats = Panes::new(station.clone(), std::sync::Arc::new(move |pane| shells.shell_pid(pane)));
        let relay = Relay::new(station.clone(), std::sync::Arc::new(relay_system::System), std::sync::Arc::new(seats));
        if relay_system::start(relay, &relay_system::socket_path()).is_ok() {
            station.plug();
        }
    });
}
