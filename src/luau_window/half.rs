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

use super::host::Host;
use super::plan::{Wanted, plan};
use crate::plugin_host::{ApprovalStore, Budgets, EngineEffect, append_plugin_log};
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
}

/// The thread's loop: wait for an order or for what is due, do it, tell what came of it.
fn serve(inbox: &mpsc::Receiver<Order>, told: impl Fn(Said)) {
    let mut host = Host::new(Budgets::default());
    let mut logs: Option<std::path::PathBuf> = None;
    let mut standing: BTreeMap<String, PluginStatus> = BTreeMap::new();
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
