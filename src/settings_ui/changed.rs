//! What this visit to Settings has changed, shown where a person can see it, and taken back from there.
//!
//! The list itself (`visits/changes.rs`) knows nothing of the window: for each preference that this visit changed it keeps the value the file had before the first change, and it answers an Undo
//! with the changes that put the preference back, or with the reason it will not. This is the window's side: a quiet strip under the page that says what was changed last and has `Undo` and
//! `Changed (N)`, the tray of the changes that opens over the strip, and what is said when an Undo is refused or a save does not go through.
//!
//! A change is told by the shell once the writer has taken it, with the text of the settings file around it (`SettingsView::saved`). An Undo asks the list what to write and sends it as
//! `SettingsEvent::Restore`, which the shell writes by the save that every change goes through and so tells `saved` like any other: the entry goes because its value is the same again. Nothing
//! here is written to a disk, the list is never part of what a window keeps for the next opening (`memory.rs`), and a window that is put away takes it with it.

use super::visits::changes::{Changes, Entry, Refused, Scope, SettingId};
use super::*;
use crate::config_edit::{Change, Setting};

/// How long what an Undo said stays under the page before the strip goes back to what was changed last.
const NOTE: std::time::Duration = std::time::Duration::from_secs(6);

/// What an Undo said, or what a refusal to said, with the name of the setting.
enum Note {
    /// It was put back.
    Undone(String),
    /// The file says something else than this visit left, so nothing was written over it.
    Kept(String),
    /// This visit has nothing to put back for it (it was put back already).
    Nothing(String),
    /// The save did not go through: the writer's own words.
    Failed(String, String),
}

impl Note {
    /// The sentence, and the colour of its words: a refusal is a warning, a save that failed is a fault, and what went well is quiet.
    fn words(&self, theme: &Theme) -> (String, Hsla) {
        match self {
            Note::Undone(name) => (tr_f!("Undone: {name}", name = name), theme.text_dim),
            Note::Kept(name) => (tr_f!("Not undone, the file says something else now: {name}", name = name), theme.warn),
            Note::Nothing(name) => (tr_f!("Nothing to undo: {name}", name = name), theme.text_dim),
            Note::Failed(name, why) => (tr_f!("{name} was not undone: {why}", name = name, why = why), theme.danger),
        }
    }
}

/// A press on one word of a choice that has been handed to the writer and is not told yet: the changes it asked for (so that it is told to the save that made exactly these) and the words that
/// the row shows for what it was and what it is now.
struct Pressed {
    changes: Vec<Change>,
    was: Option<String>,
    now: String,
}

/// What the row called the two values of a setting that a press changed: the first value of this visit and the last.
struct Said {
    was: Option<String>,
    now: String,
}

/// The window's side of the list of one visit.
#[derive(Default)]
pub(super) struct Visit {
    list: Changes,
    /// Whether the tray that lists the changes is open.
    open: bool,
    note: Option<Note>,
    /// The name of the setting that an Undo asked the shell to put back, until the shell answers (`saved`, or `fail` when the writer refused).
    undoing: Option<String>,
    /// The settings whose value is not the one this visit left: the file was changed since, by hand or by another window. Looked at when the tray opens and when the file is taken up while
    /// it is open, never while a frame is drawn.
    stale: Vec<SettingId>,
    /// What each listed setting is called, found once when it is first listed (`saved`): a frame does not walk the pages for it.
    titles: Vec<(SettingId, String)>,
    /// The press that is on its way to the writer, and what the rows called the values of the settings that presses changed (where a press was a word of a choice): a person reads
    /// `Off \u{2192} While agents work` where the file says `keep_awake = "while_working"`.
    pressed: Option<Pressed>,
    said: Vec<(SettingId, Said)>,
    _note_task: Option<Task<()>>,
}

impl Visit {
    /// The settings that the last save changed, which an Undo puts back together. Nothing while nothing is changed.
    fn latest(&self) -> Vec<&Entry> {
        let Some(save) = self.list.entries().iter().map(|entry| entry.save).max() else { return Vec::new() };
        self.list.entries().iter().filter(|entry| entry.save == save).collect()
    }

    /// Every change, the newest first.
    fn newest_first(&self) -> Vec<&Entry> {
        let mut all: Vec<&Entry> = self.list.entries().iter().collect();
        all.sort_by(|one, other| other.save.cmp(&one.save));
        all
    }

    /// The visit is over: nothing it listed or said is kept, and the next change is weighed against the file as it is then.
    fn forget(&mut self) {
        self.list.clear();
        self.open = false;
        self.note = None;
        self.undoing = None;
        self.stale.clear();
        self.titles.clear();
        self.pressed = None;
        self.said.clear();
        self._note_task = None;
    }
}

/// A text as its letters and digits in lower case: how a key and a title are told to be the same words.
pub(super) fn letters(text: &str) -> String {
    text.chars().filter(|ch| ch.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The words of a setting's name: its key as the file spells it, spelled out, with its table said where the key does not say it (`font` and `size`), and the few words that are letters
/// said as capitals (`UI scale`).
pub(super) fn name_of(id: &SettingId) -> String {
    let key = id.key.replace('_', " ");
    let table = id.table.replace('_', " ");
    let words = if table.is_empty() || key.starts_with(table.as_str()) { key } else { format!("{table} {key}") };
    let words: Vec<String> = words
        .split(' ')
        .map(|word| match word {
            "ui" | "p3" | "ssh" => word.to_uppercase(),
            other => other.to_string(),
        })
        .collect();
    let words = words.join(" ");
    let mut letters = words.chars();
    let first = letters.next();
    first.map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// What a value says in words: a switch is on or off, a key the file leaves out is the default.
pub(super) fn words_of(value: &Option<Setting>) -> String {
    match value {
        None => tr!("default").to_string(),
        Some(Setting::Bool(true)) => tr!("On").to_string(),
        Some(Setting::Bool(false)) => tr!("Off").to_string(),
        Some(Setting::Int(number)) => number.to_string(),
        Some(Setting::Float(number)) => number.to_string(),
        Some(Setting::Text(text)) if text.is_empty() => tr!("Empty").to_string(),
        // A word of the file that has an underscore in it (`while_working`) is read as two.
        Some(Setting::Text(text)) => text.replace('_', " "),
        Some(Setting::List(words)) if words.is_empty() => tr!("None").to_string(),
        Some(Setting::List(words)) => words.join(", "),
    }
}

/// The text of the settings file as it is now, empty where there is none: what an Undo is weighed against, so that nothing a hand or another window wrote since is written over.
#[cfg(not(test))]
pub(super) fn settings_text() -> String {
    crate::os_fs::read_text(&config::config_path()).unwrap_or_default()
}

#[cfg(test)]
thread_local! {
    /// What a test says the file holds (nothing where it says none).
    static FILE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// How many times the file was looked at, for the test that holds a frame to none.
    static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(super) fn settings_text() -> String {
    READS.with(|reads| reads.set(reads.get() + 1));
    FILE.with(|file| file.borrow().clone()).unwrap_or_default()
}

/// How many times the settings file was looked at since the test began.
#[cfg(test)]
pub(super) fn reads_made() -> usize {
    READS.with(std::cell::Cell::get)
}

/// A test says what the file holds, as the shell's save leaves it.
#[cfg(test)]
pub(super) fn set_test_file(text: Option<String>) {
    FILE.with(|file| *file.borrow_mut() = text);
}

impl SettingsView {
    /// The window is being put away: the visit ends, and a view that something still holds does not show what it did.
    pub(crate) fn leave_visit(&mut self, cx: &mut Context<Self>) {
        self.changed.forget();
        cx.notify();
    }

    /// The shell tells a save that went through: `before` and `after` are the text of the settings file around it, and `changes` what it made. Never for a save that failed, so the list always agrees
    /// with the file.
    pub fn saved(&mut self, before: &str, after: &str, changes: &[Change], cx: &mut Context<Self>) {
        self.voice_terms_saved(changes);
        let listed: Vec<SettingId> = self.changed.list.entries().iter().map(|entry| entry.id.clone()).collect();
        self.changed.list.confirmed(before, after, changes);
        self.note_said_words(&listed, changes);
        let unnamed: Vec<SettingId> =
            self.changed.list.entries().iter().map(|entry| entry.id.clone()).filter(|id| !self.changed.titles.iter().any(|(known, _)| known == id)).collect();
        for id in unnamed {
            let title = self.row_title_of(&id).map(str::to_string).unwrap_or_else(|| name_of(&id));
            self.changed.titles.push((id, title));
        }
        self.changed.note = None;
        self.changed._note_task = None;
        if let Some(name) = self.changed.undoing.take() {
            self.changed_say(Note::Undone(name), true, cx);
        }
        if self.changed.list.is_empty() {
            self.changed.open = false;
        }
        cx.notify();
    }

    /// A press on a word of a choice, with the words the row shows for what it was and what it is now: it is a `pick`, and the two words are kept for the save that writes exactly what it asked.
    pub(super) fn pick_said(&mut self, pick: Pick, was: Option<SharedString>, now: SharedString, cx: &mut Context<Self>) {
        self.changed.pressed = Some(Pressed { changes: pick.changes(), was: was.map(|words| words.to_string()), now: now.to_string() });
        self.pick(pick, cx);
    }

    /// What a save left of the words of the rows: a setting that is not listed any more has none, one that this press changed has the row's words (the first of the visit it keeps), and one that
    /// anything else changed (an Undo, a Reset) has none, so that its two values are told alike. `listed` are the settings that were listed before the save.
    fn note_said_words(&mut self, listed: &[SettingId], changes: &[Change]) {
        let pressed = self.changed.pressed.take();
        let now_listed: Vec<SettingId> = self.changed.list.entries().iter().map(|entry| entry.id.clone()).collect();
        self.changed.said.retain(|(id, _)| now_listed.contains(id));
        let ids: Vec<SettingId> = changes.iter().filter_map(SettingId::of).collect();
        let exact = pressed.as_ref().is_some_and(|pressed| pressed.changes == changes);
        for id in &ids {
            if !exact {
                self.changed.said.retain(|(known, _)| known != id);
            }
        }
        let (Some(pressed), true, [id]) = (pressed, exact, ids.as_slice()) else { return };
        if !now_listed.contains(id) {
            return;
        }
        match self.changed.said.iter_mut().find(|(known, _)| known == id) {
            Some((_, said)) => said.now = pressed.now,
            None if !listed.contains(id) => self.changed.said.push((id.clone(), Said { was: pressed.was, now: pressed.now })),
            None => {}
        }
    }

    /// The writer refused a save: an Undo that was waiting for it says so in the strip, as the page says it under its head (`fail`).
    pub(super) fn changed_failed(&mut self, why: &str, cx: &mut Context<Self>) {
        self.changed.pressed = None;
        if let Some(name) = self.changed.undoing.take() {
            self.changed_say(Note::Failed(name, why.to_string()), false, cx);
        }
    }

    /// An Undo that is not a row's of the list (the corrected words have their own) was not made because the file says something else than the change left: the strip says so as it does for a setting,
    /// `name` being what it was of.
    pub(super) fn changed_kept(&mut self, name: String, cx: &mut Context<Self>) {
        self.changed_say(Note::Kept(name), false, cx);
    }

    /// What an Undo says: for a short while where it went well, until the next thing that is done where it did not.
    fn changed_say(&mut self, note: Note, timed: bool, cx: &mut Context<Self>) {
        self.changed.note = Some(note);
        self.changed._note_task = timed.then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(NOTE).await;
                let _ = this.update(cx, |this, cx| {
                    this.changed.note = None;
                    cx.notify();
                });
            })
        });
        cx.notify();
    }

    /// The title of the row that a setting is changed from, in the words of the window, where its key reads as the English title of exactly one row (`keep_awake` is the row `Keep awake`, and
    /// `hide_private` the row `Hide private info`): a person is told the name of what they pressed, in their own language. A key that no row answers to goes by its own words (`name_of`).
    pub(super) fn row_title_of(&self, id: &SettingId) -> Option<&'static str> {
        let key = letters(&name_of(id));
        if key.is_empty() {
            return None;
        }
        let (mut same, mut longer): (Vec<&'static str>, Vec<&'static str>) = (Vec::new(), Vec::new());
        for page in Page::ALL {
            for (shown, ..) in self.searchable_of(page) {
                let english = letters(crate::i18n::source(shown));
                if english == key {
                    same.push(shown);
                } else if english.starts_with(&key) {
                    longer.push(shown);
                }
            }
        }
        for mut found in [same, longer] {
            found.sort_unstable();
            found.dedup();
            if found.len() == 1 {
                return found.pop();
            }
            if !found.is_empty() {
                return None;
            }
        }
        None
    }

    /// The name that a setting goes by in the strip: the row it is changed from (`row_title_of`) or its words, and the project where it is a project's own.
    fn changed_name(&self, id: &SettingId) -> String {
        let words = self.changed.titles.iter().find(|(known, _)| known == id).map(|(_, title)| title.clone()).unwrap_or_else(|| name_of(id));
        match &id.scope {
            Scope::General => words,
            Scope::Project(folder) => format!("{words} \u{b7} {}", self.config.project_name(std::path::Path::new(folder))),
        }
    }

    /// What a value of a listed setting is called: the words of the option that the row showed for it where a press said them (`Off`, `While agents work`), else the file's own.
    fn value_words(&self, id: &SettingId, first: bool, value: &Option<Setting>) -> String {
        match self.changed.said.iter().find(|(known, _)| known == id).map(|(_, said)| said) {
            Some(Said { was: Some(was), .. }) if first => was.clone(),
            Some(said) if !first => said.now.clone(),
            _ => words_of(value),
        }
    }

    /// The file was taken up while the tray is open: which changes it no longer agrees with are marked, so that the tray does not offer an Undo that would be refused.
    pub(super) fn changes_seen(&mut self) {
        if self.changed.open {
            self.look_for_stale();
        }
    }

    fn look_for_stale(&mut self) {
        let now = settings_text();
        let list = &self.changed.list;
        self.changed.stale = list.entries().iter().filter(|entry| list.undo(&entry.id, &now).is_err()).map(|entry| entry.id.clone()).collect();
    }

    /// `Changed (N)`: the tray opens, or goes.
    fn changed_toggle(&mut self, cx: &mut Context<Self>) {
        self.changed.open = !self.changed.open && !self.changed.list.is_empty();
        if self.changed.open {
            self.look_for_stale();
        }
        cx.notify();
    }

    /// Escape puts the tray away first, then what was said; the window's own Escape is after both.
    pub(super) fn changed_escape(&mut self, cx: &mut Context<Self>) -> bool {
        if self.changed.open {
            self.changed.open = false;
        } else if self.changed.note.is_some() {
            self.changed.note = None;
            self.changed._note_task = None;
        } else {
            return false;
        }
        cx.notify();
        true
    }

    /// The `Undo` of the strip: what the last save changed is put back, together.
    fn undo_latest(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.changed.latest().first().map(|entry| entry.id.clone()) else { return };
        self.undo_change(id, cx);
    }

    /// Puts one change back, with whatever was written together with it. The list weighs it against the file as it is now; where it agrees the changes go to the shell to be written, and where
    /// it does not the strip says so and nothing is written.
    fn undo_change(&mut self, id: SettingId, cx: &mut Context<Self>) {
        let name = self.changed_name(&id);
        let now = settings_text();
        match self.changed.list.undo(&id, &now) {
            Ok(changes) => {
                self.changed.note = None;
                self.changed._note_task = None;
                self.changed.undoing = Some(name);
                cx.emit(SettingsEvent::Restore(changes));
                cx.notify();
            }
            Err(Refused::NotChanged) => self.changed_say(Note::Nothing(name), false, cx),
            Err(Refused::ChangedSince(_)) => {
                self.look_for_stale();
                self.changed_say(Note::Kept(name), false, cx);
            }
            Err(Refused::Unwritable(why)) => {
                self.look_for_stale();
                self.changed_say(Note::Failed(name, why), false, cx);
            }
        }
    }

    /// What the strip says on its left: what was said last, else the last change (what the `Undo` beside it puts back).
    pub(super) fn changed_words(&self) -> (String, Hsla) {
        if let Some(note) = &self.changed.note {
            return note.words(&self.theme);
        }
        // With the tray open the list says what was changed: the strip does not say the last of it again.
        if self.changed.open {
            return (String::new(), self.theme.text_dim);
        }
        let latest = self.changed.latest();
        let Some(first) = latest.first() else { return (String::new(), self.theme.text_dim) };
        let what = tr_f!("{name}: {from} \u{2192} {to}", name = self.changed_name(&first.id), from = self.value_words(&first.id, true, &first.before), to = self.value_words(&first.id, false, &first.now));
        let said = if latest.len() > 1 { tr_f!("{what} (+{n} more)", what = what, n = latest.len() - 1) } else { what };
        (said, self.theme.text_dim)
    }

    /// The strip under the page while this visit has changed something or has something to say of an Undo, and the tray of the changes over it while that is open. Nothing otherwise: a visit that
    /// changed nothing has no footer. It stands outside the scroller, in the column of the rows (`extra`, `calm::side_room`), like the foot of a form.
    pub(super) fn changed_strip(&self, extra: f32, cx: &mut Context<Self>) -> Option<Div> {
        let visit = &self.changed;
        let count = visit.list.entries().len();
        if count == 0 && visit.note.is_none() {
            return None;
        }
        let theme = self.theme;
        let (said, color) = self.changed_words();
        let latest = visit.latest();
        let can_undo = !latest.is_empty() && !latest.iter().any(|entry| visit.stale.contains(&entry.id));
        let edge = px(controls::XL + controls::MD + extra);
        let tray_open = visit.open && count > 0;
        let mut buttons: Vec<AnyElement> = Vec::new();
        if count > 0 {
            // Both are stops of the window (`stop`), so that Tab comes to them in the order of the page, Return and Space press them, and a script can ask where the keyboard is. With the tray open each
            // change has an Undo of its own there, so the strip keeps only the button that puts the tray away.
            if !tray_open {
                let undo_stop = self.stop("changed-undo", cx);
                buttons.push(
                    named(
                        widgets::button("settings-changed-undo", tr!("Undo"), Kind::Quiet, theme)
                            .track_focus(&undo_stop)
                            .disabled(!can_undo)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.undo_latest(cx))),
                        || "settings-changed-undo".to_string(),
                    )
                    .into_any_element(),
                );
            }
            let open_stop = self.stop("changed-open", cx);
            buttons.push(
                named(
                    widgets::button("settings-changed-open", tr_f!("Changed ({n})", n = count), Kind::Quiet, theme)
                        .track_focus(&open_stop)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.changed_toggle(cx))),
                    || "settings-changed-open".to_string(),
                )
                .into_any_element(),
            );
        }
        // What a reader hears when something is said: a status that has words only then, and no box of the window for a person who has no reader.
        let status = self.stops.reading.get().then(|| {
            reader::status(
                div().size(px(0.0)).flex_none().into_any_element(),
                "settings-changed-status",
                visit.note.is_some().then_some(said.as_str()),
            )
        });
        // A refusal is told by the row of the open tray as well (`The file says something else now`, over its dimmed Undo): the strip leaves it to the row. A reader still hears it.
        let said_seen = if tray_open && matches!(visit.note, Some(Note::Kept(_))) { String::new() } else { said };
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .child(design::divider(&theme, Tone::Raised))
                .when(tray_open, |strip| strip.child(self.changed_tray(edge, cx)))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .px(edge)
                        .py(px(controls::MD))
                        .child(named(
                            div()
                                .flex_1()
                                .min_w(px(160.0))
                                .text_size(px(12.5))
                                .line_height(px(18.0))
                                .text_color(color)
                                .child(SharedString::from(said_seen)),
                            || "settings-changed-note".to_string(),
                        ))
                        .children(buttons),
                )
                .children(status),
        )
    }

    /// The changes of this visit, the newest first, each with what it began from and what it is now, and an Undo of its own where the file still says what this visit left.
    fn changed_tray(&self, edge: gpui_kit::Pixels, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let rows: Vec<AnyElement> = self
            .changed
            .newest_first()
            .into_iter()
            .enumerate()
            .map(|(at, entry)| {
                let stale = self.changed.stale.contains(&entry.id);
                let detail = if stale { tr!("The file says something else now").to_string() } else { format!("{} \u{2192} {}", self.value_words(&entry.id, true, &entry.before), self.value_words(&entry.id, false, &entry.now)) };
                let id = entry.id.clone();
                let probe = format!("settings-changed-undo-{at}");
                let stop = self.stop(&format!("changed-row-{at}"), cx);
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .py(px(4.0))
                    .child(
                        named(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(div().text_size(px(13.0)).line_height(px(18.0)).text_color(theme.text).child(SharedString::from(self.changed_name(&entry.id))))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .line_height(px(16.0))
                                        .text_color(if stale { theme.warn } else { theme.text_dim })
                                        .child(SharedString::from(detail)),
                                ),
                            || format!("settings-changed-row-{at}"),
                        ),
                    )
                    .child(named(
                        widgets::button(SharedString::from(probe.clone()), tr!("Undo"), Kind::Quiet, theme)
                            .track_focus(&stop)
                            .disabled(stale)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.undo_change(id.clone(), cx))),
                        move || probe,
                    ))
                    .into_any_element()
            })
            .collect();
        div()
            .id("settings-changed-tray")
            .flex_none()
            .flex()
            .flex_col()
            .max_h(px(220.0))
            .overflow_y_scroll()
            .px(edge)
            .pt(px(controls::SM))
            .children(rows)
            .into_any_element()
    }

    /// What the strip says, for tests and scripts: the changes this visit lists (the newest first, each as `name | from -> to`, with `| file moved` for one that the file does not agree with any
    /// more), whether the tray is open, and what was said last.
    pub(super) fn changed_describe(&self) -> String {
        let visit = &self.changed;
        let count = visit.list.entries().len();
        if count == 0 && visit.note.is_none() {
            return String::new();
        }
        let mut out = if visit.open { format!("  changed: {count} (tray open)\n") } else { format!("  changed: {count}\n") };
        for entry in visit.newest_first() {
            let moved = if visit.stale.contains(&entry.id) { " | file moved" } else { "" };
            out.push_str(&format!(
                "    {} | {} -> {}{moved}\n",
                self.changed_name(&entry.id),
                self.value_words(&entry.id, true, &entry.before),
                self.value_words(&entry.id, false, &entry.now)
            ));
        }
        if visit.note.is_some() {
            out.push_str(&format!("  change note: {}\n", self.changed_words().0));
        }
        out
    }
}
