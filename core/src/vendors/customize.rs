//! What each agent keeps of the seven kinds that the Customize view lists, and where Cursio looks for each of them: the LAST slice of a card
//! (`VendorSpec::customize`; `build172_customize_one_place`, C1; the study is `research41_customize_one_place`).
//!
//! Before this slice the same facts stood in three places: the card's `skills_subdir` and `prompt_folders`, the settings sheet's rule files,
//! and a list of folders inside `library::discover_native` (the Thread's `/` menu). The folders of that list are now read from here
//! (`slash_places`), so a fact about where an agent keeps something is written once, on its card.
//!
//! A cell is one of three things, and none of them is a zero:
//! - `Has`: Cursio reads this kind from the places of a `Place`;
//! - `Not`: the agent has none of this kind, and the words say why (only where a document of the agent, its `--help` or its card says so);
//! - `Unknown`: the agent may have it, but nobody has looked where, or Cursio has no reader for it yet. It is drawn as one quiet line that
//!   says so (`Cell::standing`), never as a count of nothing: a list that is empty and a list that is not read look the same as numbers and
//!   mean different things. Every cell is `Unknown` until a look at the agent's own documents or a check says otherwise, and the comment
//!   above a cell names the document.

use std::path::{Path, PathBuf};

use super::{VendorId, VendorSpec};

/// The seven kinds, in the order of the pills of the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Skills,
    Servers,
    Rules,
    Commands,
    Hooks,
    Subagents,
    Plugins,
}

impl Kind {
    pub const ALL: [Kind; 7] = [Kind::Skills, Kind::Servers, Kind::Rules, Kind::Commands, Kind::Hooks, Kind::Subagents, Kind::Plugins];

    /// Where the kind stands in `ALL` and in the array of a card's cells.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The word of the pill.
    pub const fn title(self) -> &'static str {
        match self {
            Kind::Skills => tr_const!("Skills"),
            Kind::Servers => tr_const!("MCP"),
            Kind::Rules => tr_const!("Rules"),
            Kind::Commands => tr_const!("Commands"),
            Kind::Hooks => tr_const!("Hooks"),
            Kind::Subagents => tr_const!("Subagents"),
            Kind::Plugins => tr_const!("Plugins"),
        }
    }

    /// The word that probe names, dumps and the palette use: lower case, one word.
    pub const fn slug(self) -> &'static str {
        match self {
            Kind::Skills => "skills",
            Kind::Servers => "servers",
            Kind::Rules => "rules",
            Kind::Commands => "commands",
            Kind::Hooks => "hooks",
            Kind::Subagents => "subagents",
            Kind::Plugins => "plugins",
        }
    }

    /// What one thing of the kind is called, for a sentence ("has no skills folder").
    pub const fn noun(self) -> &'static str {
        match self {
            Kind::Skills => tr_const!("skills folder"),
            Kind::Servers => tr_const!("MCP file"),
            Kind::Rules => tr_const!("rules file"),
            Kind::Commands => tr_const!("commands folder"),
            Kind::Hooks => tr_const!("hooks file"),
            Kind::Subagents => tr_const!("subagents folder"),
            Kind::Plugins => tr_const!("plugins folder"),
        }
    }

    pub fn from_slug(word: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.slug() == word)
    }
}

/// What a place is counted from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    /// The agent's own folder (`~/.claude`; a moved one when the agent says it was moved: `VendorSpec::current_home`).
    Agent,
    /// The person's home folder.
    Home,
    /// The folder of the project that the tab works in.
    Project,
    /// The folder that the agent's own installer fills (only Cursor's `skills-cursor` is known), counted from the agent's folder: a person does
    /// not keep what is there, so the view shows it only when it is asked for.
    BuiltIn,
}

/// How what lies in a place is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Folders that each hold a `SKILL.md` (the name is the folder's, or the file's own `name:`).
    SkillDirs,
    /// The same, and one level further down, inside a CATEGORY folder of the place (`skills/mlops/axolotl/SKILL.md`: Hermes Agent's layout, where the skills that it installs all lie below a category). The name is
    /// given as `SkillDirs` gives it, the file's own `name:` or else the skill's own folder (`axolotl`), and is never the category's; a category that holds no skill lists none, and a folder deeper than that is not read.
    SkillCategories,
    /// Files of the folder that end in one of these words; the file's stem is the name, and its head says what it is.
    Files(&'static [&'static str]),
    /// One named file.
    File,
    /// Read by the readers the card's other facts feed (`mcp_*` for servers, the hooks slice for hooks): the place has no path of its own.
    FromCard,
    /// Claude Code's `plugins/installed_plugins.json`.
    PluginList,
    /// Cursor Agent's `plugins/cache/<marketplace>/<plugin>`.
    PluginCache,
    /// The events of a JSON file of hooks, by name and by how many programs of the person's own are set on each. What a program says is
    /// never read out, and Cursio's own hooks are not counted here (the card's hooks slice says how they stand).
    HookEvents(HookShape),
}

/// How a file of hooks lists the programs of one event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookShape {
    /// `{ "hooks": { "<event>": [ { "matcher": "...", "hooks": [ { "command": "..." } ] } ] } }`: Claude Code's, Codex's and Gemini CLI's.
    Nested,
    /// `{ "hooks": { "<event>": [ { "command": "..." } ] } }`: Cursor Agent's.
    Flat,
}

/// A hooks file in the nested shape.
pub const HOOKS_NESTED: Shape = Shape::HookEvents(HookShape::Nested);
/// A hooks file in the flat shape.
pub const HOOKS_FLAT: Shape = Shape::HookEvents(HookShape::Flat);

/// Markdown files, the plain case.
pub const MD: Shape = Shape::Files(&[".md"]);
/// Markdown files that may also end in `.mdc` (Cursor Agent's and omp's rules).
pub const MD_MDC: Shape = Shape::Files(&[".md", ".mdc"]);
/// Gemini CLI's commands are TOML files.
pub const TOML: Shape = Shape::Files(&[".toml"]);
/// Plugins and extensions that are one script each (OpenCode's `plugins`, pi's `extensions`).
pub const SCRIPTS: Shape = Shape::Files(&[".ts", ".js"]);

/// One folder or file that an agent reads, and how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub base: Base,
    /// From the base, with `/` between its parts. Empty for `Shape::FromCard`.
    pub path: &'static str,
    pub shape: Shape,
    /// Whether the Thread's `/` menu has always offered what it finds here (`library::discover_native`). Most places are not: a Codex prompt
    /// is not typed as `/name` in a Thread, and a rule is not run. A new place is not offered until its owner says so.
    pub slash: bool,
}

impl Spot {
    pub const fn new(base: Base, path: &'static str, shape: Shape) -> Spot {
        Spot { base, path, shape, slash: false }
    }

    /// A place that the `/` menu offers from.
    pub const fn slash(base: Base, path: &'static str, shape: Shape) -> Spot {
        Spot { base, path, shape, slash: true }
    }
}

/// Where Cursio reads one kind of one agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub spots: &'static [Spot],
    /// Agents whose places of the same kind this agent reads too, after its own (omp reads `.claude` and `.codex` after `.omp`; it read `.gemini` too until 19.3.0). A
    /// thing found in one of THEIR places carries this agent's mark too.
    pub also_reads: &'static [VendorId],
    /// True where this agent reads the places that belong to no agent and that several read (`SHARED`: `~/.agents/skills`, `AGENTS.md`).
    pub shared: bool,
}

impl Place {
    pub const fn of(spots: &'static [Spot]) -> Place {
        Place { spots, also_reads: &[], shared: false }
    }

    pub const fn also(self, agents: &'static [VendorId]) -> Place {
        Place { spots: self.spots, also_reads: agents, shared: self.shared }
    }

    pub const fn shared(self) -> Place {
        Place { spots: self.spots, also_reads: self.also_reads, shared: true }
    }

    /// Read through the card's own other facts (servers, hooks), with no path here.
    pub const FROM_CARD: Place = Place { spots: &[Spot { base: Base::Agent, path: "", shape: Shape::FromCard, slash: false }], also_reads: &[], shared: false };
}

/// What a card says of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// Cursio reads it from these places.
    Has(Place),
    /// The agent has none of this kind, and why, in words that fit after the agent's name.
    Not(&'static str),
    /// Cursio does not know where the agent keeps them, or cannot read them yet. The default.
    Unknown,
}

/// How a cell stands, which is all that a count or a line may be drawn from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Cursio reads it: a count is true, also a count of none.
    Reads,
    /// The agent has none, and a line says why.
    HasNone,
    /// Cursio does not read it: a quiet line says so and no number is drawn.
    DoesNotRead,
}

impl Cell {
    pub const fn standing(self) -> Standing {
        match self {
            Cell::Has(_) => Standing::Reads,
            Cell::Not(_) => Standing::HasNone,
            Cell::Unknown => Standing::DoesNotRead,
        }
    }

    pub const fn place(self) -> Option<Place> {
        match self {
            Cell::Has(place) => Some(place),
            _ => None,
        }
    }

    /// Whether the agent has the kind, as far as anyone knows: a cell that is not read still counts, a cell that says none does not.
    pub const fn may_have(self) -> bool {
        !matches!(self, Cell::Not(_))
    }
}

/// The seven cells of one card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Customize {
    pub skills: Cell,
    pub servers: Cell,
    pub rules: Cell,
    pub commands: Cell,
    pub hooks: Cell,
    pub subagents: Cell,
    pub plugins: Cell,
    /// Why a kind that is `Unknown` above is not read, where the card says so: in words that fit after the agent's name (`it keeps each skill one folder down`), one for a kind. The page of the agent
    /// says it under `Not read yet`, so that a line that says Cursio has not read a list also says why and is never taken for a list that is empty. A kind that is `Unknown` with no word here is a kind
    /// that nobody has looked up; a kind that is not `Unknown` has none (`customize_tests`).
    pub unread: &'static [(Kind, &'static str)],
}

impl Customize {
    /// Why the card does not read this kind, in the card's own words: None where the card does not say (`unread`).
    pub fn unread_reason(&self, kind: Kind) -> Option<&'static str> {
        self.unread.iter().find(|(of, _)| *of == kind).map(|(_, why)| *why)
    }

    pub const fn cell(&self, kind: Kind) -> Cell {
        match kind {
            Kind::Skills => self.skills,
            Kind::Servers => self.servers,
            Kind::Rules => self.rules,
            Kind::Commands => self.commands,
            Kind::Hooks => self.hooks,
            Kind::Subagents => self.subagents,
            Kind::Plugins => self.plugins,
        }
    }

    pub const fn cells(&self) -> [Cell; 7] {
        [self.skills, self.servers, self.rules, self.commands, self.hooks, self.subagents, self.plugins]
    }
}

/// The seven cells of a card, in the order of `Kind::ALL`.
#[cfg(any(test, test_support))]
pub fn cells(card: &VendorSpec) -> [Cell; 7] {
    card.customize.cells()
}

/// The kinds that at least one of these agents has, or may have: those are the pills. A kind that no agent here has is not drawn.
pub fn kinds_here(cards: &[&VendorSpec]) -> Vec<Kind> {
    Kind::ALL.into_iter().filter(|kind| cards.iter().any(|card| card.customize.cell(*kind).may_have())).collect()
}

/// The places that belong to no agent and that several read: the cross-agent skills folder (the documents of Codex, OpenCode, Cursor Agent and
/// pi name `~/.agents/skills` and `.agents/skills`) and the `AGENTS.md` of a project. A card with `Place::shared` reads them.
pub const SHARED: Shared = Shared {
    skills: &[
        Spot::slash(Base::Home, ".agents/skills", Shape::SkillDirs),
        Spot::slash(Base::Project, ".agents/skills", Shape::SkillDirs),
        // The older spelling, which the scan of the `/` menu has always read; no document that was looked at names it.
        Spot::slash(Base::Home, ".agent/skills", Shape::SkillDirs),
        Spot::slash(Base::Project, ".agent/skills", Shape::SkillDirs),
    ],
    rules: &[Spot::slash(Base::Project, "AGENTS.md", Shape::File)],
};

/// What `SHARED` holds, by kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shared {
    pub skills: &'static [Spot],
    pub rules: &'static [Spot],
}

impl Shared {
    pub const fn spots(&self, kind: Kind) -> &'static [Spot] {
        match kind {
            Kind::Skills => self.skills,
            Kind::Rules => self.rules,
            _ => &[],
        }
    }
}

// ---- reading the places -------------------------------------------------------------------------------------------------------------

/// One folder or file of the Thread's `/` menu scan: where it is, how to read it, whose it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub path: PathBuf,
    pub shape: Shape,
    pub kind: Kind,
    /// The agent whose place it is; none for a place of `SHARED`.
    pub owner: Option<VendorId>,
    /// True where it lies in the project and not in the person's own folders.
    pub project: bool,
}

/// The order that the scan has always taken the agents in. It matters where one skill is linked into several folders (the first folder that
/// is read names the agent that owns it, `discover_native` keeps one entry for each file).
const SLASH_ORDER: [Step; 9] = [
    Step::Card(VendorId::Claude),
    Step::Card(VendorId::Cursor),
    Step::Shared(Kind::Skills),
    Step::Card(VendorId::Codex),
    Step::Card(VendorId::OpenCode),
    Step::Card(VendorId::Omp),
    Step::Card(VendorId::Pi),
    Step::Card(VendorId::Hermes),
    Step::Shared(Kind::Rules),
];

/// The kinds the `/` menu's scan reads, in the order of one agent's folders (Claude's commands came before its skills).
const SLASH_KINDS: [Kind; 3] = [Kind::Commands, Kind::Skills, Kind::Rules];

#[derive(Clone, Copy)]
enum Step {
    Card(VendorId),
    Shared(Kind),
}

/// The places that the Thread's `/` menu offers from, in reading order: the project's first, then the person's, then the agent folders that a
/// person has moved (when `home` is the process's own home). Each is a place of a card whose spot says `slash`.
pub fn slash_places(project_root: Option<&Path>, home: &Path) -> Vec<Read> {
    let mut in_project = Vec::new();
    let mut in_home = Vec::new();
    let mut moved = Vec::new();
    let own_home = crate::procinfo::home().as_deref() == Some(home);
    for step in SLASH_ORDER {
        let (owner, kinds): (Option<VendorId>, &[Kind]) = match &step {
            Step::Card(id) => (Some(*id), &SLASH_KINDS),
            Step::Shared(kind) => (None, std::slice::from_ref(kind)),
        };
        for kind in kinds {
            for spot in spots_of(owner, *kind).iter().filter(|spot| spot.slash) {
                match (spot.base, owner) {
                    (Base::Project, _) => {
                        if let Some(root) = project_root {
                            in_project.push(read_of(root, spot, *kind, owner, true));
                        }
                    }
                    (Base::Home, _) => in_home.push(read_of(home, spot, *kind, owner, false)),
                    (Base::Agent, Some(id)) => {
                        let card = id.spec();
                        in_home.push(read_of(&card.default_home_in(home), spot, *kind, owner, false));
                        let current = card.current_home();
                        if own_home && current != card.default_home_in(home) {
                            moved.push(read_of(&current, spot, *kind, owner, false));
                        }
                    }
                    // A place of no agent has no folder of an agent's; and what an installer fills is never offered.
                    (Base::Agent, None) | (Base::BuiltIn, _) => {}
                }
            }
        }
    }
    in_project.extend(in_home);
    in_project.extend(moved);
    in_project
}

/// The places where one agent keeps its subagents, in reading order: the project's first, then the person's own folder of the agent (and the folder it was moved to). The `/` menu
/// does not read them, since a subagent is not a command; the `@` menu names one (`@agent-NAME`), and reads these.
pub fn subagent_places(id: VendorId, project_root: Option<&Path>, home: &Path) -> Vec<Read> {
    let mut in_project = Vec::new();
    let mut in_home = Vec::new();
    let own_home = crate::procinfo::home().as_deref() == Some(home);
    let card = id.spec();
    for spot in spots_of(Some(id), Kind::Subagents) {
        match spot.base {
            Base::Project => {
                if let Some(root) = project_root {
                    in_project.push(read_of(root, spot, Kind::Subagents, Some(id), true));
                }
            }
            Base::Home => in_home.push(read_of(home, spot, Kind::Subagents, Some(id), false)),
            Base::Agent => {
                in_home.push(read_of(&card.default_home_in(home), spot, Kind::Subagents, Some(id), false));
                let current = card.current_home();
                if own_home && current != card.default_home_in(home) {
                    in_home.push(read_of(&current, spot, Kind::Subagents, Some(id), false));
                }
            }
            Base::BuiltIn => {}
        }
    }
    in_project.extend(in_home);
    in_project
}

const NO_SPOTS: &[Spot] = &[];

/// The places of one kind of one owner: a card's own, or the shared ones when there is no owner.
pub fn spots_of(owner: Option<VendorId>, kind: Kind) -> &'static [Spot] {
    match owner {
        Some(id) => id.spec().customize.cell(kind).place().map_or(NO_SPOTS, |place| place.spots),
        None => SHARED.spots(kind),
    }
}

fn read_of(base: &Path, spot: &Spot, kind: Kind, owner: Option<VendorId>, project: bool) -> Read {
    Read { path: spot.path.split('/').fold(base.to_path_buf(), |path, part| path.join(part)), shape: spot.shape, kind, owner, project }
}

/// Whether `card` reads the places of `other` for `kind`: its own are not counted.
#[cfg(any(test, test_support))]
pub fn also_reads(card: &VendorSpec, kind: Kind, other: VendorId) -> bool {
    card.customize.cell(kind).place().is_some_and(|place| place.also_reads.contains(&other))
}

/// The agents that read a thing found in a place of `owner` (or of `SHARED` when `owner` is none): the owner, every agent whose place says it
/// also reads the owner's, and, for a shared place, every agent that reads the shared places. In the order of `VendorId::ALL`.
pub fn readers_of(kind: Kind, owner: Option<VendorId>) -> Vec<VendorId> {
    super::VendorId::ALL
        .into_iter()
        .filter(|id| {
            let Some(place) = id.spec().customize.cell(kind).place() else { return false };
            match owner {
                Some(owner) => *id == owner || place.also_reads.contains(&owner),
                None => place.shared,
            }
        })
        .collect()
}
