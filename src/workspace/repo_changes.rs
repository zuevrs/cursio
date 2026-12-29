//! What each repository of the Thread in front has changed: the counts in the row over the Changes, and the list that puts the repositories together under their names (`project_repos.rs`).
//!
//! The panel reads and watches the one repository that it shows. The others of the row are looked at here: one at a time, away from the keys, every little while and only while the Changes are in front, and only
//! the folders that the agent HAS (the row is made of those and of the Thread's own). A folder that is not in the row is never asked, what was read of one that leaves the row is let go of at once, and a
//! repository that does not answer marks only its own count. Nothing is done to a repository from the list: a press on a file turns the panel to its repository and, once the panel stands on that folder, looks at the
//! change of that file there (`look_step`); every button acts on that one repository alone.

use super::card::{GROUP_GAP, GROUP_HEAD, calm, said};
use super::project_repos::Repo;
use super::*;
use crate::design::{Form, Lit, Shaped, Surface as _};
use crate::disk::{Change, Mark};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// How long what was read of a repository holds before it is read again.
const HOLDS: Duration = Duration::from_secs(10);

/// How often a pressed file is looked for in the panel, which comes to its folder in a blink.
const LOOK_EVERY: Duration = Duration::from_millis(50);

/// How long a press waits for the panel to come to its folder (one that does not answer is never come to): past it the press is let go of and nothing is opened.
pub(super) const LOOK_WITHIN: Duration = Duration::from_secs(4);

/// The most files that the list names under one repository; what is past them is said once, as the list of the Changes says it.
const MOST_NAMED: usize = 200;

/// What git said of the changes of one repository, and when it said.
pub(super) struct Got {
    pub(super) at: Instant,
    /// The changes as `disk::status` lists them; none where git did not say, and the count of that repository is then not known.
    pub(super) said: Option<Vec<Change>>,
}

/// What the panel keeps of the repositories besides the one that it shows.
#[derive(Default)]
pub(super) struct Reads {
    /// What was read of each repository of the row that the panel does not show.
    pub(super) got: HashMap<PathBuf, Got>,
    /// The repository that is being read, and the reading: dropped with the repository when it leaves the row.
    asking: Option<(PathBuf, Task<()>)>,
    /// The pane for which the repositories are listed together in place of the changes of one (`show_all_repos`): the choice of the row's last word, let go with the others.
    pub(super) together: Option<PaneId>,
    /// The repositories whose files are not listed under their name.
    folded: HashSet<PathBuf>,
    scroll: ScrollHandle,
    /// The file that was pressed in the list, until its change is looked at or the press is let go of (`look_step`), and the task that waits for the panel to come to its folder: dropped with the press.
    looking: Option<Pressed>,
    look_task: Option<Task<()>>,
}

impl Reads {
    /// Lets go of a press that waits for the panel: a new turn of the panel, another word of the row or another press is the person's word after it, and what was waited for is not looked at.
    pub(super) fn let_go_of_the_press(&mut self) {
        self.looking = None;
        self.look_task = None;
    }

    /// The folder of the file that was pressed and waits for the panel to come to it, if one does: the press is the file and the task that waits, and neither is ever kept without the other.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn waiting_for(&self) -> Option<&Path> {
        match (&self.looking, &self.look_task) {
            (Some(pressed), Some(_)) => Some(pressed.root.as_path()),
            _ => None,
        }
    }
}

/// The repository to read next among `places` (those of the row that the panel does not show): the one that was never read, else the one read longest ago, once what it said has outlived `holds`. None while all hold.
pub(super) fn next_to_read<'a>(places: &'a [PathBuf], got: &HashMap<PathBuf, Got>, now: Instant, holds: Duration) -> Option<&'a PathBuf> {
    places
        .iter()
        .filter(|place| got.get(*place).is_none_or(|got| now.saturating_duration_since(got.at) >= holds))
        .min_by_key(|place| got.get(*place).map(|got| got.at))
}

/// Lets go of what was read of a place that is not among `places`: a folder that the agent no longer has leaves no count and no file behind.
pub(super) fn keep_only(got: &mut HashMap<PathBuf, Got>, places: &[PathBuf]) {
    got.retain(|place, _| places.iter().any(|kept| crate::os_fs::same_place(kept, place)));
}

/// The word of a repository in the row: its name, the branch when it is the one that is lit, and how many files have changed in it where that is known and not none (`changed` is the count and whether it
/// is a lower bound, written as the lists of changes write it).
pub(super) fn segment_words(label: &str, branch: Option<&str>, changed: Option<(usize, bool)>) -> String {
    let mut words = label.to_string();
    if let Some(branch) = branch {
        words.push_str(" \u{b7} ");
        words.push_str(branch);
    }
    if let Some((count, cut)) = changed.filter(|(count, _)| *count > 0) {
        words.push_str(" \u{b7} ");
        words.push_str(&crate::diff::at_least(count, cut));
    }
    words
}

/// How many files have changed in all the repositories of the row, when the count of each is known: none while one of them is not, for a sum of what is known would say less than is so.
pub(super) fn total_changed(counts: &[Option<(usize, bool)>]) -> Option<(usize, bool)> {
    counts.iter().try_fold((0, false), |(sum, cut), count| count.map(|(count, more)| (sum + count, cut || more)))
}

/// A file that was pressed in the list that puts the repositories together, until its change is looked at or the press is let go of.
pub(super) struct Pressed {
    /// The pane that was in front, the Thread the press was made for.
    pub(super) pane: PaneId,
    /// The folder of the file's repository: where its change is read, and where the panel has to stand for it to be looked at.
    pub(super) root: PathBuf,
    /// The folder that the panel was turned to for the press; none for the Thread's own, which the panel follows when none is chosen.
    pub(super) turned: Option<PathBuf>,
    /// The change as git said it in that folder.
    pub(super) change: Change,
    pub(super) at: Instant,
}

/// What stands when a pressed file is looked for, as far as it decides anything.
pub(super) struct Standing<'a> {
    /// The pane in front.
    pub(super) front: Option<PaneId>,
    /// The folders that the Thread in front has: its own and those its agent has besides.
    pub(super) allowed: &'a [PathBuf],
    /// The Changes are in front in an open panel.
    pub(super) shown: bool,
    /// The repositories are listed together again.
    pub(super) together: bool,
    /// The folder that the panel is turned to; none while it follows the Thread's own.
    pub(super) turned: Option<&'a Path>,
    /// The folder that the panel's tree is of.
    pub(super) tree: Option<&'a Path>,
    pub(super) now: Instant,
}

/// What is done with a pressed file at this look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    /// The panel is not on the folder yet.
    Wait,
    /// The panel stands on the folder: the change is looked at now.
    Open,
    /// What the press was made for does not stand any more: nothing is opened.
    Drop,
}

fn same(one: &Path, other: &Path) -> bool {
    crate::os_fs::same_place(one, other)
}

/// What to do with a pressed file now. Its change is looked at only where the panel stands on the folder of its repository, so that what is shown is read in that folder and a file of the same name in another repository is
/// never shown for it; and only while all that the press was made for holds: its pane is in front, the Changes are shown, the repositories are not listed together again, the panel is turned as the press turned it, the
/// Thread still has the folder (one that it no longer has is not read) and `LOOK_WITHIN` has not passed.
pub(super) fn look_step(pressed: &Pressed, standing: &Standing<'_>) -> Look {
    let turned_as_pressed = match (pressed.turned.as_deref(), standing.turned) {
        (Some(was), Some(now)) => same(was, now),
        (None, None) => true,
        _ => false,
    };
    let holds = standing.front == Some(pressed.pane)
        && standing.shown
        && !standing.together
        && turned_as_pressed
        && standing.allowed.iter().any(|kept| same(kept, &pressed.root))
        && standing.now.saturating_duration_since(pressed.at) <= LOOK_WITHIN;
    if !holds {
        return Look::Drop;
    }
    if standing.tree.is_some_and(|tree| same(tree, &pressed.root)) { Look::Open } else { Look::Wait }
}

impl Workspace {
    /// Whether the Changes show the repositories of the Thread in front together (the last word of the row), in place of the changes of one.
    pub(super) fn repos_together(&self) -> bool {
        self.files.repos.together.is_some() && self.files.card.view == card::View::Changes
    }

    /// How many files have changed in `repo`, as far as that is known, and whether the count is a lower bound: the panel's own count for the repository that it shows (`live`), what was read of the others.
    pub(super) fn repo_changed(&self, repo: &Repo, live: bool) -> Option<(usize, bool)> {
        if live {
            let tree = self.files.tree.as_ref().filter(|tree| !tree.changes_failed())?;
            return Some((tree.changed(), tree.changes_cut()));
        }
        let list = self.files.repos.got.get(&repo.place)?.said.as_ref()?;
        Some((list.len(), crate::disk::is_cut(list.len())))
    }

    /// Whether the panel's own tree is of `repo`: its changes are the ones that the panel keeps up to date.
    pub(super) fn repo_is_live(&self, repo: &Repo) -> bool {
        self.files.tree.as_ref().is_some_and(|tree| crate::os_fs::same_place(tree.root(), &repo.place))
    }

    /// The row's last word: the repositories of the Thread in front are listed together, each under its name with the files that have changed in it. The panel goes back to the folder of the pane, a change that was
    /// looked at is put away (it was of one repository, and the list has no room for it), and a press on a file turns the panel to the repository that it is in and looks at the change there (`repo_look`). A press
    /// that still waits for the panel is let go of: the word of the row is the person's last.
    pub(super) fn show_all_repos(&mut self, cx: &mut Context<Self>) {
        self.files.repos.let_go_of_the_press();
        let front = self.tabs.get(self.active).map(|tab| tab.focused);
        if self.files.repos.together == front && self.files.turned.is_none() {
            return;
        }
        self.files.turned = None;
        self.files.repos.together = front;
        self.files.card.put_pile_away();
        cx.notify();
    }

    /// Folds the files of a repository into its name in the list that puts them together, or lists them again.
    fn repos_fold(&mut self, place: &Path, cx: &mut Context<Self>) {
        if !self.files.repos.folded.remove(place) {
            self.files.repos.folded.insert(place.to_path_buf());
        }
        cx.notify();
    }

    /// Reads what the repositories of the row besides the one that the panel shows have changed, one at a time and every `HOLDS`, while the Changes are in front. Called with every frame; it does something only when a
    /// repository is due. A Thread with one folder has no row and nothing here is read for it.
    pub(super) fn repos_follow(&mut self, cx: &mut Context<Self>) {
        let places: Vec<PathBuf> = self.thread_repos(cx).into_iter().map(|repo| repo.place).collect();
        keep_only(&mut self.files.repos.got, &places);
        let left = |place: &Path| !places.iter().any(|kept| crate::os_fs::same_place(kept, place));
        if self.files.repos.asking.as_ref().is_some_and(|(asked, _)| left(asked)) {
            self.files.repos.asking = None;
        }
        if places.is_empty() || self.files.repos.asking.is_some() {
            return;
        }
        let shown = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf());
        let others: Vec<PathBuf> = places.iter().filter(|place| !shown.as_ref().is_some_and(|shown| crate::os_fs::same_place(shown, place))).cloned().collect();
        let Some(place) = next_to_read(&others, &self.files.repos.got, Instant::now(), HOLDS).cloned() else { return };
        let (asked, answers) = (place.clone(), place.clone());
        let task = cx.spawn(async move |this, cx| {
            let said = cx.background_executor().spawn(async move { if asked.is_dir() { crate::disk::status(&asked).ok() } else { None } }).await;
            let _ = this.update(cx, |this, cx| this.repo_read(answers, said, cx));
        });
        self.files.repos.asking = Some((place, task));
    }

    /// What git said of `place` is kept, unless the folder has left the row in the meantime, and the window is drawn again when it is other than it was.
    fn repo_read(&mut self, place: PathBuf, said: Option<Vec<Change>>, cx: &mut Context<Self>) {
        if self.files.repos.asking.as_ref().is_some_and(|(asked, _)| *asked == place) {
            self.files.repos.asking = None;
        }
        if !self.thread_repos(cx).iter().any(|repo| repo.place == place) {
            return;
        }
        let news = self.files.repos.got.get(&place).is_none_or(|before| before.said != said);
        self.files.repos.got.insert(place, Got { at: Instant::now(), said });
        if news {
            cx.notify();
        }
    }

    /// The changes of every repository of the Thread in front, each under its name, in the room of the Changes: the head of a repository says how many files have changed in it, and a press on it folds its files; a press
    /// on a file turns the panel to its repository (`repo_look`), where its diff is looked at and the stage and the commit are of that repository alone. Nothing is asked of a folder that is not in the row.
    pub(super) fn repos_overview(&self, width: f32, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let mut list = div()
            .id("repos-changes-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.files.repos.scroll)
            .px(px(6.0))
            .pb(px(8.0))
            .flex()
            .flex_col();
        let live_changes = self.files.tree.as_ref().filter(|tree| !tree.changes_failed()).map(|tree| tree.changes().to_vec());
        for (repo_ix, repo) in self.thread_repos(cx).iter().enumerate() {
            let live = self.repo_is_live(repo);
            // What is known of its changes: the panel's own list for the repository that it follows, what was read for the others (`Reading` until it was, `Not read` where git did not say).
            let known: Option<Vec<Change>> = if live { live_changes.clone() } else { self.files.repos.got.get(&repo.place).and_then(|got| got.said.clone()) };
            let waiting = !live && !self.files.repos.got.contains_key(&repo.place);
            let folded = self.files.repos.folded.contains(&repo.place);
            // The head says how many files have changed where that is known and not none, as the word of the row does.
            let counted = known.as_ref().map(|known| (known.len(), crate::disk::is_cut(known.len())));
            let words = segment_words(&repo.label, None, counted);
            list = list.child(self.repo_group_head(repo_ix, repo, words, folded, window, cx));
            if folded {
                continue;
            }
            match known {
                None => list = list.child(said(if waiting { tr!("Reading\u{2026}") } else { tr!("Not read") }, theme)),
                Some(known) if known.is_empty() => list = list.child(said(tr!("No changes"), theme)),
                Some(known) => {
                    for (ix, change) in known.iter().take(MOST_NAMED).enumerate() {
                        list = list.child(self.repo_change_row(repo_ix, ix, repo, change, width, window, cx));
                    }
                    if known.len() > MOST_NAMED {
                        list = list.child(said(tr_f!("and {more} more: the list is cut here", more = crate::diff::thousands(known.len() - MOST_NAMED)), theme));
                    }
                }
            }
        }
        probe::named(widgets::scrolling(list, &self.files.repos.scroll), || "repos-changes".to_string()).into_any_element()
    }

    /// The head of a repository in the list that puts them together: as the head of a group of the Changes is (a faint arrow, the small grey words with the count, a step of space over it), and a press on it folds the files of the
    /// repository into it.
    fn repo_group_head(&self, ix: usize, repo: &Repo, words: String, folded: bool, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let name = format!("repos-group-{ix}");
        let place = repo.place.clone();
        let again = place.clone();
        let head = div()
            .id(SharedString::from(name.clone()))
            .flex_none()
            .h(px(GROUP_HEAD))
            .px(px(crate::design::SM))
            .flex()
            .items_center()
            .gap(px(crate::design::XS))
            .shaped(Form::of_height(GROUP_HEAD))
            .cursor_pointer()
            .lit_shaped(&theme, Lit::Row)
            .text_size(px(11.0))
            .font_weight(crate::theme::medium())
            .text_color(theme.text_faint)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.repos_fold(&place, cx)))
            .child(glyph(if folded { assets::CHEVRON_RIGHT } else { assets::CHEVRON_DOWN }, controls::ICON_SMALL, theme.text_faint))
            .child(SharedString::from(words));
        div()
            .flex_none()
            .pt(px(GROUP_GAP))
            .child(self.card_stop(&name, probe::named(head, {
                let name = name.clone();
                move || name
            }), Form::of_height(GROUP_HEAD).corner(), window, cx, move |this, _, cx| this.repos_fold(&again, cx)))
            .into_any_element()
    }

    /// One changed file under the name of its repository: how it stands (the letter, tinted as the list of the Changes tints it), its name and the folders it is in. A press turns the panel to its repository, where the
    /// Changes of that repository are, with their own buttons, and looks at the change of the file there (`repo_look`).
    #[allow(clippy::too_many_arguments)]
    fn repo_change_row(&self, repo_ix: usize, ix: usize, repo: &Repo, change: &Change, width: f32, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let tint = match change.mark {
            Mark::Conflict => theme.danger,
            Mark::Deleted => theme.diff_del(),
            Mark::Added | Mark::Untracked => theme.diff_add(),
            Mark::Renamed => theme.text_dim,
            Mark::Modified => theme.warn,
        };
        let (folders, name) = super::ship::shown_name("", &change.path);
        let room = ((width - 120.0 - name.chars().count() as f32 * 6.6) / 6.6).max(8.0) as usize;
        let aside = crate::graphemes::tail(&folders, room).to_string();
        let stop = format!("repos-change-{repo_ix}-{ix}");
        // The Thread's own folder is no turn of the panel (none): it is the folder that the panel follows when none is chosen.
        let place = (!repo.own).then(|| repo.place.clone());
        let (clicked, keyed) = ((place.clone(), repo.place.clone(), change.clone()), (place, repo.place.clone(), change.clone()));
        let row = calm::list_row(ElementId::Name(SharedString::from(stop.clone())), calm::change_row_height(), theme)
            .gap(px(crate::design::SM))
            .child(
                div()
                    .w(px(12.0))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .text_size(px(11.0))
                    .font_weight(crate::theme::medium())
                    .text_color(tint)
                    .child(change.mark.letter()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(crate::design::XS))
                    .child(div().flex_none().max_w_full().truncate().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(name)))
                    .when(!aside.is_empty(), |line| line.child(div().min_w_0().truncate().text_size(px(13.0)).text_color(theme.text_faint).child(SharedString::from(aside)))),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                let (place, root, change) = clicked.clone();
                this.repo_look(place, root, change, window, cx)
            }));
        self.card_stop(&stop, probe::named(row, {
            let stop = stop.clone();
            move || stop
        }), Form::of_height(calm::change_row_height()).corner(), window, cx, move |this, window, cx| {
            let (place, root, change) = keyed.clone();
            this.repo_look(place, root, change, window, cx)
        })
        .into_any_element()
    }

    /// A file is pressed in the list that puts the repositories together: the panel turns to its repository (`turn_panel_to`; `place` is none for the Thread's own folder) and the change of the file is looked at as soon as the
    /// panel stands on that folder (`repo_look_step`), as the one card of a list of its own (`card_peek_alone`): it is read in the folder of `root`, and a file of the same name in another repository is not that file's.
    /// The press waits for the panel for `LOOK_WITHIN` at most, and the person's next word (another press, a repository in the row, the last word of it) lets go of it.
    pub(super) fn repo_look(&mut self, place: Option<PathBuf>, root: PathBuf, change: Change, window: &mut Window, cx: &mut Context<Self>) {
        // The turn lets go of any press before this one.
        self.turn_panel_to(place.clone(), cx);
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        self.files.repos.looking = Some(Pressed { pane, root, turned: place, change, at: Instant::now() });
        if self.repo_look_step(window, cx) != Look::Wait {
            return;
        }
        self.files.repos.look_task = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                if !this.update_in(cx, |this, window, cx| this.repo_look_step(window, cx) == Look::Wait).unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// One look at the pressed file (`look_step`): its change is opened where the panel stands on its folder, waited for where it does not, and the press is let go of where what it was made for does not stand any more
    /// (the pane is not in front, the Changes are not shown, the repositories are together again, the panel is turned elsewhere, the Thread no longer has the folder, or too long has passed).
    pub(super) fn repo_look_step(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Look {
        let Some(pressed) = self.files.repos.looking.as_ref() else { return Look::Drop };
        let allowed: Vec<PathBuf> = self.thread_repos(cx).into_iter().map(|repo| repo.place).collect();
        let standing = Standing {
            front: self.tabs.get(self.active).map(|tab| tab.focused),
            allowed: &allowed,
            shown: self.files.open && self.files.card.view == card::View::Changes,
            together: self.files.repos.together.is_some(),
            turned: self.files.turned.as_ref().map(|turned| turned.place.as_path()),
            tree: self.files.tree.as_ref().map(|tree| tree.root()),
            now: Instant::now(),
        };
        let step = look_step(pressed, &standing);
        if step != Look::Wait {
            self.files.repos.look_task = None;
            let pressed = self.files.repos.looking.take();
            if step == Look::Open && let Some(pressed) = pressed {
                self.viewed_opened(&pressed.change.path, None, cx);
                self.card_peek_alone(pressed.root, pressed.change, window, cx);
            }
        }
        step
    }
}
