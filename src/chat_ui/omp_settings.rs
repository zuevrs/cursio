//! What the sheet of omp's settings knows, with no window: the ten tabs and how many settings each holds, the words of a row made
//! from the id of its setting, the search that goes through all the tabs, and each change as it stands (saving, saved, refused) with
//! the order in which changes are made.
//!
//! omp keeps its settings in one file, and every `omp config set` is a process of its own that writes it, so the changes of one sheet
//! are made one at a time: a second change waits behind the one that is saving. A change shows in its control at once, before omp has
//! answered, and goes back to what was there when omp refuses it. `Model` is all of that as plain data, so that it is tested without a
//! window; `sheet` draws it and runs the calls.

use crate::agents::Form;
use crate::omp_config::{self, Error, Kind, Saved, Setting};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::Path;

mod sheet;

pub(in crate::chat_ui) use sheet::Open;

/// omp's tabs in the order its own screen lists them, each with the name that is shown. `internal` is not one of them: omp's screen
/// does not show those settings, and neither does this sheet.
pub const TABS: [(&str, &str); 10] = [
    ("appearance", "Appearance"),
    ("context", "Context"),
    ("files", "Files"),
    ("interaction", "Interaction"),
    ("memory", "Memory"),
    ("model", "Model"),
    ("providers", "Providers"),
    ("shell", "Shell"),
    ("tasks", "Tasks"),
    ("tools", "Tools"),
];

/// What the Appearance tab says of itself: these settings are for omp's own screen, and a thread that Cursio draws does not look
/// like them.
pub const APPEARANCE_NOTE: &str = "These change omp in Terminal, not this Thread.";

thread_local! {
    /// The tab that the sheet of each form was last left on, for the rest of this run of the app: a Thread's, then a Terminal's. A window
    /// is one thread, so this is one list for the app, and it holds two words and no handle (a `static` of handles is wrong in tests).
    static LAST_TAB: RefCell<[Option<String>; 2]> = const { RefCell::new([None, None]) };
}

fn memory_of(form: Form) -> usize {
    match form {
        Form::Chat => 0,
        Form::Terminal => 1,
    }
}

/// The tab that the sheet of a form was last left on, when a tab was picked in one.
pub fn last_tab(form: Form) -> Option<String> {
    LAST_TAB.with(|tabs| tabs.borrow()[memory_of(form)].clone())
}

/// What a test starts from: no sheet was left on any tab.
#[cfg(test)]
pub fn forget_tabs() {
    LAST_TAB.with(|tabs| *tabs.borrow_mut() = [None, None]);
}

/// A tab was picked: the next sheet of this form begins on it.
pub fn remember_tab(form: Form, tab: &str) {
    LAST_TAB.with(|tabs| tabs.borrow_mut()[memory_of(form)] = Some(tab.to_string()));
}

/// The tab that a sheet begins on when none was picked before. Over a Thread it is Model, the settings that decide what the Thread talks
/// with; over omp's own screen it is the first of omp's tabs, Appearance, the settings of that screen.
pub fn first_tab(form: Form) -> &'static str {
    match form {
        Form::Chat => "model",
        Form::Terminal => TABS[0].0,
    }
}

/// The tab that a sheet over this form begins on: the one it was last left on, and else the first of its form.
pub fn start_tab(form: Form, last: Option<&str>) -> &str {
    last.unwrap_or(first_tab(form))
}

/// One tab of the list at the left of the sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub id: String,
    pub name: String,
    /// How many settings it holds, or, while there is a search, how many of them the search found.
    pub count: usize,
}

/// One row of the page: a setting, the words it is called by, and, while there is a search, the name of the tab it is in.
#[derive(Clone, Debug, PartialEq)]
pub struct Row<'a> {
    pub setting: &'a Setting,
    pub label: String,
    pub tab: Option<String>,
}

/// How the last change of a setting stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Idle,
    /// The value that is being written: the control shows it already.
    Saving(String),
    Saved,
    /// Why omp refused it, or why it was not asked: the control shows what was there before.
    Failed(String),
}

/// Which layer of omp's settings decides a setting although the file that was written has another value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Winner {
    Project,
    Overlay,
    Runtime,
    /// An environment variable, by its name (never its value).
    Env(String),
}

/// A call that is to be made: the setting as it was read, the text that is to be written, and whether it resets the setting to omp's default.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub setting: Setting,
    pub text: String,
    pub reset: bool,
}

/// What asking for a change came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// What is shown is what was asked for: nothing is written.
    Same,
    /// The value cannot be right: omp is not asked, and the reason is the row's.
    Refused(String),
    /// It shows in the control, and this call is to be made now.
    Start(Job),
    /// It shows in the control, and waits behind the call that is under way.
    Queued,
}

/// Where the settings are written, and when a thread has them, in words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PicksUp {
    /// A thread that is running watches the file (`omp --mode rpc`).
    Live,
    /// A thread that is running reads the file when it starts (`omp acp`).
    Next,
}

/// The settings of omp as the sheet shows them.
#[derive(Debug)]
pub struct Model {
    settings: Vec<Setting>,
    tab: String,
    query: String,
    changes: HashMap<String, Standing>,
    running: Option<Job>,
    waiting: VecDeque<Job>,
}

/// What is known of the changes of one setting.
#[derive(Clone, Debug)]
struct Standing {
    change: Change,
    winner: Option<Winner>,
}

impl Model {
    /// The settings as `omp_config::list` read them. The ones of the `internal` tab are left out, as omp's own screen leaves them out.
    pub fn new(settings: Vec<Setting>) -> Model {
        Model {
            settings: settings.into_iter().filter(|setting| setting.tab != "internal").collect(),
            tab: TABS[0].0.to_string(),
            query: String::new(),
            changes: HashMap::new(),
            running: None,
            waiting: VecDeque::new(),
        }
    }

    /// The tabs, in omp's order, with their counts. A tab that a later omp has and the list above does not comes after the ten, in
    /// the order it was met.
    pub fn tabs(&self) -> Vec<Tab> {
        let found = self.searching().then(|| self.found());
        let count = |tab: &str| match &found {
            Some(found) => found.iter().filter(|&&at| self.settings[at].tab == tab).count(),
            None => self.settings.iter().filter(|setting| setting.tab == tab).count(),
        };
        let mut tabs: Vec<Tab> = TABS.iter().map(|(id, name)| Tab { id: id.to_string(), name: name.to_string(), count: count(id) }).collect();
        for setting in &self.settings {
            if !tabs.iter().any(|tab| tab.id == setting.tab) {
                tabs.push(Tab { id: setting.tab.clone(), name: capitalised(&setting.tab), count: count(&setting.tab) });
            }
        }
        tabs
    }

    /// The id of the tab in front.
    pub fn tab(&self) -> &str {
        &self.tab
    }

    /// Puts a tab in front. A tab that is not there is not gone to.
    pub fn select(&mut self, tab: &str) {
        if self.tabs().iter().any(|known| known.id == tab) {
            self.tab = tab.to_string();
        }
    }

    /// Puts in front the tab that a sheet over `form` begins on (`start_tab`); a tab that this omp does not have is not begun on, and the
    /// first of the form is.
    pub fn begin(&mut self, form: Form, last: Option<&str>) {
        let wanted = start_tab(form, last);
        if self.tabs().iter().any(|known| known.id == wanted) {
            self.tab = wanted.to_string();
        } else {
            self.select(first_tab(form));
        }
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn search(&mut self, query: &str) {
        self.query = query.to_string();
    }

    /// Whether the words of a search are typed.
    pub fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// What the page lists: the tab in front, or, while there is a search, what it found in every tab, each naming its tab.
    pub fn rows(&self) -> Vec<Row<'_>> {
        if self.searching() {
            let tabs = self.tabs();
            return self
                .found()
                .into_iter()
                .map(|at| {
                    let setting = &self.settings[at];
                    let name = tabs.iter().find(|tab| tab.id == setting.tab).map(|tab| tab.name.clone());
                    Row { setting, label: label(&setting.id), tab: name }
                })
                .collect();
        }
        self.settings
            .iter()
            .filter(|setting| setting.tab == self.tab)
            .map(|setting| Row { setting, label: label(&setting.id), tab: None })
            .collect()
    }

    /// The settings that the words of the search ask for, best first: every word is in the id, the label or the description, and what has
    /// them all in its name (the id and the label) comes before what has some only in its description. Within the two, omp's order.
    fn found(&self) -> Vec<usize> {
        let words: Vec<String> = self.query.split_whitespace().map(str::to_lowercase).collect();
        let order = |tab: &str| TABS.iter().position(|(id, _)| *id == tab).unwrap_or(TABS.len());
        let mut hits: Vec<(u8, usize, usize)> = Vec::new();
        for (at, setting) in self.settings.iter().enumerate() {
            let name = format!("{} {}", setting.id, label(&setting.id)).to_lowercase();
            let description = setting.description.to_lowercase();
            if words.iter().all(|word| name.contains(word.as_str()) || description.contains(word.as_str())) {
                let tier = u8::from(!words.iter().all(|word| name.contains(word.as_str())));
                hits.push((tier, order(&setting.tab), at));
            }
        }
        hits.sort();
        hits.into_iter().map(|(_, _, at)| at).collect()
    }

    pub fn setting(&self, id: &str) -> Option<&Setting> {
        self.settings.iter().find(|setting| setting.id == id)
    }

    /// What the control of a setting shows: what is being written, or else what was read.
    pub fn text(&self, id: &str) -> String {
        if let Some(Standing { change: Change::Saving(text), .. }) = self.changes.get(id) {
            return text.clone();
        }
        self.setting(id).map(text_of).unwrap_or_default()
    }

    pub fn is_on(&self, id: &str) -> bool {
        self.text(id) == "true"
    }

    pub fn change(&self, id: &str) -> &Change {
        static IDLE: Change = Change::Idle;
        self.changes.get(id).map_or(&IDLE, |standing| &standing.change)
    }

    pub fn winner(&self, id: &str) -> Option<&Winner> {
        self.changes.get(id).and_then(|standing| standing.winner.as_ref())
    }

    /// Whether a call is under way or waits.
    pub fn busy(&self) -> bool {
        self.running.is_some() || !self.waiting.is_empty()
    }

    fn stand(&mut self, id: &str) -> &mut Standing {
        self.changes.entry(id.to_string()).or_insert(Standing { change: Change::Idle, winner: None })
    }

    /// Asks for a setting to be `text`. The control shows it from now on; the call that writes it is made at once when none is under
    /// way, and after the ones that are when one is. A value that cannot be right is refused here and omp is not asked.
    pub fn request(&mut self, id: &str, text: &str) -> Request {
        let Some(setting) = self.setting(id).cloned() else {
            return Request::Refused(format!("Unknown setting: {id}"));
        };
        if setting.kind == Kind::Text && !setting.redacted && text.is_empty() && !self.text(id).is_empty() {
            let job = Job { setting, text: String::new(), reset: true };
            self.stand(id).change = Change::Saving(String::new());
            return if self.running.is_some() {
                self.waiting.retain(|queued| queued.setting.id != id);
                self.waiting.push_back(job);
                Request::Queued
            } else {
                self.running = Some(job.clone());
                Request::Start(job)
            };
        }
        let checked = match omp_config::check_value(&setting, text) {
            Ok(checked) => normalised(&setting.kind, &checked),
            Err(error) => {
                let why = failure(&error);
                self.stand(id).change = Change::Failed(why.clone());
                return Request::Refused(why);
            }
        };
        if same(&setting.kind, &self.text(id), &checked) {
            return Request::Same;
        }
        let job = Job { setting, text: checked.clone(), reset: false };
        self.stand(id).change = Change::Saving(checked);
        if self.running.is_some() {
            // Two changes of one setting that wait are one: the last is what is wanted.
            self.waiting.retain(|queued| queued.setting.id != id);
            self.waiting.push_back(job);
            Request::Queued
        } else {
            self.running = Some(job.clone());
            Request::Start(job)
        }
    }

    /// What omp answered to the call that was under way. A change that was saved is what is read from now on; one that was refused is
    /// said, and the control goes back to what was read (unless a newer change of the same setting is waiting: the control shows that
    /// one, and what became of the old one is no longer news). The next call, when one waits, is to be made now.
    pub fn finished(&mut self, outcome: Result<Saved, Error>) -> Option<Job> {
        let job = self.running.take()?;
        let id = job.setting.id.clone();
        let newer = self.waiting.iter().any(|queued| queued.setting.id == id);
        match outcome {
            Ok(saved) => {
                let value = if job.reset {
                    saved.value.clone()
                } else {
                    Some(saved.value.clone().unwrap_or_else(|| value_from(&job.setting.kind, &job.text)))
                };
                if let Some(setting) = self.settings.iter_mut().find(|setting| setting.id == id) {
                    setting.value = value;
                }
                let standing = self.stand(&id);
                standing.winner = saved.overridden_by.as_deref().map(Winner::named);
                if !newer {
                    standing.change = Change::Saved;
                }
            }
            Err(error) => {
                if !newer {
                    self.stand(&id).change = Change::Failed(failure(&error));
                }
            }
        }
        self.running = self.waiting.pop_front();
        self.running.clone()
    }

    /// A change that was saved is let be: it is no longer said.
    pub fn settle(&mut self, id: &str) {
        if let Some(standing) = self.changes.get_mut(id)
            && standing.change == Change::Saved
        {
            standing.change = Change::Idle;
        }
    }

    /// A refusal that was said is let be: it was said of what was typed before, or what was typed is let go of.
    pub fn forget(&mut self, id: &str) {
        if let Some(standing) = self.changes.get_mut(id)
            && matches!(standing.change, Change::Failed(_))
        {
            standing.change = Change::Idle;
        }
    }
}

/// The first letter of a word in capitals.
fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}

/// The words of one part of an id: it is split where a capital begins (`contextLine`, `HTTPServer`, `V2Enabled`) and at dashes and
/// underscores. An acronym that the id writes in capitals is kept whole, with the `s` that makes it plural (`URLs`).
fn words_of(part: &str) -> Vec<String> {
    let letters: Vec<char> = part.chars().collect();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    for (at, &letter) in letters.iter().enumerate() {
        if letter == '-' || letter == '_' || letter.is_whitespace() {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            continue;
        }
        let before = at.checked_sub(1).map(|before| letters[before]);
        let after = letters.get(at + 1).copied();
        let begins = letter.is_uppercase()
            && before.is_some_and(|before| {
                before.is_lowercase()
                    || before.is_ascii_digit()
                    || (before.is_uppercase()
                        && after.is_some_and(char::is_lowercase)
                        && !(after == Some('s') && letters.get(at + 2).is_none_or(|next| !next.is_lowercase())))
            });
        if begins && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        word.push(letter);
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// The words of a row, from the id of its setting: `statusLine.contextLine` is "Status line › Context line". Each part of the id is a
/// phrase of its own (the first of its words in capitals, the rest as they are said), and the parts are joined by a ›.
pub fn label(id: &str) -> String {
    id.split('.')
        .map(|part| {
            let words = words_of(part);
            let said: Vec<String> = words
                .iter()
                .enumerate()
                .map(|(at, word)| {
                    let acronym = word.chars().count() >= 2 && word.chars().take(2).all(|letter| letter.is_uppercase() || letter.is_ascii_digit());
                    if acronym {
                        word.clone()
                    } else if at == 0 {
                        capitalised(&word.to_lowercase())
                    } else {
                        word.to_lowercase()
                    }
                })
                .collect();
            said.join(" ")
        })
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" \u{203a} ")
}

/// What a setting holds, as the text that is typed for it: a switch is `true` or `false`, a setting that is not set is nothing.
pub fn text_of(setting: &Setting) -> String {
    match (&setting.kind, &setting.value) {
        (Kind::Bool, Some(Value::Bool(on))) => on.to_string(),
        (Kind::Bool, _) => "false".to_string(),
        (_, Some(Value::String(text))) => text.clone(),
        (_, Some(Value::Number(number))) => number.to_string(),
        (_, Some(Value::Bool(on))) => on.to_string(),
        _ => String::new(),
    }
}

/// A switch is `true` or `false` here, whichever word of omp's was typed.
fn normalised(kind: &Kind, checked: &str) -> String {
    match kind {
        Kind::Bool => if matches!(checked, "true" | "yes" | "on" | "1") { "true" } else { "false" }.to_string(),
        _ => checked.to_string(),
    }
}

/// Whether what is shown is what is asked for: a number is a number (`0.80` is `0.8`), the rest is the same text.
fn same(kind: &Kind, shown: &str, asked: &str) -> bool {
    match kind {
        Kind::Number => matches!((shown.trim().parse::<f64>(), asked.trim().parse::<f64>()), (Ok(shown), Ok(asked)) if shown == asked),
        _ => shown == asked,
    }
}

/// The value that a text is, for a setting of this kind, where omp's answer gave none.
fn value_from(kind: &Kind, text: &str) -> Value {
    match kind {
        Kind::Bool => Value::Bool(text == "true"),
        Kind::Number => text
            .trim()
            .parse::<i64>()
            .map(Value::from)
            .ok()
            .or_else(|| text.trim().parse::<f64>().ok().and_then(serde_json::Number::from_f64).map(Value::Number))
            .unwrap_or(Value::Null),
        _ => Value::String(text.to_string()),
    }
}

impl Winner {
    /// What `omp config set` said decides: a layer by its name, or else the name of an environment variable.
    pub fn named(text: &str) -> Winner {
        match text.trim() {
            "project" => Winner::Project,
            "overlay" => Winner::Overlay,
            "runtime" => Winner::Runtime,
            name => Winner::Env(name.to_string()),
        }
    }

    /// What the line under the row says: who decides, and for an environment variable its name, never what it holds.
    pub fn words(&self) -> String {
        match self {
            Winner::Project => "This project's settings win here".to_string(),
            Winner::Overlay => "An overlay of omp's settings wins here".to_string(),
            Winner::Runtime => "A value given to this run of omp wins here".to_string(),
            Winner::Env(name) => format!("An environment variable decides this one: {name}"),
        }
    }
}

/// The first line of what failed, with words in it, and without the "Error:" that a program puts before it: the colour of the line says it.
fn first_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    match line.get(..6) {
        Some(head) if head.eq_ignore_ascii_case("error:") => line[6..].trim_start().to_string(),
        _ => line.to_string(),
    }
}

/// What a refusal says under the row: omp's own words where it spoke (`Valid values: ...`), plain ones where it did not.
pub fn failure(error: &Error) -> String {
    match error {
        Error::Ssh(text) => format!("The computer did not answer: {}", first_line(text)),
        other => first_line(other.message()),
    }
}

/// What a place that could not be read says, and why: the sentence, and the reason in the words of what failed.
pub fn read_failed(error: &Error, machine: Option<&str>) -> (String, String) {
    let what = match error {
        Error::NoOmp(_) => "omp was not found".to_string(),
        Error::Ssh(_) => format!("{} did not answer", machine.unwrap_or("The computer")),
        Error::Timeout(_) => "omp took too long to answer".to_string(),
        _ => "omp's settings could not be read".to_string(),
    };
    (what, first_line(error.message()))
}

/// The line at the foot of the sheet: where the settings are written, on which computer, and when a thread has them. The folder is
/// the profile's when the thread runs under an account, and omp's own otherwise.
pub fn foot(profile: Option<&Path>, home: Option<&Path>, machine: Option<&str>, picks_up: PicksUp) -> String {
    let folder = match profile {
        Some(dir) => match home.and_then(|home| dir.strip_prefix(home).ok()) {
            Some(rest) => format!("~/{}", rest.display()),
            None => dir.display().to_string(),
        },
        None => "~/.omp/agent".to_string(),
    };
    let when = match picks_up {
        PicksUp::Live => "at once",
        PicksUp::Next => "from the next Thread",
    };
    format!("Saved in {folder} on {}; a running Thread picks changes up {when}", machine.unwrap_or("this computer"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn setting(id: &str, tab: &str, kind: Kind, value: Option<Value>, description: &str) -> Setting {
        Setting { id: id.to_string(), tab: tab.to_string(), kind, value, redacted: false, description: description.to_string() }
    }

    fn switch(id: &str, tab: &str, on: bool, description: &str) -> Setting {
        setting(id, tab, Kind::Bool, Some(json!(on)), description)
    }

    fn choice(id: &str, tab: &str, now: &str, all: &[&str], description: &str) -> Setting {
        setting(id, tab, Kind::Choice(all.iter().map(|word| word.to_string()).collect()), Some(json!(now)), description)
    }

    fn number(id: &str, tab: &str, now: f64, description: &str) -> Setting {
        setting(id, tab, Kind::Number, Some(json!(now)), description)
    }

    /// A few settings in several tabs, in the order omp lists them.
    fn sample() -> Vec<Setting> {
        vec![
            switch("colorBlindMode", "appearance", false, "Use blue instead of green for diff additions"),
            choice("symbolPreset", "appearance", "unicode", &["unicode", "nerd", "ascii"], "Icon and symbol style preset"),
            setting("statusLine.contextLine", "appearance", Kind::Bool, Some(json!(true)), "Show the context line in the status line"),
            switch("autoCompact", "context", true, "Automatically compact context when threshold is reached"),
            number("compactThreshold", "context", 0.8, "Context usage threshold fraction"),
            switch("fuzzy.enabled", "files", true, "Enable fuzzy file path matching"),
            switch("hindsight.enabled", "memory", false, "Enable Hindsight memory integration"),
            number("shell.timeout", "shell", 120.0, "Default shell command timeout in seconds"),
            setting("shell.customPath", "shell", Kind::Text, None, "Custom shell executable path"),
            switch("todo.enabled", "tasks", true, "Enable task list tracking"),
            choice("edit.mode", "tools", "replace", &["replace", "patch", "hashline", "vim", "apply", "diff"], "Default file editing mode"),
        ]
    }

    fn model() -> Model {
        Model::new(sample())
    }

    fn ids(rows: &[Row<'_>]) -> Vec<String> {
        rows.iter().map(|row| row.setting.id.clone()).collect()
    }

    fn saved(value: Value) -> Result<Saved, Error> {
        Ok(Saved { value: Some(value), overridden_by: None })
    }

    #[test]
    fn the_ten_tabs_come_in_the_order_omp_lists_them_with_what_each_holds() {
        let tabs = model().tabs();
        let names: Vec<&str> = tabs.iter().map(|tab| tab.name.as_str()).collect();
        assert_eq!(names, ["Appearance", "Context", "Files", "Interaction", "Memory", "Model", "Providers", "Shell", "Tasks", "Tools"]);
        let counts: Vec<usize> = tabs.iter().map(|tab| tab.count).collect();
        assert_eq!(counts, [3, 2, 1, 0, 1, 0, 0, 2, 1, 1]);
        assert_eq!(tabs[0].id, "appearance");
        // A model that was not begun on a form has the first of the ten in front; a sheet begins it (`begin`, below): a Thread's on Model.
        assert_eq!(model().tab(), "appearance", "the first tab is in front of a model that was not begun");
    }

    #[test]
    fn a_sheet_over_a_thread_begins_on_model_and_one_over_omps_own_screen_on_appearance() {
        assert_eq!(first_tab(Form::Chat), "model");
        assert_eq!(first_tab(Form::Terminal), "appearance");
        assert_eq!(start_tab(Form::Chat, None), "model");
        assert_eq!(start_tab(Form::Terminal, None), "appearance");
        let (mut over_thread, mut over_screen) = (model(), model());
        over_thread.begin(Form::Chat, None);
        over_screen.begin(Form::Terminal, None);
        assert_eq!((over_thread.tab(), over_screen.tab()), ("model", "appearance"));
        // The order of the tabs is omp's, whichever is in front.
        let ids = |model: &Model| model.tabs().into_iter().map(|tab| tab.id).collect::<Vec<_>>();
        assert_eq!(ids(&over_thread), ids(&over_screen));
        assert_eq!(ids(&over_thread)[..3], ["appearance", "context", "files"]);
    }

    #[test]
    fn the_tab_that_was_picked_last_is_where_the_next_sheet_of_that_form_begins() {
        forget_tabs();
        assert_eq!(last_tab(Form::Chat), None);
        remember_tab(Form::Chat, "shell");
        assert_eq!(last_tab(Form::Chat).as_deref(), Some("shell"));
        assert_eq!(last_tab(Form::Terminal), None, "a pick in a Thread's sheet is not a Terminal's");
        let mut next = model();
        next.begin(Form::Chat, last_tab(Form::Chat).as_deref());
        assert_eq!(next.tab(), "shell");
        let mut over_screen = model();
        over_screen.begin(Form::Terminal, last_tab(Form::Terminal).as_deref());
        assert_eq!(over_screen.tab(), "appearance");
        remember_tab(Form::Chat, "tools");
        assert_eq!(last_tab(Form::Chat).as_deref(), Some("tools"), "the last pick is the one that is kept");
        forget_tabs();
    }

    #[test]
    fn a_remembered_tab_that_this_omp_does_not_have_gives_way_to_the_first_of_the_form() {
        let mut thread = model();
        thread.begin(Form::Chat, Some("plugins"));
        assert_eq!(thread.tab(), "model");
        let mut screen = model();
        screen.begin(Form::Terminal, Some("plugins"));
        assert_eq!(screen.tab(), "appearance");
        // A tab that a later omp has, and the list of ten does not, is begun on when it was the last.
        let mut settings = sample();
        settings.push(switch("somethingNew", "extras", true, "A tab of a later omp"));
        let mut later = Model::new(settings);
        later.begin(Form::Chat, Some("extras"));
        assert_eq!(later.tab(), "extras");
    }

    #[test]
    fn a_tab_that_omp_has_and_this_list_does_not_comes_after_the_ten_and_internal_is_never_shown() {
        let mut settings = sample();
        settings.push(switch("somethingNew", "extras", true, "A tab of a later omp"));
        settings.push(switch("compaction.enabled", "internal", true, "Internal compaction toggle"));
        let model = Model::new(settings);
        let tabs = model.tabs();
        assert_eq!(tabs.len(), 11);
        assert_eq!((tabs[10].id.as_str(), tabs[10].name.as_str(), tabs[10].count), ("extras", "Extras", 1));
        assert!(model.setting("compaction.enabled").is_none(), "an internal setting is not kept");
    }

    #[test]
    fn the_page_lists_the_tab_in_front_in_omps_order() {
        let mut model = model();
        assert_eq!(ids(&model.rows()), ["colorBlindMode", "symbolPreset", "statusLine.contextLine"]);
        model.select("shell");
        assert_eq!(ids(&model.rows()), ["shell.timeout", "shell.customPath"]);
        assert!(model.rows().iter().all(|row| row.tab.is_none()), "a tab does not name itself on its own rows");
        model.select("no-such-tab");
        assert_eq!(model.tab(), "shell", "a tab that is not there is not gone to");
    }

    #[test]
    fn a_label_is_made_of_the_id_split_at_the_dots_and_the_capitals() {
        assert_eq!(label("statusLine.contextLine"), "Status line › Context line");
        assert_eq!(label("colorBlindMode"), "Color blind mode");
        assert_eq!(label("theme.dark"), "Theme › Dark");
        assert_eq!(label("notifications.Sound"), "Notifications › Sound");
        assert_eq!(label("autoCompact"), "Auto compact");
        assert_eq!(label(""), "");
    }

    #[test]
    fn a_label_splits_at_dashes_and_underscores_and_keeps_what_is_written_in_capitals() {
        assert_eq!(label("providers.openai-codex.codeModeDirectTools"), "Providers › Openai codex › Code mode direct tools");
        assert_eq!(label("web_search.enabled"), "Web search › Enabled");
        assert_eq!(label("compaction.remoteStreamingV2Enabled"), "Compaction › Remote streaming V2 enabled");
        assert_eq!(label("lsp.formatOnWrite"), "Lsp › Format on write");
        assert_eq!(label("images.maxURLs"), "Images › Max URLs");
    }

    #[test]
    fn a_search_needs_every_word_and_does_not_mind_the_case() {
        let mut model = model();
        model.search("COLOR blue");
        assert_eq!(ids(&model.rows()), ["colorBlindMode"]);
        model.search("color  zebra");
        assert!(model.rows().is_empty(), "every word is asked for");
        model.search("   ");
        assert!(!model.searching(), "spaces are no search");
        assert_eq!(model.rows().len(), 3, "and the tab in front is listed again");
    }

    #[test]
    fn a_search_goes_through_all_the_tabs_and_names_the_tab_of_each_hit() {
        let mut model = model();
        model.select("shell");
        model.search("enable");
        let rows = model.rows();
        let found: Vec<(String, String)> = rows.iter().map(|row| (row.setting.id.clone(), row.tab.clone().unwrap_or_default())).collect();
        assert_eq!(
            found,
            [
                ("fuzzy.enabled".to_string(), "Files".to_string()),
                ("hindsight.enabled".to_string(), "Memory".to_string()),
                ("todo.enabled".to_string(), "Tasks".to_string()),
            ],
            "the tab in front (Shell) does not narrow the search"
        );
    }

    #[test]
    fn a_search_finds_the_raw_id_and_the_words_of_the_label_and_the_description() {
        let mut model = model();
        model.search("statusline.contextline");
        assert_eq!(ids(&model.rows()), ["statusLine.contextLine"], "the id, as it is written");
        model.search("status line");
        assert_eq!(ids(&model.rows()), ["statusLine.contextLine"], "the words of the label");
        model.search("diff additions");
        assert_eq!(ids(&model.rows()), ["colorBlindMode"], "the description");
    }

    #[test]
    fn what_has_the_words_in_its_name_comes_before_what_has_them_only_in_its_description() {
        let mut model = Model::new(vec![
            switch("a.other", "files", true, "Works like the shell does"),
            switch("shell.enabled", "shell", true, "Whether it runs"),
            switch("b.other", "tools", true, "Starts a shell"),
        ]);
        model.search("shell");
        assert_eq!(ids(&model.rows()), ["shell.enabled", "a.other", "b.other"]);
    }

    #[test]
    fn the_counts_follow_the_search_and_nothing_found_leaves_no_row() {
        let mut model = model();
        model.search("enable");
        let counts: Vec<usize> = model.tabs().iter().map(|tab| tab.count).collect();
        assert_eq!(counts, [0, 0, 1, 0, 1, 0, 0, 0, 1, 0]);
        model.search("zzzz");
        assert!(model.rows().is_empty());
        assert!(model.tabs().iter().all(|tab| tab.count == 0));
        model.search("");
        assert_eq!(model.tabs()[0].count, 3, "the counts are all of them again");
    }

    #[test]
    fn a_change_shows_in_the_control_at_once_and_is_kept_when_omp_says_it_is_saved() {
        let mut model = model();
        let started = model.request("colorBlindMode", "true");
        assert!(matches!(&started, Request::Start(job) if job.text == "true" && job.setting.id == "colorBlindMode"), "{started:?}");
        assert!(model.is_on("colorBlindMode"), "shown before omp has answered");
        assert_eq!(model.change("colorBlindMode"), &Change::Saving("true".to_string()));
        assert!(model.busy());
        assert_eq!(model.finished(saved(json!(true))), None);
        assert_eq!(model.change("colorBlindMode"), &Change::Saved);
        assert!(model.is_on("colorBlindMode"));
        assert_eq!(model.setting("colorBlindMode").and_then(|setting| setting.value.clone()), Some(json!(true)), "what was read is what omp saved");
        assert!(!model.busy());
        model.settle("colorBlindMode");
        assert_eq!(model.change("colorBlindMode"), &Change::Idle);
    }

    #[test]
    fn a_change_that_omp_refuses_goes_back_and_says_why_in_omps_words() {
        let mut model = model();
        assert!(matches!(model.request("symbolPreset", "ascii"), Request::Start(_)));
        assert_eq!(model.text("symbolPreset"), "ascii");
        let refused = Error::Invalid("Invalid value: ascii. Valid values: unicode, nerd".to_string());
        assert_eq!(model.finished(Err(refused)), None);
        assert_eq!(model.text("symbolPreset"), "unicode", "the control is back where it was");
        assert_eq!(model.change("symbolPreset"), &Change::Failed("Invalid value: ascii. Valid values: unicode, nerd".to_string()));
        assert!(!model.busy());
    }

    #[test]
    fn a_second_change_waits_behind_the_one_that_is_saving_and_goes_when_it_is_done() {
        let mut model = model();
        assert!(matches!(model.request("colorBlindMode", "true"), Request::Start(_)));
        assert_eq!(model.request("autoCompact", "false"), Request::Queued);
        assert!(!model.is_on("autoCompact"), "it shows at once, behind or not");
        assert_eq!(model.change("autoCompact"), &Change::Saving("false".to_string()));
        let next = model.finished(saved(json!(true)));
        assert!(matches!(&next, Some(job) if job.setting.id == "autoCompact" && job.text == "false"), "{next:?}");
        assert!(model.busy(), "the second one is under way now");
        assert_eq!(model.finished(saved(json!(false))), None);
        assert!(!model.busy());
        assert_eq!(model.change("autoCompact"), &Change::Saved);
    }

    #[test]
    fn what_waits_is_replaced_by_a_newer_change_of_the_same_setting() {
        let mut model = model();
        assert!(matches!(model.request("colorBlindMode", "true"), Request::Start(_)));
        assert_eq!(model.request("symbolPreset", "nerd"), Request::Queued);
        assert_eq!(model.request("symbolPreset", "ascii"), Request::Queued);
        let next = model.finished(saved(json!(true)));
        assert!(matches!(&next, Some(job) if job.text == "ascii"), "only the last of two waiting changes is made: {next:?}");
        assert_eq!(model.finished(saved(json!("ascii"))), None);
        assert!(!model.busy(), "nothing was left behind");
    }

    #[test]
    fn a_refusal_of_a_value_that_a_newer_change_has_replaced_is_not_said() {
        let mut model = model();
        assert!(matches!(model.request("symbolPreset", "nerd"), Request::Start(_)));
        assert_eq!(model.request("symbolPreset", "ascii"), Request::Queued);
        let next = model.finished(Err(Error::Failed("omp config exited with an error".to_string())));
        assert!(matches!(&next, Some(job) if job.text == "ascii"));
        assert_eq!(model.text("symbolPreset"), "ascii", "the control keeps what was asked for last");
        assert_eq!(model.change("symbolPreset"), &Change::Saving("ascii".to_string()));
    }

    #[test]
    fn a_value_that_cannot_be_right_is_refused_before_omp_is_asked() {
        let mut model = model();
        match model.request("compactThreshold", "lots") {
            Request::Refused(why) => assert!(why.contains("lots"), "{why}"),
            other => panic!("{other:?}"),
        }
        assert!(!model.busy(), "no call was made");
        assert!(matches!(model.change("compactThreshold"), Change::Failed(_)));
        assert_eq!(model.text("compactThreshold"), "0.8", "what is shown was never changed");
        assert!(matches!(model.request("symbolPreset", "braille"), Request::Refused(_)));
        assert!(matches!(model.request("shell.customPath", ""), Request::Refused(_)), "a string cannot be emptied here");
        assert!(matches!(model.request("no.such", "x"), Request::Refused(_)));
    }

    #[test]
    fn a_refusal_that_was_said_can_be_let_go_of_and_a_change_that_is_saving_stays() {
        let mut model = model();
        assert!(matches!(model.request("compactThreshold", "lots"), Request::Refused(_)));
        model.forget("compactThreshold");
        assert_eq!(model.change("compactThreshold"), &Change::Idle);
        assert!(matches!(model.request("symbolPreset", "nerd"), Request::Start(_)));
        model.forget("symbolPreset");
        assert_eq!(model.change("symbolPreset"), &Change::Saving("nerd".to_string()), "only a refusal is let go of");
        model.forget("no.such");
    }

    #[test]
    fn what_is_already_shown_is_not_written_again_and_a_number_is_compared_as_a_number() {
        let mut model = model();
        assert_eq!(model.request("symbolPreset", "unicode"), Request::Same);
        assert_eq!(model.request("autoCompact", "true"), Request::Same);
        assert_eq!(model.request("compactThreshold", "0.80"), Request::Same);
        assert_eq!(model.request("shell.timeout", "120.0"), Request::Same);
        assert!(!model.busy());
        assert_eq!(model.change("symbolPreset"), &Change::Idle);
        assert!(matches!(model.request("shell.timeout", "90"), Request::Start(_)));
        assert_eq!(model.text("shell.timeout"), "90");
    }

    #[test]
    fn what_a_number_comes_to_after_it_is_saved_is_what_omp_says() {
        let mut model = model();
        assert!(matches!(model.request("shell.timeout", "90"), Request::Start(_)));
        assert_eq!(model.finished(saved(json!(90))), None);
        assert_eq!(model.text("shell.timeout"), "90");
        assert_eq!(text_of(model.setting("compactThreshold").unwrap()), "0.8");
        assert_eq!(text_of(model.setting("shell.customPath").unwrap()), "", "a string that is not set is nothing");
        assert_eq!(text_of(model.setting("colorBlindMode").unwrap()), "false");
    }

    #[test]
    fn a_layer_that_wins_is_told_by_its_name_and_an_environment_variable_by_its_own_name_and_never_its_value() {
        assert_eq!(Winner::named("project"), Winner::Project);
        assert_eq!(Winner::named("overlay"), Winner::Overlay);
        assert_eq!(Winner::named("runtime"), Winner::Runtime);
        assert_eq!(Winner::named("PI_COLOR_BLIND"), Winner::Env("PI_COLOR_BLIND".to_string()));
        assert_eq!(Winner::Project.words(), "This project's settings win here");
        assert_eq!(Winner::Env("PI_COLOR_BLIND".to_string()).words(), "An environment variable decides this one: PI_COLOR_BLIND");
        let mut model = model();
        assert!(matches!(model.request("colorBlindMode", "true"), Request::Start(_)));
        model.finished(Ok(Saved { value: Some(json!(true)), overridden_by: Some("project".to_string()) }));
        assert_eq!(model.winner("colorBlindMode"), Some(&Winner::Project));
        assert!(matches!(model.request("colorBlindMode", "false"), Request::Start(_)));
        model.finished(saved(json!(false)));
        assert_eq!(model.winner("colorBlindMode"), None, "the next save that nothing overrides takes the line away");
    }

    #[test]
    fn a_refusal_is_in_omps_words_where_omp_spoke_and_in_plain_ones_where_it_did_not() {
        assert_eq!(failure(&Error::Invalid("Invalid value: x. Valid values: a, b".to_string())), "Invalid value: x. Valid values: a, b");
        assert_eq!(failure(&Error::Timeout("omp config did not finish within 20 seconds".to_string())), "omp config did not finish within 20 seconds");
        assert_eq!(failure(&Error::Ssh("ssh: connect to host build port 22: Operation timed out".to_string())), "The computer did not answer: ssh: connect to host build port 22: Operation timed out");
        assert_eq!(failure(&Error::Failed("one\ntwo".to_string())), "one", "the first line of what failed");
        assert_eq!(failure(&Error::Failed("Error: EACCES: permission denied".to_string())), "EACCES: permission denied", "without the Error: that omp puts first");
        assert_eq!(failure(&Error::Failed("error:no space".to_string())), "no space");
        assert_eq!(failure(&Error::Failed("Errors were found".to_string())), "Errors were found", "only a word that ends in a colon");
    }

    #[test]
    fn a_place_that_could_not_be_read_says_what_happened_and_why() {
        let (what, why) = read_failed(&Error::NoOmp("omp is not installed or was not found on PATH".to_string()), None);
        assert_eq!(what, "omp was not found");
        assert_eq!(why, "omp is not installed or was not found on PATH");
        assert_eq!(read_failed(&Error::Ssh("refused".to_string()), Some("build")).0, "build did not answer");
        assert_eq!(read_failed(&Error::Timeout("slow".to_string()), None).0, "omp took too long to answer");
        assert_eq!(read_failed(&Error::Format("no tabs".to_string()), None).0, "omp's settings could not be read");
    }

    #[test]
    fn the_foot_says_where_the_file_is_on_which_computer_and_when_a_thread_has_it() {
        let home = PathBuf::from("/Users/me");
        // Thread has its capital (fix6_thread_capital).
        assert_eq!(
            foot(None, Some(&home), None, PicksUp::Live),
            "Saved in ~/.omp/agent on this computer; a running Thread picks changes up at once"
        );
        assert_eq!(
            foot(None, Some(&home), None, PicksUp::Next),
            "Saved in ~/.omp/agent on this computer; a running Thread picks changes up from the next Thread"
        );
        assert_eq!(
            foot(Some(&PathBuf::from("/Users/me/.cursio/accounts/omp/team")), Some(&home), None, PicksUp::Next),
            "Saved in ~/.cursio/accounts/omp/team on this computer; a running Thread picks changes up from the next Thread"
        );
        assert_eq!(
            foot(None, Some(&home), Some("build-box"), PicksUp::Next),
            "Saved in ~/.omp/agent on build-box; a running Thread picks changes up from the next Thread"
        );
        assert_eq!(foot(Some(&PathBuf::from("/srv/omp")), None, None, PicksUp::Live), "Saved in /srv/omp on this computer; a running Thread picks changes up at once");
    }

    #[test]
    fn a_list_a_record_and_a_credential_are_listed_but_never_changed_here() {
        let mut hidden = setting("apiKey", "providers", Kind::Text, None, "A credential");
        hidden.redacted = true;
        let mut model = Model::new(vec![setting("contextFiles", "context", Kind::List, Some(json!([])), "Files"), hidden]);
        assert!(matches!(model.request("contextFiles", "x"), Request::Refused(_)));
        assert!(matches!(model.request("apiKey", "x"), Request::Refused(_)));
        assert!(!model.busy());
    }

    #[test]
    fn clearing_a_non_empty_text_setting_requests_a_reset_and_puts_back_its_default() {
        let mut settings = sample();
        settings.push(setting("theme.dark", "appearance", Kind::Text, Some(json!("gruvbox")), "Theme file for dark mode"));
        let mut model = Model::new(settings);
        let start = model.request("theme.dark", "");
        assert_eq!(
            start,
            Request::Start(Job {
                setting: Setting {
                    id: "theme.dark".into(),
                    tab: "appearance".into(),
                    kind: Kind::Text,
                    value: Some(json!("gruvbox")),
                    redacted: false,
                    description: "Theme file for dark mode".into(),
                },
                text: String::new(),
                reset: true,
            })
        );
        assert_eq!(model.change("theme.dark"), &Change::Saving(String::new()));
        assert_eq!(model.text("theme.dark"), "");

        let next = model.finished(Ok(Saved { value: Some(json!("dark")), overridden_by: None }));
        assert_eq!(next, None);
        assert_eq!(model.change("theme.dark"), &Change::Saved);
        assert_eq!(model.text("theme.dark"), "dark");
    }
}
