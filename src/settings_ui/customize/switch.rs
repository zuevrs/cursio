//! A switch for each server of an agent's own list, on the line of the agent in the open row of the Servers pill (and at the end of the closed row of a server that only one agent has). It
//! writes the flag that THAT agent's file has for the server (`library_mcp::switch_server`: `enabled` for OpenCode and Codex, `disabled` for Antigravity and Droid, `enabled` and the list of
//! the servers it leaves off for Grok), by the library's own writer: the first change keeps the file beside itself, the file is replaced whole or not at all, and nothing else in it changes.
//! An agent that keeps no such flag in its file has no switch (its own screen is the door beside the line, `Manage with /mcp`); a server whose agent has one and that cannot be switched from
//! here says why in the switch's place: its list is YAML, its file has comments that writing it again would lose, or it is in the project's own file.
//!
//! `Open file` stays a read: nothing else of an agent's file is written from this page.

use super::*;
use crate::library_mcp::{NoSwitch, ServerSwitch};
use std::path::{Path, PathBuf};

/// What a server that has no switch says in its place, and the sentence that is its tip.
fn no_switch_words(why: NoSwitch) -> (&'static str, &'static str) {
    match why {
        NoSwitch::Yaml => (tr!("No switch: YAML"), tr!("Its servers are in a YAML file, which Cursio does not write. Turn a server off in the file")),
        NoSwitch::Comments => (
            tr!("No switch: comments"),
            tr!("Its file has comments in it, which writing the file again would lose. Turn a server off in the file"),
        ),
        NoSwitch::Project => (tr!("No switch: project file"), tr!("This server is in the project's own file, which belongs to the project. Turn it off there")),
    }
}

impl SettingsView {
    /// The switch of `name` on the line of `agent`, or the words that say why there is none; nothing where the agent has no flag in its file. `id` is the line's own name, and the switch's is `ID-switch`.
    pub(super) fn customize_server_switch(&self, agent: VendorId, name: &str, switch: ServerSwitch, file: Option<&Path>, id: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let who = agent.spec().display_name;
        match switch {
            ServerSwitch::None => None,
            ServerSwitch::On | ServerSwitch::Off => {
                let on = switch == ServerSwitch::On;
                let id = format!("{id}-switch");
                let (server, file) = (name.to_string(), file?.to_path_buf());
                let mut flip = self
                    .switched(
                        SharedString::from(id.clone()).into(),
                        id,
                        on,
                        move |this: &mut Self, now: bool, cx: &mut Context<Self>| this.customize_switch_server(agent, file.clone(), server.clone(), now, cx),
                        cx,
                    )
                    .el;
                // The title says no state: a tip that stays up while the pointer rests on the switch would still say the one before the press.
                let title = tr_f!("Switch {name} on or off for {agent}", name = name, agent = who);
                flip.interactivity().tooltip(widgets::tip_with(title, tr_f!("{agent} reads its servers when it starts, so this counts from its next session", agent = who), theme));
                Some(flip.into_any_element())
            }
            ServerSwitch::Cannot(why) => {
                let (words, tip) = no_switch_words(why);
                let id = format!("{id}-no-switch");
                let mut said = div().id(SharedString::from(id.clone())).flex_none().text_size(px(12.0)).text_color(theme.text_faint).child(words);
                said.interactivity().tooltip(widgets::tip_with(words.to_string(), tip.to_string(), theme));
                Some(named(said, move || id).into_any_element())
            }
        }
    }

    /// The switch of a row that is one agent's own server and nobody else's, for the end of the row when it is closed: the same switch as the line of that agent has, drawn where a person scanning the list
    /// finds it. A row of several agents' servers, a row of the library's and a server with no switch have none (the line of each agent has its own).
    pub(super) fn customize_row_switch(&self, row: &Thing<'_>, id: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        if row.kind != Sort::Servers {
            return None;
        }
        let mut agents = row.entries.iter().filter(|entry| entry.agent.is_some());
        let (first, more) = (agents.next()?, agents.next());
        if more.is_some() {
            return None;
        }
        first.switch.state()?;
        self.customize_server_switch(first.agent?, &row.name, first.switch, first.file.as_deref(), id, cx)
    }

    /// A press on a switch: the flag is written off the window's thread, and the list is read again when it is done. A write that cannot be made says why at the top of the page, in the card
    /// of the library's changes, as the library's own do; one that is made says nothing.
    pub(super) fn customize_switch_server(&mut self, agent: VendorId, file: PathBuf, name: String, on: bool, cx: &mut Context<Self>) {
        let world = self.customize_world();
        self.library.say(Vec::new());
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    let card = agent.spec();
                    crate::library_mcp::switch_server(&world.library, card, &file, &name, on).map_err(|why| format!("{}: {why}", card.display_name))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(why) = done {
                    this.library.say(vec![(why, true)]);
                }
                this.customize_changed();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
