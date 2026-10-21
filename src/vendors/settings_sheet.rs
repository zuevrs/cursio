//! What the in-window settings sheet of an agent other than omp says (`agent_sheet`, the facts it reads; `chat_ui::agent_sheet`, the page),
//! kept on each agent's card as `VendorSpec::settings_sheet`: where its settings file is, which keys of it the page names, what is only
//! counted, which files it reads for rules and where a project lists its servers.
//!
//! These are NAMES of keys and of files, never a value: the sheet reads the files, says what they say of the next Thread, opens them and
//! writes nothing. A fact that was seen on a real file or in the agent's own words says so beside it; a fact that is from memory says that.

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
    /// One of a few words.
    Choice(&'static [Word]),
    Switch,
    Text,
    /// How many commands and files the key `permissions` allows and denies, and nothing of what they are.
    PermissionRules,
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

/// What the settings sheet of one agent reads and says. None of it is written anywhere by Cursio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsSheet {
    /// The words of the door: the pane's `...` menu row, the `/settings` row and the palette row.
    pub door: &'static str,
    /// None where no settings file is known (`dsh`): the page then offers the agent's folder only.
    pub file: Option<SettingsFile>,
    /// What a new Thread starts with. A key the file does not have is not drawn; the page names it in one quiet line.
    pub keys: &'static [SettingKey],
    pub counted: &'static [Counted],
    pub rules: &'static [Rule],
    /// What the page says when none of the rules is in the folder.
    pub rules_hint: &'static str,
    /// Where a project lists its MCP servers, from the project's folder, in the shape of `VendorSpec::mcp_shape`. The agent's own list
    /// is `VendorSpec::current_mcp_file`.
    pub project_servers: &'static [&'static str],
    /// A sentence the page adds about this agent.
    pub note: Option<&'static str>,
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
