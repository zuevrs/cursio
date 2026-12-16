//! What on the Diagnostics page is a fault, and where the button of each fault goes. The page puts these first (`Needs attention`); what is as it should be stands under them.
//!
//! A fault is read from what the look at the computer found and from the plugin doctor's lines, and from nothing else: the session server that answers wrongly (`doctor::server_line` marks it `Fix`), an agent
//! whose hooks (or extension) are not in place, whose adapter did not start or whose sessions cannot be read (`agents_health`, the facts the Agents page draws), and a plugin that is not as it should be. A newer
//! version of an agent is no fault (the page `Updates` says it), nor is a server that is not running (it starts with the window), nor an adapter that moves to the pinned one by itself. The look never runs an
//! agent, so a program that cannot be run is not among them either: only the first screen asks that.
//!
//! Each fault has ONE button, and none of them changes a file or a process by itself: `Set up…` opens the sheet of that ONE agent over this page, which lists what it would write and where and asks first; `Open` goes
//! to the page of the agent or of the plugins, which say more and have the controls; `Show folder` shows a folder where the system shows folders; `Copy command` puts the line that mends it on the clipboard for a
//! person to read and run. The retry is the look again (`Check again`, the page looks whenever it is opened, and the sheet that wrote asks for one when it is done). What the sheet would mend is told as ONE
//! finding about Cursio's own integration with the agent, never about the agent's version. A window that keeps its data apart writes nothing in the folders of an agent, so there the same finding says where to
//! do it (in the person's regular Cursio) and has no button.

use super::*;
use crate::agents_health::{Fix, Grade, Kind as Of};
use crate::doctor::standing::{AgentStanding, Hooks, Look, PluginLine};
use crate::doctor::{self, Mark};
use crate::server::Probe;
use crate::vendors::VendorId;
use std::path::PathBuf;

#[cfg(test)]
mod logic_tests;

const NEEDS_A_LOOK: &str = tr_const!("Needs a look");
/// How Cursio's own integration with an agent (its hooks, or the extension that pi and OpenCode load) stands where the sheet of Set up would mend it: one phrase, about what Cursio put into the agent and not
/// about the agent's own version.
const INTEGRATION_OLD: &str = tr_const!("Cursio integration out of date");
const INTEGRATION_MISSING: &str = tr_const!("Cursio integration not set up");
/// What a window that keeps its data apart says in the place of the button that would write in the folders of an agent.
const APART: &str = tr_const!("Set up in your regular Cursio: this window keeps its data apart");

/// Where the button of a fault goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// The sheet that sets up this ONE agent (`bring_in_sheet.rs`), over the page that the button is on: it names each file it would write and asks before it writes any.
    SetUp(VendorId),
    /// The page of one agent.
    Agent(VendorId),
    /// The page of the plugins.
    Plugins,
    /// A folder, shown where the system shows folders.
    Show(PathBuf),
    /// A line to run in a terminal, put on the clipboard.
    Copy(String),
    /// No button: a window that keeps its data apart writes nothing in the folders of an agent, so what the sheet would mend is told with where to mend it (`Fault::keep_apart`).
    Apart,
}

/// One thing that is not as it should be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Fault {
    /// What the names of its controls end in: `server`, the key of the agent's card, `plugin-` and the plugin's id.
    pub(super) key: String,
    /// What it is about: the server, an agent by its name, a plugin by its name.
    pub(super) title: &'static str,
    /// How it stands, in the few words at the right of its row.
    pub(super) word: String,
    /// What is wrong, in one line, where the word does not say it all.
    pub(super) says: Option<String>,
    pub(super) way: Way,
}

impl Fault {
    /// The name of the box of the word at the right of the row. The server's is the one that its row had when it stood among the checks.
    pub(super) fn word_probe(&self) -> String {
        if self.key == "server" { "diagnostics-server".to_string() } else { format!("diagnostics-fault-{}", self.key) }
    }

    /// The name of the button of the row.
    pub(super) fn button_probe(&self) -> String {
        format!("diagnostics-fix-{}", self.key)
    }

    /// Whether the row has a button: a fault that this window cannot act on says in its line where it is mended, and has none.
    pub(super) fn has_button(&self) -> bool {
        self.way != Way::Apart
    }

    /// What the button says.
    fn label(&self) -> &'static str {
        match self.way {
            Way::SetUp(_) => tr!("Set up\u{2026}"),
            Way::Agent(_) | Way::Plugins => tr!("Open"),
            Way::Show(_) => tr!("Show folder"),
            Way::Copy(_) => tr!("Copy the command"),
            Way::Apart => "",
        }
    }

    /// The name of what the button does, for the dump that tests and scripts read.
    pub(super) fn way_word(&self) -> &'static str {
        match self.way {
            Way::SetUp(_) => "set-up",
            Way::Agent(_) => "open-agent",
            Way::Plugins => "open-plugins",
            Way::Show(_) => "show-folder",
            Way::Copy(_) => "copy-command",
            Way::Apart => "none",
        }
    }

    /// This fault as a window that keeps its data apart tells it: what the sheet that writes would mend stays a finding, with the way said in words and no button, for such a window only refuses to write in the
    /// folders of an agent. A fault of any other way is as it was: it opens a page or a folder, or copies a line, and writes nothing.
    pub(super) fn keep_apart(&mut self) {
        if matches!(self.way, Way::SetUp(_)) {
            self.way = Way::Apart;
            self.says = Some(tr!(APART).to_string());
        }
    }
}

/// The session server, where it is there and does not answer as a server of this build does. Ending it ends what it runs, so the page never does that: it hands the person the line.
fn server_fault(probe: &Probe) -> Option<Fault> {
    let line = doctor::server_line(probe);
    if line.mark != Mark::Fix {
        return None;
    }
    // A server in trouble always has its line (`doctor::server_line`); a fault with nothing to do about it would not be one this page can act on.
    let command = line.fix?;
    Some(Fault { key: "server".to_string(), title: tr!(super::diagnostics_page::SERVER_TITLE), word: tr!(NEEDS_A_LOOK).to_string(), says: Some(line.says), way: Way::Copy(command) })
}

/// The first of the facts that the page tells of an agent that is here and that the person can do something about: hooks that are not in place, an adapter that did not start, sessions that cannot
/// be read. An agent has one row, the hooks first (without them Cursio is not told how the agent stands); the adapter that moves to the pinned one by itself is nobody's to mend.
fn agent_fault(agent: &AgentStanding) -> Option<Fault> {
    if !agent.here() {
        return None;
    }
    let wrong = |kind: Of| {
        let fact = agent.health.fact(kind);
        (fact.fix != Some(Fix::MoveAdapter) && matches!(fact.grade, Grade::Missing(_) | Grade::Attention(_))).then_some(fact)
    };
    let fact = [Of::Hooks, Of::Adapter, Of::Sessions].into_iter().find_map(wrong)?;
    let (title, key) = (agent.name(), agent.spec().key.to_string());
    let says = fact.grade.why().map(crate::agents_health::window_words);
    let hooks = agent.hooks.filter(|_| fact.kind == Of::Hooks);
    // Hooks that are missing or only some of them: the sheet that sets this agent up writes the rest, after it has said what and where. Hooks that are in and not trusted yet are the agent's own to trust,
    // so its page says how; a settings file that cannot be read, or sessions that cannot be listed, are shown in their folder.
    let way = match (&fact.fix, hooks) {
        (Some(Fix::InstallHooks), Some(Hooks::Missing | Hooks::Stale)) => Way::SetUp(agent.health.vendor),
        (Some(Fix::OpenFolder(folder)), _) => Way::Show(folder.clone()),
        _ => Way::Agent(agent.health.vendor),
    };
    // What the sheet would mend is Cursio's own integration with the agent: ONE phrase says how it stands (what Cursio put in, not the agent's version) and no sentence under the name says it again. The other
    // hooks say how they stand in the word at the right, and the line under the name only where it tells more than the word (`Hooks::Stale`: partly in, or an older Cursio's).
    let (word, says) = match (&way, hooks) {
        (Way::SetUp(_), Some(hooks)) => {
            let phrase = if hooks == Hooks::Missing { INTEGRATION_MISSING } else { INTEGRATION_OLD };
            (tr!(phrase).to_string(), None)
        }
        (_, Some(hooks)) => (agent.hooks_phrase().unwrap_or_default(), says.filter(|_| hooks == Hooks::Stale)),
        (_, None) => (tr!(NEEDS_A_LOOK).to_string(), says),
    };
    Some(Fault { key, title, word, says, way })
}

/// The state of a plugin in a word, and what to do about it where the doctor says more than the state (the line under the name leaves out what would only say the state again).
pub(super) fn plugin_words(line: &PluginLine) -> (String, Option<String>) {
    let state = line.status.split(':').next().unwrap_or(&line.status).trim().to_string();
    let advice = line.diagnosis.strip_prefix(&format!("{state}: ")).unwrap_or(&line.diagnosis);
    let advice = (advice != state).then(|| advice.to_string());
    (state, advice)
}

/// A plugin that is not as it should be, as the plugin doctor tells it.
fn plugin_fault(line: &PluginLine) -> Fault {
    let (word, says) = plugin_words(line);
    Fault {
        key: format!("plugin-{}", probe::slug(&line.id, || "plugin".to_string())),
        title: super::diagnostics_page::kept(line.title()),
        word,
        says,
        way: Way::Plugins,
    }
}

/// Everything that is not as it should be, in the order of the page: the session server, the agents in the order of their cards, the plugins. Plugins are told only where the session server hosts them
/// (`hosted`): the list of a server that does not is not a list of this computer's.
pub(super) fn faults(look: &Look, plugins: &[PluginLine], hosted: bool) -> Vec<Fault> {
    let mut found: Vec<Fault> = server_fault(&look.server).into_iter().collect();
    found.extend(look.agents.iter().filter_map(agent_fault));
    if hosted {
        found.extend(plugins.iter().filter(|line| !line.ok).map(plugin_fault));
    }
    found
}

impl SettingsView {
    /// The control at the right of a fault's row: how it stands in a word and its one button.
    pub(super) fn fault_control(&self, fault: &Fault, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let word = {
            let probe = fault.word_probe();
            named(div().flex_none().text_size(px(13.0)).text_color(theme.warn).child(SharedString::from(fault.word.clone())), move || probe)
        };
        let (way, key, probe) = (fault.way.clone(), fault.key.clone(), fault.button_probe());
        let copied = matches!(fault.way, Way::Copy(_)) && self.diagnostics.fix_copied.as_deref() == Some(fault.key.as_str());
        // A fault that this window cannot act on has no button to press: its line says where it is mended.
        let button = fault.has_button().then(|| {
            let button = widgets::button_of(SharedString::from(probe.clone()), &[fault.label(), tr!("Copied")], usize::from(copied), Kind::Secondary, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.fault_press(&key, &way, window, cx)));
            named(button, move || probe)
        });
        div().flex().flex_none().items_center().gap(px(controls::MD)).child(word).children(button).into_any_element()
    }

    /// The button of a fault was pressed. Nothing here changes a file or ends a process: the sheet that writes asks first (for this agent alone, over this page), a page opens, a folder is shown, a line is copied.
    pub(super) fn fault_press(&mut self, key: &str, way: &Way, window: &mut Window, cx: &mut Context<Self>) {
        match way {
            Way::SetUp(vendor) => self.bring_in_open_one(welcome::Agent::from(*vendor), window, cx),
            Way::Apart => {}
            Way::Agent(vendor) => self.show_agent(*vendor, window, cx),
            Way::Plugins => self.show_plugins(window, cx),
            Way::Show(folder) => crate::files::open(folder, crate::files::Open::Show),
            Way::Copy(command) => {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(command.clone()));
                self.diagnostics.fix_copied = Some(key.to_string());
                cx.notify();
            }
        }
    }
}
