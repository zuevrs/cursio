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

// Calling a computer of the list by another name: its entry, and every place of the file that names it.
mod rename;
#[cfg(test)]
mod rename_tests;
#[cfg(test)]
mod restore_newer_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod included_tests;
// What the writer holds up as one name is what the reader holds up: a schedule is not written under a name that the reader takes for another one's.
#[cfg(test)]
mod names_folded_tests;
// A new schedule says the zone and the Computer that it is given; a change leaves the ones that its entry has.
#[cfg(test)]
mod schedule_zone_tests;
// A Save of an Automation that was opened on an entry is held to that entry at the write: the file is asked in the turn of the write, and a window's copy of it can be a second older.
#[cfg(test)]
mod schedule_fence_tests;
// An entry is found by its name as the reader holds the name up: what changes an entry by its name does not compare in a way of its own.
#[cfg(test)]
mod entry_names_tests;
#[cfg(test)]
mod list_words_tests;
#[cfg(test)]
mod former_names_tests;
#[cfg(test)]
mod older_name_tests;
#[cfg(test)]
mod forward_names_tests;
#[cfg(test)]
mod plugin_choice_tests;
// The table of every variant of `Pick` that one value says (b4922), and the test that holds it to the enum and to the config.
#[cfg(test)]
mod pick_table;
#[cfg(test)]
mod pick_table_tests;
// The corrected words of dictation (`[[voice_term]]`): the page of Settings and the offer after a correction write them.
mod voice_terms;
#[cfg(test)]
mod voice_term_tests;
#[cfg(test)]
mod top_of_file_tests;
// A write that switches an Automation on after it was off leaves the mark that a server which starts later goes on from.
#[cfg(test)]
mod switch_mark_tests;
// The Computers that a Manager may put new work on (`[[orchestration.computer]]`): Settings, Computers, allows one, sets its workers and folders, and takes it back.
mod computer_work;
#[cfg(test)]
mod computer_work_tests;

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

    pub fn from_json(value: &serde_json::Value) -> Option<Self> {
        match value {
            serde_json::Value::Bool(b) => Some(Setting::Bool(*b)),
            serde_json::Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    Some(Setting::Int(i))
                } else {
                    n.as_f64().map(Setting::Float)
                }
            }
            serde_json::Value::String(s) => Some(Setting::Text(s.clone())),
            serde_json::Value::Array(items) => {
                let mut words = Vec::with_capacity(items.len());
                for item in items {
                    words.push(item.as_str()?.to_string());
                }
                Some(Setting::List(words))
            }
            _ => None,
        }
    }
}

/// What the form of a schedule writes: the keys it knows. A key it does not know (`max_minutes`, `enabled`, and `tz` and
/// `machine` of an entry that is changed) is never written or changed by it, so a schedule that is changed in the window keeps
/// whatever else its entry says. A key that is `None` (or only spaces) is not in the entry: it is left out of a new one and taken out of an old one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScheduleFields {
    pub name: String,
    pub when: String,
    /// Where a command or an agent starts.
    pub project: Option<String>,
    pub agent: Option<String>,
    /// What the agent is asked once it has come up.
    pub prompt: Option<String>,
    pub command: Option<String>,
    /// The free check that is asked before a run that starts by itself (`only_if`): the run goes on only if it prints something.
    pub only_if: Option<String>,
    /// One line of what the Automation is for (`about`).
    pub about: Option<String>,
    /// A run that is due while the one before it goes on waits for it (`on_overlap = "queue"`), and is skipped otherwise.
    pub queue: bool,
    /// The zone that its times are on, by name (`Europe/Berlin`): for a NEW entry only, which has this computer's clock where there is none. A change leaves the zone that the entry has.
    pub tz: Option<String>,
    /// The Computer that a NEW entry runs on, by name: this one where there is none. A change leaves the Computer that the entry has.
    pub machine: Option<String>,
}

impl ScheduleFields {
    /// The keys of the form as an entry says them, which is what a form that was opened on this entry shows, and what a Save of it is held to (`Change::UpdateScheduleFrom`). The zone and the Computer are
    /// not here: a change never writes them, so what they say is no business of a Save.
    pub fn of_entry(entry: &config::ScheduleConfig) -> ScheduleFields {
        ScheduleFields {
            name: config::rig_word(&entry.name),
            when: entry.when.trim().to_string(),
            project: entry.project_dir().and_then(held_word),
            agent: entry.agent_name().and_then(held_word),
            prompt: entry.prompt_text().and_then(held_word),
            command: entry.command_text().and_then(held_word),
            only_if: entry.only_if_text().and_then(held_word),
            about: entry.about_text().and_then(held_word),
            queue: entry.on_overlap == config::Overlap::Queue,
            tz: None,
            machine: None,
        }
    }
}

/// A word of an entry as a Save is held to it (`Change::UpdateScheduleFrom`): without the spaces at its ends, none where it says nothing, and with one kind of line end, so that the reader of the config and
/// the editor of the file, which can read a file that was saved with CRLF in two ways, still call the same words the same.
fn held_word(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.replace("\r\n", "\n"))
}

/// Where an Automation stands when a change asked against another state of it found it moved (`Change::UpdateScheduleFrom`): the entry as the reader of the config takes it, or none where
/// there is none of that name any more (it was taken out, or called another name, or says what the reader leaves out). It is what a form needs to show what happened without reading the file itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub now: Option<config::ScheduleConfig>,
}

/// Why a write of the config file was not made: the words that say it, and, for a change that found an Automation moved, where it stands now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotWritten {
    pub words: String,
    pub moved: Option<Moved>,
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
    /// Sets `chat_tools` to this level when the key is written in the file and is not `none` (when the key is absent,
    /// `Config::chat_tools` follows `tools.set` by itself; when it is `none`, what is off stays off).
    FollowTools(&'static str),
    /// In the `[[array]]` entry whose `name` is `name` (however its words are separated), sets `key`: a schedule is
    /// switched off, or on, where it is written, with what is said around it left as it is.
    SetInEntry { array: &'static str, name: String, key: &'static str, value: Setting },
    /// Adds a `[[forward]]` of a computer: its ports are numbers in the file, and its name is the computer and the port here.
    AddForward { machine: String, local: u16, remote: u16, label: Option<String> },
    /// Adds an `[[acp_agent]]`, an agent of the user's own that Cursio chats with: its program, its words, and the NAMES of the
    /// variables it reads (never their values). One of that name that is there already is a refusal, and the file is left as it is.
    AddAcpAgent { name: String, command: String, args: Vec<String>, env: Vec<String>, cwd: Option<String> },
    /// Adds a `[[schedule]]`, as the last of them, with the zone and the Computer that `fields` name where it names them. One that the config's reader would not keep (a name that is taken or too long,
    /// a `when` that is not a schedule, nothing to start) is a refusal that says why, and the file is left as it is.
    AddSchedule(ScheduleFields),
    /// Changes the `[[schedule]]` that is called `name` to say these keys: its comments, and what it says besides (its time zone,
    /// computer, limit, and whether it is on) stay as they are. A refusal as for `AddSchedule`.
    UpdateSchedule { name: String, fields: ScheduleFields },
    /// `UpdateSchedule` for a change that was made against what the entry said at a time, `was`: it is written only while the entry still says that (the keys of the form: when, agent, command, folder,
    /// prompt, check, what it is for, what it does on an overlap), and it is told by the file as it is now, in the same turn as the write, not by any copy of it that could be a second old. An entry that
    /// says something else, or is not there any more, is a refusal that writes nothing and says where it stands (`NotWritten::moved`); a rename of the entry by the case of its letters is no change, and
    /// neither is a move of the entry in the file, or what it says that the form does not know.
    UpdateScheduleFrom { name: String, was: ScheduleFields, fields: ScheduleFields },
    /// Takes the `[[schedule]]` that is called `name` out, with the comment that stands over it; the last one takes the list with it.
    RemoveSchedule(String),
    /// Turns a plugin on or off: a plugin of the person's own folder is added to or taken out of `[plugins] enabled` (and, when turned on, out of `disabled`);
    /// one that comes with the app is on unless `[plugins] disabled` names it (`set_included_plugin_in_doc`).
    SetPluginEnabled { id: String, enabled: bool },
    /// Sets a key in `[plugin.<id>]`.
    SetPluginSetting { id: String, key: String, value: Setting },
    /// Sets a key for ONE project, in `[projects."FOLDER"]` (and `[projects."FOLDER".notifications]` where `table` says so): only a key that
    /// may differ (`config::project::ALLOWED`) is ever written. What is said around it, and what else the table says, stays.
    SetForProject { folder: String, table: &'static str, key: &'static str, value: Setting },
    /// Takes a key out of the project's table, so that the project follows the general one again; a table that is left with nothing in it goes
    /// with it, and so does `[projects]` when it is the last.
    ResetForProject { folder: String, table: &'static str, key: &'static str },
    /// Sets one word of what a new Thread of an agent starts with, in `[agent_start.AGENT]` (`model`, `effort`, `mode`, or `tools`): the table of the agent, and
    /// `[agent_start]` above it, are made where they are not there yet. What is said around the key, and what else the table says, stays.
    SetForAgent { agent: &'static str, key: &'static str, value: Setting },
    /// Takes one word out of `[agent_start.AGENT]`, so that the agent chooses it again; a table that is left with nothing in it goes with it, and so does `[agent_start]`
    /// when it is the last.
    ResetForAgent { agent: &'static str, key: &'static str },
    /// Takes `key` out of `[table]` (the top of the file when the table is empty), with the comment that stands over it; a table that has
    /// nothing left goes with it. A key that is not there is left as it is. What stands at the very top of the file before its first thing (a note, the comments of the template) is the
    /// file's and not the comment of that thing, so it stays when that thing goes.
    Unset { table: &'static str, key: &'static str },
    /// Takes every key out of `[table]` except the ones whose name begins with one of `keep`, with the comment that stands over each; a table that
    /// has nothing left goes with it. The row `Restore all defaults` takes `[keys]` out this way and leaves the entries that type a key and the
    /// ones that turn a key mode on or off.
    ClearExcept { table: &'static str, keep: &'static [&'static str] },
    /// Takes everything the file says of a plugin out: its id in `[plugins] enabled` and its `[plugin.<id>]` table, with the comment that stands over
    /// it (`[plugin]` goes when it has nothing else in it). What else the file says stays as it is, and a plugin that is not named is left as it is.
    ForgetPlugin(String),
    /// Calls the `[[machine]]` named `from` by the name `to`, and every place that names it follows: its `[[forward]]` entries (their `machine`, and the `name` that begins with it),
    /// the `machine` of a `[[schedule]]`, and its place in `machine_order` and in `computers_disconnected`. What else its entry says (the host, `watch`, a comment) stays. A computer that is not there, or a name that
    /// another computer has, is no change and is told why.
    RenameMachine { from: String, to: String },
    /// Takes the computer called so out of the list of the disconnected (`computers_disconnected`, b4147), found as the file finds a computer: the blanks and the capitals round a name tell
    /// no two apart. A list with none left is taken out of the file, as if none had been, and a file that has no such list, or one that is not a list, is left as it is. The removal of a
    /// computer sends it, so that a computer added later under the same name is not born disconnected.
    RemoveDisconnected(String),
    /// Adds, changes or takes away one entry of the corrected words of dictation, `[[voice_term]]`, held to the rule that the reader of the file holds (`voice_terms::TermEdit`).
    VoiceTerm(voice_terms::TermEdit),
    /// Sets what is given of a Computer that a Manager may put new work on (`[[orchestration.computer]]`, `computer_work`): how many workers there may be at once (`0` takes it back and leaves the entry
    /// written down) and the folders there that hold clones of projects. A Computer with no entry gets one, as the last, with no workers where none is given; what is not given is not touched.
    SetComputerForWork { name: String, workers: Option<u32>, folders: Option<Vec<String>> },
    /// Takes every entry of the Computer called so out of `[[orchestration.computer]]`: the removal of a Computer sends it, so that what is put under its name later is not allowed by an entry left behind.
    DropComputerForWork(String),
}

/// What the id of an entry of `[keys]` that types a key begins with (`keymap::send`): it names a key and no command, so putting every command's keys
/// back leaves it as it is.
pub const SEND_PREFIX: &str = "send-";

/// What the id of an entry of `[keys]` that turns a key mode on or off begins with (`keymap::modes`): `key-mode:NAME` and `key-mode-leave`. They name
/// no command either, and the modes they reach are in `[[key_mode]]`, which putting the keys back does not touch, so they stay too.
pub const KEY_MODE_PREFIX: &str = "key-mode";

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
    /// Opens the quick-entry bar.
    QuickEntry,
    /// Takes a picture of the window in front, of any app, onto the line of the Thread that has the focus (`[capture]`, b2604). Its well writes the key only: whether the
    /// capture is on is the switch's (`Pick::CaptureWindow`), and an empty key is no key.
    Capture,
    /// Shows the Quick Terminal over whatever app is in front, and puts it away again (`[quick_terminal]`). Its well writes the key only: whether the panel is on is the switch's
    /// (`Pick::QuickTerminal`), and an empty key is no key (the palette still shows it).
    QuickTerminal,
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
    /// The three shortcuts that work from any program (Show Cursio, Answer agents, Quick Entry), all on or all off: the switch that a PC's Shortcuts page has, where none
    /// of them is set until it says on (`config::SHOW_KEY`). On puts the keys of `config` in the file; off turns the three off.
    PcKeys(bool),
    MenuBarIcon(bool),
    /// The row `Show app icon` of a Mac's General page: the Dock, the menu bar, or both. It writes the two keys of `[menubar]` that the word comes to, `icon` and `dock`
    /// (`ShowAppIcon::keys`); a PC has no Dock, and its row is the switch above.
    AppIcon(config::ShowAppIcon),
    Dictation(bool),
    DictationMode(config::VoiceMode),
    DictationSend(bool),
    DictationSendWords(Vec<String>),
    DictationOnDevice(bool),
    /// The sound of a dictation that failed is held in memory for two minutes, to be heard again on this computer (`voice.keep_failed`).
    DictationKeepFailed(bool),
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
    /// Whether a Thread tells its agent where it runs (`client_prompt`, b1544): on, or off.
    ClientPrompt(bool),
    /// The tabs along the top of the window, or down its left side.
    Tabs(config::TabsLayout),
    /// Whether the agents that were started outside Cursio are taken in and shown on the rail.
    RailOutside(bool),
    /// Whether Ctrl-Opt-1 to Ctrl-Opt-9 open the card of the first nine tiles of the rail.
    RailTileKeys(bool),
    /// Whether the trackpad taps for a pull of the rail: where it comes to the point that counts, and at the pin and the unpin.
    RailHaptics(bool),
    /// Whether the rail comes out of its rest for a few seconds when an agent finishes or asks.
    RailPeeks(config::RailPeeks),
    /// How the marks of agents are drawn: a quiet tile with the logo in the text's colour, or the same tile with the logo in the agent's own colours. A file that
    /// says an older word (`brand`, `tile`, `cards`) is read as the second and keeps its word until a person picks a look here.
    AgentIcons(config::AgentIcons),
    /// Which facts a tab says of itself (`tab_facts`).
    TabFacts(crate::facts::Shown),
    /// How big the interface is, in per cent (85 to 140 in steps of 5).
    UiScale(u32),
    /// How big the text of the sidebar's rows is, in points (`sidebar_text_size`, 11 to 15); none is the system's size, which takes the key out of the file.
    SidebarTextSize(Option<u32>),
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
    /// The face of the family that the text is set in (`font.style`), by its name; the empty name takes the key out, and the stroke weight decides again.
    FontStyle(String),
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
    /// A profile (`[[profile]]`, build150): a named way to start an agent, as the Profiles card of the Agents page adds it. Only the words that were
    /// given are written; the agent is the key of one of the cards.
    AddProfile { name: String, agent: String, model: Option<String>, effort: Option<String>, mode: Option<String>, when_to_use: Option<String> },
    /// The `[[profile]]` of that name taken out of the file.
    ForgetProfile(String),
    /// The agent that New Chat starts, by its name; an empty name is none (the first that is ready).
    DefaultChatAgent(String),
    /// Whether the Dock icon carries the number of agents that ask for the user (`dock_badge`, which is on unless it says `false`).
    DockBadge(bool),
    /// Whether a tab of the Browser is made by itself when an agent opens a page (`browser_panel`).
    BrowserPanel(config::BrowserPanel),
    /// The browser that agents use, as a person chose it (`browser_path`): the program of a Chromium or, on a Mac, its app. Empty takes the key out, and
    /// Cursio looks for one again.
    BrowserPath(String),
    /// A schedule made in the window: a `[[schedule]]` is added.
    AddSchedule(ScheduleFields),
    /// The schedule of that name changed in the window.
    UpdateSchedule { name: String, fields: ScheduleFields },
    /// The schedule of that name changed in the window, from the entry as the form was opened on it (`was`): the file is written only while the entry still says that (`Change::UpdateScheduleFrom`).
    UpdateScheduleFrom { name: String, was: ScheduleFields, fields: ScheduleFields },
    /// The schedule of that name taken out of the file.
    ForgetSchedule(String),
    /// Whether an agent in a pane may start other agents at all (`[orchestration] enabled`).
    AgentsMayStartAgents(bool),
    /// How many levels down agents may start agents: 1 is an agent and the ones it started, no more (`[orchestration] max_depth`).
    AgentLevels(u32),
    /// How many helpers one agent may have at work at once, the finished ones not counted (`[orchestration] max_children`).
    AgentsEach(u32),
    /// Where a helper opens: in a tab of its own under its Manager's row, or beside the Manager in its tab (`[orchestration] helpers_open`).
    HelpersOpen(config::HelpersOpen),
    /// How long the tab of a helper that has finished stays before the window closes it (`[orchestration] helpers_close`).
    HelpersClose(config::HelpersClose),
    /// What a plain click on the icon in the menu bar opens (`menubar_click`).
    MenubarClick(config::MenubarClick),
    /// Whether agents that were running in the panes are resumed in their sessions when Cursio opens with a new session server.
    ResumeAgents(bool),
    /// Whether the start-of-session hook tells an agent in a Cursio pane where it is and what it can do (`tell_agents`).
    TellAgents(bool),
    /// The editor that "Open in Editor" means, by its word: `cursor`, `zed` or `vscode` (`editor`).
    Editor(String),
    /// The editor that a kind of file opens in, by the key of the kind (`rust`, `markdown`, ...) and the word of the editor (`editor_kinds.KIND`). The word is as `Editor` has it, and Auto (or a blank)
    /// takes the key out: the kind is then the one editor's again.
    EditorKind(&'static str, String),
    /// Whether an agent may bring a tab to the front of the window (`agents_may_focus`).
    AgentsMayFocus(bool),
    /// Whether a zsh, bash or fish that Cursio starts is made to say where its prompts and commands are (`terminal.shell_integration`):
    /// it is read when a shell starts, so a shell that is running keeps what it began with.
    ShellIntegration(bool),
    /// Whether a pane marks each command in its margin, with how it ended and what can be done with it (`terminal.command_blocks`).
    CommandBlocks(bool),
    /// Whether `Insert recent path...` also lists the paths that the commands that were run named (`terminal.recent_paths`).
    RecentPaths(bool),
    /// Whether the session server keeps a tape of each pane that an agent is in (`terminal.pane_tape`).
    PaneTape(bool),
    /// Whether the prompt of a command that has run is folded to one line (`terminal.transient_prompts`).
    TransientPrompts(bool),
    /// Whether a program in a pane may put text on the clipboard (`clipboard_osc52`: it may write, or it may not; reading is never allowed).
    ClipboardOsc52(config::ClipboardOsc52),
    /// Whether text in a pane whose colour is too close to its background is lifted to a gentle contrast floor (`terminal.terminal_min_contrast`).
    TerminalMinContrast(bool),
    /// Whether pasting two or more lines when bracketed paste is off asks for confirmation first (`terminal.paste_confirm`).
    PasteConfirm(bool),
    /// How long a Thread is quiet before its agent is let go of (`thread_sleep`: `30m` unless the file says otherwise).
    ThreadSleep(config::ThreadSleep),
    /// Whether `Update` on the row of an agent presses Return after the line it types (`agent_update_return`: off unless the file says so).
    AgentUpdateReturn(bool),
    /// Which releases the look reads (`update_channel`: `stable` unless the file says `preview`).
    UpdateChannel(config::UpdateChannel),
    /// The shape of the cursor of a pane: what the program asks for, or one that stays whatever it asks (`terminal.cursor_shape`).
    CursorShape(config::CursorShapeSetting),
    /// Whether the cursor of a pane blinks: never, always, or when the program asks (`terminal.cursor_blink`).
    CursorBlink(config::CursorBlink),
    /// Whether a blinking cursor fades and does not switch (`terminal.cursor_fade`).
    CursorFade(bool),
    /// Whether a cursor that jumped leaves a short trail of fading cells (`terminal.cursor_trail`: off unless the file says on).
    CursorTrail(bool),
    /// The look of that trail: the cells, or one of the named looks (`terminal.cursor_trail_style`: the cells unless the file says another). The switch is not touched.
    CursorTrailStyle(config::TrailStyle),
    /// Whether a cursor that is drawn solid has a soft glow behind it, which flashes when the keyboard comes to the pane (`terminal.cursor_glow`: off unless the file says on).
    CursorGlow(bool),
    /// Whether a cursor that moves goes from its cell to the next in a smooth move (`terminal.cursor_glide`: off unless the file says on).
    CursorGlide(bool),
    /// Whether Secure Keyboard Entry is on all the time while Cursio has the keyboard (`secure_keyboard_entry`: off unless the file says it is on).
    SecureKeyboardEntry(bool),
    /// Whether Secure Keyboard Entry comes on by itself while a pane waits for a password (`auto_secure_input`: on unless the file says not).
    AutoSecureInput(bool),
    /// Whether the one search finds a message by the words said in the Threads (`search_threads_mb`: on at the default size unless the file
    /// says `0`; off writes `0`, and on writes the default size again).
    SearchThreads(bool),
    /// Whether the banner of an agent that waits has buttons: Open, and Allow and Deny for a short permission
    /// (`notifications.banner_buttons`: on unless the file says not).
    NotifyButtons(bool),
    /// Whether a Thread that stopped for its agent's limit is told of when the limit resets (`notifications.limit_reset`: on unless the
    /// file says not).
    NotifyLimitReset(bool),
    /// Whether the tone of the Sound cells stays quiet while a Focus of the Mac is on (`notifications.focus_mute`: on unless the file says not).
    NotifyFocusMute(bool),
    /// Whether the Mac's idle sleep is stopped while an agent works (`keep_awake`: `off` or `while_working`).
    KeepAwake(config::KeepAwake),
    /// Whether a pane moves by the pixel under a trackpad and glides the steps of a wheel (`terminal.smooth_scroll`: off unless the file says on).
    SmoothScroll(bool),
    /// Whether a pane that is pulled past the end of its history, or past the live screen, gives a little and springs back
    /// (`terminal.overscroll`: off unless the file says on).
    Overscroll(bool),
    /// How far a wheel and a trackpad move a pane for the same turn: one of the five steps of `config::SCROLL_SPEED_STEPS` (`terminal.scroll_speed`).
    ScrollSpeed(f32),
    /// Whether a pane on another computer shows what is typed at once, dim and underlined, while the link is slow
    /// (`terminal.remote_echo`: on unless the file says not).
    RemoteEcho(bool),
    /// The chords of these commands, each by the command's id: the list it has now (an empty list is no key at all), or none for a
    /// command that goes back to the chords Cursio gives it, whose line is taken out of `[keys]`.
    Keys(Vec<(&'static str, Option<Vec<String>>)>),
    /// Every command back to the keys Cursio gives it: `[keys]` is taken out of the file, but for the entries that type a key (`send-ctrl-u`),
    /// which no command has to go back to.
    KeysRestore,
    /// The key that opens a chain of two (`keymap_prefix`), or none to turn chains off.
    KeymapPrefix(Option<String>),
    /// Whether the note at the start of a session and the built-in skill ask an agent to name its own tab (`agents_name_tabs`: off
    /// unless the file says on). The window also puts the line into the skill that is in the library, or takes it out (`follow_name_tabs`).
    AgentsNameTabs(bool),
    /// The master switch of remote control (`remote_control`: on unless the file says off): off shuts `agents_may_focus`, `[orchestration]
    /// enabled` and the level of a Thread's tools together, and writes none of their keys (`Config::settled`).
    RemoteControl(bool),
    /// How wide a pane's cell is drawn: a share of the font's width, or points more or less (`font.cell_width`).
    FontCellWidth(config::CellWidth),
    /// The room at the two sides of the text of a pane, in points: 0 to 48, usually 10 (`terminal.padding_x`; the older `terminal.padding`
    /// is left in the file as it is, and is read for what these two do not say).
    TerminalPaddingX(f32),
    /// The room under the last row of the text of a pane, in points: 0 to 48, usually 6 (`terminal.padding_y`).
    TerminalPaddingY(f32),
    /// The room round the text of a pane back to the usual one: the two keys and the older `terminal.padding` are taken out of the file.
    TerminalPaddingReset,
    /// When the bar over a pane's history is drawn (`terminal.scrollbar`).
    TerminalScrollbar(config::ScrollbarSetting),
    /// Whether the padding and the head of a pane take the colour of a program that paints its whole screen in one
    /// (`terminal.match_program_background`: off unless the file says on).
    MatchProgramBackground(bool),
    /// Whether the head of a pane takes that colour with the padding (`terminal.match_program_head`: on unless the file says off).
    MatchProgramHead(bool),
    /// What the band round the cells of a pane is painted with: the pane's own colour or the colours of the edge cells carried out into it
    /// (`terminal.padding_colour`).
    PaddingColour(config::PaddingColour),
    /// Whether the corners of a selection are round (`terminal.selection_round`: off unless the file says on).
    SelectionRound(bool),
    /// The colour of a selection's fill, `#rrggbb` (`terminal.selection_bg`); none takes the key out of the file, which is the look's own.
    SelectionBg(Option<config::ColourSetting>),
    /// The colour of selected text (`terminal.selection_fg`), as the fill's.
    SelectionFg(Option<config::ColourSetting>),
    /// Whether a selection takes the cells' own colours, each cell reversed (`terminal.selection_reverse`: off unless the file says on).
    SelectionReverse(bool),
    /// The look that `theme = "auto"` wears while the system is light (`theme_light`); `auto` takes the key out, which is Cursio's own look.
    ThemeLight(config::ThemeChoice),
    /// The same for a dark system (`theme_dark`).
    ThemeDark(config::ThemeChoice),
    /// The program that a new Terminal pane runs in place of the login shell (`terminal_command`); empty takes the key out.
    TerminalCommand(String),
    /// How tall the head of a pane is and how much room it keeps (`pane_style`).
    PaneStyle(config::PaneStyle),
    /// When the head of a pane is drawn (`pane_head`).
    PaneHead(config::PaneHeadShows),
    /// Whether the buttons of a pane's head stay in sight, faint, while the pointer is elsewhere (`pane_buttons_at_rest`).
    PaneButtonsAtRest(bool),
    /// What stands behind the Threads (`thread_background`): one of the two (the field of glyphs, the plain ground) or the key of a plugin's scene.
    ThreadBackground(config::ThreadBackground),
    /// Which buttons of the bar over the panes are hidden (`bar_buttons_hidden`): the ids as `chrome_buttons::Hidden::written` says them; `None`
    /// takes the key out, so that the calm set answers again.
    BarButtons(Option<Vec<String>>),
    /// The same for the head of a pane (`pane_buttons_hidden`).
    PaneButtons(Option<Vec<String>>),
    /// Which Option key sends Alt (`terminal.option_as_meta`): `alt` and `special` are written as the yes and no that every Cursio reads, the
    /// others as their word.
    OptionKey(config::OptionKey),
    /// The time, in milliseconds, that a blinking cursor is lit and then dark (`terminal.cursor_blink_interval`): the one fact of the blink's speed. The older word of the speed
    /// (`terminal.cursor_blink_speed`) is taken out of the file with it, or the number would change nothing (his A1163d, "the same thing twice").
    CursorBlinkInterval(u32),
    /// Whether the cells that were copied light up for a moment (`terminal.copy_flash`: on unless the file says not).
    CopyFlash(bool),
    /// What a tab and the head of a pane are called while a program sets a title of its own (`terminal.tab_title`).
    TabTitle(config::TabTitle),
    /// Whether text that a program coloured with 24 bits or from the 256-colour table is drawn in the nearest of the theme's sixteen
    /// (`terminal.force_palette`: off unless the file says it is on).
    ForcePalette(bool),
    /// Whether the panes of a tab are made even whenever one opens or closes (`autobalance_panes`: off unless the file says on).
    AutobalancePanes(bool),
    /// Which part of a pane that does not have the keyboard fades (`fade_inactive`).
    FadeInactive(crate::config::FadeInactive),
    /// How much of a faded pane is taken away (`fade_amount`).
    FadeAmount(f32),
    /// Whether every pane fades while the window is not in front (`fade_window_inactive`).
    FadeWindowInactive(bool),
    /// The colour of the line round the pane that has the keyboard (`focus_border_color`).
    FocusBorderColor(crate::config::FocusBorderColor),
    /// How thick that line is (`focus_border_strength`).
    FocusBorderStrength(crate::config::FocusBorderStrength),
    /// How that line goes from one pane to the next (`focus_border_animation`).
    FocusBorderAnimation(crate::config::FocusBorderAnimation),
    /// Whether the line round the pane that has the keyboard is drawn at all (`focus_border`).
    FocusBorder(bool),
    /// How much of its own colour that line is drawn with (`focus_border_opacity`).
    FocusBorderOpacity(f32),
    /// What the panes of a tab stand on (`pane_surface`).
    PaneSurface(crate::config::PaneSurface),
    /// How far the lines of a sheet go (`sheet_lines`).
    SheetLines(crate::config::SheetLines),
    /// Which way the lines of a sheet are pushed from the surface (`sheet_line_tone`).
    SheetLineTone(crate::config::SheetLineTone),
    /// Whether a pane gets the keyboard when the pointer moves over it (`focus_follows_mouse`).
    FocusFollowsMouse(bool),
    /// What a new tab opens (`new_tab`: a Thread unless the file says `terminal`; the row `New tab opens` of the General page).
    NewTab(config::NewTabOpens),
    /// What a Thread shows of the agent's work, and how it sets the calls (`thread_calls`: `grouped` unless the file says otherwise; the row `What a Thread shows of the work` of the Agents page). It is the one key
    /// of three rows that said one thing (his A1163d: `Show thinking`, `Calls in a Thread` and `Hide calls`), so a pick takes the older `show_thoughts` and `hide_calls` out of the file.
    ThreadCalls(config::ThreadCalls),
    /// Which key sends a message from the field of a Thread (`send_with`: Return unless the file says `command-return`; the row `Send a message with` of the Agents page).
    SendWith(config::SendWith),
    /// What the key that sends does while the agent works (`send_while_working`: `queue` unless the file says `steer`; the row `While the agent works` of the Agents page).
    SendWhileWorking(config::SendWhileWorking),
    /// What `Send now` on a message that waits does while the agent works (`queue_send_now`: `interrupt` unless the file says `steer`; the row `Send now on a waiting message` of the Agents page).
    QueueSendNow(config::QueueSendNow),
    /// How wide the column of a Thread is at most (`thread_width`: `normal` unless the file says otherwise; the row `Thread width` of the Agents page).
    ThreadWidth(config::ThreadWidth),
    /// Whether long lines of code and of a diff wrap (`wrap_code`: off unless the file says so; the row `Wrap long lines` of the Agents page).
    WrapCode(bool),
    /// How a change shows its two versions (`diff_view`: `unified` unless the file says `split`; the row `Diff view` of the Agents page, beside the pane's own switch of the same key).
    DiffView(config::DiffView),
    /// How big the agent's words are in a Thread, apart from the window (`thread_text`: `normal` unless the file says another step; the row `Thread text size` of the Agents page).
    ThreadText(config::ThreadText),
    /// Whether the empty field of a Thread offers the grey prediction of the next message (`suggest_next`: on unless the file says `false`; the row `Suggest next message` of the Agents page).
    SuggestNext(bool),
    /// Whether the card with the message that an answer is for sticks to the top of a Thread (`sticky_prompt`: on unless the file says `false`; the row `Pin the message at the top` of the Agents page).
    StickyPrompt(bool),
    /// Whether the drawer with the agent's to-dos sticks to the top of a Thread (`sticky_todos`: on unless the file says `false`; the row `Pin the to-dos at the top` of the Agents page).
    StickyTodos(bool),
    /// Whether a Thread shows the card of the windows that the agent looks at while it works with a computer (`computer_card`: on unless the file says `false`; the row `Show the windows the agent
    /// looks at` of the Agents page).
    ComputerCard(bool),
    /// Whether the field of a Thread underlines the words that the system's dictionary calls wrong (`spell_check`: off unless the file says `true`; the row `Check spelling while typing` of the
    /// Agents page).
    SpellCheck(bool),
    /// What goes along when a Thread is switched to another agent (`switch_carries`: `everything` unless the file says otherwise; the row `When I switch agent, carry`
    /// of the Agents page).
    SwitchCarries(config::SwitchCarries),
    /// Whether colours 16 to 255 are made from the look (`terminal.extended_palette`: on unless the file says off).
    ExtendedPalette(bool),
    /// The same for the dark looks alone (`terminal.extended_palette_dark`, b3499: not in the file until a press says it, and then it wins over `extended_palette` for them).
    ExtendedPaletteDark(bool),
    /// The same for the light looks alone (`terminal.extended_palette_light`, b3499).
    ExtendedPaletteLight(bool),
    /// Whether the window is drawn in the screen's own wide gamut, Display P3, or matched as sRGB (`terminal.display_p3`: on unless the file says off; a Mac's).
    DisplayP3(bool),
    /// Whether an Option-click at a prompt takes the cursor of the line to the cell (`terminal.alt_click_moves_cursor`, b3631: on unless the file says off).
    AltClickMovesCursor(bool),
    /// What a click on a link that opens another program does (`terminal.app_links`: `ask` unless the file says otherwise).
    AppLinks(config::AppLinks),
    /// Where a web link that a click in a pane opens goes (`terminal.web_links`: `system` unless the file says otherwise).
    WebLinks(config::WebLinks),
    /// Whether the list of what goes on also keeps a tab with a program that is no agent running in it, and one whose program ended
    /// until it is seen (`activity_idle`: off unless the file says on).
    ActivityIdle(bool),
    /// Whether a tab of the list of what goes on with more than one busy pane has a line for each of them (`activity_each_process`: off
    /// unless the file says on).
    ActivityEachProcess(bool),
    /// When the icon of a tab shows its colour (`tab_icon_colour`: `always` unless the file says another word).
    TabIconColour(config::TabIconColour),
    /// Which colour the picture on a tab icon is drawn in (`tab_icon_tint`, b3324: `off` unless the file says `accent` or `terminal`).
    TabIconTint(config::TabIconTint),
    /// How many pane icons a tab shows at the most (`tab_icon_count`, b3483): the number of the stepper (`TabIconCount::snapped` keeps a number that the file would not read in range).
    TabIconCount(i32),
    /// Whether the tabs of the strip stretch to share its room (`tabs_fill`: off unless the file says on).
    TabsFill(bool),
    /// How a pane with no agent is drawn on its tab and at its head (`shell_icons`: the program's picture, or one quiet prompt).
    ShellIcons(config::ShellIcons),
    /// Whether holding Cmd shows the numbers of the first nine tabs (`tab_numbers`: on unless the file says off).
    TabNumbers(bool),
    /// Whether the icon of a tab that is not in front hops while its agent asks or has ended its turn unseen (`tab_bounce`: off unless the file says on).
    TabBounce(bool),
    /// Whether a tab draws the mark of how its agent stands (`tab_status`, b3179: on unless the file says `false`).
    TabStatus(bool),
    /// Whether a tab that is not in front says what its agent asks, in place of its title (`tab_words`: on in a person's own window unless the file says off, b3914).
    TabWords(bool),
    /// One cell of the notification grid: whether a state of an agent is told the way the column says (`notifications.STATE_WAY`,
    /// `config::grid`).
    NotifyCell(config::grid::State, config::grid::Way, bool),
    /// Which of the two looks the window wears (`interface_style`): written with `glass` beside it, equal, so that a build that knows only
    /// the older key reads the same look and the two keys never disagree (build119).
    InterfaceStyle(config::InterfaceStyle),
    /// Whether the list of the vertical tabs hides until the pointer is at the left edge (`tabs_hide`): the two choices of the row `Tab list`. A swipe of two fingers brings a hidden list, and the key
    /// `sidebar_swipe` that was a setting of its own is only read from the file (his A980b), so there is no pick for it.
    TabsHide(config::TabsHide),
    /// How the list of what goes on (the eye of the vertical tabs) is put in order (`eye_group`, build129 t4): by session, or what needs the
    /// person first.
    EyeGroup(config::EyeGroup),
    /// How the tabs of the list at the side are put in order (`list_sort`): the order they were put in, the one that something happened in last, the one opened last, or by name.
    ListSort(config::ListSort),
    /// Whether a row of a Thread in the list of the vertical tabs and in the Sessions panel says its agent and model in a line under the name
    /// (`list_rows`, build138 t3).
    ListRows(config::ListRows),
    /// The order that the projects stand in in the list of the vertical tabs (`project_order`: `hand` unless the file says another word; the row `Project order` of the Appearance page).
    ProjectOrder(config::ProjectOrder),
    /// What this Mac is called in the list of tabs and on the Computers page (`this_mac_name`, `build132_rex_small_parity` t2, b649); empty, or only
    /// spaces, takes the key out, so that it is `This Mac` again.
    ThisMacName(String),
    /// The person's own instructions to every agent (`custom_instructions`, b2751): written trimmed and cut at `config::CUSTOM_INSTRUCTIONS_MOST` letters;
    /// empty, or only spaces, takes the key out, so that no agent is told anything of the kind.
    CustomInstructions(String),
    /// The words of the ask that `Commit` puts on the agent's line (`[prompts] git_commit`, which the Changes view reads; the block `Commit and pull request asks` of the Agents page): written trimmed and cut
    /// at `config::ASK_WORDS_MOST` letters; empty, or only spaces, takes the key out (an empty key is a fault of the file), so that the ask has Cursio's own words.
    CommitAsk(String),
    /// The same for the ask that opens the pull request or brings it up to date (`[prompts] git_pull_request`).
    PullRequestAsk(String),
    /// The models starred for ONE agent (the agent's key, and the values in the order they were starred): `[model_stars]` says them under the key.
    /// No value at all takes the key out, so that an agent with no star has no key (`build138_thread_send_models`).
    ModelStars(&'static str, Vec<String>),
    /// The models that the list of models of ONE agent leaves out (the agent's key, and the values as the agent gives them): `[model_hidden]` says them under the key. No value at all
    /// takes the key out, so that nothing is left out of that agent's list.
    ModelHidden(&'static str, Vec<String>),
    /// The order of the agents in the `+` menu, each by its id in the catalogue (`[agent_menu] order`). No id at all takes the key out, which is the usual order.
    AgentMenuOrder(Vec<String>),
    /// The agents that the `+` menu leaves out, each by its id (`[agent_menu] hidden`). No id at all takes the key out, so that every agent that is here is listed.
    AgentMenuHidden(Vec<String>),
    /// The model that writes the small jobs of ONE agent (the agent's key, and the model's value): none takes the key out of `[small_job_model]`, which
    /// is the way it was, the model that the Thread started with.
    SmallJobModel(&'static str, Option<String>),
    /// The program, with its flags, that starts ONE built-in agent (the agent's key, and the line as it is typed): none takes the key out of `[agent_program]`, which is the agent started
    /// as it was.
    AgentProgram(&'static str, Option<String>),
    /// One word of what a new Thread of ONE agent starts with (the agent's key, which word, and its value as the agent words it; none takes the word out of
    /// `[agent_start.KEY]`, so that the agent chooses it again): the page of one agent writes its Model, Effort and Mode rows this way, never into the agent's own file
    /// (`config::AgentStart`).
    AgentStart(&'static str, config::StartWord, Option<String>),
    /// How ONE agent comes back after a restart (the agent's key, and the rule): `safe` is what an agent has, so it takes the word out of `[agent_start.KEY]` and leaves no line of its own
    /// (`vendors::restart_words::Rule`).
    AgentResume(&'static str, crate::vendors::restart_words::Rule),
    /// Whether a Thread that stopped at its agent's limit says `continue` to itself when the limit resets (`limit_go_on`, build137 t3: off unless the
    /// file says on; the row `Continue when a limit resets` of the Notifications page).
    LimitGoOn(bool),
    /// How the icon of a file is drawn in the Files tree and in the Changes list (`file_icons`, build148): `colour` writes the key, `calm` is the
    /// way it was and takes the key out, so that a file that never said it has no line for it.
    FileIcons(config::FileIcons),
    /// How many days after its pull request is merged a Task's Worktree is cleaned away (`worktree_clean_days`, b872): `0` is off, and is what
    /// the switch writes when it is turned off; the switch turned on writes a week (`config::CLEAN_DAYS_ON`), and the number beside it one day more
    /// or less.
    CleanMergedAfter(u32),
    /// The most Worktrees of Tasks that one Project keeps (`worktree_max_count`, b3715): `0` is no cap, and is what the first step of the stepper writes; a number past what a
    /// disk can hold is held to `config::MOST_WORKTREE_COUNT`.
    WorktreeMaxCount(u32),
    /// The most room that all the Worktrees of Tasks take together, in gigabytes (`worktree_max_gb`, b3715): `0` is no cap.
    WorktreeMaxGb(u32),
    /// How many days a Task's Worktree may lie unused before it is cleaned away (`worktree_idle_days`, b1554): `0` is off, and is what the switch writes when it is turned off; the
    /// switch turned on writes a week (`config::CLEAN_DAYS_ON`). A project's own table may say it (`changes_for`), and `0` there is off for that project.
    CleanIdleAfter(u32),
    /// Which side of the window the list of the vertical tabs stands on (`tabs_side`, build187): both words are written, `left` too, as `tabs_hide`
    /// writes `never`, so that a press and a command that go back and forth change one key in place.
    TabsSide(config::TabsSide),
    /// Whether a new Task starts with a Worktree (`task_worktree`: `ask` unless the file says otherwise, `always`, `never`): all three words are written,
    /// `ask` too, so that a press that goes back and forth changes one key in place.
    TaskWorktree(config::TaskWorktree),
    /// The command that runs in a new Worktree once it is made (`worktree_made_command`): the text as typed, trimmed; nothing typed takes the key out, which is no command.
    WorktreeMadeCommand(String),
    /// The command that runs in a Worktree just before it is taken away (`worktree_removed_command`): the same.
    WorktreeRemovedCommand(String),
    /// What the window's top row does in every layout (`chrome`): all three words are written, `always` too, so that a press that goes back and forth changes one key in place, and a person's
    /// word is kept when what a window does until it is said changes. The row `Toolbar` of Settings and the palette's three lines are its doors. The older key `chrome_when_list_away` is only read.
    Chrome(config::ChromeShows),
    /// The order of the Computers by name (`machine_order`): the whole list, in the order a line of Settings, Computers was let go in. It is one key, and no
    /// line of a `[[machine]]` table moves for it.
    MachineOrder(Vec<String>),
    /// How loud the tones of the Sound cells of the grid are (`notifications.sound_volume`, b2025): all three words are written, `normal` too, so that a press that
    /// goes back and forth changes one key in place.
    SoundVolume(config::SoundVolume),
    /// Which sound each state plays when its Sound cell is on (`notifications.working_tone` and the three like it, b3507): the word is written whatever it is, the state's own too,
    /// so that a press that goes back and forth changes one key in place.
    WorkingTone(config::SoundTone),
    NeedsTone(config::SoundTone),
    ErrorTone(config::SoundTone),
    DoneTone(config::SoundTone),
    /// Where the line that says what the window did stands over the panes (`notifications.position`, b3506): the word of the place is written, `bottom_center` too, so
    /// that a press that goes back and forth changes one key in place.
    NoticePosition(config::NoticePosition),
    /// How far the words of the window stand from what is behind them (`text_contrast`, b2025): both words are written, `normal` too, for the same reason.
    TextContrast(config::TextContrast),
    /// Whether the colours of the look are on the surfaces of the window itself (`tint_with_theme`, b3480): written both ways, as the other switches are.
    TintWithTheme(bool),
    /// How a Mac draws pale text on a dark ground (`font_smoothing`, b2899): both words are written, `system` too, for the same reason as `text_contrast`'s.
    FontSmoothing(config::FontSmoothing),
    /// The profile that a new Thread starts with (`default_profile`), by its name as it is written in the file; an empty name is none, and the key is taken out so
    /// that a file that never named one reads as before.
    DefaultProfile(String),
    /// Whether every bar of a plan's limits says how much is left and not how much is used (`limits_left`, b2780): written both ways, as the other switches are.
    LimitsLeft(bool),
    /// Whether a Thread says once that a window of its agent's plan is near its end (`limit_near`, b2780): written both ways, as the other switches are.
    LimitNear(bool),
    /// Whether the foot of the tab list says how much of each plan is used (`limits_in_list`, b2837): written both ways, as the other switches are.
    LimitsInList(bool),
    /// Whether a Thread that has been quiet for a while offers to compact its context (`offer_compact`, b2837): written both ways, as the other switches are.
    OfferCompact(bool),
    /// Whether OpenCode, omp and Pi are started inside a fence on a Mac (`fence_agents`, b1702): written both ways, as the other switches are.
    FenceAgents(bool),
    /// Whether the key takes a picture of the window in front (`[capture] enabled`, b2604): off until a person switches it on, and it writes that and nothing else, so
    /// that the key a person chose stays theirs.
    CaptureWindow(bool),
    /// Whether the words that the window shows go along with the picture (`[capture] text`, b2604, c): off until a person switches it on, and it writes that and nothing else.
    CaptureText(bool),
    /// The most Threads that may work at once on this computer (`max_working_threads`); none is no limit, and takes the key out of the file.
    MostWorking(Option<u32>),
    /// What a Task may cost, in dollars, before its agent is stopped (`task_budget`); none is no budget, and takes the key out of the file.
    TaskBudget(Option<u32>),
    /// Whether a reply draws the visuals that an agent wrote as a `visual` block (`draw_visuals`: off unless the file says on).
    DrawVisuals(bool),
    /// Whether a Thread of Claude Code asks for a summary of each thought (`thinking_summaries`: off unless the file says on), so that its `Thought` rows have text.
    ThinkingSummaries(bool),
    /// Whether the empty Thread has its quiet line of tips under the field (`show_tips`, on unless the file says off, b3395): written both ways, as the other switches are. The cross of the
    /// line writes it off too (`Workspace::tips_dismissed`).
    ShowTips(bool),
    /// Whether the head of a Thread says where it works (`show_status_bar`, on unless the file says off, b3559): written both ways, as the other switches are.
    ShowStatusBar(bool),
    /// How far the layers of the scenes that the plugin `plugin` gives follow the pointer (`parallax` in `[plugin.ID]`, b2700): this computer's own file, in the plugin's own table where the plugin's other
    /// settings are, and nothing of the plugin is asked.
    SceneFollow { plugin: String, follow: crate::plugin_scenes::Follow },
    /// Which edge of the window the strip of the horizontal tabs stands at (`strip_at`): both words are written, `top` too, so that a press and a command that go back and
    /// forth change one key in place. It is the palette's command; Settings writes the place through `TabsPlace`.
    StripAt(config::StripAt),
    /// Where the tabs stand, the one choice of Settings (`config::TabsPlace`): `Top` and `Bottom` write `tabs = "horizontal"` and `strip_at`, `Left` and `Right` write
    /// `tabs = "vertical"` and `tabs_side`. The edge key of the other layout and `tabs_hide` are left as the file has them.
    TabsPlace(config::TabsPlace),
    /// Whether each pane stands on a layer of glass of its own in the Glass look (`pane_glass`, `workspace/pane_glass.rs`): written both ways, as the other switches are.
    PaneGlass(bool),
    /// Whether the window's width follows the tab list's (`window_follows_list`, `workspace/sidebar_width.rs`).
    WindowFollowsList(bool),
    /// Whether a scroll over the list of the tabs walks the tabs (`tabs_wheel`, `workspace/sidebar_wheel.rs`).
    TabsWheel(bool),
    /// Whether the list names only the computers that are connected now (`computers_only_online`, `workspace/sidebar_computers.rs`).
    ComputersOnlyOnline(bool),
    /// The computers over ssh that the list names, by name; none named is every computer (`computers_shown`, `workspace/sidebar_computers.rs`).
    ComputersShown(Vec<String>),
    /// Which language the window's words are in (`language`): all three words are written, `auto` too, so that a press and the file say the same thing. It is read once, when
    /// Cursio starts (`i18n.rs`), so the window that is open keeps the words it has.
    Language(config::Language),
    /// The folder that holds the Worktrees of every project's Tasks (`worktree_dir`): a whole path, written as it is given, trimmed. Empty, or only spaces,
    /// takes the key out, so that a Task goes next to its project again (`<project>-worktrees/<task>`).
    WorktreeDir(String),
    /// What the branch of a new Task begins with (`worktree_branch_prefix`): `Some` is written as it is given, trimmed, and an empty one stays as `""`, which is the choice of no
    /// prefix (taking the key out would bring `cursio/` back); `None` takes the key out, so that it is `cursio/` again.
    WorktreeBranchPrefix(Option<String>),
    /// Which engine the address field of the Browser searches with (`browser_search`): the word is written, `duckduckgo` too, so that a press and the file say the same thing.
    BrowserSearch(config::SearchEngine),
    /// How far a page of the Browser is zoomed when it opens, in percent (`browser_zoom`): a whole number, written as it is (the reader keeps it between 50 and 300).
    BrowserZoom(u32),
    /// Whether the Files panel lists what git leaves out (`show_ignored_files`).
    ShowIgnoredFiles(bool),
    /// Whether a merge leaves the lines that name an agent as a co-author out of the message of its commit (`merge_drop_agent_line`).
    MergeDropAgentLine(bool),
    /// Whether closing a tab or a pane asks first where something runs in it (`ask_before_close_running`, on as the window comes): written both ways, as the other switches are.
    AskBeforeCloseRunning(bool),
    /// Whether taking the pin off a tab asks first (`ask_before_unpin`): written both ways.
    AskBeforeUnpin(bool),
    /// Whether Archive on a row of the Sessions panel asks first (`ask_before_archive`): written both ways.
    AskBeforeArchive(bool),
    /// A computer of the list is called by another name (Settings, Computers, `Rename`): the file follows (`Change::RenameMachine`), and the window that has the computer open
    /// opens it again under the new name, with the layout it had.
    RenameMachine { from: String, to: String },
    /// Whether the card that lists what the next key does stands while a prefix or the first chord of a sequence is waited for (`chain_hints`,
    /// `workspace/chain_hint.rs`).
    ChainHints(bool),
    /// How the panes, the line round the pane in front and the list of tabs move (`animation_style`).
    AnimationStyle(config::AnimationStyle),
    /// Which artwork of the app's icon the Dock shows (`app_icon_art`).
    AppIconArt(config::AppIconArt),
    /// The colours that a change is drawn in (`diff_colours`): all three words are written, `standard` too, for the same reason.
    DiffColours(config::DiffColours),
    /// How much of the desktop shows through the Glass (`glass_amount`): the steps, as the stepper of the row goes (`GlassAmount::snapped` keeps a number that the file would not read in range).
    GlassAmount(i32),
    /// Which of the bold and italic faces of the font a pane draws a program's bold and italic text in, and whether the ones that a family has no face for are made by hand (`font.bold_italic`): the word is written,
    /// `both` too, so that a file that says it stays as it says, and the older switch `font.force_styles` is taken out of the file, as the word says what it said.
    FontBoldItalic(config::BoldItalic),
    /// Whether the window hides an email address and the name of a model of the person's own, for a screen share (`hide_private`).
    HidePrivate(bool),
    /// The family that code, a diff and a previewed file are set in (`font.code_family`): empty is the family of the panes again.
    FontCodeFamily(String),
    /// How large that code is drawn, in per cent of what it always was (`font.code_size`): a whole number, as the stepper of the row goes.
    FontCodeSize(f32),
    /// The family that the words of the window are drawn in (`ui_font`): empty is the system's own again.
    UiFont(String),
    /// The order of the buttons in the head and in the foot of the list of the vertical tabs (`list_buttons`): both words are written, `standard` too, so that a press that goes back and forth changes one key in place.
    ListButtons(config::ListButtons),
    /// Where ssh finds the keys it offers to a computer (`ssh_agent`, `ssh_agent.rs`).
    SshAgent(crate::ssh_agent::Choice),
    /// The socket of the agent that the choice `Custom` names (`ssh_agent_path`); a blank takes the key out.
    SshAgentPath(String),
    /// The pictures that the computers were given (`computer_icons`, `computer_looks.rs`): the whole list, each entry `NAME=picture`.
    ComputerIcons(Vec<String>),
    /// The computers that the list of the tabs leaves out (`computers_hidden`, `computer_looks.rs`): the whole list of their names.
    ComputersHidden(Vec<String>),
    /// Whether the palette opens with the words that were in it the last time (`palette_keeps_text`, `workspace/palette.rs`).
    PaletteKeepsText(bool),
    /// One row put back to what the program ships (b3476, the small button beside a row whose value is not the default): the keys that the row's control writes are taken out of
    /// the file, as (table, key) with the table empty for a key at the top, so that the default answers and the file is left without the line.
    ResetRow(Vec<(&'static str, &'static str)>),
    /// Whether the window listens to the gestures of the trackpad (`trackpad_gestures`, b3489): written both ways, as the other switches are, so that a press and the file say the same thing.
    TrackpadGestures(bool),
    /// Whether the window is put on the screen when Cursio starts (`show_window_on_launch`, b3493): written both ways, as the other switches are, so that a press and the file say the same thing.
    ShowWindowOnLaunch(bool),
    /// What the libraries under the window say that the window's log keeps (`log_level`, b3638): the level, written as its word.
    LogLevel(config::LogLevel),
    /// The name that a project is drawn by, wherever it is drawn (`name` of its table `[projects."folder"]`, `config/project.rs`): the folder as the file writes that table, and the words; none, or
    /// nothing but blanks, takes the key out and the project is its folder's name again.
    ProjectName(String, Option<String>),
    /// The mark that stands before the name of a project (`logo` of its table); none, or nothing but blanks, takes the key out.
    ProjectLogo(String, Option<String>),
    /// Whether a project is taken out of Cursio's lists (`removed` of its table): `false` takes the key out, and the project is listed again. Nothing on the disk is touched either way.
    ProjectRemoved(String, bool),
    /// Whether a Thread that is started where no project is works in a folder of its own (`scratch_threads`, b3799): written both ways, as the other switches are, so that a press says the word
    /// that the file keeps whatever the window's default is (on in a person's own window, off where a script drives it).
    ScratchThreads(bool),
    /// Whether the palette lists the panes of a tab that has several, a row for each (`palette_panes`, `workspace/palette.rs`).
    PalettePanes(bool),
    /// The three keys that look after Cursio's own updates, set in one pick from the palette's `Set update automation...` (his b4163) and from the row `Update automatically` of Settings, Updates (his b6167),
    /// which took the place of their three switches: `check` is `check_updates`, `download` is `download_updates` and `install` is `install_updates`; a key that is none is left as the file has it (the download
    /// and the install are the look's own, and the file's words for them are kept while the look is off; a build that cannot install by itself has no step for the last).
    UpdateAutomation { check: bool, download: Option<bool>, install: Option<bool> },
    /// Which corner of the panes the strip of the floating windows that are put away stands in (`put_away_at`, b4149, `workspace/float/put_away.rs`): the word of the corner is written, `bottom_left`
    /// too, so that a press, a pick in the palette, a chip let go over another quarter of the panes and the file say the same thing.
    PutAwayAt(config::PutAwayAt),
    /// Whether the capsule of Back and Forward is drawn (`nav_buttons`, b4145): a plain yes or no, written in the top table of the file next to the other switches of the tabs.
    NavButtons(bool),
    /// The computers over ssh that were disconnected, by name (`computers_disconnected`, b4147): the whole list, so that a press of `Disconnect` writes the list with the name on it and a press of
    /// `Connect` the list without it. The entry of the computer is not touched.
    ComputersDisconnected(Vec<String>),
    /// The word of one of the choices that the window answers for the scenes that the plugin `plugin` gives (`motion`, `effect`, `effect_strength` and `effect_characters` in `[plugin.ID]`, as `SceneFollow`
    /// does for `parallax`): this computer's own file, in the plugin's own table, and nothing of the plugin is asked.
    SceneSetting { plugin: String, key: String, word: String },
    /// Whether the quick terminal is on (`[quick_terminal] enabled`): written both ways, as the other switches are.
    QuickTerminal(bool),
    /// Which display the quick terminal opens on (`[quick_terminal] display`).
    QuickDisplay(config::QuickDisplay),
    /// Where the quick terminal sits on its display (`[quick_terminal] edge`). The percents stay as the file has them: they are the person's own.
    QuickEdge(config::QuickEdge),
    /// How much of the display's width the quick terminal takes, in percent (`[quick_terminal] width`): held to `QUICK_SHARE_LEAST` to `QUICK_SHARE_MOST`.
    QuickWidth(u32),
    /// How much of the display's height it takes, in percent (`[quick_terminal] height`), held the same way.
    QuickHeight(u32),
    /// Whether it is put away when another window is clicked (`[quick_terminal] hide_on_blur`): written both ways.
    QuickHideOnBlur(bool),
    /// Whether it is left out of screen sharing, recordings and screenshots (`[quick_terminal] hide_during_sharing`): written both ways.
    QuickHideDuringSharing(bool),
    /// How thick the strokes of the text of the panes are (`font.stroke_weight`, his A1163d): the word is written, and the three older keys that said it in three rows (`font.weight`, `font.thicken`,
    /// `font.thin`) are taken out of the file, so that nothing else says it.
    StrokeWeight(config::StrokeWeight),
    /// The one switch of the compact layout (his A1163d): `density` and `pane_style` were two rows of one choice, the rows of the lists and the head of a pane, and the switch writes both, in
    /// the same word, so that a file never says one and not the other after a press. The palette's and the menu's own lines for each of the two keys are as they were.
    Compact(bool),
    /// What a tab says of how its agent stands, the one choice of the dot and the words (`tab_status` and `tab_words`): a press writes both keys, so that the file says what the row shows.
    TabSays(config::TabSays),
    /// The extended palette for the looks of both modes at once (`extended_palette_dark` and `extended_palette_light`): one row stands for the two that said it, and a press writes both keys.
    ExtendedPalettes(bool),
    /// The line round the pane in front as ONE choice (`focus_border` and `focus_border_color`): none turns the line off and leaves the colour as the file has it, so that turning it on again
    /// finds the colour that was chosen; a colour turns it on in that colour.
    FocusLine(Option<config::FocusBorderColor>),
    /// How far Secure Keyboard Entry goes as ONE choice (`secure_keyboard_entry` and `auto_secure_input`): the keys stay two, and `Always` leaves the second as the file has it.
    SecureKeyboardChoice(config::SecureKeyboard),
    /// Whether an agent that asks to go into Plan mode is answered yes for the person (`agents_may_switch_mode`: off unless the file says on), with a line in the Thread that says so.
    AgentsMaySwitchMode(bool),
    /// The installed voice that reads a reply aloud for its own language (`voice.speech_voice`), by the system's name for it; empty leaves the choice to the Mac and takes the key out of the file.
    SpeechVoice(String),
    SubscriptionVoice(String),
    PiperFile(bool, String),
    /// A verified catalog model for an already active engine. Never change its consent flag.
    PiperVoice(String),
    PiperDisabled(bool),
    SpeechService(bool),
    ConversationEndpoint(u16, String),
    WindowEndpoint(u16, String),
    /// How fast replies are read aloud (`voice.speech_rate`).
    SpeechRate(config::SpeechRate),
    /// How the wave button begins the next spoken conversation, hands-free or hold to talk (`voice.call_mode`): the way that the person chose last, from the menu of the wave, the gear of the strip or Settings.
    CallMode(config::CallMode),
    /// The recognizer that hears the person, the system's or the one on this computer (`voice.recognizer`).
    DictationRecognizer(config::VoiceRecognizer),
    /// One change of the list of corrected words (`[[voice_term]]`): an entry kept from an offer that follows a correction, or added, changed, taken away or put back in the list on the
    /// Dictation page. It is held to the rule that the reader of the file holds, and refused whole before the file is touched where the reader would not keep it.
    VoiceTerm(voice_terms::TermEdit),
    /// Which list of Threads that the plugin `plugin` offers stands at the side in place of the window's own (`sidebar_list` in `[plugin.ID]`): the id of the list, and an empty word for none, which puts
    /// the window's own list back. `clear` are the plugins whose list stood there: only one list stands, so a list that is chosen puts theirs aside (an empty word in their tables). It is the person's
    /// choice and nothing of the plugin's: the plugin only says what it offers (`plugin_host::sidebar_list`).
    SidebarList { plugin: String, list: String, clear: Vec<String> },
    /// Which of the Board sections that the plugin `plugin` offers are on (`board_sections` in `[plugin.ID]`): the whole list of their ids, so that a press of one switch writes the list with the id on it or
    /// without it.
    BoardSections { plugin: String, sections: Vec<String> },
    /// Whether the plugin `plugin` is put into the plugin lists as an add-on (`sidebar_add_on` in `[plugin.ID]`): the icon and the menu line that it put in the places of the window then show in the rows of a
    /// list that leaves room for them (`plugin_host::sidebar_list`, `slots`). It is the person's choice and nothing of the plugin's.
    SidebarAddOn { plugin: String, on: bool },
    /// Allows a Computer for the new work of a Manager, or changes what is said of it (Settings, Computers: `[[orchestration.computer]]`). `workers` is how many may be there at once (`0` takes the Computer back
    /// and leaves it written down); `folders` is the whole list of the folders there that hold clones of projects. What is none is not touched, and a Computer that has no entry is added with no workers unless
    /// the pick says how many: a Computer is never allowed by being left out of a pick.
    ComputerForWork { name: String, workers: Option<u32>, folders: Option<Vec<String>> },
    VoiceRawAudio(bool),
    BotIcons(config::AgentIcons),
}

/// What the name or the logo of a project writes: the words, trimmed, in the table of the project; no words, or nothing but blanks, take the key out (the project is then as it was
/// before it was given any: its folder's name, and no logo).
fn about_change(folder: &str, key: &'static str, words: Option<&str>) -> Vec<Change> {
    match words.map(str::trim).filter(|words| !words.is_empty()) {
        Some(words) => vec![Change::SetForProject { folder: folder.to_string(), table: "", key, value: Setting::Text(words.to_string()) }],
        None => vec![Change::ResetForProject { folder: folder.to_string(), table: "", key }],
    }
}

/// A number as it is written in the file: what was clicked to, and not the
/// last digits of its float.
fn tidy(number: f32) -> f64 {
    (f64::from(number) * 100.0).round() / 100.0
}

impl Pick {
    pub fn changes(&self) -> Vec<Change> {
        let one = |table, key, value| vec![Change::Set { table, key, value }];
        let endpoint = |port_key, model_key, port: u16, model: &str| vec![
            Change::Set { table: "voice", key: port_key, value: Setting::Int(i64::from(port)) },
            Change::Set { table: "voice", key: model_key, value: Setting::Text(model.to_owned()) },
        ];
        match self {
            Pick::ConversationEndpoint(port, model) => endpoint("conversation_port", "conversation_model", *port, model),
            Pick::WindowEndpoint(port, model) => endpoint("window_port", "window_model", *port, model),
            Pick::Theme(choice) => one("", "theme", Setting::Text(choice.word().to_string())),
            Pick::InterfaceStyle(style) => vec![
                Change::Set { table: "", key: "interface_style", value: Setting::Text(style.word().to_string()) },
                Change::Set { table: "", key: "glass", value: Setting::Bool(style.is_glass()) },
            ],
            // A whole number is written as one, as a person would.
            Pick::FontSize(size) if size.fract() == 0.0 => one("font", "size", Setting::Int(*size as i64)),
            Pick::FontSize(size) => one("font", "size", Setting::Float(tidy(*size))),
            Pick::FontFamily(name) => one("font", "family", Setting::Text(name.clone())),
            Pick::FontFallback(names) => one("font", "fallback", Setting::List(names.clone())),
            Pick::FontLigatures(on) => one("font", "ligatures", Setting::Bool(*on)),
            Pick::FontLineHeight(height) => one("font", "line_height", Setting::Float(tidy(*height))),
            Pick::FontStyle(name) if name.is_empty() => vec![Change::Unset { table: "font", key: "style" }],
            Pick::FontStyle(name) => one("font", "style", Setting::Text(name.clone())),
            Pick::CopyOnSelect(on) => one("terminal", "copy_on_select", Setting::Bool(*on)),
            Pick::OptionAsMeta(on) => one("terminal", "option_as_meta", Setting::Bool(*on)),
            Pick::VisualBell(on) => one("terminal", "visual_bell", Setting::Bool(*on)),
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
            // (omp) is told so, and is no longer told when it is on again. An agent that has a card is told in its own table as well
            // (`open_in_change`), which is the word that every door that opens it reads (`agents::opens_in`).
            Pick::AcpAgent(name, thread) => {
                let mut changes = match (*thread, crate::agents::starts_as_chat_unless_told(name)) {
                    (true, _) => vec![Change::AddAcp(name.clone()), Change::RemoveOwnScreen(name.clone())],
                    (false, true) => vec![Change::RemoveAcp(name.clone()), Change::AddOwnScreen(name.clone())],
                    (false, false) => vec![Change::RemoveAcp(name.clone())],
                };
                changes.extend(open_in_change(name, *thread));
                changes
            }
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
            Pick::RailTileKeys(on) => one("rail", "tile_keys", Setting::Bool(*on)),
            Pick::RailHaptics(on) => one("rail", "haptics", Setting::Bool(*on)),
            Pick::RailPeeks(peeks) => one("rail", "peeks", Setting::Text(peeks.word().to_string())),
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
                    (Shortcut::QuickEntry, key) => vec![set("quick_entry", "key", Setting::Text(key.clone().unwrap_or_default()))],
                    // The key alone: the capture is switched on and off by its own switch, and a key that is crossed out is an empty one.
                    (Shortcut::Capture, key) => vec![set("capture", "key", Setting::Text(key.clone().unwrap_or_default()))],
                    // The key alone, as the capture's: the panel is switched on and off by its own switch.
                    (Shortcut::QuickTerminal, key) => vec![set("quick_terminal", "key", Setting::Text(key.clone().unwrap_or_default()))],
                }
            }
            // Show Cursio has a switch of its own in the file (`enabled`), and keeps the key it has, as `Pick::Shortcut(Shortcut::Window, None)` does; the other two are on by a key
            // and off by none. Nothing else is written: a key that the person chose for Show Cursio stays theirs.
            Pick::PcKeys(on) => vec![
                Change::Set { table: "hotkey", key: "enabled", value: Setting::Bool(*on) },
                Change::Set { table: "rail", key: "key", value: Setting::Text(if *on { config::ANSWER_KEY } else { "" }.to_string()) },
                Change::Set { table: "quick_entry", key: "key", value: Setting::Text(if *on { config::QUICK_KEY } else { "" }.to_string()) },
            ],
            Pick::MenubarClick(click) => one(
                "",
                "menubar_click",
                Setting::Text(
                    match click {
                        config::MenubarClick::Bar => "bar",
                        config::MenubarClick::Menu => "menu",
                    }
                    .to_string(),
                ),
            ),
            Pick::MenuBarIcon(on) => one("menubar", "icon", Setting::Bool(*on)),
            // Both keys are written whichever word is picked, so that the file says the word plainly and a person who reads it does not have to know which of the two a missing key means.
            Pick::AppIcon(show) => {
                let (icon, dock) = show.keys();
                vec![
                    Change::Set { table: "menubar", key: "icon", value: Setting::Bool(icon) },
                    Change::Set { table: "menubar", key: "dock", value: Setting::Bool(dock) },
                ]
            }
            // Auto is the key left out: a file that never named an editor stays as it was, and one that did loses the line.
            Pick::Editor(word) if word.trim().is_empty() || word.trim().eq_ignore_ascii_case(crate::config::EDITOR_AUTO) => vec![Change::Unset { table: "", key: "editor" }],
            Pick::Editor(word) => one("", "editor", Setting::Text(word.clone())),
            Pick::EditorKind(kind, word) if word.trim().is_empty() || word.trim().eq_ignore_ascii_case(crate::config::EDITOR_AUTO) => vec![Change::Unset { table: "editor_kinds", key: kind }],
            Pick::EditorKind(kind, word) => one("editor_kinds", kind, Setting::Text(word.trim().to_string())),
            Pick::Dictation(on) => one("voice", "enabled", Setting::Bool(*on)),
            Pick::DictationMode(mode) => one(
                "voice",
                "mode",
                Setting::Text(
                    match mode {
                        config::VoiceMode::Hold => "hold",
                        config::VoiceMode::Toggle => "toggle",
                        config::VoiceMode::Auto => "auto",
                    }
                    .to_string(),
                ),
            ),
            Pick::VoiceRawAudio(on) => one("voice", "raw_audio", Setting::Bool(*on)),
            Pick::DictationSend(on) => one("voice", "send", Setting::Bool(*on)),
            Pick::DictationSendWords(words) => one("voice", "send_words", Setting::List(words.clone())),
            Pick::DictationOnDevice(on) => one("voice", "on_device", Setting::Bool(*on)),
            Pick::DictationKeepFailed(on) => one("voice", "keep_failed", Setting::Bool(*on)),
            Pick::RegionTalk(on) => one("region", "talk", Setting::Bool(*on)),
            Pick::CaptureWindow(on) => one("capture", "enabled", Setting::Bool(*on)),
            Pick::CaptureText(on) => one("capture", "text", Setting::Bool(*on)),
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
                // The corrected words of its projects are for folders that are not listed any more.
                Change::RemoveEntry { array: "voice_term", key: "machine", value: name.clone() },
                Change::RemoveEntry { array: "machine", key: "name", value: name.clone() },
                Change::RemoveDisconnected(name.clone()),
                // What a Manager was allowed to put on it goes too: a computer that is added later under the same name is not allowed by it.
                Change::DropComputerForWork(name.clone()),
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
            Pick::ClientPrompt(on) => one("", "client_prompt", Setting::Text(config::ClientPrompt::of(*on).word().to_string())),
            Pick::AgentIcons(icons) => one("", "agent_icons", Setting::Text(icons.word().to_string())),
            Pick::BotIcons(icons) => one("", "bot_icons", Setting::Text(icons.word().to_string())),
            Pick::TabFacts(shown) => one("", "tab_facts", Setting::List(shown.words().into_iter().map(String::from).collect())),
            Pick::UiScale(percent) => one("", "ui_scale", Setting::Int(i64::from(config::UiScale::snapped(i64::from(*percent)).0))),
            // The system's size is what a file that says nothing has, so it takes the key out and leaves no line of its own.
            Pick::SidebarTextSize(None) => vec![Change::Unset { table: "", key: "sidebar_text_size" }],
            Pick::SidebarTextSize(Some(points)) => {
                one("", "sidebar_text_size", Setting::Int(i64::from((*points).clamp(config::SIDEBAR_TEXT_LEAST, config::SIDEBAR_TEXT_MOST))))
            }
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
            Pick::AddProfile { name, agent, model, effort, mode, when_to_use } => {
                let mut fields = vec![("name", name.clone()), ("agent", agent.clone())];
                for (key, word) in [("model", model), ("effort", effort), ("mode", mode), ("when_to_use", when_to_use)] {
                    if let Some(word) = word {
                        fields.push((key, word.clone()));
                    }
                }
                vec![Change::AddEntry { array: "profile", fields }]
            }
            Pick::ForgetProfile(name) => vec![Change::RemoveEntry { array: "profile", key: "name", value: name.clone() }],
            Pick::DefaultChatAgent(name) => one("", "default_chat_agent", Setting::Text(name.clone())),
            Pick::DockBadge(on) => one("", "dock_badge", Setting::Bool(*on)),
            Pick::BrowserPanel(panel) => one("", "browser_panel", Setting::Text(panel.word().to_string())),
            Pick::BrowserPath(text) if text.trim().is_empty() => vec![Change::Unset { table: "", key: "browser_path" }],
            Pick::BrowserPath(text) => one("", "browser_path", Setting::Text(text.trim().to_string())),
            Pick::AddSchedule(fields) => vec![Change::AddSchedule(fields.clone())],
            Pick::UpdateSchedule { name, fields } => vec![Change::UpdateSchedule { name: name.clone(), fields: fields.clone() }],
            Pick::UpdateScheduleFrom { name, was, fields } => vec![Change::UpdateScheduleFrom { name: name.clone(), was: was.clone(), fields: fields.clone() }],
            Pick::ForgetSchedule(name) => vec![Change::RemoveSchedule(name.clone())],
            Pick::AgentsMayStartAgents(on) => one("orchestration", "enabled", Setting::Bool(*on)),
            Pick::AgentLevels(levels) => one("orchestration", "max_depth", Setting::Int(i64::from(*levels))),
            Pick::AgentsEach(count) => one("orchestration", "max_children", Setting::Int(i64::from(*count))),
            Pick::HelpersOpen(open) => one("orchestration", "helpers_open", Setting::Text(open.word().to_string())),
            Pick::HelpersClose(close) => one("orchestration", "helpers_close", Setting::Text(close.word().to_string())),
            Pick::ResumeAgents(on) => one("", "resume_agents", Setting::Bool(*on)),
            Pick::TellAgents(on) => one("", "tell_agents", Setting::Bool(*on)),
            Pick::AgentsMayFocus(on) => one("", "agents_may_focus", Setting::Bool(*on)),
            Pick::ShellIntegration(on) => one("terminal", "shell_integration", Setting::Bool(*on)),
            Pick::CommandBlocks(on) => one("terminal", "command_blocks", Setting::Bool(*on)),
            Pick::RecentPaths(on) => one("terminal", "recent_paths", Setting::Bool(*on)),
            Pick::PaneTape(on) => one("terminal", "pane_tape", Setting::Bool(*on)),
            Pick::TransientPrompts(on) => one("terminal", "transient_prompts", Setting::Bool(*on)),
            Pick::ClipboardOsc52(setting) => one(
                "",
                "clipboard_osc52",
                Setting::Text(
                    match setting {
                        config::ClipboardOsc52::Write => "write",
                        config::ClipboardOsc52::Off => "off",
                    }
                    .to_string(),
                ),
            ),
            // The reader takes `min_contrast` for this key too, and both in one table are the key given twice, which it refuses: the older name goes out with the write.
            Pick::TerminalMinContrast(on) => vec![
                Change::Set { table: "terminal", key: "terminal_min_contrast", value: Setting::Bool(*on) },
                Change::Unset { table: "terminal", key: "min_contrast" },
            ],
            Pick::PasteConfirm(on) => one("terminal", "paste_confirm", Setting::Bool(*on)),
            Pick::ThreadSleep(after) => one("", "thread_sleep", Setting::Text(after.word().to_string())),
            Pick::AgentUpdateReturn(on) => one("", "agent_update_return", Setting::Bool(*on)),
            Pick::UpdateChannel(channel) => one("", "update_channel", Setting::Text(channel.word().to_string())),
            Pick::CursorShape(shape) => one("terminal", "cursor_shape", Setting::Text(shape.word().to_string())),
            Pick::CursorBlink(blink) => one("terminal", "cursor_blink", Setting::Text(blink.word().to_string())),
            Pick::CursorFade(on) => one("terminal", "cursor_fade", Setting::Bool(*on)),
            Pick::CursorTrail(on) => one("terminal", "cursor_trail", Setting::Bool(*on)),
            Pick::CursorTrailStyle(style) => one("terminal", "cursor_trail_style", Setting::Text(style.word().to_string())),
            Pick::CursorGlow(on) => one("terminal", "cursor_glow", Setting::Bool(*on)),
            Pick::CursorGlide(on) => one("terminal", "cursor_glide", Setting::Bool(*on)),
            Pick::SecureKeyboardEntry(on) => one("", "secure_keyboard_entry", Setting::Bool(*on)),
            Pick::AutoSecureInput(on) => one("", "auto_secure_input", Setting::Bool(*on)),
            Pick::SearchThreads(on) => one("", "search_threads_mb", Setting::Int(if *on { i64::from(crate::session_index::DEFAULT_MB) } else { 0 })),
            Pick::NotifyButtons(on) => one("notifications", "banner_buttons", Setting::Bool(*on)),
            Pick::NotifyLimitReset(on) => one("notifications", "limit_reset", Setting::Bool(*on)),
            Pick::NotifyFocusMute(on) => one("notifications", "focus_mute", Setting::Bool(*on)),
            Pick::KeepAwake(keep) => one("", "keep_awake", Setting::Text(keep.word().to_string())),
            Pick::SmoothScroll(on) => one("terminal", "smooth_scroll", Setting::Bool(*on)),
            Pick::Overscroll(on) => one("terminal", "overscroll", Setting::Bool(*on)),
            Pick::ScrollSpeed(speed) => one("terminal", "scroll_speed", Setting::Float(tidy(*speed))),
            Pick::RemoteEcho(on) => one("terminal", "remote_echo", Setting::Bool(*on)),
            Pick::Keys(rows) => rows
                .iter()
                .map(|(id, chords)| match chords {
                    Some(chords) => Change::Set { table: "keys", key: id, value: Setting::List(chords.clone()) },
                    None => Change::Unset { table: "keys", key: id },
                })
                .collect(),
            Pick::KeysRestore => vec![Change::ClearExcept { table: "keys", keep: &[SEND_PREFIX, KEY_MODE_PREFIX] }],
            Pick::KeymapPrefix(Some(key)) => one("", "keymap_prefix", Setting::Text(key.clone())),
            Pick::KeymapPrefix(None) => vec![Change::Unset { table: "", key: "keymap_prefix" }],
            Pick::AgentsNameTabs(on) => one("", "agents_name_tabs", Setting::Bool(*on)),
            Pick::RemoteControl(on) => one("", "remote_control", Setting::Bool(*on)),
            Pick::FontCellWidth(width) => one("font", "cell_width", Setting::Text(width.word())),
            // A whole number is written as one, as a person would.
            Pick::TerminalPaddingX(room) if room.fract() == 0.0 => one("terminal", "padding_x", Setting::Int(*room as i64)),
            Pick::TerminalPaddingX(room) => one("terminal", "padding_x", Setting::Float(tidy(*room))),
            Pick::TerminalPaddingY(room) if room.fract() == 0.0 => one("terminal", "padding_y", Setting::Int(*room as i64)),
            Pick::TerminalPaddingY(room) => one("terminal", "padding_y", Setting::Float(tidy(*room))),
            Pick::TerminalPaddingReset => Vec::from(["padding_x", "padding_y", "padding"].map(|key| Change::Unset { table: "terminal", key })),
            Pick::TerminalScrollbar(how) => one("terminal", "scrollbar", Setting::Text(how.word().to_string())),
            Pick::MatchProgramBackground(on) => one("terminal", "match_program_background", Setting::Bool(*on)),
            Pick::MatchProgramHead(on) => one("terminal", "match_program_head", Setting::Bool(*on)),
            Pick::PaddingColour(colour) => one("terminal", "padding_colour", Setting::Text(colour.word().to_string())),
            Pick::SelectionRound(on) => one("terminal", "selection_round", Setting::Bool(*on)),
            Pick::SelectionBg(Some(colour)) => one("terminal", "selection_bg", Setting::Text(colour.hex())),
            Pick::SelectionBg(None) => vec![Change::Unset { table: "terminal", key: "selection_bg" }],
            Pick::SelectionFg(Some(colour)) => one("terminal", "selection_fg", Setting::Text(colour.hex())),
            Pick::SelectionFg(None) => vec![Change::Unset { table: "terminal", key: "selection_fg" }],
            Pick::SelectionReverse(on) => one("terminal", "selection_reverse", Setting::Bool(*on)),
            Pick::ThemeLight(config::ThemeChoice::Auto) => vec![Change::Unset { table: "", key: "theme_light" }],
            Pick::ThemeLight(choice) => one("", "theme_light", Setting::Text(choice.word().to_string())),
            Pick::ThemeDark(config::ThemeChoice::Auto) => vec![Change::Unset { table: "", key: "theme_dark" }],
            Pick::ThemeDark(choice) => one("", "theme_dark", Setting::Text(choice.word().to_string())),
            Pick::TerminalCommand(text) if text.trim().is_empty() => vec![Change::Unset { table: "", key: "terminal_command" }],
            Pick::TerminalCommand(text) => one("", "terminal_command", Setting::Text(text.trim().to_string())),
            Pick::PaneStyle(style) => one("", "pane_style", Setting::Text(style.word().to_string())),
            Pick::PaneHead(mode) => one("", "pane_head", Setting::Text(mode.word().to_string())),
            Pick::PaneButtonsAtRest(on) => one("", "pane_buttons_at_rest", Setting::Bool(*on)),
            Pick::ThreadBackground(setting) => one("", "thread_background", Setting::Text(setting.word().to_string())),
            Pick::BarButtons(Some(ids)) => one("", "bar_buttons_hidden", Setting::List(ids.clone())),
            Pick::BarButtons(None) => vec![Change::Unset { table: "", key: "bar_buttons_hidden" }],
            Pick::PaneButtons(Some(ids)) => one("", "pane_buttons_hidden", Setting::List(ids.clone())),
            Pick::PaneButtons(None) => vec![Change::Unset { table: "", key: "pane_buttons_hidden" }],
            Pick::OptionKey(config::OptionKey::Alt) => one("terminal", "option_as_meta", Setting::Bool(true)),
            Pick::OptionKey(config::OptionKey::Special) => one("terminal", "option_as_meta", Setting::Bool(false)),
            Pick::OptionKey(key) => one("terminal", "option_as_meta", Setting::Text(key.word().to_string())),
            Pick::ForcePalette(on) => one("terminal", "force_palette", Setting::Bool(*on)),
            Pick::TabTitle(title) => one("terminal", "tab_title", Setting::Text(title.word().to_string())),
            Pick::CopyFlash(on) => one("terminal", "copy_flash", Setting::Bool(*on)),
            Pick::CursorBlinkInterval(ms) => vec![
                Change::Set { table: "terminal", key: "cursor_blink_interval", value: Setting::Int(i64::from(*ms)) },
                Change::Unset { table: "terminal", key: "cursor_blink_speed" },
            ],
            Pick::AutobalancePanes(on) => one("", "autobalance_panes", Setting::Bool(*on)),
            Pick::FadeInactive(mode) => one("", "fade_inactive", Setting::Text(mode.word().to_string())),
            Pick::FadeAmount(amount) => one("", "fade_amount", Setting::Float(tidy(*amount))),
            Pick::FadeWindowInactive(on) => one("", "fade_window_inactive", Setting::Bool(*on)),
            Pick::FocusBorderColor(colour) => one("", "focus_border_color", Setting::Text(colour.word().to_string())),
            Pick::FocusBorderStrength(strength) => one("", "focus_border_strength", Setting::Text(strength.word().to_string())),
            Pick::FocusBorderAnimation(animation) => one("", "focus_border_animation", Setting::Text(animation.word().to_string())),
            Pick::FocusBorder(on) => one("", "focus_border", Setting::Bool(*on)),
            Pick::FocusBorderOpacity(opacity) => one("", "focus_border_opacity", Setting::Float(tidy(*opacity))),
            Pick::PaneSurface(surface) => one("", "pane_surface", Setting::Text(surface.word().to_string())),
            Pick::SheetLines(lines) => one("", "sheet_lines", Setting::Text(lines.word().to_string())),
            Pick::SheetLineTone(tone) => one("", "sheet_line_tone", Setting::Text(tone.word().to_string())),
            Pick::FocusFollowsMouse(on) => one("", "focus_follows_mouse", Setting::Bool(*on)),
            Pick::NewTab(opens) => one("", "new_tab", Setting::Text(opens.word().to_string())),
            Pick::ThreadCalls(calls) => vec![
                Change::Set { table: "", key: "thread_calls", value: Setting::Text(calls.word().to_string()) },
                Change::Unset { table: "", key: "show_thoughts" },
                Change::Unset { table: "", key: "hide_calls" },
            ],
            Pick::SendWith(with) => one("", "send_with", Setting::Text(with.word().to_string())),
            Pick::SendWhileWorking(way) => one("", "send_while_working", Setting::Text(way.word().to_string())),
            Pick::QueueSendNow(way) => one("", "queue_send_now", Setting::Text(way.word().to_string())),
            Pick::ThreadWidth(width) => one("", "thread_width", Setting::Text(width.word().to_string())),
            Pick::WrapCode(on) => one("", "wrap_code", Setting::Bool(*on)),
            Pick::DiffView(view) => one("", "diff_view", Setting::Text(view.word().to_string())),
            Pick::ThreadText(step) => one("", "thread_text", Setting::Text(step.word().to_string())),
            Pick::SuggestNext(on) => one("", "suggest_next", Setting::Bool(*on)),
            Pick::StickyPrompt(on) => one("", "sticky_prompt", Setting::Bool(*on)),
            Pick::StickyTodos(on) => one("", "sticky_todos", Setting::Bool(*on)),
            Pick::ComputerCard(on) => one("", "computer_card", Setting::Bool(*on)),
            Pick::SpellCheck(on) => one("", "spell_check", Setting::Bool(*on)),
            Pick::SwitchCarries(carries) => one("", "switch_carries", Setting::Text(carries.word().to_string())),
            Pick::ExtendedPalette(on) => one("terminal", "extended_palette", Setting::Bool(*on)),
            Pick::ExtendedPaletteDark(on) => one("terminal", "extended_palette_dark", Setting::Bool(*on)),
            Pick::ExtendedPaletteLight(on) => one("terminal", "extended_palette_light", Setting::Bool(*on)),
            Pick::DisplayP3(on) => one("terminal", "display_p3", Setting::Bool(*on)),
            Pick::AltClickMovesCursor(on) => one("terminal", "alt_click_moves_cursor", Setting::Bool(*on)),
            Pick::AppLinks(how) => one("terminal", "app_links", Setting::Text(how.word().to_string())),
            Pick::WebLinks(how) => one("terminal", "web_links", Setting::Text(how.word().to_string())),
            Pick::ActivityIdle(on) => one("", "activity_idle", Setting::Bool(*on)),
            Pick::ActivityEachProcess(on) => one("", "activity_each_process", Setting::Bool(*on)),
            Pick::TabIconColour(colour) => one("", "tab_icon_colour", Setting::Text(colour.word().to_string())),
            Pick::TabIconTint(source) => one("", "tab_icon_tint", Setting::Text(source.word().to_string())),
            Pick::TabIconCount(cards) => one("", "tab_icon_count", Setting::Int(i64::from(config::TabIconCount::snapped(i64::from(*cards)).0))),
            Pick::TabsFill(on) => one("", "tabs_fill", Setting::Bool(*on)),
            Pick::ShellIcons(icons) => one("", "shell_icons", Setting::Text(icons.word().to_string())),
            Pick::TabNumbers(on) => one("", "tab_numbers", Setting::Bool(*on)),
            Pick::TabBounce(on) => one("", "tab_bounce", Setting::Bool(*on)),
            Pick::TabStatus(on) => one("", "tab_status", Setting::Bool(*on)),
            Pick::TabWords(on) => one("", "tab_words", Setting::Bool(*on)),
            Pick::NotifyCell(state, way, on) => one("notifications", config::grid::key(*state, *way), Setting::Bool(*on)),
            Pick::TabsHide(mode) => one("", "tabs_hide", Setting::Text(mode.word().to_string())),
            Pick::EyeGroup(group) => one("", "eye_group", Setting::Text(group.word().to_string())),
            Pick::ListSort(sort) => one("", "list_sort", Setting::Text(sort.word().to_string())),
            Pick::ListRows(rows) => one("", "list_rows", Setting::Text(rows.word().to_string())),
            Pick::ProjectOrder(order) => one("", "project_order", Setting::Text(order.word().to_string())),
            Pick::ThisMacName(text) if text.trim().is_empty() => vec![Change::Unset { table: "", key: "this_mac_name" }],
            Pick::ThisMacName(text) => one("", "this_mac_name", Setting::Text(text.trim().to_string())),
            Pick::CustomInstructions(text) if text.trim().is_empty() => vec![Change::Unset { table: "", key: "custom_instructions" }],
            Pick::CustomInstructions(text) => one("", "custom_instructions", Setting::Text(config::instructions_of(text))),
            Pick::CommitAsk(text) if text.trim().is_empty() => vec![Change::Unset { table: "prompts", key: "git_commit" }],
            Pick::CommitAsk(text) => one("prompts", "git_commit", Setting::Text(config::ask_words_of(text))),
            Pick::PullRequestAsk(text) if text.trim().is_empty() => vec![Change::Unset { table: "prompts", key: "git_pull_request" }],
            Pick::PullRequestAsk(text) => one("prompts", "git_pull_request", Setting::Text(config::ask_words_of(text))),
            Pick::ModelStars(agent, values) if values.is_empty() => vec![Change::Unset { table: "model_stars", key: agent }],
            Pick::ModelStars(agent, values) => one("model_stars", agent, Setting::List(values.clone())),
            Pick::ModelHidden(agent, values) if values.is_empty() => vec![Change::Unset { table: "model_hidden", key: agent }],
            Pick::ModelHidden(agent, values) => one("model_hidden", agent, Setting::List(values.clone())),
            Pick::AgentMenuOrder(ids) if ids.is_empty() => vec![Change::Unset { table: "agent_menu", key: "order" }],
            Pick::AgentMenuOrder(ids) => one("agent_menu", "order", Setting::List(ids.clone())),
            Pick::AgentMenuHidden(ids) if ids.is_empty() => vec![Change::Unset { table: "agent_menu", key: "hidden" }],
            Pick::AgentMenuHidden(ids) => one("agent_menu", "hidden", Setting::List(ids.clone())),
            Pick::SmallJobModel(agent, Some(model)) if !model.trim().is_empty() => one("small_job_model", agent, Setting::Text(model.trim().to_string())),
            Pick::SmallJobModel(agent, _) => vec![Change::Unset { table: "small_job_model", key: agent }],
            Pick::AgentProgram(agent, Some(line)) if !line.trim().is_empty() => one("agent_program", agent, Setting::Text(line.trim().to_string())),
            Pick::AgentProgram(agent, _) => vec![Change::Unset { table: "agent_program", key: agent }],
            Pick::AgentStart(agent, word, Some(value)) if !value.trim().is_empty() => {
                vec![Change::SetForAgent { agent, key: word.key(), value: Setting::Text(value.trim().to_string()) }]
            }
            Pick::AgentStart(agent, word, _) => vec![Change::ResetForAgent { agent, key: word.key() }],
            Pick::AgentResume(agent, crate::vendors::restart_words::Rule::Safe) => vec![Change::ResetForAgent { agent, key: "resume" }],
            Pick::AgentResume(agent, rule) => vec![Change::SetForAgent { agent, key: "resume", value: Setting::Text(rule.key().to_string()) }],
            Pick::LimitGoOn(on) => one("", "limit_go_on", Setting::Bool(*on)),
            // `calm` is what a file that says nothing has, so it takes the key out and leaves no line of its own.
            Pick::FileIcons(config::FileIcons::Calm) => vec![Change::Unset { table: "", key: "file_icons" }],
            Pick::FileIcons(icons) => one("", "file_icons", Setting::Text(icons.word().to_string())),
            Pick::CleanMergedAfter(days) => one("", "worktree_clean_days", Setting::Int(i64::from((*days).min(config::MOST_CLEAN_DAYS)))),
            Pick::CleanIdleAfter(days) => one("", "worktree_idle_days", Setting::Int(i64::from((*days).min(config::MOST_CLEAN_DAYS)))),
            Pick::WorktreeMaxCount(count) => one("", "worktree_max_count", Setting::Int(i64::from((*count).min(config::MOST_WORKTREE_COUNT)))),
            Pick::WorktreeMaxGb(gb) => one("", "worktree_max_gb", Setting::Int(i64::from((*gb).min(config::MOST_WORKTREE_GB)))),
            Pick::TabsSide(side) => one("", "tabs_side", Setting::Text(side.word().to_string())),
            Pick::TaskWorktree(how) => one("", "task_worktree", Setting::Text(how.word().to_string())),
            Pick::WorktreeMadeCommand(text) if text.trim().is_empty() => vec![Change::Unset { table: "", key: "worktree_made_command" }],
            Pick::WorktreeMadeCommand(text) => one("", "worktree_made_command", Setting::Text(text.trim().to_string())),
            Pick::WorktreeRemovedCommand(text) if text.trim().is_empty() => vec![Change::Unset { table: "", key: "worktree_removed_command" }],
            Pick::WorktreeRemovedCommand(text) => one("", "worktree_removed_command", Setting::Text(text.trim().to_string())),
            Pick::Chrome(row) => one("", "chrome", Setting::Text(row.word().to_string())),
            Pick::MachineOrder(names) => one("", "machine_order", Setting::List(names.clone())),
            Pick::SoundVolume(volume) => one("notifications", "sound_volume", Setting::Text(volume.word().to_string())),
            Pick::WorkingTone(tone) => one("notifications", config::grid::tone_key(config::grid::State::Working), Setting::Text(tone.word().to_string())),
            Pick::NeedsTone(tone) => one("notifications", config::grid::tone_key(config::grid::State::Needs), Setting::Text(tone.word().to_string())),
            Pick::ErrorTone(tone) => one("notifications", config::grid::tone_key(config::grid::State::Error), Setting::Text(tone.word().to_string())),
            Pick::DoneTone(tone) => one("notifications", config::grid::tone_key(config::grid::State::Done), Setting::Text(tone.word().to_string())),
            Pick::NoticePosition(place) => one("notifications", "position", Setting::Text(place.word().to_string())),
            Pick::TextContrast(contrast) => one("", "text_contrast", Setting::Text(contrast.word().to_string())),
            Pick::TintWithTheme(on) => one("", "tint_with_theme", Setting::Bool(*on)),
            Pick::FontSmoothing(how) => one("", "font_smoothing", Setting::Text(how.word().to_string())),
            Pick::DefaultProfile(name) if name.trim().is_empty() => vec![Change::Unset { table: "", key: "default_profile" }],
            Pick::DefaultProfile(name) => one("", "default_profile", Setting::Text(name.trim().to_string())),
            Pick::LimitsLeft(on) => one("", "limits_left", Setting::Bool(*on)),
            Pick::LimitNear(on) => one("", "limit_near", Setting::Bool(*on)),
            Pick::AskBeforeCloseRunning(on) => one("", "ask_before_close_running", Setting::Bool(*on)),
            Pick::AskBeforeUnpin(on) => one("", "ask_before_unpin", Setting::Bool(*on)),
            Pick::AskBeforeArchive(on) => one("", "ask_before_archive", Setting::Bool(*on)),
            Pick::RenameMachine { from, to } => vec![Change::RenameMachine { from: from.clone(), to: to.clone() }],
            Pick::LimitsInList(on) => one("", "limits_in_list", Setting::Bool(*on)),
            Pick::OfferCompact(on) => one("", "offer_compact", Setting::Bool(*on)),
            Pick::FenceAgents(on) => one("", "fence_agents", Setting::Bool(*on)),
            Pick::MostWorking(Some(most)) => one("", "max_working_threads", Setting::Int(i64::from(*most))),
            Pick::MostWorking(None) => vec![Change::Unset { table: "", key: "max_working_threads" }],
            Pick::TaskBudget(Some(dollars)) => one("", "task_budget", Setting::Int(i64::from(*dollars))),
            Pick::TaskBudget(None) => vec![Change::Unset { table: "", key: "task_budget" }],
            Pick::DrawVisuals(on) => one("", "draw_visuals", Setting::Bool(*on)),
            Pick::ThinkingSummaries(on) => one("", "thinking_summaries", Setting::Bool(*on)),
            Pick::ShowTips(on) => one("", "show_tips", Setting::Bool(*on)),
            Pick::ScratchThreads(on) => one("", "scratch_threads", Setting::Bool(*on)),
            Pick::PalettePanes(on) => one("", "palette_panes", Setting::Bool(*on)),
            Pick::ShowStatusBar(on) => one("", "show_status_bar", Setting::Bool(*on)),
            Pick::SceneFollow { plugin, follow } => vec![Change::SetPluginSetting {
                id: plugin.clone(),
                key: crate::plugin_scenes::Follow::SETTING.to_string(),
                value: Setting::Text(follow.word().to_string()),
            }],
            Pick::StripAt(edge) => one("", "strip_at", Setting::Text(edge.word().to_string())),
            Pick::TabsPlace(place) => {
                let layout = Change::Set {
                    table: "",
                    key: "tabs",
                    value: Setting::Text(
                        match place.layout() {
                            config::TabsLayout::Horizontal => "horizontal",
                            config::TabsLayout::Vertical => "vertical",
                        }
                        .to_string(),
                    ),
                };
                let (key, word) = match place {
                    config::TabsPlace::Top => ("strip_at", config::StripAt::Top.word()),
                    config::TabsPlace::Bottom => ("strip_at", config::StripAt::Bottom.word()),
                    config::TabsPlace::Left => ("tabs_side", config::TabsSide::Left.word()),
                    config::TabsPlace::Right => ("tabs_side", config::TabsSide::Right.word()),
                };
                vec![layout, Change::Set { table: "", key, value: Setting::Text(word.to_string()) }]
            }
            Pick::PaneGlass(on) => one("", "pane_glass", Setting::Bool(*on)),
            Pick::WindowFollowsList(on) => one("", "window_follows_list", Setting::Bool(*on)),
            Pick::TabsWheel(on) => one("", "tabs_wheel", Setting::Bool(*on)),
            Pick::ComputersOnlyOnline(on) => one("", "computers_only_online", Setting::Bool(*on)),
            Pick::ComputersShown(names) => one("", "computers_shown", Setting::List(names.clone())),
            Pick::Language(language) => one("", "language", Setting::Text(language.word().to_string())),
            Pick::WorktreeDir(text) if text.trim().is_empty() => vec![Change::Unset { table: "", key: "worktree_dir" }],
            Pick::WorktreeDir(text) => one("", "worktree_dir", Setting::Text(text.trim().to_string())),
            Pick::WorktreeBranchPrefix(None) => vec![Change::Unset { table: "", key: "worktree_branch_prefix" }],
            Pick::WorktreeBranchPrefix(Some(text)) => one("", "worktree_branch_prefix", Setting::Text(text.trim().to_string())),
            Pick::BrowserSearch(engine) => one("", "browser_search", Setting::Text(engine.word().to_string())),
            Pick::BrowserZoom(percent) => one("", "browser_zoom", Setting::Int(i64::from(*percent))),
            Pick::ShowIgnoredFiles(on) => one("", "show_ignored_files", Setting::Bool(*on)),
            Pick::MergeDropAgentLine(on) => one("", "merge_drop_agent_line", Setting::Bool(*on)),
            Pick::ChainHints(on) => one("", "chain_hints", Setting::Bool(*on)),
            Pick::AnimationStyle(style) => one("", "animation_style", Setting::Text(style.word().to_string())),
            Pick::AppIconArt(art) => one("", "app_icon_art", Setting::Text(art.word().to_string())),
            Pick::DiffColours(choice) => one("", "diff_colours", Setting::Text(choice.word().to_string())),
            Pick::GlassAmount(steps) => one("", "glass_amount", Setting::Int(i64::from(config::GlassAmount::snapped(i64::from(*steps)).0))),
            Pick::FontBoldItalic(how) => vec![
                Change::Set { table: "font", key: "bold_italic", value: Setting::Text(how.word().to_string()) },
                Change::Unset { table: "font", key: "force_styles" },
            ],
            Pick::HidePrivate(on) => one("", "hide_private", Setting::Bool(*on)),
            Pick::FontCodeFamily(family) => one("font", "code_family", Setting::Text(family.clone())),
            Pick::FontCodeSize(percent) => one("font", "code_size", Setting::Int(percent.round() as i64)),
            Pick::UiFont(family) => one("", "ui_font", Setting::Text(family.clone())),
            Pick::ListButtons(order) => one("", "list_buttons", Setting::Text(order.word().to_string())),
            Pick::SshAgent(choice) => one("", "ssh_agent", Setting::Text(choice.word().to_string())),
            Pick::SshAgentPath(text) if text.trim().is_empty() => vec![Change::Unset { table: "", key: "ssh_agent_path" }],
            Pick::SshAgentPath(text) => one("", "ssh_agent_path", Setting::Text(text.trim().to_string())),
            Pick::ComputerIcons(list) => one("", "computer_icons", Setting::List(list.clone())),
            Pick::ComputersHidden(list) => one("", "computers_hidden", Setting::List(list.clone())),
            Pick::PaletteKeepsText(on) => one("", "palette_keeps_text", Setting::Bool(*on)),
            Pick::ResetRow(keys) => keys.iter().map(|&(table, key)| Change::Unset { table, key }).collect(),
            Pick::TrackpadGestures(on) => one("", "trackpad_gestures", Setting::Bool(*on)),
            Pick::ShowWindowOnLaunch(on) => one("", "show_window_on_launch", Setting::Bool(*on)),
            Pick::LogLevel(level) => one("", "log_level", Setting::Text(level.word().to_string())),
            Pick::ProjectName(folder, words) => about_change(folder, "name", words.as_deref()),
            Pick::ProjectLogo(folder, words) => about_change(folder, "logo", words.as_deref()),
            Pick::ProjectRemoved(folder, true) => vec![Change::SetForProject { folder: folder.clone(), table: "", key: "removed", value: Setting::Bool(true) }],
            Pick::ProjectRemoved(folder, false) => vec![Change::ResetForProject { folder: folder.clone(), table: "", key: "removed" }],
            Pick::UpdateAutomation { check, download, install } => {
                let mut changes = vec![Change::Set { table: "", key: "check_updates", value: Setting::Bool(*check) }];
                changes.extend(download.map(|on| Change::Set { table: "", key: "download_updates", value: Setting::Bool(on) }));
                changes.extend(install.map(|on| Change::Set { table: "", key: "install_updates", value: Setting::Bool(on) }));
                changes
            }
            Pick::PutAwayAt(at) => one("", "put_away_at", Setting::Text(at.word().to_string())),
            Pick::NavButtons(on) => one("", "nav_buttons", Setting::Bool(*on)),
            Pick::ComputersDisconnected(names) => one("", "computers_disconnected", Setting::List(names.clone())),
            Pick::SceneSetting { plugin, key, word } => vec![Change::SetPluginSetting { id: plugin.clone(), key: key.clone(), value: Setting::Text(word.clone()) }],
            Pick::QuickTerminal(on) => one("quick_terminal", "enabled", Setting::Bool(*on)),
            Pick::QuickDisplay(display) => one("quick_terminal", "display", Setting::Text(display.word().to_string())),
            Pick::QuickEdge(edge) => one("quick_terminal", "edge", Setting::Text(edge.word().to_string())),
            Pick::QuickWidth(percent) => one("quick_terminal", "width", Setting::Int(i64::from((*percent).clamp(config::QUICK_SHARE_LEAST, config::QUICK_SHARE_MOST)))),
            Pick::QuickHeight(percent) => one("quick_terminal", "height", Setting::Int(i64::from((*percent).clamp(config::QUICK_SHARE_LEAST, config::QUICK_SHARE_MOST)))),
            Pick::QuickHideOnBlur(on) => one("quick_terminal", "hide_on_blur", Setting::Bool(*on)),
            Pick::QuickHideDuringSharing(on) => one("quick_terminal", "hide_during_sharing", Setting::Bool(*on)),
            Pick::StrokeWeight(word) => vec![
                Change::Set { table: "font", key: "stroke_weight", value: Setting::Text(word.word().to_string()) },
                Change::Unset { table: "font", key: "weight" },
                Change::Unset { table: "font", key: "thicken" },
                Change::Unset { table: "font", key: "thin" },
            ],
            Pick::TabSays(says) => {
                let mut changes = Pick::TabStatus(says.mark()).changes();
                changes.extend(Pick::TabWords(says.words()).changes());
                changes
            }
            Pick::ExtendedPalettes(on) => {
                let mut changes = Pick::ExtendedPaletteDark(*on).changes();
                changes.extend(Pick::ExtendedPaletteLight(*on).changes());
                changes
            }
            Pick::Compact(on) => {
                let (density, style) = if *on { (config::Density::Compact, config::PaneStyle::Compact) } else { (config::Density::Comfortable, config::PaneStyle::Comfortable) };
                vec![
                    Change::Set { table: "", key: "density", value: Setting::Text(density.word().to_string()) },
                    Change::Set { table: "", key: "pane_style", value: Setting::Text(style.word().to_string()) },
                ]
            }
            Pick::FocusLine(None) => Pick::FocusBorder(false).changes(),
            Pick::FocusLine(Some(colour)) => {
                let mut changes = Pick::FocusBorder(true).changes();
                changes.extend(Pick::FocusBorderColor(*colour).changes());
                changes
            }
            Pick::SecureKeyboardChoice(choice) => {
                let (always, at_prompts) = choice.keys();
                let mut changes = Pick::SecureKeyboardEntry(always).changes();
                changes.extend(at_prompts.map(|on| Pick::AutoSecureInput(on).changes()).unwrap_or_default());
                changes
            }
            Pick::AgentsMaySwitchMode(on) => one("", "agents_may_switch_mode", Setting::Bool(*on)),
            Pick::SpeechVoice(voice) if voice.trim().is_empty() => vec![Change::Unset { table: "voice", key: "speech_voice" }],
            Pick::SpeechVoice(voice) => one("voice", "speech_voice", Setting::Text(voice.trim().to_string())),
            Pick::SubscriptionVoice(name) => one("voice", "subscription_voice", Setting::Text(name.clone())),
            Pick::PiperVoice(path) => one("voice", "piper_model", Setting::Text(path.clone())),
            Pick::PiperFile(model, path) => vec![
                Change::Set { table: "voice", key: if *model { "piper_model" } else { "piper_binary" }, value: Setting::Text(path.clone()) },
                Change::Set { table: "voice", key: "piper_disabled", value: Setting::Bool(true) },
            ],
            Pick::PiperDisabled(disabled) => one("voice", "piper_disabled", Setting::Bool(*disabled)),
            Pick::SpeechService(enabled) => one("voice", "speech_service_enabled", Setting::Bool(*enabled)),
            Pick::SpeechRate(rate) => one("voice", "speech_rate", Setting::Text(rate.word().to_string())),
            Pick::CallMode(mode) => one("voice", "call_mode", Setting::Text(mode.word().to_string())),
            Pick::DictationRecognizer(kind) => one("voice", "recognizer", Setting::Text(kind.word().to_string())),
            Pick::VoiceTerm(edit) => vec![Change::VoiceTerm(edit.clone())],
            Pick::SidebarList { plugin, list, clear } => {
                let key = crate::plugin_host::sidebar_list::CHOICE_KEY;
                let chosen = !list.trim().is_empty();
                let aside = clear.iter().filter(|other| chosen && *other != plugin).map(|other| Change::SetPluginSetting { id: other.clone(), key: key.to_string(), value: Setting::Text(String::new()) });
                aside.chain([Change::SetPluginSetting { id: plugin.clone(), key: key.to_string(), value: Setting::Text(list.clone()) }]).collect()
            }
            Pick::BoardSections { plugin, sections } => {
                vec![Change::SetPluginSetting { id: plugin.clone(), key: crate::plugin_host::board_sections::CHOICE_KEY.to_string(), value: Setting::List(sections.clone()) }]
            }
            Pick::SidebarAddOn { plugin, on } => {
                vec![Change::SetPluginSetting { id: plugin.clone(), key: crate::plugin_host::sidebar_list::ADD_ON_KEY.to_string(), value: Setting::Bool(*on) }]
            }
            Pick::ComputerForWork { name, workers, folders } => {
                vec![Change::SetComputerForWork { name: name.clone(), workers: *workers, folders: folders.clone() }]
            }
        }
    }

    /// What the same pick writes when it is made for ONE project (`folder`, as the file names it): its keys, in the project's table. A key
    /// that no project may say (`config::project::ALLOWED`) is not written for a project at all, so a pick of such a setting writes nothing.
    pub fn changes_for(&self, folder: &str) -> Vec<Change> {
        self.changes()
            .into_iter()
            .filter_map(|change| match change {
                Change::Set { table, key, value } if config::project::Key::of(table, key).is_some() => {
                    Some(Change::SetForProject { folder: folder.to_string(), table, key, value })
                }
                _ => None,
            })
            .collect()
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
                return Err(tr_f!("an [[acp_agent]] called {name} is in the settings file already", name = name));
            }
            table.decor_mut().set_prefix("\n");
            tables.push(table);
        }
        Some(_) => return Err(tr!("`acp_agent` is not a list of tables, so an agent cannot be added to it").to_string()),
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
        item.as_table_like_mut().ok_or_else(|| tr_f!("`{table}` is not a table, so `{key}` cannot be set in it", table = table, key = key))?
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
        Some(_) => return Err(tr_f!("`{array}` is not a list of tables, so an entry cannot be added to it", array = array)),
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
        Some(_) => return Err(tr!("`forward` is not a list of tables, so a forward cannot be added to it").to_string()),
    }
    Ok(())
}

/// What the reader calls an entry of a list of tables (`Config::settled`): its `name`, and for a `[[forward]]` that says none, the computer and the port here (`box:4000`), which is the name
/// that Settings holds a forward by when a hand wrote it without one.
fn called(array: &str, entry: &dyn toml_edit::TableLike) -> Option<String> {
    if let Some(name) = entry.get("name").and_then(Item::as_str).filter(|name| !name.trim().is_empty()) {
        return Some(name.to_string());
    }
    if array != "forward" {
        return None;
    }
    let machine = entry.get("machine").and_then(Item::as_str)?.trim();
    let port = entry.get("local")?;
    let local = port.as_integer().or_else(|| port.as_str().and_then(|text| text.trim().parse::<i64>().ok()))?;
    Some(format!("{machine}:{local}"))
}

/// Whether `entry`, an entry of the list of tables `array`, has `value` for `key`: for the `name` of a `[[forward]]`, what the reader calls it (`called`).
fn says(array: &str, entry: &dyn toml_edit::TableLike, key: &str, value: &str) -> bool {
    if array == "forward" && key == "name" {
        return called(array, entry).as_deref() == Some(value);
    }
    entry.get(key).and_then(Item::as_str) == Some(value)
}

/// Sets `key` in the entry of the list of tables `array` that is called `name`. The name is held up as the reader of the config holds it up: a schedule's as `schedule_word` has it (a space or a slash is
/// a dash), the name of any other entry by its words made one (a space or a dash is the same, as `config` makes them one word), and the letters of both in the one form (`fold::lower`).
fn set_in_entry(doc: &mut DocumentMut, array: &str, name: &str, key: &str, value: Value) -> Result<(), String> {
    let word = |text: &str| if array == "schedule" { config::rig_held(text) } else { rename::word(text) };
    let wanted = word(name);
    let table = match doc.as_table_mut().get_mut(array) {
        Some(Item::ArrayOfTables(tables)) => tables.iter_mut().find(|table| called(array, &**table).is_some_and(|one| word(&one) == wanted)),
        _ => None,
    };
    let Some(table) = table else {
        return Err(tr_f!("no [[{array}]] in the settings file is called {name}", array = array, name = name));
    };
    put_value(table, key, value);
    Ok(())
}

/// Puts `key` in `table` as `value`. What is said after an old value on its line (a comment) stays.
fn put_value(table: &mut Table, key: &str, value: Value) {
    match table.get_mut(key) {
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
}

/// Sets `key` (in the sub-table `table`, or the project's own table where that is empty) of `[projects."folder"]`, and makes the tables that
/// are not there yet. A table of the folder that is there is the one that is written, however it is spelled in the file (a header, dotted
/// keys or an inline table).
fn set_for_project(doc: &mut DocumentMut, folder: &str, table: &str, key: &str, value: Value) -> Result<(), String> {
    if folder.trim().is_empty() || folder.contains(char::is_control) {
        return Err("a project's settings need a folder to be written under".to_string());
    }
    let had_content = doc.iter().next().is_some();
    let root = doc.as_table_mut();
    let projects = root.entry("projects").or_insert_with(|| {
        let mut all = Table::new();
        all.set_implicit(true);
        Item::Table(all)
    });
    let projects = projects.as_table_like_mut().ok_or_else(|| tr!("`projects` is not a table, so a project's settings cannot be set in it").to_string())?;
    let project = projects.entry(folder).or_insert_with(|| {
        let mut one = Table::new();
        // The table of a project stands apart from what is before it; one that holds only a sub-table has no header of its own.
        one.decor_mut().set_prefix(if had_content { "\n" } else { "" });
        one.set_implicit(!table.is_empty());
        Item::Table(one)
    });
    let mut target = project
        .as_table_like_mut()
        .ok_or_else(|| tr_f!("`projects.\"{folder}\"` is not a table, so `{key}` cannot be set in it", folder = folder, key = key))?;
    if !table.is_empty() {
        let sub = target.entry(table).or_insert_with(|| {
            let mut sub = Table::new();
            sub.decor_mut().set_prefix("\n");
            Item::Table(sub)
        });
        target = sub.as_table_like_mut().ok_or_else(|| tr_f!("`projects.\"{folder}\".{table}` is not a table, so `{key}` cannot be set in it", folder = folder, table = table, key = key))?;
    }
    match target.get_mut(key) {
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

/// Takes `key` out of `[projects."folder"]` (or of its sub-table `table`), and the tables that it leaves empty. What is not there is already
/// the general one: nothing to do. The table of a project is the first thing of a file that was only comments before a project said anything (the template is), and the words at the top of the file stay
/// when it goes.
fn reset_for_project(doc: &mut DocumentMut, folder: &str, table: &str, key: &str) -> Result<(), String> {
    keeping_the_words_at_the_top(doc, |doc| take_out_of_project(doc, folder, table, key))
}

/// What `reset_for_project` takes out, and not the care for the words at the top of the file.
fn take_out_of_project(doc: &mut DocumentMut, folder: &str, table: &str, key: &str) -> Result<(), String> {
    let root = doc.as_table_mut();
    let Some(projects) = root.get_mut("projects") else {
        return Ok(());
    };
    let projects = projects.as_table_like_mut().ok_or_else(|| tr!("`projects` is not a table, so a project's settings cannot be taken out of it").to_string())?;
    let Some(project) = projects.get_mut(folder) else {
        return Ok(());
    };
    let project = project.as_table_like_mut().ok_or_else(|| tr_f!("`projects.\"{folder}\"` is not a table, so `{key}` cannot be taken out of it", folder = folder, key = key))?;
    if table.is_empty() {
        project.remove(key);
    } else if let Some(sub) = project.get_mut(table) {
        let sub = sub.as_table_like_mut().ok_or_else(|| tr_f!("`projects.\"{folder}\".{table}` is not a table, so `{key}` cannot be taken out of it", folder = folder, table = table, key = key))?;
        sub.remove(key);
        if sub.is_empty() {
            project.remove(table);
        }
    }
    if project.is_empty() {
        projects.remove(folder);
    }
    if projects.is_empty() {
        root.remove("projects");
    }
    Ok(())
}

/// Sets `key` in `[agent_start.AGENT]`, and makes the tables that are not there yet: the table of an agent stands apart from what is before it, and `[agent_start]` has
/// no header of its own while it holds only the tables of agents. A table of the agent that is there is the one that is written, however it is spelled in the file (a
/// header, dotted keys or an inline table).
fn set_for_agent(doc: &mut DocumentMut, agent: &str, key: &str, value: Value) -> Result<(), String> {
    let had_content = doc.iter().next().is_some();
    let root = doc.as_table_mut();
    let all = root.entry("agent_start").or_insert_with(|| {
        let mut all = Table::new();
        all.set_implicit(true);
        Item::Table(all)
    });
    let all = all.as_table_like_mut().ok_or_else(|| tr!("`agent_start` is not a table, so what an agent starts with cannot be set in it").to_string())?;
    let one = all.entry(agent).or_insert_with(|| {
        let mut one = Table::new();
        one.decor_mut().set_prefix(if had_content { "\n" } else { "" });
        Item::Table(one)
    });
    let one = one.as_table_like_mut().ok_or_else(|| tr_f!("`agent_start.{agent}` is not a table, so `{key}` cannot be set in it", agent = agent, key = key))?;
    match one.get_mut(key) {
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
            one.insert(key, Item::Value(value));
        }
    }
    Ok(())
}

/// What a choice of how an agent opens (`Pick::AcpAgent`) writes in the agent's own table, for an agent that has a card: the Terminal is written as `open_in = "terminal"`, and the Thread, which is what an
/// agent opens as where nothing is said, takes the word out and leaves no line of its own. An agent that no card knows has no table, and its choice is the older lists' alone.
fn open_in_change(name: &str, thread: bool) -> Option<Change> {
    let agent = crate::vendors::by_name(name)?.spec().key;
    Some(if thread {
        Change::ResetForAgent { agent, key: config::OpenIn::KEY }
    } else {
        Change::SetForAgent { agent, key: config::OpenIn::KEY, value: Setting::Text(config::OpenIn::Terminal.word().to_string()) }
    })
}

/// Takes `key` out of `[agent_start.AGENT]`, and the tables that it leaves empty. What is not there is already as the agent chooses it: nothing to do. The words at the top of the file stay when the table of
/// the agent is the first thing of it (`reset_for_project`).
fn reset_for_agent(doc: &mut DocumentMut, agent: &str, key: &str) -> Result<(), String> {
    keeping_the_words_at_the_top(doc, |doc| take_out_of_agent(doc, agent, key))
}

/// What `reset_for_agent` takes out, and not the care for the words at the top of the file.
fn take_out_of_agent(doc: &mut DocumentMut, agent: &str, key: &str) -> Result<(), String> {
    let root = doc.as_table_mut();
    let Some(all) = root.get_mut("agent_start") else {
        return Ok(());
    };
    let all = all.as_table_like_mut().ok_or_else(|| tr!("`agent_start` is not a table, so what an agent starts with cannot be taken out of it").to_string())?;
    let Some(one) = all.get_mut(agent) else {
        return Ok(());
    };
    let one = one.as_table_like_mut().ok_or_else(|| tr_f!("`agent_start.{agent}` is not a table, so `{key}` cannot be taken out of it", agent = agent, key = key))?;
    one.remove(key);
    if one.is_empty() {
        all.remove(agent);
    }
    if all.is_empty() {
        root.remove("agent_start");
    }
    Ok(())
}

/// Adds or removes `id` in `[plugins] enabled`, preserving comments and order.
fn set_plugin_enabled_in_doc(doc: &mut DocumentMut, id: &str, enabled: bool) -> Result<(), String> {
    if !crate::plugin_host::is_valid_plugin_id(id) {
        return Err(tr_f!("`{id}` is not a valid plugin id", id = id));
    }
    set_plugin_list_in_doc(doc, "enabled", id, enabled)
}

/// A plugin of the person's own folder: turning it on puts the id in `enabled` and takes it out of `disabled`, and turning it off takes it out of `enabled`. An id that both lists name is off (`plugin_included::on_ids`),
/// so a `disabled` that stood from a time before (a plugin of the app's of that name, or a hand-written line) would hold the plugin off while the window and `cursio plugin enable` say that it is on.
fn set_own_plugin_in_doc(doc: &mut DocumentMut, id: &str, enabled: bool) -> Result<(), String> {
    set_plugin_enabled_in_doc(doc, id, enabled)?;
    if enabled {
        set_plugin_list_in_doc(doc, "disabled", id, false)?;
    }
    Ok(())
}

/// A plugin that comes with the app is on unless `[plugins] disabled` names it: turning it off writes its id there (and takes it out of `enabled`, where a person may have put it), and turning it on
/// takes the id out of `disabled` and writes nothing else, because a file that says nothing of the plugin is how it is on.
fn set_included_plugin_in_doc(doc: &mut DocumentMut, id: &str, on: bool) -> Result<(), String> {
    if !crate::plugin_host::is_valid_plugin_id(id) {
        return Err(tr_f!("`{id}` is not a valid plugin id", id = id));
    }
    if on {
        return set_plugin_list_in_doc(doc, "disabled", id, false);
    }
    set_plugin_list_in_doc(doc, "enabled", id, false)?;
    set_plugin_list_in_doc(doc, "disabled", id, true)
}

/// Puts `id` in the list `[plugins] <list>` (`present`) or takes it out, preserving comments and order. The table and the list are made where an id is put in and they are not there; nothing is
/// made to take one out.
fn set_plugin_list_in_doc(doc: &mut DocumentMut, list: &str, id: &str, present: bool) -> Result<(), String> {
    let had_content = doc.iter().next().is_some();
    let root = doc.as_table_mut();
    if !present && root.get("plugins").is_none() {
        return Ok(());
    }
    let plugins_item = root.entry("plugins").or_insert_with(|| {
        let mut fresh = Table::new();
        fresh.decor_mut().set_prefix(if had_content { "\n" } else { "" });
        Item::Table(fresh)
    });
    let plugins_table = plugins_item
        .as_table_like_mut()
        .ok_or_else(|| tr_f!("`plugins` is not a table, so `{list}` cannot be set in it", list = list))?;
    if plugins_table.get(list).is_none() {
        if !present {
            return Ok(());
        }
        let mut arr = Value::Array(Array::new());
        arr.decor_mut().set_prefix(" ");
        plugins_table.insert(list, Item::Value(arr));
    }
    let ids = plugins_table
        .get_mut(list)
        .and_then(Item::as_array_mut)
        .ok_or_else(|| tr_f!("`plugins.{list}` is not a list, so a plugin cannot be added to it", list = list))?;
    // The reader takes the blanks round an id for none (`Config::settled`), so an id is found as the reader has it.
    if present {
        if !ids.iter().any(|one| one.as_str().is_some_and(|one| one.trim() == id)) {
            ids.push(id);
        }
    } else {
        let first = ids.iter().next().and_then(|one| one.as_str()).map(str::to_string);
        ids.retain(|one| !one.as_str().is_some_and(|one| one.trim() == id));
        if ids.iter().next().and_then(|one| one.as_str()) != first.as_deref()
            && let Some(now) = ids.iter_mut().next()
            && !now
                .decor()
                .prefix()
                .and_then(|prefix| prefix.as_str())
                .is_some_and(|prefix| prefix.contains('\n'))
        {
            now.decor_mut().set_prefix("");
        }
    }
    Ok(())
}

/// Sets `key = value` inside `[plugin.<id>]`, creating `[plugin.<id>]` if it does not exist yet.
fn set_plugin_setting_in_doc(doc: &mut DocumentMut, id: &str, key: &str, value: Value) -> Result<(), String> {
    if !crate::plugin_host::is_valid_plugin_id(id) {
        return Err(tr_f!("`{id}` is not a valid plugin id", id = id));
    }
    if key.trim().is_empty() {
        return Err("a plugin setting key cannot be empty".to_string());
    }
    let had_content = doc.iter().next().is_some();
    let root = doc.as_table_mut();
    let parent_item = root.entry("plugin").or_insert_with(|| {
        let mut parent = Table::new();
        parent.set_implicit(true);
        Item::Table(parent)
    });
    let parent_table = parent_item
        .as_table_like_mut()
        .ok_or_else(|| "`plugin` is not a table, so `[plugin.<id>]` cannot be set in it".to_string())?;
    let sub_item = parent_table.entry(id).or_insert_with(|| {
        let mut sub = Table::new();
        sub.decor_mut().set_prefix(if had_content { "\n" } else { "" });
        Item::Table(sub)
    });
    let sub_table = sub_item
        .as_table_like_mut()
        .ok_or_else(|| tr_f!("`plugin.{id}` is not a table, so `{key}` cannot be set in it", id = id, key = key))?;
    match sub_table.get_mut(key) {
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
            sub_table.insert(key, Item::Value(value));
        }
    }
    Ok(())
}

/// Takes the id out of `[plugins] enabled` and `[plugins] disabled` and the table `[plugin.<id>]` out; `[plugin]` goes with its last table.
fn forget_plugin_in_doc(doc: &mut DocumentMut, id: &str) -> Result<(), String> {
    set_plugin_enabled_in_doc(doc, id, false)?;
    set_plugin_list_in_doc(doc, "disabled", id, false)?;
    let root = doc.as_table_mut();
    let emptied = match root.get_mut("plugin").and_then(Item::as_table_like_mut) {
        Some(parent) => {
            parent.remove(id);
            parent.is_empty()
        }
        None => false,
    };
    if emptied {
        root.remove("plugin");
    }
    Ok(())
}

/// Puts `key` in `table` as this text, or takes it out when there is nothing to say.
fn put_text(table: &mut Table, key: &str, text: Option<&str>) {
    match text.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => put_value(table, key, Value::from(text)),
        None => {
            table.remove(key);
        }
    }
}

// ---- schedules -------------------------------------------------------------------------

const SCHEDULES_NOT_TABLES: &str = tr_const!("`schedule` is not written as [[schedule]] tables, so an automation cannot be changed from here: change it in the file");

/// The keys of a schedule that its form knows, in the order a person writes them. What is not among them is not touched.
fn put_schedule(table: &mut Table, fields: &ScheduleFields) {
    put_value(table, "name", Value::from(config::rig_word(&fields.name)));
    put_value(table, "when", Value::from(fields.when.trim()));
    table.remove("rig");
    put_text(table, "agent", fields.agent.as_deref());
    put_text(table, "command", fields.command.as_deref());
    put_text(table, "project", fields.project.as_deref());
    put_text(table, "prompt", fields.prompt.as_deref());
    put_text(table, "only_if", fields.only_if.as_deref());
    put_text(table, "about", fields.about.as_deref());
    // Skipping is what a schedule does without the word: it is written only where the file has the key already.
    if fields.queue {
        put_value(table, "on_overlap", Value::from("queue"));
    } else if table.contains_key("on_overlap") {
        put_value(table, "on_overlap", Value::from("skip"));
    }
}

/// The `[[schedule]]` tables of the file (none when there are none), or why they cannot be changed.
fn schedule_tables(doc: &mut DocumentMut) -> Result<Option<&mut ArrayOfTables>, String> {
    match doc.as_table_mut().get_mut("schedule") {
        None => Ok(None),
        Some(Item::ArrayOfTables(tables)) => Ok(Some(tables)),
        Some(_) => Err(tr!(SCHEDULES_NOT_TABLES).to_string()),
    }
}

/// Where the schedule of that name is among the tables.
fn schedule_at(tables: &ArrayOfTables, name: &str) -> Option<usize> {
    let wanted = config::rig_held(name);
    tables.iter().position(|one| one.get("name").and_then(Item::as_str).is_some_and(|there| config::rig_held(there) == wanted))
}

/// A name that says something: the reader leaves a schedule without one out, and says so by its place in the file.
fn named_schedule(fields: &ScheduleFields) -> Result<(), String> {
    if config::rig_word(&fields.name).is_empty() {
        return Err("a schedule needs a name".to_string());
    }
    Ok(())
}

/// Adds a `[[schedule]]` with the keys of `fields`, as the last of them, standing apart from what is before it.
fn add_schedule(doc: &mut DocumentMut, fields: &ScheduleFields) -> Result<(), String> {
    named_schedule(fields)?;
    let had_content = doc.iter().next().is_some();
    let mut table = Table::new();
    put_schedule(&mut table, fields);
    // A new entry says where and on what clock it runs; an old one is never told (`update_schedule`).
    put_text(&mut table, "tz", fields.tz.as_deref());
    put_text(&mut table, "machine", fields.machine.as_deref());
    let root = doc.as_table_mut();
    match root.get_mut("schedule") {
        None => {
            table.decor_mut().set_prefix(if had_content { "\n" } else { "" });
            let mut tables = ArrayOfTables::new();
            tables.push(table);
            root.insert("schedule", Item::ArrayOfTables(tables));
        }
        Some(Item::ArrayOfTables(tables)) => {
            if schedule_at(tables, &fields.name).is_some() {
                return Err(tr_f!("a [[schedule]] called {} is in the settings file already", config::rig_word(&fields.name)));
            }
            table.decor_mut().set_prefix("\n");
            tables.push(table);
        }
        Some(_) => return Err(tr!(SCHEDULES_NOT_TABLES).to_string()),
    }
    Ok(())
}

/// Changes the `[[schedule]]` called `name` to say the keys of `fields`.
fn update_schedule(doc: &mut DocumentMut, name: &str, fields: &ScheduleFields) -> Result<(), String> {
    named_schedule(fields)?;
    let missing = || tr_f!("no [[schedule]] in the settings file is called {name}", name = name);
    let tables = schedule_tables(doc)?.ok_or_else(missing)?;
    let at = schedule_at(tables, name).ok_or_else(missing)?;
    // A new name is not the name of another schedule.
    if config::rig_held(&fields.name) != config::rig_held(name) && schedule_at(tables, &fields.name).is_some() {
        return Err(tr_f!("a [[schedule]] called {} is in the settings file already", config::rig_word(&fields.name)));
    }
    if let Some(table) = tables.get_mut(at) {
        put_schedule(table, fields);
    }
    Ok(())
}

/// The keys of a `[[schedule]]` table that its form knows, as the table says them: the same as `ScheduleFields::of_entry` says of the entry that the reader takes from it (`held_word`).
fn fields_in(table: &Table) -> ScheduleFields {
    let text = |key: &str| table.get(key).and_then(Item::as_str).and_then(held_word);
    ScheduleFields {
        name: config::rig_word(table.get("name").and_then(Item::as_str).unwrap_or_default()),
        when: table.get("when").and_then(Item::as_str).unwrap_or_default().trim().to_string(),
        project: text("project"),
        agent: text("agent"),
        prompt: text("prompt"),
        command: text("command"),
        only_if: text("only_if"),
        about: text("about"),
        queue: table.get("on_overlap").and_then(Item::as_str) == Some("queue"),
        tz: None,
        machine: None,
    }
}

/// Whether two says of an entry agree on what a Save of its form is held to: not the name (the entry is found by it, as the file holds names up), and not the zone or the Computer (a change never writes them).
fn same_keys(a: &ScheduleFields, b: &ScheduleFields) -> bool {
    (&a.when, &a.project, &a.agent, &a.prompt, &a.command, &a.only_if, &a.about, a.queue) == (&b.when, &b.project, &b.agent, &b.prompt, &b.command, &b.only_if, &b.about, b.queue)
}

/// Whether the `[[schedule]]` called `name` still says what `was` says (`Change::UpdateScheduleFrom`), in the document as the changes before this one left it. If not, why in words, and where the entry stands
/// now as the reader takes it. The entry is found as `update_schedule` finds the one to change, so what is held to a name here is what is changed under it there.
fn still_as_asked(doc: &DocumentMut, name: &str, was: &ScheduleFields) -> Result<(), (String, Moved)> {
    let tables = match doc.as_table().get("schedule") {
        Some(Item::ArrayOfTables(tables)) => Some(tables),
        // Not written as tables: `update_schedule` says so, in its own words.
        Some(_) => return Ok(()),
        None => None,
    };
    let wanted = config::rig_held(name);
    let table = tables.and_then(|tables| tables.iter().find(|one| one.get("name").and_then(Item::as_str).is_some_and(|there| config::rig_held(there) == wanted)));
    let words = match table {
        Some(table) if same_keys(&fields_in(table), was) => return Ok(()),
        // Said after the path of the file, as the other words of the writer are (`install::rewrite_pausing`).
        Some(_) => tr_f!("says something else of the [[schedule]] called {name} than when the form was opened, so nothing is written", name = config::rig_word(name)),
        None => tr_f!("no [[schedule]] in the settings file is called {name}", name = name),
    };
    let now = schedules_in(&doc.to_string()).into_iter().find(|one| config::rig_held(&one.name) == wanted);
    Err((words, Moved { now }))
}

/// What a table's comment says that is not about the table: the words before the last blank line of what stands over it
/// (a header of the file, a word over a section). The lines that touch the table are its own.
fn detached_head(prefix: &str) -> &str {
    let (mut at, mut cut) = (0, 0);
    for line in prefix.split_inclusive('\n') {
        at += line.len();
        if line.trim().is_empty() {
            cut = at;
        }
    }
    let head = &prefix[..cut];
    if head.trim().is_empty() { "" } else { head }
}

/// Takes the `[[schedule]]` called `name` out, with the comment that touches it. A comment that stands apart over it is not
/// about it, and stays: with the next schedule, or at the end of the file where there is none. The last schedule takes the
/// list with it, as if none had ever been.
fn remove_schedule(doc: &mut DocumentMut, name: &str) -> Result<(), String> {
    let missing = || tr_f!("no [[schedule]] in the settings file is called {name}", name = name);
    let tables = schedule_tables(doc)?.ok_or_else(missing)?;
    let at = schedule_at(tables, name).ok_or_else(missing)?;
    let prefix = tables.get(at).and_then(|table| table.decor().prefix()).and_then(|prefix| prefix.as_str()).unwrap_or("");
    let head = detached_head(prefix).to_string();
    tables.remove(at);
    let mut kept_head = head.is_empty();
    if !head.is_empty()
        && let Some(next) = tables.get_mut(at)
    {
        let after = next.decor().prefix().and_then(|prefix| prefix.as_str()).unwrap_or("").to_string();
        // The head ends in a blank line already: the one that stood between the two is not asked for twice.
        next.decor_mut().set_prefix(format!("{head}{}", after.trim_start_matches('\n')));
        kept_head = true;
    }
    if tables.is_empty() {
        doc.as_table_mut().remove("schedule");
    }
    if !kept_head {
        let trailing = doc.trailing().as_str().unwrap_or_default().to_string();
        doc.set_trailing(format!("{trailing}{}\n", head.trim_end_matches('\n')));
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
                if tables.get(at).is_some_and(|table| says(array, table, key, value)) {
                    tables.remove(at);
                } else {
                    at += 1;
                }
            }
            tables.is_empty()
        }
        Some(Item::Value(Value::Array(values))) => {
            values.retain(|one| !one.as_inline_table().is_some_and(|table| says(array, table, key, value)));
            values.is_empty()
        }
        _ => false,
    };
    if emptied {
        root.remove(array);
    }
}

/// What a list of words at the top of the file holds, for the sentence that is said when it is not a list.
#[derive(Clone, Copy)]
enum Listed {
    Program,
    Folder,
    Agent,
}

/// The list of words that is at the top of the file under `key`; made, when
/// there is none and `create` says so. `what` is what it holds, for what is
/// said when it is not a list.
fn list<'a>(doc: &'a mut DocumentMut, key: &str, what: Listed, create: bool) -> Result<Option<&'a mut Array>, String> {
    if doc.as_table().get(key).is_none() {
        if !create {
            return Ok(None);
        }
        doc.as_table_mut().insert(key, Item::Value(Value::Array(Array::new())));
    }
    match doc.as_table_mut().get_mut(key).and_then(Item::as_array_mut) {
        Some(array) => Ok(Some(array)),
        None => Err(match what {
            Listed::Program => tr_f!("`{key}` is not a list, so a program cannot be added to it", key = key),
            Listed::Folder => tr_f!("`{key}` is not a list, so a folder cannot be added to it", key = key),
            Listed::Agent => tr_f!("`{key}` is not a list, so an agent cannot be added to it", key = key),
        }),
    }
}

/// A word of a list as the reader of the config takes it: the blanks round it are none, and so is a separator at the end of a folder (`Config::settled`). The window shows and gives back
/// the word as it is read, so a word that a hand wrote with them is the same word, and is found.
fn as_read(what: Listed, word: &str) -> &str {
    let word = word.trim();
    match what {
        Listed::Folder => word.trim_end_matches(crate::os_paths::separators()),
        Listed::Program | Listed::Agent => word,
    }
}

/// Puts a word in the list under `key`, unless it is there.
fn add_word(doc: &mut DocumentMut, key: &str, what: Listed, word: &str) -> Result<(), String> {
    if let Some(list) = list(doc, key, what, true)?
        && !list.iter().any(|one| one.as_str().is_some_and(|one| as_read(what, one) == as_read(what, word)))
    {
        list.push(word);
    }
    Ok(())
}

/// How a name is written in the list under `key`, each time: the words of the
/// list that are the name, whatever their letters are cased.
fn names_in(doc: &mut DocumentMut, key: &str, name: &str) -> Result<Vec<String>, String> {
    Ok(match list(doc, key, Listed::Agent, false)? {
        Some(list) => list
            .iter()
            .filter_map(|one| one.as_str())
            .filter(|one| crate::agents::same_agent(one, name))
            .map(str::to_string)
            .collect(),
        None => Vec::new(),
    })
}

/// Takes `key` out of `[table]`, or of the top of the file when `table` is empty: what is not there is left alone, and a table that is
/// left with nothing in it is taken out too, as if it had never been written.
fn unset(doc: &mut DocumentMut, table: &str, key: &str) {
    if table.is_empty() {
        take_out_of_top(doc, key);
        return;
    }
    // `key` may be the table that is the first thing of the file (`[projects."f"]` in `projects`, which has no header of its own): it is taken out before `table` is, and what stands over it is the file's.
    keeping_the_words_at_the_top(doc, |doc| {
        let emptied = match doc.as_table_mut().get_mut(table).and_then(Item::as_table_like_mut) {
            Some(inner) => {
                inner.remove(key);
                inner.is_empty()
            }
            None => false,
        };
        if emptied {
            take_out_of_top(doc, table);
        }
    });
}

/// Takes the key or table `name` out of the top level of the file. What stands before the FIRST thing of a file (a note of the person's, the comments of the template) is the file's own and not that
/// thing's, but toml_edit keeps it with the thing, so it went with it: the first setting that was reset took the whole template along. Where `name` is the first, those words are put before what comes next,
/// or at the end of a file that has nothing left. What stands over any other thing goes with it, as before.
fn take_out_of_top(doc: &mut DocumentMut, name: &str) {
    let root = doc.as_table_mut();
    let words = match root.iter().next() {
        Some((first, _)) if first == name => words_before(root, name),
        _ => None,
    };
    root.remove(name);
    if let Some(words) = words {
        put_before_first(doc, &words);
    }
}

/// What stands before the key, table or list of tables (`[[voice_term]]`, over the header of its first table) `name` of the top level, when it is words and not only blank lines.
fn words_before(root: &Table, name: &str) -> Option<String> {
    let decor = match root.get(name)? {
        Item::Value(_) => root.key(name)?.leaf_decor(),
        Item::Table(table) if !table.is_dotted() => header_decor(table)?,
        Item::ArrayOfTables(tables) => tables.get(0)?.decor(),
        _ => return None,
    };
    decor.prefix().and_then(|prefix| prefix.as_str()).filter(|words| !words.trim().is_empty()).map(str::to_string)
}

/// Whether `table` is written with a header of its own. `[projects."f"]` makes `projects` a table that has none (it is implicit, and what stands over the file's first table stands over the first table in it that
/// has a header) until a key is put in it.
fn has_header(table: &Table) -> bool {
    !table.is_implicit() || table.iter().any(|(_, item)| item.is_value() || matches!(item, Item::Table(inner) if inner.is_dotted()))
}

/// The decor that is written over `table`: its own, or where it has no header, that of the first table in it that has one.
fn header_decor(table: &Table) -> Option<&toml_edit::Decor> {
    if has_header(table) {
        return Some(table.decor());
    }
    table.iter().find_map(|(_, item)| match item {
        Item::Table(inner) if !inner.is_dotted() => header_decor(inner),
        _ => None,
    })
}

/// `header_decor`, to be set.
fn header_decor_mut(table: &mut Table) -> Option<&mut toml_edit::Decor> {
    if has_header(table) {
        return Some(table.decor_mut());
    }
    table.iter_mut().find_map(|(_, item)| match item {
        Item::Table(inner) if !inner.is_dotted() => header_decor_mut(inner),
        _ => None,
    })
}

/// Puts `words` before what is the first thing of the file now, or at the end of the file where nothing is left (or where the first thing has no place for them).
fn put_before_first(doc: &mut DocumentMut, words: &str) {
    let first = doc.as_table().iter().next().map(|(name, _)| name.to_string());
    let root = doc.as_table_mut();
    let before = |decor: &mut toml_edit::Decor| {
        let had = decor.prefix().and_then(|prefix| prefix.as_str()).unwrap_or_default().to_string();
        // The words end in a blank line already: the one that stood between the two things is not asked for twice.
        let own = if words.ends_with("\n\n") { had.trim_start_matches('\n') } else { had.as_str() };
        decor.set_prefix(format!("{words}{own}"));
    };
    let placed = match first {
        Some(first) if matches!(root.get(&first), Some(Item::Value(_))) => root.key_mut(&first).map(|mut key| before(key.leaf_decor_mut())).is_some(),
        Some(first) => match root.get_mut(&first) {
            Some(Item::Table(table)) if !table.is_dotted() => header_decor_mut(table).map(before).is_some(),
            Some(Item::ArrayOfTables(tables)) => tables.get_mut(0).map(|table| before(table.decor_mut())).is_some(),
            _ => false,
        },
        None => false,
    };
    if !placed {
        let trailing = doc.trailing().as_str().unwrap_or_default();
        // Where nothing else stands at the end, the words end the file with one line end and not with the blank line that stood between them and the thing that went.
        let joined = if trailing.trim().is_empty() { format!("{}\n", words.trim_end()) } else { format!("{words}{trailing}") };
        doc.set_trailing(joined);
    }
}

/// Takes what `words_before` finds out of where it stands, and gives it.
fn take_words_before(root: &mut Table, name: &str) -> Option<String> {
    let words = words_before(root, name)?;
    if matches!(root.get(name), Some(Item::Value(_))) {
        root.key_mut(name)?.leaf_decor_mut().set_prefix("");
    } else if let Some(Item::Table(table)) = root.get_mut(name) {
        header_decor_mut(table)?.set_prefix("");
    } else if let Some(Item::ArrayOfTables(tables)) = root.get_mut(name) {
        tables.get_mut(0)?.decor_mut().set_prefix("");
    }
    Some(words)
}

/// Makes `change`, which may take the first thing of the file out, and keeps what stands at the very top of the file where it is: those words are the file's and not that thing's (`take_out_of_top`), and
/// they are put before what is first afterwards, or where the file ends if nothing is left. What stands over a table that is not the first goes with it, as before.
fn keeping_the_words_at_the_top<T>(doc: &mut DocumentMut, change: impl FnOnce(&mut DocumentMut) -> T) -> T {
    let first = doc.as_table().iter().next().map(|(name, _)| name.to_string());
    let words = first.and_then(|name| take_words_before(doc.as_table_mut(), &name));
    let done = change(doc);
    if let Some(words) = words {
        put_before_first(doc, &words);
    }
    done
}

/// Takes a word out of the list under `key`. A list with none left is taken
/// out too, as if none had ever been.
fn remove_word(doc: &mut DocumentMut, key: &str, what: Listed, word: &str) -> Result<(), String> {
    let emptied = match list(doc, key, what, false)? {
        Some(list) => {
            let first = list.iter().next().and_then(|one| one.as_str()).map(str::to_string);
            list.retain(|one| !one.as_str().is_some_and(|one| as_read(what, one) == as_read(what, word)));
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

/// Takes the computer called `name` out of the list `computers_disconnected` when the file has that key as a list. A file that has none, or a key that is no list, is left as it is: the read of
/// the file leaves such a key out, and the removal of a computer is no place to find fault with it.
fn forget_disconnected(doc: &mut DocumentMut, name: &str) {
    let spellings: Vec<String> = match doc.as_table().get("computers_disconnected").and_then(Item::as_array) {
        Some(list) => list.iter().filter_map(|one| one.as_str()).filter(|one| one.trim().eq_ignore_ascii_case(name.trim())).map(str::to_string).collect(),
        None => return,
    };
    for spelling in spellings {
        let _ = remove_word(doc, "computers_disconnected", Listed::Agent, &spelling);
    }
}

/// What is said of a file that is not TOML: where, and what, in a line.
fn mistake(text: &str, error: &toml_edit::TomlError) -> String {
    // The column is counted in letters, as the editor of the person shows it (`config::place_in`, which every file written by hand says its mistakes by).
    let (line, column) = config::place_in(text, error.span().map_or(0, |span| span.start));
    tr_f!(
        "has a mistake at line {line}, column {column} ({}), which has to be put right first: it is left as it is",
        error.message(), line = line, column = column
    )
}

/// What the text of a config file comes to with the changes made, or why it
/// cannot be. A file that is only comments (which is what the template is)
/// keeps them where they are, and has what is set after them. A file that was
/// saved with CRLF at every line end has them still.
pub fn apply(text: &str, changes: &[Change]) -> Result<String, String> {
    apply_telling(text, changes).0
}

/// `apply`, and where an Automation stands when a change of it that was asked against another state of it (`Change::UpdateScheduleFrom`) was refused for that.
fn apply_telling(text: &str, changes: &[Change]) -> (Result<String, String>, Option<Moved>) {
    let mut moved = None;
    let made = crate::atomic_file::edit_keeping_line_ends(text, |lf| apply_lf(lf, changes, &mut moved));
    (made, moved)
}

fn apply_lf(text: &str, changes: &[Change], moved: &mut Option<Moved>) -> Result<String, String> {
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
    // The names of the schedules that are written, which the reader of the config must keep.
    let mut written: Vec<String> = Vec::new();
    for change in changes {
        match change {
            Change::Set { table, key, value } => set(&mut doc, table, key, value.value())?,
            Change::AddProgram(program) => add_word(&mut doc, "agent_programs", Listed::Program, program)?,
            Change::AddRoot(folder) => add_word(&mut doc, "project_roots", Listed::Folder, folder)?,
            Change::RemoveRoot(folder) => remove_word(&mut doc, "project_roots", Listed::Folder, folder)?,
            Change::AddAcp(name) => {
                // An agent is named as it is shown, however its letters are cased there.
                let said = names_in(&mut doc, "acp_agents", name)?;
                if said.is_empty() {
                    add_word(&mut doc, "acp_agents", Listed::Agent, name)?;
                }
            }
            Change::RemoveAcp(name) => {
                for spelling in names_in(&mut doc, "acp_agents", name)? {
                    remove_word(&mut doc, "acp_agents", Listed::Agent, &spelling)?;
                }
            }
            Change::AddOwnScreen(name) => {
                let said = names_in(&mut doc, "own_screen_agents", name)?;
                if said.is_empty() {
                    add_word(&mut doc, "own_screen_agents", Listed::Agent, name)?;
                }
            }
            Change::RemoveOwnScreen(name) => {
                for spelling in names_in(&mut doc, "own_screen_agents", name)? {
                    remove_word(&mut doc, "own_screen_agents", Listed::Agent, &spelling)?;
                }
            }
            Change::AddEntry { array, fields } => add_entry(&mut doc, array, fields)?,
            // The first entry of a file that begins with words of its own (the template does) takes them with it unless they are put back before whatever comes first now.
            Change::RemoveEntry { array, key, value } => keeping_the_words_at_the_top(&mut doc, |doc| remove_entries(doc, array, key, value)),
            Change::RemoveProgram(program) => remove_word(&mut doc, "agent_programs", Listed::Program, program)?,
            Change::FollowTools(level) => {
                let on = doc.as_table().get("chat_tools").and_then(Item::as_str).is_some_and(|now| now != "none");
                if on {
                    set(&mut doc, "", "chat_tools", Value::from(*level))?;
                }
            }
            Change::SetInEntry { array, name, key, value } => set_in_entry(&mut doc, array, name, key, value.value())?,
            Change::AddForward { machine, local, remote, label } => add_forward(&mut doc, machine, *local, *remote, label.as_deref())?,
            Change::RenameMachine { from, to } => rename::machine(&mut doc, from, to)?,
            Change::RemoveDisconnected(name) => forget_disconnected(&mut doc, name),
            Change::AddAcpAgent { name, command, args, env, cwd } => add_acp_agent(&mut doc, name, command, args, env, cwd.as_deref())?,
            Change::AddSchedule(fields) => {
                add_schedule(&mut doc, fields)?;
                written.push(config::rig_word(&fields.name));
            }
            Change::UpdateSchedule { name, fields } => {
                update_schedule(&mut doc, name, fields)?;
                written.push(config::rig_word(&fields.name));
            }
            Change::UpdateScheduleFrom { name, was, fields } => {
                // Asked of the text that is being changed, in the turn of the write: what a window knows of the file may be a second old, and a form that was opened on it more.
                if let Err((words, found)) = still_as_asked(&doc, name, was) {
                    *moved = Some(found);
                    return Err(words);
                }
                update_schedule(&mut doc, name, fields)?;
                written.push(config::rig_word(&fields.name));
            }
            Change::RemoveSchedule(name) => remove_schedule(&mut doc, name)?,
            // A plugin that comes with the app is turned off by naming it, not on by naming it: the file says nothing of one that is on.
            Change::SetPluginEnabled { id, enabled } if crate::plugin_included::Roots::here().is_included(id) => set_included_plugin_in_doc(&mut doc, id, *enabled)?,
            Change::SetPluginEnabled { id, enabled } => set_own_plugin_in_doc(&mut doc, id, *enabled)?,
            Change::SetPluginSetting { id, key, value } => set_plugin_setting_in_doc(&mut doc, id, key, value.value())?,
            Change::ForgetPlugin(id) => forget_plugin_in_doc(&mut doc, id)?,
            Change::SetForProject { folder, table, key, value } => set_for_project(&mut doc, folder, table, key, value.value())?,
            Change::ResetForProject { folder, table, key } => reset_for_project(&mut doc, folder, table, key)?,
            Change::SetForAgent { agent, key, value } => set_for_agent(&mut doc, agent, key, value.value())?,
            Change::ResetForAgent { agent, key } => reset_for_agent(&mut doc, agent, key)?,
            Change::Unset { table, key } => unset(&mut doc, table, key),
            Change::ClearExcept { table, keep } => {
                let gone: Option<Vec<String>> = doc
                    .as_table()
                    .get(table)
                    .and_then(Item::as_table_like)
                    .map(|inner| inner.iter().map(|(key, _)| key.to_string()).filter(|key| !keep.iter().any(|kept| key.starts_with(kept))).collect());
                match gone {
                    // Not there, or not a table (`keys = 3`): there is nothing in it to keep, and what is there goes whole.
                    None => {
                        doc.as_table_mut().remove(table);
                    }
                    Some(gone) => {
                        for key in gone {
                            unset(&mut doc, table, &key);
                        }
                    }
                }
            }
            // The first entry is the first thing of a file that was only comments (the template is) until a word was kept, and the words at the top of the file stay when it goes.
            Change::VoiceTerm(change) => keeping_the_words_at_the_top(&mut doc, |doc| voice_terms::edit(doc, change))?,
            Change::SetComputerForWork { name, workers, folders } => computer_work::set(&mut doc, name, *workers, folders.as_deref())?,
            Change::DropComputerForWork(name) => keeping_the_words_at_the_top(&mut doc, |doc| computer_work::drop_entries(doc, name)),
        }
    }
    let mut after = doc.to_string();
    // The first table of the file, taken out, leaves the blank line that stood between it and the next one at the top.
    if after.starts_with('\n') && !text.starts_with('\n') {
        after = after.trim_start_matches('\n').to_string();
    }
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
    // none is not made. A file that has a key the reader leaves out already (a word of a newer build, a slip of a hand: the window works with the rest of it)
    // is still a file that is changed: what is refused is a change that leaves a key out that the file did not have out, or has out for another reason.
    let read = match Config::parse(&after) {
        Ok(read) => read,
        Err(error) => {
            let refused = tr_f!("would not be a settings file that Cursio can read after the change ({error})", error = error);
            let Ok((read, left_out)) = Config::parse_keeping_the_good_keys(&after) else { return Err(refused) };
            let had: Vec<(String, String)> = Config::parse_keeping_the_good_keys(text).map(|(_, left)| left.into_iter().map(|one| (one.key, one.said)).collect()).unwrap_or_default();
            if left_out.is_empty() || left_out.iter().any(|one| !had.iter().any(|(key, said)| *key == one.key && *said == one.said)) {
                return Err(refused);
            }
            read
        }
    };
    // A schedule the reader would leave out (it keeps the others) is not written: it would be a schedule that never runs.
    for name in &written {
        if !read.schedules.list.iter().any(|one| config::rig_held(&one.name) == config::rig_held(name)) {
            let said = read.schedules.problems.iter().find(|problem| problem.starts_with(&format!("schedule \"{name}\": ")));
            return Err(said.cloned().unwrap_or_else(|| tr_f!("automation \"{name}\" would not be kept by the reader of the settings file", name = name)));
        }
    }
    Ok(after)
}

/// Changes the file at `path` (made, from the template, if there is none). The
/// file as it was is kept beside it the first time; where a link points is
/// written, rather than the link.
pub fn save_in(path: &Path, changes: &[Change]) -> Result<Wrote, String> {
    save_marking(path, changes, &config::config_path())
}

/// `save_in`, which also leaves the mark of a switch on (`scheduler::save_mark`) for each Automation that the change took from off to on, where the file written is `config_file`, the one that the server reads: a
/// server that is not running now, and the list of every program, then go on from the switch and not from the last run before the Automation was off.
fn save_marking(path: &Path, changes: &[Change], config_file: &Path) -> Result<Wrote, String> {
    save_marking_telling(path, changes, config_file).map_err(|refusal| refusal.words)
}

/// `save`, for a caller that does more with a refusal than say it: a form that was opened on an Automation is told where the entry stands when the write found it moved (`NotWritten::moved`).
pub fn save_telling(changes: &[Change]) -> Result<Wrote, NotWritten> {
    let path = config::config_path();
    save_marking_telling(&path, changes, &path)
}

/// `save_marking`, with the refusal as the writer has it.
fn save_marking_telling(path: &Path, changes: &[Change], config_file: &Path) -> Result<Wrote, NotWritten> {
    // A device or a folder is not a config: it is not written over.
    if let Ok(metadata) = std::fs::metadata(path)
        && !metadata.is_file()
    {
        return Err(NotWritten { words: tr_f!("{} is not a file, so nothing is written to it", path.display()), moved: None });
    }
    let mut switched_on = Vec::new();
    let mut moved = None;
    let wrote = install::rewrite_keeping_first(path, |before| {
        let template = config::template();
        let text = before.unwrap_or(&template);
        let (made, found) = apply_telling(text, changes);
        moved = found;
        let after = made?;
        // A byte-order mark is not a line of the file: a Unix keeps it in the text (`os_fs::read_text`), the reader of the config drops it, so a save that
        // changed nothing else would be written, with a copy beside it. A change that is made drops the mark, as on Windows.
        let unchanged = after.trim_start_matches('\u{feff}') == text.trim_start_matches('\u{feff}');
        if !unchanged {
            switched_on = crate::scheduler::switched_on(&schedules_in(text), &schedules_in(&after));
        }
        Ok((!unchanged).then_some(after))
    })
    .map_err(|words| NotWritten { words, moved: moved.take() })?;
    if matches!(wrote, Wrote::Changed { .. }) && path == config_file {
        let at = crate::scheduler::unix_now();
        for name in &switched_on {
            crate::scheduler::save_mark(name, at);
        }
    }
    Ok(wrote)
}

/// The Automations that the text of a config file says, as the reader takes them; none where it says none or cannot be read.
fn schedules_in(text: &str) -> Vec<config::ScheduleConfig> {
    if !text.contains("schedule") {
        return Vec::new();
    }
    Config::parse_keeping_the_good_keys(text.trim_start_matches('\u{feff}')).map(|(config, _)| config.schedules.list).unwrap_or_default()
}

/// The same, to the config file Cursio reads.
pub fn save(changes: &[Change]) -> Result<Wrote, String> {
    save_in(&config::config_path(), changes)
}

/// Adds or removes `id` in `[plugins] enabled` in `path`.
pub fn set_plugin_enabled_in(path: &Path, id: &str, enabled: bool) -> Result<Wrote, String> {
    save_in(
        path,
        &[Change::SetPluginEnabled {
            id: id.to_string(),
            enabled,
        }],
    )
}

/// Adds or removes `id` in `[plugins] enabled` in the user's `config.toml`.
pub fn set_plugin_enabled(id: &str, enabled: bool) -> Result<Wrote, String> {
    set_plugin_enabled_in(&config::config_path(), id, enabled)
}

/// Sets `key = value` inside `[plugin.<id>]` in `path`.
pub fn set_plugin_setting_in(path: &Path, id: &str, key: &str, value: &serde_json::Value) -> Result<Wrote, String> {
    let setting = Setting::from_json(value).ok_or_else(|| tr_f!("unsupported setting value for `{key}`", key = key))?;
    save_in(
        path,
        &[Change::SetPluginSetting {
            id: id.to_string(),
            key: key.to_string(),
            value: setting,
        }],
    )
}

/// Sets `key = value` inside `[plugin.<id>]` in the user's `config.toml`.
pub fn set_plugin_setting(id: &str, key: &str, value: &serde_json::Value) -> Result<Wrote, String> {
    set_plugin_setting_in(&config::config_path(), id, key, value)
}

/// Takes everything the file at `path` says of plugin `id` out: its place in `[plugins] enabled` and its `[plugin.<id>]` table.
pub fn forget_plugin_in(path: &Path, id: &str) -> Result<Wrote, String> {
    save_in(path, &[Change::ForgetPlugin(id.to_string())])
}

/// The same, to the user's `config.toml`.
pub fn forget_plugin(id: &str) -> Result<Wrote, String> {
    forget_plugin_in(&config::config_path(), id)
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
        let after = apply(&after, &Pick::InterfaceStyle(config::InterfaceStyle::Glass).changes()).unwrap();
        assert!(after.contains("glass = true") && after.contains("interface_style = \"glass\""), "{after}");
        assert!(after.find("theme").unwrap() < after.find("[font]").unwrap(), "the new key is above the tables: {after}");
        let config = Config::parse(&after).unwrap();
        assert_eq!(config.theme, config::ThemeChoice::Scheme("nord"));
        assert!(config.glass);
        // And off again, in the same place.
        let off = apply(&after, &Pick::InterfaceStyle(config::InterfaceStyle::Classic).changes()).unwrap();
        assert!(off.contains("glass = false") && off.contains("interface_style = \"classic\"") && !Config::parse(&off).unwrap().glass, "{off}");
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
        // The keys of the sample that have a comment on their line: a value written over itself is where the comment would go, and it stays, with the blanks before it.
        let same = apply(
            SAMPLE,
            &[Change::Set { table: "", key: "theme", value: Setting::Text("dark".into()) }, Change::Set { table: "font", key: "size", value: Setting::Int(14) }],
        )
        .unwrap();
        assert_eq!(same, SAMPLE, "a value that is as it was keeps the comment of its line");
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
    fn voice_endpoints_round_trip_independently() {
        let start = "# keep\n[voice]\nrealtime_port = 24001\nwindow_model = \"unfinished\"\n[font]\nsize = 15\n";
        let mut text = start.to_string();
        for (pick, conversation, window) in [
            (Pick::ConversationEndpoint(34821, "a/\"b\"".into()), (34821, "a/\"b\""), (0, "unfinished")),
            (Pick::WindowEndpoint(40907, "c#d".into()), (34821, "a/\"b\""), (40907, "c#d")),
            (Pick::ConversationEndpoint(0, String::new()), (0, ""), (40907, "c#d")),
            (Pick::WindowEndpoint(0, String::new()), (0, ""), (0, "")),
        ] {
            text = apply(&text, &pick.changes()).unwrap();
            let voice = Config::parse(&text).unwrap().voice;
            assert_eq!((voice.conversation_port, voice.conversation_model.as_str()), conversation);
            assert_eq!((voice.window_port, voice.window_model.as_str()), window);
            assert_eq!(voice.realtime_port, 24001);
            assert!(text.contains("# keep") && text.contains("[font]\nsize = 15"));
        }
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
            Pick::HistoryFile("~/.cache/zsh/history".to_string()),
            Pick::Notifications(false),
            Pick::RailShow(RailShow::Always),
            Pick::RailSide(RailSide::Left),
            Pick::RailUndo(3.5),
            Pick::RailTileKeys(false),
            Pick::RailHaptics(false),
            Pick::RailPeeks(config::RailPeeks::Never),
            Pick::Tools(config::ToolsSet::Screen),
            Pick::Track("my-agent".to_string()),
            Pick::Scrollback(5000),
            Pick::SmoothScroll(true),
            Pick::Overscroll(true),
            Pick::ScrollSpeed(2.0),
            Pick::RemoteEcho(false),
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
            // The row that set `history_at_once` is gone from the page (a file that has the key still keeps its effect), so no pick sets it here.
            assert!(!config.terminal.suggest && !config.terminal.tab_menu);
            assert_eq!(config.terminal.history_file, "~/.cache/zsh/history");
            assert!(config.terminal.notify_commands && config.terminal.command_blocks && config.terminal.shell_integration);
            assert!(!config.notifications.enabled);
            assert_eq!((config.rail.show, config.rail.side, config.rail.undo), (RailShow::Always, RailSide::Left, 3.5));
            assert!(!config.rail.tile_keys, "the keys of the tiles are turned off with one key of the rail's table");
            assert!(!config.rail.haptics, "the taps for the pull are turned off with one key of the rail's table");
            assert_eq!(config.rail.peeks, config::RailPeeks::Never, "the peeks are turned off with one key of the rail's table");
            assert_eq!(config.agent_programs, vec!["my-agent"]);
            assert_eq!(config.tools.set, config::ToolsSet::Screen);
            assert_eq!(config.terminal.scrollback, 5000);
            assert!(config.terminal.smooth_scroll && config.terminal.overscroll);
            assert_eq!(config.terminal.scroll_speed, 2.0);
            assert!(!config.terminal.remote_echo, "the echo at once is on unless the file says not");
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
            assert_eq!(config.checkpoints, Some(true), "{on}");
            assert_eq!(on.lines().filter(|line| line.starts_with("checkpoints = ")).count(), 1, "{on}");
            let off = apply(&on, &Pick::Checkpoints(false).changes()).unwrap();
            assert_eq!(Config::parse(&off).unwrap().checkpoints, Some(false), "{off}");
            assert_eq!(off.lines().filter(|line| line.starts_with("checkpoints = ")).count(), 1, "{off}");
        }
        // What a person wrote for the limits stays where it is.
        let own = apply("checkpoints_max_files = 1000\ncheckpoints_max_mib = 64\n", &Pick::Checkpoints(true).changes()).unwrap();
        let config = Config::parse(&own).unwrap();
        assert_eq!((config.checkpoints, config.checkpoints_max_files, config.checkpoints_max_mib), (Some(true), Some(1000), Some(64)), "{own}");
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

    // Mended to the new fact (his A1163d): there is no switch for the thoughts any more; the one choice of what a Thread shows writes `thread_calls` (`no-thinking`) and takes `show_thoughts` out of the file.
    #[test]
    fn the_one_choice_of_what_a_thread_shows_writes_its_key_once_and_takes_the_older_keys_out() {
        // A file that does not say shows them, and the template's line is a comment: nothing is written until the choice is pressed.
        assert!(Config::parse(SAMPLE).unwrap().show_thoughts());
        assert!(Config::parse(config::TEMPLATE).unwrap().show_thoughts());
        assert!(!config::TEMPLATE.lines().any(|line| line.starts_with("show_thoughts")));
        for start in [config::TEMPLATE, SAMPLE, "", "show_thoughts = false\nhide_calls = \"all\"\n"] {
            let off = apply(start, &Pick::ThreadCalls(config::ThreadCalls::NoThinking).changes()).unwrap();
            assert!(!Config::parse(&off).unwrap().show_thoughts(), "{off}");
            assert_eq!(off.lines().filter(|line| line.starts_with("thread_calls = ")).count(), 1, "{off}");
            assert!(!off.lines().any(|line| line.starts_with("show_thoughts") || line.starts_with("hide_calls")), "the older keys are out of the file: {off}");
            let on = apply(&off, &Pick::ThreadCalls(config::ThreadCalls::Grouped).changes()).unwrap();
            assert!(Config::parse(&on).unwrap().show_thoughts(), "{on}");
            assert_eq!(on.lines().filter(|line| line.starts_with("thread_calls = ")).count(), 1, "{on}");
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
                Pick::StrokeWeight(config::StrokeWeight::Thinner),
            ] {
                text = apply(&text, &pick.changes()).unwrap();
            }
            let font = Config::parse(&text).unwrap().font;
            assert_eq!(font.fallback, Some(vec!["Symbols Nerd Font Mono".to_string(), "Apple Color Emoji".to_string()]), "{text}");
            assert_eq!((font.ligatures, font.line_height, font.stroke_weight), (Some(true), 1.15, Some(config::StrokeWeight::Thinner)), "{text}");
            // Each is one key, and the others of the table are as they were.
            for key in ["fallback", "ligatures", "line_height", "stroke_weight"] {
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
            let start_cfg = Config::parse(start).unwrap();
            assert_eq!((start_cfg.chat_tools, start_cfg.chat_tools()), (None, ChatTools::Panes), "on at the Tools page's level when the file does not say");
            // A choice on the page, with no chat_tools key written, follows the page without writing chat_tools.
            let chosen = apply(start, &Pick::Tools(ToolsSet::Look).changes()).unwrap();
            let chosen_cfg = Config::parse(&chosen).unwrap();
            assert_eq!((chosen_cfg.tools.set, chosen_cfg.chat_tools(), keys(&chosen)), (ToolsSet::Look, ChatTools::Read, 0), "{chosen}");
            // Writing the key sets the level that goes with what the page has chosen.
            let mut text = apply(&chosen, &Pick::ChatTools(ChatTools::of(ToolsSet::Look)).changes()).unwrap();
            assert!(text.lines().any(|line| line == "chat_tools = \"read\""), "{text}");
            assert_eq!(Config::parse(&text).unwrap().chat_tools(), ChatTools::Read);
            // While it is on, what the page chooses is what the chats are given.
            for (set, level) in [(ToolsSet::Screen, ChatTools::All), (ToolsSet::Panes, ChatTools::Panes), (ToolsSet::Look, ChatTools::Read)] {
                text = apply(&text, &Pick::Tools(set).changes()).unwrap();
                let config = Config::parse(&text).unwrap();
                assert_eq!((config.tools.set, config.chat_tools()), (set, level), "{text}");
            }
            // Off is `none`, and the page's choice does not turn it on again.
            text = apply(&text, &Pick::ChatTools(ChatTools::None).changes()).unwrap();
            text = apply(&text, &Pick::Tools(ToolsSet::Screen).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!((config.tools.set, config.chat_tools()), (ToolsSet::Screen, ChatTools::None), "{text}");
            // One key, however often it was turned over; what the file said besides is where it was.
            assert_eq!(keys(&text), 1, "{text}");
            if start == SAMPLE {
                assert!(text.starts_with("# my own settings\ntheme = \"dark\"  # I like it so\n"), "{text}");
                assert!(text.contains("# the font\n[font]\nsize = 14 # points\n"), "{text}");
            }
        }
        // A comment after the key stays when it follows the page.
        let after = apply("chat_tools = \"panes\"  # for the threads\n[tools]\nset = \"panes\"\n", &Pick::Tools(ToolsSet::Look).changes()).unwrap();
        assert_eq!(after, "chat_tools = \"read\"  # for the threads\n[tools]\nset = \"look\"\n");
        // Turning the switch off on a fresh config writes `chat_tools = "none"`, and that `"none"` survives a save and a load.
        let dir = std::env::temp_dir().join(format!("cursio-chat-tools-off-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        save_in(&file, &Pick::ChatTools(ChatTools::None).changes()).unwrap();
        let loaded = Config::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((loaded.chat_tools, loaded.chat_tools()), (Some(ChatTools::None), ChatTools::None));
        save_in(&file, &Pick::Tools(ToolsSet::Screen).changes()).unwrap();
        let loaded = Config::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((loaded.tools.set, loaded.chat_tools, loaded.chat_tools()), (ToolsSet::Screen, Some(ChatTools::None), ChatTools::None));
        save_in(&file, &Pick::ChatTools(ChatTools::of(loaded.tools.set)).changes()).unwrap();
        let loaded = Config::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((loaded.chat_tools, loaded.chat_tools()), (Some(ChatTools::All), ChatTools::All));
        let _ = std::fs::remove_dir_all(&dir);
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
        // A folder and the null device, by the names that this system has for them.
        let (device, folder): (std::path::PathBuf, std::path::PathBuf) = if cfg!(windows) { ("NUL".into(), std::env::temp_dir()) } else { ("/dev/null".into(), "/tmp".into()) };
        let error = save_in(&folder, &[set_bool("terminal", "visual_bell", false)]).unwrap_err();
        assert!(error.contains("is not a file"), "{error}");
        // The null device is no file on either system: `metadata` of `NUL` says it is not one on Windows today (it was taken for a file once, and the save then failed on it in the system's words, `nothing was changed`),
        // so the guard answers as it does for a folder, and the device is left as it is.
        let error = save_in(&device, &[set_bool("terminal", "visual_bell", false)]).unwrap_err();
        assert!(error.contains("is not a file"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_followed_and_a_broken_file_is_not_touched() {
        let dir = folder("edit-link");
        let real = dir.join("dotfiles").join("cursio.toml");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, SAMPLE).unwrap();
        let link = dir.join("config.toml");
        crate::os_fs::symlink(&real, &link).unwrap();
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
    fn bot_icons_round_trip_independently_of_agent_icons() {
        use config::AgentIcons::{Colour, Plain};
        // Bot avatars now keep their colours by default, while agent icons stay plain.
        let defaults = Config::default();
        assert_eq!((defaults.bot_icons, defaults.agent_icons), (Colour, Plain));
        let mut text = String::from("agent_icons = \"colour\"\n[font]\nsize = 14\n");
        assert_eq!(Config::parse(&text).unwrap().bot_icons, Colour);
        for (look, word) in [(Plain, "plain"), (Colour, "colour")] {
            text = apply(&text, &Pick::BotIcons(look).changes()).unwrap();
            assert!(text.lines().any(|line| line == format!("bot_icons = \"{word}\"")));
            let config = Config::parse(&text).unwrap();
            assert_eq!((config.bot_icons, config.agent_icons), (look, Colour));
        }
    }

    #[test]
    fn the_look_of_the_agent_icons_is_one_key_at_the_top_and_nothing_else_moves() {
        let text = "# mine\ntheme = \"dark\"\n\n[font]\nsize = 14\n";
        for icons in [config::AgentIcons::Colour, config::AgentIcons::Plain] {
            let after = apply(text, &Pick::AgentIcons(icons).changes()).unwrap();
            assert_eq!(Config::parse(&after).unwrap().agent_icons, icons);
            assert!(after.contains("# mine") && after.contains("size = 14") && after.contains("theme = \"dark\""), "{after}");
            assert!(after.lines().any(|line| line == format!("agent_icons = \"{}\"", icons.word())), "{after}");
        }
    }

    #[test]
    fn an_old_word_of_the_agent_icons_stays_in_the_file_until_a_look_is_picked() {
        // A681: `brand`, `tile` and `cards` are read as `colour`; the app does not write `colour` over them on its own, whatever else is changed.
        for word in ["brand", "tile", "cards"] {
            let text = format!("# mine\nagent_icons = \"{word}\"\ntheme = \"dark\"\n");
            assert_eq!(Config::parse(&text).unwrap().agent_icons, config::AgentIcons::Colour, "{word}");
            let after = apply(&text, &Pick::Density(config::Density::Compact).changes()).unwrap();
            assert!(after.lines().any(|line| line == format!("agent_icons = \"{word}\"")), "{word}: another pick leaves the word as it was: {after}");
            let picked = apply(&text, &Pick::AgentIcons(config::AgentIcons::Plain).changes()).unwrap();
            assert!(picked.lines().any(|line| line == "agent_icons = \"plain\"") && !picked.contains(word), "{word}: a pick of a look is what writes its word: {picked}");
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
    fn the_capture_is_switched_on_by_its_switch_and_its_key_is_written_by_the_well_and_neither_writes_the_other() {
        // The switch writes `enabled` and nothing else, so that the key a person chose stays theirs; the well writes the key and does not switch the capture on.
        let keyed = apply("[font]\nsize = 14\n", &Pick::Shortcut(Shortcut::Capture, Some("ctrl-alt-j".into())).changes()).unwrap();
        let config = Config::parse(&keyed).unwrap();
        assert_eq!((config.capture.enabled, config.capture.key.as_str()), (false, "ctrl-alt-j"), "{keyed}");
        assert_eq!(config.font.size, 14.0, "what was there stays:\n{keyed}");
        let on = apply(&keyed, &Pick::CaptureWindow(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert_eq!((config.capture.enabled, config.capture.key.as_str()), (true, "ctrl-alt-j"), "the switch keeps the key:\n{on}");
        let off = apply(&on, &Pick::CaptureWindow(false).changes()).unwrap();
        assert_eq!(Config::parse(&off).unwrap().capture, config::CaptureConfig { enabled: false, key: "ctrl-alt-j".into(), text: false }, "{off}");
        // The switch of the words writes `text` and nothing else: the capture stays as it was, on or off, and so does its key.
        let words = apply(&on, &Pick::CaptureText(true).changes()).unwrap();
        assert_eq!(Config::parse(&words).unwrap().capture, config::CaptureConfig { enabled: true, key: "ctrl-alt-j".into(), text: true }, "{words}");
        let back = apply(&words, &Pick::CaptureText(false).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().capture, config::CaptureConfig { enabled: true, key: "ctrl-alt-j".into(), text: false }, "{back}");
        // A key that is crossed out is an empty one, which is how the file says that there is none (the default would otherwise come back); the switch stays as it was.
        let crossed = apply(&on, &Pick::Shortcut(Shortcut::Capture, None).changes()).unwrap();
        let config = Config::parse(&crossed).unwrap();
        assert_eq!((config.capture.enabled, config.capture.key.as_str()), (true, ""), "{crossed}");
        // Nothing of the table is written before a person presses something.
        assert!(!apply("[font]\nsize = 14\n", &[]).unwrap().contains("[capture]"));
    }

    #[test]
    fn the_quick_entry_key_is_set_or_turned_off_in_its_own_table_and_the_icon_click_at_the_top() {
        let on = apply("[font]\nsize = 14\n", &Pick::Shortcut(Shortcut::QuickEntry, Some("alt-space".into())).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert_eq!(config.quick_entry.key, "alt-space", "{on}");
        assert_eq!(config.font.size, 14.0, "what was there stays:\n{on}");
        // None is an empty key, which is how the file says that it is off (the default would otherwise come back).
        let off = apply(&on, &Pick::Shortcut(Shortcut::QuickEntry, None).changes()).unwrap();
        assert_eq!(Config::parse(&off).unwrap().quick_entry.key, "", "{off}");

        let menu = apply(&on, &Pick::MenubarClick(config::MenubarClick::Menu).changes()).unwrap();
        assert_eq!(Config::parse(&menu).unwrap().menubar_click, config::MenubarClick::Menu, "{menu}");
        assert_eq!(Config::parse(&menu).unwrap().quick_entry.key, "alt-space", "{menu}");
        let bar = apply(&menu, &Pick::MenubarClick(config::MenubarClick::Bar).changes()).unwrap();
        assert_eq!(Config::parse(&bar).unwrap().menubar_click, config::MenubarClick::Bar, "{bar}");
        // It is a key at the top of the file, not one of the table above it.
        assert!(bar.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("menubar_click")), "{bar}");
    }

    #[test]
    fn the_editor_is_picked_by_its_word_as_a_key_at_the_top_of_the_file_and_what_was_there_stays() {
        let start = "[font]\nsize = 14\n";
        let zed = apply(start, &Pick::Editor("zed".to_string()).changes()).unwrap();
        assert_eq!(Config::parse(&zed).unwrap().editor.as_deref(), Some("zed"), "{zed}");
        assert_eq!(Config::parse(&zed).unwrap().font.size, 14.0, "{zed}");
        assert!(zed.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("editor")), "{zed}");
        let code = apply(&zed, &Pick::Editor("vscode".to_string()).changes()).unwrap();
        assert_eq!(Config::parse(&code).unwrap().editor.as_deref(), Some("vscode"), "{code}");
        assert_eq!(code.matches("editor").count(), 1, "one key, changed and not added again:\n{code}");
    }

    #[test]
    fn auto_takes_the_editor_key_out_and_a_file_that_never_named_one_stays_as_it_was() {
        let named = "editor = \"zed\"\n[font]\nsize = 14\n";
        for word in ["auto", "Auto", " auto ", ""] {
            let said = apply(named, &Pick::Editor(word.to_string()).changes()).unwrap();
            assert_eq!(Config::parse(&said).unwrap().editor, None, "{word:?}: {said}");
            assert!(!said.contains("editor"), "{word:?}: the line is gone and nothing else of the key is left:\n{said}");
            assert_eq!(Config::parse(&said).unwrap().font.size, 14.0, "{word:?}: {said}");
        }
        let never = "[font]\nsize = 14\n";
        assert_eq!(apply(never, &Pick::Editor("auto".to_string()).changes()).unwrap(), never, "no key is written for Auto");
        assert_eq!(crate::config::EDITOR_AUTO, "auto");
    }

    #[test]
    fn the_switch_for_tabs_that_agents_bring_forward_is_a_key_at_the_top_beside_the_list_of_agents() {
        assert_eq!(
            Pick::AgentsMayFocus(true).changes(),
            [Change::Set { table: "", key: "agents_may_focus", value: Setting::Bool(true) }]
        );
        // On the template (where the key is a comment), on a file with tables above it and on one that has the person's own agents.
        let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
        for start in [config::TEMPLATE, SAMPLE, own_agents, ""] {
            let on = apply(start, &Pick::AgentsMayFocus(true).changes()).unwrap();
            let config = Config::parse(&on).unwrap();
            assert!(config.agents_may_focus, "{on}");
            assert!(on.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("agents_may_focus = true")), "{on}");
            assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{on}");
            // Turned off again: the same key, and not a new line.
            let off = apply(&on, &Pick::AgentsMayFocus(false).changes()).unwrap();
            assert!(!Config::parse(&off).unwrap().agents_may_focus, "{off}");
            assert_eq!(off.lines().filter(|line| line.starts_with("agents_may_focus")).count(), 1, "{off}");
        }
    }

    #[test]
    fn voice_options_preserve_existing_settings() {
        let old = Config::parse("[voice]\nenabled = false").unwrap().voice;
        assert!(old.mic_priority.is_empty() && !old.cleanup_enabled && !old.strip_fillers && !old.raw_audio);
        let changes = [Pick::VoiceRawAudio(true).changes(), Pick::DictationMode(config::VoiceMode::Auto).changes()].concat();
        let text = apply("[voice]\nenabled = false\nmic_priority = ['usb']\nstrip_fillers = true", &changes).unwrap();
        let voice = Config::parse(&text).unwrap().voice;
        assert_eq!(voice.mode, config::VoiceMode::Auto);
        assert_eq!(voice.mic_priority, ["usb"]);
        assert!(voice.raw_audio && voice.strip_fillers && !voice.enabled && !voice.cleanup_enabled);
    }

    #[test]
    fn dictation_and_notification_details_are_set_where_they_are_read() {
        let picks = [
            Pick::MenuBarIcon(false),
            Pick::Dictation(true),
            Pick::DictationMode(config::VoiceMode::Toggle),
            Pick::DictationSend(true),
            Pick::DictationOnDevice(true),
            Pick::DictationKeepFailed(true),
            Pick::DictationLanguage("ru-RU".into()),
            Pick::NotifyBell(false),
            Pick::NotifyPrograms(false),
            Pick::NotifyFinished(30),
            Pick::NotifyQuiet(0),
            Pick::NotifyButtons(false),
            Pick::NotifyLimitReset(false),
        ];
        let changes: Vec<Change> = picks.iter().flat_map(Pick::changes).collect();
        let config = Config::parse(&apply("", &changes).unwrap()).unwrap();
        assert!(!config.menubar.icon);
        assert!(config.voice.enabled && config.voice.send && config.voice.on_device);
        assert!(config.voice.keep_failed, "the second try is a switch of its own, off until it is picked");
        assert!(!Config::default().voice.keep_failed);
        assert_eq!(config.voice.mode, config::VoiceMode::Toggle);
        assert_eq!(config.voice.language, "ru-RU");
        assert!(!config.notifications.bell && !config.notifications.programs);
        assert_eq!(config.notifications.finished_after, 30);
        assert_eq!(config.notifications.agent_idle, 0);
        // The two switches of the banners are theirs: each is its own key of the same table, and turning on again writes the same key.
        assert!(!config.notifications.banner_buttons && !config.notifications.limit_reset);
        let back = apply("", &[Pick::NotifyLimitReset(false).changes(), Pick::NotifyLimitReset(true).changes()].concat()).unwrap();
        let back = Config::parse(&back).unwrap();
        assert!(back.notifications.limit_reset && back.notifications.banner_buttons);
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
        // Mended to the new fact: the file is called the settings file in every sentence that names it.
        assert!(error.contains("no [[schedule]] in the settings file is called nope"), "{error}");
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
        // Mended to the new fact: the file is called the settings file in every sentence that names it.
        assert!(error.contains("is in the settings file already"), "{error}");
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

    fn schedule(name: &str, when: &str, command: &str) -> ScheduleFields {
        ScheduleFields { name: name.into(), when: when.into(), command: Some(command.into()), ..Default::default() }
    }

    /// The names and times of the schedules that the reader of the config keeps.
    fn kept(text: &str) -> Vec<(String, String)> {
        Config::parse(text).unwrap().schedules.list.iter().map(|one| (one.name.clone(), one.when.clone())).collect()
    }

    const SCHEDULES: &str = "# mine\n\n# the night one\n[[schedule]]\nname = \"nightly\"   # the one\nwhen = \"daily 03:00\" # at night\ncommand = \"make\"\ntz = \"Europe/Moscow\"\nmax_minutes = 90\nenabled = false\n\n[[schedule]]\nname = \"tests\"\nwhen = \"every 30m\"\ncommand = \"cargo test\"\n\n[[schedule]]\nname = \"docs\"\nwhen = \"weekdays 18:30\"\ncommand = \"make docs\"\n";

    #[test]
    fn a_schedule_is_added_as_a_table_after_what_is_there_and_is_read_back() {
        let mine = "# mine\ntheme = \"light\"  # so\n";
        let mut fields = schedule("nightly", "daily 03:00", "make");
        fields.project = Some(" ~/app ".into());
        let first = apply(mine, &[Change::AddSchedule(fields)]).unwrap();
        assert_eq!(first, format!("{mine}\n[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nproject = \"~/app\"\n"));
        let read = Config::parse(&first).unwrap().schedules;
        assert!(read.problems.is_empty(), "{:?}", read.problems);
        assert!(read.list[0].enabled && read.list[0].on_overlap == config::Overlap::Skip, "what is not said is the default");
        // The second stands apart from the first, which is as it was; waiting for the run before is written, skipping is not.
        let mut second = schedule("Weekly Docs", "weekly mon 10:00", "make docs");
        second.queue = true;
        let both = apply(&first, &[Change::AddSchedule(second)]).unwrap();
        assert!(both.starts_with(&first), "{both}");
        assert!(both.ends_with("\n\n[[schedule]]\nname = \"Weekly-Docs\"\nwhen = \"weekly mon 10:00\"\ncommand = \"make docs\"\non_overlap = \"queue\"\n"), "{both}");
        assert_eq!(Config::parse(&both).unwrap().schedules.list[1].on_overlap, config::Overlap::Queue);
        // A file that is made from the template keeps its words, and has the schedule after them.
        let template = apply(config::TEMPLATE, &[Change::AddSchedule(schedule("a", "every 5m", "true"))]).unwrap();
        assert!(template.contains("# Automations: an agent or a command that starts by itself"), "the template's words stay");
        assert!(template.ends_with("name = \"a\"\nwhen = \"every 5m\"\ncommand = \"true\"\n"), "{template}");
        assert_eq!(kept(&template).len(), 1);
    }

    #[test]
    fn what_a_when_says_in_quotes_is_written_so_that_it_is_read_back_the_same() {
        let when = "on file_changed \"src/**/*.rs\" debounce 30s";
        let after = apply("", &[Change::AddSchedule(schedule("watch", when, "cargo check"))]).unwrap();
        assert_eq!(kept(&after), [("watch".to_string(), when.to_string())], "{after}");
        let agent = ScheduleFields { name: "review".into(), when: "daily 09:00".into(), agent: Some("claude".into()), prompt: Some("Say \"hi\"\nand stop".into()), ..Default::default() };
        let after = apply(&after, &[Change::AddSchedule(agent)]).unwrap();
        let read = Config::parse(&after).unwrap().schedules;
        assert_eq!(read.list[1].agent_name(), Some("claude"));
        assert_eq!(read.list[1].prompt_text(), Some("Say \"hi\"\nand stop"), "{after}");
    }

    #[test]
    fn a_schedule_the_reader_would_not_keep_is_not_written_and_says_why() {
        let had = "# mine\n[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\n";
        let refused = |fields: ScheduleFields| apply(had, &[Change::AddSchedule(fields)]).unwrap_err();
        let said = refused(schedule("tidy", "sometimes", "make"));
        assert!(said.contains("schedule \"tidy\": when = \"sometimes\": column 1:"), "{said}");
        let said = refused(ScheduleFields { name: "tidy".into(), when: "every 1h".into(), ..Default::default() });
        assert!(said.contains("starts nothing"), "{said}");
        let said = refused(schedule("a-name-of-more-than-twenty-characters", "every 1h", "make"));
        assert!(said.contains("more than 20 characters"), "{said}");
        let said = refused(ScheduleFields { agent: Some("claude".into()), ..schedule("both", "every 1h", "make") });
        assert!(said.contains("a command and an agent"), "{said}");
        let said = refused(schedule("   ", "every 1h", "make"));
        assert!(said.contains("a schedule needs a name"), "{said}");
        // A name that is taken, however it is spaced or cased, is not given twice.
        for taken in ["nightly", "Nightly", " nightly "] {
            let said = refused(schedule(taken, "every 1h", "make"));
            // Mended to the new fact: the file is called the settings file in every sentence that names it.
            assert!(said.contains(&format!("a [[schedule]] called {} is in the settings file already", taken.trim())), "{said}");
        }
        // What is not written as tables is not written over.
        let said = apply("schedule = 3\n", &[Change::AddSchedule(schedule("x", "every 1h", "make"))]).unwrap_err();
        assert!(said.contains("not written as [[schedule]] tables"), "{said}");
    }

    #[test]
    fn a_schedule_is_changed_where_it_is_written_and_what_the_form_does_not_know_stays() {
        let fields = ScheduleFields {
            name: "nightly".into(),
            when: "daily 04:30".into(),
            command: Some("make all".into()),
            project: Some("~/app".into()),
            queue: true,
            ..Default::default()
        };
        let after = apply(SCHEDULES, &[Change::UpdateSchedule { name: "Nightly".into(), fields }]).unwrap();
        let want = SCHEDULES
            .replace("when = \"daily 03:00\" # at night", "when = \"daily 04:30\" # at night")
            .replace("command = \"make\"\ntz", "command = \"make all\"\ntz")
            .replace("enabled = false\n", "enabled = false\nproject = \"~/app\"\non_overlap = \"queue\"\n");
        assert_eq!(after, want, "the comments, the time zone, the limit and the switch stay, and the others are not touched");
        let read = &Config::parse(&after).unwrap().schedules.list[0];
        assert!(!read.enabled && read.tz.as_deref() == Some("Europe/Moscow") && read.max_minutes == 90);
        // Skipping again says so where the file said queue, and a key that is no more is taken out with its line.
        let back = ScheduleFields { name: "nightly".into(), when: "daily 04:30".into(), command: Some("make all".into()), ..Default::default() };
        let again = apply(&after, &[Change::UpdateSchedule { name: "nightly".into(), fields: back }]).unwrap();
        assert_eq!(again, want.replace("project = \"~/app\"\n", "").replace("on_overlap = \"queue\"", "on_overlap = \"skip\""));
    }

    #[test]
    fn a_schedule_that_starts_another_thing_loses_the_keys_of_the_old_one_and_an_old_rig_key_is_cleared() {
        let text = "[[schedule]]\nname = \"review\"\nwhen = \"daily 09:00\"\nagent = \"claude\"\nprompt = \"Review it.\"\nproject = \"~/app\"\n\n[[schedule]]\nname = \"pair\"\nwhen = \"every 2h\"\nrig = \"duo\"\nprompt = \"Go.\"\nmachine = \"\"\n";
        let command = ScheduleFields { name: "review".into(), when: "daily 09:00".into(), command: Some("make review".into()), ..Default::default() };
        let after = apply(text, &[Change::UpdateSchedule { name: "review".into(), fields: command }]).unwrap();
        let review = &Config::parse(&after).unwrap().schedules.list[0];
        assert_eq!((review.command_text(), review.agent_name(), review.prompt_text(), review.project_dir()), (Some("make review"), None, None, None), "{after}");
        // Saving an old rig schedule with an agent removes the rig key and makes the schedule runnable again.
        let pair = ScheduleFields { name: "pair".into(), when: "every 3h".into(), agent: Some("claude".into()), prompt: Some("Go on.".into()), ..Default::default() };
        let after = apply(&after, &[Change::UpdateSchedule { name: "pair".into(), fields: pair }]).unwrap();
        assert!(!after.contains("rig ="), "{after}");
        let read = Config::parse(&after).unwrap().schedules;
        assert!(read.problems.is_empty(), "{:?}", read.problems);
        assert_eq!((read.list[1].agent_name(), read.list[1].when.as_str(), read.list[1].prompt_text()), (Some("claude"), "every 3h", Some("Go on.")));
    }

    #[test]
    fn a_schedule_is_renamed_unless_the_name_is_another_ones_and_one_that_is_not_there_is_said() {
        let renamed = schedule("nights", "daily 03:00", "make");
        let after = apply(SCHEDULES, &[Change::UpdateSchedule { name: "nightly".into(), fields: renamed }]).unwrap();
        assert_eq!(kept(&after).iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["nights", "tests", "docs"]);
        assert!(after.contains("name = \"nights\"   # the one"), "the comment on its line stays: {after}");
        let said = apply(SCHEDULES, &[Change::UpdateSchedule { name: "nightly".into(), fields: schedule("Tests", "daily 03:00", "make") }]).unwrap_err();
        // Mended to the new fact: the file is called the settings file in every sentence that names it.
        assert!(said.contains("a [[schedule]] called Tests is in the settings file already"), "{said}");
        let said = apply(SCHEDULES, &[Change::UpdateSchedule { name: "nope".into(), fields: schedule("nope", "every 1h", "make") }]).unwrap_err();
        assert!(said.contains("no [[schedule]] in the settings file is called nope"), "{said}");
        // A time that is no schedule leaves the file as it was.
        let said = apply(SCHEDULES, &[Change::UpdateSchedule { name: "tests".into(), fields: schedule("tests", "every", "make") }]).unwrap_err();
        assert!(said.contains("schedule \"tests\": when = \"every\""), "{said}");
    }

    #[test]
    fn a_schedule_is_taken_out_with_its_own_lines_and_the_comment_over_it_and_nothing_else_moves() {
        let middle = apply(SCHEDULES, &[Change::RemoveSchedule("tests".into())]).unwrap();
        assert_eq!(middle, SCHEDULES.replace("[[schedule]]\nname = \"tests\"\nwhen = \"every 30m\"\ncommand = \"cargo test\"\n\n", ""));
        // The first goes with the comment that touches it; the header of the file, which stands apart, stays.
        let first = apply(SCHEDULES, &[Change::RemoveSchedule(" Nightly ".into())]).unwrap();
        assert!(first.starts_with("# mine\n\n[[schedule]]\nname = \"tests\"\n"), "{first}");
        assert!(!first.contains("the night one") && !first.contains("nightly"), "{first}");
        // The same where it is the only one: the header is not lost with it.
        let lone = "# my schedules\n\n# the one\n[[schedule]]\nname = \"only\"\nwhen = \"every 5m\"\ncommand = \"true\"\n";
        assert_eq!(apply(lone, &[Change::RemoveSchedule("only".into())]).unwrap(), "# my schedules\n");
        let no_comment = "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\n\n[[schedule]]\nname = \"tests\"\nwhen = \"every 30m\"\ncommand = \"cargo test\"\n";
        let first = apply(no_comment, &[Change::RemoveSchedule("nightly".into())]).unwrap();
        assert_eq!(first, "[[schedule]]\nname = \"tests\"\nwhen = \"every 30m\"\ncommand = \"cargo test\"\n");
        // The last one takes the list with it: the file is what it was before the first was added.
        let mine = "# mine\ntheme = \"light\"  # so\n";
        let added = apply(mine, &[Change::AddSchedule(schedule("only", "every 5m", "true"))]).unwrap();
        assert_eq!(apply(&added, &[Change::RemoveSchedule("only".into())]).unwrap(), mine);
        // Mended to the new fact: the file is called the settings file in every sentence that names it.
        let said = apply(SCHEDULES, &[Change::RemoveSchedule("nope".into())]).unwrap_err();
        assert!(said.contains("no [[schedule]] in the settings file is called nope"), "{said}");
        assert!(apply("theme = \"light\"\n", &[Change::RemoveSchedule("x".into())]).is_err(), "nothing to take out");
        assert!(apply("schedule = 3\n", &[Change::RemoveSchedule("x".into())]).is_err(), "what is not tables is left alone");
    }

    #[test]
    fn the_picks_of_a_schedule_and_of_the_browser_panel_are_the_changes_of_the_file() {
        let fields = schedule("nightly", "daily 03:00", "make");
        assert_eq!(Pick::AddSchedule(fields.clone()).changes(), [Change::AddSchedule(fields.clone())]);
        assert_eq!(
            Pick::UpdateSchedule { name: "a".into(), fields: fields.clone() }.changes(),
            [Change::UpdateSchedule { name: "a".into(), fields }]
        );
        assert_eq!(Pick::ForgetSchedule("a".into()).changes(), [Change::RemoveSchedule("a".into())]);
        // The panel is one key at the top, and nothing else moves.
        let manual = apply(SAMPLE, &Pick::BrowserPanel(config::BrowserPanel::Manual).changes()).unwrap();
        assert_eq!(Config::parse(&manual).unwrap().browser_panel, config::BrowserPanel::Manual);
        assert!(lines(&manual).contains(&"browser_panel = \"manual\""), "{manual}");
        assert!(manual.contains("# the font\n[font]\nsize = 14 # points\nfamily = \"Menlo\"\n\n[terminal]\n# history\nscrollback = 5000\n"), "{manual}");
        let auto = apply(&manual, &Pick::BrowserPanel(config::BrowserPanel::Auto).changes()).unwrap();
        assert_eq!(Config::parse(&auto).unwrap().browser_panel, config::BrowserPanel::Auto);
        assert_eq!(auto.replace("\"auto\"", "\"manual\""), manual, "one word changed");
    }

    #[test]
    fn the_caps_on_agents_that_start_agents_are_the_keys_of_the_orchestration_table() {
        assert_eq!(
            Pick::AgentLevels(2).changes(),
            [Change::Set { table: "orchestration", key: "max_depth", value: Setting::Int(2) }]
        );
        // They are written the way a person would, once each, on the template (where the table is a comment) and on a file without it.
        for start in [config::TEMPLATE, SAMPLE] {
            let mut text = start.to_string();
            for pick in [Pick::AgentLevels(2), Pick::AgentsEach(8), Pick::AgentsMayStartAgents(false)] {
                text = apply(&text, &pick.changes()).unwrap();
            }
            let orchestration = Config::parse(&text).unwrap().orchestration;
            assert_eq!((orchestration.enabled, orchestration.max_depth, orchestration.max_children), (false, 2, 8), "{text}");
            // Raised again: the same keys, not new lines.
            text = apply(&text, &Pick::AgentsEach(9).changes()).unwrap();
            assert_eq!(text.lines().filter(|line| line.starts_with("max_children")).count(), 1, "{text}");
            assert_eq!(Config::parse(&text).unwrap().orchestration.max_children, 9);
        }
    }

    #[test]
    fn where_helpers_open_is_a_key_of_the_orchestration_table_and_each_choice_reads_back() {
        assert_eq!(
            Pick::HelpersOpen(config::HelpersOpen::Beside).changes(),
            [Change::Set { table: "orchestration", key: "helpers_open", value: Setting::Text("beside".to_string()) }]
        );
        // Written once on the template (where the table is a comment) and on a file without it, and taken back by the same key, not a new line.
        for start in [config::TEMPLATE, SAMPLE] {
            let beside = apply(start, &Pick::HelpersOpen(config::HelpersOpen::Beside).changes()).unwrap();
            assert_eq!(Config::parse(&beside).unwrap().orchestration.helpers_open, config::HelpersOpen::Beside, "{beside}");
            let tab = apply(&beside, &Pick::HelpersOpen(config::HelpersOpen::Tab).changes()).unwrap();
            assert_eq!(Config::parse(&tab).unwrap().orchestration.helpers_open, config::HelpersOpen::Tab, "{tab}");
            assert_eq!(tab.lines().filter(|line| line.starts_with("helpers_open")).count(), 1, "{tab}");
        }
    }

    #[test]
    fn plugins_enabled_and_per_plugin_settings_are_edited_preserving_comments() {
        let mut text = SAMPLE.to_string();
        text = apply(
            &text,
            &[
                Change::SetPluginEnabled { id: "git-pulse".into(), enabled: true },
                Change::SetPluginEnabled { id: "ci-watch".into(), enabled: true },
                Change::SetPluginSetting {
                    id: "ci-watch".into(),
                    key: "branch".into(),
                    value: Setting::Text("main".into()),
                },
                Change::SetPluginSetting {
                    id: "ci-watch".into(),
                    key: "poll_secs".into(),
                    value: Setting::Int(30),
                },
            ],
        )
        .unwrap();
        let cfg = Config::parse(&text).unwrap();
        assert_eq!(cfg.plugins.enabled, vec!["git-pulse".to_string(), "ci-watch".to_string()]);
        let ci = cfg.plugin.get("ci-watch").expect("ci-watch config");
        assert_eq!(ci.settings.get("branch"), Some(&serde_json::json!("main")));
        assert_eq!(ci.settings.get("poll_secs"), Some(&serde_json::json!(30)));
        assert!(text.contains("[plugin.ci-watch]"), "{text}");

        // Disabling one plugin leaves the other enabled and keeps comments intact.
        let after_disable = apply(
            &text,
            &[Change::SetPluginEnabled { id: "git-pulse".into(), enabled: false }],
        )
        .unwrap();
        let cfg2 = Config::parse(&after_disable).unwrap();
        assert_eq!(cfg2.plugins.enabled, vec!["ci-watch".to_string()]);
        assert!(after_disable.contains("# my own settings"), "{after_disable}");
    }

    #[test]
    fn forgetting_a_plugin_takes_its_id_and_its_table_and_nothing_else() {
        let text = apply(
            SAMPLE,
            &[
                Change::SetPluginEnabled { id: "git-pulse".into(), enabled: true },
                Change::SetPluginEnabled { id: "ci-watch".into(), enabled: true },
                Change::SetPluginSetting { id: "ci-watch".into(), key: "branch".into(), value: Setting::Text("main".into()) },
                Change::SetPluginSetting { id: "git-pulse".into(), key: "poll_secs".into(), value: Setting::Int(30) },
            ],
        )
        .unwrap();

        let one_gone = apply(&text, &[Change::ForgetPlugin("ci-watch".into())]).unwrap();
        let cfg = Config::parse(&one_gone).unwrap();
        assert_eq!(cfg.plugins.enabled, vec!["git-pulse".to_string()], "{one_gone}");
        assert!(!cfg.plugin.contains_key("ci-watch") && !one_gone.contains("ci-watch"), "{one_gone}");
        assert_eq!(cfg.plugin.get("git-pulse").and_then(|plugin| plugin.settings.get("poll_secs")), Some(&serde_json::json!(30)), "{one_gone}");
        assert!(one_gone.contains("[plugin.git-pulse]") && one_gone.contains("# my own settings"), "{one_gone}");

        let both_gone = apply(&one_gone, &[Change::ForgetPlugin("git-pulse".into())]).unwrap();
        let cfg = Config::parse(&both_gone).unwrap();
        assert!(cfg.plugins.enabled.is_empty() && cfg.plugin.is_empty(), "{both_gone}");
        assert!(!both_gone.contains("[plugin.") && both_gone.contains("# my own settings"), "the last table takes `[plugin]` with it and the rest stays: {both_gone}");

        // A plugin that the file never named leaves the file as it was, in what it says.
        let same = Config::parse(&apply(&text, &[Change::ForgetPlugin("never-there".into())]).unwrap()).unwrap();
        assert_eq!(same.plugins.enabled, vec!["git-pulse".to_string(), "ci-watch".to_string()]);
        assert_eq!(same.plugin.len(), 2);
        // An id that is no plugin's is refused before it is looked for.
        let refused = apply(&text, &[Change::ForgetPlugin("../x".into())]).unwrap_err();
        assert!(refused.contains("is not a valid plugin id"), "{refused}");
    }
}
