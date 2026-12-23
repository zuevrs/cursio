//! The positive list of what a settings file may carry. Nothing travels unless it is named here: a setting is one row of `FIELDS` with the values it takes, a shortcut is one of
//! `keys::SAFE_ACTIONS`. What the person's `config.toml` has besides (an account, a folder, a project, a computer, a program or a script to run, a token, a plugin, whatever a later Cursio
//! adds) is never looked at, so there is no list of what is left out to keep up to date, and a table nested inside a table of the list is no more carried than the one outside it.
//!
//! A value is carried only when it is one of the words, or a number in the range, that its row says. The look of the window travels by the *name* of a look (a look that the person made or
//! imported is a theme file, which is the theme archive's to carry and not this file's); a font travels by its family name, which the other computer may not have, and the preview says so.

use crate::config::SCHEME_IDS;
use crate::config_edit::{Change, Setting};
use toml::Value;

/// The parts of a person's settings that a file may carry, and that the window lets them pick between: the pages of Settings that hold the rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Appearance,
    Terminal,
    Keys,
}

impl Section {
    pub const ALL: [Section; 3] = [Section::Appearance, Section::Terminal, Section::Keys];

    /// The table of the file that holds the section.
    pub const fn word(self) -> &'static str {
        match self {
            Section::Appearance => "appearance",
            Section::Terminal => "terminal",
            Section::Keys => "keys",
        }
    }

    pub fn from_word(word: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|section| section.word() == word)
    }

    /// What the window calls it: the name of the page of Settings whose rows these are.
    pub fn title(self) -> &'static str {
        tr!(match self {
            Section::Appearance => tr_const!("Appearance"),
            Section::Terminal => tr_const!("Terminal"),
            Section::Keys => tr_const!("Shortcuts"),
        })
    }
}

/// Why something is not carried, or why a value of a file is not taken. One list for both ways: the tests and the focused script say which one it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// A kind of value that the setting does not take: a list where a word is, a table inside a table.
    WrongKind,
    /// A word that is none of the setting's.
    NotAWord,
    /// A number the setting does not take.
    OutOfRange,
    /// A look that the person made or imported: it is a theme file, and moves as one.
    OwnLook,
    /// A look that this Cursio does not have.
    UnknownLook,
    /// A text that cannot be the name of a font family: it holds a path or a mark that no name has.
    NotAName,
    /// Not on the list of what a settings file carries.
    NotCarried,
    /// A shortcut that is not one key of both kinds of computer: a sequence, a double tap, a key of the Windows key.
    NotOneKey,
    /// A key written two ways, or twice, so that it cannot be said which is meant.
    Said2x,
}

/// What a setting takes.
#[derive(Clone, Copy, Debug)]
pub enum Domain {
    /// One of these words, spelled as written here.
    Words(&'static [&'static str]),
    /// The name of a look: one of the named looks, and `auto` where the system's own is a choice.
    Look { with_auto: bool },
    /// A whole number from the first to the second, both counted, and a multiple of the third.
    Whole(i64, i64, i64),
    /// A number from the first to the second, a whole one too.
    Real(f64, f64),
    Bool,
    /// The family name of a font.
    Family,
}

/// The longest family name a file may carry, in letters.
pub(super) const MOST_FAMILY_LETTERS: usize = 64;

impl Domain {
    /// The value as the file may carry it, or why not.
    pub fn accept(self, value: &Value) -> Result<Value, Why> {
        match (self, value) {
            (Domain::Words(words), Value::String(word)) => words.contains(&word.as_str()).then(|| value.clone()).ok_or(Why::NotAWord),
            (Domain::Look { with_auto }, Value::String(word)) => look(word, with_auto).map(|word| Value::String(word.to_string())),
            (Domain::Whole(least, most, step), Value::Integer(number)) => {
                if (*number < least) || (*number > most) || (*number - least) % step != 0 {
                    Err(Why::OutOfRange)
                } else {
                    Ok(value.clone())
                }
            }
            (Domain::Real(least, most), Value::Float(number)) => in_range(*number, least, most).then(|| value.clone()).ok_or(Why::OutOfRange),
            (Domain::Real(least, most), Value::Integer(number)) => in_range(*number as f64, least, most).then(|| value.clone()).ok_or(Why::OutOfRange),
            (Domain::Bool, Value::Boolean(_)) => Ok(value.clone()),
            (Domain::Family, Value::String(name)) => family(name).map(Value::String),
            _ => Err(Why::WrongKind),
        }
    }
}

fn in_range(number: f64, least: f64, most: f64) -> bool {
    number.is_finite() && number >= least && number <= most
}

/// The id of a look as a file carries it: the same words the window writes (`ThemeChoice::word`), none of the older spellings that it still reads, and none of the ids that only this person has.
fn look(word: &str, with_auto: bool) -> Result<&'static str, Why> {
    if with_auto && word == "auto" {
        return Ok("auto");
    }
    if let Some(id) = SCHEME_IDS.iter().copied().find(|id| *id == word) {
        return Ok(id);
    }
    if word == "auto" {
        return Err(Why::NotAWord);
    }
    // The same look said another way (other letters, the name that the first two looks had before the others came) is what `own_look_word` mends on the way out; a file never says it so.
    if normal_look_word(word).is_some_and(|plain| plain != word) {
        return Err(Why::Said2x);
    }
    Err(Why::OwnLook)
}

/// The word of a look as the reader of `config.toml` takes it (`ThemeChoice::from_word`): in any case, trimmed, and the first two looks by their older names too. None for an id that is
/// no named look.
fn normal_look_word(word: &str) -> Option<&'static str> {
    let plain = word.trim().to_ascii_lowercase();
    let plain = match plain.as_str() {
        "cursio-dark" => "dark",
        "cursio-light" => "light",
        other => other,
    };
    if plain == "auto" {
        return Some("auto");
    }
    SCHEME_IDS.iter().copied().find(|id| *id == plain)
}

/// What the person's own `config.toml` says, put in the words a file carries: a look is carried by the word the window writes, however the file read here spells it. The other kinds of value
/// are read as they stand.
pub fn own_look_word(value: &Value) -> Value {
    match value {
        Value::String(word) => normal_look_word(word).map_or_else(|| value.clone(), |plain| Value::String(plain.to_string())),
        _ => value.clone(),
    }
}

/// A family name, as a person types one: letters of any alphabet, digits, and the few marks that names have (`M+ 1m`, `Noto Sans Mono CJK JP`, `Iosevka Term SS04`); no path, no
/// variable, no quote, no control character, no name that starts or ends with a space.
fn family(name: &str) -> Result<String, Why> {
    let letters = name.chars().count();
    let marks = |ch: char| ch.is_alphanumeric() || matches!(ch, ' ' | '-' | '_' | '.' | '+' | '\'');
    if letters == 0 || letters > MOST_FAMILY_LETTERS || name != name.trim() || name.contains("..") || name.contains("  ") || !name.chars().all(marks) {
        return Err(Why::NotAName);
    }
    Ok(name.to_string())
}

/// One setting that a file may carry.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub section: Section,
    /// What the file calls it, in the table of its section. Never changes: a file keeps being read by the Cursio after this one.
    pub id: &'static str,
    /// Where `config.toml` keeps it: the table (none for the top of the file) and the key.
    pub table: &'static str,
    pub key: &'static str,
    pub domain: Domain,
    /// The title of the row of Settings that changes it (`tr_const!`): what the preview names it by.
    pub title: &'static str,
}

impl PartialEq for Field {
    /// A setting is its place in a file: no two rows of the list have the same section and name.
    fn eq(&self, other: &Field) -> bool {
        self.section == other.section && self.id == other.id
    }
}

impl Eq for Field {}

const fn field(section: Section, id: &'static str, table: &'static str, key: &'static str, domain: Domain, title: &'static str) -> Field {
    Field { section, id, table, key, domain, title }
}

const WORDS_STYLE: &[&str] = &["classic", "glass"];
const WORDS_MOTION: &[&str] = &["snappy", "natural", "off"];
const WORDS_ICONS: &[&str] = &["plain", "colour"];
const WORDS_DENSITY: &[&str] = &["comfortable", "compact"];
const WORDS_TABS: &[&str] = &["horizontal", "vertical"];
const WORDS_SIDE: &[&str] = &["left", "right"];
const WORDS_EDGE: &[&str] = &["top", "bottom"];
const WORDS_TAB_LIST: &[&str] = &["never", "auto", "hidden"];
const WORDS_LIST_ROWS: &[&str] = &["title", "with_model"];
const WORDS_TOOLBAR: &[&str] = &["always", "hover", "hidden"];
const WORDS_LANGUAGE: &[&str] = &["auto", "en", "ru"];
const WORDS_CURSOR: &[&str] = &["auto", "block", "rounded", "bar", "underline"];
const WORDS_BLINK: &[&str] = &["off", "on", "auto"];

/// Every setting that a file may carry, in the order that the window lists them.
pub static FIELDS: &[Field] = &[
    field(Section::Appearance, "theme", "", "theme", Domain::Look { with_auto: true }, tr_const!("Theme")),
    field(Section::Appearance, "theme_light", "", "theme_light", Domain::Look { with_auto: false }, tr_const!("Light theme")),
    field(Section::Appearance, "theme_dark", "", "theme_dark", Domain::Look { with_auto: false }, tr_const!("Dark theme")),
    field(Section::Appearance, "interface_style", "", "interface_style", Domain::Words(WORDS_STYLE), tr_const!("Interface style")),
    field(Section::Appearance, "glass_amount", "", "glass_amount", Domain::Whole(-4, 4, 1), tr_const!("Glass amount")),
    field(Section::Appearance, "pane_glass", "", "pane_glass", Domain::Bool, tr_const!("Pane glass")),
    field(Section::Appearance, "animation_style", "", "animation_style", Domain::Words(WORDS_MOTION), tr_const!("Animation style")),
    field(Section::Appearance, "agent_icons", "", "agent_icons", Domain::Words(WORDS_ICONS), tr_const!("Agent icons")),
    field(Section::Appearance, "density", "", "density", Domain::Words(WORDS_DENSITY), tr_const!("Compact layout")),
    field(Section::Appearance, "ui_scale", "", "ui_scale", Domain::Whole(85, 140, 5), tr_const!("Interface size")),
    field(Section::Appearance, "tabs", "", "tabs", Domain::Words(WORDS_TABS), tr_const!("Tab position")),
    field(Section::Appearance, "tabs_side", "", "tabs_side", Domain::Words(WORDS_SIDE), tr_const!("Tab list side")),
    field(Section::Appearance, "strip_at", "", "strip_at", Domain::Words(WORDS_EDGE), tr_const!("Tab strip edge")),
    field(Section::Appearance, "tabs_hide", "", "tabs_hide", Domain::Words(WORDS_TAB_LIST), tr_const!("Tab list")),
    field(Section::Appearance, "list_rows", "", "list_rows", Domain::Words(WORDS_LIST_ROWS), tr_const!("Model under Threads")),
    field(Section::Appearance, "chrome", "", "chrome", Domain::Words(WORDS_TOOLBAR), tr_const!("Toolbar")),
    field(Section::Appearance, "language", "", "language", Domain::Words(WORDS_LANGUAGE), tr_const!("Display language")),
    field(Section::Terminal, "font_family", "font", "family", Domain::Family, tr_const!("Font")),
    field(Section::Terminal, "font_size", "font", "size", Domain::Real(6.0, 96.0), tr_const!("Font size")),
    field(Section::Terminal, "font_line_height", "font", "line_height", Domain::Real(0.8, 3.0), tr_const!("Line height")),
    field(Section::Terminal, "font_ligatures", "font", "ligatures", Domain::Bool, tr_const!("Ligatures")),
    field(Section::Terminal, "cursor_shape", "terminal", "cursor_shape", Domain::Words(WORDS_CURSOR), tr_const!("Cursor")),
    field(Section::Terminal, "cursor_blink", "terminal", "cursor_blink", Domain::Words(WORDS_BLINK), tr_const!("Blink")),
    field(Section::Terminal, "copy_on_select", "terminal", "copy_on_select", Domain::Bool, tr_const!("Copy on select")),
    field(Section::Terminal, "option_as_meta", "terminal", "option_as_meta", Domain::Bool, tr_const!("Option as Meta")),
    field(Section::Terminal, "scrollback", "terminal", "scrollback", Domain::Whole(0, 100_000, 1), tr_const!("Scrollback lines")),
];

/// The field of a section that has this id.
pub fn field_of(section: Section, id: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|field| field.section == section && field.id == id)
}

/// The fields of one section, in the window's order.
pub fn fields_of(section: Section) -> impl Iterator<Item = &'static Field> {
    FIELDS.iter().filter(move |field| field.section == section)
}

impl Field {
    /// What `config.toml` is told to say for this value: what the Settings row writes, so that a setting a file carries is read back as the row would have left it.
    /// The interface style is two keys of the file, kept equal (`Config::settled`).
    pub fn changes(&self, value: &Value) -> Vec<Change> {
        let Some(setting) = setting_of(value) else { return Vec::new() };
        let mut changes = vec![Change::Set { table: self.table, key: self.key, value: setting }];
        if self.id == "interface_style" {
            let glass = matches!(value, Value::String(word) if word == "glass");
            changes.push(Change::Set { table: "", key: "glass", value: Setting::Bool(glass) });
        }
        changes
    }

    /// What `config.toml` says for it now: none when the file does not say. The interface style of a file that has only the older `glass` switch is what that switch says.
    pub fn read(&self, settings: &toml::Table) -> Option<Value> {
        let table = if self.table.is_empty() { Some(settings) } else { settings.get(self.table).and_then(Value::as_table) };
        if let Some(value) = table.and_then(|table| table.get(self.key)) {
            return Some(value.clone());
        }
        let glass = settings.get("glass").and_then(Value::as_bool).filter(|_| self.id == "interface_style")?;
        Some(Value::String(if glass { "glass" } else { "classic" }.to_string()))
    }

    /// Whether this is a look: a setting whose words are the names of looks, which a file spells in the window's own words.
    pub fn is_look(&self) -> bool {
        matches!(self.domain, Domain::Look { .. })
    }
}

/// A value of a file as the writer of `config.toml` takes it. A float that is a whole number is written as one, as a person would write it.
fn setting_of(value: &Value) -> Option<Setting> {
    Some(match value {
        Value::Boolean(on) => Setting::Bool(*on),
        Value::Integer(number) => Setting::Int(*number),
        Value::Float(number) if number.fract() == 0.0 && number.abs() < 1e9 => Setting::Int(*number as i64),
        Value::Float(number) => Setting::Float(*number),
        Value::String(text) => Setting::Text(text.clone()),
        _ => return None,
    })
}

/// What a person has that a file leaves behind, and why: the window says how many, and which.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    pub place: Place,
    pub why: Why,
}

impl Left {
    /// What the window calls it: the title of its row of Settings in this computer's words, or the name that the file gave it, made safe to say.
    pub fn name(&self) -> String {
        match &self.place {
            Place::Setting(field) => tr!(crate::os_words::system_words(field.title)).to_string(),
            Place::Named(name) => name.clone(),
        }
    }
}

/// Where a thing that was left behind stood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// A setting of the list, by its row.
    Setting(&'static Field),
    /// A name of a file that is none of the list's, or a shortcut that stays, as a person can read it (`tidy`).
    Named(String),
}

/// The longest name of a file's own that the window repeats.
const MOST_NAME_LETTERS: usize = 40;

/// A name that stands in a file, made safe to say in a window: whole letters only, no control character or mark that a line could be broken or drawn over with, and not long. It is only ever
/// shown, never read back, so changing a letter of it costs nothing.
pub fn tidy(name: &str) -> String {
    let cut = crate::graphemes::head(name, MOST_NAME_LETTERS);
    let mut out: String = cut.chars().map(|ch| if ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | ' ') { ch } else { '?' }).collect();
    if cut.len() < name.len() {
        out.push('\u{2026}');
    }
    out
}
