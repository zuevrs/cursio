//! Two filters of the search of Settings, asked for by the first word that is typed. `@changed` lists the settings of the general file that are not what the program does without them, and
//! `@project` lists what projects say for themselves, project by project, a project that says what the general settings say included (it still says it). Words after the filter narrow the
//! list by the same words that a search finds a row by.
//!
//! Nothing is kept for them: a list is made from the file and the config as they are when the filter is typed and when a new config is taken up (`SettingsView::show`), never while a frame is
//! drawn, so a restart makes the same list. A line goes to its row as every found row does (`go_to_row`), after the project that the line is about is chosen, and the card of its right
//! button holds the Reset of its row, which is the event that the row's own Reset sends: the tray of changes, its Undo and a failed write answer to it as they do there.
//!
//! What is listed is only what the tray of changes may hold (`changes::allowed`): preferences, never a program, a command, a credential or what an agent may do, so no value that could be a
//! secret is read, shown or looked through. A project's own list is the exception that holds: every setting a project may say (`config::project::ALLOWED`) is words, a number or an agent's name.

use super::project_overrides::{self, Own};
use super::visits::changes::{self, Moved, Scope as Saved, SettingId};
use super::*;
use crate::config::project::{self, Key};
use std::path::PathBuf;

/// The most letters of a value that a line says: a longer one (a list) is cut whole at a letter.
const VALUE_MOST: usize = 48;

/// The width of the card of a found row where it holds the Reset beside `Copy link`.
pub(super) const MENU_WIDE: f32 = 212.0;

/// A filter of the search, said as the first word of what is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Filter {
    /// `@changed`: the settings of the general file that are not what the program does without them.
    Changed,
    /// `@project`: what projects say for themselves.
    Project,
}

impl Filter {
    /// The words that ask for it in lower case, in English and in the window's language. Any beginning of one of them asks for it as well, so that the list is there while the word is typed.
    fn names(self) -> Vec<String> {
        let english: &[&str] = match self {
            Filter::Changed => &["changed", "modified"],
            Filter::Project => &["project", "projects", "overrides"],
        };
        let own = match self {
            Filter::Changed => tr!("changed"),
            Filter::Project => tr!("Project"),
        };
        english.iter().map(|word| (*word).to_string()).chain([own.to_lowercase()]).collect()
    }
}

/// What the first word of a search asks.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Asked<'a> {
    /// A filter, and what is typed after it, which narrows its list.
    Filter(Filter, &'a str),
    /// A bare `@`: the person is told which filters there are.
    Hint,
}

/// What a typed search asks of the filters. A word after `@` that no filter begins with is a search like any other (a row may be called by it), so nothing is taken from it.
pub(super) fn asked(query: &str) -> Option<Asked<'_>> {
    let rest = query.trim_start().strip_prefix('@')?;
    let (word, narrowing) = match rest.split_once(char::is_whitespace) {
        Some((word, tail)) => (word, tail.trim()),
        None => (rest, ""),
    };
    if word.is_empty() {
        return Some(Asked::Hint);
    }
    let word = word.to_lowercase();
    [Filter::Changed, Filter::Project].into_iter().find(|filter| filter.names().iter().any(|name| name.starts_with(&word))).map(|filter| Asked::Filter(filter, narrowing))
}

/// What the list says when it has nothing to show: that nothing differs, that no project says anything, or what the filters are; and for a word that narrowed the list, what a search says.
pub(super) fn nothing_said(query: &str) -> String {
    match asked(query) {
        Some(Asked::Filter(Filter::Changed, "")) => tr!("Nothing differs from the defaults").to_string(),
        Some(Asked::Filter(Filter::Project, "")) => tr!("No project says a setting of its own").to_string(),
        Some(Asked::Hint) => tr!("@changed lists what differs from the defaults, @project what projects say for themselves").to_string(),
        Some(Asked::Filter(_, narrowing)) => tr_f!("Nothing named \u{201c}{query}\u{201d}", query = narrowing),
        None => tr_f!("Nothing named \u{201c}{query}\u{201d}", query = query),
    }
}

/// What a line takes out of the file when its Reset is pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Reset {
    /// The keys of its row in the general file (`Pick::ResetRow`: the key, and the older keys that the row takes out with it).
    General(Vec<(&'static str, &'static str)>),
    /// The setting of the project whose table the file spells so.
    Project(String, Key),
}

/// The project that a line is about: chosen before the page opens, and the name that the line says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Chosen {
    folder: PathBuf,
    name: String,
}

/// What a line does besides going to its row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Aim {
    /// The project that is chosen before the page opens, where the line is a project's own.
    project: Option<Chosen>,
    /// What the Reset of the line takes out of the file, where one is offered.
    reset: Option<Reset>,
}

/// One line of a list: the row it goes to, what it says under the title, and what it does.
#[derive(Clone, Debug)]
struct Line {
    /// Where the row stands among the rows of the pages: the order of the list of `@changed`.
    at: usize,
    page: Page,
    title: &'static str,
    group: Option<&'static str>,
    /// What finds the line besides the title of its row: the words of the key, the project, and the synonyms of the row.
    words: String,
    detail: String,
    aim: Aim,
}

/// The list that the filter that is typed gives, made when it is asked for and again when a new config is taken up.
#[derive(Default)]
pub(super) struct Looked(Option<(Filter, Vec<Line>)>);

/// Where every row of the pages is: each title once, with the page that has it first, as a search tells them.
pub(super) struct Places(Vec<Place>);

pub(super) struct Place {
    page: Page,
    title: &'static str,
    group: Option<&'static str>,
    /// The English title as its letters (`changed::letters`): how a key is told to be a row's name.
    letters: String,
}

impl Places {
    pub(super) fn of(view: &SettingsView) -> Self {
        let mut rows: Vec<Place> = Vec::new();
        for page in Page::ALL {
            for (title, _, _, group) in view.searchable_of(page) {
                if !rows.iter().any(|known| known.title == title) {
                    rows.push(Place { page, title, group, letters: changed::letters(crate::i18n::source(title)) });
                }
            }
        }
        Places(rows)
    }

    /// The row that a setting of the general file is told on: the one that `rows_of_keys.tsv` says, and for a setting that has no line there the row that its name reads as. A setting that the table
    /// says no row writes has no place.
    pub(super) fn by_key(&self, table: &str, key: &str, name: &str) -> Option<usize> {
        match rows_of_keys::told(table, key) {
            Some(rows_of_keys::Told::On(english)) => self.by_title(english),
            Some(rows_of_keys::Told::Nowhere) => None,
            None => self.by_name(name),
        }
    }

    /// The row that a key's name reads as, by the rule that the strip of changes has for it (`SettingsView::row_title_of`): the one row that is called so, else the one whose name begins so.
    fn by_name(&self, name: &str) -> Option<usize> {
        let key = changed::letters(name);
        if key.is_empty() {
            return None;
        }
        let same: Vec<usize> = (0..self.0.len()).filter(|&at| self.0[at].letters == key).collect();
        let longer: Vec<usize> = (0..self.0.len()).filter(|&at| self.0[at].letters != key && self.0[at].letters.starts_with(&key)).collect();
        [same, longer].into_iter().find(|found| !found.is_empty()).filter(|found| found.len() == 1).map(|found| found[0])
    }

    /// The row whose English title is exactly this.
    pub(super) fn by_title(&self, english: &str) -> Option<usize> {
        (0..self.0.len()).find(|&at| crate::i18n::source(self.0[at].title) == english)
    }
}

/// A value as a line says it, cut at a letter where it is long.
fn short(words: &str) -> String {
    crate::graphemes::head(words, VALUE_MOST).to_string()
}

/// What `@changed` says under a row: what it is now and what it is without the file. A setting that the default file does not have says where it is set instead.
fn general_detail(moved: &Moved) -> String {
    let now = short(&changed::words_of(&Some(moved.now.clone())));
    match &moved.default {
        Some(default) => tr_f!("{now} (default {default})", now = now, default = short(&changed::words_of(&Some(default.clone())))),
        None => tr_f!("{now} (set in your file)", now = now),
    }
}

/// What `@project` says under a row: the project, what it says and what all projects say, or that it says the same (and stays when they change).
fn project_detail(own: &Own, name: &str, listed: bool) -> String {
    let (now, general) = (short(&own.now), short(&own.general));
    if !listed {
        return tr_f!("{project} (not among your projects): {now}", project = name, now = now);
    }
    if own.same {
        tr_f!("{project}: {now} (same as all projects)", project = name, now = now)
    } else {
        tr_f!("{project}: {now} (all projects: {general})", project = name, now = now, general = general)
    }
}

impl SettingsView {
    /// The list of a filter, made again when the filter is the one that is typed: the lists of the filter that is not typed are let go, so that a later one is made from the file as it is then.
    /// `again` makes it where it is held already (a new config was taken up). Called where an event comes in, never in a frame: the file is read here.
    pub(super) fn filters_look(&mut self, again: bool, cx: &mut Context<Self>) {
        let typed = self.search.read(cx).text().to_string();
        let Some(Asked::Filter(filter, _)) = asked(&typed) else {
            self.filters = Looked::default();
            return;
        };
        if !again && self.filters.0.as_ref().is_some_and(|(held, _)| *held == filter) {
            return;
        }
        let places = Places::of(self);
        let lines = match filter {
            Filter::Changed => self.changed_lines(&changed::settings_text(), &places),
            Filter::Project => self.project_lines(&places),
        };
        self.filters = Looked(Some((filter, lines)));
    }

    /// The settings of the general file that differ, each at the row that has it: a setting that no one row answers to is not listed (it has no place to go to), and two keys of one row are one line
    /// that resets both.
    fn changed_lines(&self, text: &str, places: &Places) -> Vec<Line> {
        let mut lines: Vec<Line> = Vec::new();
        for moved in changes::moved(text) {
            let name = changed::name_of(&moved.id);
            let Some(at) = places.by_key(moved.id.table, moved.id.key, &name) else { continue };
            let keys = reset_keys(moved.id.table, moved.id.key);
            if let Some(line) = lines.iter_mut().find(|line| line.at == at) {
                if let Some(Reset::General(held)) = &mut line.aim.reset {
                    held.extend(keys);
                }
                continue;
            }
            let place = &places.0[at];
            let words = format!("{name} {}", rows::synonyms_of(place.page, place.title)).trim().to_string();
            lines.push(Line {
                at,
                page: place.page,
                title: place.title,
                group: place.group,
                words,
                detail: general_detail(&moved),
                aim: Aim { project: None, reset: Some(Reset::General(keys)) },
            });
        }
        lines.sort_by_key(|line| line.at);
        lines
    }

    /// What every project says for itself, project by project in the order of the file. A project that the window does not list any more is a line that says so and goes nowhere.
    fn project_lines(&self, places: &Places) -> Vec<Line> {
        let mut lines = Vec::new();
        for own in project_overrides::own(&self.config) {
            let Some(at) = project_overrides::row_title(own.key).and_then(|english| places.by_title(english)) else { continue };
            let place = &places.0[at];
            let name = self.config.project_name(&own.folder);
            let listed = self.yours.choices.iter().any(|front| crate::os_fs::same_place(&front.root, &own.folder));
            let row = project::ALLOWED.into_iter().find(|row| row.key == own.key);
            let holds = row.is_some_and(|row| changes::may_hold(&SettingId { scope: Saved::Project(own.table.clone()), table: row.table, key: row.name }));
            let synonyms = rows::synonyms_of(place.page, place.title);
            lines.push(Line {
                at,
                page: place.page,
                title: place.title,
                group: place.group,
                words: format!("{name} {synonyms}").trim().to_string(),
                detail: project_detail(&own, &name, listed),
                aim: Aim { project: Some(Chosen { folder: own.folder.clone(), name }), reset: holds.then(|| Reset::Project(own.table.clone(), own.key)) },
            });
        }
        lines
    }

    /// What a search shows for what was typed: a filter's list, nothing for a bare `@`, and the rows that a search finds for anything else.
    pub(super) fn found_for(&self, query: &str) -> Vec<Found> {
        match asked(query) {
            Some(Asked::Filter(filter, narrowing)) => self.found_by_filter(filter, narrowing),
            Some(Asked::Hint) => Vec::new(),
            None => self.found_rows(query),
        }
    }

    /// The lines of a filter that go with the words after it, or all of them where there are none.
    fn found_by_filter(&self, filter: Filter, narrowing: &str) -> Vec<Found> {
        let Some((held, lines)) = &self.filters.0 else { return Vec::new() };
        if *held != filter {
            return Vec::new();
        }
        let found = |line: &Line, marks| Found {
            page: line.page,
            title: line.title,
            detail: SharedString::from(line.detail.clone()),
            marks,
            group: line.group,
            card: None,
            aim: Some(line.aim.clone()),
        };
        if narrowing.is_empty() {
            return lines.iter().map(|line| found(line, Vec::new())).collect();
        }
        let entries: Vec<settings_search::Entry> =
            lines.iter().map(|line| settings_search::Entry { page: line.page.title(), label: line.title, detail: &line.detail, keywords: &line.words }).collect();
        settings_search::rank(narrowing, &entries).into_iter().map(|hit| found(&lines[hit.index], hit.marks)).collect()
    }

    /// The choice of project that the line found as number `at` asks before its page opens: its own project for a project's line, `All projects` for a general line on a page that has the choice. False
    /// where the line cannot be gone to, because its project is not among the projects of the window any more: the line that says what went wrong is told, the search stays and no other project is
    /// taken in its place.
    pub(super) fn arrive_as_found(&mut self, at: usize, cx: &mut Context<Self>) -> bool {
        let Some(&(page, ..)) = self.results_shown.get(at) else { return true };
        match self.results_aim.get(at).cloned().flatten() {
            Some(Aim { project: Some(chosen), .. }) => {
                if !self.yours.choices.iter().any(|front| crate::os_fs::same_place(&front.root, &chosen.folder)) {
                    self.problem = Some(tr_f!("{project} is not among your projects, so there is no page to show it on", project = chosen.name));
                    cx.notify();
                    return false;
                }
                self.pick_scope_project(chosen.folder, cx);
            }
            Some(_) if page.has_project_rows() => self.choose_scope(project_scope::Scope::All, cx),
            _ => {}
        }
        true
    }

    /// The Reset of a found line, as the Reset of its row sends it: the row's keys go out of the file (or the project's setting out of its table), and what is written, answered and offered for Undo is
    /// what that Reset does where it stands on its page.
    fn reset_found(&mut self, reset: &Reset, cx: &mut Context<Self>) {
        self.problem = None;
        match reset {
            Reset::General(keys) => cx.emit(SettingsEvent::Pick(Pick::ResetRow(keys.clone()))),
            Reset::Project(table, key) => cx.emit(SettingsEvent::ResetForProject { folder: table.clone(), key: *key }),
        }
    }

    /// The line of the card of found row `n` that resets it, where the row is one of a list and a Reset is offered for it.
    pub(super) fn result_reset_line(&self, n: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let reset = self.results_aim.get(n)?.as_ref()?.reset.clone()?;
        let words = match &reset {
            Reset::General(_) => tr!("Reset to default"),
            Reset::Project(..) => tr!(project_scope::RESET_TO_GENERAL),
        };
        Some(self.result_menu_line("settings-result-reset", n, assets::UNDO, words.to_string(), move |this, cx| this.reset_found(&reset, cx), cx))
    }
}

/// The keys that the Reset of a row takes out of the file: the key and the older keys that its row takes out with it.
fn reset_keys(table: &'static str, key: &'static str) -> Vec<(&'static str, &'static str)> {
    let mut keys = vec![(table, key)];
    if let Some(entry) = crate::setting_cli::entries().iter().find(|entry| entry.table == table && entry.key == key) {
        keys.extend(crate::setting_cli::older_keys(entry).iter().copied());
    }
    keys
}
