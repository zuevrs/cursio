//! Changes to the config file that are made from the window, and leave
//! everything else in the file as the user wrote it: the comments, the order,
//! the spacing. (A setting that is changed there is the user's own file's: it
//! was written by hand, and may have been since.)
//!
//! A file that is not valid TOML is not touched: it says where the mistake is,
//! and it is for the user to put right. What is written is read back as a
//! config first, and a change that would leave one that cannot be read is not
//! made. The file as it was before Cursio first changed it is kept beside it.

use crate::config::{self, Config};
use crate::install::{self, Wrote};
use std::path::Path;
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, Value};

/// What a key is set to.
#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    /// A list of words: `["branch", "last"]`.
    List(Vec<String>),
}

impl Setting {
    fn value(&self) -> Value {
        match self {
            Setting::Bool(on) => Value::from(*on),
            Setting::Int(number) => Value::from(*number),
            Setting::Float(number) => Value::from(*number),
            Setting::Text(text) => Value::from(text.as_str()),
            Setting::List(words) => Value::Array(words.iter().map(|word| Value::from(word.as_str())).collect()),
        }
    }
}

/// One change to the file.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// `[table]` `key = value`; the table is empty for a key at the top.
    Set { table: &'static str, key: &'static str, value: Setting },
    /// Adds a program to `agent_programs`, unless it is there.
    AddProgram(String),
    /// Takes it out of `agent_programs` again.
    RemoveProgram(String),
    /// Adds a folder to `project_roots` (where projects are looked for), unless it is there.
    AddRoot(String),
    /// Takes it out of `project_roots` again.
    RemoveRoot(String),
    /// Adds an agent to `acp_agents` (the ones that are started over ACP), unless it is there.
    AddAcp(String),
    /// Takes it out of `acp_agents` again, however its name is written there.
    RemoveAcp(String),
    /// Adds an agent to `own_screen_agents` (started in its own screen though it would be started over ACP).
    AddOwnScreen(String),
    /// Takes it out again.
    RemoveOwnScreen(String),
    /// Adds one `[[array]]` entry with these keys, as the last of them.
    AddEntry { array: &'static str, fields: Vec<(&'static str, String)> },
    /// Takes out the `[[array]]` entries whose `key` is `value`.
    RemoveEntry { array: &'static str, key: &'static str, value: String },
    /// Sets `chat_tools` to this level, but only where chats are given tools already (it is not `none`): what is off stays
    /// off, and what is on follows what the Tools page chooses.
    FollowTools(&'static str),
    /// In the `[[array]]` entry whose `name` is `name` (however its words are separated), sets `key`: a schedule is
    /// switched off, or on, where it is written, with what is said around it left as it is.
    SetInEntry { array: &'static str, name: String, key: &'static str, value: Setting },
    /// Adds a `[[forward]]` of a computer: its ports are numbers in the file, and its name is the computer and the port here.
    AddForward { machine: String, local: u16, remote: u16, label: Option<String> },
    /// Adds an `[[acp_agent]]`, an agent of the user's own that Cursio chats with: its program, its words, and the NAMES of the
    /// variables it reads (never their values). One of that name that is there already is a refusal, and the file is left as it is.
    AddAcpAgent { name: String, command: String, args: Vec<String>, env: Vec<String>, cwd: Option<String> },
}

/// The shortcuts that work from anywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    /// Shows Cursio, and sends it away again.
    Window,
    /// Dictation.
    Dictation,
    /// The card of the agent that wants the user most.
    Agents,
    /// A frame round something on the screen, whose picture goes to the pane.
    Region,
    /// Goes to the agent that has waited for the user longest.
    NextWaiting,
}

/// What the settings window changes, one thing at a time, and what that is in
/// the file.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Theme(config::ThemeChoice),
    /// The size of the text a window opens with.
    FontSize(f32),
    /// The font the panes are drawn in, from the next time Cursio opens.
    FontFamily(String),
    CopyOnSelect(bool),
    OptionAsMeta(bool),
    VisualBell(bool),
    /// zsh writes each command to its history file as it is run.
    HistoryAtOnce(bool),
    /// The rest of a command is shown, in grey, after what is typed.
    Suggest(bool),
    /// Tab at a zsh prompt opens a list of what the line can be completed with.
    TabMenu(bool),
    /// The file the commands that were run are read from; empty is where the
    /// shell keeps them.
    HistoryFile(String),
    /// How many lines a pane keeps to scroll back through, from the next time Cursio opens.
    Scrollback(usize),
    /// A folder to look for projects in.
    AddProjectRoot(String),
    ForgetProjectRoot(String),
    /// Whether an agent that can be started in its own screen or over ACP is
    /// started over ACP.
    AcpAgent(String, bool),
    Notifications(bool),
    RailShow(config::RailShow),
    RailSide(config::RailSide),
    /// What Cursio's tools may do for the agents that are given them.
    Tools(config::ToolsSet),
    /// Seconds an answer picked on the card waits, to be taken back.
    RailUndo(f32),
    /// A program to follow as an agent.
    Track(String),
    Forget(String),
    /// A shortcut that works from anywhere; none turns it off.
    Shortcut(Shortcut, Option<String>),
    MenuBarIcon(bool),
    Dictation(bool),
    DictationMode(config::VoiceMode),
    DictationSend(bool),
    DictationOnDevice(bool),
    /// Dictation starts when the frame on the screen is drawn.
    RegionTalk(bool),
    /// A language such as `ru-RU`; empty is the system's.
    DictationLanguage(String),
    NotifyBell(bool),
    NotifyPrograms(bool),
    /// Seconds a command runs before its end is told; none is off.
    NotifyFinished(u64),
    /// Seconds an agent is quiet before it is told to be waiting; none is off.
    NotifyQuiet(u64),
    /// A program for the palette to start.
    AddAgent { name: String, command: String },
    ForgetAgent(String),
    /// A computer to be reached over ssh: what its chip says, and where to go.
    AddMachine { name: String, host: String },
    ForgetMachine(String),
    /// Whether the window keeps an eye on the agents of a computer that is not open (`watch` in its `[[machine]]`).
    WatchMachine(String, bool),
    /// What the agent of a chat is given of Cursio's tools when the chat begins; none is off.
    ChatTools(config::ChatTools),
    /// The desktop shows faintly through the window.
    Glass(bool),
    /// The tabs along the top of the window, or down its left side.
    Tabs(config::TabsLayout),
    /// Whether the agents that were started outside Cursio are taken in and shown on the rail.
    RailOutside(bool),
    /// How the marks of agents are drawn: a quiet tile, the same with the agent's colour on the logo, or a filled disc.
    AgentIcons(config::AgentIcons),
    /// Which facts a tab says of itself (`tab_facts`).
    TabFacts(crate::facts::Shown),
    /// How big the interface is, in per cent (85 to 140 in steps of 5).
    UiScale(u32),
    /// How tall the rows of the lists are.
    Density(config::Density),
    /// A command that ran for a while in a pane is told when it is over, with the status the shell gave it.
    NotifyCommands(bool),
    /// The families a glyph that the font lacks is drawn from, in order; none is none.
    FontFallback(Vec<String>),
    /// Whether the ligatures of the font are formed.
    FontLigatures(bool),
    /// The height of a line, as a multiple of what the panes have always used.
    FontLineHeight(f32),
    /// How heavy the text of the panes is.
    FontWeight(config::FontWeight),
    /// A port of a computer made a port of this one (a `[[forward]]`).
    AddForward { machine: String, local: u16, remote: u16, label: Option<String> },
    /// The forward of that name (`devbox:3000`) taken out of the file.
    ForgetForward(String),
    /// The forward of that name made, or not made, with it left written down.
    ForwardOn(String, bool),
    /// Whether the session server keeps the last lines of each pane on disk, to show them in the pane that takes its place.
    ScrollbackSaved(bool),
    /// The schedule of that name started by itself, or not (`enabled` in its `[[schedule]]`); what `cursio schedule enable` does.
    ScheduleEnabled(String, bool),
    /// Whether the files of a project are kept at the start and at the end of each turn of an agent, so that a turn can be taken back.
    Checkpoints(bool),
    /// An agent of the user's own that Cursio chats with, as the Chat agents list of the Agents page adds it.
    AddAcpAgent { name: String, command: String, args: Vec<String>, env: Vec<String> },
    /// The `[[acp_agent]]` of that name taken out of the file.
    ForgetAcpAgent(String),
    /// The agent that New Chat starts, by its name; an empty name is none (the first that is ready).
    DefaultChatAgent(String),
    /// Whether the Dock icon carries the number of agents that ask for the user (`dock_badge`, which is on unless it says `false`).
    DockBadge(bool),
}

/// A number as it is written in the file: what was clicked to, and not the
/// last digits of its float.
fn tidy(number: f32) -> f64 {
    (f64::from(number) * 100.0).round() / 100.0
}

impl Pick {
    pub fn changes(&self) -> Vec<Change> {
        let one = |table, key, value| vec![Change::Set { table, key, value }];
        match self {
            Pick::Theme(choice) => one("", "theme", Setting::Text(choice.word().to_string())),
            Pick::Glass(on) => one("", "glass", Setting::Bool(*on)),
            // A whole number is written as one, as a person would.
            Pick::FontSize(size) if size.fract() == 0.0 => one("font", "size", Setting::Int(*size as i64)),
            Pick::FontSize(size) => one("font", "size", Setting::Float(tidy(*size))),
            Pick::FontFamily(name) => one("font", "family", Setting::Text(name.clone())),
            Pick::FontFallback(names) => one("font", "fallback", Setting::List(names.clone())),
            Pick::FontLigatures(on) => one("font", "ligatures", Setting::Bool(*on)),
            Pick::FontLineHeight(height) => one("font", "line_height", Setting::Float(tidy(*height))),
            Pick::FontWeight(weight) => one("font", "weight", Setting::Text(weight.word().to_string())),
            Pick::CopyOnSelect(on) => one("terminal", "copy_on_select", Setting::Bool(*on)),
            Pick::OptionAsMeta(on) => one("terminal", "option_as_meta", Setting::Bool(*on)),
            Pick::VisualBell(on) => one("terminal", "visual_bell", Setting::Bool(*on)),
            Pick::HistoryAtOnce(on) => one("terminal", "history_at_once", Setting::Bool(*on)),
            Pick::Suggest(on) => one("terminal", "suggest", Setting::Bool(*on)),
            Pick::TabMenu(on) => one("terminal", "tab_menu", Setting::Bool(*on)),
            Pick::HistoryFile(path) => one("terminal", "history_file", Setting::Text(path.clone())),
            Pick::Scrollback(lines) => one("terminal", "scrollback", Setting::Int(*lines as i64)),
            Pick::ScrollbackSaved(on) => {
                one("terminal", "scrollback_saved", Setting::Int(if *on { crate::scrollsave::DEFAULT_LINES as i64 } else { 0 }))
            }
            Pick::AddProjectRoot(folder) => vec![Change::AddRoot(folder.clone())],
            Pick::ForgetProjectRoot(folder) => vec![Change::RemoveRoot(folder.clone())],
            // On is as a chat, and off is in its own screen: an agent that is a chat unless it is told otherwise
            // (omp) is told so, and is no longer told when it is on again.
            Pick::AcpAgent(name, true) => vec![Change::AddAcp(name.clone()), Change::RemoveOwnScreen(name.clone())],
            Pick::AcpAgent(name, false) if crate::agents::starts_as_chat_unless_told(name) => {
                vec![Change::RemoveAcp(name.clone()), Change::AddOwnScreen(name.clone())]
            }
            Pick::AcpAgent(name, false) => vec![Change::RemoveAcp(name.clone())],
            Pick::Notifications(on) => one("notifications", "enabled", Setting::Bool(*on)),
            Pick::RailShow(show) => one(
                "rail",
                "show",
                Setting::Text(
                    match show {
                        config::RailShow::Auto => "auto",
                        config::RailShow::Always => "always",
                        config::RailShow::Never => "never",
                    }
                    .to_string(),
                ),
            ),
            Pick::RailSide(side) => one(
                "rail",
                "side",
                Setting::Text(
                    match side {
                        config::RailSide::Left => "left",
                        config::RailSide::Right => "right",
                    }
                    .to_string(),
                ),
            ),
            Pick::RailUndo(seconds) => one("rail", "undo", Setting::Float(tidy(*seconds))),
            Pick::RailOutside(on) => one("rail", "outside", Setting::Bool(*on)),
            Pick::Tools(set) => vec![
                Change::Set {
                    table: "tools",
                    key: "set",
                    value: Setting::Text(
                        match set {
                            config::ToolsSet::Panes => "panes",
                            config::ToolsSet::Look => "look",
                            config::ToolsSet::Screen => "screen",
                        }
                        .to_string(),
                    ),
                },
                // The chats that are given tools are given what is chosen here.
                Change::FollowTools(config::ChatTools::of(*set).word()),
            ],
            Pick::Track(program) => vec![Change::AddProgram(program.clone())],
            Pick::Forget(program) => vec![Change::RemoveProgram(program.clone())],
            Pick::Shortcut(which, key) => {
                let set = |table, key, value| Change::Set { table, key, value };
                match (which, key) {
                    (Shortcut::Window, Some(key)) => vec![
                        set("hotkey", "enabled", Setting::Bool(true)),
                        set("hotkey", "key", Setting::Text(key.clone())),
                    ],
                    (Shortcut::Window, None) => vec![set("hotkey", "enabled", Setting::Bool(false))],
                    (Shortcut::Dictation, Some(key)) => vec![
                        set("voice", "enabled", Setting::Bool(true)),
                        set("voice", "key", Setting::Text(key.clone())),
                    ],
                    (Shortcut::Dictation, None) => vec![set("voice", "enabled", Setting::Bool(false))],
                    (Shortcut::Agents, key) => vec![set("rail", "key", Setting::Text(key.clone().unwrap_or_default()))],
                    (Shortcut::Region, Some(key)) => vec![
                        set("region", "enabled", Setting::Bool(true)),
                        set("region", "key", Setting::Text(key.clone())),
                    ],
                    (Shortcut::Region, None) => vec![set("region", "enabled", Setting::Bool(false))],
                    (Shortcut::NextWaiting, key) => vec![set("", "next_waiting", Setting::Text(key.clone().unwrap_or_default()))],
                }
            }
            Pick::MenuBarIcon(on) => one("menubar", "icon", Setting::Bool(*on)),
            Pick::Dictation(on) => one("voice", "enabled", Setting::Bool(*on)),
            Pick::DictationMode(mode) => one(
                "voice",
                "mode",
                Setting::Text(
                    match mode {
                        config::VoiceMode::Hold => "hold",
                        config::VoiceMode::Toggle => "toggle",
                    }
                    .to_string(),
                ),
            ),
            Pick::DictationSend(on) => one("voice", "send", Setting::Bool(*on)),
            Pick::DictationOnDevice(on) => one("voice", "on_device", Setting::Bool(*on)),
            Pick::RegionTalk(on) => one("region", "talk", Setting::Bool(*on)),
            Pick::DictationLanguage(language) => one("voice", "language", Setting::Text(language.clone())),
            Pick::NotifyBell(on) => one("notifications", "bell", Setting::Bool(*on)),
            Pick::NotifyPrograms(on) => one("notifications", "programs", Setting::Bool(*on)),
            Pick::NotifyFinished(seconds) => one("notifications", "finished_after", Setting::Int(*seconds as i64)),
            Pick::NotifyQuiet(seconds) => one("notifications", "agent_idle", Setting::Int(*seconds as i64)),
            Pick::AddAgent { name, command } => vec![Change::AddEntry {
                array: "agents",
                fields: vec![("name", name.clone()), ("command", command.clone())],
            }],
            Pick::ForgetAgent(name) => {
                vec![Change::RemoveEntry { array: "agents", key: "name", value: name.clone() }]
            }
            Pick::AddMachine { name, host } => vec![Change::AddEntry {
                array: "machine",
                fields: vec![("name", name.clone()), ("host", host.clone())],
            }],
            // What leads to a computer that is not on the list any more goes with it.
            Pick::ForgetMachine(name) => vec![
                Change::RemoveEntry { array: "forward", key: "machine", value: name.clone() },
                Change::RemoveEntry { array: "machine", key: "name", value: name.clone() },
            ],
            Pick::AddForward { machine, local, remote, label } => {
                vec![Change::AddForward { machine: machine.clone(), local: *local, remote: *remote, label: label.clone() }]
            }
            Pick::ForgetForward(name) => vec![Change::RemoveEntry { array: "forward", key: "name", value: name.clone() }],
            Pick::ForwardOn(name, on) => {
                vec![Change::SetInEntry { array: "forward", name: name.clone(), key: "on", value: Setting::Bool(*on) }]
            }
            Pick::ScheduleEnabled(name, on) => {
                vec![Change::SetInEntry { array: "schedule", name: name.clone(), key: "enabled", value: Setting::Bool(*on) }]
            }
            Pick::WatchMachine(name, on) => vec![Change::SetInEntry {
                array: "machine",
                name: name.clone(),
                key: "watch",
                value: Setting::Bool(*on),
            }],
            Pick::ChatTools(level) => one("", "chat_tools", Setting::Text(level.word().to_string())),
            Pick::AgentIcons(icons) => one("", "agent_icons", Setting::Text(icons.word().to_string())),
            Pick::TabFacts(shown) => one("", "tab_facts", Setting::List(shown.words().into_iter().map(String::from).collect())),
            Pick::UiScale(percent) => one("", "ui_scale", Setting::Int(i64::from(config::UiScale::snapped(i64::from(*percent)).0))),
            Pick::Density(density) => one("", "density", Setting::Text(density.word().to_string())),
            Pick::NotifyCommands(on) => one("terminal", "notify_commands", Setting::Bool(*on)),
            Pick::Tabs(layout) => one(
                "",
                "tabs",
                Setting::Text(
                    match layout {
                        config::TabsLayout::Horizontal => "horizontal",
                        config::TabsLayout::Vertical => "vertical",
                    }
                    .to_string(),
                ),
            ),
            Pick::Checkpoints(on) => one("", "checkpoints", Setting::Bool(*on)),
            Pick::AddAcpAgent { name, command, args, env } => vec![Change::AddAcpAgent {
                name: name.clone(),
                command: command.clone(),
                args: args.clone(),
                env: env.clone(),
                cwd: None,
            }],
            Pick::ForgetAcpAgent(name) => vec![Change::RemoveEntry { array: "acp_agent", key: "name", value: name.clone() }],
            Pick::DefaultChatAgent(name) => one("", "default_chat_agent", Setting::Text(name.clone())),
            Pick::DockBadge(on) => one("", "dock_badge", Setting::Bool(*on)),
        }
    }
}

/// Adds an `[[acp_agent]]`, as the last of them: its name and program, and its words and the names of its variables where it
/// has any. An agent of that name that is there already is not added twice.
fn add_acp_agent(doc: &mut DocumentMut, name: &str, command: &str, args: &[String], env: &[String], cwd: Option<&str>) -> Result<(), String> {
    let had_content = doc.iter().next().is_some();
    let mut table = Table::new();
    let mut put = |key: &str, mut value: Value| {
        value.decor_mut().set_prefix(" ");
        table.insert(key, Item::Value(value));
    };
    put("name", Value::from(name));
    put("command", Value::from(command));
    if !args.is_empty() {
        put("args", Value::Array(args.iter().map(String::as_str).collect()));
    }
    if !env.is_empty() {
        put("env", Value::Array(env.iter().map(String::as_str).collect()));
    }
    if let Some(cwd) = cwd.map(str::trim).filter(|cwd| !cwd.is_empty()) {
        put("cwd", Value::from(cwd));
    }
    let root = doc.as_table_mut();
    match root.get_mut("acp_agent") {
        None => {
            table.decor_mut().set_prefix(if had_content { "\n" } else { "" });
            let mut tables = ArrayOfTables::new();
            tables.push(table);
            root.insert("acp_agent", Item::ArrayOfTables(tables));
        }
        Some(Item::ArrayOfTables(tables)) => {
            if tables.iter().any(|one| one.get("name").and_then(Item::as_str).is_some_and(|there| there.trim().eq_ignore_ascii_case(name))) {
                return Err(format!("an [[acp_agent]] called {name} is in the config already"));
            }
            table.decor_mut().set_prefix("\n");
            tables.push(table);
        }
        Some(_) => return Err("`acp_agent` is not a list of tables, so an agent cannot be added to it".to_string()),
    }
    Ok(())
}

/// A key and what it is set to, to be put in a table.
fn set(doc: &mut DocumentMut, table: &str, key: &str, value: Value) -> Result<(), String> {
    let had_content = doc.iter().next().is_some();
    let root = doc.as_table_mut();
    let target: &mut dyn toml_edit::TableLike = if table.is_empty() {
        root
    } else {
        let item = root.entry(table).or_insert_with(|| {
            let mut fresh = Table::new();
            // A new table stands apart from what is before it.
            fresh.decor_mut().set_prefix(if had_content { "\n" } else { "" });
            Item::Table(fresh)
        });
        item.as_table_like_mut().ok_or_else(|| format!("`{table}` is not a table, so `{key}` cannot be set in it"))?
    };
    match target.get_mut(key) {
        // What is said after the old value on its line (a comment) stays.
        Some(old) => {
            let mut value = value;
            if let Some(before) = old.as_value() {
                *value.decor_mut() = before.decor().clone();
            }
            *old = Item::Value(value);
        }
        None => {
            let mut value = value;
            value.decor_mut().set_prefix(" ");
            target.insert(key, Item::Value(value));
        }
    }
    Ok(())
}

/// A `[[array]]` entry with these keys, as a table that stands apart from
/// what is before it.
fn entry_table(fields: &[(&str, String)], apart: bool) -> Table {
    let mut table = Table::new();
    table.decor_mut().set_prefix(if apart { "\n" } else { "" });
    for (key, value) in fields {
        let mut value = Value::from(value.as_str());
        value.decor_mut().set_prefix(" ");
        table.insert(key, Item::Value(value));
    }
    table
}

/// Adds an entry to the list of tables called `array`: one that is written as
/// `[[array]]`, or as a list in a line.
fn add_entry(doc: &mut DocumentMut, array: &str, fields: &[(&str, String)]) -> Result<(), String> {
    let had_content = doc.iter().next().is_some();
    let root = doc.as_table_mut();
    match root.get_mut(array) {
        None => {
            let mut tables = ArrayOfTables::new();
            tables.push(entry_table(fields, had_content));
            root.insert(array, Item::ArrayOfTables(tables));
        }
        Some(Item::ArrayOfTables(tables)) => tables.push(entry_table(fields, true)),
        Some(Item::Value(Value::Array(values))) => {
            let mut inline = InlineTable::new();
            for (key, value) in fields {
                inline.insert(*key, Value::from(value.as_str()));
            }
            values.push(inline);
        }
        Some(_) => return Err(format!("`{array}` is not a list of tables, so an entry cannot be added to it")),
    }
    Ok(())
}

/// Adds a `[[forward]]` of a computer, with its ports as numbers: one for the port here is not made twice.
fn add_forward(doc: &mut DocumentMut, machine: &str, local: u16, remote: u16, label: Option<&str>) -> Result<(), String> {
    let had_content = doc.iter().next().is_some();
    let mut table = Table::new();
    let mut put = |key: &str, mut value: Value| {
        value.decor_mut().set_prefix(" ");
        table.insert(key, Item::Value(value));
    };
    put("name", Value::from(format!("{machine}:{local}")));
    put("machine", Value::from(machine));
    put("local", Value::from(i64::from(local)));
    // Left out when it is the same: what a person would write.
    if remote != local {
        put("remote", Value::from(i64::from(remote)));
    }
    if let Some(label) = label.map(str::trim).filter(|label| !label.is_empty()) {
        put("label", Value::from(label));
    }
    let root = doc.as_table_mut();
    match root.get_mut("forward") {
        None => {
            table.decor_mut().set_prefix(if had_content { "\n" } else { "" });
            let mut tables = ArrayOfTables::new();
            tables.push(table);
            root.insert("forward", Item::ArrayOfTables(tables));
        }
        Some(Item::ArrayOfTables(tables)) => {
            table.decor_mut().set_prefix("\n");
            tables.push(table);
        }
        Some(_) => return Err("`forward` is not a list of tables, so a forward cannot be added to it".to_string()),
    }
    Ok(())
}

/// Sets `key` in the entry of the list of tables `array` that is called `name`. The words of a name may be separated by
/// a space or a dash, as `config` makes them one word.
fn set_in_entry(doc: &mut DocumentMut, array: &str, name: &str, key: &str, value: Value) -> Result<(), String> {
    let word = |text: &str| text.split_whitespace().collect::<Vec<_>>().join("-").to_lowercase();
    let wanted = word(name);
    let table = match doc.as_table_mut().get_mut(array) {
        Some(Item::ArrayOfTables(tables)) => tables.iter_mut().find(|table| {
            table.get("name").and_then(Item::as_str).is_some_and(|one| word(one) == wanted)
        }),
        _ => None,
    };
    let Some(table) = table else {
        return Err(format!("no [[{array}]] in the config is called {name}"));
    };
    match table.get_mut(key) {
        // What is said after the old value on its line (a comment) stays.
        Some(old) => {
            let mut value = value;
            if let Some(before) = old.as_value() {
                *value.decor_mut() = before.decor().clone();
            }
            *old = Item::Value(value);
        }
        None => {
            let mut value = value;
            value.decor_mut().set_prefix(" ");
            table.insert(key, Item::Value(value));
        }
    }
    Ok(())
}

/// Takes the entries out of the list of tables `array` whose `key` is `value`.
/// A list with none left is taken out too, as if none had ever been.
fn remove_entries(doc: &mut DocumentMut, array: &str, key: &str, value: &str) {
    let root = doc.as_table_mut();
    let emptied = match root.get_mut(array) {
        Some(Item::ArrayOfTables(tables)) => {
            let mut at = 0;
            while at < tables.len() {
                if tables.get(at).and_then(|table| table.get(key)).and_then(Item::as_str) == Some(value) {
                    tables.remove(at);
                } else {
                    at += 1;
                }
            }
            tables.is_empty()
        }
        Some(Item::Value(Value::Array(values))) => {
            values.retain(|one| one.as_inline_table().and_then(|table| table.get(key)).and_then(Value::as_str) != Some(value));
            values.is_empty()
        }
        _ => false,
    };
    if emptied {
        root.remove(array);
    }
}

/// The list of words that is at the top of the file under `key`; made, when
/// there is none and `create` says so. `what` is what it holds, for what is
/// said when it is not a list.
fn list<'a>(doc: &'a mut DocumentMut, key: &str, what: &str, create: bool) -> Result<Option<&'a mut Array>, String> {
    if doc.as_table().get(key).is_none() {
        if !create {
            return Ok(None);
        }
        doc.as_table_mut().insert(key, Item::Value(Value::Array(Array::new())));
    }
    match doc.as_table_mut().get_mut(key).and_then(Item::as_array_mut) {
        Some(array) => Ok(Some(array)),
        None => Err(format!("`{key}` is not a list, so {what} cannot be added to it")),
    }
}

/// Puts a word in the list under `key`, unless it is there.
fn add_word(doc: &mut DocumentMut, key: &str, what: &str, word: &str) -> Result<(), String> {
    if let Some(list) = list(doc, key, what, true)?
        && !list.iter().any(|one| one.as_str() == Some(word))
    {
        list.push(word);
    }
    Ok(())
}

/// How a name is written in the list under `key`, each time: the words of the
/// list that are the name, whatever their letters are cased.
fn names_in(doc: &mut DocumentMut, key: &str, name: &str) -> Result<Vec<String>, String> {
    Ok(match list(doc, key, "an agent", false)? {
        Some(list) => list
            .iter()
            .filter_map(|one| one.as_str())
            .filter(|one| one.eq_ignore_ascii_case(name.trim()))
            .map(str::to_string)
            .collect(),
        None => Vec::new(),
    })
}

/// Takes a word out of the list under `key`. A list with none left is taken
/// out too, as if none had ever been.
fn remove_word(doc: &mut DocumentMut, key: &str, what: &str, word: &str) -> Result<(), String> {
    let emptied = match list(doc, key, what, false)? {
        Some(list) => {
            let first = list.iter().next().and_then(|one| one.as_str()).map(str::to_string);
            list.retain(|one| one.as_str() != Some(word));
            // What followed the first is first now: on a line of
            // its own list, it does not start with a space.
            if list.iter().next().and_then(|one| one.as_str()) != first.as_deref()
                && let Some(now) = list.iter_mut().next()
                && !now.decor().prefix().and_then(|prefix| prefix.as_str()).is_some_and(|prefix| prefix.contains('\n'))
            {
                now.decor_mut().set_prefix("");
            }
            list.is_empty()
        }
        None => false,
    };
    // None left: as if none had ever been.
    if emptied {
        doc.as_table_mut().remove(key);
    }
    Ok(())
}

/// What is said of a file that is not TOML: where, and what, in a line.
fn mistake(text: &str, error: &toml_edit::TomlError) -> String {
    let at = error.span().map_or(0, |span| span.start).min(text.len());
    let before = &text.as_bytes()[..at];
    let line = before.iter().filter(|byte| **byte == b'\n').count() + 1;
    let column = at - before.iter().rposition(|byte| *byte == b'\n').map_or(0, |end| end + 1) + 1;
    format!(
        "has a mistake at line {line}, column {column} ({}), which has to be put right first: it is left as it is",
        error.message()
    )
}

/// What the text of a config file comes to with the changes made, or why it
/// cannot be. A file that is only comments (which is what the template is)
/// keeps them where they are, and has what is set after them.
pub fn apply(text: &str, changes: &[Change]) -> Result<String, String> {
    let mut doc: DocumentMut = text.parse().map_err(|error: toml_edit::TomlError| mistake(text, &error))?;
    let comments_only = doc.iter().next().is_none();
    // Said before anything is set, so that it can be put first.
    let mut notes = if comments_only { doc.trailing().as_str().unwrap_or_default().to_string() } else { String::new() };
    if notes.trim().is_empty() {
        notes.clear();
    }
    if comments_only {
        doc.set_trailing("");
    }
    for change in changes {
        match change {
            Change::Set { table, key, value } => set(&mut doc, table, key, value.value())?,
            Change::AddProgram(program) => add_word(&mut doc, "agent_programs", "a program", program)?,
            Change::AddRoot(folder) => add_word(&mut doc, "project_roots", "a folder", folder)?,
            Change::RemoveRoot(folder) => remove_word(&mut doc, "project_roots", "a folder", folder)?,
            Change::AddAcp(name) => {
                // An agent is named as it is shown, however its letters are cased there.
                let said = names_in(&mut doc, "acp_agents", name)?;
                if said.is_empty() {
                    add_word(&mut doc, "acp_agents", "an agent", name)?;
                }
            }
            Change::RemoveAcp(name) => {
                for spelling in names_in(&mut doc, "acp_agents", name)? {
                    remove_word(&mut doc, "acp_agents", "an agent", &spelling)?;
                }
            }
            Change::AddOwnScreen(name) => {
                let said = names_in(&mut doc, "own_screen_agents", name)?;
                if said.is_empty() {
                    add_word(&mut doc, "own_screen_agents", "an agent", name)?;
                }
            }
            Change::RemoveOwnScreen(name) => {
                for spelling in names_in(&mut doc, "own_screen_agents", name)? {
                    remove_word(&mut doc, "own_screen_agents", "an agent", &spelling)?;
                }
            }
            Change::AddEntry { array, fields } => add_entry(&mut doc, array, fields)?,
            Change::RemoveEntry { array, key, value } => remove_entries(&mut doc, array, key, value),
            Change::RemoveProgram(program) => remove_word(&mut doc, "agent_programs", "a program", program)?,
            Change::FollowTools(level) => {
                let on = doc.as_table().get("chat_tools").and_then(Item::as_str).is_some_and(|now| now != "none");
                if on {
                    set(&mut doc, "", "chat_tools", Value::from(*level))?;
                }
            }
            Change::SetInEntry { array, name, key, value } => set_in_entry(&mut doc, array, name, key, value.value())?,
            Change::AddForward { machine, local, remote, label } => add_forward(&mut doc, machine, *local, *remote, label.as_deref())?,
            Change::AddAcpAgent { name, command, args, env, cwd } => add_acp_agent(&mut doc, name, command, args, env, cwd.as_deref())?,
        }
    }
    let mut after = doc.to_string();
    if comments_only {
        let mut first = notes;
        if !first.is_empty() && !first.ends_with('\n') {
            first.push('\n');
        }
        if !first.is_empty() && !after.is_empty() && !first.ends_with("\n\n") {
            first.push('\n');
        }
        after = first + after.trim_start_matches('\n');
    }
    if !after.is_empty() && !after.ends_with('\n') {
        after.push('\n');
    }
    // What is written must be a config that is read: a change that leaves
    // none is not made.
    Config::parse(&after).map_err(|error| format!("would not be a config that Cursio can read after the change ({error})"))?;
    Ok(after)
}

/// Changes the file at `path` (made, from the template, if there is none). The
/// file as it was is kept beside it the first time; where a link points is
/// written, rather than the link.
pub fn save_in(path: &Path, changes: &[Change]) -> Result<Wrote, String> {
    // A device or a folder is not a config: it is not written over.
    if let Ok(metadata) = std::fs::metadata(path)
        && !metadata.is_file()
    {
        return Err(format!("{} is not a file, so nothing is written to it", path.display()));
    }
    install::rewrite_keeping_first(path, |before| {
        let text = before.unwrap_or(config::TEMPLATE);
        let after = apply(text, changes)?;
        Ok((after != text).then_some(after))
    })
}

/// The same, to the config file Cursio reads.
pub fn save(changes: &[Change]) -> Result<Wrote, String> {
    save_in(&config::config_path(), changes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set_bool(table: &'static str, key: &'static str, on: bool) -> Change {
        Change::Set { table, key, value: Setting::Bool(on) }
    }

    #[test]
    fn a_scheme_and_the_glass_are_written_where_they_are_and_the_rest_is_left() {
        let mine = "# my look\ntheme = \"light\"  # I like it so\n\n[font]\nsize = 14\n";
        let after = apply(mine, &Pick::Theme(config::ThemeChoice::Scheme("nord")).changes()).unwrap();
        assert!(after.starts_with("# my look\n"), "{after}");
        assert!(after.contains("theme = \"nord\"  # I like it so"), "{after}");
        assert!(after.contains("[font]\nsize = 14"), "{after}");
        let after = apply(&after, &Pick::Glass(true).changes()).unwrap();
        assert!(after.contains("glass = true"), "{after}");
        assert!(after.find("theme").unwrap() < after.find("[font]").unwrap(), "the new key is above the tables: {after}");
        let config = Config::parse(&after).unwrap();
        assert_eq!(config.theme, config::ThemeChoice::Scheme("nord"));
        assert!(config.glass);
        // And off again, in the same place.
        let off = apply(&after, &Pick::Glass(false).changes()).unwrap();
        assert!(off.contains("glass = false") && !Config::parse(&off).unwrap().glass, "{off}");
    }

    fn lines(text: &str) -> Vec<&str> {
        text.lines().collect()
    }

    const SAMPLE: &str = "# my own settings\ntheme = \"dark\"  # I like it so\n\n# the font\n[font]\nsize = 14 # points\nfamily = \"Menlo\"\n\n[terminal]\n# history\nscrollback = 5000\n";

    #[test]
    fn a_key_that_is_there_is_changed_and_its_comment_stays() {
        let after = apply(SAMPLE, &[Change::Set { table: "font", key: "size", value: Setting::Int(16) }]).unwrap();
        assert_eq!(
            after,
            SAMPLE.replace("size = 14 # points", "size = 16 # points"),
            "only the number changed"
        );
        let after = apply(SAMPLE, &[Change::Set { table: "", key: "theme", value: Setting::Text("light".into()) }]).unwrap();
        assert!(after.contains("theme = \"light\"  # I like it so"), "{after}");
        assert_eq!(Config::parse(&after).unwrap().font.size, 14.0);
    }

    #[test]
    fn a_key_that_is_not_there_is_added_to_its_table() {
        let after = apply(SAMPLE, &[set_bool("terminal", "copy_on_select", false)]).unwrap();
        assert!(after.contains("[terminal]\n# history\nscrollback = 5000\ncopy_on_select = false"), "{after}");
        assert!(!Config::parse(&after).unwrap().terminal.copy_on_select);
        // Everything that was there still is, in its place.
        for line in lines(SAMPLE) {
            assert!(after.lines().any(|kept| kept == line), "{line:?} went");
        }
    }

    #[test]
    fn a_table_that_is_not_there_is_made_at_the_end_and_apart() {
        let after = apply(SAMPLE, &[Change::Set { table: "rail", key: "undo", value: Setting::Float(3.0) }]).unwrap();
        assert!(after.ends_with("scrollback = 5000\n\n[rail]\nundo = 3.0\n"), "{after}");
        assert_eq!(Config::parse(&after).unwrap().rail.undo, 3.0);
        // A table that is written inline is set in, not replaced.
        let inline = apply("rail = { show = \"never\" }\n", &[Change::Set { table: "rail", key: "undo", value: Setting::Float(1.0) }]).unwrap();
        let config = Config::parse(&inline).unwrap();
        assert_eq!((config.rail.undo, config.rail.show), (1.0, config::RailShow::Never), "{inline}");
    }

    #[test]
    fn a_key_at_the_top_is_before_the_tables() {
        let after = apply("[font]\nsize = 14\n", &[Change::Set { table: "", key: "theme", value: Setting::Text("dark".into()) }]).unwrap();
        let theme = after.find("theme").unwrap();
        let font = after.find("[font]").unwrap();
        assert!(theme < font, "{after}");
        assert_eq!(Config::parse(&after).unwrap().theme, config::ThemeChoice::Dark);
    }

    #[test]
    fn the_template_keeps_its_words_and_what_is_set_comes_after_them() {
        let after = apply(
            config::TEMPLATE,
            &[
                Change::Set { table: "", key: "theme", value: Setting::Text("dark".into()) },
                set_bool("terminal", "copy_on_select", false),
                Change::Set { table: "rail", key: "show", value: Setting::Text("always".into()) },
            ],
        )
        .unwrap();
        // Every line of the template is there, in the same order, before what was set.
        let template: Vec<&str> = lines(config::TEMPLATE);
        let kept: Vec<&str> = lines(&after).into_iter().take(template.len()).collect();
        assert_eq!(kept, template);
        let tail = &after[config::TEMPLATE.len()..];
        assert!(tail.contains("theme = \"dark\""), "{tail}");
        assert!(tail.find("theme").unwrap() < tail.find("[terminal]").unwrap(), "{tail}");
        let config = Config::parse(&after).unwrap();
        assert!(!config.terminal.copy_on_select);
        assert_eq!(config.rail.show, config::RailShow::Always);
        assert_eq!(config.theme, config::ThemeChoice::Dark);
    }

    #[test]
    fn programs_are_added_once_and_taken_out_again() {
        let after = apply(SAMPLE, &[Change::AddProgram("my-agent".into())]).unwrap();
        assert!(after.starts_with("# my own settings\ntheme = \"dark\"  # I like it so\nagent_programs = [\"my-agent\"]\n"), "{after}");
        let again = apply(&after, &[Change::AddProgram("my-agent".into()), Change::AddProgram("other".into())]).unwrap();
        assert!(again.contains("agent_programs = [\"my-agent\", \"other\"]"), "{again}");
        assert_eq!(Config::parse(&again).unwrap().agent_programs, vec!["my-agent", "other"]);
        let less = apply(&again, &[Change::RemoveProgram("my-agent".into())]).unwrap();
        assert_eq!(Config::parse(&less).unwrap().agent_programs, vec!["other"]);
        // The last one takes the list with it.
        let none = apply(&less, &[Change::RemoveProgram("other".into()), Change::RemoveProgram("never-there".into())]).unwrap();
        assert!(!none.contains("agent_programs"), "{none}");
        assert_eq!(none, SAMPLE);
    }

    #[test]
    fn a_file_that_is_not_toml_or_not_what_it_should_be_is_left_alone() {
        let broken = "theme = \"dark\nfont = 3\n";
        let error = apply(broken, &[set_bool("terminal", "copy_on_select", false)]).unwrap_err();
        assert!(error.contains("put right first"), "{error}");
        assert!(error.contains("line 1"), "{error}");
        assert!(!error.contains('\n'), "one line: {error}");
        // With two, it names the one the parser met first: the shape of the file before the words in it, so not always the upper.
        let error = apply("theme = \"dark\nfont = [\n", &[set_bool("terminal", "copy_on_select", false)]).unwrap_err();
        assert!(error.contains("line 1") || error.contains("line 2"), "{error}");
        // Where it is, on a later line.
        let error = apply("theme = \"dark\"\n\n[terminal\ncopy_on_select = true\n", &[set_bool("terminal", "visual_bell", false)]).unwrap_err();
        assert!(error.contains("line 3, column 10") || error.contains("line 3, column 11"), "{error}");
        // A table that is something else.
        let error = apply("rail = 3\n", &[Change::Set { table: "rail", key: "undo", value: Setting::Float(1.0) }]).unwrap_err();
        assert!(error.contains("not a table"), "{error}");
        let error = apply("agent_programs = 3\n", &[Change::AddProgram("x".into())]).unwrap_err();
        assert!(error.contains("not a list"), "{error}");
        // A change that makes a config that cannot be read is not made.
        let error = apply("", &[Change::Set { table: "rail", key: "show", value: Setting::Text("sometimes".into()) }]).unwrap_err();
        assert!(error.contains("can read"), "{error}");
    }

    #[test]
    fn the_first_program_can_go_without_leaving_a_space_in_front() {
        let text = "agent_programs = [\"a\", \"b\", \"c\"]\n";
        let after = apply(text, &[Change::RemoveProgram("a".into())]).unwrap();
        assert_eq!(after, "agent_programs = [\"b\", \"c\"]\n");
        let after = apply(text, &[Change::RemoveProgram("b".into())]).unwrap();
        assert_eq!(after, "agent_programs = [\"a\", \"c\"]\n");
        // A list that is written over lines stays as it is written.
        let long = "agent_programs = [\n  \"a\",\n  \"b\",\n]\n";
        let after = apply(long, &[Change::RemoveProgram("a".into())]).unwrap();
        assert_eq!(after, "agent_programs = [\n  \"b\",\n]\n");
    }

    #[test]
    fn a_file_with_nothing_in_it_is_not_left_with_blank_lines_in_front() {
        for empty in ["", "\n", "\n\n  \n"] {
            let after = apply(empty, &[Change::AddProgram("my-agent".into())]).unwrap();
            assert_eq!(after, "agent_programs = [\"my-agent\"]\n");
        }
    }

    #[test]
    fn nothing_changes_when_nothing_is_to_change() {
        assert_eq!(apply(SAMPLE, &[]).unwrap(), SAMPLE);
        let same = apply(SAMPLE, &[Change::Set { table: "font", key: "family", value: Setting::Text("Menlo".into()) }]).unwrap();
        assert_eq!(same, SAMPLE);
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_file_is_written_whole_and_the_first_one_is_kept() {
        let dir = folder("edit-save");
        let path = dir.join("config.toml");
        std::fs::write(&path, SAMPLE).unwrap();
        save_in(&path, &[set_bool("terminal", "copy_on_select", false)]).unwrap();
        let first = std::fs::read_to_string(&path).unwrap();
        assert!(first.contains("copy_on_select = false"));
        let backup = install::backup_path(&path);
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), SAMPLE);
        // A second change does not replace the copy of the file as it was.
        save_in(&path, &[Change::Set { table: "rail", key: "undo", value: Setting::Float(4.0) }]).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("undo = 4.0"));
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), SAMPLE);
        // No change, no write.
        let before = std::fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(save_in(&path, &[]).unwrap(), Wrote::Nothing);
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn where_there_is_no_file_the_template_is_made_with_the_change_in_it() {
        let dir = folder("edit-new");
        let path = dir.join("cursio").join("config.toml");
        save_in(&path, &[set_bool("terminal", "copy_on_select", false)]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# Cursio settings."), "{text}");
        assert!(!Config::parse(&text).unwrap().terminal.copy_on_select);
        assert!(!install::backup_path(&path).exists(), "there was nothing to keep");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_pick_of_the_settings_is_read_back_as_what_was_picked() {
        use config::{RailShow, RailSide, ThemeChoice};
        let picks = [
            Pick::Theme(ThemeChoice::Dark),
            Pick::FontSize(15.0),
            Pick::FontFamily("Monaco".to_string()),
            Pick::CopyOnSelect(false),
            Pick::OptionAsMeta(false),
            Pick::VisualBell(false),
            Pick::Suggest(false),
            Pick::TabMenu(false),
            Pick::HistoryAtOnce(false),
            Pick::HistoryFile("~/.cache/zsh/history".to_string()),
            Pick::Notifications(false),
            Pick::RailShow(RailShow::Always),
            Pick::RailSide(RailSide::Left),
            Pick::RailUndo(3.5),
            Pick::Tools(config::ToolsSet::Screen),
            Pick::Track("my-agent".to_string()),
            Pick::Scrollback(5000),
            Pick::AddProjectRoot("~/Projects".to_string()),
            Pick::AddProjectRoot("~/code".to_string()),
            Pick::AcpAgent("Cursor Agent".to_string(), true),
            Pick::AcpAgent("cursor agent".to_string(), true),
            Pick::AcpAgent("Gemini CLI".to_string(), true),
            Pick::NotifyCommands(true),
        ];
        // One after the other, as a window does it, on the template and on a file.
        for start in [config::TEMPLATE, SAMPLE] {
            let mut text = start.to_string();
            for pick in &picks {
                text = apply(&text, &pick.changes()).unwrap();
            }
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.theme, ThemeChoice::Dark);
            assert_eq!(config.font.size, 15.0);
            assert_eq!(config.font.family, "Monaco");
            assert!(!config.terminal.copy_on_select && !config.terminal.option_as_meta && !config.terminal.visual_bell);
            assert!(!config.terminal.suggest && !config.terminal.history_at_once && !config.terminal.tab_menu);
            assert_eq!(config.terminal.history_file, "~/.cache/zsh/history");
            assert!(config.terminal.notify_commands && config.terminal.command_blocks && config.terminal.shell_integration);
            assert!(!config.notifications.enabled);
            assert_eq!((config.rail.show, config.rail.side, config.rail.undo), (RailShow::Always, RailSide::Left, 3.5));
            assert_eq!(config.agent_programs, vec!["my-agent"]);
            assert_eq!(config.tools.set, config::ToolsSet::Screen);
            assert_eq!(config.terminal.scrollback, 5000);
            assert_eq!(config.project_roots, vec!["~/Projects", "~/code"]);
            assert_eq!(config.acp_agents, vec!["Cursor Agent", "Gemini CLI"], "an agent is in the list once");
            // And taken back, to what they were, and what is set stays one key.
            for pick in [
                Pick::Theme(ThemeChoice::Auto),
                Pick::RailUndo(0.0),
                Pick::Forget("my-agent".to_string()),
                Pick::HistoryFile(String::new()),
                Pick::ForgetProjectRoot("~/Projects".to_string()),
                // However it is cased in the file.
                Pick::AcpAgent("cursor AGENT".to_string(), false),
            ] {
                text = apply(&text, &pick.changes()).unwrap();
            }
            let config = Config::parse(&text).unwrap();
            assert_eq!((config.theme, config.rail.undo, config.agent_programs.len()), (ThemeChoice::Auto, 0.0, 0));
            assert_eq!(config.project_roots, vec!["~/code"], "a folder that is taken back is the only one that goes");
            assert_eq!(config.acp_agents, vec!["Gemini CLI"]);
            let none = apply(&text, &Pick::AcpAgent("Gemini CLI".to_string(), false).changes()).unwrap();
            assert!(none.lines().all(|line| !line.starts_with("acp_agents")), "none left, none written: {none}");
            let without = apply(&text, &Pick::ForgetProjectRoot("~/code".to_string()).changes()).unwrap();
            assert!(without.lines().all(|line| !line.starts_with("project_roots")), "none left, none written: {without}");
            assert_eq!(config.terminal.history_file, "", "a path that is taken back is none");
            // The key is set once; in the template, its comment is the other mention.
            assert_eq!(text.matches("copy_on_select").count(), if start == config::TEMPLATE { 2 } else { 1 }, "{text}");
        }
    }

    #[test]
    fn the_switch_for_the_saved_scrollback_writes_the_lines_kept_or_none() {
        for start in [config::TEMPLATE, SAMPLE, ""] {
            let off = apply(start, &Pick::ScrollbackSaved(false).changes()).unwrap();
            assert_eq!(Config::parse(&off).unwrap().terminal.scrollback_saved, 0, "{off}");
            let on = apply(&off, &Pick::ScrollbackSaved(true).changes()).unwrap();
            assert_eq!(Config::parse(&on).unwrap().terminal.scrollback_saved, 5_000, "{on}");
            assert_eq!(on.lines().filter(|line| line.starts_with("scrollback_saved = ")).count(), 1, "{on}");
        }
    }

    #[test]
    fn the_switch_for_the_checkpoints_writes_the_key_that_turns_them_on_and_leaves_their_limits() {
        for start in [config::TEMPLATE, SAMPLE, ""] {
            let on = apply(start, &Pick::Checkpoints(true).changes()).unwrap();
            let config = Config::parse(&on).unwrap();
            assert!(config.checkpoints, "{on}");
            assert_eq!(on.lines().filter(|line| line.starts_with("checkpoints = ")).count(), 1, "{on}");
            let off = apply(&on, &Pick::Checkpoints(false).changes()).unwrap();
            assert!(!Config::parse(&off).unwrap().checkpoints, "{off}");
            assert_eq!(off.lines().filter(|line| line.starts_with("checkpoints = ")).count(), 1, "{off}");
        }
        // What a person wrote for the limits stays where it is.
        let own = apply("checkpoints_max_files = 1000\ncheckpoints_max_mib = 64\n", &Pick::Checkpoints(true).changes()).unwrap();
        let config = Config::parse(&own).unwrap();
        assert_eq!((config.checkpoints, config.checkpoints_max_files, config.checkpoints_max_mib), (true, Some(1000), Some(64)), "{own}");
    }

    #[test]
    fn the_switch_for_the_dock_badge_writes_its_key_once_and_it_is_read_back() {
        // A file that does not say has the badge on.
        assert!(Config::parse(SAMPLE).unwrap().dock_badge());
        for start in [config::TEMPLATE, SAMPLE, ""] {
            let off = apply(start, &Pick::DockBadge(false).changes()).unwrap();
            assert!(!Config::parse(&off).unwrap().dock_badge(), "{off}");
            assert_eq!(off.lines().filter(|line| line.starts_with("dock_badge = ")).count(), 1, "{off}");
            let on = apply(&off, &Pick::DockBadge(true).changes()).unwrap();
            assert!(Config::parse(&on).unwrap().dock_badge(), "{on}");
            assert_eq!(on.lines().filter(|line| line.starts_with("dock_badge = ")).count(), 1, "{on}");
        }
    }

    #[test]
    fn the_font_picks_are_keys_of_the_font_table_and_are_read_back() {
        for start in [config::TEMPLATE, SAMPLE, ""] {
            let mut text = start.to_string();
            for pick in [
                Pick::FontFallback(vec!["Symbols Nerd Font Mono".to_string(), "Apple Color Emoji".to_string()]),
                Pick::FontLigatures(true),
                Pick::FontLineHeight(1.15),
                Pick::FontWeight(config::FontWeight::Light),
            ] {
                text = apply(&text, &pick.changes()).unwrap();
            }
            let font = Config::parse(&text).unwrap().font;
            assert_eq!(font.fallback, Some(vec!["Symbols Nerd Font Mono".to_string(), "Apple Color Emoji".to_string()]), "{text}");
            assert_eq!((font.ligatures, font.line_height, font.weight), (Some(true), 1.15, config::FontWeight::Light), "{text}");
            // Each is one key, and the others of the table are as they were.
            for key in ["fallback", "ligatures", "line_height", "weight"] {
                assert_eq!(text.lines().filter(|line| line.starts_with(&format!("{key} = "))).count(), 1, "{key} in {text}");
            }
            assert_eq!(font.size, Config::parse(start).unwrap().font.size);
            // None at all is `[]`, which is not the same as leaving it out.
            let none = apply(&text, &Pick::FontFallback(Vec::new()).changes()).unwrap();
            assert_eq!(Config::parse(&none).unwrap().font.fallback, Some(Vec::new()), "{none}");
        }
    }

    #[test]
    fn the_switch_for_the_chats_is_a_key_that_follows_the_tools_page_only_while_it_is_on() {
        use config::{ChatTools, ToolsSet};
        let keys = |text: &str| text.lines().filter(|line| line.starts_with("chat_tools")).count();
        for start in [config::TEMPLATE, SAMPLE] {
            assert_eq!(Config::parse(start).unwrap().chat_tools, ChatTools::None, "off is what a file does not say");
            // A choice on the page, with the switch off, does not turn it on, nor write the key.
            let chosen = apply(start, &Pick::Tools(ToolsSet::Look).changes()).unwrap();
            assert_eq!((Config::parse(&chosen).unwrap().tools.set, keys(&chosen)), (ToolsSet::Look, 0), "{chosen}");
            // On is the level that goes with what the page has chosen.
            let mut text = apply(&chosen, &Pick::ChatTools(ChatTools::of(ToolsSet::Look)).changes()).unwrap();
            assert!(text.lines().any(|line| line == "chat_tools = \"read\""), "{text}");
            assert_eq!(Config::parse(&text).unwrap().chat_tools, ChatTools::Read);
            // While it is on, what the page chooses is what the chats are given.
            for (set, level) in [(ToolsSet::Screen, ChatTools::All), (ToolsSet::Panes, ChatTools::Panes), (ToolsSet::Look, ChatTools::Read)] {
                text = apply(&text, &Pick::Tools(set).changes()).unwrap();
                let config = Config::parse(&text).unwrap();
                assert_eq!((config.tools.set, config.chat_tools), (set, level), "{text}");
            }
            // Off is `none`, and the page's choice does not turn it on again.
            text = apply(&text, &Pick::ChatTools(ChatTools::None).changes()).unwrap();
            text = apply(&text, &Pick::Tools(ToolsSet::Screen).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!((config.tools.set, config.chat_tools), (ToolsSet::Screen, ChatTools::None), "{text}");
            // One key, however often it was turned over; what the file said besides is where it was.
            assert_eq!(keys(&text), 1, "{text}");
            if start == SAMPLE {
                assert!(text.starts_with("# my own settings\ntheme = \"dark\"  # I like it so\n"), "{text}");
                assert!(text.contains("# the font\n[font]\nsize = 14 # points\n"), "{text}");
            }
        }
        // A comment after the key stays when it follows the page.
        let after = apply("chat_tools = \"panes\"  # for the chats\n[tools]\nset = \"panes\"\n", &Pick::Tools(ToolsSet::Look).changes()).unwrap();
        assert_eq!(after, "chat_tools = \"read\"  # for the chats\n[tools]\nset = \"look\"\n");
    }

    #[test]
    fn a_number_is_written_as_it_was_picked() {
        let text = apply("", &Pick::RailUndo(0.3).changes()).unwrap();
        assert!(text.contains("undo = 0.3\n"), "{text}");
        let text = apply("", &Pick::FontSize(13.0).changes()).unwrap();
        assert!(text.contains("size = 13\n"), "{text}");
        let text = apply("", &Pick::FontSize(13.5).changes()).unwrap();
        assert!(text.contains("size = 13.5\n"), "{text}");
    }

    #[test]
    fn a_device_or_a_folder_is_not_written_over() {
        for path in ["/dev/null", "/tmp"] {
            let error = save_in(Path::new(path), &[set_bool("terminal", "visual_bell", false)]).unwrap_err();
            assert!(error.contains("is not a file"), "{error}");
        }
    }

    #[test]
    fn a_link_is_followed_and_a_broken_file_is_not_touched() {
        let dir = folder("edit-link");
        let real = dir.join("dotfiles").join("cursio.toml");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, SAMPLE).unwrap();
        let link = dir.join("config.toml");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        save_in(&link, &[set_bool("terminal", "copy_on_select", false)]).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link is still a link");
        assert!(std::fs::read_to_string(&real).unwrap().contains("copy_on_select = false"));

        let broken = dir.join("broken.toml");
        std::fs::write(&broken, "theme = \"dark\nfont = [\n").unwrap();
        let error = save_in(&broken, &[set_bool("terminal", "copy_on_select", false)]).unwrap_err();
        assert!(error.contains("broken.toml") && error.contains("put right first"), "{error}");
        assert_eq!(std::fs::read_to_string(&broken).unwrap(), "theme = \"dark\nfont = [\n");
        assert!(!install::backup_path(&broken).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn agents(text: &str) -> Vec<(String, String)> {
        Config::parse(text).unwrap().agents.into_iter().map(|one| (one.name, one.command)).collect()
    }

    fn mine(name: &str, command: &str) -> Pick {
        Pick::AddAgent { name: name.into(), command: command.into() }
    }

    #[test]
    fn an_agent_is_added_as_a_table_and_taken_out_again() {
        let after = apply(SAMPLE, &mine("Mine", "mine --fast").changes()).unwrap();
        assert!(after.starts_with(SAMPLE), "what was there stays as it was:\n{after}");
        assert!(after.ends_with("\n[[agents]]\nname = \"Mine\"\ncommand = \"mine --fast\"\n"), "{after}");
        assert_eq!(agents(&after), vec![("Mine".to_string(), "mine --fast".to_string())]);

        let more = apply(&after, &mine("Other", "other").changes()).unwrap();
        assert_eq!(agents(&more).len(), 2);
        assert!(more.contains("\n\n[[agents]]\nname = \"Other\""), "{more}");

        let less = apply(&more, &Pick::ForgetAgent("Mine".into()).changes()).unwrap();
        assert_eq!(agents(&less), vec![("Other".to_string(), "other".to_string())]);
        assert!(less.starts_with(SAMPLE.trim_end()), "{less}");

        // None left: as if none had ever been.
        let none = apply(&less, &Pick::ForgetAgent("Other".into()).changes()).unwrap();
        assert!(!none.contains("agents"), "{none}");
        assert_eq!(none.trim_end(), SAMPLE.trim_end());
    }

    #[test]
    fn a_forward_is_added_with_its_ports_as_numbers_switched_and_taken_out_with_only_its_own_lines() {
        let before = format!("{SAMPLE}\n[[machine]]\nname = \"box\"\nhost = \"me@box\"\n");
        let add = |text: &str, local, remote, label: Option<&str>| {
            apply(text, &Pick::AddForward { machine: "box".into(), local, remote, label: label.map(str::to_string) }.changes()).unwrap()
        };
        let after = add(&before, 3000, 3000, Some("web"));
        assert!(after.contains("[[forward]]\nname = \"box:3000\"\nmachine = \"box\"\nlocal = 3000\nlabel = \"web\""), "{after}");
        assert!(!after.contains("remote"), "the same port is not written twice: {after}");
        let after = add(&after, 8081, 80, None);
        let config = Config::parse(&after).unwrap();
        let ports: Vec<(u16, u16, bool, Option<&str>)> =
            config.forwards.iter().map(|one| (one.local, one.remote, one.on, one.label.as_deref())).collect();
        assert_eq!(ports, [(3000, 3000, true, Some("web")), (8081, 80, true, None)], "{after}");
        assert_eq!(config.forwards_of("BOX").len(), 2);
        assert!(after.starts_with(SAMPLE), "what was written is where it was");
        // Switched off, it stays written down; on again.
        let off = apply(&after, &Pick::ForwardOn("box:3000".into(), false).changes()).unwrap();
        assert!(off.contains("on = false") && !Config::parse(&off).unwrap().forwards[0].on, "{off}");
        assert!(Config::parse(&apply(&off, &Pick::ForwardOn("box:3000".into(), true).changes()).unwrap()).unwrap().forwards[0].on);
        // Taken out, only its own lines go.
        let less = apply(&after, &Pick::ForgetForward("box:3000".into()).changes()).unwrap();
        assert_eq!(Config::parse(&less).unwrap().forwards.len(), 1);
        assert!(less.contains("[[machine]]") && less.contains("8081"), "{less}");
        // A computer that is forgotten takes its forwards along; another's stay.
        let gone = apply(&after, &Pick::ForgetMachine("box".into()).changes()).unwrap();
        assert!(!gone.contains("forward") && !gone.contains("[[machine]]"), "{gone}");
        // A forward of the file that is written by hand is read: ports as digits, one port left out.
        let by_hand = "[[forward]]\nmachine = \"box\"\nlocal = \"4000\"\n[[forward]]\nmachine = \"box\"\nlocal = 4000\n";
        let config = Config::parse(by_hand).unwrap();
        assert_eq!(config.forwards.len(), 1, "one port here is one forward");
        assert_eq!((config.forwards[0].remote, config.forwards[0].name.as_str()), (4000, "box:4000"));
        // A port that is not one is told, and not made.
        assert!(Config::parse("[[forward]]\nmachine = \"box\"\nlocal = 70000\n").is_err());
        assert!(Config::parse("[[forward]]\nmachine = \"box\"\nlocal = 3000\nremote = 0\n").is_err());
    }

    fn machines(text: &str) -> Vec<(String, String)> {
        Config::parse(text).unwrap().machines.into_iter().map(|one| (one.name, one.host)).collect()
    }

    #[test]
    fn a_machine_is_added_as_a_table_and_taken_out_with_only_its_own_lines() {
        let before = format!(
            "{SAMPLE}\n# my box, with a port of its own\n[[machine]]\nname = \"box\"\nhost = \"me@box\"\nssh_args = [\"-p\", \"2222\"]\n"
        );
        let after = apply(&before, &Pick::AddMachine { name: "mini".into(), host: "me@mini.local".into() }.changes()).unwrap();
        assert!(after.starts_with(&before), "what was there stays as it was:\n{after}");
        assert_eq!(machines(&after), vec![("box".into(), "me@box".into()), ("mini".into(), "me@mini.local".into())]);
        let config = Config::parse(&after).unwrap();
        assert_eq!(config.machines[0].ssh_args, ["-p", "2222"], "its options are not lost");

        let less = apply(&after, &Pick::ForgetMachine("mini".into()).changes()).unwrap();
        assert_eq!(machines(&less), vec![("box".into(), "me@box".into())]);
        assert!(less.contains("# my box, with a port of its own"), "{less}");
        assert!(less.contains("ssh_args = [\"-p\", \"2222\"]"), "{less}");
        // A name that is not there leaves the file as it was.
        assert_eq!(apply(&after, &Pick::ForgetMachine("nothing".into()).changes()).unwrap(), after);
        // None left: as if none had ever been.
        let none = apply(&less, &Pick::ForgetMachine("box".into()).changes()).unwrap();
        assert!(!none.contains("machine"), "{none}");
    }

    #[test]
    fn a_machine_is_watched_with_one_key_in_its_own_table_and_nothing_else_moves() {
        let before = format!(
            "{SAMPLE}\n[[machine]]\nname = \"box\"\nhost = \"me@box\"\n# the other one\n[[machine]]\nname = \"mini\"\nhost = \"me@mini\"\nssh_args = [\"-p\", \"2222\"]\n"
        );
        let on = apply(&before, &Pick::WatchMachine("mini".into(), true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert_eq!(config.machines.iter().map(|one| one.watch).collect::<Vec<_>>(), [false, true], "{on}");
        assert_eq!(config.machines[1].ssh_args, ["-p", "2222"], "its options are not lost");
        assert!(on.contains("# the other one"), "{on}");
        let off = apply(&on, &Pick::WatchMachine("mini".into(), false).changes()).unwrap();
        assert_eq!(Config::parse(&off).unwrap().machines.iter().map(|one| one.watch).collect::<Vec<_>>(), [false, false]);
        // A name that is not there is no change, and says so.
        assert!(apply(&before, &Pick::WatchMachine("nothing".into(), true).changes()).unwrap_err().contains("nothing"));
    }

    #[test]
    fn the_layout_of_the_tabs_is_one_key_at_the_top_and_nothing_else_moves() {
        let text = "# mine\ntheme = \"dark\"\n\n[font]\nsize = 14\n";
        let vertical = apply(text, &Pick::Tabs(config::TabsLayout::Vertical).changes()).unwrap();
        assert_eq!(Config::parse(&vertical).unwrap().tabs, config::TabsLayout::Vertical);
        assert!(vertical.contains("# mine") && vertical.contains("size = 14"), "{vertical}");
        let back = apply(&vertical, &Pick::Tabs(config::TabsLayout::Horizontal).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().tabs, config::TabsLayout::Horizontal);
    }

    #[test]
    fn the_size_and_the_density_of_the_interface_are_keys_at_the_top_and_nothing_else_moves() {
        let text = "# mine\ntheme = \"dark\"\n\n[font]\nsize = 14\n";
        let bigger = apply(text, &Pick::UiScale(125).changes()).unwrap();
        assert_eq!(Config::parse(&bigger).unwrap().ui_scale, config::UiScale(125));
        assert!(bigger.contains("# mine") && bigger.contains("size = 14") && bigger.contains("ui_scale = 125"), "{bigger}");
        // Another number is a step of the range, as the file would read it.
        let odd = apply(text, &Pick::UiScale(300).changes()).unwrap();
        assert_eq!(Config::parse(&odd).unwrap().ui_scale, config::UiScale(140));
        let tight = apply(&bigger, &Pick::Density(config::Density::Compact).changes()).unwrap();
        assert_eq!(Config::parse(&tight).unwrap().density, config::Density::Compact);
        assert_eq!(Config::parse(&tight).unwrap().ui_scale, config::UiScale(125));
        let back = apply(&tight, &Pick::Density(config::Density::Comfortable).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().density, config::Density::Comfortable);
    }

    #[test]
    fn the_look_of_the_agent_icons_is_one_key_at_the_top_and_nothing_else_moves() {
        let text = "# mine\ntheme = \"dark\"\n\n[font]\nsize = 14\n";
        for icons in [config::AgentIcons::Brand, config::AgentIcons::Colour, config::AgentIcons::Plain] {
            let after = apply(text, &Pick::AgentIcons(icons).changes()).unwrap();
            assert_eq!(Config::parse(&after).unwrap().agent_icons, icons);
            assert!(after.contains("# mine") && after.contains("size = 14") && after.contains("theme = \"dark\""), "{after}");
            assert!(after.lines().any(|line| line == format!("agent_icons = \"{}\"", icons.word())), "{after}");
        }
    }

    #[test]
    fn the_facts_a_tab_shows_are_a_list_of_words_at_the_top_and_nothing_else_moves() {
        use crate::facts::{Fact, Shown};
        let text = "# mine\ntheme = \"dark\"\n\n[font]\nsize = 14\n";
        let shown = Shown::default().with(Fact::Ports, true);
        let after = apply(text, &Pick::TabFacts(shown).changes()).unwrap();
        assert!(after.lines().any(|line| line == "tab_facts = [\"branch\", \"ports\", \"last\"]"), "{after}");
        assert!(after.contains("# mine") && after.contains("size = 14") && after.contains("theme = \"dark\""), "{after}");
        assert_eq!(Config::parse(&after).unwrap().tab_facts, shown);
        // Switched off one by one, to the empty list, which is a choice of its own; and changed again, in place.
        let none = apply(&after, &Pick::TabFacts(Shown::none()).changes()).unwrap();
        assert!(none.lines().any(|line| line == "tab_facts = []"), "{none}");
        assert_eq!(Config::parse(&none).unwrap().tab_facts, Shown::none());
        assert_eq!(none.matches("tab_facts").count(), 1, "{none}");
    }

    #[test]
    fn an_agent_is_added_to_a_list_that_is_written_in_a_line() {
        let text = "agents = [{ name = \"A\", command = \"a\" }]\ntheme = \"dark\"\n";
        let after = apply(text, &mine("B", "b -x").changes()).unwrap();
        assert_eq!(agents(&after), vec![("A".into(), "a".into()), ("B".into(), "b -x".into())]);
        assert!(after.contains("theme = \"dark\""), "{after}");
        let less = apply(&after, &Pick::ForgetAgent("A".into()).changes()).unwrap();
        assert_eq!(agents(&less), vec![("B".into(), "b -x".into())]);
        let none = apply(&less, &Pick::ForgetAgent("B".into()).changes()).unwrap();
        assert!(!none.contains("agents"), "{none}");
        // A name that is not there leaves the file as it was.
        assert_eq!(apply(text, &Pick::ForgetAgent("Z".into()).changes()).unwrap(), text);
    }

    #[test]
    fn what_is_in_the_file_for_an_agent_is_not_mistaken() {
        // A name that needs quoting is written so that it reads back.
        let after = apply("", &mine("Quote \" and \\ slash", "run \"it\"").changes()).unwrap();
        assert_eq!(agents(&after), vec![("Quote \" and \\ slash".to_string(), "run \"it\"".to_string())]);
        // Something that is not a list of tables is not written over.
        let error = apply("agents = 3\n", &mine("A", "a").changes()).unwrap_err();
        assert!(error.contains("not a list of tables"), "{error}");
    }

    #[test]
    fn a_shortcut_is_set_or_turned_off() {
        let on = apply("", &Pick::Shortcut(Shortcut::Window, Some("ctrl-alt-j".into())).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert!(config.hotkey.enabled && config.hotkey.key == "ctrl-alt-j", "{on}");

        let off = apply(&on, &Pick::Shortcut(Shortcut::Window, None).changes()).unwrap();
        let config = Config::parse(&off).unwrap();
        assert!(!config.hotkey.enabled && config.hotkey.key == "ctrl-alt-j", "the key is kept for later:\n{off}");

        let rail = apply("", &Pick::Shortcut(Shortcut::Agents, Some("ctrl-alt-k".into())).changes()).unwrap();
        assert_eq!(Config::parse(&rail).unwrap().rail.key, "ctrl-alt-k");
        let none = apply(&rail, &Pick::Shortcut(Shortcut::Agents, None).changes()).unwrap();
        assert_eq!(Config::parse(&none).unwrap().rail.key, "");

        let voice = apply("", &Pick::Shortcut(Shortcut::Dictation, Some("ctrl-alt-d".into())).changes()).unwrap();
        let config = Config::parse(&voice).unwrap();
        assert!(config.voice.enabled && config.voice.key == "ctrl-alt-d", "{voice}");

        // The key for the agent that waits longest is a key at the top of the file, and none is an empty one.
        let waiting = apply("[font]\nsize = 14\n", &Pick::Shortcut(Shortcut::NextWaiting, Some("ctrl-alt-n".into())).changes()).unwrap();
        assert_eq!(Config::parse(&waiting).unwrap().next_waiting, "ctrl-alt-n", "{waiting}");
        assert_eq!(Config::parse(&waiting).unwrap().font.size, 14.0, "{waiting}");
        let gone = apply(&waiting, &Pick::Shortcut(Shortcut::NextWaiting, None).changes()).unwrap();
        assert_eq!(Config::parse(&gone).unwrap().next_waiting, "", "{gone}");
    }

    #[test]
    fn dictation_and_notification_details_are_set_where_they_are_read() {
        let picks = [
            Pick::MenuBarIcon(false),
            Pick::Dictation(true),
            Pick::DictationMode(config::VoiceMode::Toggle),
            Pick::DictationSend(true),
            Pick::DictationOnDevice(true),
            Pick::DictationLanguage("ru-RU".into()),
            Pick::NotifyBell(false),
            Pick::NotifyPrograms(false),
            Pick::NotifyFinished(30),
            Pick::NotifyQuiet(0),
        ];
        let changes: Vec<Change> = picks.iter().flat_map(Pick::changes).collect();
        let config = Config::parse(&apply("", &changes).unwrap()).unwrap();
        assert!(!config.menubar.icon);
        assert!(config.voice.enabled && config.voice.send && config.voice.on_device);
        assert_eq!(config.voice.mode, config::VoiceMode::Toggle);
        assert_eq!(config.voice.language, "ru-RU");
        assert!(!config.notifications.bell && !config.notifications.programs);
        assert_eq!(config.notifications.finished_after, 30);
        assert_eq!(config.notifications.agent_idle, 0);
    }

    #[test]
    fn a_schedule_is_switched_off_where_it_is_written_and_nothing_else_moves() {
        let text = "# mine\n[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nenabled = true # on\n\n[[schedule]]\nname = \"tests\"\nwhen = \"every 30m\"\ncommand = \"cargo test\"\n";
        let off = |name: &str, on: bool| Change::SetInEntry { array: "schedule", name: name.into(), key: "enabled", value: Setting::Bool(on) };
        let after = apply(text, &[off("Nightly", false)]).unwrap();
        assert_eq!(after, text.replace("enabled = true # on", "enabled = false # on"), "the comment on its line stays");
        // A key that is not there yet is added to its entry only.
        let after = apply(text, &[off("tests", false)]).unwrap();
        let config = Config::parse(&after).unwrap();
        assert_eq!(config.schedules.list.iter().map(|one| one.enabled).collect::<Vec<_>>(), [true, false]);
        assert!(after.starts_with("# mine\n"));
        let error = apply(text, &[off("nope", false)]).unwrap_err();
        assert!(error.contains("no [[schedule]] in the config is called nope"), "{error}");
    }

    #[test]
    fn the_switch_of_a_schedule_in_the_settings_is_the_change_the_command_line_makes() {
        let text = "[[schedule]]\nname = \"tests\"\nwhen = \"every 30m\"\ncommand = \"cargo test\"\n";
        let by_the_command = Change::SetInEntry { array: "schedule", name: "tests".into(), key: "enabled", value: Setting::Bool(false) };
        assert_eq!(apply(text, &Pick::ScheduleEnabled("tests".into(), false).changes()).unwrap(), apply(text, &[by_the_command]).unwrap());
        let on = apply(text, &Pick::ScheduleEnabled("tests".into(), true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().schedules.list[0].enabled);
    }

    #[test]
    fn a_chat_agent_of_the_users_own_is_written_as_a_table_with_names_of_variables_and_taken_out_again() {
        let mine = "# mine\ntheme = \"light\"  # so\n";
        let add = |name: &str, command: &str, args: &[&str], env: &[&str]| {
            Pick::AddAcpAgent {
                name: name.into(),
                command: command.into(),
                args: args.iter().map(|word| word.to_string()).collect(),
                env: env.iter().map(|word| word.to_string()).collect(),
            }
            .changes()
        };
        let first = apply(mine, &add("My Agent", "/opt/my-agent", &["--acp", "--model", "fast one"], &["MY_KEY"])).unwrap();
        assert!(first.starts_with("# mine\ntheme = \"light\"  # so\n"), "{first}");
        assert!(first.contains("[[acp_agent]]\nname = \"My Agent\"\ncommand = \"/opt/my-agent\"\nargs = [\"--acp\", \"--model\", \"fast one\"]\nenv = [\"MY_KEY\"]\n"), "{first}");
        let both = apply(&first, &add("Plain", "plain-agent", &[], &[])).unwrap();
        let config = Config::parse(&both).unwrap();
        assert_eq!(config.own_acp.len(), 2);
        assert_eq!(config.own_acp[0].args, ["--acp", "--model", "fast one"]);
        assert_eq!(config.own_acp[0].env, ["MY_KEY"]);
        assert!(config.own_acp[1].args.is_empty() && config.own_acp[1].env.is_empty(), "nothing is written for what is empty: {both}");
        assert!(both.contains("\n\n[[acp_agent]]\nname = \"Plain\"\ncommand = \"plain-agent\"\n"), "{both}");
        // One of that name (however its letters are) is a refusal, and the file is as it was.
        let error = apply(&both, &add("my agent", "other", &[], &[])).unwrap_err();
        assert!(error.contains("is in the config already"), "{error}");
        // The one that is the default is named by a key at the top, and an empty name says none.
        let named = apply(&both, &Pick::DefaultChatAgent("Plain".into()).changes()).unwrap();
        assert_eq!(Config::parse(&named).unwrap().default_chat_agent.as_deref(), Some("Plain"), "{named}");
        // Taken out, only its own lines go; the last one out takes the list with it.
        let less = apply(&both, &Pick::ForgetAcpAgent("My Agent".into()).changes()).unwrap();
        assert_eq!(Config::parse(&less).unwrap().own_acp.len(), 1, "{less}");
        assert!(!less.contains("MY_KEY") && less.contains("Plain"), "{less}");
        let none = apply(&less, &Pick::ForgetAcpAgent("Plain".into()).changes()).unwrap();
        assert!(!none.contains("acp_agent") && none.starts_with("# mine\n"), "{none}");
        // What is not a list of tables is not written over.
        assert!(apply("acp_agent = 3\n", &add("x", "y", &[], &[])).is_err());
    }
}
