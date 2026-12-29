//! What the Diagnostics page of the settings tells (b2609), as data and as the one text that its `Copy report` button puts on the clipboard: how each agent stands on this
//! computer (its version against the newest one Cursio knows, and its hooks), the session server and its folder, the log folder, and the plugins as `cursio plugin doctor`
//! tells them. The page reads what the first doctor reads and says it short: the facts of `cursio doctor --agents` (`health`, `agents_health`: files and folders only, no agent
//! is run), the doctor's own lines for the session server and the window log (`server_line`, `window_log_line`), and the diagnosis of a plugin that `cursio plugin doctor`
//! prints (`plugin_cmd::diagnose_plugin`). Nothing here is a second doctor.
//!
//! The words are the doctor's (this is not a window file, so the glossary of the window's words that bans `hooks` there does not reach it: the Agents page says them from
//! `agents_health` for the same reason). The page puts its own sentences around them, through `tr!`.

use super::health;
use super::{WindowLogFacts, server_line, window_log_line};
use crate::agents_health::{self, Found, Grade, Health, Kind, Where};
use crate::plugin_proto::PluginSummary;
use crate::server::Probe;
use crate::vendors::VendorSpec;
use crate::welcome::Standing as Is;
use std::path::PathBuf;

/// How an agent's hooks stand, in the one word that a list of them has. The words are the doctor's own: `Silent` is what Codex's hooks are while it has not been told to
/// trust them (they are in its file and it runs none, so they cannot say anything), and `Stale` is an install from an older Cursio (some of the events are missing, or
/// what is there is the old extension).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hooks {
    /// Cursio's hooks (or its extension) are in and the agent runs them.
    Installed,
    /// They are in, and the agent does not run them until it is told to trust them.
    Silent,
    /// An older Cursio's: only some of the events are in, or what is there is the old extension.
    Stale,
    /// None of them is in.
    Missing,
    /// The agent says how it is by itself: nothing is written into its folder.
    Itself,
    /// The agent's folder is not on this computer.
    Absent,
    /// Its settings file cannot be read.
    Unreadable,
}

impl Hooks {
    /// The word for a state of the first run's reading (`welcome::Standing`), which is what `agents_health` judges the hooks of an agent by.
    pub fn of(standing: &Is) -> Hooks {
        match standing {
            Is::Done => Hooks::Installed,
            Is::Untrusted => Hooks::Silent,
            Is::Some(..) | Is::Old => Hooks::Stale,
            Is::Open => Hooks::Missing,
            Is::Itself => Hooks::Itself,
            Is::Absent => Hooks::Absent,
            Is::Trouble(_) => Hooks::Unreadable,
        }
    }

    /// The word as a report writes it, in lower case.
    pub fn word(self) -> &'static str {
        match self {
            Hooks::Installed => "installed",
            Hooks::Silent => "silent",
            Hooks::Stale => "stale",
            Hooks::Missing => "not installed",
            Hooks::Itself => "tells itself",
            Hooks::Absent => "not here",
            Hooks::Unreadable => "unreadable",
        }
    }

    /// The short words of the row of an agent, naming what Cursio puts in (hooks, or the extension that pi and OpenCode load) and how it stands, in the words that the facts under
    /// the row use (`agents_health`: `not trusted yet`, `not installed`) and not the report's (`word`: `silent`, `stale`). The Settings page reads them, so each is a text of its own
    /// through `tr!`, and a window in another language has them whole.
    pub fn phrase(self, extension: bool) -> String {
        match (self, extension) {
            (Hooks::Installed, false) => tr!("Hooks installed"),
            (Hooks::Installed, true) => tr!("Extension installed"),
            (Hooks::Silent, false) => tr!("Hooks not trusted yet"),
            (Hooks::Silent, true) => tr!("Extension not trusted yet"),
            (Hooks::Stale, false) => tr!("Hooks out of date"),
            (Hooks::Stale, true) => tr!("Extension out of date"),
            (Hooks::Missing, false) => tr!("Hooks not installed"),
            (Hooks::Missing, true) => tr!("Extension not installed"),
            (Hooks::Itself, _) => tr!("Tells Cursio by itself"),
            (Hooks::Absent, _) => tr!("No folder yet"),
            (Hooks::Unreadable, _) => tr!("Settings file cannot be read"),
        }
        .to_string()
    }

    /// Whether the person has something to look at: hooks that are in and work, an agent that says how it is by itself, and a folder that is not there are nothing to mend.
    pub fn needs_a_look(self) -> bool {
        matches!(self, Hooks::Silent | Hooks::Stale | Hooks::Missing | Hooks::Unreadable)
    }
}

/// One agent as the Diagnostics page tells it: the six facts of the Agents page, and the word for its hooks (none where the look did not read them).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentStanding {
    pub health: Health,
    pub hooks: Option<Hooks>,
}

impl AgentStanding {
    /// The card's agent with what was found of it, as `cursio doctor --agents` judges it. `windows` is whether this is a Windows computer.
    pub fn of(card: &VendorSpec, found: &Found, windows: bool) -> AgentStanding {
        AgentStanding { hooks: found.hooks.as_ref().map(Hooks::of), health: agents_health::judge(card, found, windows) }
    }

    pub fn spec(&self) -> &'static VendorSpec {
        self.health.vendor.spec()
    }

    /// The card's full name (`Claude Code`).
    pub fn name(&self) -> &'static str {
        self.spec().display_name
    }

    /// Whether its program is on this computer.
    pub fn here(&self) -> bool {
        self.health.fact(Kind::Installed).grade == Grade::Ok
    }

    /// The short words at the right of its row: what Cursio put in, and how it stands. None where the look did not read the hooks.
    pub fn hooks_phrase(&self) -> Option<String> {
        self.hooks.map(|hooks| hooks.phrase(agents_health::is_extension(self.spec())))
    }

    /// What is said of it, one sentence a line: its version against the newest one Cursio knows (the words of the Update fact where the last check of updates said
    /// anything), the adapter where it is not the one this Cursio uses, and how the hooks stand.
    pub fn lines(&self) -> Vec<String> {
        self.lines_with(false)
    }

    /// The same lines for a row that has `hooks_phrase` at its right as its word. Where that word says how the hooks stand (`Hooks not installed`), the sentence under it is left
    /// with what follows from it, so that a row does not say one fact twice; where the word is only a shorter name for a state that the sentence tells more of (`Hooks out of date`
    /// over `Hooks are partly installed: 6 of 9`), the sentence stays whole. The report and `cursio doctor` have no word beside the lines and keep `lines`.
    pub fn lines_under_word(&self) -> Vec<String> {
        self.lines_with(matches!(self.hooks, Some(Hooks::Missing | Hooks::Silent | Hooks::Unreadable)))
    }

    fn lines_with(&self, word_has_the_state: bool) -> Vec<String> {
        let installed = self.health.fact(Kind::Installed);
        let update = self.health.fact(Kind::Update);
        let version = match installed.note.as_str() {
            "Found" => tr!("Version not known").to_string(),
            version => tr_f!("Version {version}", version = version),
        };
        let mut lines = vec![match &update.grade {
            Grade::Ok | Grade::Attention(_) => update.note.clone(),
            // What the check of updates has not said is not said: the version stands alone.
            Grade::Missing(_) | Grade::Unknown => version,
        }];
        let adapter = self.health.fact(Kind::Adapter);
        if matches!(adapter.grade, Grade::Attention(_) | Grade::Missing(_)) {
            lines.push(adapter.line().to_string());
        }
        let hooks = self.health.fact(Kind::Hooks);
        match &hooks.grade {
            // Hooks that are not there: the word beside the row says so and its Agents page says what follows, so a column of agents does not repeat it under each name.
            Grade::Missing(_) if word_has_the_state => {}
            Grade::Attention(why) | Grade::Missing(why) if !word_has_the_state => lines.push(format!("{why}: {}", hooks.note)),
            Grade::Attention(_) | Grade::Missing(_) | Grade::Ok | Grade::Unknown => lines.push(hooks.note.clone()),
        }
        lines
    }

    /// Whether anything that `lines` says needs a look: a newer version, an adapter that is not the pinned one, hooks that are not in place.
    pub fn needs_a_look(&self) -> bool {
        let says = |kind| matches!(self.health.fact(kind).grade, Grade::Attention(_) | Grade::Missing(_));
        says(Kind::Update) || says(Kind::Adapter) || says(Kind::Hooks)
    }
}

/// How each agent stands on this computer now, in the order of the cards: files and folders only, no agent is run. The places are the person's own
/// (`health::here`), as `cursio doctor --agents` reads them.
pub fn standing() -> Vec<AgentStanding> {
    standing_in(&health::here(), cfg!(windows))
}

/// The same for the places that are given (a test gives its own home) and whether this is a Windows computer.
pub fn standing_in(place: &Where, windows: bool) -> Vec<AgentStanding> {
    agents_health::read_all(place).into_iter().map(|(id, found)| AgentStanding::of(id.spec(), &found, windows)).collect()
}

/// One plugin as `cursio plugin doctor` tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginLine {
    pub id: String,
    pub name: String,
    /// The STATUS column: `running`, `off`, `needs approval`, `build failed` ...
    pub status: String,
    /// Whether it is as it should be.
    pub ok: bool,
    /// The DIAGNOSIS column.
    pub diagnosis: String,
}

impl PluginLine {
    pub fn of(plugin: &PluginSummary) -> PluginLine {
        let (ok, diagnosis) = crate::plugin_cmd::diagnose_plugin(plugin);
        PluginLine { id: plugin.id.clone(), name: plugin.name.clone(), status: crate::plugin_cmd::status_words(plugin), ok, diagnosis }
    }

    /// What it is called: its name where it has one, else its id (what the doctor's table lists).
    pub fn title(&self) -> &str {
        if self.name.trim().is_empty() { &self.id } else { &self.name }
    }
}

/// What a look at this computer found, for the whole page: read out of the way of the window (it asks the session server, which may take its time) and kept until the next look.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub agents: Vec<AgentStanding>,
    pub server: Probe,
    /// The folder the session server keeps its socket in, as a person reads it (`~` for the home).
    pub server_folder: String,
    /// The window's own log: where it is and what it holds.
    pub log: WindowLogFacts,
    /// The folder of the logs, which the page's button shows.
    pub logs_dir: PathBuf,
    /// What this computer says it is (`report::system_line`).
    pub system: String,
    /// When the look was made, in seconds since 1970.
    pub made: u64,
}

impl Look {
    /// The look itself: files, a call to the session server (at most a few seconds) and, for the system's name, two small programs of the system. Only a task in the
    /// background asks it, and never a test.
    pub fn read() -> Look {
        // What the computer says it is does not change while Cursio runs: the two small programs that tell it are started once.
        static SYSTEM: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        let folder = crate::server::socket().parent().map(crate::os_paths::shown).unwrap_or_default();
        Look {
            agents: standing(),
            server: crate::server::probe(),
            server_folder: folder,
            log: super::window_log_now(),
            logs_dir: crate::config::logs_dir(),
            system: SYSTEM.get_or_init(crate::report::system_line).clone(),
            made: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs()),
        }
    }
}

/// A look at a computer that has Claude Code with its hooks half in and a newer version out, and Codex with hooks that it has not been told to trust, and no other agent, with a
/// session server of three panes: what the tests of the page and of the report are given. The paths are a person's own, so that a test can see them written as `~`.
#[cfg(any(test, test_support))]
pub fn sample_look() -> Look {
    sample_look_at("/Users/zed")
}

/// `sample_look` for a person whose home is this folder: a test of the window gives the real one, which is what the page hides from the report.
#[cfg(any(test, test_support))]
pub fn sample_look_at(home: &str) -> Look {
    use crate::agents_health::Newest;
    use crate::update_check::give::{Give, Reason};
    use crate::vendors::VendorId;
    let found = |id: VendorId| match id {
        VendorId::Claude => Found {
            here: true,
            version: Some("2.1.2".to_string()),
            hooks: Some(Is::Some(6, 9)),
            update: Some(Newest { installed: "2.1.2".to_string(), newest: "2.1.9".to_string(), give: Give::Update }),
            ..Found::default()
        },
        VendorId::Codex => Found {
            here: true,
            version: Some("0.5.1".to_string()),
            hooks: Some(Is::Untrusted),
            update: Some(Newest { installed: "0.5.1".to_string(), newest: "0.5.1".to_string(), give: Give::Quiet(Reason::Nothing) }),
            ..Found::default()
        },
        _ => Found::default(),
    };
    Look {
        agents: VendorId::ALL.iter().map(|id| AgentStanding::of(id.spec(), &found(*id), false)).collect(),
        server: Probe::Running(3),
        server_folder: format!("{home}/Library/Application Support/Cursio"),
        log: WindowLogFacts { path: format!("{home}/Library/Application Support/Cursio/window.log"), bytes: Some(12_345) },
        logs_dir: PathBuf::from(format!("{home}/Library/Application Support/Cursio")),
        system: "macOS 15.1 (Darwin 24.1.0 arm64)".to_string(),
        made: 1_700_000_000,
    }
}

/// The names of the agents that are not on this computer, in the order of the cards.
pub fn away(look: &Look) -> Vec<&'static str> {
    look.agents.iter().filter(|agent| !agent.here()).map(AgentStanding::name).collect()
}

/// The report that `Copy report` puts on the clipboard, for an issue: the version, the build and the system, then each part of the page in the doctor's words. It has no
/// environment, no token and no key (what a plugin or an agent said goes through `report::redact`), and the home folder is written `~` (`home` is where it is, and is not
/// written anywhere). The plugins are told only where the session server hosts them (`hosted`).
pub fn report_text(look: &Look, plugins: &[PluginLine], hosted: bool, home: &str) -> String {
    let mut body = String::from("Agents\n");
    let here: Vec<&AgentStanding> = look.agents.iter().filter(|agent| agent.here()).collect();
    if here.is_empty() {
        body.push_str("none found on this computer\n");
    }
    for agent in here {
        body.push_str(&format!("{}: {}\n", agent.name(), agent.lines().join("; ")));
    }
    let away = away(look);
    if !away.is_empty() {
        body.push_str(&format!("not on this computer: {}\n", away.join(", ")));
    }
    body.push_str("\nSession server\n");
    let server = server_line(&look.server);
    body.push_str(&format!("{}\n", server.says));
    if let Some(fix) = &server.fix {
        body.push_str(&format!("to put it right: {fix}\n"));
    }
    body.push_str(&format!("folder: {}\n", look.server_folder));
    body.push_str("\nLogs\n");
    body.push_str(&format!("{}\n", window_log_line(&look.log).says));
    body.push_str("\nPlugins\n");
    if !hosted {
        body.push_str("not hosted by this session server\n");
    } else if plugins.is_empty() {
        body.push_str("none installed\n");
    }
    for plugin in plugins.iter().filter(|_| hosted) {
        body.push_str(&format!("{}: {}: {}\n", plugin.id, plugin.status, plugin.diagnosis));
    }
    let body = crate::report::redact(&crate::report::hide_home(&body, home));
    format!(
        "Cursio diagnostics\ncursio {}\nbuild {}\nsystem {}\nmade {} (UTC)\n\n{body}",
        env!("CURSIO_VERSION"),
        crate::build_stamp::build(),
        look.system,
        crate::report::stamp(look.made),
    )
}
