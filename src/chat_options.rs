//! What the chat composer footer shows of an agent's session settings, and the pure
//! rules that reconcile ACP `configOptions` with legacy `modes` and `models`.

use crate::chat;

mod efforts;
pub use efforts::ModelRange;
mod chip_name;
pub use chip_name::chip_name;
pub(crate) mod providers;
// Read where the window cuts the name on a chip (`chat_ui::view_hunks`) and by the tests of that rule: a build with no window has no chip to cut and leaves it unused.
#[allow(unused_imports)]
mod catalog;
pub use chip_name::cut_in_middle;

/// Maximum character count on a footer setting chip before truncation with an ellipsis. It is the room of a chip where no row says how much there is (the lists, the rail's
/// line); the model's chip in the card's row takes the room that its row has (`CHIP_ROOM`).
pub const CHIP_WORDS: usize = 22;

/// The most letters that the name in the model's chip is made of where its row has room: a name that is longer than this (no row holds one) is cut to this many letters, with an ellipsis in
/// its middle, between whole clusters. Where the row has less, the layout of the bar cuts the name at the room that is left (`chat_ui::slots`), so the count is no more the cut of a name that a row could hold.
pub const CHIP_ROOM: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Footer {
    pub model: Option<ModelControl>,
    pub mode: Option<ModeControl>,
    pub others: Vec<OtherControl>,
}

impl Footer {
    /// Takes what the agent says that it recommends (`ChatLog::recommended`) into the model's control: the pairs that name its own setting and one of its own values are kept as
    /// `ModelControl::recommended` (the track of the levels puts its `Recommended` stop there, `Stops::of`), and the recommended model row says so in its tip, after the agent's own
    /// words where it has some. A pair that names no setting or no value of this control is let go of: nothing is made up for it. The footer is what it was where there are none.
    pub fn recommend(&mut self, values: &[(String, String)]) {
        let Some(model) = self.model.as_mut() else { return };
        let mine: Vec<(String, String)> = values
            .iter()
            .filter(|(id, value)| {
                (*id == model.id && model.rows.iter().any(|row| row.value == *value)) || (model.levels_id.as_deref() == Some(id.as_str()) && model.levels.iter().any(|level| level.value == *value))
            })
            .cloned()
            .collect();
        for (id, value) in &mine {
            if *id != model.id {
                continue;
            }
            if let Some(row) = model.rows.iter_mut().find(|row| row.value == *value) {
                row.tip = Some(match row.tip.take() {
                    Some(tip) => tr_f!("Recommended \u{b7} {tip}", tip = tip),
                    None => tr!("Recommended").to_string(),
                });
            }
        }
        model.recommended = mine;
    }
}

/// How an option besides the model, the mode and the thinking level is chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OtherKind {
    /// A plain on/off (a boolean option, or a select of an On and an Off): one row with a switch, in the option's own words. A click on the
    /// row sends the other of the two values.
    Switch { on: bool, on_value: String, off_value: String },
    /// One value among several, each a row of the menu.
    Values,
}

/// A value of an option that is chosen among values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueRow {
    pub value: String,
    pub title: String,
    /// The agent's own words for this value, only where they are its own: not the option's note, not the value's name, and not the words of
    /// another row (see `notes_of`).
    pub note: Option<String>,
    pub current: bool,
}

/// An option of the agent that is neither its model, its mode nor how much it thinks: Codex's Fast mode and Collaboration mode, a sandbox,
/// how it asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherControl {
    pub id: String,
    /// What the agent calls it.
    pub name: String,
    pub kind: OtherKind,
    /// What the option is for, in the agent's words: its menu says it once, at its head.
    pub note: Option<String>,
    /// The values to choose among; none for a switch, which is one row.
    pub rows: Vec<ValueRow>,
    /// What the bar says of it, in short words: none while the option is at its usual value (an off switch, a `Default`), when the bar says
    /// nothing of it and the list behind the three dots has it all the same. The bar tells what differs from the usual, not everything.
    pub chip: Option<String>,
    /// The chip is of an option that is on: it wears the small marker that says so.
    pub marked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelControl {
    pub id: String,
    pub chip: String,
    pub level: Option<String>,
    pub mark: String,
    pub searchable: bool,
    pub rows: Vec<ModelRow>,
    pub levels_id: Option<String>,
    pub levels_title: String,
    pub levels: Vec<LevelRow>,
    pub levels_note: Option<String>,
    /// Fast mode, for an agent that has one (`is_fast_mode`): the switch that the menu of this chip has under how much the model thinks, and
    /// that is no longer a row of the list behind the three dots (`Footer::in_model_menu`). It is among `Footer::others` as well: the
    /// command `/fast` and the chip that the bar keeps while it is on read it there.
    pub fast: Option<OtherControl>,
    /// How big a window of what was said the model reads, for an agent that has a choice of it: the first row of the model's menu. None
    /// where the agent has no such choice (no agent of `fixtures` has one).
    pub context: Option<ContextControl>,
    /// A level of effort that the agent's own settings force (`footer_in`, `vendors::forced_effort`): the levels are then no choice, and `levels`, `levels_id` and `levels_note` are
    /// empty, so the menu has no row of Effort and no slider; the chip says the level in force (`level`, `Max`) and the menu says where it is set in one quiet line. None everywhere else.
    pub forced: Option<ForcedLevel>,
    /// The words of ONE quiet line under the block of the levels (or under the line of a forced level) where the agent's own report says that its last turn ran at another level than the one
    /// that was set (`footer_ran`, `build203_claude_level_in_force`): `Claude ran max`. The chip says that level then (`level`). None where the turn ran at the level that was set, where no
    /// report has come (no hook of the agent's in the person's file, a first turn, a pick made since the report), and for an agent whose hook says nothing of it. Where nothing was set
    /// (the pick is `default`, no force can be read) it is any level that the agent reports.
    pub ran: Option<String>,
    /// The values that the agent itself recommends for the model and for how much it thinks, `(setting id, value)` (`Footer::recommend`, AIR `recommendedValue`): each is a value of
    /// the rows or the levels of this control. Empty where the agent says none, which is every agent but Claude Code and Codex, and then `Recommended` is where the agent's card puts it.
    pub recommended: Vec<(String, String)>,
    /// What each model of the agent says of its own levels of effort before it is picked (`Footer::efforts`, AIR `reasoningEfforts`): the menu says each as a quiet range after the model's name.
    /// Only the models that say any are here; empty for every agent whose bridge says none, which is every agent but Claude Code and Codex.
    pub efforts: Vec<ModelRange>,
}

impl ModelControl {
    /// The name of the model in use as the agent words it, whole: the title of the row that is lit, or the chip where no row is (an agent with no list, or a model that is none of the
    /// rows) or where the row has no words.
    pub fn name_in_use(&self) -> &str {
        self.rows.iter().find(|row| row.current).map(|row| row.title.as_str()).filter(|title| !title.trim().is_empty()).unwrap_or(self.chip.as_str())
    }

    /// What the chip says of the name where its row has room for more than `chip` does (`CHIP_ROOM`, the same rule for a qualifier in brackets as `chip` has): none where that is
    /// no more than the chip says, which is every name of `CHIP_WORDS` letters or less.
    pub fn chip_with_room(&self) -> Option<String> {
        let words = chip_name(self.name_in_use(), &self.names(), CHIP_ROOM);
        (words.chars().count() > self.chip.chars().count()).then_some(words)
    }

    /// The names of the agent's models as its list has them: what the chip tells the model in use from (`chip_name`).
    pub fn names(&self) -> Vec<&str> {
        self.rows.iter().map(|row| row.title.as_str()).collect()
    }
}

/// What the Thread says of a level that the agent's own settings force (`ModelControl::forced`), where it would have offered levels (`build176_switch_keeps_the_picks`, s3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForcedLevel {
    /// The level in the agent's own name for it, as its list has it (`Max`).
    pub name: String,
    /// Where it is set, in the words of the line under the name (`Set in your Claude settings`, or `Set in your environment`: never the name of the variable).
    pub words: String,
    /// The id of the agent's option that the level is of: a pick of it is not sent (`ChatView::change`), for the agent would take no notice.
    pub id: String,
}

/// The choice of the size of the window (`ModelControl::context`), from one of two things that an agent says: an option of its own for it
/// (`context`, `context_window` ...), whose id is `id` and whose values are the rows, or a model that it lists twice, with its usual window
/// and with the long one (`sonnet` and `sonnet[1m]`), where `id` is the model's own option and the values of the rows are the two ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextControl {
    pub id: String,
    pub rows: Vec<LevelRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelRow {
    pub value: String,
    pub title: String,
    pub tip: Option<String>,
    pub thinks: bool,
    pub group: String,
    pub current: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelRow {
    pub value: String,
    pub label: String,
    pub tip: Option<String>,
    pub current: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeControl {
    pub id: String,
    /// The agent's name for the mode that is on: what a line that tells where things stand says (`/mode`).
    pub chip: String,
    /// What the chip in the bar says (`mode_bar_words`): the same, except for a mode that is only called `Default`.
    pub bar: String,
    pub rows: Vec<ModeRow>,
    /// What the agent calls the setting (`Mode`, `Approval Preset`): the name of its row in the menu of the model.
    pub name: String,
    /// The mode that is on is the one the agent begins in (`is_usual_mode`, or the mode that its card says a start that names none begins in,
    /// `begins_in`), so the bar at rest says nothing of it and the menu of the model has it (`build16_form_calm`: the bar tells what differs
    /// from the usual, not everything).
    pub usual: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeRow {
    pub value: String,
    pub title: String,
    pub note: String,
    pub current: bool,
}

/// A value that is cut where it is long, with an ellipsis, for a chip: between whole clusters, never inside a family of emoji or a letter
/// with its accents (`graphemes::head`).
pub fn short(value: &str, most: usize) -> String {
    if value.chars().count() > most {
        let mut cut = crate::graphemes::head(value, most.saturating_sub(1)).to_string();
        cut.push('\u{2026}');
        cut
    } else {
        value.to_string()
    }
}

/// The label on the model chip of a model that has no others to be told from (`chip_name` says what it keeps of the name): the provider in brackets or before a slash and, where the name is longer than
/// a short chip says, any qualifier in brackets (the menu shows the full name on its row), then cut to `room` letters in its middle, between whole clusters and with an ellipsis, so that it fits the row that has
/// that room: `CHIP_WORDS` for the short chip, `CHIP_ROOM` where the row has room for the name.
pub fn model_chip_label(name: &str, room: usize) -> String {
    chip_name(name, &[], room)
}

/// Whether the name of a model or of its provider is one that has a logo: what the card of an agent or the table of the other programs says (`vendors::logos`), as the marks of
/// the window read it.
fn has_known_logo(kind: &str) -> bool {
    crate::vendors::logos::known(kind).is_some()
}

fn strip_level_prefix(text: &str) -> &str {
    let trimmed = text.trim();
    for prefix in ["thinking:", "effort:"] {
        // `get` is none where the prefix's length is inside a letter, as it is in a name of letters of two bytes.
        if trimmed.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix)) {
            return trimmed[prefix.len()..].trim();
        }
    }
    trimmed
}

fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

fn chip_level_of(effort: &chat::Setting) -> Option<String> {
    let val = effort.current.trim();
    let clean = strip_level_prefix(effort.current_name());
    if matches!(val.to_ascii_lowercase().as_str(), "" | "default" | "auto" | "provider default")
        || matches!(clean.to_ascii_lowercase().as_str(), "" | "default" | "auto" | "provider default")
    {
        return None;
    }
    if matches!(val.to_ascii_lowercase().as_str(), "off" | "false")
        || matches!(clean.to_ascii_lowercase().as_str(), "off" | "false")
    {
        return Some("Thinking off".to_string());
    }
    let is_boolean = effort.choices.len() == 2
        && effort
            .choices
            .iter()
            .all(|c| matches!(c.value.to_ascii_lowercase().as_str(), "true" | "false"));
    if is_boolean && (val.eq_ignore_ascii_case("true") || clean.eq_ignore_ascii_case("on")) {
        return Some("Thinking on".to_string());
    }
    if !clean.contains(char::is_whitespace) {
        Some(clean.to_ascii_lowercase())
    } else {
        Some(clean.to_string())
    }
}

/// The agent's own word for the level that it begins in, from its own list: the first level that is the usual one (`Default`, `Provider default`, `Default (recommended)`), and `Default`
/// where its list has none.
fn default_level_word(levels: &[LevelRow]) -> String {
    levels.iter().map(|level| level.label.as_str()).find(|word| !word.trim().is_empty() && is_usual(word)).map_or_else(|| tr!("Default").to_string(), str::to_string)
}

/// The agent's own word for the model that it begins with, from its own list of models, and `Default` where its list has none.
fn default_model_word(rows: &[ModelRow]) -> String {
    rows.iter().map(|row| row.title.as_str()).find(|word| !word.trim().is_empty() && is_usual(word)).map_or_else(|| tr!("Default").to_string(), str::to_string)
}

/// What the chip says after the name of the model of how much it thinks (`chip_level_of`), against the levels that the agent lists: a level in use that is none of them (the word of
/// another model's levels, an id that the agent never named) is no level that anyone can name, no stop of the track is lit for it, and the chip says the agent's word for its default
/// level and not the word that nobody named. The words of a switch (`Thinking off`, `Thinking on`) are kept: they are what it is, listed or not.
fn chip_level_in(effort: &chat::Setting, levels: &[LevelRow]) -> Option<String> {
    let word = chip_level_of(effort)?;
    let unlisted = !levels.is_empty() && !levels.iter().any(|level| level.current);
    if unlisted && !word.starts_with("Thinking ") { Some(default_level_word(levels)) } else { Some(word) }
}

fn model_thinks(choice: &chat::Choose, is_current: bool, has_multi_levels: bool) -> bool {
    if is_current && has_multi_levels {
        return true;
    }
    let lower = format!("{} {}", choice.name.to_ascii_lowercase(), choice.value.to_ascii_lowercase());
    ["thinking", "reasoner", "r1", "o1", "o3", "o4", "qwq"]
        .iter()
        .any(|kw| lower.contains(kw))
}

/// What a chip says of an option that has no chip of its own (the model and the mode have theirs, and how much it thinks is in the chip of
/// the model): what it is, then its value.
pub fn chip_label(setting: &chat::Setting) -> String {
    format!("{}: {}", setting.name, short(setting.current_name(), CHIP_WORDS))
}

/// Whether these words are the agent's own way of saying "nothing chosen": the value an option has before anyone has touched it.
pub(crate) fn is_usual(words: &str) -> bool {
    let lower = words.trim().to_lowercase();
    lower.is_empty() || lower == "default" || lower == "provider default" || lower.starts_with("default (")
}

/// What the agents of the fixtures call the plain way they work when nothing was chosen, besides `Default` itself: Cursor Agent, pi and dsh
/// begin in `agent`, OpenCode in `build`, and Codex's newest presets have `agent` as the one that is on (`Auto review`). It is a list of
/// words and not of agents, so that an agent that is not known says what it says: a mode that is not here is NOT the usual, and the bar keeps
/// its chip (the way that errs towards showing).
const ORDINARY_MODES: [&str; 3] = ["default", "agent", "build"];

/// Whether the mode that is on is the one that the agent begins in: its own `Default` (`is_usual`, which also takes `Provider default` and
/// `Default (recommended)`), or one of the words that the agents have for the plain way they work (`ORDINARY_MODES`), by its value or its
/// name. Plan, Ask, Accept Edits, Read Only, Bypass Permissions, Full Access are not: they are what a person chose, and must be seen.
pub(crate) fn is_usual_mode(setting: &chat::Setting) -> bool {
    let plain = |words: &str| is_usual(words) || ORDINARY_MODES.contains(&words.trim().to_lowercase().as_str());
    plain(&setting.current) || plain(setting.current_name())
}

/// Whether the mode that is on is the one that this agent's card says a session begins in when nobody names a mode (`PowerTable::bare`: Claude Code's
/// `auto` since the adapter 0.101.0 and Claude Code 2.1.283, where it began in `Default` before). It is the agent's own start, so the bar does not tell
/// it as it does not tell `Default`; a mode that a person picks is another id and is told, and the one they pick back is this one, so the chip comes
/// and goes with it (build224). A Thread that the adapter began in `default` (the model has no Auto, or the person's settings turn it off) is `Default`,
/// which `is_usual_mode` takes already. It reads the CARD and not what the Thread said first, so a Thread that began in another mode (a profile's
/// `--mode acceptEdits`, a session that was left in `bypassPermissions` and is resumed) keeps its chip: a mode that was chosen is seen.
fn begins_in(who: &str, setting: &chat::Setting) -> bool {
    crate::vendors::by_name(who).and_then(|vendor| vendor.spec().power.bare).is_some_and(|bare| setting.current == bare.mode)
}

/// Which of two values is on and which is off, where an option is a plain on/off: two values that say it by their value or their name
/// (`true`/`false`, `on`/`off`, `enabled`/`disabled`). Returns `(on, off)`.
fn switch_of(setting: &chat::Setting) -> Option<(&str, &str)> {
    let [first, second] = setting.choices.as_slice() else { return None };
    let says = |choice: &chat::Choose| -> Option<bool> {
        let words = [choice.value.trim().to_lowercase(), choice.name.trim().to_lowercase()];
        let any = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
        if any(&["true", "on", "enabled", "yes"]) {
            Some(true)
        } else if any(&["false", "off", "disabled", "no"]) {
            Some(false)
        } else {
            None
        }
    };
    match (says(first)?, says(second)?) {
        (true, false) => Some((&first.value, &second.value)),
        (false, true) => Some((&second.value, &first.value)),
        _ => None,
    }
}

/// Whether an id or a name says Fast mode: `fast` or `fast mode` in any case, with a dash, an underscore or a space between the words.
/// `chat_offer::fast_switch` asks the same of the options for the command `/fast` (that module is not built without a window, so a test
/// of the window keeps the two together).
pub fn is_fast_mode(words: &str) -> bool {
    matches!(words.trim().to_lowercase().replace(['-', ' '], "_").as_str(), "fast" | "fast_mode")
}

impl Footer {
    /// Whether the menu of the model has this option as a row of its own, so that the list behind the three dots does not: Fast mode, where
    /// the agent has a chip of the model to hold it (an agent that has no model and no name has no such chip, and the list keeps the row).
    pub fn in_model_menu(&self, other: &OtherControl) -> bool {
        self.model.as_ref().and_then(|model| model.fast.as_ref()).is_some_and(|fast| fast.id == other.id)
    }
}

/// What a switch that is on says in the bar: the option's name without a closing "mode" (`Fast mode` is `Fast`), which its marker says.
fn switch_words(name: &str) -> String {
    let name = name.trim();
    let own = name
        .len()
        .checked_sub(" mode".len())
        .filter(|&cut| cut > 0 && name.is_char_boundary(cut) && name[cut..].eq_ignore_ascii_case(" mode"))
        .map_or(name, |cut| name[..cut].trim_end());
    short(own, CHIP_WORDS)
}

/// What the notes of an option's values say, said once: the head (the option's own note, which its menu has under its name) and, for each
/// value, its note where that is its own. A value keeps a note only if it has words, they are not the head's, not the value's own name or
/// id, and no other row has the same: an agent that puts one sentence on every value and none on the option has said what the option is,
/// and the sentence becomes the head.
pub fn notes_of(option_note: &str, choices: &[chat::Choose]) -> (Option<String>, Vec<Option<String>>) {
    let clean = |text: &str| Some(text.trim()).filter(|text| !text.is_empty()).map(str::to_string);
    let mut head = clean(option_note);
    let notes: Vec<Option<String>> = choices
        .iter()
        .map(|choice| clean(&choice.note).filter(|note| note != choice.name.trim() && note != choice.value.trim()))
        .collect();
    let times = |note: &String| notes.iter().flatten().filter(|other| *other == note).count();
    if head.is_none() {
        head = notes.iter().flatten().find(|note| times(note) > 1).cloned();
    }
    let kept = notes.iter().map(|note| note.clone().filter(|note| head.as_ref() != Some(note) && times(note) == 1)).collect();
    (head, kept)
}

/// The control of one option of the footer that is neither the model, the mode nor how much it thinks.
fn other_of(setting: &chat::Setting) -> OtherControl {
    let name = if setting.name.trim().is_empty() { setting.id.clone() } else { setting.name.trim().to_string() };
    if let Some((on_value, off_value)) = switch_of(setting) {
        let on = setting.current == on_value;
        // A switch is one row, the option's words and, under them, what the option is for. An agent that says it only on the value that is on
        // has said what the option is.
        let note = Some(setting.note.trim())
            .filter(|note| !note.is_empty())
            .or_else(|| setting.choices.iter().find(|choice| choice.value == on_value).map(|choice| choice.note.trim()).filter(|note| !note.is_empty()))
            .map(str::to_string);
        return OtherControl {
            id: setting.id.clone(),
            chip: on.then(|| switch_words(&name)),
            marked: on,
            kind: OtherKind::Switch { on, on_value: on_value.to_string(), off_value: off_value.to_string() },
            note,
            rows: Vec::new(),
            name,
        };
    }
    let (note, notes) = notes_of(&setting.note, &setting.choices);
    let rows = setting
        .choices
        .iter()
        .zip(notes)
        .map(|(choice, note)| ValueRow { value: choice.value.clone(), title: choice.name.clone(), note, current: choice.value == setting.current })
        .collect();
    let usual = is_usual(&setting.current) || is_usual(setting.current_name());
    OtherControl {
        id: setting.id.clone(),
        chip: (!usual).then(|| chip_label(setting)),
        marked: false,
        kind: OtherKind::Values,
        note,
        rows,
        name,
    }
}

/// What the chip of the mode says in the bar: the agent's own name for the mode that is on (`Accept Edits`, `Plan Mode`, `Read Only`,
/// `Ask`), and where that name is only `Default` (it says nothing of what the mode is, and in Claude Code it stands beside the model's own
/// `Default (recommended)`), the agent's own name for the setting (`Mode`, `Approval Preset`): the chip then says what it is, and its
/// menu says which mode is on. The one rule of every agent that has modes.
pub fn mode_bar_words(setting: &chat::Setting) -> String {
    let (mode, name) = (setting.current_name(), setting.name.trim());
    let words = if is_usual(mode) && !name.is_empty() && !is_usual(name) { name } else { mode };
    short(words, CHIP_WORDS)
}

/// A model that Cursor Agent lists twice, once with thinking off and once with it on (`claude-4.5-sonnet` and `claude-4.5-sonnet-thinking`):
/// the places of the two ids in the list of its model option.
#[derive(Clone, Copy)]
struct Twins {
    off: usize,
    on: usize,
}

impl Twins {
    /// Whether the model option is on one of the two ids.
    fn in_use(&self, model: &chat::Setting) -> bool {
        model.choices[self.off].value == model.current || model.choices[self.on].value == model.current
    }
}

/// The models that Cursor Agent lists twice. Nothing for another agent, and nothing where the agent has an option of its own for how much it
/// thinks (`thought_level`): it has said how, and is read as it says. An id that has thinking on and whose model with it off is not in the
/// list stays a model like the others, and so does a model that has no twin in it.
fn twins_in(who: &str, model: &chat::Setting, has_own_levels: bool) -> Vec<Twins> {
    let cursor = crate::vendors::acp_vendor(&[], who, false).is_some_and(|spec| spec.id == crate::vendors::VendorId::Cursor);
    if has_own_levels || !cursor {
        return Vec::new();
    }
    model
        .choices
        .iter()
        .enumerate()
        .filter_map(|(off, choice)| {
            let twin = crate::vendors::cursor::thinking_twin(&choice.value)?;
            let on = model.choices.iter().position(|other| other.value == twin)?;
            Some(Twins { off, on })
        })
        .collect()
}

/// Whether an option is the agent's own choice of the size of the window: it says `context` (alone, or with `window`, `size`, `length`) in
/// its id, its name or its category, and has values to choose among that are not a plain on/off.
fn is_context_option(setting: &chat::Setting) -> bool {
    let says = |words: &str| {
        words
            .to_lowercase()
            .split(|ch: char| !ch.is_alphanumeric())
            .any(|word| matches!(word, "context" | "contextwindow" | "contextsize" | "contextlength"))
    };
    setting.choices.len() > 1 && switch_of(setting).is_none() && [&setting.id, &setting.name, &setting.category].into_iter().any(|words| says(words))
}

/// The marker that an id of a model carries for the long window, as Claude Code writes it (`sonnet[1m]`).
const LONG_WINDOW: &str = "[1m]";

#[cfg(test)]
thread_local! {
    /// How many times `without_long_window` was asked on this thread: the test that pins that an id is read for the marker once counts it.
    static LONG_WINDOW_LOOKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The id without the marker of the long window: none for an id that does not end with it (in any case).
fn without_long_window(id: &str) -> Option<&str> {
    #[cfg(test)]
    LONG_WINDOW_LOOKS.with(|looks| looks.set(looks.get() + 1));
    let cut = id.len().checked_sub(LONG_WINDOW.len())?;
    (id.is_char_boundary(cut) && id[cut..].eq_ignore_ascii_case(LONG_WINDOW)).then(|| &id[..cut])
}

/// A model that the agent lists twice, with its usual window and with the long one (`sonnet` and `sonnet[1m]`): the places of the two ids
/// in the list of its model option. The two are one model with a choice of the window.
#[derive(Clone, Copy)]
struct Windows {
    usual: usize,
    long: usize,
}

impl Windows {
    /// Whether the model option is on one of the two ids.
    fn in_use(&self, model: &chat::Setting) -> bool {
        model.choices[self.usual].value == model.current || model.choices[self.long].value == model.current
    }
}

/// The models that the agent lists twice, with the usual window and with the long one. An id that ends with the marker and whose model with
/// the usual window is not in the list stays a model like the others.
fn windows_in(model: &chat::Setting) -> Vec<Windows> {
    model
        .choices
        .iter()
        .enumerate()
        .filter_map(|(long, choice)| {
            // Read once for the choice, and not again for each choice that it is compared with: a build that is not optimised made the call inside the comparison every time.
            let usual_id = without_long_window(&choice.value)?;
            let usual = model.choices.iter().position(|other| other.value == usual_id)?;
            Some(Windows { usual, long })
        })
        .collect()
}

/// The choice of the window that the agent says it has: its own option for it where it has one, and else the model that is in use where the
/// agent lists that model with the long window as well. The usual window has no size of its own in what the agent says, so it is called
/// `Standard`; the long one is named by the marker of its id (`1M`).
fn context_of(settings: &[chat::Setting], own: Option<usize>, model: Option<&chat::Setting>, window: Option<Windows>) -> Option<ContextControl> {
    if let Some(setting) = own.map(|at| &settings[at]) {
        let rows = setting
            .choices
            .iter()
            .map(|choice| LevelRow {
                value: choice.value.clone(),
                label: Some(choice.name.trim()).filter(|name| !name.is_empty()).unwrap_or(&choice.value).to_string(),
                tip: (!choice.note.is_empty()).then(|| choice.note.clone()),
                current: choice.value == setting.current,
            })
            .collect();
        return Some(ContextControl { id: setting.id.clone(), rows });
    }
    let (model, window) = (model?, window?);
    let row = |place: usize, label: &str| {
        let choice = &model.choices[place];
        LevelRow { value: choice.value.clone(), label: label.to_string(), tip: None, current: choice.value == model.current }
    };
    let long = LONG_WINDOW[1..LONG_WINDOW.len() - 1].to_uppercase();
    Some(ContextControl { id: model.id.clone(), rows: vec![row(window.usual, "Standard"), row(window.long, &long)] })
}

/// Builds the pure model of the composer footer controls from the agent's name (`who`) and session `settings`.
pub fn footer(who: &str, settings: &[chat::Setting]) -> Footer {
    let at_of = |cat: &str| settings.iter().position(|s| s.category == cat || s.id == cat);
    let (mode_at, model_at, effort_at) = (at_of("mode"), at_of("model"), at_of("thought_level"));
    // The agent's own option for the size of the window, if it has one: it is a row of the menu of the model and not a chip of the bar.
    let context_at = settings.iter().enumerate().position(|(at, s)| Some(at) != mode_at && Some(at) != model_at && Some(at) != effort_at && is_context_option(s));

    let effort_setting = effort_at.map(|at| &settings[at]);
    let has_multi_levels = effort_setting.is_some_and(|e| e.choices.len() > 2);

    // Cursor Agent, where it lists thinking as a model of its own, has ONE row for the two ids, and how much the model thinks is a control
    // with an Off and an On whose values are the two ids. Nothing is made up: the agent is asked for the model, as for any other row, and the
    // id that the Thread runs on says which of the two is on (so a Thread that is gone back to shows the level that it was on).
    let twins = model_at.map_or_else(Vec::new, |at| twins_in(who, &settings[at], effort_at.is_some()));
    let pair = model_at.and_then(|at| twins.iter().find(|twins| twins.in_use(&settings[at])).map(|twins| (*twins, at)));
    // A model that the agent lists with a long window as well is ONE row, and the window is the first row of its menu (an option of the
    // agent's own for it says it better, and then there is no pairing).
    let windows = if context_at.is_none() { model_at.map_or_else(Vec::new, |at| windows_in(&settings[at])) } else { Vec::new() };
    let window = model_at.and_then(|at| windows.iter().find(|windows| windows.in_use(&settings[at])).copied());

    let (level, levels_id, levels_title, levels, levels_note) = match (effort_setting, pair) {
        (None, Some((pair, at))) => {
            let model = &settings[at];
            let row = |place: usize, label: &str| {
                let choice = &model.choices[place];
                LevelRow { value: choice.value.clone(), label: label.to_string(), tip: None, current: choice.value == model.current }
            };
            let thinking = model.choices[pair.on].value == model.current;
            let level = if thinking { "Thinking on" } else { "Thinking off" };
            (Some(level.to_string()), Some(model.id.clone()), "Thinking".to_string(), vec![row(pair.off, "Off"), row(pair.on, "On")], None)
        }
        (Some(effort), _) => {
            // A level that the agent gives no name (a blank one, or one that is only the lead that is taken off) is no stop of the track and no row of the list: a person reads a level by its
            // word, and a stop or a row without one says nothing. It is left out as the card leaves out what it has no word for.
            let levels: Vec<LevelRow> = effort
                .choices
                .iter()
                .map(|choice| LevelRow {
                    value: choice.value.clone(),
                    label: capitalize_first(strip_level_prefix(&choice.name)),
                    tip: (!choice.note.is_empty()).then(|| choice.note.clone()),
                    current: choice.value == effort.current,
                })
                .filter(|level| !level.label.trim().is_empty())
                .collect();
            // The Thread's name is what the agent said it is (`omp 18.13.3`) or the line's `--name`, so it is looked up as a NAME (`by_name`):
            // `by_key` takes the whole of it as a key and found no card for a name with a version, and omp's note never showed (fix137 i5).
            let levels_note = crate::vendors::by_name(who)
                .map(crate::vendors::VendorId::spec)
                .and_then(|v| v.acp_quirks.effort_levels_note(levels.len()))
                .map(str::to_string);
            let title = if effort.name.trim().is_empty() {
                "Thinking".to_string()
            } else {
                effort.name.clone()
            };
            (chip_level_in(effort, &levels), Some(effort.id.clone()), title, levels, levels_note)
        }
        (None, None) => (None, None, "Thinking".to_string(), Vec::new(), None),
    };

    let others: Vec<OtherControl> = settings
        .iter()
        .enumerate()
        .filter(|(at, s)| {
            Some(*at) != mode_at
                && Some(*at) != model_at
                && Some(*at) != effort_at
                && Some(*at) != context_at
                && !matches!(s.category.as_str(), "mode" | "model" | "thought_level")
                && !matches!(s.id.as_str(), "mode" | "model" | "thought_level")
        })
        .map(|(_, s)| other_of(s))
        .collect();
    // Fast mode is chosen in the menu of the model, under how much the model thinks: the first plain on/off that says it is Fast mode, the
    // one that the command `/fast` takes (`chat_offer::fast_switch`).
    let fast = others
        .iter()
        .find(|other| matches!(other.kind, OtherKind::Switch { .. }) && (is_fast_mode(&other.id) || is_fast_mode(&other.name)))
        .cloned();

    let model = if let Some(at) = model_at {
        let setting = &settings[at];
        // The chip and the mark of a model that is listed twice are the model's own, with thinking on or off: the two ids are one model.
        let (name, value) = match (pair, window) {
            (Some((pair, _)), _) => (setting.choices[pair.off].name.as_str(), setting.choices[pair.off].value.as_str()),
            (None, Some(window)) => (setting.choices[window.usual].name.as_str(), setting.choices[window.usual].value.as_str()),
            (None, None) => (setting.current_name(), setting.current.as_str()),
        };
        let mark = [name, value].into_iter().find(|words| has_known_logo(words)).unwrap_or(who).to_string();
        let rows: Vec<ModelRow> = setting
            .choices
            .iter()
            .enumerate()
            .filter(|(at, _)| !twins.iter().any(|twins| twins.on == *at) && !windows.iter().any(|windows| windows.long == *at))
            .map(|(at, choice)| {
                // The row of a model that is listed twice is lit for either id and says the id in use, so that a press on the row that is lit
                // asks the agent for nothing it does not have already (and not for thinking off); where it is not lit, a press asks for the
                // model with thinking off, as a press on any model does. The agent has a thinking id for it, so it is one that thinks.
                let twin = twins.iter().find(|twins| twins.off == at).map(|twins| &setting.choices[twins.on]);
                let long = windows.iter().find(|windows| windows.usual == at).map(|windows| &setting.choices[windows.long]);
                let is_current =
                    choice.value == setting.current || twin.is_some_and(|twin| twin.value == setting.current) || long.is_some_and(|long| long.value == setting.current);
                let tip = (!choice.note.is_empty() && choice.note != choice.name && choice.note != choice.value)
                    .then(|| choice.note.clone());
                ModelRow {
                    value: if is_current { setting.current.clone() } else { choice.value.clone() },
                    title: choice.name.clone(),
                    tip,
                    thinks: twin.is_some() || model_thinks(choice, is_current, has_multi_levels),
                    group: choice.group.clone(),
                    current: is_current,
                }
            })
            .collect();
        // The rows of a provider stand together under its name (`providers`): the groups the agent told, or the provider that an id of the form `provider/model` names where the agent's card says so.
        let rows = providers::grouped(rows, who);
        let rows = {
            let mut rows = rows;
            for row in &mut rows {
                if let Some(title) = catalog::display(&row.title, &row.value, &row.group) {
                    let original = std::mem::replace(&mut row.title, title);
                    row.tip = Some(match row.tip.take() {
                        Some(note) => format!("{original}\n{note}"),
                        None => original,
                    });
                }
            }
            rows
        };
        let searchable = rows.len() > 8;
        // A model that the agent never named (no model in use, or one with no words) is its default one: the chip says the agent's own word for it, and not nothing.
        let shown = [name, value].into_iter().find(|words| !words.trim().is_empty()).map_or_else(|| default_model_word(&rows), str::to_string);
        let shown = rows.iter().find(|row| row.current && !row.title.trim().is_empty()).map_or(shown.as_str(), |row| row.title.as_str());
        let chip = chip_name(shown, &rows.iter().map(|row| row.title.as_str()).collect::<Vec<_>>(), CHIP_WORDS);
        Some(ModelControl {
            id: setting.id.clone(),
            chip,
            level,
            mark,
            searchable,
            rows,
            levels_id,
            levels_title,
            levels,
            levels_note,
            fast,
            context: context_of(settings, context_at, Some(setting), window),
            forced: None,
            ran: None,
            recommended: Vec::new(),
            efforts: Vec::new(),
        })
    } else if !who.is_empty() || mode_at.is_some() {
        // An agent that says nothing of its models has its own name in the chip, and one that told no name either has a mode all the same: the chip is the door to it, since the mode is a row of that
        // chip's menu and no chip of the bar.
        Some(ModelControl {
            id: String::new(),
            chip: model_chip_label(if who.is_empty() { tr!("Agent") } else { who }, CHIP_WORDS),
            level,
            mark: who.to_string(),
            searchable: false,
            rows: Vec::new(),
            levels_id,
            levels_title,
            levels,
            levels_note,
            fast,
            context: context_of(settings, context_at, None, None),
            forced: None,
            ran: None,
            recommended: Vec::new(),
            efforts: Vec::new(),
        })
    } else {
        None
    };

    let mode = mode_at.map(|at| {
        let setting = &settings[at];
        // omp words its `default` by its protocol, and a note says nothing that repeats a name or another row's note (`notes_of`).
        let said: Vec<chat::Choose> = setting
            .choices
            .iter()
            .map(|choice| {
                let note = crate::vendors::default_mode_note(&choice.note)
                    .map(str::to_string)
                    .unwrap_or_else(|| choice.note.clone());
                chat::Choose { note, ..choice.clone() }
            })
            .collect();
        let (_, notes) = notes_of(&setting.note, &said);
        let rows = said
            .iter()
            .zip(notes)
            .map(|(choice, note)| ModeRow {
                value: choice.value.clone(),
                title: choice.name.clone(),
                note: note.unwrap_or_default(),
                current: choice.value == setting.current,
            })
            .collect();
        ModeControl {
            id: setting.id.clone(),
            chip: short(setting.current_name(), CHIP_WORDS),
            bar: mode_bar_words(setting),
            rows,
            name: Some(setting.name.trim()).filter(|name| !name.is_empty()).unwrap_or("Mode").to_string(),
            usual: is_usual_mode(setting) || begins_in(who, setting),
        }
    });

    Footer { model, mode, others }
}

/// `footer` for a Thread that works in `cwd` on this computer (`build176_switch_keeps_the_picks`, s3): where the agent's own settings force a level of effort (`vendors::forced_effort`:
/// Claude Code's `CLAUDE_CODE_EFFORT_LEVEL`, which outranks every pick and every flag) the levels are no choice, so the control has none, and Cursio does not try to beat them
/// (`fix294_claude_forced_level_respected`). It has no levels, no id for them and no note, so no slider; its chip says the level that is in force (the Thread's own pick would not be what the
/// agent does), and it says the level and where it is set (`ModelControl::forced`) for the menu to say in one line. A Thread that was offered no levels, an agent whose card knows no such
/// setting, and a setting that is not set (or says `auto`) give `footer` exactly, and so does a Thread whose agent runs on another computer (`cwd` is None): its settings files are there,
/// nothing here can say what they hold, and no level is called forced for it.
pub fn footer_in(who: &str, settings: &[chat::Setting], cwd: Option<&str>) -> Footer {
    footer_ran(who, settings, cwd, None)
}

/// `footer_in` for a Thread whose agent has said what its last turn ran at (`ran`, `build203_claude_level_in_force`): where that is another level than the one that was SET (the level that is
/// forced where one is, else the pick) the chip says the level that RAN and the control has the words of one quiet line under the block of the levels (`ModelControl::ran`, `Claude ran max`).
/// Nothing changes, and the footer is exactly `footer_in`'s, where the turn ran at the level that was set, where no report has come, where the report is no word of the agent's own levels,
/// where the pick is not what it was when the report came (a report belongs to its turn: a pick made since is none of its business), and for an agent whose card does not say that its hook
/// tells it (`ForcedEffort` is the card's own mark of that, Claude Code's). Where nothing was set (the pick is `default` and no force can be read) every level that the agent reports is said:
/// none was set that it can equal, and that is where a file that is not read here makes it run at another level than the Thread's `default`.
pub fn footer_ran(who: &str, settings: &[chat::Setting], cwd: Option<&str>, ran: Option<&Ran>) -> Footer {
    let mut footer = footer(who, settings);
    let forced = cwd.and_then(|cwd| force_in(&mut footer, who, cwd));
    if let Some(ran) = ran {
        say_ran(&mut footer, who, settings, ran, forced.as_deref());
    }
    footer
}

/// What `footer_in` makes of a level that the agent's own settings force in the folder `cwd`, done to `footer`: the word of the level where the footer was changed (`max`).
fn force_in(footer: &mut Footer, who: &str, cwd: &str) -> Option<String> {
    let model = footer.model.as_mut()?;
    if model.levels.is_empty() {
        return None;
    }
    let id = model.levels_id.clone()?;
    let forced = crate::vendors::forced_effort::forced_effort_of(who, cwd)?;
    // The level's own name, as the agent's list has it (`Max`), or its word where the list does not have it (a level newer than the list).
    let name = model
        .levels
        .iter()
        .find(|row| row.value.eq_ignore_ascii_case(&forced.level))
        .map_or_else(|| capitalize_first(&forced.level), |row| row.label.clone());
    // The chip says the level that is IN FORCE, as the menu's line does (`Max`): the Thread's own pick would be another level than the one the agent runs at (`fix294_claude_forced_level_respected`).
    model.level = Some(name.clone());
    model.forced = Some(ForcedLevel { name, words: forced.words, id });
    model.levels.clear();
    model.levels_id = None;
    model.levels_note = None;
    Some(forced.level)
}

/// What `footer_ran` makes of a report of the level that the last turn ran at, done to `footer`. `forced` is the word of the level that the settings force, where one is.
fn say_ran(footer: &mut Footer, who: &str, settings: &[chat::Setting], ran: &Ran, forced: Option<&str>) {
    let Some(model) = footer.model.as_mut() else { return };
    // Only a card that names a setting that forces a level is of an agent whose hook tells what the turn ran at (Claude Code's): its levels are the words that a report can be, and its name
    // for its settings is the one that the line says (`Claude`).
    let Some(card) = crate::vendors::acp_vendor(&[], who, false).and_then(|spec| spec.forced_effort.as_ref()) else { return };
    let pick = effort_pick(settings);
    if !card.levels.contains(&ran.level.as_str()) || ran.pick != pick {
        return;
    }
    // What the turn was SET to: the level that is forced where one is (the pick is outranked by it), else the pick. Where nothing was set (`default`, and no force that can be read) there is no level that
    // the turn can have run at, so whatever it ran at is said: that is where a settings file that is not read here (a managed one, another config folder, a project's own) has the agent run
    // at a level that the Thread's own `default` does not say.
    let set = forced.or(pick.as_deref());
    if set.is_some_and(|set| set.eq_ignore_ascii_case(&ran.level)) {
        return;
    }
    // The chip says the level that ran in the agent's own name for it, as its list has it (`Max`), or by its word where the list is gone (a forced level takes the list away).
    let name = model.levels.iter().find(|row| row.value.eq_ignore_ascii_case(&ran.level)).map_or_else(|| capitalize_first(&ran.level), |row| row.label.clone());
    model.level = Some(name);
    model.ran = Some(format!("{} ran {}", card.settings_name, ran.level));
}

/// What an agent said its last turn RAN at, and the pick that the Thread had when it said so (`Terminal::ran`, from `Reply::Ran`; `build203_claude_level_in_force`): Claude Code's own `Stop`
/// hook words the level `effort.level` and Cursio's hook for it tells the pane (`Request::Ran`). A report belongs to its turn: it is held against the pick that it was made under
/// (`footer_ran`), and a pick made since is no verdict on a turn that ran before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    /// The level that the turn ran at, as a word of the agent's own levels (`max`).
    pub level: String,
    /// The Thread's pick of effort when the report came (`effort_pick`): none where it was `default`, or the Thread had no option for it.
    pub pick: Option<String>,
}

impl Ran {
    /// A report that came now, to a Thread whose agent has told `settings`.
    pub fn heard(level: String, settings: &[chat::Setting]) -> Ran {
        Ran { pick: effort_pick(settings), level }
    }
}

/// The Thread's pick of effort as the agent last told it, in the agent's own word (`low`): the current value of its option for the levels (`thought_level`) where that is a level, and none for
/// `default`, `auto` and the like (which pick no level) and for an agent that has no such option.
pub fn effort_pick(settings: &[chat::Setting]) -> Option<String> {
    let effort = settings.iter().find(|setting| setting.category == "thought_level" || setting.id == "thought_level")?;
    chip_level_of(effort)?;
    Some(effort.current.trim().to_string())
}

/// Whether a legacy `modes` list merely repeats the values of the agent's own `thought_level`
/// option (`pi-acp 0.0.25` `dist/index.js:2735-2791` puts thinking levels in `modes` while also
/// advertising `thought_level` in `configOptions`).
pub fn modes_repeat_thinking(modes: &[chat::Choose], thinking: Option<&chat::Setting>) -> bool {
    crate::vendors::modes_repeat_thinking(modes, thinking)
}

#[cfg(test)]
pub(crate) mod fixtures {
    use crate::chat;
    use serde_json::{Value, json};

    /// Runs `Engine::learn_settings` on a `session/new` or `session/load` result payload.
    pub(crate) fn learned(said: &Value) -> Vec<chat::Setting> {
        crate::acp::learned_settings(said)
    }

    /// What pi's own protocol says of a session that was started with only the tools that read (`pi --mode rpc --tools read,grep,find,ls`): the bridge's own answer, since pi's own start lists no mode
    /// (`acp::pi_rpc::reading_session`; the bridge's tests hold it to the words of the card).
    pub(crate) fn pi_reading() -> Value {
        crate::acp::pi_rpc::reading_session()
    }

    /// `omp acp` (`acp-agent.ts:1739-1796,1829-1840`) when `session.model.reasoning` is `false`:
    /// `#buildThinkingOptions` returns only `Off` and `Auto`, and each model's `description` echoes `provider/id`.
    pub(crate) fn omp_non_reasoning() -> Value {
        json!({
            "sessionId": "omp-s1",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default", "description": "Standard ACP headless mode"},
                        {"value": "plan", "name": "Plan", "description": "Read-only planning mode that drafts a plan to a markdown file before any code changes"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "llm-router/deepseek",
                    "options": [
                        {"value": "llm-router/deepseek", "name": "DeepSeek-V4.1-Flash (auto, off-peak)", "description": "llm-router/deepseek"},
                        {"value": "llm-router/glm-5.3-flashx", "name": "GLM-5.3-FlashX (llm-router)", "description": "llm-router/glm-5.3-flashx"},
                        {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "description": "anthropic/claude-sonnet-4-5"}
                    ]
                },
                {
                    "id": "thinking",
                    "name": "Thinking",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "off",
                    "options": [
                        {"value": "off", "name": "Off"},
                        {"value": "auto", "name": "Auto", "description": "Auto-detect per prompt"}
                    ]
                }
            ],
            "modes": {
                "currentModeId": "default",
                "availableModes": [
                    {"id": "default", "name": "Default", "description": "Standard ACP headless mode"},
                    {"id": "plan", "name": "Plan", "description": "Read-only planning mode that drafts a plan to a markdown file before any code changes"}
                ]
            }
        })
    }

    /// `omp acp` (`acp-agent.ts:1739-1796`) when `session.model.reasoning` is `true`:
    /// `#buildThinkingOptions` appends `session.getAvailableThinkingLevels()`.
    pub(crate) fn omp_reasoning() -> Value {
        json!({
            "sessionId": "omp-s2",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default", "description": "Standard ACP headless mode"},
                        {"value": "plan", "name": "Plan", "description": "Read-only planning mode that drafts a plan to a markdown file before any code changes"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "llm-router/glm-5.3-flashx",
                    "options": [
                        {"value": "llm-router/deepseek", "name": "DeepSeek-V4.1-Flash (auto, off-peak)", "description": "llm-router/deepseek"},
                        {"value": "llm-router/glm-5.3-flashx", "name": "GLM-5.3-FlashX (llm-router)", "description": "llm-router/glm-5.3-flashx"},
                        {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "description": "anthropic/claude-sonnet-4-5"}
                    ]
                },
                {
                    "id": "thinking",
                    "name": "Thinking",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "high",
                    "options": [
                        {"value": "off", "name": "Off"},
                        {"value": "auto", "name": "Auto", "description": "Auto-detect per prompt"},
                        {"value": "minimal", "name": "minimal"},
                        {"value": "low", "name": "low"},
                        {"value": "medium", "name": "medium"},
                        {"value": "high", "name": "high"}
                    ]
                }
            ],
            "modes": {
                "currentModeId": "default",
                "availableModes": [
                    {"id": "default", "name": "Default", "description": "Standard ACP headless mode"},
                    {"id": "plan", "name": "Plan", "description": "Read-only planning mode that drafts a plan to a markdown file before any code changes"}
                ]
            }
        })
    }

    /// `@agentclientprotocol/claude-agent-acp` (`Claude Code`): human descriptions on models and modes, plus `effort` (`thought_level`).
    pub(crate) fn claude_code() -> Value {
        json!({
            "sessionId": "claude-s1",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default", "description": "Standard behavior, prompts for dangerous operations"},
                        {"value": "acceptEdits", "name": "Accept Edits", "description": "Auto-accept file edit operations"},
                        {"value": "plan", "name": "Plan Mode", "description": "Planning mode, no actual tool execution"},
                        {"value": "dontAsk", "name": "Don't Ask", "description": "Don't prompt for permissions, deny if not pre-approved"},
                        {"value": "bypassPermissions", "name": "Bypass Permissions", "description": "Bypass all permission checks"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default (recommended)", "description": "Use the default model (currently Sonnet 4.5)"},
                        {"value": "opus", "name": "Opus", "description": "Claude Opus 4.5 for complex tasks"},
                        {"value": "haiku", "name": "Haiku", "description": "Claude Haiku 4.5 for quick responses"}
                    ]
                },
                {
                    "id": "effort",
                    "name": "Effort",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default"},
                        {"value": "low", "name": "Low"},
                        {"value": "medium", "name": "Medium"},
                        {"value": "high", "name": "High"},
                        {"value": "max", "name": "Max"}
                    ]
                }
            ]
        })
    }

    /// `@agentclientprotocol/codex-acp` (`Codex`): `Approval Preset` mode, human descriptions on models and `reasoning_effort`.
    pub(crate) fn codex() -> Value {
        json!({
            "sessionId": "codex-s1",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Approval Preset",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "auto",
                    "options": [
                        {"value": "read-only", "name": "Read Only", "description": "Codex can read files, but asks before edits or commands"},
                        {"value": "auto", "name": "Default", "description": "Codex can read and edit files and run commands in the workspace"},
                        {"value": "full-access", "name": "Full Access", "description": "Codex can edit files and run commands without asking"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "gpt-5.4",
                    "options": [
                        {"value": "gpt-5.4", "name": "gpt-5.4", "description": "Latest frontier agentic coding model"},
                        {"value": "gpt-5.4-mini", "name": "gpt-5.4-mini", "description": "Faster frontier coding model"},
                        {"value": "o3", "name": "o3", "description": "Reasoning model for complex tasks"}
                    ]
                },
                {
                    "id": "reasoning_effort",
                    "name": "Reasoning Effort",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "medium",
                    "options": [
                        {"value": "low", "name": "Low", "description": "Fast responses with lighter reasoning"},
                        {"value": "medium", "name": "Medium", "description": "Balances speed and reasoning depth for everyday tasks"},
                        {"value": "high", "name": "High", "description": "Greater reasoning depth for complex problems"},
                        {"value": "xhigh", "name": "Extra High", "description": "Maximum reasoning depth for the hardest problems"}
                    ]
                }
            ]
        })
    }

    /// `cursor-agent acp` (`3990.index.js`) with parameterized select `effort`.
    pub(crate) fn cursor_select() -> Value {
        json!({
            "sessionId": "cursor-s1",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "description": "Controls how the agent executes tasks",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "agent",
                    "options": [
                        {"value": "agent", "name": "Agent", "description": "Full agent capabilities with tool access"},
                        {"value": "plan", "name": "Plan", "description": "Read-only mode for planning and designing before implementation"},
                        {"value": "ask", "name": "Ask", "description": "Q&A mode - no edits or command execution"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "description": "Controls which model is used for responses",
                    "category": "model",
                    "type": "select",
                    "currentValue": "claude-4.5-sonnet",
                    "options": [
                        {"value": "claude-4.5-sonnet", "name": "Claude 4.5 Sonnet"},
                        {"value": "gpt-5.2", "name": "GPT-5.2"}
                    ]
                },
                {
                    "id": "effort",
                    "name": "Effort",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "high",
                    "options": [
                        {"value": "low", "name": "Low"},
                        {"value": "medium", "name": "Medium"},
                        {"value": "high", "name": "High"}
                    ]
                }
            ],
            "modes": {
                "currentModeId": "agent",
                "availableModes": [
                    {"id": "agent", "name": "Agent", "description": "Full agent capabilities with tool access"},
                    {"id": "plan", "name": "Plan", "description": "Read-only mode for planning and designing before implementation"},
                    {"id": "ask", "name": "Ask", "description": "Q&A mode - no edits or command execution"}
                ]
            }
        })
    }

    /// `cursor-agent acp` (`3990.index.js`) with boolean `thinking` (`category: "thought_level"`) and boolean `fast_mode`.
    pub(crate) fn cursor_boolean() -> Value {
        json!({
            "sessionId": "cursor-s2",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "agent",
                    "options": [
                        {"value": "agent", "name": "Agent", "description": "Full agent capabilities with tool access"},
                        {"value": "plan", "name": "Plan", "description": "Read-only mode for planning and designing before implementation"},
                        {"value": "ask", "name": "Ask", "description": "Q&A mode - no edits or command execution"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "claude-4.5-sonnet",
                    "options": [
                        {"value": "claude-4.5-sonnet", "name": "Claude 4.5 Sonnet"},
                        {"value": "gpt-5.2", "name": "GPT-5.2"}
                    ]
                },
                {
                    "id": "thinking",
                    "name": "Thinking",
                    "category": "thought_level",
                    "type": "boolean",
                    "currentValue": true
                },
                {
                    "id": "fast_mode",
                    "name": "Fast Mode",
                    "type": "boolean",
                    "currentValue": false
                }
            ]
        })
    }

    /// `opencode acp`: `Session Mode` (`build` / `plan`), `Model`, and `Thinking` (`effort` with `Default`).
    pub(crate) fn opencode() -> Value {
        json!({
            "sessionId": "opencode-s1",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Session Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "build",
                    "options": [
                        {"value": "build", "name": "build", "description": "Default agent with all tools enabled"},
                        {"value": "plan", "name": "plan", "description": "Plan mode with edit tools disabled"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "anthropic/claude-sonnet-4-5",
                    "options": [
                        {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5"},
                        {"value": "openai/gpt-5.2", "name": "GPT-5.2"}
                    ]
                },
                {
                    "id": "effort",
                    "name": "Thinking",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default"},
                        {"value": "high", "name": "High"},
                        {"value": "max", "name": "Max"}
                    ]
                }
            ]
        })
    }

    /// `pi-acp 0.0.25` (`dist/index.js:2735-2791`): `configOptions` has only `model` and `thought_level`,
    /// while legacy `modes` repeats the thinking levels (`off`, `minimal`, `low`, `medium`, `high`, `xhigh`).
    pub(crate) fn pi() -> Value {
        json!({
            "sessionId": "pi-s1",
            "configOptions": [
                {
                    "type": "select",
                    "id": "model",
                    "category": "model",
                    "name": "Model",
                    "description": "Select the model for this session",
                    "currentValue": "anthropic/claude-sonnet-4-5",
                    "options": [
                        {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "description": null}
                    ]
                },
                {
                    "type": "select",
                    "id": "thought_level",
                    "category": "thought_level",
                    "name": "Thinking",
                    "description": "Set the reasoning effort for this session",
                    "currentValue": "medium",
                    "options": [
                        {"value": "off", "name": "Thinking: off", "description": null},
                        {"value": "minimal", "name": "Thinking: minimal", "description": null},
                        {"value": "low", "name": "Thinking: low", "description": null},
                        {"value": "medium", "name": "Thinking: medium", "description": null},
                        {"value": "high", "name": "Thinking: high", "description": null},
                        {"value": "xhigh", "name": "Thinking: xhigh", "description": null}
                    ]
                }
            ],
            "models": {
                "currentModelId": "anthropic/claude-sonnet-4-5",
                "availableModels": [
                    {"modelId": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "description": null}
                ]
            },
            "modes": {
                "currentModeId": "medium",
                "availableModes": [
                    {"id": "off", "name": "Thinking: off", "description": null},
                    {"id": "minimal", "name": "Thinking: minimal", "description": null},
                    {"id": "low", "name": "Thinking: low", "description": null},
                    {"id": "medium", "name": "Thinking: medium", "description": null},
                    {"id": "high", "name": "Thinking: high", "description": null},
                    {"id": "xhigh", "name": "Thinking: xhigh", "description": null}
                ]
            }
        })
    }

    /// `@deepseek-ai/dsh-acp` (`dsh`): grouped model options (`SessionConfigSelectGroup`) and `Provider default` (`""`) thinking level.
    pub(crate) fn dsh() -> Value {
        json!({
            "sessionId": "dsh-s1",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "agent",
                    "options": [
                        {"value": "agent", "name": "Agent", "description": "Default coding agent"},
                        {"value": "plan", "name": "Plan", "description": "Read-only planning mode"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "deepseek/deepseek-chat",
                    "options": [
                        {
                            "group": "deepseek",
                            "name": "DeepSeek",
                            "options": [
                                {"value": "deepseek/deepseek-chat", "name": "DeepSeek V3"},
                                {"value": "deepseek/deepseek-reasoner", "name": "DeepSeek R1"}
                            ]
                        },
                        {
                            "group": "anthropic",
                            "name": "Anthropic",
                            "options": [
                                {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5"}
                            ]
                        }
                    ]
                },
                {
                    "id": "reasoning_effort",
                    "name": "Thinking",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "",
                    "options": [
                        {"value": "", "name": "Provider default"},
                        {"value": "low", "name": "Low"},
                        {"value": "medium", "name": "Medium"},
                        {"value": "high", "name": "High"}
                    ]
                }
            ]
        })
    }

    /// `@agentclientprotocol/codex-acp` 2.2.2 as a client that says it takes boolean options is told it (`createSessionConfigOptions`):
    /// `AgentMode.toConfigOption` (the Mode, whose default is `Auto review`), `createCollaborationModeConfigOption`,
    /// `createModelConfigOption` (`formatModelDisplayName` makes `gpt-6.1-sol` of `6.1 Sol`), `createReasoningEffortConfigOption` (names are
    /// the capitalised effort: `Xhigh`) and `createFastModeConfigOption` as a boolean. The words are the adapter's own; the models and their
    /// descriptions are what its app server lists.
    pub(crate) fn codex_new() -> Value {
        json!({
            "sessionId": "codex-s2",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "description": "Approval and sandboxing preset for the session",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "agent",
                    "options": [
                        {"value": "read-only", "name": "Read-only", "description": "Requires approval to edit files and access the internet."},
                        {"value": "workspace-write", "name": "Workspace access", "description": "Edit workspace files; ask before writing outside the workspace or accessing the network."},
                        {"value": "agent", "name": "Auto review", "description": "Only ask for actions detected as potentially unsafe"},
                        {"value": "agent-full-access", "name": "Full access", "description": "Unrestricted access to the internet and any file on your computer"}
                    ]
                },
                {
                    "id": "collaboration_mode",
                    "name": "Collaboration mode",
                    "description": "How Codex collaborates for subsequent turns",
                    "category": "collaboration_mode",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default"},
                        {"value": "plan", "name": "Plan", "description": "Plan before making changes"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "description": "Model Codex uses for the session",
                    "category": "model",
                    "type": "select",
                    "currentValue": "gpt-6.1-sol",
                    "options": [
                        {"value": "gpt-6.1-sol", "name": "6.1 Sol", "description": "Latest frontier agentic coding model"},
                        {"value": "gpt-6.1-mini", "name": "6.1 Mini", "description": "Faster frontier coding model"}
                    ]
                },
                {
                    "id": "reasoning_effort",
                    "name": "Reasoning effort",
                    "description": "How much reasoning effort the model should use",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "xhigh",
                    "options": [
                        {"value": "low", "name": "Low", "description": "Fast responses with lighter reasoning"},
                        {"value": "medium", "name": "Medium", "description": "Balances speed and reasoning depth for everyday tasks"},
                        {"value": "high", "name": "High", "description": "Greater reasoning depth for complex problems"},
                        {"value": "xhigh", "name": "Xhigh", "description": "Extra high reasoning depth for complex problems"}
                    ]
                },
                {
                    "id": "fast-mode",
                    "name": "Fast mode",
                    "description": "1.5x speed, increased usage",
                    "category": "model_config",
                    "type": "boolean",
                    "currentValue": false
                }
            ]
        })
    }

    /// `gemini --experimental-acp` (`packages/cli/src/acp/acpUtils.ts`, `buildAvailableModes` and `buildAvailableModels`, and
    /// `acpSessionManager.ts` `newSession`): no `configOptions` at all, the older `modes` (with `Plan` where plan mode is on) and `models`.
    pub(crate) fn gemini() -> Value {
        json!({
            "sessionId": "gemini-s1",
            "modes": {
                "availableModes": [
                    {"id": "default", "name": "Default", "description": "Prompts for approval"},
                    {"id": "autoEdit", "name": "Auto Edit", "description": "Auto-approves edit tools"},
                    {"id": "yolo", "name": "YOLO", "description": "Auto-approves all tools"},
                    {"id": "plan", "name": "Plan", "description": "Read-only mode"}
                ],
                "currentModeId": "default"
            },
            "models": {
                "availableModels": [
                    {"modelId": "auto-gemini-3", "name": "Auto (Gemini 3)", "description": "Let Gemini CLI decide the best model for the task: gemini-3-pro, gemini-3-flash"},
                    {"modelId": "gemini-3-pro-preview", "name": "gemini-3-pro-preview"},
                    {"modelId": "gemini-3-flash-preview", "name": "gemini-3-flash-preview"}
                ],
                "currentModelId": "auto-gemini-3"
            }
        })
    }

    /// `devin acp` 3000.14.30821, the answer of the real program to `session/new` (`vendors/traces/devin/devin_read.jsonl`, line 3): the older `modes` and the same five as the option `mode`, each
    /// with the words of the program's own screen, and the model as a second option that lists nothing. The scratch path of its `_meta` is left out.
    pub(crate) fn devin() -> Value {
        json!({
            "sessionId": "devin-s1",
            "modes": {
                "currentModeId": "accept-edits",
                "availableModes": [
                    {"id": "accept-edits", "name": "Code"},
                    {"id": "smart", "name": "Smart"},
                    {"id": "ask", "name": "Ask"},
                    {"id": "plan", "name": "Plan"},
                    {"id": "bypass", "name": "Bypass Permissions"}
                ]
            },
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Session Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "accept-edits",
                    "options": [
                        {"value": "accept-edits", "name": "Code", "description": "Write and edit code"},
                        {"value": "smart", "name": "Smart", "description": "Auto-approve actions the model judges safe"},
                        {"value": "ask", "name": "Ask", "description": "Answer questions without code changes"},
                        {"value": "plan", "name": "Plan", "description": "Plan changes before implementing"},
                        {"value": "bypass", "name": "Bypass Permissions", "description": "Auto-approve all tool calls unless your organization's policy requires approval"}
                    ]
                },
                {"id": "model", "name": "Model", "description": "AI model to use", "category": "model", "type": "select", "currentValue": "swe-1-6-fast", "options": []}
            ]
        })
    }

    /// `hermes acp` 0.23.2 (Hermes Agent), the answer of the real program to `session/new` on 2026-12-08: the mode is the option `edit_approval_policy` (category `mode`; the values `ask`, `workspace_session` and
    /// `session`), so the engine keeps it under that id and not as a second setting from the older `modes` list of the same answer, whose descriptions speak of edits only (`Ask before edits.`): the option's
    /// rows take those lines for their own (`acp::engine::mode_notes`). The provenance of the session in `_meta` is left out, and the one model is named neutrally (the real one was a model of the test account's own).
    pub(crate) fn hermes() -> Value {
        json!({
            "sessionId": "hermes-s1",
            "configOptions": [
                {
                    "id": "edit_approval_policy",
                    "name": "Edits",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "ask",
                    "options": [
                        {"name": "Default", "value": "ask"},
                        {"name": "Accept Edits", "value": "workspace_session"},
                        {"name": "Don't Ask", "value": "session"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "custom:model-a",
                    "options": [{"name": "Custom endpoint \u{b7} model-a", "value": "custom:model-a"}]
                },
                {
                    "id": "reasoning_effort",
                    "name": "Reasoning effort",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"name": "default", "value": "default"},
                        {"name": "none", "value": "none"},
                        {"name": "minimal", "value": "minimal"},
                        {"name": "low", "value": "low"},
                        {"name": "medium", "value": "medium"},
                        {"name": "high", "value": "high"},
                        {"name": "xhigh", "value": "xhigh"},
                        {"name": "max", "value": "max"},
                        {"name": "ultra", "value": "ultra"}
                    ]
                }
            ],
            "models": {
                "availableModels": [{"modelId": "custom:model-a", "name": "Custom endpoint \u{b7} model-a", "description": "Provider: Custom endpoint \u{2022} current"}],
                "currentModelId": "custom:model-a"
            },
            "modes": {
                "currentModeId": "default",
                "availableModes": [
                    {"id": "default", "name": "Default", "description": "Ask before edits."},
                    {"id": "accept_edits", "name": "Accept Edits", "description": "Auto-allow workspace and temp-dir edits; still asks for sensitive paths."},
                    {"id": "dont_ask", "name": "Don't Ask", "description": "Auto-allow file edits for this session except sensitive paths."}
                ]
            }
        })
    }

    /// `droid exec --output-format acp` 1.25.0, the answer of the real program to `session/new` on 2026-12-08, and the same keys that its `session/fork` answers with. The mode is the option
    /// `autonomy_level` (category `mode`, so the engine keeps it under that id and not as a second setting from the older `modes` list of the same answer), whose values carry no words; the words of each value are in
    /// the older list, which says `Build feature specs (read-only)` for `spec`, and the option's rows take them (`acp::engine::mode_notes`). The models are cut to Factory's own `auto` (the real list had a model of the test account's own), and the option
    /// for the effort, which belongs to that model, is left out.
    pub(crate) fn droid() -> Value {
        json!({
            "sessionId": "droid-s1",
            "models": {
                "availableModels": [{"modelId": "auto", "name": "Auto Model", "description": "1x Factory token rate"}],
                "currentModelId": "auto"
            },
            "modes": {
                "currentModeId": "auto-medium",
                "availableModes": [
                    {"id": "normal", "name": "Auto (Off)", "description": "Auto-approves only read operations"},
                    {"id": "spec", "name": "Spec", "description": "Build feature specs (read-only)"},
                    {"id": "auto-low", "name": "Auto (Low)", "description": "Auto-approves file edits and low-risk actions during the session"},
                    {"id": "auto-medium", "name": "Auto (Medium)", "description": "Auto-approves medium-risk actions during the session"},
                    {"id": "auto-high", "name": "Auto (High)", "description": "Auto-approves all actions"}
                ]
            },
            "configOptions": [
                {
                    "id": "autonomy_level",
                    "name": "Autonomy Level",
                    "description": "Which tool actions the agent may run without confirmation.",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "auto-medium",
                    "options": [
                        {"value": "normal", "name": "Auto (Off)"},
                        {"value": "spec", "name": "Spec"},
                        {"value": "auto-low", "name": "Auto (Low)"},
                        {"value": "auto-medium", "name": "Auto (Medium)"},
                        {"value": "auto-high", "name": "Auto (High)"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "description": "The model used for this session. Changing this may also change the available Reasoning Effort options.",
                    "category": "model",
                    "type": "select",
                    "currentValue": "auto",
                    "options": [{"value": "auto", "name": "Auto Model", "description": "1x Factory token rate"}]
                }
            ]
        })
    }
}

#[cfg(test)]
mod context_tests;

#[cfg(test)]
mod cursor_pairs_tests;

#[cfg(test)]
mod hostile_tests;

#[cfg(test)]
mod usual_mode_tests;

#[cfg(test)]
mod window_lookups_tests;

#[cfg(test)]
mod chip_room_tests;

#[cfg(test)]
mod place_tests;

#[cfg(test)]
mod efforts_tests;

#[cfg(test)]
mod devin_levels_tests;

#[cfg(test)]
mod chip_name_tests;
#[cfg(test)]
mod catalog_selection_tests;

#[cfg(test)]
mod providers_tests;

#[cfg(test)]
mod tests {
    use super::fixtures;
    use crate::vendors::omp::OMP_DEFAULT_MODE_NOTE;

    #[test]
    fn shared_agent_fixtures_parse_through_learn_settings() {
        let cases = [
            ("omp (non-reasoning)", fixtures::omp_non_reasoning(), vec![("mode", "mode", "Default"), ("model", "model", "DeepSeek-V4.1-Flash (auto, off-peak)"), ("thinking", "thought_level", "Off")]),
            ("omp (reasoning)", fixtures::omp_reasoning(), vec![("mode", "mode", "Default"), ("model", "model", "GLM-5.3-FlashX (llm-router)"), ("thinking", "thought_level", "high")]),
            ("Claude Code", fixtures::claude_code(), vec![("mode", "mode", "Default"), ("model", "model", "Default (recommended)"), ("effort", "thought_level", "Default")]),
            ("Codex", fixtures::codex(), vec![("mode", "mode", "Default"), ("model", "model", "gpt-5.4"), ("reasoning_effort", "thought_level", "Medium")]),
            ("Cursor (select)", fixtures::cursor_select(), vec![("mode", "mode", "Agent"), ("model", "model", "Claude 4.5 Sonnet"), ("effort", "thought_level", "High")]),
            ("Cursor (boolean)", fixtures::cursor_boolean(), vec![("mode", "mode", "Agent"), ("model", "model", "Claude 4.5 Sonnet"), ("thinking", "thought_level", "On"), ("fast_mode", "boolean", "Off")]),
            ("OpenCode", fixtures::opencode(), vec![("mode", "mode", "build"), ("model", "model", "Claude Sonnet 4.5"), ("effort", "thought_level", "Default")]),
            ("dsh", fixtures::dsh(), vec![("mode", "mode", "Agent"), ("model", "model", "DeepSeek V3"), ("reasoning_effort", "thought_level", "Provider default")]),
        ];
        for (label, payload, expected) in cases {
            let items = fixtures::learned(&payload);
            let got: Vec<(&str, &str, &str)> = items.iter().map(|s| (s.id.as_str(), s.category.as_str(), s.current_name())).collect();
            assert_eq!(got, expected, "{label}");
        }
    }

    #[test]
    fn pi_modes_repeat_thinking_is_skipped_while_legacy_modes_stay() {
        let items = fixtures::learned(&fixtures::pi());
        let ids: Vec<&str> = items.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["model", "thought_level"], "Pi should not synthesize a duplicate mode setting");

        let legacy = fixtures::learned(&serde_json::json!({
            "modes": {
                "currentModeId": "ask",
                "availableModes": [
                    {"id": "ask", "name": "Ask"},
                    {"id": "code", "name": "Code"}
                ]
            }
        }));
        assert_eq!(legacy.len(), 1);
        assert_eq!((legacy[0].id.as_str(), legacy[0].current.as_str()), ("mode", "ask"));
    }

    #[test]
    fn grouped_select_options_preserve_group_titles_and_old_json_defaults_group_to_empty() {
        let old: crate::chat::Choose = serde_json::from_str(r#"{"value":"m1","name":"Model 1"}"#).unwrap();
        assert_eq!(old.group, "");
        assert_eq!(old.note, "");

        let items = fixtures::learned(&fixtures::dsh());
        let model = items.iter().find(|s| s.id == "model").expect("dsh model setting");
        let groups: Vec<(&str, &str, &str)> = model
            .choices
            .iter()
            .map(|c| (c.value.as_str(), c.name.as_str(), c.group.as_str()))
            .collect();
        assert_eq!(
            groups,
            vec![
                ("deepseek/deepseek-chat", "DeepSeek V3", "DeepSeek"),
                ("deepseek/deepseek-reasoner", "DeepSeek R1", "DeepSeek"),
                ("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5", "Anthropic"),
            ]
        );
    }

    #[test]
    fn model_chip_label_compacts_parentheticals_and_truncates_long_names() {
        use super::{CHIP_WORDS, model_chip_label, short};
        assert_eq!(CHIP_WORDS, 22);
        assert_eq!(short("Opus 4.5", CHIP_WORDS), "Opus 4.5");
        assert_eq!(model_chip_label("DeepSeek-V4.1-Flash (auto, off-peak)", CHIP_WORDS), "DeepSeek-V4.1-Flash");
        assert_eq!(model_chip_label("GLM-5.3-FlashX (llm-router)", CHIP_WORDS), "GLM-5.3-FlashX");
        assert_eq!(model_chip_label("Default (recommended)", CHIP_WORDS), "Default (recommended)");
        // Mended to the new fact: the provider before a slash is no part of the name that the chip cuts (`chip_name`), so the cut is of the model's own id, and the cut is in its middle.
        assert_eq!(
            model_chip_label("anthropic/claude-sonnet-4-20250514-with-a-very-long-name-thinking", CHIP_WORDS),
            crate::graphemes::middle("claude-sonnet-4-20250514-with-a-very-long-name-thinking", CHIP_WORDS)
        );
        // And the provider in brackets goes from a short name too, where it was kept when the name was no longer than the chip says.
        assert_eq!(model_chip_label("GLM-5.3-Flash (z.ai)", CHIP_WORDS), "GLM-5.3-Flash");
        assert_eq!(model_chip_label("Auto (Gemini 3)", CHIP_WORDS), "Auto (Gemini 3)", "a qualifier that is no provider stays on a short name");
    }

    #[test]
    fn seven_agents_real_payloads_produce_expected_footer_models() {
        use super::*;

        // 1. omp with reasoning: false (DeepSeek-V4.1-Flash, 2 thinking options: Off, Auto)
        // MENDED to the new fact: omp names its models `provider/model`, and each row is listed under its provider (`providers::grouped`).
        let omp_off = footer("omp", &fixtures::learned(&fixtures::omp_non_reasoning()));
        assert_eq!(
            omp_off,
            Footer {
                model: Some(ModelControl {
                    id: "model".into(),
                    chip: "DeepSeek-V4.1-Flash".into(),
                    level: Some("Thinking off".into()),
                    mark: "DeepSeek-V4.1-Flash (auto, off-peak)".into(),
                    searchable: false,
                    rows: vec![
                        ModelRow {
                            value: "llm-router/deepseek".into(),
                            title: "DeepSeek-V4.1-Flash (auto, off-peak)".into(),
                            tip: None,
                            thinks: false,
                            group: "llm-router".into(),
                            current: true,
                        },
                        ModelRow {
                            value: "llm-router/glm-5.3-flashx".into(),
                            title: "GLM-5.3-FlashX (llm-router)".into(),
                            tip: None,
                            thinks: false,
                            group: "llm-router".into(),
                            current: false,
                        },
                        ModelRow {
                            value: "anthropic/claude-sonnet-4-5".into(),
                            title: "Claude Sonnet 4.5".into(),
                            tip: None,
                            thinks: false,
                            group: "anthropic".into(),
                            current: false,
                        },
                    ],
                    levels_id: Some("thinking".into()),
                    levels_title: "Thinking".into(),
                    levels: vec![
                        LevelRow { value: "off".into(), label: "Off".into(), tip: None, current: true },
                        LevelRow { value: "auto".into(), label: "Auto".into(), tip: Some("Auto-detect per prompt".into()), current: false },
                    ],
                    levels_note: Some("This model has no thinking levels".into()),
                    fast: None,
                    context: None,
                    forced: None,
                    ran: None,
                    recommended: Vec::new(),
                    efforts: Vec::new(),
                }),
                mode: Some(ModeControl {
                    id: "mode".into(),
                    chip: "Default".into(),
                    bar: "Mode".into(),
                    rows: vec![
                        ModeRow {
                            value: "default".into(),
                            title: "Default".into(),
                            note: OMP_DEFAULT_MODE_NOTE.into(),
                            current: true,
                        },
                        ModeRow {
                            value: "plan".into(),
                            title: "Plan".into(),
                            note: "Read-only planning mode that drafts a plan to a markdown file before any code changes".into(),
                            current: false,
                        },
                    ],
                    name: "Mode".into(),
                    usual: true,
                }),
                others: vec![],
            }
        );

        // 2. omp with reasoning: true (GLM-5.3-FlashX, 6 thinking options, current "high")
        let omp_on = footer("omp", &fixtures::learned(&fixtures::omp_reasoning()));
        let omp_on_model = omp_on.model.expect("omp reasoning model");
        assert_eq!(omp_on_model.chip, "GLM-5.3-FlashX");
        assert_eq!(omp_on_model.level, Some("high".into()));
        assert_eq!(omp_on_model.levels_note, None);
        assert_eq!(omp_on_model.rows.iter().map(|r| (r.value.as_str(), r.thinks, r.current)).collect::<Vec<_>>(), vec![
            ("llm-router/deepseek", false, false),
            ("llm-router/glm-5.3-flashx", true, true),
            ("anthropic/claude-sonnet-4-5", false, false),
        ]);
        assert_eq!(
            omp_on_model.levels.iter().map(|l| (l.value.as_str(), l.label.as_str(), l.current)).collect::<Vec<_>>(),
            vec![
                ("off", "Off", false),
                ("auto", "Auto", false),
                ("minimal", "Minimal", false),
                ("low", "Low", false),
                ("medium", "Medium", false),
                ("high", "High", true),
            ]
        );

        // 3. Claude Code
        let claude = footer("Claude", &fixtures::learned(&fixtures::claude_code()));
        let claude_model = claude.model.expect("claude model");
        assert_eq!(claude_model.chip, "Default (recommended)");
        assert_eq!(claude_model.level, None, "default effort is omitted from chip");
        assert_eq!(claude_model.mark, "Claude");
        assert_eq!(claude_model.rows[0].tip, Some("Use the default model (currently Sonnet 4.5)".into()));
        assert_eq!(claude_model.rows[1].tip, Some("Claude Opus 4.5 for complex tasks".into()));
        assert_eq!(claude_model.levels_title, "Effort");
        assert_eq!(claude.mode.expect("claude mode").rows.len(), 5);

        // 4. Codex
        let codex = footer("Codex", &fixtures::learned(&fixtures::codex()));
        let codex_model = codex.model.expect("codex model");
        assert_eq!(codex_model.chip, "gpt-5.4");
        assert_eq!(codex_model.level, Some("medium".into()));
        assert_eq!(codex_model.rows[0].tip, Some("Latest frontier agentic coding model".into()));
        assert_eq!(codex_model.rows.iter().map(|r| (r.value.as_str(), r.thinks)).collect::<Vec<_>>(), vec![
            ("gpt-5.4", true),
            ("gpt-5.4-mini", false),
            ("o3", true),
        ]);
        assert_eq!(codex_model.levels_id, Some("reasoning_effort".into()));
        assert_eq!(codex.mode.expect("codex mode").chip, "Default");

        // 5. Cursor Agent (select effort)
        let cursor_sel = footer("Cursor", &fixtures::learned(&fixtures::cursor_select()));
        let cursor_sel_model = cursor_sel.model.expect("cursor select model");
        assert_eq!(cursor_sel_model.chip, "Claude 4.5 Sonnet");
        assert_eq!(cursor_sel_model.level, Some("high".into()));
        assert_eq!(cursor_sel_model.mark, "Claude 4.5 Sonnet");
        assert!(cursor_sel.others.is_empty());

        // 6. Cursor Agent (boolean effort + boolean fast_mode)
        let cursor_bool = footer("Cursor", &fixtures::learned(&fixtures::cursor_boolean()));
        let cursor_bool_model = cursor_bool.model.expect("cursor boolean model");
        assert_eq!(cursor_bool_model.level, Some("Thinking on".into()));
        assert_eq!(cursor_bool.others.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["fast_mode"]);

        // 7. OpenCode
        let opencode = footer("OpenCode", &fixtures::learned(&fixtures::opencode()));
        let opencode_model = opencode.model.expect("opencode model");
        assert_eq!(opencode_model.chip, "Claude Sonnet 4.5");
        assert_eq!(opencode_model.level, None);
        assert_eq!(opencode.mode.expect("opencode mode").chip, "build");

        // 8. Pi (no duplicate mode, Thinking: prefix stripped on chip and level rows)
        let pi = footer("Pi", &fixtures::learned(&fixtures::pi()));
        assert_eq!(pi.mode, None);
        let pi_model = pi.model.expect("pi model");
        assert_eq!(pi_model.chip, "Claude Sonnet 4.5");
        assert_eq!(pi_model.level, Some("medium".into()));
        assert_eq!(
            pi_model.levels.iter().map(|l| (l.value.as_str(), l.label.as_str(), l.current)).collect::<Vec<_>>(),
            vec![
                ("off", "Off", false),
                ("minimal", "Minimal", false),
                ("low", "Low", false),
                ("medium", "Medium", true),
                ("high", "High", false),
                ("xhigh", "Xhigh", false),
            ]
        );

        // 9. dsh (grouped models, Provider default "" level omitted from chip)
        let dsh = footer("dsh", &fixtures::learned(&fixtures::dsh()));
        let dsh_model = dsh.model.expect("dsh model");
        assert_eq!(dsh_model.chip, "DeepSeek V3");
        assert_eq!(dsh_model.level, None);
        assert_eq!(
            dsh_model.rows.iter().map(|r| (r.value.as_str(), r.group.as_str(), r.thinks)).collect::<Vec<_>>(),
            vec![
                ("deepseek/deepseek-chat", "DeepSeek", true),
                ("deepseek/deepseek-reasoner", "DeepSeek", true),
                ("anthropic/claude-sonnet-4-5", "Anthropic", false),
            ]
        );
    }

    #[test]
    fn read_only_agent_badge_when_settings_have_no_model_and_searchable_above_eight_models() {
        use super::*;
        use crate::chat::{Choose, Setting};

        let badge = footer("Claude Code", &[]);
        assert_eq!(
            badge,
            Footer {
                model: Some(ModelControl {
                    id: String::new(),
                    chip: "Claude Code".into(),
                    level: None,
                    mark: "Claude Code".into(),
                    searchable: false,
                    rows: vec![],
                    levels_id: None,
                    levels_title: "Thinking".into(),
                    levels: vec![],
                    levels_note: None,
                    fast: None,
                    context: None,
                    forced: None,
                    ran: None,
                    recommended: Vec::new(),
                    efforts: Vec::new(),
                }),
                mode: None,
                others: vec![],
            }
        );
        assert_eq!(footer("", &[]).model, None);

        let nine_choices: Vec<Choose> = (1..=9)
            .map(|i| Choose { value: format!("m{i}"), name: format!("Model {i}"), note: String::new(), group: String::new() })
            .collect();
        let nine = Setting {
            id: "model".into(),
            name: "Model".into(),
            category: "model".into(),
            current: "m1".into(),
            choices: nine_choices,
            note: String::new(),
        };
        assert!(footer("omp", std::slice::from_ref(&nine)).model.unwrap().searchable);
        let mut eight = nine;
        eight.choices.pop();
        assert!(!footer("omp", &[eight]).model.unwrap().searchable);
    }

    // ---- the footer of one family (chat_footer_codex)

    /// What the bar says of each option besides the model, the mode and the thinking level: `(id, chip, marked)`; no chip where the option
    /// is at its usual value.
    fn others_said(footer: &super::Footer) -> Vec<(String, Option<String>, bool)> {
        footer.others.iter().map(|other| (other.id.clone(), other.chip.clone(), other.marked)).collect()
    }

    /// The same payload, with the option `id` set to `value`.
    fn with(payload: &serde_json::Value, id: &str, value: &str) -> Vec<crate::chat::Setting> {
        let mut items = fixtures::learned(payload);
        items.iter_mut().find(|setting| setting.id == id).unwrap_or_else(|| panic!("no option {id}")).current = value.to_string();
        items
    }

    #[test]
    fn a_plain_on_off_option_keeps_what_it_is_for_on_the_option_and_none_on_its_rows() {
        let codex = fixtures::learned(&fixtures::codex_new());
        let fast = codex.iter().find(|setting| setting.id == "fast-mode").expect("Codex has Fast mode");
        assert_eq!(fast.name, "Fast mode");
        assert_eq!(fast.note, "1.5x speed, increased usage", "what the option is for is the option's own words");
        assert_eq!(
            fast.choices.iter().map(|choice| (choice.value.as_str(), choice.note.as_str())).collect::<Vec<_>>(),
            vec![("true", ""), ("false", "")],
            "the On and the Off do not each say it again"
        );
        let cursor = fixtures::learned(&fixtures::cursor_boolean());
        let fast = cursor.iter().find(|setting| setting.id == "fast_mode").expect("Cursor has Fast Mode");
        assert_eq!(fast.note, "", "an option the agent says nothing of has no note");
        // A select option keeps its description as well, and its values theirs.
        let collaboration = codex.iter().find(|setting| setting.id == "collaboration_mode").unwrap();
        assert_eq!(collaboration.note, "How Codex collaborates for subsequent turns");
        assert_eq!(collaboration.choices.iter().map(|choice| choice.note.as_str()).collect::<Vec<_>>(), vec!["", "Plan before making changes"]);
    }

    #[test]
    fn codex_2_2_2_is_read_from_the_adapters_own_payload() {
        use super::*;
        let items = fixtures::learned(&fixtures::codex_new());
        assert_eq!(
            items.iter().map(|s| (s.id.as_str(), s.category.as_str(), s.current_name())).collect::<Vec<_>>(),
            vec![
                ("mode", "mode", "Auto review"),
                ("collaboration_mode", "collaboration_mode", "Default"),
                ("model", "model", "6.1 Sol"),
                ("reasoning_effort", "thought_level", "Xhigh"),
                ("fast-mode", "model_config", "Off"),
            ]
        );
        let said = footer("Codex", &items);
        let model = said.model.expect("a model");
        assert_eq!((model.chip.as_str(), model.level.as_deref()), ("6.1 Sol", Some("xhigh")), "the level lives in the model's chip");
        assert_eq!(model.levels.iter().map(|level| level.label.as_str()).collect::<Vec<_>>(), vec!["Low", "Medium", "High", "Xhigh"]);
        let mode = said.mode.expect("a mode");
        assert_eq!(mode.chip, "Auto review");
        assert_eq!(
            mode.rows.iter().map(|row| (row.title.as_str(), !row.note.is_empty())).collect::<Vec<_>>(),
            vec![("Read-only", true), ("Workspace access", true), ("Auto review", true), ("Full access", true)]
        );
        let fast = said.others.iter().find(|other| other.id == "fast-mode").expect("Fast mode is an option of its own");
        assert_eq!(fast.kind, OtherKind::Switch { on: false, on_value: "true".into(), off_value: "false".into() });
        assert_eq!(fast.note.as_deref(), Some("1.5x speed, increased usage"), "said once, at the head of its menu");
        assert!(fast.rows.is_empty(), "a switch is one row, not an On and an Off");
        let collaboration = said.others.iter().find(|other| other.id == "collaboration_mode").expect("Collaboration mode");
        assert_eq!(collaboration.kind, OtherKind::Values);
        assert_eq!(collaboration.note.as_deref(), Some("How Codex collaborates for subsequent turns"));
        assert_eq!(
            collaboration.rows.iter().map(|row| (row.title.as_str(), row.note.as_deref(), row.current)).collect::<Vec<_>>(),
            vec![("Default", None, true), ("Plan", Some("Plan before making changes"), false)]
        );
    }

    #[test]
    fn fast_mode_is_held_by_the_chip_of_the_model_and_stays_among_the_others_for_the_commands() {
        use super::*;
        // Codex says what it is for, Cursor says nothing, and the rest have no Fast mode at all.
        let codex = footer("Codex", &fixtures::learned(&fixtures::codex_new()));
        let held = codex.model.as_ref().and_then(|model| model.fast.as_ref()).expect("the menu of the model holds Fast mode");
        assert_eq!((held.id.as_str(), held.name.as_str(), held.note.as_deref()), ("fast-mode", "Fast mode", Some("1.5x speed, increased usage")));
        assert_eq!(held.kind, OtherKind::Switch { on: false, on_value: "true".into(), off_value: "false".into() });
        assert_eq!(codex.others.iter().map(|other| other.id.as_str()).collect::<Vec<_>>(), ["collaboration_mode", "fast-mode"], "it is among the others still, as `/fast` reads it");
        assert_eq!(codex.others.iter().map(|other| codex.in_model_menu(other)).collect::<Vec<_>>(), [false, true], "and only it is left out of the list behind the three dots");
        let cursor = footer("Cursor Agent", &fixtures::learned(&fixtures::cursor_boolean()));
        let held = cursor.model.as_ref().and_then(|model| model.fast.as_ref()).expect("Cursor's menu of the model holds Fast Mode");
        assert_eq!((held.id.as_str(), held.note.as_deref()), ("fast_mode", None), "Cursor says nothing of what it is for, and none is made up");
        assert!(cursor.others.iter().all(|other| cursor.in_model_menu(other)), "it is all that Cursor had behind the three dots: {:?}", cursor.others);
        // An agent that is on, holds it on: the row shows how it is now.
        let on = footer("Codex", &with(&fixtures::codex_new(), "fast-mode", "true"));
        assert_eq!(on.model.as_ref().and_then(|model| model.fast.as_ref()).map(|fast| fast.kind.clone()), Some(OtherKind::Switch { on: true, on_value: "true".into(), off_value: "false".into() }));
        for (who, payload) in [
            ("omp", fixtures::omp_reasoning()),
            ("Claude", fixtures::claude_code()),
            ("Codex", fixtures::codex()),
            ("Cursor Agent", fixtures::cursor_select()),
            ("OpenCode", fixtures::opencode()),
            ("Pi", fixtures::pi()),
            ("dsh", fixtures::dsh()),
            ("Gemini", fixtures::gemini()),
        ] {
            let said = footer(who, &fixtures::learned(&payload));
            assert!(said.model.as_ref().is_some_and(|model| model.fast.is_none()), "{who} has no Fast mode: the menu of the model holds nothing of it");
            assert!(said.others.iter().all(|other| !said.in_model_menu(other)), "{who}: no option is left out of the three dots");
        }
    }

    #[test]
    fn fast_mode_stays_behind_the_three_dots_where_no_chip_of_a_model_is_there_to_hold_it() {
        use super::*;
        let only: Vec<crate::chat::Setting> = fixtures::learned(&fixtures::codex_new()).into_iter().filter(|setting| setting.id == "fast-mode").collect();
        // A named agent with no model option has a chip that is its name, and the menu of that chip holds the row.
        let named = footer("Codex", &only);
        assert!(named.model.as_ref().is_some_and(|model| model.rows.is_empty() && model.fast.is_some()), "{named:?}");
        assert!(named.others.iter().all(|other| named.in_model_menu(other)));
        // With no name and no model option there is no chip, and the row is where it was: nothing is left out of the list.
        let nameless = footer("", &only);
        assert_eq!(nameless.model, None);
        assert!(nameless.others.iter().all(|other| !nameless.in_model_menu(other)), "{nameless:?}");
    }

    #[test]
    fn fast_mode_is_known_by_its_id_or_its_name_in_any_case_and_with_any_break_between_the_words() {
        use super::*;
        for said in ["fast", "Fast", "fast_mode", "fast-mode", "Fast mode", "Fast Mode", "  FAST MODE "] {
            assert!(is_fast_mode(said), "{said:?} is Fast mode");
        }
        for said in ["", "faster", "fastmode", "fast mode on", "fast_forward", "Thinking", "service_tier"] {
            assert!(!is_fast_mode(said), "{said:?} is not");
        }
    }

    #[test]
    fn gemini_tells_only_its_older_modes_and_models_and_they_read_like_the_others() {
        use super::*;
        let items = fixtures::learned(&fixtures::gemini());
        assert_eq!(
            items.iter().map(|s| (s.id.as_str(), s.category.as_str(), s.current_name())).collect::<Vec<_>>(),
            vec![("mode", "mode", "Default"), ("model", "model", "Auto (Gemini 3)")]
        );
        let said = footer("Gemini", &items);
        assert_eq!(said.mode.as_ref().map(|mode| mode.chip.as_str()), Some("Default"));
        assert_eq!(
            said.mode.unwrap().rows.iter().map(|row| (row.title.as_str(), row.note.as_str())).collect::<Vec<_>>(),
            vec![
                ("Default", "Prompts for approval"),
                ("Auto Edit", "Auto-approves edit tools"),
                ("YOLO", "Auto-approves all tools"),
                ("Plan", "Read-only mode")
            ]
        );
        assert_eq!(said.model.unwrap().chip, "Auto (Gemini 3)");
        assert!(said.others.is_empty());
    }

    #[test]
    fn the_footer_says_only_what_differs_for_each_agent() {
        use super::*;
        // (who, payload, the words of the mode chip, what the bar says of the options besides the model, the mode and the level). Nothing is
        // said of an option at its usual value: it is a row of the list behind the three dots.
        let off = |id: &str| (id.to_string(), None, false);
        let cases = [
            ("omp", "omp (not reasoning)", fixtures::omp_non_reasoning(), Some("Default"), vec![]),
            ("omp", "omp (reasoning)", fixtures::omp_reasoning(), Some("Default"), vec![]),
            ("Claude", "Claude Code", fixtures::claude_code(), Some("Default"), vec![]),
            ("Codex", "Codex (the older payload)", fixtures::codex(), Some("Default"), vec![]),
            ("Codex", "Codex 2.2.2", fixtures::codex_new(), Some("Auto review"), vec![off("collaboration_mode"), off("fast-mode")]),
            ("Cursor Agent", "Cursor (select)", fixtures::cursor_select(), Some("Agent"), vec![]),
            ("Cursor Agent", "Cursor (boolean)", fixtures::cursor_boolean(), Some("Agent"), vec![off("fast_mode")]),
            ("OpenCode", "OpenCode", fixtures::opencode(), Some("build"), vec![]),
            ("Pi", "Pi", fixtures::pi(), None, vec![]),
            ("dsh", "dsh", fixtures::dsh(), Some("Agent"), vec![]),
            ("Gemini", "Gemini", fixtures::gemini(), Some("Default"), vec![]),
        ];
        for (who, label, payload, mode, others) in cases {
            let said = footer(who, &fixtures::learned(&payload));
            assert_eq!(said.mode.as_ref().map(|mode| mode.chip.as_str()), mode, "{label}: the mode");
            assert_eq!(others_said(&said), others, "{label}: the options at their usual values are not in the bar");
        }

        // What is not usual is said, in short words: a switch that is on is its name, marked, and a value that is not the agent's own is
        // the option's name and the value.
        let fast_on = footer("Codex", &with(&fixtures::codex_new(), "fast-mode", "true"));
        assert_eq!(others_said(&fast_on), vec![off("collaboration_mode"), ("fast-mode".into(), Some("Fast".into()), true)]);
        let plan = footer("Codex", &with(&fixtures::codex_new(), "collaboration_mode", "plan"));
        assert_eq!(others_said(&plan), vec![("collaboration_mode".into(), Some("Collaboration mode: Plan".into()), false), off("fast-mode")]);
        let cursor_on = footer("Cursor Agent", &with(&fixtures::cursor_boolean(), "fast_mode", "true"));
        assert_eq!(others_said(&cursor_on), vec![("fast_mode".into(), Some("Fast".into()), true)], "`Fast Mode` is `Fast`, and it is marked");
        assert!(
            footer("Codex", &with(&fixtures::codex_new(), "fast-mode", "true")).mode.is_some_and(|mode| mode.chip == "Auto review"),
            "the other chips do not change"
        );
    }

    #[test]
    fn the_chip_of_the_mode_says_the_agents_own_name_for_it_and_for_a_bare_default_what_the_setting_is_called() {
        use super::*;
        // The one rule for every agent, and the words each gives for the mode it starts in.
        let cases = [
            ("omp", "omp (not reasoning)", fixtures::omp_non_reasoning(), Some("Mode")),
            ("omp", "omp (reasoning)", fixtures::omp_reasoning(), Some("Mode")),
            ("Claude", "Claude Code", fixtures::claude_code(), Some("Mode")),
            ("Codex", "Codex (the older payload)", fixtures::codex(), Some("Approval Preset")),
            ("Codex", "Codex 2.2.2", fixtures::codex_new(), Some("Auto review")),
            ("Cursor Agent", "Cursor (select)", fixtures::cursor_select(), Some("Agent")),
            ("OpenCode", "OpenCode", fixtures::opencode(), Some("build")),
            ("Pi", "Pi", fixtures::pi(), None),
            ("dsh", "dsh", fixtures::dsh(), Some("Agent")),
            ("Gemini", "Gemini", fixtures::gemini(), Some("Mode")),
        ];
        for (who, label, payload, bar) in cases {
            let said = footer(who, &fixtures::learned(&payload));
            assert_eq!(said.mode.as_ref().map(|mode| mode.bar.as_str()), bar, "{label}: the mode chip");
            // Beside the model the two chips never say the same first word (Claude's model is `Default (recommended)`).
            if let (Some(mode), Some(model)) = (&said.mode, &said.model) {
                let first = model.chip.split_whitespace().next().unwrap_or_default();
                assert!(!mode.bar.eq_ignore_ascii_case(first), "{label}: the mode chip says {:?} and the model chip {:?}", mode.bar, model.chip);
            }
        }
        // The line that tells where things stand (`/mode`) keeps the agent's own word, `Default` among them.
        let claude = footer("Claude", &fixtures::learned(&fixtures::claude_code()));
        assert_eq!(claude.mode.as_ref().map(|mode| mode.chip.as_str()), Some("Default"));
        // A mode that has a name of its own keeps it, whichever it is.
        let mode_bar = |who: &str, payload: &serde_json::Value, value: &str| footer(who, &with(payload, "mode", value)).mode.map(|mode| mode.bar);
        assert_eq!(mode_bar("Claude", &fixtures::claude_code(), "acceptEdits").as_deref(), Some("Accept Edits"));
        assert_eq!(mode_bar("Claude", &fixtures::claude_code(), "plan").as_deref(), Some("Plan Mode"));
        assert_eq!(mode_bar("Claude", &fixtures::claude_code(), "bypassPermissions").as_deref(), Some("Bypass Permissions"));
        assert_eq!(mode_bar("Codex", &fixtures::codex(), "read-only").as_deref(), Some("Read Only"));
        assert_eq!(mode_bar("Codex", &fixtures::codex(), "full-access").as_deref(), Some("Full Access"));
        assert_eq!(mode_bar("Cursor Agent", &fixtures::cursor_select(), "ask").as_deref(), Some("Ask"));
        // A mode that is named `Default` and a setting that has no name of its own for itself say what they have.
        let mut nameless = fixtures::learned(&fixtures::claude_code());
        nameless.iter_mut().find(|setting| setting.id == "mode").expect("a mode").name = String::new();
        assert_eq!(footer("Claude", &nameless).mode.map(|mode| mode.bar).as_deref(), Some("Default"));
    }

    #[test]
    fn a_menu_never_says_one_note_on_two_rows() {
        use super::*;
        let pick = |value: &str, name: &str, note: &str| chat::Choose { value: value.into(), name: name.into(), note: note.into(), group: String::new() };
        // One sentence on every value and none on the option: the sentence is what the option is, said once, and no row has it.
        let same = [pick("a", "A", "Same words"), pick("b", "B", "Same words")];
        assert_eq!(notes_of("", &same), (Some("Same words".into()), vec![None, None]));
        // The option's words are the head, and the row that has them again has none.
        let (head, rows) = notes_of("What it is", &[pick("a", "A", "What it is"), pick("b", "B", "Its own words")]);
        assert_eq!((head.as_deref(), rows), (Some("What it is"), vec![None, Some("Its own words".into())]));
        // A note that is only the value's name or id says nothing.
        let (_, rows) = notes_of("", &[pick("fast", "Fast", "Fast"), pick("slow", "Slow", "slow"), pick("mid", "Middle", "In between")]);
        assert_eq!(rows, vec![None, None, Some("In between".into())]);
        // The same words on two rows, under another head, are on neither.
        let (head, rows) = notes_of("Head", &[pick("a", "A", "Twice"), pick("b", "B", "Twice"), pick("c", "C", "Once")]);
        assert_eq!((head.as_deref(), rows), (Some("Head"), vec![None, None, Some("Once".into())]));

        // And whatever the agent, no menu that the footer makes has a note twice or the head again on a row.
        for (label, payload) in [
            ("omp", fixtures::omp_non_reasoning()),
            ("Claude Code", fixtures::claude_code()),
            ("Codex", fixtures::codex()),
            ("Codex 2.2.2", fixtures::codex_new()),
            ("Cursor", fixtures::cursor_boolean()),
            ("OpenCode", fixtures::opencode()),
            ("dsh", fixtures::dsh()),
            ("Gemini", fixtures::gemini()),
        ] {
            let said = footer(label, &fixtures::learned(&payload));
            let mut menus: Vec<(String, Option<String>, Vec<String>)> = said
                .others
                .iter()
                .map(|other| (other.id.clone(), other.note.clone(), other.rows.iter().filter_map(|row| row.note.clone()).collect()))
                .collect();
            if let Some(mode) = &said.mode {
                menus.push((mode.id.clone(), None, mode.rows.iter().map(|row| row.note.clone()).filter(|note| !note.is_empty()).collect()));
            }
            for (id, head, notes) in menus {
                let mut seen = std::collections::BTreeSet::new();
                for note in &notes {
                    assert!(seen.insert(note.clone()), "{label}: the menu of {id} says {note:?} on two rows");
                    assert_ne!(head.as_ref(), Some(note), "{label}: the menu of {id} says its head again on a row");
                }
            }
        }
    }

    #[test]
    fn a_switch_that_is_on_is_said_in_the_options_name_without_its_closing_mode() {
        use super::*;
        for (name, words) in [("Fast mode", "Fast"), ("Fast Mode", "Fast"), ("Web search", "Web search"), ("Mode", "Mode"), ("Thinking mode on", "Thinking mode on")] {
            assert_eq!(switch_words(name), words, "{name}");
        }
        // A select of an On and an Off is a switch as a boolean is, whichever of the two the agent lists first.
        let select = |current: &str| chat::Setting {
            id: "fast-mode".into(),
            name: "Fast mode".into(),
            category: "model_config".into(),
            current: current.into(),
            choices: vec![
                chat::Choose { value: "off".into(), name: "Off".into(), note: "Default speed, normal usage".into(), group: String::new() },
                chat::Choose { value: "on".into(), name: "On".into(), note: "1.5x speed, increased usage".into(), group: String::new() },
            ],
            note: "1.5x speed, increased usage".into(),
        };
        let off = other_of(&select("off"));
        assert_eq!((off.kind.clone(), off.chip.clone()), (OtherKind::Switch { on: false, on_value: "on".into(), off_value: "off".into() }, None));
        let on = other_of(&select("on"));
        assert_eq!((on.chip.as_deref(), on.marked, on.note.as_deref()), (Some("Fast"), true, Some("1.5x speed, increased usage")));
        // Three values are not a switch, whatever they are called.
        let mut three = select("off");
        three.choices.push(chat::Choose { value: "max".into(), name: "Max".into(), note: String::new(), group: String::new() });
        assert_eq!(other_of(&three).kind, OtherKind::Values);
    }
}
