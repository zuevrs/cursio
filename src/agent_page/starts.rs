//! The rows Model, Effort and Mode of the page of one agent (`agent_page`), as plain facts for the window to draw: for each menu, the entries it has, the one that stands,
//! where the value comes from and what a pick of it writes. Nothing here reads a file or draws: it is given what `Data` read (the keys of the agent's own settings file
//! and the models the agent listed) and what the person's table says (`[agent_start.NAME]`, `config::AgentStart`), so each promise is a test.
//!
//! A value is written in ONE of two places, and only the card says which:
//! - Codex's keys `approval_policy`, `sandbox_mode` and `model_reasoning_effort` (and `network_access`, which has no row here) are the keys of an agent's own file that a START writes,
//!   one at a time by the person's press and with an Undo (`agent_sheet::write`): their rows say `saved in` the file. The few other keys that the window changes (Cursor Agent's and pi's,
//!   `file_keys`) are no start: they are rows of their own, and no word of a start is written into the file of an agent but Codex's.
//! - Every other row keeps its word in Cursio's own table for the agent, and the word is GIVEN to the agent when a Thread starts (`--model`, `--effort`, `--mode`, the road
//!   a profile's start takes): the agent's files are not touched and a Thread that runs keeps what it began with.
//!
//! A menu offers only what the facts at hand say the agent has: the models it listed (a Thread of it said them; `small_jobs::listed`), the levels of its effort that its card
//! names, and the modes that its card names that do not give the agent everything (a mode that skips every ask is the Thread's own to pick, never a word that every new
//! Thread of an agent is started with). A word that is set and is not among them stays in the menu, lit, so that it can be seen and taken out. omp has no row: its settings
//! are its own sheet.

use crate::agent_sheet::{Held, Setting};
use crate::config::{AgentStart, StartWord};
use crate::vendors::VendorId;
use crate::vendors::power::Level;
use crate::vendors::settings_sheet::{KeyKind, SettingKey, Word};

/// The one agent whose own settings file the rows of a START write, and only the keys that its card marks as written (`KeyKind::Pick`). Mended to the new fact: his answer `d69_writes` kept
/// every write to Codex's four keys, and the task b5527 added the few keys of Cursor Agent's and pi's own files that the window changes (`file_keys`, which are no rows of a start). A card that
/// someday marks a key as written does not make a row of a start write the agent's file by itself.
pub const WRITES_FILE_OF: VendorId = VendorId::Codex;

/// The longest a model's name is shown in a menu, in characters (`graphemes::middle` cuts it between whole clusters): as long as a chip of the row of small jobs (`small_jobs::CHIP_CHARS`, which only a
/// window has, so the number is said here and `settings_ui` pins the two to one another).
pub const MOST_NAME: usize = 28;

/// What a menu is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Model,
    Effort,
    Mode,
    /// Codex's own words for when it asks before it runs a command: one of the two menus of its Mode.
    Approval,
    /// Codex's own words for what it may change: the other.
    Sandbox,
}

impl Part {
    /// The name that the menu is known by to a script (`agent-page-NAME`).
    pub const fn slug(self) -> &'static str {
        match self {
            Part::Model => "model",
            Part::Effort => "effort",
            Part::Mode => "mode",
            Part::Approval => "approval",
            Part::Sandbox => "sandbox",
        }
    }

    /// What it is called: the title of a row, and the word before each menu of a row that has two.
    pub fn caption(self) -> &'static str {
        match self {
            Part::Model => tr!("Model"),
            Part::Effort => tr!("Effort"),
            Part::Mode => tr!("Mode"),
            Part::Approval => tr!("Approval"),
            Part::Sandbox => tr!("Sandbox"),
        }
    }
}

/// Where a pick of a menu is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writes {
    /// One word of Cursio's table for the agent, which a start gives the agent: nothing of the agent's own files is written.
    Table(StartWord),
    /// The key of the agent's own file that has this id in its card (`SettingsSheet::keys`), by `agent_sheet::write`.
    File(&'static str),
}

/// One entry of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The word as it is written (for the file or for the table); none is the agent's own default, which takes the word out.
    pub value: Option<String>,
    /// What the menu says for it.
    pub shown: String,
}

/// Where the value that stands comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The agent's own file says it, and Cursio does not write the key: `from ~/.claude/settings.json`.
    FromFile(String),
    /// A key that Cursio writes in the agent's file holds it: `saved in ~/.codex/config.toml`.
    SavedInFile(String),
    /// The person's table for the agent holds it, which a start gives the agent: `saved in Cursio's settings`.
    SavedInTable,
    /// Nothing says it, so it is the agent's own choice.
    OwnDefault,
    /// The agent's own file cannot be read, so what it says of this is not known: where the file is, and why it cannot be read (the words of the file's own line, `FileState::Unreadable`).
    Unreadable(String, String),
}

impl Source {
    /// The words under the row's title, for the agent called `agent`.
    pub fn words(&self, agent: &str) -> String {
        match self {
            Source::FromFile(file) => tr_f!("from {file}", file = file),
            Source::SavedInFile(file) => tr_f!("saved in {file}", file = file),
            Source::SavedInTable => tr!("saved in Cursio\u{2019}s settings").to_string(),
            Source::OwnDefault => tr_f!("{agent}\u{2019}s own default", agent = agent),
            // The reason is the one that the line of the file above the rows already gives (`Unreadable`), so that the chip that says `Unknown` is never a bare word.
            Source::Unreadable(file, why) if why.trim().is_empty() => tr_f!("{file} cannot be read", file = file),
            Source::Unreadable(file, why) => tr_f!("{file} cannot be read: {why}", file = file, why = super::after_a_colon(why.trim().trim_end_matches('.'))),
        }
    }
}

/// One menu with what stands in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Control {
    pub part: Part,
    pub writes: Writes,
    /// The entries: the first is always the agent's own default.
    pub choices: Vec<Choice>,
    /// The entry that is lit. None where what stands is a value that is no entry (the agent's file says a model that it does not list): the chip says `stands`.
    pub lit: Option<usize>,
    /// What the chip says while no entry is lit.
    pub stands: String,
    pub source: Source,
    /// Whether a pick of it can be written now. A key of the agent's own file is not while the file cannot be read (or its folder is not there): the value is only said.
    pub editable: bool,
    /// What is left to say under the row when the menu has nothing to choose from yet.
    pub hint: Option<String>,
}

impl Control {
    /// The words of the chip: the lit entry's, or the value that stands.
    pub fn chip(&self) -> &str {
        self.lit.and_then(|at| self.choices.get(at)).map_or(self.stands.as_str(), |choice| choice.shown.as_str())
    }
}

/// A row of the page: its title, and one menu (two where Codex's Mode is its approval and its sandbox).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub part: Part,
    pub controls: Vec<Control>,
}

/// The facts the rows are made of.
pub struct Inputs<'a> {
    pub card: VendorId,
    /// What the agent's own file holds at the keys of its card (`agent_sheet::Facts::settings`); none for an agent with no file.
    pub file: &'a [Setting],
    /// The file as a person writes its place, `~/.codex/config.toml`.
    pub label: Option<&'a str>,
    /// Whether the keys that Cursio writes in that file may be changed now (`Facts::can_change`).
    pub can_write: bool,
    /// Why the file is there and cannot be read (`FileState::Unreadable`): what it says is not known, so no row claims that the agent is on its own default, and the rows say why. None
    /// where the file can be read or is not there.
    pub unreadable: Option<&'a str>,
    /// What the person's table says for this agent.
    pub table: Option<&'a AgentStart>,
    /// The models that the agent listed: the value and the name, in its order.
    pub models: &'a [(String, String)],
}

fn first_capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// The model's name for a menu, cut in its middle between whole clusters (`graphemes::middle`, as a chip cuts it): the ids of one provider share their start, and the end is what tells them apart.
fn cut(words: &str) -> String {
    crate::graphemes::middle(words, MOST_NAME)
}

/// The entry that is the agent's own default.
fn own() -> Choice {
    Choice { value: None, shown: tr!("Default").to_string() }
}

fn key_of(card: VendorId, id: &str) -> Option<&'static SettingKey> {
    card.spec().settings_sheet?.keys.iter().find(|key| key.id == id)
}

fn fact<'a>(file: &'a [Setting], id: &str) -> Option<&'a Setting> {
    file.iter().find(|setting| setting.key.id == id)
}

/// What the file says at `id`, as its words, where it says anything.
fn file_says(file: &[Setting], id: &str) -> Option<String> {
    fact(file, id).and_then(|setting| setting.shown.clone()).map(|words| words.trim().to_string()).filter(|words| !words.is_empty())
}

/// The entry that a word names, by the value it is written as or else by the words that the menu has for it, in any case: a person writes `Plan` for `plan`. The value comes
/// first, and the entry for the agent's own default (it has no value, it is no word) is never named by a word: the word `default` is the mode that Claude Code shows as `Ask`,
/// not the entry that says `Default`.
fn position_of(choices: &[Choice], word: &str) -> Option<usize> {
    let by_value = choices.iter().position(|choice| choice.value.as_deref().is_some_and(|value| value.eq_ignore_ascii_case(word)));
    by_value.or_else(|| choices.iter().position(|choice| choice.value.is_some() && choice.shown.eq_ignore_ascii_case(word)))
}

/// The menu for a word of the table, with `choices` after the agent's own default. The word that the table says stays among them, lit, where the agent does not offer it;
/// where the table says none and the file does, the file's word is what stands, and the source says the file.
fn table_control(inputs: &Inputs, part: Part, word: StartWord, said: Option<&str>, mut choices: Vec<Choice>, file_id: &str, hint: Option<String>) -> Control {
    if let Some(said) = said.filter(|said| position_of(&choices, said).is_none()) {
        choices.push(Choice { value: Some(said.to_string()), shown: cut(said) });
    }
    let label = inputs.label.unwrap_or_default().to_string();
    let (lit, stands, source) = match (said, file_says(inputs.file, file_id)) {
        (Some(said), _) => (position_of(&choices, said), String::new(), Source::SavedInTable),
        (None, Some(file)) => (position_of(&choices, &file), file, Source::FromFile(label)),
        (None, None) => match inputs.unreadable {
            Some(why) => (Some(0), String::new(), Source::Unreadable(label, why.to_string())),
            None => (Some(0), String::new(), Source::OwnDefault),
        },
    };
    Control { part, writes: Writes::Table(word), choices, lit, stands, source, editable: true, hint }
}

/// The menu for a key of the card that the page writes in the agent's file (`KeyKind::Pick`): the words that are ever written, after the agent's own default. What the file
/// holds at the key says which is lit; a word that the card only NAMES, or one that it does not know, is shown by the chip and lights none, as the sheet of the Thread shows
/// it, and is never offered.
fn file_control(part: Part, id: &'static str, inputs: &Inputs) -> Option<Control> {
    file_control_of(&key_of, part, id, inputs)
}

/// `file_control` with the lookup of a card's keys given: a test hands every card the keys of Codex's card, which no other card has today, to see that this guard, and not the lack of keys, is what
/// leaves the file of every other agent alone (`starts_file_guard_tests`, b3012).
pub(super) fn file_control_of(find: &dyn Fn(VendorId, &str) -> Option<&'static SettingKey>, part: Part, id: &'static str, inputs: &Inputs) -> Option<Control> {
    if inputs.card != WRITES_FILE_OF {
        return None;
    }
    let key = find(inputs.card, id)?;
    let KeyKind::Pick(pick) = key.kind else { return None };
    let setting = fact(inputs.file, id);
    let held = setting.map_or(Held::Unset, |setting| setting.held);
    let mut choices = vec![own()];
    choices.extend(pick.words.iter().map(|word| Choice { value: Some(word.value.to_string()), shown: word.shown.to_string() }));
    let shown_of = |word: &str| -> String { pick.words.iter().chain(pick.named).find(|candidate| candidate.value == word).map_or_else(|| word.to_string(), |word: &Word| word.shown.to_string()) };
    let label = inputs.label.unwrap_or_default().to_string();
    if let Some(why) = inputs.unreadable {
        return Some(Control { part, writes: Writes::File(id), choices, lit: None, stands: tr!("Unknown").to_string(), source: Source::Unreadable(label, why.to_string()), editable: false, hint: None });
    }
    let (lit, stands, source) = match held {
        Held::Unset => (Some(0), String::new(), Source::OwnDefault),
        Held::Word(word) => match choices.iter().position(|choice| choice.value.as_deref() == Some(word)) {
            Some(at) => (Some(at), String::new(), Source::SavedInFile(label)),
            None => (None, shown_of(word), Source::SavedInFile(label)),
        },
        Held::Flag(_) | Held::Other => (None, setting.and_then(|setting| setting.shown.clone()).unwrap_or_default(), Source::SavedInFile(label)),
    };
    Some(Control { part, writes: Writes::File(id), choices, lit, stands, source, editable: inputs.can_write, hint: None })
}

/// The entries of a Model menu: the agent's own default, and the models that the agent listed, each by its name (by its value where it has none), cut whole.
fn model_choices(models: &[(String, String)]) -> Vec<Choice> {
    let mut choices = vec![own()];
    for (value, name) in models {
        let words = if name.trim().is_empty() { value } else { name };
        choices.push(Choice { value: Some(value.clone()), shown: cut(words) });
    }
    choices
}

/// The Model row: the models that the agent listed, and what its file says of the model where its card names the key.
fn model(inputs: &Inputs) -> Row {
    let said = inputs.table.and_then(|table| table.model.as_deref());
    let choices = model_choices(inputs.models);
    let hint = inputs.models.is_empty().then(|| tr!("Start a Thread of it to list its models").to_string());
    let control = table_control(inputs, Part::Model, StartWord::Model, said, choices, "model", hint);
    Row { part: Part::Model, controls: vec![control] }
}

/// The entries of an Effort menu whose word goes into the table: the agent's own default and the levels that the card names for the agent's effort.
fn level_choices(card: VendorId) -> Vec<Choice> {
    let levels = card.spec().terminal_picks.effort.as_ref().map_or(&[][..], |flag| flag.levels);
    let mut choices = vec![own()];
    choices.extend(levels.iter().map(|level| Choice { value: Some((*level).to_string()), shown: first_capital(level) }));
    choices
}

/// The Effort row: Codex's own key where its card has one that is written, else the levels that the card names for the agent's effort. None where the card names none and
/// the table says none.
fn effort(inputs: &Inputs) -> Option<Row> {
    if let Some(control) = file_control(Part::Effort, "effort", inputs) {
        return Some(Row { part: Part::Effort, controls: vec![control] });
    }
    let said = inputs.table.and_then(|table| table.effort.as_deref());
    let choices = level_choices(inputs.card);
    if choices.len() == 1 && said.is_none() {
        return None;
    }
    let control = table_control(inputs, Part::Effort, StartWord::Effort, said, choices, "effort", None);
    Some(Row { part: Part::Effort, controls: vec![control] })
}

/// The modes of the card that a start may be given: those that do not give the agent everything, in the card's order. Where the card's own page of settings names the modes
/// (`Ask`, `Accept edits`, `Plan`), those are the ones that are offered: the card keeps a row for a mode that only an older adapter has, and a start with a word that the
/// agent does not offer ends with a list.
fn offered_modes(card: VendorId) -> Vec<(&'static str, &'static str)> {
    let named: Vec<Word> = key_of(card, "mode").map(|key| key.kind.words()).unwrap_or_default();
    card.spec()
        .power
        .mode_power
        .iter()
        .filter(|row| row.level != Level::Full && (named.is_empty() || named.iter().any(|word| word.value == row.id)))
        .map(|row| (row.id, row.name))
        .collect()
}

/// Whether the agent of this card says its modes to a Thread (the modes a card names are the ones that an agent has said, and the card of dsh says that the adapter of today
/// says none: a word for one would end every start of it with a list that is empty).
fn says_modes(card: VendorId) -> bool {
    card != VendorId::Dsh
}

/// The modes that a card offers to a start, by `offered_modes`, none for an agent that says none (`says_modes`).
fn modes_of(card: VendorId) -> Vec<(&'static str, &'static str)> {
    if says_modes(card) { offered_modes(card) } else { Vec::new() }
}

/// The entries of a Mode menu whose word goes into the table: the agent's own default, and `modes`, each in the words that the card's own page of settings has for it. A mode that only
/// the agent's own screen takes (`PowerTable::terminal_only`: its Thread does not list it, so a Thread asked to begin in it ends at its start) stays in the menu and says so, which is
/// the one entry whose words are not the card's alone.
fn mode_choices(card: VendorId, modes: &[(&'static str, &'static str)]) -> Vec<Choice> {
    // The words that the card's own page of settings has for its modes (`Ask`, `Accept edits`) are the ones a person knows them by.
    let sheet_words: Vec<Word> = key_of(card, "mode").map(|key| key.kind.words()).unwrap_or_default();
    let mut choices = vec![own()];
    for (id, name) in modes {
        let shown = sheet_words.iter().find(|word| word.value == *id).map_or_else(|| first_capital(name), |word| word.shown.to_string());
        // A mode that the agent words as `Default` (Gemini CLI's `default`) would stand twice under one word, beside the entry for the agent's own default, which is that mode
        // wherever its file does not say another: one entry is kept, and a word of the table that names the mode still shows, lit, as the word it is.
        if choices.iter().any(|choice| choice.shown.eq_ignore_ascii_case(&shown)) {
            continue;
        }
        let shown = if card.spec().power.is_terminal_only(id) { tr_f!("{mode} (terminal only)", mode = shown) } else { shown };
        choices.push(Choice { value: Some((*id).to_string()), shown });
    }
    choices
}

/// The Mode row: Codex has two menus, its approval and its sandbox, which are keys of its file that the page writes; every other agent has one, the modes that its card names.
fn mode(inputs: &Inputs) -> Option<Row> {
    let both: Vec<Control> = [(Part::Approval, "approval"), (Part::Sandbox, "sandbox")].into_iter().filter_map(|(part, id)| file_control(part, id, inputs)).collect();
    if !both.is_empty() {
        return Some(Row { part: Part::Mode, controls: both });
    }
    let said = inputs.table.and_then(|table| table.mode.as_deref());
    let modes = modes_of(inputs.card);
    if modes.is_empty() && said.is_none() {
        return None;
    }
    let choices = mode_choices(inputs.card, &modes);
    let control = table_control(inputs, Part::Mode, StartWord::Mode, said, choices, "mode", None);
    Some(Row { part: Part::Mode, controls: vec![control] })
}

/// The rows of the page of an agent, in their order: Model, Effort, Mode. An agent whose card has none of them has no row, and omp has none at all.
pub fn rows(inputs: &Inputs) -> Vec<Row> {
    if inputs.card == VendorId::Omp {
        return Vec::new();
    }
    std::iter::once(model(inputs)).chain(effort(inputs)).chain(mode(inputs)).collect()
}

/// One menu of the form of a profile (`Profiles`, Settings, Agents): the entries that the row of the same part has on the page of the agent, and the entry that stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileMenu {
    pub part: Part,
    /// The entries: the first is always the agent's own default.
    pub choices: Vec<Choice>,
    /// The entry that is lit.
    pub lit: usize,
}

/// The menus of the form of a profile (b2925, design69 item 10, `d69_place = B`): the rows Model, Effort and Mode of the page of the agent `card`, one menu for each, with the entries
/// that the page offers: the models that the agent listed (`models`), the levels of effort of its card (Codex's, the words of the key of its own file that its page writes) and the modes
/// of its card that do not give the agent everything. A profile writes no file of the agent, so the Mode of Codex, which is two keys of its file on its page, is ONE menu here, the modes
/// of its card as every other agent has them, which is a word of a profile as it always was. None where the page has no row: omp has none, and an agent whose card names no level has no
/// Effort. Before an agent is chosen (`card` is none) the three menus have only the agent's own default.
///
/// `said` is what the form holds for the model, the effort and the mode, as they are written in a profile: the entry of the word is the one that is lit, and a word that the agent does
/// not offer stays in its menu, lit, as on the page, so that it can be seen and taken out (a script may type one).
pub fn profile_menus(card: Option<VendorId>, models: &[(String, String)], said: [Option<&str>; 3]) -> Vec<ProfileMenu> {
    let [model_said, effort_said, mode_said] = said;
    let menu = |part: Part, mut choices: Vec<Choice>, said: Option<&str>| {
        if let Some(said) = said.filter(|said| position_of(&choices, said).is_none()) {
            choices.push(Choice { value: Some(said.to_string()), shown: cut(said) });
        }
        let lit = said.and_then(|said| position_of(&choices, said)).unwrap_or(0);
        ProfileMenu { part, choices, lit }
    };
    let Some(card) = card else {
        return [(Part::Model, model_said), (Part::Effort, effort_said), (Part::Mode, mode_said)].into_iter().map(|(part, said)| menu(part, vec![own()], said)).collect();
    };
    if card == VendorId::Omp {
        return Vec::new();
    }
    let mut menus = vec![menu(Part::Model, model_choices(models), model_said)];
    // Codex's Effort on its page is the key of its own file; its words are the same menu's.
    let page = Inputs { card, file: &[], label: None, can_write: false, unreadable: None, table: None, models: &[] };
    let levels = file_control(Part::Effort, "effort", &page).map_or_else(|| level_choices(card), |control| control.choices);
    if levels.len() > 1 || effort_said.is_some() {
        menus.push(menu(Part::Effort, levels, effort_said));
    }
    let modes = modes_of(card);
    if !modes.is_empty() || mode_said.is_some() {
        menus.push(menu(Part::Mode, mode_choices(card, &modes), mode_said));
    }
    menus
}

/// The words under the rows. Where a row writes in the agent's own file and another gives its word to the start, the one sentence says the second and what it means for a Thread
/// that runs. None otherwise: where no row writes a file the rows say it themselves (where each value is kept), and a sentence that says what is not done is no help.
pub fn note(card: VendorId, rows: &[Row]) -> Option<String> {
    let title = card.spec().display_name;
    let writes_file = rows.iter().flat_map(|row| &row.controls).any(|control| matches!(control.writes, Writes::File(_)));
    let gives = rows.iter().flat_map(|row| &row.controls).any(|control| matches!(control.writes, Writes::Table(_)));
    match (writes_file, gives) {
        (true, true) => Some(tr_f!("A model you pick is given to {agent} when a Thread starts, not saved in its file. A Thread that runs keeps what it began with.", agent = title)),
        _ => None,
    }
}
