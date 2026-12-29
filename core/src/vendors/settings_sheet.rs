//! What the page of an agent other than omp says of its settings (`agent_sheet`, the facts it reads; `settings_ui::agent_page`, the page in Settings, Agents),
//! kept on each agent's card as `VendorSpec::settings_sheet`: where its settings file is, which keys of it the page names, what is only
//! counted, which files it reads for rules and where a project lists its servers.
//!
//! These are NAMES of keys and of files, never a value: the page reads the files, says what they say of the next Thread and opens them.
//! It writes only the keys that a card marks `Pick` or `Toggle` (`agent_sheet::write`), one at a time and by the person's press: Codex's four, Cursor Agent's switches
//! (Vim keys, thinking, line numbers), and pi's theme and its hiding of thinking. The one other thing it writes is a rule that a person takes out of Cursor Agent's lists of
//! permissions (`PermissionRules`, `agent_sheet::rules`), which Undo puts back, and no other rule is ever put in. Every other key of every card is read and never written, and so is every key of a
//! file that is not strict JSON or TOML (OpenCode's `opencode.jsonc`). A fact that was seen on a real file or in the agent's own words says so beside it; a fact that is from memory says that.

/// How an agent's settings file is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileFormat {
    Json,
    /// JSON that its agent also reads with comments and trailing commas in it (OpenCode's `opencode.jsonc`): read here, never written.
    Jsonc,
    Toml,
}

impl FileFormat {
    pub const fn name(self) -> &'static str {
        match self {
            FileFormat::Json => "JSON",
            FileFormat::Jsonc => "JSONC",
            FileFormat::Toml => "TOML",
        }
    }
}

/// Where the settings file is, in the agent's own folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsFile {
    /// The names it may have: the first of them that is there is the file, and none there means the first is where it would be.
    pub names: &'static [&'static str],
    pub format: FileFormat,
}

/// One value of a setting, and the word the page shows for it (`acceptEdits` is shown as `Accept edits`). A value that is not in the
/// list is shown as the file spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word {
    pub value: &'static str,
    pub shown: &'static str,
}

/// A choice that the page also CHANGES in the file (`agent_sheet::write`): the words it may write, and the one thing the open Thread can say
/// against the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    /// The only words that are ever written for the key, with the words the page shows for them: each one was seen in the agent's own words
    /// (its `--help`, its recorded options), never put here from memory.
    pub words: &'static [Word],
    /// Words that the agent had for the key once, or that its card knew from memory: shown when a file has one, never offered and never written.
    pub named: &'static [Word],
    /// The option of a Thread, by its `category` in the adapter's own words (`mode`, `thought_level`), whose chip may stand against this key
    /// while the Thread runs: a Thread keeps what it began with, so the page says what the open one uses (`This Thread uses ...`).
    pub thread: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
    /// One of a few words, read and never written.
    Choice(&'static [Word]),
    /// One of a few words that the page writes into the file as well as reads (a card of an agent whose file may be written).
    Pick(&'static Pick),
    /// On or off, read and never written.
    Switch,
    /// On or off that the page writes into the file as well as reads.
    Toggle,
    Text,
    /// The commands and files that the key `permissions` allows, asks about and denies: the count, and the rules one by one in the words that are safe to show (`agent_sheet::permissions`:
    /// a command by its plain words, so that a secret in one never leaves the file).
    PermissionRules,
}

impl KeyKind {
    /// The words of a choice that are shown for what a file holds (for a `Pick`, the written ones first, then those that are only named), whether the
    /// page writes the key or not.
    pub fn words(&self) -> Vec<Word> {
        match self {
            KeyKind::Choice(words) => words.to_vec(),
            KeyKind::Pick(pick) => pick.words.iter().chain(pick.named).copied().collect(),
            _ => Vec::new(),
        }
    }

    /// Whether the page writes this key: the one question that `agent_sheet::write` asks of a card before it touches a file.
    pub fn is_written(&self) -> bool {
        matches!(self, KeyKind::Pick(_) | KeyKind::Toggle)
    }

    /// Whether the key is on or off, whether the page writes it or not.
    pub fn is_switch(&self) -> bool {
        matches!(self, KeyKind::Switch | KeyKind::Toggle)
    }
}

/// A key of the settings file that the page names, in the order of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingKey {
    /// The name that the page's controls are known by (`agent-value-<id>`).
    pub id: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    /// Where the key is in the file, as a path of names; the first of these paths that the file has is the one that is read.
    pub paths: &'static [&'static [&'static str]],
    pub kind: KeyKind,
}

/// A part of the file that the page only counts: the names under it, never what they hold (`env`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counted {
    pub path: &'static [&'static str],
    pub one: &'static str,
    pub many: &'static str,
}

/// Where a rule file is looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleBase {
    /// The folder the Thread works in.
    Project,
    /// The agent's own folder (`~/.codex`).
    AgentFolder,
}

/// The agent reads a file only when none of `unless` is there, and the page says so beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Skip {
    /// Names, from the same base as the file.
    pub unless: &'static [&'static str],
    /// The words of the page when one of them is there (`Not read: AGENTS.override.md comes first`).
    pub why: &'static str,
    /// Some: the names are looked for in the folders above the project too, and these are the words when that is where one is.
    pub above: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    File { base: RuleBase, name: &'static str, skip: Option<Skip> },
    /// Every `.mdc` and `.md` file of a folder of the project, a row each (Cursor's `.cursor/rules`).
    Folder { dir: &'static str },
}

/// What the settings sheet of one agent reads and says. Only the keys marked `Pick` or `Toggle` are ever written by Cursio, and by the person's press, and a rule of `PermissionRules` that is taken out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsSheet {
    /// The words of the door: the pane's `...` menu row, the `/settings` row and the palette row.
    pub door: &'static str,
    /// None where no settings file is read: dsh's is not known, and Hermes Agent keeps its settings in YAML, which has no reader here for them. The page then has no row for the file and no key to show; the
    /// servers of a card that has a shape for them (`VendorSpec::mcp_shape`) and the rules files are read all the same.
    pub file: Option<SettingsFile>,
    /// What a new Thread starts with. A key that the page does not write is not drawn when the file does not have it; the page names it in one
    /// quiet line. A key that it writes is always drawn, with `Default` for what the file does not say.
    pub keys: &'static [SettingKey],
    pub counted: &'static [Counted],
    pub rules: &'static [Rule],
    /// Where a project lists its MCP servers, from the project's folder, in the shape of `VendorSpec::mcp_shape`. The agent's own list
    /// is `VendorSpec::current_mcp_file`.
    pub project_servers: &'static [&'static str],
}

pub(super) const fn word(value: &'static str, shown: &'static str) -> Word {
    Word { value, shown }
}

/// The rule file that every agent that reads `AGENTS.md` has in the project, with nothing to be skipped for.
pub(super) const fn project_file(name: &'static str) -> Rule {
    Rule::File { base: RuleBase::Project, name, skip: None }
}

pub(super) const fn folder_file(name: &'static str) -> Rule {
    Rule::File { base: RuleBase::AgentFolder, name, skip: None }
}
