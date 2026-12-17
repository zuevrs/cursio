//! `Also works in`, in the open line of a project on the Projects page: the folders that the project keeps beside its own, so that one Thread can work in more than one repository, a front end and a
//! back end (`project_folders`).
//!
//! A folder is chosen the way every folder of Settings is: the system's picker, which a script answers with `answer_paths`. The page then says what would be kept BEFORE anything is: the real place
//! (a link is followed, and the name that was chosen is said as well), which agents can be given it, and that the Threads that run now, other projects and other computers are not changed. Only `Add` keeps it, and
//! what is kept is the very folder that was looked at (`Store::add` is given what the system called it, so a folder that was swapped for another meanwhile is refused). `Remove` asks first, says that nothing on the
//! disk is deleted, and takes the folder out of the project and out of nothing else: a Thread that has it keeps it until it restarts, as its head and the tip of its path say.
//!
//! Nothing is read from the disk in a frame: the folders, and what each is on the disk now, are read when the line opens and after each change.

use super::*;
use crate::project_folders::{self, Folder, Standing, Store, words};
use std::path::{Path, PathBuf};

/// What stands in the open line about the folders of its project.
#[derive(Default)]
pub(super) struct State {
    /// The project that the rest is about.
    of: Option<PathBuf>,
    /// What the project keeps now, in the order that the folders were added.
    folders: Vec<Folder>,
    /// What each of them is on the disk now, in the same order.
    standing: Vec<Standing>,
    /// Why the folders cannot be changed, where the file that keeps them cannot be read or was written by a newer build.
    unread: Option<String>,
    /// A folder that was chosen and waits for `Add` or `Cancel`, as it was when it was looked at.
    adding: Option<Folder>,
    /// The folder whose removal waits for the second press.
    removing: Option<String>,
    /// What the last press said where it could not do what was asked.
    said: Option<String>,
}

impl SettingsView {
    /// Reads what the open project keeps and what each folder is on the disk now: when its line opens, when the list of projects is said again, and after each change. Each folder is a question of its own
    /// to the disk (`standing::look_all`), so a folder on a share that does not answer is told as that and holds up nothing else.
    pub(super) fn reload_more_folders(&mut self) {
        let Some(root) = self.yours.open.then(|| self.yours_chosen()).flatten() else {
            self.yours.more = State::default();
            return;
        };
        let snapshot = Store::here().read();
        let folders = snapshot.folders_for("", &root).to_vec();
        let standing = project_folders::standing::look_all(&folders);
        let unread = snapshot.found().forbids_writing().map(|fault| words::fault(&fault));
        let keep = (self.yours.more.of.as_ref() == Some(&root)).then(|| (self.yours.more.adding.take(), self.yours.more.removing.take()));
        let (adding, removing) = keep.unwrap_or_default();
        // A question that is still being asked is kept only while what it is about is still there.
        let removing = removing.filter(|id| folders.iter().any(|folder| folder.id == *id));
        self.yours.more = State { of: Some(root), folders, standing, unread, adding, removing, said: None };
    }

    /// The block of the open project: the folders it keeps beside its own, each with its real place and a way to take it out, what that means for a Thread, and the way to add one.
    pub(super) fn more_folders_block(&self, ix: usize, root: &Path, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let more = &self.yours.more;
        let dim = |text: String| div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(text));
        let mut column = div().flex_none().flex().flex_col().gap(px(controls::SM)).child(div().text_size(px(13.0)).text_color(theme.text).child(tr!("Also works in")));
        if more.of.as_deref() != Some(root) {
            return column;
        }
        let labels = project_folders::labels(&more.folders.iter().collect::<Vec<_>>());
        for (at, folder) in more.folders.iter().enumerate() {
            column = column.child(self.more_folder_row(ix, at, folder, labels[at].clone(), root, cx));
        }
        let agents = crate::firstrun::and_list(&words::takers());
        column = match (&more.adding, more.folders.is_empty()) {
            (Some(adding), _) => column.child(self.more_adding(ix, root, adding, &agents, cx)),
            (None, true) => column.child(dim(tr!("No other folder: a Thread of this project works in its own folder").to_string())),
            (None, false) => column.child(dim(tr_f!("New Threads get these folders if their agent takes more than one: {agents}", agents = agents))),
        };
        if more.adding.is_none() {
            let probe = format!("project-folder-add-{ix}");
            let named_probe = probe.clone();
            let add = named(
                widgets::button(SharedString::from(probe), tr!("Add folder\u{2026}"), Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.more_choose(cx))),
                move || named_probe.clone(),
            );
            column = column.child(div().flex().items_center().child(add));
        }
        if let Some(unread) = &more.unread {
            column = column.child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.warn).child(SharedString::from(unread.clone())));
        }
        if let Some(said) = &more.said {
            column = column.child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.danger).child(SharedString::from(said.clone())));
        }
        column
    }

    /// One folder of the project: its name over its real place and what the disk says of it now, and `Remove`; with the question under it while its removal is asked.
    fn more_folder_row(&self, ix: usize, at: usize, folder: &Folder, name: String, root: &Path, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let more = &self.yours.more;
        let note = more.standing.get(at).and_then(words::standing_note);
        let mut parts = vec![project_folders::shown(&folder.path)];
        if !folder.chosen.is_empty() {
            parts.push(tr_f!("chosen as {place}", place = project_folders::shown(&folder.chosen)));
        }
        let id = folder.id.clone();
        let probe = format!("project-folder-remove-{ix}-{at}");
        let named_probe = probe.clone();
        let remove = named(
            widgets::button(SharedString::from(probe), tr!("Remove"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.more_remove_ask(id.clone(), cx))),
            move || named_probe.clone(),
        );
        let row = div()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(named(div().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(name)), move || format!("project-folder-{ix}-{at}")))
                    .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(parts.join("  \u{b7}  "))))
                    // What the disk says of it now stands on a line of its own in the warning's ink, so that the place stays quiet and only the fault is lit.
                    .children(note.map(|note| div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.warn).child(SharedString::from(note)))),
            )
            .child(remove);
        if more.removing.as_deref() != Some(folder.id.as_str()) {
            return div().flex().flex_col().child(row);
        }
        let project = self.config.project_label(root);
        let question = tr_f!(
            "Take {name} out of {project}? Nothing is deleted: {place} stays on the disk. A Thread that runs now keeps it until it restarts",
            name = labels_name(folder),
            project = project,
            place = project_folders::shown(&folder.path)
        );
        let (yes, no) = (format!("project-folder-remove-yes-{ix}-{at}"), format!("project-folder-remove-no-{ix}-{at}"));
        let (named_yes, named_no) = (yes.clone(), no.clone());
        // The question is a block of its own over the buttons: a place is a long word that a line shared with them would run past the edge of the card, as a block it breaks at its slashes.
        div()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(row)
            .child(div().text_size(px(12.5)).line_height(px(18.0)).text_color(theme.text).child(SharedString::from(question)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(named(
                        controls::destructive_button(SharedString::from(yes), tr!("Take it out"), true, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.more_remove_it(cx))),
                        move || named_yes.clone(),
                    ))
                    .child(named(
                        widgets::button(SharedString::from(no), tr!("Keep it"), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.more_remove_keep(cx))),
                        move || named_no.clone(),
                    )),
            )
    }

    /// What adding the folder that was chosen would do, said before it is done: where it really is, what it is for, and what it leaves alone; `Add` keeps it and `Cancel` lets it go.
    fn more_adding(&self, ix: usize, root: &Path, adding: &Folder, agents: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let line = |text: String, strong: bool| {
            div().text_size(px(if strong { 12.5 } else { 12.0 })).line_height(px(18.0)).text_color(if strong { theme.text } else { theme.text_dim }).child(SharedString::from(text))
        };
        let mut lines = vec![
            line(tr_f!("Add {folder} to {project}?", folder = labels_name(adding), project = self.config.project_label(root)), true),
            line(tr_f!("Real place: {place}", place = adding.path), false),
        ];
        if !adding.chosen.is_empty() {
            lines.push(line(tr_f!("You chose {place}, which leads here", place = project_folders::shown(&adding.chosen)), false));
        }
        lines.push(line(tr_f!("New Threads of this project can work there if their agent takes more than one folder: {agents}. Other agents keep to the folder of the project", agents = agents), false));
        lines.push(line(tr!("Threads that run now, other projects and other computers are not changed").to_string(), false));
        let (yes, no) = (format!("project-folder-add-yes-{ix}"), format!("project-folder-add-no-{ix}"));
        let (named_yes, named_no) = (yes.clone(), no.clone());
        div().flex().flex_col().gap(px(controls::SM)).children(lines).child(
            div()
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .child(named(
                    widgets::button(SharedString::from(yes), tr!("Add"), Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.more_add(cx))),
                    move || named_yes.clone(),
                ))
                .child(named(
                    widgets::button(SharedString::from(no), tr!("Cancel"), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.more_cancel(cx))),
                    move || named_no.clone(),
                )),
        )
    }

    /// `Add folder…`: the system's picker for a folder (a script answers it with `answer_paths`).
    fn more_choose(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(tr!("Add").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.more_chosen(&path, cx));
            }
        })
        .detach();
    }

    /// What the picker answered: the folder is looked at now (its real place, and what the system calls it) and the page says what adding it would do. Nothing is kept yet.
    pub(super) fn more_chosen(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(root) = self.yours.open.then(|| self.yours_chosen()).flatten() else { return };
        let (asked, chosen) = (root, path.to_path_buf());
        let looked = crate::stuck_disk::looked("project_folder_add", &chosen, {
            let chosen = chosen.clone();
            move || Store::here().preview("", &asked, &chosen)
        });
        self.yours.more.said = None;
        self.yours.more.removing = None;
        match looked {
            Some(Ok(folder)) => self.yours.more.adding = Some(folder),
            Some(Err(fault)) => {
                self.yours.more.adding = None;
                self.yours.more.said = Some(words::fault(&fault));
            }
            None => {
                self.yours.more.adding = None;
                self.yours.more.said = Some(tr!("The disk did not answer in time. Try again").to_string());
            }
        }
        cx.notify();
    }

    /// `Add`: the folder that was shown is kept for the project, and only if it is still the very folder that was shown.
    fn more_add(&mut self, cx: &mut Context<Self>) {
        let Some(adding) = self.yours.more.adding.take() else { return };
        let Some(root) = self.yours.more.of.clone() else { return };
        let chosen = PathBuf::from(&adding.path);
        let kept = crate::stuck_disk::looked("project_folder_add", &chosen, {
            let (chosen, root, identity) = (chosen.clone(), root, adding.folder);
            move || Store::here().add("", &root, &chosen, identity)
        });
        match kept {
            Some(Ok(_)) => self.reload_more_folders(),
            Some(Err(fault)) => {
                self.reload_more_folders();
                self.yours.more.said = Some(words::fault(&fault));
            }
            None => self.yours.more.said = Some(tr!("The disk did not answer in time. Try again").to_string()),
        }
        cx.notify();
    }

    /// `Cancel`: the folder that was shown is let go and nothing was kept.
    fn more_cancel(&mut self, cx: &mut Context<Self>) {
        self.yours.more.adding = None;
        cx.notify();
    }

    /// `Remove` on a folder: the question is asked about that folder, and nothing is changed yet.
    fn more_remove_ask(&mut self, id: String, cx: &mut Context<Self>) {
        self.yours.more.removing = Some(id);
        self.yours.more.said = None;
        cx.notify();
    }

    /// `Keep it`: the question goes, and the folder stays.
    fn more_remove_keep(&mut self, cx: &mut Context<Self>) {
        self.yours.more.removing = None;
        cx.notify();
    }

    /// `Take it out`: the folder is taken out of the project. Nothing on the disk is touched, and a Thread that has the folder keeps it until it restarts.
    fn more_remove_it(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.yours.more.removing.take() else { return };
        let result = Store::here().remove(&id);
        self.reload_more_folders();
        if let Err(fault) = result {
            self.yours.more.said = Some(words::fault(&fault));
        }
        cx.notify();
    }

    /// The lines a script reads for the open project: how many folders it keeps beside its own, then each with its real place and what the disk says of it, and what waits for a press.
    pub(super) fn more_folders_describe(&self) -> String {
        let more = &self.yours.more;
        if more.of.is_none() {
            return String::new();
        }
        let mut out = format!("  project folders: {} kept beside the project's own\n", more.folders.len());
        for (at, folder) in more.folders.iter().enumerate() {
            let state = match more.standing.get(at) {
                Some(Standing::Here(_)) => "here",
                Some(Standing::Missing) => "missing",
                Some(Standing::Changed) => "changed",
                Some(Standing::Unreadable(_)) => "unreadable",
                Some(Standing::Slow) => "slow",
                None => "unknown",
            };
            out.push_str(&format!("    folder {} | {} | {state}\n", labels_name(folder), folder.path));
        }
        if let Some(adding) = &more.adding {
            out.push_str(&format!("    adding: {}\n", adding.path));
        }
        if let Some(id) = &more.removing
            && let Some(folder) = more.folders.iter().find(|folder| folder.id == *id)
        {
            out.push_str(&format!("    removing: {}\n", folder.path));
        }
        if let Some(said) = &more.said {
            out.push_str(&format!("    said: {said}\n"));
        }
        out
    }
}

/// The last word of a folder's real place: what the page calls it in a sentence, where the list of names has not been made (the question and the preview name one folder).
fn labels_name(folder: &Folder) -> String {
    project_folders::labels(&[folder]).into_iter().next().unwrap_or_default()
}
