//! What a file would change on this computer, row by row, before anything is written: the value each setting has now and the one the file gives it, the shortcuts that the file moves, what in the
//! file this computer cannot take, and for each row what is in its way (a font that is not here, a key that Windows or macOS keeps, a key that another command has, a key that only
//! reaches this computer by changing which modifier is pressed).
//!
//! A row that changes nothing is not a row; it is counted. A row that cannot be applied here has no tick and says why. A row that can is ticked unless the person has reason to look at it first: a key that
//! comes over by changing Command for Control or the other way (the file never does that for them, so it is theirs to tick), and a setting that points at a font this computer does not have. A tick that would
//! give a key to a command while another has it is not given: the commands that have the key now, in this computer's file and in the rows that are ticked, are named instead. Two rows that want one key are
//! not chosen between, at the first look or by a press that ticks a whole part: neither is ticked, each names the other as a row names a command that has its key, and the person ticks the one they mean.
//!
//! Nothing here reads or writes a file. The caller gives the text of this computer's `config.toml` as it is, and `apply.rs` later checks that it still is.

use super::Platform;
use super::allow::{Field, Left, Section};
use super::file::Document;
use super::keys::Portable;
use crate::config::{Config, KeysConfig};
use crate::config_edit::{Change, Setting};
use crate::keymap::chord::Chord;
use crate::keymap::edit::{self, Token};
use crate::keymap::table::{self, Row as Command};
use crate::keymap::{conflict, reserved, windows_keeps};
use toml::Value;

/// One key that a row of shortcuts gives, as this computer says it.
#[derive(Clone, Debug)]
pub struct Incoming {
    pub portable: Portable,
    /// None when this computer cannot say it: two Controls on Windows.
    pub chord: Option<Chord>,
}

/// What a row changes.
#[derive(Clone, Debug)]
pub enum What {
    Setting { field: &'static Field, value: Value },
    Keys { command: &'static Command, incoming: Vec<Incoming> },
}

#[derive(Clone, Debug)]
pub struct Row {
    pub section: Section,
    pub what: What,
    /// The words of the page of Settings that has the row, or of the command.
    pub title: String,
    /// What this computer has now.
    pub now: String,
    /// What the file gives it.
    pub next: String,
    /// What to know before ticking it: each a sentence.
    pub notes: Vec<String>,
    /// Why it cannot be applied here; it is shown and has no tick.
    pub blocked: Option<String>,
    /// The commands that have a key it would take (a key of this computer's file, or of another row that is ticked): while there is one, it is not ticked. A row that a press on its whole part left
    /// with other rows that want one of its keys names their commands until a tick is given or taken away on one of them.
    pub meets: Vec<String>,
    /// The commands of the rows that a press on the whole part left unticked together with this one, because each wants a key that the others want and the press does not choose between them.
    left_with: Vec<&'static str>,
    pub ticked: bool,
}

impl Row {
    /// Whether the person may tick it.
    pub fn can_tick(&self) -> bool {
        self.blocked.is_none()
    }
}

/// What this computer's file said when the preview was made: the stamp of its text. `apply` asks it again under the lock.
pub fn stamp(text: Option<&str>) -> String {
    text.map_or_else(|| "absent".to_string(), |text| crate::sha256::hex(text.as_bytes()))
}

#[derive(Clone, Debug)]
pub struct Preview {
    pub from: Platform,
    pub here: Platform,
    pub rows: Vec<Row>,
    /// How many of the values in the file this computer has already.
    pub same: usize,
    /// What the file has that is not taken, and why.
    pub unsupported: Vec<Left>,
    keys: KeysConfig,
    dest: toml::Table,
    base: String,
}

impl Preview {
    /// The rows for `doc` against the text of this computer's file (none when there is no file yet), and the families of font that this computer has where that is known. An error is the words for a
    /// person: this computer's own file has a mistake, so nothing may be changed in it until that is put right.
    pub fn build(doc: &Document, dest: Option<&str>, installed_fonts: Option<&[String]>) -> Result<Preview, String> {
        let here = Platform::here();
        let text = dest.unwrap_or_default();
        let table: toml::Table = toml::from_str(text.strip_prefix('\u{feff}').unwrap_or(text)).map_err(|error| unreadable(text, &error))?;
        let (config, _) = Config::parse_keeping_the_good_keys(text.strip_prefix('\u{feff}').unwrap_or(text)).map_err(|error| unreadable(text, &error))?;
        let mut preview = Preview { from: doc.from, here, rows: Vec::new(), same: 0, unsupported: doc.unsupported.clone(), keys: config.keys, dest: table, base: stamp(dest) };
        for (field, value) in &doc.values {
            preview.add_setting(field, value, installed_fonts);
        }
        for entry in &doc.keys {
            preview.add_keys(entry.id, &entry.chords);
        }
        preview.settle_the_first_look();
        Ok(preview)
    }

    /// The rows of keys that come ticked are settled as a press on the whole part settles its rows, so that the first look and the press say the same of two rows that want one key: neither is ticked, each
    /// names the other, and the place of a row does not give the key to one of them. A row that comes without a tick, for a key that only comes by changing the modifier or for a font, is not one of them.
    fn settle_the_first_look(&mut self) {
        let offered: Vec<usize> = (0..self.rows.len()).filter(|&at| matches!(self.rows[at].what, What::Keys { .. }) && self.rows[at].ticked).collect();
        self.untick_the_rows_that_meet(offered);
        self.refresh();
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    fn add_setting(&mut self, field: &'static Field, value: &Value, installed: Option<&[String]>) {
        // A look is the same look in any case and under its older name: the file says it in the window's words, and so does this.
        let now = field.read(&self.dest).map(|now| if field.is_look() { super::allow::own_look_word(&now) } else { now });
        if now.as_ref().is_some_and(|now| same_value(now, value)) {
            self.same += 1;
            return;
        }
        let mut notes = Vec::new();
        if let (Value::String(name), Some(installed)) = (value, installed.filter(|_| field.id == "font_family")) {
            if crate::termfont::installed_name(name, installed).is_none() {
                notes.push(tr_f!("This computer does not have a font named {name}, so the Terminal would use another", name = name));
            }
        }
        let ticked = notes.is_empty();
        self.rows.push(Row {
            section: field.section,
            title: tr!(crate::os_words::system_words(field.title)).to_string(),
            now: show(field, now.as_ref()),
            next: show(field, Some(value)),
            what: What::Setting { field, value: value.clone() },
            notes,
            blocked: None,
            meets: Vec::new(),
            left_with: Vec::new(),
            ticked,
        });
    }

    fn add_keys(&mut self, id: &'static str, chords: &[Portable]) {
        let Some(command) = table::row_of(id).filter(|command| command.rebindable) else {
            self.unsupported.push(Left { place: super::allow::Place::Named(super::allow::tidy(id)), why: super::allow::Why::NotCarried });
            return;
        };
        let now_tokens = edit::tokens_of(command, &self.keys);
        let incoming = incoming_of(chords, self.from, self.here);
        let wanted: Vec<Token> = incoming.iter().filter_map(|one| one.chord.clone()).map(Token::Chord).collect();
        if wanted.len() == incoming.len() && wanted == now_tokens {
            self.same += 1;
            return;
        }
        let mut notes = Vec::new();
        let mut blocked = None;
        let mut moves = false;
        for one in &incoming {
            let Some(chord) = &one.chord else {
                blocked.get_or_insert_with(|| tr!("This key cannot be pressed on this computer: it needs the Control key twice").to_string());
                continue;
            };
            if let Some(why) = refusal(self.here, chord) {
                blocked.get_or_insert_with(|| why.to_string());
            }
            let token = Token::Chord(chord.clone());
            notes.extend(edit::care(&token));
            notes.extend(reserved::care(&token));
            if one.portable.moves_a_modifier(self.from, self.here) {
                moves = true;
                notes.push(match self.here {
                    Platform::Windows => tr_f!("Command on a Mac is Control here: {was} becomes {now}", was = glyphs_there(&one.portable, self.from), now = chord.glyphs()),
                    Platform::Mac => tr_f!("Control on Windows is Command here: {was} becomes {now}", was = glyphs_there(&one.portable, self.from), now = chord.glyphs()),
                });
            }
        }
        let show_keys = |list: &[String]| if list.is_empty() { tr!("No key").to_string() } else { list.join(", ") };
        let now = show_keys(&now_tokens.iter().map(Token::glyphs).collect::<Vec<_>>());
        let next = show_keys(&incoming.iter().map(|one| one.chord.as_ref().map_or_else(|| one.portable.word(), Chord::glyphs)).collect::<Vec<_>>());
        let ticked = blocked.is_none() && !moves;
        self.rows.push(Row {
            section: Section::Keys,
            title: tr!(command.words).to_string(),
            now,
            next,
            what: What::Keys { command, incoming },
            notes,
            blocked,
            meets: Vec::new(),
            left_with: Vec::new(),
            ticked,
        });
    }

    /// The commands that already have a key that the row `at` would take, with every other row that is ticked applied: the keys of this computer's file and of those rows, in the words of the page.
    fn meets_of(&self, at: usize) -> Vec<String> {
        let What::Keys { command, incoming } = &self.rows[at].what else { return Vec::new() };
        let mut keys = self.keys.clone();
        for (_, other) in self.rows.iter().enumerate().filter(|(place, other)| *place != at && other.ticked) {
            if let What::Keys { command, incoming } = &other.what {
                keys.rows.insert(command.id.to_string(), words_of(incoming));
            }
        }
        let mut found: Vec<String> = Vec::new();
        let mut say = |title: String| {
            if !found.contains(&title) {
                found.push(title);
            }
        };
        for chord in incoming.iter().filter_map(|one| one.chord.clone()) {
            for holder in conflict::holders_of(&keys, command, &Token::Chord(chord)) {
                say(tr!(holder.row.words).to_string());
            }
        }
        keys.rows.insert(command.id.to_string(), words_of(incoming));
        if edit::send_clashes(&keys).iter().any(|(_, row, _)| row.id == command.id) {
            say(tr!("One of your Send keys").to_string());
        }
        found
    }

    /// Takes the tick off every row that would meet a key, and says which commands it would meet: after a tick is given or taken away. A row that has none in its way, and that a press on its whole part left
    /// with rows that want one of its keys, names the commands of those instead.
    fn refresh(&mut self) {
        loop {
            let mut changed = false;
            for at in 0..self.rows.len() {
                if !matches!(self.rows[at].what, What::Keys { .. }) {
                    continue;
                }
                let meets = self.meets_of(at);
                if self.rows[at].ticked && !meets.is_empty() {
                    self.rows[at].ticked = false;
                    changed = true;
                }
                self.rows[at].meets = meets;
            }
            if !changed {
                break;
            }
        }
        for at in 0..self.rows.len() {
            let row = &self.rows[at];
            if !row.ticked && row.meets.is_empty() && !row.left_with.is_empty() {
                self.rows[at].meets = self.titles_of(&self.rows[at].left_with);
            }
        }
    }

    /// Ticks or unticks the row `at`. A row that cannot be applied, or that would meet a key that something has, stays unticked. A tick given or taken away is the person's word on the row and on the rows that a
    /// press on its whole part left with it, so what the press said of them is not said any more.
    pub fn toggle(&mut self, at: usize) {
        let Some(row) = self.rows.get_mut(at) else { return };
        let was = row.ticked;
        if row.ticked {
            row.ticked = false;
        } else if row.can_tick() {
            row.ticked = true;
            if !self.meets_of(at).is_empty() {
                self.rows[at].ticked = false;
            }
        }
        if self.rows[at].ticked != was {
            self.release(at);
        }
        self.refresh();
    }

    /// Ticks every row of a section that can be, or unticks them all. Ticking all does not choose between rows: of two rows that want one key neither is ticked, whichever comes first, each names the other,
    /// and a row that was ticked before stays ticked, so that a key that a person gave a row is theirs.
    pub fn set_section(&mut self, section: Section, on: bool) {
        if on {
            self.tick_the_rows_that_meet_nothing(section);
        } else {
            for at in (0..self.rows.len()).filter(|&at| self.rows[at].section == section).collect::<Vec<_>>() {
                self.release(at);
                self.rows[at].ticked = false;
            }
        }
        self.refresh();
    }

    /// Whether the tick at the head of a part is on: something of the part is ticked, and each row of it that can be ticked is ticked or says what is in its way. A row that is kept out by a key that another
    /// command has, or that a press left for the person, does not turn the tick off, so a press on the tick clears the part. A part with no row that can be ticked is on.
    pub fn part_is_ticked(&self, section: Section) -> bool {
        let mut rows = self.rows.iter().filter(|row| row.section == section && row.can_tick()).peekable();
        rows.peek().is_none() || (self.rows.iter().any(|row| row.section == section && row.ticked) && rows.all(|row| row.ticked || !row.meets.is_empty()))
    }

    /// Takes back what a press on a whole part said of the row `at`, and of the rows that it was left with, who no longer say that the row wants a key that they want.
    fn release(&mut self, at: usize) {
        self.rows[at].left_with.clear();
        if let What::Keys { command, .. } = &self.rows[at].what {
            let id = command.id;
            for row in &mut self.rows {
                row.left_with.retain(|other| *other != id);
            }
        }
    }

    /// The titles of the rows for the commands `ids`, in that order.
    fn titles_of(&self, ids: &[&'static str]) -> Vec<String> {
        ids.iter().filter_map(|id| self.rows.iter().find(|row| matches!(&row.what, What::Keys { command, .. } if command.id == *id))).map(|row| row.title.clone()).collect()
    }

    /// The commands of the rows of keys that have these titles, in that order.
    fn commands_titled(&self, titles: &[String]) -> Vec<&'static str> {
        titles
            .iter()
            .filter_map(|title| self.rows.iter().find_map(|row| match &row.what {
                What::Keys { command, .. } if row.title == *title => Some(command.id),
                _ => None,
            }))
            .collect()
    }

    /// Ticks the rows of `section` that have no tick and can have one, then takes the tick back from the rows that meet a key (`untick_the_rows_that_meet`). A row that was ticked before stays ticked.
    fn tick_the_rows_that_meet_nothing(&mut self, section: Section) {
        let offered: Vec<usize> = (0..self.rows.len()).filter(|&at| self.rows[at].section == section && !self.rows[at].ticked && self.rows[at].can_tick()).collect();
        for &at in &offered {
            self.release(at);
            self.rows[at].ticked = true;
        }
        self.untick_the_rows_that_meet(offered);
    }

    /// Takes the tick back from the rows of `offered`, all of which are ticked, that meet a key. A row that meets the same command whether the rows of `offered` are ticked or not (a key of this computer's
    /// file or of a row that was ticked before, a Send key) can never be ticked, and goes first with every other such row; the rows that were only in its way stay ticked. When there is no such row, the rows
    /// that meet are in each other's way and go together, so that the place of a row does not decide which of two gets the key; each of them is left with the commands of the rows that it was in the way of,
    /// and says them (`refresh`).
    fn untick_the_rows_that_meet(&mut self, mut offered: Vec<usize>) {
        loop {
            let met: Vec<(usize, Vec<String>)> = offered.iter().map(|&at| (at, self.meets_of(at))).filter(|(_, meets)| !meets.is_empty()).collect();
            if met.is_empty() {
                break;
            }
            let mut never: Vec<usize> = Vec::new();
            for (at, meets) in &met {
                if self.meets_with_none_of(*at, &offered).iter().any(|title| meets.contains(title)) {
                    never.push(*at);
                }
            }
            let together = never.is_empty();
            let left: Vec<usize> = if together { met.iter().map(|(at, _)| *at).collect() } else { never };
            if together {
                for (at, meets) in &met {
                    self.rows[*at].left_with = self.commands_titled(meets);
                }
            }
            for &at in &left {
                self.rows[at].ticked = false;
            }
            offered.retain(|at| !left.contains(at));
        }
    }

    /// What the row `at` would meet if none of the rows in `offered` were ticked. All of them are ticked when this is asked, and are again after.
    fn meets_with_none_of(&mut self, at: usize, offered: &[usize]) -> Vec<String> {
        for &other in offered {
            self.rows[other].ticked = false;
        }
        let meets = self.meets_of(at);
        for &other in offered {
            self.rows[other].ticked = true;
        }
        meets
    }

    /// The rows that are ticked.
    pub fn selected(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(|row| row.ticked)
    }

    pub fn ticked(&self) -> usize {
        self.selected().count()
    }

    /// What the ticked rows say to the writer of `config.toml`: the same changes that the Settings rows and the Keyboard page make, so that a value that arrives is the one a row would have left.
    pub fn changes(&self) -> Vec<Change> {
        let mut changes = Vec::new();
        for row in self.selected() {
            match &row.what {
                What::Setting { field, value } => changes.extend(field.changes(value)),
                What::Keys { command, incoming } => {
                    let tokens: Vec<Token> = incoming.iter().filter_map(|one| one.chord.clone()).map(Token::Chord).collect();
                    changes.push(match edit::stored(command, &self.keys, &tokens) {
                        Some(words) => Change::Set { table: "keys", key: command.id, value: Setting::List(words) },
                        None => Change::Unset { table: "keys", key: command.id },
                    });
                }
            }
        }
        changes
    }
}

/// The keys that a file gives a command, as the computer `here` says them, each key once. Command and Control of a Mac are the one Control of Windows, so two keys of a file can be one key there, and the
/// keymap reads a key that is said twice as one key (`edit::tokens_of`), as the Keyboard page leaves it (`edit::with`). Of two keys that come to the same one, the key that comes by changing the
/// modifier stays in the place of the first, so that the row says so and is not ticked for the person.
fn incoming_of(chords: &[Portable], from: Platform, here: Platform) -> Vec<Incoming> {
    let mut incoming: Vec<Incoming> = Vec::new();
    for portable in chords {
        let one = Incoming { portable: portable.clone(), chord: portable.on(here) };
        let held = one.chord.as_ref().and_then(|chord| incoming.iter().position(|had| had.chord.as_ref() == Some(chord)));
        match held {
            Some(at) if one.portable.moves_a_modifier(from, here) && !incoming[at].portable.moves_a_modifier(from, here) => incoming[at] = one,
            Some(_) => {}
            None => incoming.push(one),
        }
    }
    incoming
}

/// The words of a row of keys, as `config.toml` keeps them.
fn words_of(incoming: &[Incoming]) -> Vec<String> {
    incoming.iter().filter_map(|one| one.chord.as_ref()).map(Chord::unparse).collect()
}

/// A key as a person on the computer that wrote the file reads it.
fn glyphs_there(key: &Portable, from: Platform) -> String {
    match key.on(from) {
        Some(chord) if from.is_pc() => chord.pc_words(),
        Some(chord) => chord.mac_glyphs(),
        None => key.word(),
    }
}

/// Whether a chord cannot be a shortcut of the window on this computer, and why: the rules that the Keyboard page holds a recorded key to (`keymap::edit::hear`).
fn refusal(here: Platform, chord: &Chord) -> Option<&'static str> {
    if let Some(why) = windows_keeps::why(here.is_pc(), &chord.key, chord.mods) {
        return Some(why);
    }
    let mods = chord.mods;
    // Control with Alt and a character is the AltGr key typing it on a PC (rule 4 of `keymap/windows.rs`).
    if here.is_pc() && mods.ctrl && mods.alt && !mods.cmd && chord.is_char_key() {
        return Some(tr!("That key cannot be used for a shortcut"));
    }
    let function_key = chord.key.strip_prefix('f').is_some_and(|number| number.parse::<u8>().is_ok_and(|number| (1..=35).contains(&number)));
    if !mods.cmd && !mods.ctrl && !mods.alt && !function_key {
        return Some(tr!("A plain key goes to the program in the pane, so it cannot be a shortcut"));
    }
    None
}

/// Whether two values say the same: a whole number is the same whether the file wrote it as 14 or as 14.0.
fn same_value(now: &Value, next: &Value) -> bool {
    match (now, next) {
        (Value::Integer(a), Value::Float(b)) | (Value::Float(b), Value::Integer(a)) => (*a as f64 - b).abs() < 1e-9,
        (Value::Float(a), Value::Float(b)) => (a - b).abs() < 1e-9,
        _ => now == next,
    }
}

/// A value in the words of a row: a word of a choice with a capital, a switch as On or Off, a number as it is.
fn show(field: &Field, value: Option<&Value>) -> String {
    let Some(value) = value else { return tr!("Default").to_string() };
    match value {
        Value::Boolean(true) => tr!("On").to_string(),
        Value::Boolean(false) => tr!("Off").to_string(),
        Value::Integer(number) if field.id == "ui_scale" => format!("{number}%"),
        Value::Integer(number) => number.to_string(),
        Value::Float(number) => format!("{number}"),
        Value::String(name) if field.id == "font_family" => name.clone(),
        Value::String(word) if field.is_look() => match word.as_str() {
            "auto" => tr!("Auto").to_string(),
            _ => crate::theme::schemes::find(word).map_or_else(|| word.clone(), |scheme| scheme.name.to_string()),
        },
        Value::String(word) if field.id == "language" => match word.as_str() {
            "en" => tr!("English").to_string(),
            "ru" => tr!("Русский").to_string(),
            _ => tr!("Automatic").to_string(),
        },
        Value::String(word) => {
            let spaced = word.replace(['-', '_'], " ");
            let mut letters = spaced.chars();
            letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
        }
        _ => String::new(),
    }
}

fn unreadable(text: &str, error: &toml::de::Error) -> String {
    let line = error.span().map(|span| text.get(..span.start).unwrap_or_default().matches('\n').count() + 1);
    match line {
        Some(line) => tr_f!("Your settings file has a mistake at line {line}. Nothing is changed in it until that is put right", line = line),
        None => tr!("Your settings file has a mistake. Nothing is changed in it until that is put right").to_string(),
    }
}
