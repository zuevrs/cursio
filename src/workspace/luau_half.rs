//! The window's own half of the plugins that are Luau code, as the window holds it (b2711).
//!
//! The code of a plugin of kind `luau` runs in the window that the person sits at, from THIS computer's folder and approved on THIS computer (`luau_window`): the server lists such a plugin
//! as running when it is on and approved, and this file is where the window starts the code, hears what it drew, and says how it stands. Three rules stand here.
//!
//! - A window that shows another Computer starts nothing: the code of a foreign machine is neither read nor run here (the owner's word for the plugin that draws in a window, `plugin_remote`).
//! - What the code drew is drawn by the handlers that draw what a program drew (`plugin_place`, `plugin_surface_news`, `plugin_toast`), so a chip, a screen and a message of code are the same
//!   as those of a program, and a screen of code is closed with the plugin.
//! - A plugin whose code failed, or that the half left out, stands `Failed` with the words in the list that the window shows, though the server counts it running: what the server cannot see, the
//!   window says (`overlaid`).

use super::*;
use crate::luau_window::{Half, Order, Said, Wanted};
use crate::plugin_host::EngineEffect;
use crate::plugin_proto::{PluginKind, PluginStatus, PluginSummary};
use futures::channel::mpsc::{UnboundedSender, unbounded};
use std::collections::BTreeMap;

/// What the window keeps of its half.
#[derive(Default)]
pub(crate) struct LuauHalf {
    /// The thread that runs the code, made when something of this computer's that is Luau code is on, and kept after, so that what it ran is stopped when the plugin is turned off.
    half: Option<Half>,
    /// Where the thread's words are put, and the task that hands them to the window.
    wake: Option<UnboundedSender<Said>>,
    _hears: Option<Task<()>>,
    /// How each plugin that is on stands, as the half last said.
    pub(super) standing: BTreeMap<String, PluginStatus>,
    /// The list as the server last said it, before `standing` is laid over it.
    told: Vec<PluginSummary>,
    /// Where a test says this computer's folders are and which Cursio this is: the real ones come from the configuration and the build.
    #[cfg(test)]
    pub(super) here: Option<Wanted>,
}

impl LuauHalf {
    /// Keeps the list the server said, and whether it is another than the one kept before.
    pub(super) fn hear(&mut self, list: &[PluginSummary]) -> bool {
        let changed = self.told != list;
        if changed {
            self.told = list.to_vec();
        }
        changed
    }

    /// Whether a half is running: what a test reads.
    #[cfg(test)]
    pub(super) fn runs(&self) -> bool {
        self.half.is_some()
    }
}

/// The list as the server said it with what the window's half knows laid over it: a plugin of Luau code that the server counts running and that the half does not run has the half's status, which
/// is `Failed` with the words. In a window that shows another Computer (`remote`) none of them runs, whatever the server of that Computer says: the code runs where the window is.
pub(crate) fn overlaid(list: Vec<PluginSummary>, standing: &BTreeMap<String, PluginStatus>, remote: bool) -> Vec<PluginSummary> {
    list.into_iter()
        .map(|mut plugin| {
            if plugin.kind == PluginKind::Luau && plugin.status == PluginStatus::Running {
                if remote {
                    plugin.status = PluginStatus::Failed(tr!("its code runs in the window of the computer it is on, and this window shows another Computer").to_string());
                } else if let Some(status) = standing.get(&plugin.id) {
                    plugin.status = status.clone();
                }
            }
            plugin
        })
        .collect()
}

impl Workspace {
    /// Starts to hear what the half says, for a window of this computer. The words are put on a channel by the thread and read here, as the news of the server is.
    pub(super) fn luau_listen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() || self.plugin_state.luau._hears.is_some() {
            return;
        }
        let (wake, mut said) = unbounded::<Said>();
        self.plugin_state.luau.wake = Some(wake);
        self.plugin_state.luau._hears = Some(cx.spawn_in(window, async move |this, cx| {
            use futures::StreamExt as _;
            while let Some(said) = said.next().await {
                if this.update_in(cx, |this, window, cx| this.luau_said(said, window, cx)).is_err() {
                    break;
                }
            }
        }));
        self.luau_follow();
    }

    /// What this computer wants run: its file and its folders, as they say it now.
    fn luau_wanted(&self) -> Wanted {
        #[cfg(test)]
        if let Some(here) = &self.plugin_state.luau.here {
            return here.clone();
        }
        Wanted::here(&self.config)
    }

    /// The half is told what this computer wants, after the list or the file changed. Nothing is started for a window that shows another Computer, nor before the window listens, nor while
    /// no plugin of Luau code is on; a half that was started is told all the same, so that it stops what it ran.
    pub(super) fn luau_follow(&mut self) {
        if self.machine.is_some() {
            return;
        }
        let wanted = self.luau_wanted();
        let any = !wanted.enabled.is_empty() && self.plugins.iter().any(|plugin| plugin.kind == PluginKind::Luau);
        let luau = &mut self.plugin_state.luau;
        if luau.half.is_none() {
            let Some(wake) = luau.wake.clone().filter(|_| any) else { return };
            luau.half = Some(Half::start(move |said| {
                let _ = wake.unbounded_send(said);
            }));
        }
        if let Some(half) = &luau.half {
            half.send(Order::Sync(wanted));
        }
    }

    /// A command of plugin `plugin` is run by the half when the plugin is code that runs here; nothing is sent to the server for it. Whether it was taken.
    pub(super) fn luau_command(&mut self, plugin: &str, command: &str, pane: Option<PaneId>) -> bool {
        let code = self.plugins.iter().any(|known| known.id == plugin && known.kind == PluginKind::Luau);
        let Some(half) = self.plugin_state.luau.half.as_ref().filter(|_| code && self.machine.is_none()) else { return false };
        half.send(Order::Command { plugin: plugin.to_string(), command: command.to_string(), pane });
        true
    }

    /// What the half said: what the code drew is drawn as what a program drew is, and how the plugins stand is laid over the list.
    fn luau_said(&mut self, said: Said, window: &mut Window, cx: &mut Context<Self>) {
        match said {
            Said::Effects(effects) => {
                for effect in effects {
                    match effect {
                        EngineEffect::PlaceSet { plugin, place, chip } => self.plugin_place(plugin, place, chip, cx),
                        EngineEffect::PanelNews { plugin, panel, news } => self.plugin_surface_news(&plugin, &panel, news, window, cx),
                        EngineEffect::PanelClosed { plugin, panel } => self.plugin_surface_news(&plugin, &panel, crate::tsp::panel::closing(), window, cx),
                        EngineEffect::BroadcastToast { plugin, level, title, sub, action } => self.plugin_toast(&plugin, &level, &title, sub.as_deref(), action, window, cx),
                        _ => {}
                    }
                }
            }
            Said::Standing(standing) => {
                self.plugin_state.luau.standing = standing;
                let list = self.plugin_state.luau.told.clone();
                self.set_plugins(list, cx);
            }
            Said::Problem { message } => self.plugin_problem(&message, window, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin(id: &str, kind: PluginKind, status: PluginStatus) -> PluginSummary {
        PluginSummary { id: id.into(), kind, status, ..PluginSummary::default() }
    }

    #[test]
    fn what_the_half_knows_is_laid_over_a_plugin_of_code_that_the_server_counts_running_and_over_nothing_else() {
        let standing = BTreeMap::from([
            ("code".to_string(), PluginStatus::Failed("it fell".into())),
            ("program".to_string(), PluginStatus::Failed("not the half's".into())),
            ("off".to_string(), PluginStatus::Failed("not the half's either".into())),
        ]);
        let list = vec![
            plugin("code", PluginKind::Luau, PluginStatus::Running),
            plugin("program", PluginKind::Process, PluginStatus::Running),
            plugin("off", PluginKind::Luau, PluginStatus::Off),
            plugin("unheard", PluginKind::Luau, PluginStatus::Running),
        ];
        let laid = overlaid(list, &standing, false);
        assert_eq!(laid[0].status, PluginStatus::Failed("it fell".into()), "the server cannot see that the code fell");
        assert_eq!(laid[1].status, PluginStatus::Running, "a program is the server's");
        assert_eq!(laid[2].status, PluginStatus::Off, "a plugin that is off is off, whatever the half last said");
        assert_eq!(laid[3].status, PluginStatus::Running, "the half has not said anything of it yet");
    }

    #[test]
    fn in_a_window_that_shows_another_computer_no_plugin_of_code_stands_running() {
        let list = vec![plugin("code", PluginKind::Luau, PluginStatus::Running), plugin("program", PluginKind::Process, PluginStatus::Running), plugin("off", PluginKind::Luau, PluginStatus::Off)];
        let laid = overlaid(list, &BTreeMap::new(), true);
        assert!(matches!(&laid[0].status, PluginStatus::Failed(why) if why.contains("this window shows another Computer")), "{:?}", laid[0].status);
        assert_eq!(laid[1].status, PluginStatus::Running);
        assert_eq!(laid[2].status, PluginStatus::Off);
    }
}
