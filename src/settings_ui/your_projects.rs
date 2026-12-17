//! What a person does to ONE project, from its line in the list at the head of the Projects page (`projects_list.rs`): the projects the window lists, one at a time. A project is called by its folder's name
//! until the person gives it a name, and has no logo until they give it one; both are written in the project's own table of the config (`[projects."/folder"]`, `name` and `logo`,
//! `config/project.rs`, `About`) and every place that draws the project draws them (`Config::project_label`). The open line has a name and a logo in two fields, `Use` (and Return in a field) and
//! `Use the folder's name`, which takes both keys out; under them where the project is set up and `Remove`, and the projects that were taken out stand under the list with `Put back`
//! (`your_projects_remove.rs`).

use super::*;
use crate::config::project::{LOGO_MOST, NAME_MOST};
use std::path::PathBuf;

/// The title of the list, and the words that find it.
pub(super) const YOURS_TITLE: &str = tr_const!("Your projects");
pub(super) const YOURS_WORDS: &str = "projects project rename name call called logo icon emoji mark label folder list default agent branch remove";

/// What the list says while the window lists no project.
pub(super) const NO_PROJECT: &str = tr_const!("No project yet. Open a folder, or add a folder of projects below.");

/// What the list knows of the projects: the ones the window lists (the window says them when the settings open, and again when the file changes), and the one whose line is open.
#[derive(Default)]
pub(super) struct Yours {
    /// The folders of the projects the window lists.
    pub(super) known: Vec<PathBuf>,
    /// The branch each of them has checked out, read once when the list is said (a folder that is no repository has none).
    pub(super) branches: std::collections::HashMap<PathBuf, String>,
    /// The project the open line is about: none is the one the person is in when it is listed, else the first one.
    pub(super) chosen: Option<PathBuf>,
    /// Whether the line of `chosen` is open: every line is shut until a press opens one.
    pub(super) open: bool,
    /// The project whose removal was asked for and waits for the second press (`your_projects_remove.rs`): the question is under the form while it is the one of the form.
    pub(super) asking: Option<PathBuf>,
    /// The project that the person chose in the strip at the top of the pages (`project_scope.rs`): `This project` is this one while it is still listed, and the front tab's when none was chosen.
    pub(super) scoped: Option<PathBuf>,
    /// The projects that the strip can name, made once the list or the file changes and not at each row of a page (`project_scope::SettingsView::refresh_choices`).
    pub(super) choices: Vec<super::project_scope::Front>,
    /// The project that the strip named on the Projects page, whose line the next frame opens (the choice is made without a window, and the fields of the line need one).
    pub(super) follow: Option<PathBuf>,
    /// The folders that the open project keeps beside its own, and what waits for a press (`more_folders.rs`).
    pub(super) more: super::more_folders::State,
}

/// Why what is typed cannot be a name and a logo, or nothing when it can.
pub(super) fn fault_of(name: &str, logo: &str) -> Option<String> {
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
        let before = std::mem::take(&mut self.yours.branches);
        self.yours.branches = known.iter().filter_map(|root| branch_kept(root, &before, branch_of).map(|branch| (root.clone(), branch))).collect();
        self.yours.known = known;
        self.refresh_choices();
        self.reload_more_folders();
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

    /// The project the open line is about: the one that was chosen while it is listed, else the one the person is in when it is listed, else the first.
    pub(super) fn yours_chosen(&self) -> Option<PathBuf> {
        let listed = self.yours_listed();
        self.yours
            .chosen
            .clone()
            .filter(|root| listed.contains(root))
            .or_else(|| self.front.as_ref().map(|front| front.root.clone()).filter(|root| listed.contains(root)))
            .or_else(|| listed.first().cloned())
    }

    /// What is said under the form: what the project is drawn as (where it is set up is the block under it, `project_setup_block`).
    pub(super) fn your_project_line(&self, root: &std::path::Path) -> String {
        tr_f!("Drawn as {drawn}", drawn = self.config.project_label(root))
    }

    /// A press on the line of a project: it opens, with the fields holding what the project was given, or, where it was the open one, shuts.
    pub(super) fn toggle_project(&mut self, root: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.yours.open && self.yours.chosen.as_ref() == Some(&root) {
            self.yours.open = false;
        } else {
            self.yours.chosen = Some(root);
            self.yours.open = true;
            self.fill_project_fields(window, cx);
        }
        self.yours.asking = None;
        self.reload_more_folders();
        cx.notify();
    }

    /// The two fields hold what the project of the form was given, and nothing where it was given none.
    pub(super) fn fill_project_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

/// The branch of `root` as `read` says it of the disk, asked on a thread of its own and waited for a blink (`stuck_disk`): the window lists every project it knows and says them again at every change of the
/// file, so a project on a mount that does not answer must hold neither. A project that did not answer keeps the branch it had (`before`) and is asked again the next time.
fn branch_kept(root: &std::path::Path, before: &std::collections::HashMap<PathBuf, String>, read: impl FnOnce(&std::path::Path) -> Option<String> + Send + 'static) -> Option<String> {
    let asked = root.to_path_buf();
    match crate::stuck_disk::looked_in("branch", root, move || read(&asked)) {
        Some(branch) => branch,
        None => before.get(root).cloned(),
    }
}

/// The branch that the folder of a project has checked out: what `.git/HEAD` names, read where the folder keeps it (a Worktree has a `.git` file that says where). Nothing for a folder that
/// is no repository, a head that is detached, or a file that cannot be read.
pub(super) fn branch_of(root: &std::path::Path) -> Option<String> {
    let dot_git = root.join(".git");
    let git_dir = if dot_git.is_file() {
        let said = std::fs::read_to_string(&dot_git).ok()?;
        let place = said.trim().strip_prefix("gitdir:")?.trim();
        let place = std::path::Path::new(place);
        if place.is_absolute() { place.to_path_buf() } else { root.join(place) }
    } else {
        dot_git
    };
    let head = std::fs::read_to_string(git_dir.join("HEAD")).ok()?;
    head.trim().strip_prefix("ref: refs/heads/").map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stuck_disk::place_of;
    use crate::testkit::stuck_disk::{hold_out, until_back};
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn a_project_that_answers_says_the_branch_it_says_and_none_when_it_says_none() {
        let root = crate::testkit::scratch::fresh("yours-branch").join("project");
        let kept = HashMap::from([(root.clone(), "was".to_string())]);
        assert_eq!(branch_kept(&root, &kept, |_| Some("main".to_string())), Some("main".to_string()));
        assert_eq!(branch_kept(&root, &kept, |_| None), None, "a head that is detached has no branch, whatever it had before");
    }

    #[test]
    fn a_project_that_does_not_answer_holds_no_list_and_keeps_the_branch_it_had() {
        let parent = crate::testkit::scratch::fresh("yours-stuck");
        let root = parent.join("project");
        let place = place_of("branch", &parent);
        let release = hold_out(&place);
        let kept = HashMap::from([(root.clone(), "feature".to_string())]);
        let asked = Arc::new(AtomicUsize::new(0));
        let counted = asked.clone();
        let said = branch_kept(&root, &kept, move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
            Some("main".to_string())
        });
        assert_eq!(said, Some("feature".to_string()), "the branch it had stays while it does not answer");
        assert_eq!(asked.load(Ordering::SeqCst), 0, "the folder is not asked a second time while the first question is out");
        assert_eq!(branch_kept(&root, &HashMap::new(), |_| Some("main".to_string())), None, "a project that was not heard of before has none until it answers");
        release.send(()).unwrap();
        until_back(&place);
        assert_eq!(branch_kept(&root, &kept, |_| Some("main".to_string())), Some("main".to_string()), "it is asked again once it has come back");
    }
}
