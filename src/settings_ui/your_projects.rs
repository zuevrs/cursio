//! The fold `Your projects` at the end of the Projects page (pack_wv_set_rest_a, rows 2 and 3 of the survey): the projects the window lists, one at a time. A project is called by its folder's name
//! until the person gives it a name, and has no logo until they give it one; both are written in the project's own table of the config (`[projects."/folder"]`, `name` and `logo`,
//! `config/project.rs`, `About`) and every place that draws the project draws them (`Config::project_label`). The fold is shut while no project has been named, and open by itself once one is
//! (`advanced_set`; a project taken out of the list opens it too). A choice of the project over the form, a name and a logo in two fields, `Use` (and Return in a field) and `Use the folder's name`, which takes both keys out;
//! under them where the project is set up and `Remove`, and the projects that were taken out, with `Put back` (`your_projects_remove.rs`).

use super::*;
use crate::config::project::{LOGO_MOST, NAME_MOST};
use std::path::PathBuf;

/// The name of the fold to the scripts and to `advanced_set`: `settings-advanced-your-projects`.
pub(super) const YOURS: &str = "your-projects";

/// The title of the fold, what is under it, and the words that find it.
pub(super) const YOURS_TITLE: &str = tr_const!("Your projects");
pub(super) const YOURS_ABOUT: &str = tr_const!("Give a project a name and a logo");
pub(super) const YOURS_WORDS: &str = "projects project rename name call called logo icon emoji mark label folder list";

/// What the fold says while the window lists no project.
const NO_PROJECT: &str = tr_const!("No project is listed yet. Open a folder and it is here.");

/// What the fold knows of the projects: the ones the window lists (the window says them when the settings open, and again when the file changes), and the one the form is about.
#[derive(Default)]
pub(super) struct Yours {
    /// The folders of the projects the window lists.
    pub(super) known: Vec<PathBuf>,
    /// The project the form is about: none is the one the person is in when it is listed, else the first one.
    pub(super) chosen: Option<PathBuf>,
    /// The project whose removal was asked for and waits for the second press (`your_projects_remove.rs`): the question is under the form while it is the one of the form.
    pub(super) asking: Option<PathBuf>,
}

/// Whether the config gives any project a name or a logo, or takes one out of the list: what opens the fold by itself.
pub(super) fn words_are_set(config: &Config) -> bool {
    !config.projects_given_words().is_empty() || !config.projects_removed().is_empty()
}

/// Why what is typed cannot be a name and a logo, or nothing when it can.
fn fault_of(name: &str, logo: &str) -> Option<String> {
    if crate::graphemes::clusters(name).count() > NAME_MOST {
        return Some(tr_f!("A name has {} letters at most", NAME_MOST));
    }
    if crate::graphemes::clusters(logo).count() > LOGO_MOST {
        return Some(tr_f!("A logo has {} characters at most", LOGO_MOST));
    }
    if name.contains(char::is_control) || logo.contains(char::is_control) {
        return Some(tr!("A name and a logo are one line of text").to_string());
    }
    None
}

/// Why what is typed cannot be a project's name, or nothing when it can: the palette's `Rename project...` asks the question the field of this fold asks, so a name is refused for the same reasons in both.
pub(crate) fn name_fault(name: &str) -> Option<String> {
    fault_of(name, "")
}

impl SettingsView {
    /// The projects the window lists, from the window: the fold is made of them, and the form shows the one in front.
    pub fn set_known_projects(&mut self, known: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.yours.known = known;
        // What is being typed in a field is left as it is: the fields hold what the file says once the keyboard is out of them.
        let typing = [&self.fields.project_name, &self.fields.project_logo].iter().any(|field| field.read(cx).focus.is_focused(window));
        if !typing {
            self.fill_project_fields(window, cx);
        }
        cx.notify();
    }

    /// The projects of the form's choice: the ones the window lists, less the ones the file takes out of the list (the window says its list again when the file changes, and what the file
    /// says now is not waited for).
    pub(super) fn yours_listed(&self) -> Vec<PathBuf> {
        self.yours.known.iter().filter(|root| !self.config.project_removed(root)).cloned().collect()
    }

    /// The project the form is about: the one that was chosen while it is listed, else the one the person is in when it is listed, else the first.
    pub(super) fn yours_chosen(&self) -> Option<PathBuf> {
        let listed = self.yours_listed();
        self.yours
            .chosen
            .clone()
            .filter(|root| listed.contains(root))
            .or_else(|| self.front.as_ref().map(|front| front.root.clone()).filter(|root| listed.contains(root)))
            .or_else(|| listed.first().cloned())
    }

    /// The fold, after the last part of the page, which nothing above it moves for.
    pub(super) fn your_projects_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let block = Item::Block { label: tr!(YOURS_TITLE), words: YOURS_WORDS, body: self.your_projects_block(window, cx).into_any_element() };
        vec![self.advanced_titled(YOURS, tr!(YOURS_TITLE), tr!(YOURS_ABOUT), vec![block], cx)]
    }

    /// The row the search reads for the fold, inside it, as `project_items` has it.
    pub(super) fn your_projects_searchable(&self) -> (&'static str, String, &'static str, Option<&'static str>) {
        (tr!(YOURS_TITLE), String::new(), YOURS_WORDS, Some(YOURS))
    }

    /// The form: the choice of the project, its name and its logo with the two buttons, what is refused, and how the project is drawn now.
    fn your_projects_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let Some(chosen) = self.yours_chosen() else {
            return div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .child(div().px(px(controls::MD)).text_size(px(12.0)).text_color(theme.text_dim).child(tr!(NO_PROJECT)))
                .children(self.taken_out_block(cx));
        };
        let listed = self.yours_listed();
        let labels: Vec<SharedString> = listed.iter().map(|root| SharedString::from(self.config.project_label(root))).collect();
        let at = listed.iter().position(|root| *root == chosen);
        let this = cx.entity();
        let roots = listed.clone();
        let on_pick = move |at: usize, window: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(root) = roots.get(at).cloned() {
                this.update(cx, |this, cx| this.choose_project(root, window, cx));
            }
        };
        let select = controls::select("your-project", labels, at, theme, on_pick).within(self.scroll.bounds()).stop(self.stop("your-project", cx));
        let (name, logo) = (self.fields.project_name.read(cx).text().trim().to_string(), self.fields.project_logo.read(cx).text().trim().to_string());
        let refused = fault_of(&name, &logo).map(SharedString::from);
        let name_field = self.text_box("your-project-name", &self.fields.project_name, refused.is_some(), window, cx).flex_1();
        let logo_field = self.text_box("your-project-logo", &self.fields.project_logo, refused.is_some(), window, cx).w(px(96.0));
        let line = SharedString::from(self.your_project_line(&chosen));
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(div().flex().items_center().gap(px(controls::SM)).px(px(controls::MD)).child(select))
            .child(div().flex().items_center().gap(px(controls::SM)).child(name_field).child(logo_field))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(named(
                        widgets::button("your-project-use", tr!("Use"), Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_project_words(window, cx))),
                        || "your-project-use".to_string(),
                    ))
                    .child(named(
                        widgets::button("your-project-reset", tr!("Use the folder's name"), Kind::Quiet, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.reset_project_words(window, cx))),
                        || "your-project-reset".to_string(),
                    )),
            )
            .child(self.note_under_field(refused))
            .child(div().px(px(controls::MD)).text_size(px(12.0)).text_color(theme.text_dim).child(line))
            .child(self.project_setup_block(&chosen, cx))
            .children(self.taken_out_block(cx))
    }

    /// What is said under the form: what the project is drawn as (where it is set up is the block under it, `project_setup_block`).
    pub(super) fn your_project_line(&self, root: &std::path::Path) -> String {
        tr_f!("Drawn as {drawn}", drawn = self.config.project_label(root))
    }

    /// The lines a script reads for the fold: how many projects are listed and given words, and the project of the form with the name it is drawn by.
    pub(super) fn your_projects_describe(&self) -> String {
        let listed = self.yours_listed();
        let given = listed.iter().filter(|root| self.config.project_about(root) != crate::config::project::About::default()).count();
        let head = format!("  your projects: {} listed, {given} given words\n", listed.len());
        match self.yours_chosen() {
            Some(root) => format!("{head}  your project: {:?} drawn as {:?}\n", crate::projects::name_of(&root), self.config.project_label(&root)) + &self.your_projects_taken_out_describe(),
            None => head + &self.your_projects_taken_out_describe(),
        }
    }

    /// A press on a project of the choice: the form is about it, and its fields hold what it was given.
    fn choose_project(&mut self, root: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.yours.chosen = Some(root);
        self.yours.asking = None;
        self.fill_project_fields(window, cx);
        cx.notify();
    }

    /// The two fields hold what the project of the form was given, and nothing where it was given none.
    fn fill_project_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let about = self.yours_chosen().map(|root| self.config.project_about(&root)).unwrap_or_default();
        let (name, logo) = (about.name.unwrap_or_default(), about.logo.unwrap_or_default());
        self.fields.project_name.update(cx, |field, cx| field.preset(&name, window, cx));
        self.fields.project_logo.update(cx, |field, cx| field.preset(&logo, window, cx));
    }

    /// What was typed is the project's name and logo: only what differs from what it has is written, and a field left empty takes its key out. What is too long is refused under the
    /// field and nothing is written.
    pub(super) fn use_project_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let Some(root) = self.yours_chosen() else { return };
        let (name, logo) = (self.fields.project_name.read(cx).text().trim().to_string(), self.fields.project_logo.read(cx).text().trim().to_string());
        if fault_of(&name, &logo).is_some() {
            cx.notify();
            return;
        }
        let (now, key) = (self.config.project_about(&root), self.project_key_of(&root));
        let said = |text: String| Some(text).filter(|text| !text.is_empty());
        if said(name.clone()) != now.name {
            self.pick(Pick::ProjectName(key.clone(), said(name)), cx);
        }
        if said(logo.clone()) != now.logo {
            self.pick(Pick::ProjectLogo(key, said(logo)), cx);
        }
        cx.notify();
    }

    /// The folder as the config writes the table of the project: the table that is there already, as the file spells it, else the folder itself, so that a project is never given a second table.
    pub(super) fn project_key_of(&self, root: &std::path::Path) -> String {
        self.config.project_table_key(root).map_or_else(|| root.to_string_lossy().into_owned(), str::to_string)
    }

    /// The folder's name and no logo again: the fields are emptied and the keys that were set go.
    pub(super) fn reset_project_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fields.project_name.update(cx, |field, cx| field.clear(window, cx));
        self.fields.project_logo.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        let Some(root) = self.yours_chosen() else { return };
        let (now, key) = (self.config.project_about(&root), self.project_key_of(&root));
        if now.name.is_some() {
            self.pick(Pick::ProjectName(key.clone(), None), cx);
        }
        if now.logo.is_some() {
            self.pick(Pick::ProjectLogo(key, None), cx);
        }
        cx.notify();
    }

    /// Types into the two fields, in place of what was there. Only the window tests type into them: no script step names these fields, so it is not built into the app.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn type_project_words(&mut self, name: &str, logo: &str, window: &mut Window, cx: &mut Context<Self>) {
        for (field, text) in [(&self.fields.project_name, name), (&self.fields.project_logo, logo)] {
            field.update(cx, |field, cx| {
                field.clear(window, cx);
                field.type_text(text, window, cx);
            });
        }
    }
}
