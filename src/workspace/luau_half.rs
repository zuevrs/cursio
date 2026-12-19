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
//!
//! A build with no engine for Luau (the `luau` feature off: the window that the Windows check makes on a Mac, `release/windows/README.md`) has the same file with the half left out. It starts nothing:
//! the server of such a build lists a plugin of code as `Failed`, so `overlaid` has nothing to lay over it, and the three calls that the window makes of the half do nothing.

use super::*;
#[cfg(feature = "luau")]
use crate::luau_window::{Answer, Half, Order, Said, Wanted};
#[cfg(feature = "luau")]
use crate::plugin_host::EngineEffect;
use crate::plugin_proto::{PluginKind, PluginStatus, PluginSummary};
#[cfg(feature = "luau")]
use futures::channel::mpsc::{UnboundedSender, unbounded};
use std::collections::BTreeMap;

/// What the window keeps of its half.
#[derive(Default)]
pub(crate) struct LuauHalf {
    /// The thread that runs the code, made when something of this computer's that is Luau code is on, and kept after, so that what it ran is stopped when the plugin is turned off.
    #[cfg(feature = "luau")]
    half: Option<Half>,
    /// Where the thread's words are put, and the task that hands them to the window.
    #[cfg(feature = "luau")]
    wake: Option<UnboundedSender<Said>>,
    #[cfg(feature = "luau")]
    _hears: Option<Task<()>>,
    /// Where the Thread's asks for the trees of messages go: the thread's orders, which are here once the half is (`message_book`).
    #[cfg(feature = "luau")]
    orders: std::rc::Rc<std::cell::RefCell<Option<std::sync::mpsc::Sender<Order>>>>,
    /// How each plugin that is on stands, as the half last said.
    pub(super) standing: BTreeMap<String, PluginStatus>,
    /// The list as the server last said it, before `standing` is laid over it.
    #[cfg(feature = "luau")]
    told: Vec<PluginSummary>,
    /// Where a test says this computer's folders are and which Cursio this is: the real ones come from the configuration and the build.
    #[cfg(all(test, feature = "luau"))]
    pub(super) here: Option<Wanted>,
}

impl LuauHalf {
    /// Keeps the list the server said, and whether it is another than the one kept before.
    #[cfg(feature = "luau")]
    pub(super) fn hear(&mut self, list: &[PluginSummary]) -> bool {
        let changed = self.told != list;
        if changed {
            self.told = list.to_vec();
        }
        changed
    }

    /// With no engine there is no half to tell the list to, so nothing is kept and a list is never another to follow.
    #[cfg(not(feature = "luau"))]
    pub(super) fn hear(&mut self, _list: &[PluginSummary]) -> bool {
        false
    }

    /// Whether a half is running: what a test reads.
    #[cfg(all(test, feature = "luau"))]
    pub(super) fn runs(&self) -> bool {
        self.half.is_some()
    }

    /// Keeps `half` as the window's own, so that a test sees what the window asks of the plugins and answers by hand (`Half::unserved`).
    #[cfg(all(test, feature = "luau"))]
    pub(super) fn keep(&mut self, half: Half) {
        self.half = Some(half);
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

#[cfg(feature = "luau")]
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
        // The Thread asks for the tree of a message through the half of the window that came last, and each ask has a little while: what is not drawn by then stays what Cursio draws. A window whose half
        // is not there, or has stopped, does not take the ask, and the one before it is asked. When this window is closed what was asked through its half is never answered: the book takes it back.
        let (orders, weak, asyncly, number) = (self.plugin_state.luau.orders.clone(), cx.entity().downgrade(), cx.to_async(), cx.entity_id().as_u64());
        crate::chat_ui::message_book::install(
            number,
            std::rc::Rc::new(move |ask| {
                let Some(orders) = orders.borrow().as_ref().cloned() else { return false };
                let ticket = ask.id;
                let by = std::time::Instant::now() + crate::plugin_message::book::WAIT;
                if orders.send(Order::Render { plugin: ask.plugin.clone(), ticket, subject: ask.subject.clone(), blocks: ask.blocks, by }).is_err() {
                    return false;
                }
                let weak = weak.clone();
                asyncly
                    .spawn(async move |cx| {
                        cx.background_executor().timer(crate::plugin_message::book::WAIT).await;
                        weak.update(cx, |this, cx| this.plugin_message_due(ticket, cx)).ok();
                    })
                    .detach();
                true
            }),
        );
        cx.on_release(move |_, cx| {
            let moved = crate::chat_ui::message_book::leave(number);
            crate::chat_ui::message_book::send(moved.asks);
            crate::chat_ui::message_book::remeasure(moved.watchers, cx);
        })
        .detach();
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
            let half = Half::start(move |said| {
                let _ = wake.unbounded_send(said);
            });
            *luau.orders.borrow_mut() = Some(half.sender());
            luau.half = Some(half);
        }
        if let Some(half) = &luau.half {
            half.send(Order::Sync(wanted));
            // Who draws the messages of Threads is the half's to work out, from what runs and from the switches that this computer's file has.
            half.send(Order::Messages(crate::plugin_message::choice::chosen(&self.config)));
        }
    }

    /// A command of plugin `plugin` is run by the half when the plugin is code that runs here; nothing is sent to the server for it. Whether it was taken.
    pub(super) fn luau_command(&mut self, plugin: &str, command: &str, pane: Option<PaneId>) -> bool {
        let code = self.plugins.iter().any(|known| known.id == plugin && known.kind == PluginKind::Luau);
        let Some(half) = self.plugin_state.luau.half.as_ref().filter(|_| code && self.machine.is_none()) else { return false };
        half.send(Order::Command { plugin: plugin.to_string(), command: command.to_string(), pane });
        true
    }

    /// A file viewer of plugin `plugin` is asked to draw a file when the plugin is code that runs in this window: the half calls its function and says what it drew (`Said::Viewed`). Whether it was asked.
    pub(super) fn luau_view(&mut self, plugin: &str, function: &str, ticket: u64, argument: serde_json::Value) -> bool {
        let code = self.plugins.iter().any(|known| known.id == plugin && known.kind == PluginKind::Luau);
        let Some(half) = self.plugin_state.luau.half.as_ref().filter(|_| code && self.machine.is_none()) else { return false };
        half.send(Order::View { plugin: plugin.to_string(), function: function.to_string(), ticket, argument });
        true
    }

    /// A line for the log of plugin `plugin`, from what only the window knows.
    pub(super) fn luau_note(&mut self, plugin: &str, line: String) {
        if let Some(half) = &self.plugin_state.luau.half {
            half.send(Order::Note { plugin: plugin.to_string(), line });
        }
    }

    /// A question of the window to the code of plugin `plugin` (`function` is called with `argument`), answered later as `Said::Answer` with the same `token`: what the window asks of a plugin that gives the list
    /// at the side. Whether it was sent: nothing is for a plugin that is not code that runs here.
    pub(super) fn luau_ask(&mut self, token: u64, plugin: &str, function: &str, argument: serde_json::Value) -> bool {
        let code = self.plugins.iter().any(|known| known.id == plugin && known.kind == PluginKind::Luau);
        let Some(half) = self.plugin_state.luau.half.as_ref().filter(|_| code && self.machine.is_none()) else { return false };
        half.send(Order::Ask { token, plugin: plugin.to_string(), function: function.to_string(), argument });
        true
    }

    /// A line that a plugin added to a menu of words is run when the plugin is code that runs in this window: the half calls its function with the words that were chosen and says what it answered
    /// (`Said::Acted`). Whether it was asked.
    pub(super) fn luau_act(&mut self, plugin: &str, function: &str, ticket: u64, argument: serde_json::Value) -> bool {
        let code = self.plugins.iter().any(|known| known.id == plugin && known.kind == PluginKind::Luau);
        let Some(half) = self.plugin_state.luau.half.as_ref().filter(|_| code && self.machine.is_none()) else { return false };
        half.send(Order::Act { plugin: plugin.to_string(), function: function.to_string(), ticket, argument });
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
            Said::Viewed { plugin, ticket, drawn } => self.preview_viewer_answer(&plugin, ticket, drawn, window, cx),
            Said::Messages(resolved) => self.plugin_messages_provider(resolved, cx),
            Said::Rendered { ticket, tree } => self.plugin_message_answer(ticket, tree, cx),
            Said::Answer { token, plugin, answer } => self.plugin_list_answered(token, &plugin, answer.map_err(|told| (told.code, told.words)), cx),
            Said::Block { token, answer } => {
                let drawn = match answer {
                    Answer::Drawn(native) => Some(native),
                    Answer::Declined | Answer::Failed(_) => None,
                };
                self.plugin_fence_answer(token, drawn, None, cx);
            }
            Said::Acted { ticket, answer } => self.plugin_act_answer(ticket, answer, cx),
        }
    }

    /// A block of an answer is asked of plugin `plugin`, which draws it in the half. Whether it was taken: it was not when no half runs here (this window shows another Computer, or no code was ever turned on),
    /// and nobody will answer.
    pub(super) fn luau_block(&mut self, token: u64, plugin: &str, lang: &str, source: &str) -> bool {
        let Some(half) = self.plugin_state.luau.half.as_ref().filter(|_| self.machine.is_none()) else { return false };
        half.send(Order::Block { token, plugin: plugin.to_string(), lang: lang.to_string(), source: source.to_string() });
        true
    }
}

/// The same calls in a build with no engine: there is no half to start, to tell or to ask for a command or a list, and a command goes to the server as it does for a program (which lists the plugin failed).
#[cfg(not(feature = "luau"))]
impl Workspace {
    pub(super) fn luau_listen(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    pub(super) fn luau_follow(&mut self) {}

    pub(super) fn luau_command(&mut self, _plugin: &str, _command: &str, _pane: Option<PaneId>) -> bool {
        false
    }

    pub(super) fn luau_view(&mut self, _plugin: &str, _function: &str, _ticket: u64, _argument: serde_json::Value) -> bool {
        false
    }

    pub(super) fn luau_ask(&mut self, _token: u64, _plugin: &str, _function: &str, _argument: serde_json::Value) -> bool {
        false
    }

    pub(super) fn luau_block(&mut self, _token: u64, _plugin: &str, _lang: &str, _source: &str) -> bool {
        false
    }

    pub(super) fn luau_act(&mut self, _plugin: &str, _function: &str, _ticket: u64, _argument: serde_json::Value) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin(id: &str, kind: PluginKind, status: PluginStatus) -> PluginSummary {
        PluginSummary { id: id.into(), kind, status, ..PluginSummary::default() }
    }

    /// The Windows check from a Mac builds the window with `--no-default-features --features gui`, as a Mac has no C++ compiler for the target and Luau is C++. A `luau` that came back into `gui` would
    /// bring the engine's build script back into that check, and the check would stop there with no error of ours to count (`release/windows/README.md`); the builds that take the defaults keep the engine.
    #[test]
    fn the_engine_is_a_default_feature_beside_the_window_and_no_part_of_it() {
        let manifest: toml::Table = toml::from_str(include_str!("../../Cargo.toml")).expect("the manifest reads");
        let listed = |feature: &str| -> Vec<String> {
            let names = manifest["features"][feature].as_array().unwrap_or_else(|| panic!("`{feature}` is a list of features"));
            names.iter().filter_map(|name| name.as_str().map(str::to_string)).collect()
        };
        let defaults = listed("default");
        assert!(defaults.contains(&"gui".to_string()) && defaults.contains(&"luau".to_string()), "the default features are the window and the engine: {defaults:?}");
        assert!(!listed("gui").contains(&"luau".to_string()), "the window's own features have no engine, so that the Windows check can build the window without it");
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
