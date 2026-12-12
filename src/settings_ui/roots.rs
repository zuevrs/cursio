//! The Projects page, as the owner chose it (A of `design6_settings_calm`, the `build6_settings_pages2` slice): one sentence, one card
//! of the folders to look in with the usual places under it and a quiet button that shows the field of a typed path, and the Editor
//! row with what it is for. Also how a folder the page offers is drawn, and the home folder it offers them from.
//!
//! `Open folder…` is not on the page: it is the palette's own command (`Command::OpenFolder`, this computer only) and the first row of
//! the list of ⌘O (`project_follow.rs`), where a person who wants a folder that is no project yet already looks.

use super::*;
use gpui_kit::component::button::Button;
use std::path::PathBuf;

/// The fold behind the page's rows that are set once and not looked at again: its name to the scripts is `settings-advanced-projects`.
pub(super) const MORE_ID: &str = "projects";

/// The page's one sentence: what a project is. (`projects::WHAT_A_PROJECT_IS` is the same thing said in the row of the palette that opens a folder, in other
/// words, and stays there.)
pub(super) fn what_it_is() -> &'static str {
    tr!("A project is a folder with your code.")
}

/// What the quiet button under the folders says while the field of a typed path is behind it, and while it is shown.
pub(super) const TYPE_A_PATH: &str = tr_const!("Type a path\u{2026}");
pub(super) const HIDE_THE_FIELD: &str = tr_const!("Hide the field");

/// What a search for the card of the folders goes by, besides its name: the words of a person who looks for where projects are
/// found, and for the way to open a folder, which is the palette's and the list of ⌘O now (`open folder` still finds this card).
pub(super) const ROOT_WORDS: &str =
    "projects folders roots where code repos repositories git look find known directory list palette workspace workspaces open folder choose browse";

/// The word before the folders that the page offers: they are suggestions, and a press adds one (P3-11 of the third audit: "Look in"
/// over a filled chip read as a folder that is searched already, and might never be pressed).
pub(super) const SUGGESTED: &str = tr_const!("Suggested:");

/// What the chip of a suggested folder says: the folder, with the plus that a press adds it by.
pub(super) fn suggestion_words(shown: &str) -> String {
    format!("+ {shown}")
}

/// A folder that is there and not named yet, offered to be named with a press. It is a chip with a fill, as the buttons beside it
/// have one: a word with nothing round it is read as a word and not as something to press (the second audit, `P2-17`: `~/Projects`
/// looked like a line of text). The box is the chip's: 26 points high, more than the 24 that a press needs, and as wide as its words.
pub(super) fn suggestion(id: impl Into<ElementId>, label: impl Into<SharedString>, theme: Theme) -> Button {
    widgets::chip(id, label, true, theme)
}

/// The home folder that the page offers folders from and checks a typed one against. A test says its own (`set_test_home`): it is
/// the process's `HOME` that the other tests read, so it is never set for the whole process.
pub(super) fn home() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(home) = TEST_HOME.with(|slot| slot.borrow().clone()) {
        return Some(home);
    }
    crate::procinfo::home()
}

#[cfg(test)]
thread_local! {
    static TEST_HOME: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(super) fn set_test_home(home: Option<PathBuf>) {
    TEST_HOME.with(|slot| *slot.borrow_mut() = home);
}

/// A card that a fold is to hold: a fold draws rows and blocks, so the card's body stands as a block of the same name.
fn as_block(item: Item) -> Item {
    match item {
        Item::Card { label, #[cfg(test)] words, body } => Item::Block { label, #[cfg(test)] words, body },
        other => other,
    }
}

impl SettingsView {
    /// What is on the Projects page: the sentence, the card of the folders, and the Editor row (the line about another computer comes
    /// after it only where the config has one).
    pub(super) fn project_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let rows = self.root_rows(cx);
        // The scan's line is for the scan that is out and the one that found nothing: what it found is the list above, and each folder says how many it holds.
        let found = roots_found_line(self.roots_found.as_deref(), !self.config.project_roots.is_empty(), &|project| self.config.project_label(project))
            .filter(|_| self.roots_found.as_deref().is_none_or(|found| found.is_empty()));
        let chips = self.root_suggestions(cx);
        let any_chip = !chips.is_empty();
        let list = if rows.is_empty() {
            self.list_card(vec![div().child(
                controls::state_block(controls::Phase::Empty, controls::Room::Panel, tr!("No folder named yet"), &theme)
                    .icon(assets::FOLDER)
                    .named("state-roots-empty"),
            )])
        } else {
            self.list_card(rows)
        };
        let found_line = found.map(|text| {
            div().flex_none().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(text))
        });
        let typing = self.roots_field_shown();
        let type_button = named(
            widgets::button("root-type", if typing { tr!(HIDE_THE_FIELD) } else { tr!(TYPE_A_PATH) }, Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_root_field(window, cx))),
            || "root-type".to_string(),
        );
        // The usual places and the one way to name another stand in one line, so that the card does not grow a second control to look at.
        let offers = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.0))
            .when(any_chip, |line| {
                line.child(div().ml(px(controls::MD)).mr(px(4.0)).text_size(px(12.0)).text_color(theme.text_dim).child(tr!(SUGGESTED)))
            })
            .children(chips)
            .child(type_button);
        let mut items = vec![
            Item::About(what_it_is()),
            // The projects themselves come first: one line for each, and what is done to one is under its line.
            self.projects_list(window, cx),
            Item::Card {
                label: tr!("Project folders"),
                #[cfg(test)]
                words: ROOT_WORDS,
                body: div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(controls::SM + 2.0))
                    .child(list)
                    .children(found_line)
                    .child(offers)
                    .when(typing, |column| column.child(self.root_add_row(window, cx)))
                    .into_any_element(),
            },
            // How a new Task starts is the setting of the page that a person reaches for, so it stands in sight with the Editor row.
            self.task_row(cx),
        ];
        items.extend(self.editor_items(cx).into_iter().map(calm::calmed));
        // Behind `More`, what is set once and not looked at again: the Files panel's other row, where the Worktrees are made, when a merged or an idle Task's Worktree is cleaned away and the
        // most that are kept, the two commands of a Worktree, what the branch of a new Task begins with, and the projects that were taken out. Nothing above it moves for it (a fold is a card of
        // its own).
        let mut more = vec![self.show_ignored_row(cx)];
        more.extend(self.clean_items(cx));
        more.extend(self.cap_items(cx));
        more.push(as_block(self.worktree_commands_card(window, cx)));
        more.push(Item::Block {
            label: tr!(branch_prefix_row::BRANCH_TITLE),
            #[cfg(test)]
            words: branch_prefix_row::BRANCH_WORDS,
            body: self.branch_prefix_block(window, cx).into_any_element(),
        });
        more.extend(self.projects_taken_out(cx));
        let things = more.iter().filter(|item| !matches!(item, Item::Block { label: "", .. })).count();
        items.push(self.calm_more_of(calm::MoreFold { id: MORE_ID }, things, more, cx));
        // Which program opens each kind of file is a fold of its own after it, shut until a kind is named: its rows are eight selects and a fold has no fold in it.
        items.extend(self.editor_kinds_items(cx));
        items
    }

    /// Whether anything behind `More` of the page is set, so that the fold is open when the page is: a project was taken out of the list, a cap or a
    /// clean-up is on, a command or a prefix is written, the Files panel leaves out what git ignores, or the Worktrees are made in a folder of the person's choice.
    pub(super) fn projects_more_is_set(config: &Config) -> bool {
        your_projects::some_are_out(config)
            || config.worktree_max_count > 0
            || config.worktree_max_gb > 0
            || config.worktree_clean_days > 0
            || config.worktree_idle_days > 0
            || config.merge_drop_agent_line
            || !config.show_ignored_files
            || config.worktree_dir.as_deref().is_some_and(|dir| !dir.trim().is_empty())
            || config.worktree_made_command.as_deref().is_some_and(|command| !command.trim().is_empty())
            || config.worktree_removed_command.as_deref().is_some_and(|command| !command.trim().is_empty())
    }

    /// The rows the search reads for this page, in the order of `project_items`, with what each says under its name: the card of
    /// the folders, and the Editor row (what it is for, or what to install).
    pub(super) fn projects_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let more = Some(MORE_ID);
        let mut rows = vec![
            (tr!(your_projects::YOURS_TITLE), String::new(), your_projects::YOURS_WORDS, None),
            (tr!("Project folders"), String::new(), ROOT_WORDS, None),
            self.task_searchable(),
            (tr!("Editor"), self.editor_detail(), editor_row::EDITOR_WORDS, None),
            self.show_ignored_searchable(),
        ];
        rows.extend(self.clean_searchable());
        rows.extend(self.cap_searchable());
        rows.push((super::worktree_command_rows::COMMANDS_TITLE, String::new(), super::worktree_command_rows::COMMANDS_WORDS, more));
        rows.push((tr!(branch_prefix_row::BRANCH_TITLE), String::new(), branch_prefix_row::BRANCH_WORDS, more));
        rows.extend(self.editor_kinds_searchable());
        rows
    }

    /// For a script: the page's sentence, whether the field of a typed path is shown, whether the line about another computer is, and the line
    /// of the Worktrees rows (`clean_describe`).
    pub(super) fn projects_describe(&self) -> String {
        format!(
            "  projects: {} [field: {}] [ssh line: {}]\n{}{}{}{}{}",
            what_it_is(),
            if self.roots_field_shown() { "shown" } else { "behind Type a path" },
            if self.config.machines.is_empty() { "none" } else { "shown" },
            self.clean_describe(),
            self.cap_describe(),
            self.editor_kinds_describe(),
            self.worktree_commands_describe(),
            self.projects_list_describe(),
        )
    }

    /// Whether the field of a typed path is on the page: the button asked for it, or a path that was refused has its reason to tell
    /// (it is told under the field, so the field is there to be mended).
    pub(super) fn roots_field_shown(&self) -> bool {
        self.roots_typing || self.root_note.is_some()
    }

    /// The button under the folders: it shows the field of a typed path with the keyboard in it, or puts the field away (what was
    /// typed stays in it for when it comes back, and a reason that was told goes).
    fn toggle_root_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.roots_field_shown() {
            self.roots_typing = false;
            self.root_note = None;
            window.focus(&self.focus, cx);
        } else {
            self.roots_typing = true;
            let focus = self.root_field.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// The folders, a row each: the path, how many projects it has (or that it is not a folder here), and the way to forget it.
    fn root_rows(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let home = home();
        let folders: Vec<Option<PathBuf>> = self.config.project_roots.iter().map(|root| projects::expand_root(root, home.as_deref())).collect();
        self.config
            .project_roots
            .iter()
            .zip(&folders)
            .enumerate()
            .map(|(ix, (root, folder))| {
                let forget = root.clone();
                let there = folder.as_ref().is_some_and(|folder| !self.roots_missing.contains(folder));
                let count = folder.as_ref().and_then(|folder| self.roots_found.as_ref().map(|found| projects_in(found, folder)));
                let (words, color) = match (there, count) {
                    (false, _) => (tr!("not a folder here").to_string(), theme.danger),
                    (true, Some(count)) => (tr_n!(count, "{n} project", "{n} projects"), theme.text_dim),
                    (true, None) => (tr!("looking\u{2026}").to_string(), theme.text_faint),
                };
                self.list_row()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(mono.clone())
                            .text_size(px(12.5))
                            .text_color(theme.text)
                            .child(SharedString::from(root.clone())),
                    )
                    .child(div().flex_none().text_size(px(12.0)).text_color(color).child(SharedString::from(words)))
                    .child(named(
                        controls::icon_button(("forget-root", ix), assets::CLOSE, theme)
                            .on(Tone::Card)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.forget_root(forget.clone(), cx))),
                        move || format!("forget-root-{ix}"),
                    ))
            })
            .collect()
    }

    /// The usual places that are there and not named yet, each a chip that adds it with a press.
    fn root_suggestions(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let home = home();
        let named_folders: Vec<PathBuf> =
            self.config.project_roots.iter().filter_map(|root| projects::expand_root(root, home.as_deref())).collect();
        let usual: Vec<String> = home
            .as_deref()
            .map(|home| projects::usual_roots(home, &named_folders).into_iter().map(|folder| projects::shown(&folder, Some(home))).collect())
            .unwrap_or_default();
        usual
            .into_iter()
            .enumerate()
            .map(|(ix, shown)| {
                let take = shown.clone();
                named(
                    suggestion(("root-suggest", ix), SharedString::from(suggestion_words(&shown)), theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.add_root_named(take.clone(), window, cx))),
                    move || format!("root-suggest-{ix}"),
                )
                .into_any_element()
            })
            .collect()
    }

    /// The field of a typed path with Add, and the line under it where a refused path is told.
    fn root_add_row(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let field = self.text_box("root-field", &self.root_field, false, window, cx).flex_1();
        // Pressed with nothing typed it says what a folder looks like, so it is quiet until there is one and not off.
        let ready = !self.root_field.read(cx).text().trim().is_empty();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(div().flex().items_center().gap(px(controls::SM)).child(field).child(named(
                widgets::button("add-root", tr!("Add"), if ready { Kind::Primary } else { Kind::Secondary }, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_root(window, cx))),
                || "add-root".to_string(),
            )))
            .child(self.note_under_field(self.root_note.clone().map(SharedString::from)))
    }
}
