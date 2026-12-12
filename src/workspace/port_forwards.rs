//! The port forwards of the Computer that the window is on, from the palette: `Close a port forward…` lists the ones that are open and closes the one that is picked, `Close all port forwards`
//! closes them all, and `Keep a port forward…` lists the ones that were made on demand (for an address of the Browser) and writes the one that is picked in the settings, so that it comes back at the
//! next start. What closes, and what a sync does with a forward that was closed, is `forward.rs`; this is the lists and the words.

use super::*;
use crate::forward::{self, Line};

/// The two ports of a forward, as a row of the lists and a notice say them.
fn ports(line: &Line) -> String {
    tr_f!("{local} to {remote}", local = line.local, remote = line.remote)
}

/// How a forward stands, in a word of the window's language.
fn standing(state: &forward::State) -> String {
    match state {
        forward::State::Starting => tr!("starting\u{2026}").to_string(),
        forward::State::Listening => tr!("listening").to_string(),
        forward::State::Lost(_) => tr!("lost, trying again").to_string(),
        forward::State::Failed(_) => tr!("failed").to_string(),
        forward::State::Ended => tr!("ended").to_string(),
    }
}

/// What a row says under its ports: how the forward stands, and whether the settings write it (it comes back at the next start) or it was made on demand.
fn how(line: &Line) -> String {
    let made = if line.by_name { tr!("saved") } else { tr!("automatic") };
    format!("{}, {made}", standing(&line.state))
}

/// What picking a row of `Close a port forward…` does: the forward is closed, and what is said of it.
pub(super) fn closing(machine: &str, local: u16, forwards: &[crate::config::ForwardConfig]) -> String {
    match forward::stop_one(machine, local, forwards) {
        Some(line) if line.by_name => tr_f!("Closed {ports}. It is saved in the settings and comes back at the next start", ports = ports(&line)),
        Some(line) => tr_f!("Closed {ports}", ports = ports(&line)),
        None => tr!("That port forward is gone").to_string(),
    }
}

/// What picking a row of `Keep a port forward…` does: the setting that writes the forward and what is said of it, or what is said when it cannot be written.
pub(super) fn keeping(machine: &str, local: u16, forwards: &[crate::config::ForwardConfig]) -> Result<(Pick, String), String> {
    let Some(line) = forward::to_keep(machine, forwards).into_iter().find(|line| line.local == local) else {
        return Err(tr!("That port forward is gone").to_string());
    };
    // The page of the Computers does not take over a port that another forward has (`add_forward`), and nor does this.
    if let Some(other) = forwards.iter().find(|one| one.local == local) {
        return Err(tr_f!("Port {local} here is forwarded already, for {}.", other.machine, local = local));
    }
    let said = tr_f!("Saved {ports}. It comes back at the next start", ports = ports(&line));
    Ok((Pick::AddForward { machine: machine.to_string(), local, remote: line.remote, label: None }, said))
}

/// What `Close all port forwards` says once it has closed them: that none was open, or how the saved ones will come back.
pub(super) fn closing_all(machine: &str, forwards: &[crate::config::ForwardConfig]) -> String {
    let closed = forward::stop_each(machine, forwards);
    if closed.is_empty() {
        tr!("No port forward is open on this computer").to_string()
    } else if closed.iter().any(|line| line.by_name) {
        tr!("Closed all port forwards. The saved ones come back at the next start").to_string()
    } else {
        tr!("Closed all port forwards").to_string()
    }
}

impl Workspace {
    /// The forwards of the Computer that the window is on, as a list of their own: every one that is open, to close the one that is picked, or with `keep` the ones that were made on demand, to write the
    /// one that is picked in the settings.
    pub(super) fn open_port_forwards(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let Some(machine) = self.machine.clone() else { return };
        let lines = if keep { forward::to_keep(&machine, &self.config.forwards) } else { forward::lines(&machine, &self.config.forwards) };
        let entries: Vec<Entry> = lines.iter().map(|line| Entry::forward(line.local, &ports(line), &how(line), keep)).collect();
        let nothing = if keep { tr!("No automatic port forward is open on this computer") } else { tr!("No port forward is open on this computer") };
        let (nothing, theme) = (nothing.to_string(), self.theme);
        let palette = cx.new(|cx| Palette::forwards(entries, keep, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// A row of the lists was picked: the forward on that port here is closed, or written in the settings. What is said of it is said where the keyboard is.
    pub(super) fn port_forward_picked(&mut self, local: u16, keep: bool, cx: &mut Context<Self>) {
        let Some(machine) = self.machine.clone() else { return };
        let said = if keep {
            match keeping(&machine, local, &self.config.forwards) {
                Ok((pick, said)) => {
                    cx.emit(WorkspaceEvent::Setting(pick));
                    said
                }
                Err(why) => why,
            }
        } else {
            closing(&machine, local, &self.config.forwards)
        };
        self.say_plain_here(said, cx);
    }

    /// `Close all port forwards`: each forward of the Computer that the window is on is closed, and what is said is how the saved ones come back.
    pub(super) fn close_all_port_forwards(&mut self, cx: &mut Context<Self>) {
        let Some(machine) = self.machine.clone() else { return };
        let said = closing_all(&machine, &self.config.forwards);
        self.say_plain_here(said, cx);
    }

    /// Whether the Computer that the window is on has a forward that was made on demand and is not written (`keepable`), or any forward open: what the three commands are listed for.
    pub(super) fn has_port_forwards(&self, keepable: bool) -> bool {
        self.machine.as_deref().is_some_and(|machine| {
            if keepable {
                !forward::to_keep(machine, &self.config.forwards).is_empty()
            } else {
                !forward::lines(machine, &self.config.forwards).is_empty()
            }
        })
    }
}

#[cfg(test)]
mod closing_tests;
