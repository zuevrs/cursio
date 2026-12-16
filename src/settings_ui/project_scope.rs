//! "For this project" on the pages of the settings (`config::project`, build59): a few settings can differ for one project over the
//! general ones, and a page that has such a row says so at its top with one choice, `All projects | This project: NAME`, and, where the
//! window knows more than one project, the list of them to choose which one `This project` is (`pick_scope_project`): the project of the
//! front tab when the settings opened is the one until another is chosen. It is drawn only where a project is known on this Mac. In
//! `This project` the same rows show the project's values and what is picked is written in that project's table (`[projects."/folder"]`
//! of the person's own file, `Pick::changes_for`); a row that the project says itself has a quiet dot and `Reset to general` (and, where
//! the project says what the general settings say, `Same as general`: it is the project's own all the same, and stays when the general
//! value changes); a row of a setting that cannot differ is dimmed and says `Same for every project`. What may differ is
//! `config::project::ALLOWED`, and this file knows no key by name: a row is told its key by `differing`.
//!
//! WHICH PROJECT is kept in `Yours::scoped` and is a PATH: two folders called alike are two projects, and a project that is taken out of the
//! list or moved is not swapped for another one by its name: the choice goes back to `All projects` (`settle_scope`).

use super::*;
use crate::config::project::{self, Key, View};
use std::path::PathBuf;

/// The most letters of a project's name that the choice shows: a longer name is cut whole at a letter and ends in an ellipsis.
const NAME_MOST: usize = 22;

/// What the choice of this project says: its folder's name, cut whole at a letter where it is long, so that it never pushes the choice
/// out of a narrow window.
pub(super) fn this_label(name: &str) -> String {
    let shown = crate::graphemes::head(name, NAME_MOST);
    let ellipsis = if shown.len() < name.len() { "\u{2026}" } else { "" };
    tr_f!("This project: {shown}{ellipsis}", shown = shown, ellipsis = ellipsis)
}

/// The nearest folders above a project that tell it from the others that are called the same: `projects` and `work` for `~/projects/alpha` and `~/work/alpha`, and one more folder
/// for each while two still read alike (`a/work` and `b/work` for `~/a/work/app` and `~/b/work/app`). A project that no folder above tells apart is said by its whole path.
pub(super) fn told_apart(shown: &str, others: &[String]) -> String {
    let above = |path: &str| -> Vec<String> {
        let mut parts: Vec<String> = path.split(['/', '\\']).filter(|part| !part.is_empty()).map(str::to_string).collect();
        parts.pop();
        parts
    };
    let (mine, theirs): (Vec<String>, Vec<Vec<String>>) = (above(shown), others.iter().map(|other| above(other)).collect());
    let tail = |parts: &[String], take: usize| parts[parts.len().saturating_sub(take)..].join("/");
    (1..=mine.len()).map(|take| tail(&mine, take)).find(|ours| theirs.iter().all(|other| tail(other, ours.split('/').count()) != *ours)).unwrap_or_else(|| shown.to_string())
}

/// What the dimmed row says of itself.
pub(super) const SAME_FOR_EVERY_PROJECT: &str = tr_const!("Same for every project");

/// What the mark of a row says beside its link where the project's own value is the general one: the project keeps it though.
pub(super) const SAME_AS_GENERAL: &str = tr_const!("Same as general");

/// What the list of projects of the choice says while none of them is the one: a project is never made up for it.
const CHOOSE_PROJECT: &str = tr_const!("Choose a project");

/// What the link that takes a project's own setting away says.
pub(super) const RESET_TO_GENERAL: &str = tr_const!("Reset to general");

/// How a row that `This project` dims is drawn, as data: the ink of each part of its words and how much of that ink is left (1.0 is the ink as
/// the theme has it), and how much is left of its control. `row_line` draws the row from this and `tests/dimmed_rows.rs` reads what the words
/// come to on the card from the same numbers, so that a number cannot change in one and not in the other (fix113 p3, b311).
#[derive(Clone, Copy)]
pub(super) struct Dimmed {
    /// The title, the words under it (`detail` is the ink the row gave them), and `Same for every project`.
    pub(super) title: (Hsla, f32),
    pub(super) detail: (Hsla, f32),
    pub(super) note: (Hsla, f32),
    /// The switch or the choice at the end of the row.
    pub(super) control: f32,
}

/// The dim of a row: its words step down one ink each and keep it whole, and only the control is faded. The title takes the ink that the words under
/// a title have, those take the faint one, and so does `Same for every project`. A row drawn at 55 per cent as a whole came to 5.33, 3.10 and 2.58 to 1
/// on the card in Cursio Dark and to 3.68, 2.51 and 2.20 in Cursio Light, and was as low in most other schemes: words that a person is meant to read
/// ("Same for every project" is what says why the switch does nothing there) under the 4.5 to 1 of `theme/contrast_tests.rs`. A state word under the
/// title (an ink that is not the ordinary `text_dim`) is not a quiet one and keeps its ink, which the theme already makes readable.
pub(super) fn dimmed(theme: &Theme, detail: Hsla) -> Dimmed {
    let detail = if detail == theme.text_dim { theme.text_faint } else { detail };
    Dimmed { title: (theme.text_dim, 1.0), detail: (detail, 1.0), note: (theme.text_faint, 1.0), control: 0.55 }
}

/// A project the choice can name: the one of the front tab when the settings were opened, and the ones the window lists. Where its table is written, and what the choice calls it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Front {
    /// The root of the project: what `Config::for_folder` is asked.
    pub(super) root: PathBuf,
    /// What the project is called where it is drawn (its folder's name until it is given another).
    pub(super) name: String,
}

/// Which settings the pages with a row that may differ show and change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Scope {
    /// The general settings, as the pages always were.
    #[default]
    All,
    /// The front project's own.
    This,
}

/// What a row is where a project can say a setting of its own.
pub(super) enum Differs {
    /// The setting is the same for every project: the row of `This project` is dimmed and says so.
    Never,
    /// A project may say it: nothing is drawn beside the row, because the page shows the general value or the project says nothing of it.
    May,
    /// The project says it: this mark, a quiet dot and `Reset to general`, stands beside the title.
    Does(AnyElement),
}

impl Page {
    /// Whether the page has a row that a project may say for itself, so that it is given the choice of `All projects` and `This project`.
    pub(super) fn has_project_rows(self) -> bool {
        matches!(self, Page::Notifications | Page::Agents | Page::Tools | Page::Projects)
    }
}

impl SettingsView {
    /// The project of the front tab, which the window gives when it opens the settings: its root and its name. None where the tab is in no
    /// project or is on another computer: `This project` is then the one that is chosen, or the first that the window lists, and where it
    /// lists none the choice is not drawn and every page shows the general settings.
    pub fn set_project(&mut self, front: Option<(PathBuf, String)>, cx: &mut Context<Self>) {
        self.front = front.map(|(root, name)| Front { root, name });
        self.refresh_choices();
        cx.notify();
    }

    /// The projects that the choice can name, made again: the one of the front tab first, then the ones the window lists and the file has not taken
    /// out, each once, called what the file calls them now. A project that was chosen and is no longer among them is not replaced by another
    /// one (`settle_scope`).
    pub(super) fn refresh_choices(&mut self) {
        let mut roots: Vec<PathBuf> = self.front.iter().map(|front| front.root.clone()).collect();
        for root in self.yours_listed() {
            if !roots.contains(&root) {
                roots.push(root);
            }
        }
        self.yours.choices = roots.into_iter().map(|root| Front { name: self.config.project_label(&root), root }).collect();
        // The strip that says `This project` names the front project as the file now does.
        if let Some(front) = &mut self.front {
            front.name = self.config.project_label(&front.root);
        }
        self.settle_scope();
    }

    /// What the choice is when the projects it can name have changed: a project that was chosen and is gone (taken out of the list, or no
    /// longer one that the window knows) leaves the choice at `All projects`, and a page is never left showing the values of a project that
    /// the person did not pick, nor writing into its table.
    fn settle_scope(&mut self) {
        let gone = self.yours.scoped.as_ref().is_some_and(|root| !self.yours.choices.iter().any(|one| one.root == *root));
        if gone {
            self.yours.scoped = None;
            if self.scope == Scope::This {
                self.scope = Scope::All;
            }
        }
        if self.scope == Scope::This && self.yours.choices.is_empty() {
            self.scope = Scope::All;
        }
    }

    /// The projects that the choice can name, as a test reads them.
    #[cfg(test)]
    pub(super) fn scope_choices(&self) -> &[Front] {
        &self.yours.choices
    }

    /// The project that `This project` is: the one that was chosen while it is among the choices, else the one of the front tab, else the
    /// first that the window lists. None where there is none to name.
    pub(super) fn scoped(&self) -> Option<&Front> {
        match &self.yours.scoped {
            Some(root) => self.yours.choices.iter().find(|one| one.root == *root),
            None => self.yours.choices.first(),
        }
    }

    /// `This project` is chosen, a project is there to choose, and the page that is open has a row that may differ: what the page reads is the
    /// project's, and what it picks is written for the project.
    pub(super) fn in_project(&self) -> bool {
        self.scope == Scope::This && self.shows_scope() && self.scoped().is_some()
    }

    /// Whether the page that is open shows the choice at its top: a project is there, the page has a row that may differ, and the window
    /// is not the compact card (a window of 560 x 360 keeps most of its height for the page: the choice would take 32 points of it, and a
    /// choice that cannot be seen must not change what the page shows). On Agents it is the page for every agent that has the rows that
    /// may differ (the agent a new Thread starts with, Undo): the page of one agent has none.
    pub(super) fn shows_scope(&self) -> bool {
        !self.yours.choices.is_empty() && self.page.has_project_rows() && !self.scope_hidden.get() && (self.page != Page::Agents || self.agent_page_for_all())
    }

    /// What the page reads of the settings that may differ: the project's values over the general ones where `This project` is chosen,
    /// the general ones everywhere else.
    pub(super) fn shown(&self) -> View {
        match self.scoped() {
            Some(front) if self.in_project() => self.config.for_folder(&front.root),
            _ => self.config.general_view(),
        }
    }

    /// The choice, if it is not the one that is made. `This project` opens the folds that hold a row that the project says otherwise than
    /// the general settings do, as a page opened in it does (`open_what_is_set`): what the choice brings into view is not behind a line.
    pub(super) fn choose_scope(&mut self, scope: Scope, cx: &mut Context<Self>) {
        if self.scope != scope && (scope == Scope::All || self.scoped().is_some()) {
            self.scope = scope;
            self.problem = None;
            self.expanded_advanced.extend(self.project_groups(self.page));
            self.follow_on_projects();
            cx.notify();
        }
    }

    /// A project of the list of the choice was taken: `This project` is that one, whichever tab is in front. A folder that is not among the
    /// choices is not taken (it may be one that was taken out of the list a moment ago), and what is chosen stays.
    pub(super) fn pick_scope_project(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if !self.yours.choices.iter().any(|one| one.root == root) {
            return;
        }
        self.yours.scoped = Some(root);
        self.scope = Scope::This;
        self.problem = None;
        self.expanded_advanced.extend(self.project_groups(self.page));
        self.follow_on_projects();
        cx.notify();
    }

    /// On the Projects page, where what a project says of itself is in its own line, `This project` names the line that is open: the choice is made without a window, so it is noted, and the next
    /// frame (`take_up_scope_on_projects`) opens that line, with its fields holding what the project was given. Anywhere else, or where `All projects` is chosen, nothing is noted.
    pub(super) fn follow_on_projects(&mut self) {
        self.yours.follow = (self.page == Page::Projects && self.scope == Scope::This).then(|| self.scoped().map(|one| one.root.clone())).flatten();
    }

    /// The line of the project that the strip named on the Projects page is open (and the one that was open is shut: one line is open at a time). A line that was opened by hand is left as it is, and so is
    /// a project that is not listed (the file took it out a moment ago).
    pub(super) fn take_up_scope_on_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.yours.follow.take() else { return };
        if (self.yours.open && self.yours.chosen.as_ref() == Some(&root)) || !self.yours_listed().contains(&root) {
            return;
        }
        self.yours.chosen = Some(root);
        self.yours.open = true;
        self.yours.asking = None;
        self.fill_project_fields(window, cx);
    }

    /// The groups of advanced settings of `page` that hold a row which the front project says otherwise than the general settings do, where
    /// `This project` is on show: none anywhere else. The fold of a page is open when it holds something that was set (`advanced_set`, the
    /// general settings' reason); this is the project's reason, so that a row that `This project` changed is never behind a shut fold.
    pub(super) fn project_groups(&self, page: Page) -> Vec<&'static str> {
        let Some(front) = self.scoped().filter(|_| self.in_project()) else { return Vec::new() };
        let (here, general) = (self.config.for_folder(&front.root), self.config.general_view());
        match page {
            Page::Agents if catalogue_page::more::more_differs_here(&here, &general) => vec![ADVANCED_AGENTS],
            _ => Vec::new(),
        }
    }

    /// Every group of `page` that is open when the page is shown as it stands: the general settings' (`advanced_set`) and the front
    /// project's where `This project` is on show.
    pub(super) fn groups_set(&self, page: Page) -> Vec<&'static str> {
        let mut groups = advanced_set(page, &self.config, self.claude_limits);
        for group in self.project_groups(page) {
            if !groups.contains(&group) {
                groups.push(group);
            }
        }
        groups
    }

    /// The folder that the table of the project that `This project` is, is written under: the table that speaks for it already, as the file spells that, else its root.
    fn project_folder(&self) -> Option<String> {
        let front = self.scoped()?;
        let view = self.config.for_folder(&front.root);
        Some(view.project_key().map_or_else(|| front.root.to_string_lossy().into_owned(), str::to_string))
    }

    /// What a pick is where `This project` is chosen: the project's own when it is a setting that a project may say, and what the page
    /// always did with any other (a list's button, a stepper of the general settings). `None`: it is a general pick.
    pub(super) fn project_event(&self, pick: &Pick) -> Option<SettingsEvent> {
        if !self.in_project() {
            return None;
        }
        let folder = self.project_folder()?;
        match pick {
            // `Not the default` on the project's own default agent: the project goes back to the general one (an empty name is none that a
            // table may hold).
            Pick::DefaultChatAgent(name) if name.is_empty() => Some(SettingsEvent::ResetForProject { folder, key: Key::DefaultChatAgent }),
            // A project turns the tools down and never up: a level above the general one is the general one, which is the project saying
            // nothing. (`config::project::lowered`, the same rule the layer holds.)
            Pick::ChatTools(level) => Some(self.chat_tools_event(folder, *level)),
            // A level of the card of the Tools page is a level of the Threads' tools here: the card says the folder's (`card_level`), so a
            // press is the folder's too, and never the top of the file's (b309: it was, because no key of `tools` is one a project may say).
            Pick::Tools(set) => Some(self.chat_tools_event(folder, config::ChatTools::of(*set))),
            other => (!other.changes_for(&folder).is_empty()).then(|| SettingsEvent::PickForProject { folder, pick: other.clone() }),
        }
    }

    /// What the level `level` asked for the Threads of the project at `folder` comes to: the project's own where it is below the general
    /// level, and the project going back to the general one where it is not (a project never has more than the general level gives).
    fn chat_tools_event(&self, folder: String, level: config::ChatTools) -> SettingsEvent {
        let general = self.config.chat_tools();
        let asked = project::lowered(level, general);
        if asked == general {
            SettingsEvent::ResetForProject { folder, key: Key::ChatTools }
        } else {
            SettingsEvent::PickForProject { folder, pick: Pick::ChatTools(asked) }
        }
    }

    /// `Reset to general` was pressed: the project's own setting is taken out of its table.
    fn reset_to_general(&mut self, key: Key, cx: &mut Context<Self>) {
        self.problem = None;
        if let Some(folder) = self.project_folder() {
            cx.emit(SettingsEvent::ResetForProject { folder, key });
        }
    }

    /// The row of a setting that a project may say (`key`), as `row` made it: where `This project` is chosen it shows the project's value
    /// and, where the project says it, the quiet dot and `Reset to general` beside the title. `view` is what `shown` said.
    pub(super) fn differing(&self, view: &View, key: Key, row: Item, cx: &mut Context<Self>) -> Item {
        match row {
            Item::Row(row) => Item::Row(Row { differs: self.project_mark(view, key, cx).map_or(Differs::May, Differs::Does), ..row }),
            other => other,
        }
    }

    /// The row of a number that belongs to a switch above it, which carries the mark (`differing`): where `This project` is chosen it is not dimmed, and it says nothing beside its title.
    pub(super) fn may_differ(&self, row: Item) -> Item {
        match row {
            Item::Row(row) => Item::Row(Row { differs: Differs::May, ..row }),
            other => other,
        }
    }

    /// The quiet mark of a setting that the project says itself: a dot and the link that takes it away, and where the project says what the general
    /// settings say, `Same as general` before the link (the key is the project's own all the same: the general value may change and it stays). None
    /// where the page shows the general settings, or the project says nothing of the key.
    pub(super) fn project_mark(&self, view: &View, key: Key, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.in_project() || !view.is_set(key) {
            return None;
        }
        let theme = self.theme;
        let ink = theme.text;
        let name = format!("settings-reset-{}", key.path().replace(['.', '_'], "-"));
        let same = view.same_as(&self.config.general_view(), key);
        let link = {
            let name = name.clone();
            named(
                div()
                    .id(SharedString::from(name.clone()))
                    .flex_none()
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .text_color(theme.text_dim)
                    .hover(move |style| style.text_color(ink))
                    .child(tr!(RESET_TO_GENERAL))
                    // The row of a switch is pressed anywhere to flip it: this press is the link's alone.
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.reset_to_general(key, cx);
                    })),
                move || name,
            )
        };
        let note = same.then(|| {
            let probe = format!("settings-same-as-general-{}", key.path().replace(['.', '_'], "-"));
            named(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(tr!(SAME_AS_GENERAL)), move || probe)
        });
        Some(div().flex_none().flex().items_center().gap(px(controls::SM)).child(widgets::dot(theme.text_faint, 6.0)).children(note).child(link).into_any_element())
    }

    /// What the list of the choice says of one project: its name, and after the name, where another of the choices is called the same, the folder above it that tells it from them, so that
    /// two projects are never one word (two folders named `app` are told apart by where they are, and a chip of a narrow window does not cut two whole paths at the same place).
    pub(super) fn choice_words(&self, one: &Front) -> String {
        let name = crate::graphemes::head(&one.name, NAME_MOST * 2);
        let alike: Vec<&Front> = self.yours.choices.iter().filter(|other| other.name == one.name).collect();
        if alike.len() < 2 {
            return name.to_string();
        }
        let home = crate::procinfo::home();
        let shown = |front: &Front| crate::projects::shown(&front.root, home.as_deref());
        let others: Vec<String> = alike.iter().filter(|other| other.root != one.root).map(|other| shown(other)).collect();
        format!("{name} \u{b7} {}", told_apart(&shown(one), &others))
    }

    /// The choice at the top of a page with a row that may differ: `All projects` and `This project: NAME`, one stop of the Tab key, and, where the window knows more than one
    /// project, the list of them to say which one `This project` is. It stands outside the scroller, so it takes the side room of a window wider than the column (`extra`,
    /// `calm::side_room`) as the rows do, and its first stop is under the left edge of their card; in a narrow window the list goes under the choice.
    pub(super) fn scope_strip(&self, extra: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(front) = self.scoped() else { return div().into_any_element() };
        let labels = [SharedString::from(tr!("All projects")), SharedString::from(this_label(&front.name))];
        let chosen = usize::from(self.scope == Scope::This);
        let theme = self.theme;
        let words = labels
            .into_iter()
            .enumerate()
            .map(|(ix, label)| controls::Word { label, probe: format!("settings-scope-{}", if ix == 0 { "all" } else { "this" }), tip: None })
            .collect();
        let this = cx.entity();
        let bar = controls::words_track("settings-scope", words, Some(chosen), theme, move |ix, _, cx| {
            this.update(cx, |this, cx| this.choose_scope(if ix == 1 { Scope::This } else { Scope::All }, cx))
        });
        let stop = self.stop_of(
            "settings-scope",
            Form::Control.corner(),
            move |this, event, _, cx| {
                let Some(to) = keys::choice_key(event.keystroke.key.as_str(), chosen, 2, event.is_held) else {
                    return false;
                };
                if to != chosen {
                    this.choose_scope(if to == 1 { Scope::This } else { Scope::All }, cx);
                }
                true
            },
            bar,
            cx,
        );
        // The list of the projects, where there is more than one to name: the chip says the project that `This project` is, and a pick of another makes it that one.
        let list = (self.yours.choices.len() > 1).then(|| {
            let roots: Vec<PathBuf> = self.yours.choices.iter().map(|one| one.root.clone()).collect();
            let options: Vec<SharedString> = self.yours.choices.iter().map(|one| SharedString::from(self.choice_words(one))).collect();
            let at = self.yours.choices.iter().position(|one| one.root == front.root);
            let this = cx.entity();
            let pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
                if let Some(root) = roots.get(at).cloned() {
                    this.update(cx, |this, cx| this.pick_scope_project(root, cx));
                }
            };
            div().flex_none().child(
                controls::select("settings-scope-project", options, at, theme, pick)
                    .empty(tr!(CHOOSE_PROJECT))
                    .within(self.scroll.bounds())
                    .stop(self.stop("settings-scope-project", cx)),
            )
        });
        div()
            .flex_none()
            .px(px(controls::XL + extra))
            .pb(px(controls::SM))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(controls::MD))
            .gap_y(px(controls::SM))
            .child(div().flex_none().child(stop))
            .children(list)
            .into_any_element()
    }

    /// What `describe` says of the choice, for scripts and tests: a line only where `This project` is on show, with the project's name and
    /// folder and the keys of the allow-list that its table says now (and which of them say what the general settings say). All projects says
    /// nothing of a scope: it is the page as it always was. Where more than one project can be named, a line of them follows.
    pub(super) fn describe_scope(&self) -> String {
        let Some(front) = self.scoped().filter(|_| self.in_project()) else { return String::new() };
        let (view, general) = (self.config.for_folder(&front.root), self.config.general_view());
        let says: Vec<String> = project::ALLOWED
            .iter()
            .filter(|row| view.is_set(row.key))
            .map(|row| {
                // A line of the dump ends as every one does, and is joined below without its end.
                let path = row.key.path();
                if view.same_as(&general, row.key) { format!("{path} (same as general)\n") } else { format!("{path}\n") }
            })
            .collect();
        let says = if says.is_empty() { "nothing".to_string() } else { says.iter().map(|one| one.trim_end()).collect::<Vec<_>>().join(", ") };
        let mut told = format!("  scope: this project {}; the project says: {says}\n", front.name);
        if self.yours.choices.len() > 1 {
            let home = crate::procinfo::home();
            let all: Vec<String> = self.yours.choices.iter().map(|one| format!("{} ({})", one.name, crate::projects::shown(&one.root, home.as_deref()))).collect();
            told += &format!("  scope choices: {}\n", all.join(" | "));
        }
        told
    }
}
