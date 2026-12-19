//! The thread that owns the window's host of Luau plugins (b2711).
//!
//! Starting a VM waits for its code to load (`Vm::start`, up to five seconds for code that hangs), so it is never done on the window's thread. The window gives this thread orders (`Order`):
//! what this computer wants run, and a command that a person pressed. The thread plans (reads the folders), starts and stops through its `Host`, ticks it, and tells the window what the
//! code drew (`Said`) through the function it was started with, which the window turns into a wake-up of its own. The lines for the logs of the plugins are written here, in this
//! computer's data folder, and are not told.
//!
//! The thread ends when the half is dropped (the window is closed, or its Computer is gone): it stops what runs, takes away what it drew, and goes.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use super::blocks::Answer;
use super::host::Host;
use super::plan::{Wanted, plan};
use crate::luau_host::told::Told;
use crate::plugin_host::{ApprovalStore, Budgets, EngineEffect, append_plugin_log};
use crate::plugin_message::choice::{Resolved, resolve};
use crate::plugin_message::tree::{self, Tree};
use crate::plugin_proto::PluginStatus;

/// The longest the thread sleeps with nothing due: a plugin that waits to be started again is looked at about this often even with nothing else to do.
const IDLE: Duration = Duration::from_secs(1);

/// What the window asks of the half.
pub enum Order {
    /// What this computer wants run, as its file and its folders say it now: the half plans again and brings what runs to it.
    Sync(Wanted),
    /// A command of plugin `plugin` was pressed, for pane `pane` when it has one.
    Command { plugin: String, command: String, pane: Option<u32> },
    /// A file viewer of plugin `plugin` is to draw a file: its function `function` is called with `argument`, which holds the file's text and what the person typed (`viewer_grant`). `ticket` is the window's
    /// own number for the asking, given back with the answer so that an answer to an asking that was given up is known.
    View { plugin: String, function: String, ticket: u64, argument: serde_json::Value },
    /// The plugins whose switch for drawing messages is on in this computer's file now: which of them draws is worked out here, from what runs (`Said::Messages`).
    Messages(Vec<String>),
    /// Plugin `plugin` is asked for the tree of a message (`plugin_message::subject`); `ticket` is the book's number for the ask, given back with the answer, and `blocks` is how many blocks the subject lists. An ask that
    /// is not answered by `by`, or whose plugin is not the one that draws when its turn comes, is given up with no answer at all: the window has its own timer for it.
    Render { plugin: String, ticket: u64, subject: serde_json::Value, blocks: usize, by: Instant },
    /// A line for the log of plugin `plugin`, of what the window knows and the thread does not (that the plugin was held down for messages, and why).
    Note { plugin: String, line: String },
    /// A question of the window to plugin `plugin`: its function `function` is called with `argument`, and what it gives back, or why it gave none, is told as `Said::Answer` with this `token`.
    /// The list at the side and the sections of the Board are asked for this way (`plugin_list`).
    Ask { token: u64, plugin: String, function: String, argument: serde_json::Value },
    /// A block of an answer written in `lang` is to be drawn by plugin `plugin`: `source` is the text between its fences and all that the plugin is given. The answer comes back as `Said::Block` with the same `token`.
    Block { token: u64, plugin: String, lang: String, source: String },
    /// A line of plugin `plugin` that acts on words that a person chose (`plugin_action`): its function `function` is called with `argument`, which holds those words and nothing else of the Thread. `ticket`
    /// is the Thread's own number for the asking, given back with the answer.
    Act { plugin: String, function: String, ticket: u64, argument: serde_json::Value },
}

/// What the half tells the window.
pub enum Said {
    /// What the code did to the window, in order: the effects of its engine that the window draws (a chip, a document, a message). The lines for the logs are not among them.
    Effects(Vec<EngineEffect>),
    /// How each plugin that is on stands now, told when it changed.
    Standing(BTreeMap<String, PluginStatus>),
    /// A command did not run: `message` is the server's own kind of error (`code: words`), which the window says as it says one that came from a program.
    Problem { message: String },
    /// What a viewer drew for asking `ticket` of plugin `plugin`: the news of its document, or why there is none (`code: words`).
    Viewed { plugin: String, ticket: u64, drawn: Result<crate::tsp::Native, String> },
    /// Which plugin draws the messages of Threads now, as the plugins that run, the contract they speak and the switches say: told when it changed (and once at the start, when none does).
    Messages(Resolved),
    /// What the plugin made for the ask `ticket`: a tree that was read and accepted, or why there is none.
    Rendered { ticket: u64, tree: Result<Tree, String> },
    /// The answer to the question with `token` that was asked of `plugin`: the value of its function, or the words and the code of why there is none (`Told`).
    Answer { token: u64, plugin: String, answer: Result<serde_json::Value, Told> },
    /// What a plugin made of the block that was asked of it (`Order::Block`).
    Block { token: u64, answer: Answer },
    /// What a plugin's function answered for asking `ticket`: the answer as the code gave it, or why there is none (`code: words`). It is read as words by the Thread (`plugin_action::outcome`),
    /// which is where the Thread it was asked for is known.
    Acted { ticket: u64, answer: Result<serde_json::Value, String> },
}

/// The half: its orders go to a thread that it keeps.
pub struct Half {
    orders: Sender<Order>,
}

impl Half {
    /// Starts the thread. `told` is called on it, for each thing the window must hear, and must not wait.
    pub fn start(told: impl Fn(Said) + Send + 'static) -> Half {
        let (orders, inbox) = mpsc::channel();
        // A thread that could not be made leaves a half that hears nothing: no plugin runs, and the window goes on.
        let _ = std::thread::Builder::new().name("luau-window".into()).spawn(move || serve(&inbox, told));
        Half { orders }
    }

    /// Gives the thread an order. One that comes after the thread has ended is lost with it.
    pub fn send(&self, order: Order) {
        let _ = self.orders.send(order);
    }

    /// Where orders go, to be kept by a part of the window that asks without the half at hand (the Thread, for the trees of messages).
    pub fn sender(&self) -> Sender<Order> {
        self.orders.clone()
    }

    /// A half that no thread serves, for a test of the window: what the window orders waits in the inbox that comes with it, to be read and answered by hand, and no plugin runs.
    #[cfg(test)]
    pub fn unserved() -> (Half, mpsc::Receiver<Order>) {
        let (orders, inbox) = mpsc::channel();
        (Half { orders }, inbox)
    }
}

/// The thread's loop: wait for an order or for what is due, do it, tell what came of it.
fn serve(inbox: &mpsc::Receiver<Order>, told: impl Fn(Said)) {
    let mut host = Host::new(Budgets::default());
    let mut logs: Option<std::path::PathBuf> = None;
    let mut standing: BTreeMap<String, PluginStatus> = BTreeMap::new();
    let mut chosen: Vec<String> = Vec::new();
    let mut drawing = Resolved::Stock;
    loop {
        let now = Instant::now();
        let wait = host.due(now).map_or(IDLE, |due| due.saturating_duration_since(now).min(IDLE));
        let mut effects = match inbox.recv_timeout(wait) {
            Ok(Order::Sync(wanted)) => {
                logs = Some(wanted.data_dir.clone());
                let approvals = ApprovalStore::load(&wanted.data_dir);
                host.sync(plan(&wanted, approvals), Instant::now())
            }
            Ok(Order::Command { plugin, command, pane }) => {
                let (answer, effects) = host.command(&plugin, &command, pane, Instant::now());
                if let Err(refusal) = answer {
                    told(Said::Problem { message: refusal.to_string() });
                }
                effects
            }
            Ok(Order::View { plugin, function, ticket, argument }) => {
                let (answer, effects) = host.view(&plugin, &function, argument, Instant::now());
                let drawn = answer.map_err(|refusal| refusal.to_string()).and_then(super::viewing::drawn);
                told(Said::Viewed { plugin, ticket, drawn });
                effects
            }
            Ok(Order::Messages(ids)) => {
                chosen = ids;
                Vec::new()
            }
            Ok(Order::Note { plugin, line }) => vec![EngineEffect::Log { id: plugin, line }],
            Ok(Order::Render { plugin, ticket, subject, blocks, by }) => {
                let now = Instant::now();
                // Only the plugin that draws is asked, and not after the window gave the ask up: a switch that was turned off a moment ago leaves no code of the plugin to run for a message.
                let asked = matches!(resolve(&host.message_candidates(&chosen)), Resolved::Plugin(provider) if provider.id == plugin);
                if asked && now < by {
                    let (answer, effects) = host.render_message(&plugin, subject, now);
                    let tree = answer.map_err(|refusal| refusal.to_string()).and_then(|made| tree::parse(&made, blocks).map_err(|refusal| refusal.to_string()));
                    told(Said::Rendered { ticket, tree });
                    effects
                } else {
                    Vec::new()
                }
            }
            Ok(Order::Ask { token, plugin, function, argument }) => {
                let (answer, effects) = host.ask(&plugin, &function, argument, Instant::now());
                told(Said::Answer { token, plugin, answer });
                effects
            }
            Ok(Order::Block { token, plugin, lang, source }) => {
                let (answer, effects) = host.block(&plugin, &lang, &source, Instant::now());
                told(Said::Block { token, answer });
                effects
            }
            Ok(Order::Act { plugin, function, ticket, argument }) => {
                let (answer, effects) = host.act(&plugin, &function, argument, Instant::now());
                told(Said::Acted { ticket, answer: answer.map_err(|refusal| refusal.to_string()) });
                effects
            }
            Err(RecvTimeoutError::Timeout) => Vec::new(),
            Err(RecvTimeoutError::Disconnected) => {
                say(&told, logs.as_deref(), host.stop_all());
                return;
            }
        };
        effects.extend(host.tick(Instant::now()));
        say(&told, logs.as_deref(), effects);
        let now_standing = host.standings();
        if now_standing != standing {
            standing = now_standing.clone();
            told(Said::Standing(now_standing));
        }
        let now_drawing = resolve(&host.message_candidates(&chosen));
        if now_drawing != drawing {
            if let Resolved::Conflict(ids) = &now_drawing {
                // Neither plugin draws, and the person who looks at the log of either is told why.
                let why = format!("[window] messages: not drawn, because the switch for drawing messages is on for {} plugins ({}): turn all but one off", ids.len(), ids.join(", "));
                say(&told, logs.as_deref(), ids.iter().map(|id| EngineEffect::Log { id: id.clone(), line: why.clone() }).collect());
            }
            drawing = now_drawing.clone();
            told(Said::Messages(now_drawing));
        }
    }
}

/// The effects of one turn: the lines go to the logs, and the rest is told when there is any.
fn say(told: &impl Fn(Said), logs: Option<&Path>, effects: Vec<EngineEffect>) {
    let mut for_the_window = Vec::new();
    for effect in effects {
        match effect {
            EngineEffect::Log { id, line } => {
                if let Some(dir) = logs {
                    append_plugin_log(dir, &id, &line);
                }
            }
            other => for_the_window.push(other),
        }
    }
    if !for_the_window.is_empty() {
        told(Said::Effects(for_the_window));
    }
}
