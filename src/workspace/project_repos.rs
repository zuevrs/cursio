//! The repositories that the Thread in front works in, and the panel at the right turned to one of them.
//!
//! The panel (the files and the changes) follows the folder of the pane in front. A Thread whose agent has more folders than its own (the folders that its Project keeps: `project_folders`) works in more than one
//! repository, and the panel shows one at a time: a row of plain words over it names them, the one that is shown is lit, and a press turns the panel to another. What is offered is what the agent HAS (the folders
//! its engine told, `Terminal::project_folders_told`), never what a setting names; the choice is made for the pane in front and is let go when another pane is in front or the agent no longer has the folder, and the
//! panel is then back on the folder of the pane.
//!
//! Every button of the panel acts on the repository that is shown, which is the one whose name is lit. What would put a request on the agent's line is not offered while another repository than the Thread's own is
//! shown: the agent works in the folder it was started in, and a "commit" on its line would be taken for that one. The review of the listed changes is still offered, and names the folder it is about; so do the
//! lines, the pieces and the comments of a change that are put on the agent's prompt (`told_where_it_is`), for two repositories may each have a file of the same name.

use super::*;
use crate::project_folders::place_labels;

/// One repository of the Thread in front, as the row over the panel names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Repo {
    /// The folder that the panel follows when this one is chosen.
    pub place: PathBuf,
    /// What its word says: the folder's last name, or its place where another repository of the list ends in the same name.
    pub label: String,
    /// The Thread's own folder, which the panel follows when none is chosen.
    pub own: bool,
}

/// The repository that the panel was turned to, and the pane that it was turned for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Turned {
    pub pane: PaneId,
    pub place: PathBuf,
}

/// What the row takes of the panel's height, for the body under it to be told how much room it has (a row of words that wraps is taller, and the body is then as much shorter: the panel is flex all the same).
pub(super) const BAR_HEIGHT: f32 = controls::SEGMENT_TRACK + crate::design::XS;

/// The repositories to offer for a Thread whose own folder is `own` and whose agent has `also` besides: its own first, then the others in the order they were told, each once (a folder that was given twice, as
/// the same words, is one). None where there is no other: a Thread with one folder has no row.
pub(super) fn repos_of(own: &Path, also: &[PathBuf]) -> Vec<Repo> {
    let mut places: Vec<PathBuf> = vec![own.to_path_buf()];
    for place in also {
        if !places.iter().any(|kept| crate::os_fs::same_place(kept, place)) {
            places.push(place.clone());
        }
    }
    if places.len() < 2 {
        return Vec::new();
    }
    let words: Vec<String> = places.iter().map(|place| place.to_string_lossy().into_owned()).collect();
    let names = place_labels(&words.iter().map(String::as_str).collect::<Vec<_>>());
    places.into_iter().zip(names).enumerate().map(|(ix, (place, label))| Repo { place, label, own: ix == 0 }).collect()
}

/// The folder that the panel is turned to, when the choice still holds: the pane in front is the one it was made for and the agent still has the folder. None when none was made or it no longer holds.
pub(super) fn kept_turn(turned: Option<&Turned>, front: Option<PaneId>, also: &[PathBuf]) -> Option<PathBuf> {
    let turned = turned?;
    (front == Some(turned.pane) && also.iter().any(|place| crate::os_fs::same_place(place, &turned.place))).then(|| turned.place.clone())
}

impl Workspace {
    /// The folder of the Thread in front and the folders its agent has besides: none for a pane that is not a Thread of this Computer, for one with no folder, and for one whose agent has no more than its own.
    fn thread_places(&self, cx: &gpui_kit::App) -> Option<(PathBuf, Vec<PathBuf>)> {
        if self.machine.is_some() {
            return None;
        }
        let terminal = self.focused_pane()?.terminal.read(cx);
        let own = terminal.cwd.clone()?;
        let also = crate::project_folders::words::head_places(terminal.project_folders_told());
        (!also.is_empty()).then_some((own, also))
    }

    /// The repositories that the Thread in front works in, for the row over the panel: none unless it works in more than one.
    pub(super) fn thread_repos(&self, cx: &gpui_kit::App) -> Vec<Repo> {
        match self.thread_places(cx) {
            Some((own, also)) => repos_of(&own, &also),
            None => Vec::new(),
        }
    }

    /// The folder that the panel at the right follows: the one it was turned to while that holds (`kept_turn`), else the folder of the pane in front. A choice that no longer holds is let go here, so that
    /// the panel goes back to the pane by itself.
    pub(super) fn panel_directory(&mut self, cx: &gpui_kit::App) -> Option<PathBuf> {
        let front = self.tabs.get(self.active).map(|tab| tab.focused);
        // The list that puts the repositories together is the choice of one pane and holds while that pane works in more than one repository.
        if self.files.repos.together.is_some() && (self.files.repos.together != front || self.thread_places(cx).is_none()) {
            self.files.repos.together = None;
        }
        if self.files.turned.is_none() {
            return self.current_directory(cx);
        }
        let also = self.thread_places(cx).map(|(_, also)| also).unwrap_or_default();
        match kept_turn(self.files.turned.as_ref(), front, &also) {
            Some(place) => Some(place),
            None => {
                self.files.turned = None;
                self.current_directory(cx)
            }
        }
    }

    /// Turns the panel to `place`, a folder that the Thread in front has besides its own, or back to its own folder (`None`).
    pub(super) fn turn_panel_to(&mut self, place: Option<PathBuf>, cx: &mut Context<Self>) {
        // A file that was pressed and waits for the panel is not looked at after another turn: the person's last word is the one that holds.
        self.files.repos.let_go_of_the_press();
        let front = self.tabs.get(self.active).map(|tab| tab.focused);
        let turned = match (front, place) {
            (Some(pane), Some(place)) => Some(Turned { pane, place }),
            _ => None,
        };
        // A repository is chosen by name: the list that puts them together is let go, even where the choice is the one that already holds.
        let was_together = self.files.repos.together.take().is_some();
        if self.files.turned == turned {
            if was_together {
                cx.notify();
            }
            return;
        }
        self.files.turned = turned;
        cx.notify();
    }

    /// Whether the panel shows a repository other than the Thread's own, so that what it offers to ask of the agent would be taken for the agent's own folder.
    pub(super) fn panel_is_turned(&self) -> bool {
        self.files.turned.is_some()
    }

    /// What a Thread's draft is given about a change (lines of it, a piece, the comments on it), told where it is when the panel shows a repository other than the Thread's own: `folder` is where
    /// the change was read, and the words end with it as the review of the listed changes does (`for_the_agent::with_origin`). With the panel on the Thread's own folder the words are not touched.
    pub(super) fn told_where_it_is(&self, words: String, folder: &Path) -> String {
        crate::project_folders::for_the_agent::with_origin(words, self.panel_is_turned().then_some(folder))
    }

    /// `told_where_it_is` for lines of what separates two commits (`from`, then `to`, whole, as the words name them): where the panel shows another repository than the Thread's own, the words end with the folder and
    /// with the two commits to be named by their hashes there (`for_the_agent::with_pair_origin`), so that the way back to both versions is in the words and does not go by HEAD or a branch.
    pub(super) fn told_where_the_pair_is(&self, words: String, folder: &Path, from: &str, to: &str) -> String {
        crate::project_folders::for_the_agent::with_pair_origin(words, self.panel_is_turned().then_some(folder), from, to)
    }

    /// The row of plain words over the files and the changes that names the repositories of the Thread in front and lights the one that is shown, with its branch where that is known. Its words are the folders'
    /// own names; a tip says where each is. None unless the Thread works in more than one repository.
    pub(super) fn repo_bar(&self, view: card::View, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !matches!(view, card::View::Files | card::View::Changes) {
            return None;
        }
        let repos = self.thread_repos(cx);
        if repos.is_empty() {
            return None;
        }
        let theme = self.theme;
        let shown = self.files.turned.as_ref().map(|turned| turned.place.clone());
        let branch = self.files.tree.as_ref().and_then(|tree| tree.branch()).map(str::to_string);
        // Over the Changes each word also says how many files have changed in its repository, and a last word lists them all together (`repo_changes.rs`).
        let counting = view == card::View::Changes;
        let together = counting && self.repos_together();
        let mut counts: Vec<Option<(usize, bool)>> = Vec::new();
        let mut row = div().flex_none().flex().flex_wrap().items_center().gap(px(2.0)).px(px(crate::design::SM)).pt(px(crate::design::XS));
        for (ix, repo) in repos.iter().enumerate() {
            let chosen = !together
                && match &shown {
                    Some(place) => !repo.own && crate::os_fs::same_place(place, &repo.place),
                    None => repo.own,
                };
            let changed = if counting { self.repo_changed(repo, self.repo_is_live(repo)) } else { None };
            counts.push(changed);
            let words = repo_changes::segment_words(&repo.label, branch.as_deref().filter(|_| chosen), changed);
            let name = format!("files-repo-{ix}");
            let place = (!repo.own).then(|| repo.place.clone());
            let (clicked, keyed) = (place.clone(), place);
            row = row.child(self.card_stop(
                &name,
                probe::named(
                    controls::segment(SharedString::from(name.clone()), words, chosen, theme)
                        .px(px(crate::design::SM))
                        .tooltip(widgets::tip_of(repo.place.display().to_string(), None, theme))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.turn_panel_to(clicked.clone(), cx))),
                    {
                        let name = name.clone();
                        move || name
                    },
                ),
                crate::design::Form::Chip.corner(),
                window,
                cx,
                move |this, _, cx| this.turn_panel_to(keyed.clone(), cx),
            ));
        }
        if counting {
            let name = "files-repo-all";
            let words = repo_changes::segment_words(tr!("All"), None, repo_changes::total_changed(&counts));
            row = row.child(self.card_stop(
                name,
                probe::named(
                    controls::segment(SharedString::from(name), words, together, theme)
                        .px(px(crate::design::SM))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.show_all_repos(cx))),
                    move || name.to_string(),
                ),
                crate::design::Form::Chip.corner(),
                window,
                cx,
                |this, _, cx| this.show_all_repos(cx),
            ));
        }
        Some(row.into_any_element())
    }

    /// What a script is told of the row: the repositories of the Thread in front by name, the one that the panel is turned to marked with a `*` before its name, none of them where the Thread has one folder.
    pub(super) fn repos_describe(&self, out: &mut String, cx: &gpui_kit::App) {
        let repos = self.thread_repos(cx);
        if repos.is_empty() {
            return;
        }
        let shown = self.files.turned.as_ref().map(|turned| &turned.place);
        let told: Vec<String> = repos
            .iter()
            .map(|repo| {
                let chosen = match shown {
                    Some(place) => !repo.own && crate::os_fs::same_place(place, &repo.place),
                    None => repo.own,
                };
                format!("{}{}", if chosen { "*" } else { "" }, repo.label)
            })
            .collect();
        out.push_str(&format!("repos: {}\n", told.join(" | ")));
    }
}
