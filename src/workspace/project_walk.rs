//! Walking between projects (Rex Beta's `Next Session`, `Previous Session` and `Go to Recent Session`, where a session is what a project is here): `Next project` and `Previous project` go to the
//! project that stands after or before the one in front among the headings of the list, round past the last heading to the first and back, and `Go to recent project` goes to the project the
//! person was in before this one, so that two presses toggle between the last two, as `Go to recent tab` does for tabs. A walk lands on the tab of the project that was in front last, or else on the
//! first tab it has. A project that is folded is one chip, to click, and `Next project` and `Previous project` pass over it as `Next tab` does; `Go to recent project` goes where the person was, and a
//! fold over that tab opens as it does for any tab that is gone to (`select_tab_at`). None of the three has a key of its own: a person gives one on the Keyboard page.
//!
//! What is arithmetic stands at the top with its own tests (`round`); the window's part is `impl Workspace` under it.

use super::tab_to_project::Beside;
use super::*;

/// The project that `Next project` (`Beside::After`) or `Previous project` goes to from `from` among `order` (the projects as the headings of the list stand, top to bottom): the next one that
/// `passed_over` does not pass over, going round past the last heading to the first and back. A tab that is in no project, or in one that `order` does not hold, stands after the last heading, so
/// that going on from it is the first project and going back is the last. The project the walk began in is never its answer, and there is none where every other project is passed over.
pub(super) fn round<'a>(order: &'a [PathBuf], from: Option<&Path>, way: Beside, passed_over: impl Fn(&Path) -> bool) -> Option<&'a PathBuf> {
    let len = order.len();
    let at = from.and_then(|root| order.iter().position(|each| each == root));
    let candidates: Vec<usize> = match (way, at) {
        (Beside::After, Some(at)) => (1..len).map(|step| (at + step) % len).collect(),
        (Beside::Before, Some(at)) => (1..len).map(|step| (at + len - step) % len).collect(),
        (Beside::After, None) => (0..len).collect(),
        (Beside::Before, None) => (0..len).rev().collect(),
    };
    candidates.into_iter().map(|ix| &order[ix]).find(|root| !passed_over(root.as_path()))
}

impl Workspace {
    /// The tab of the project `root` that a walk lands on, as its place in `tabs`: the one that was in front last (`Goto::visited`), or else the first it has.
    fn tab_to_land_in(&self, root: &Path) -> Option<usize> {
        let in_it = |ix: usize| self.tabs.get(ix).is_some_and(|tab| self.tab_group(tab) == Some(root));
        self.goto
            .visited()
            .iter()
            .find_map(|id| self.tabs.iter().position(|tab| tab.id == *id).filter(|ix| in_it(*ix)))
            .or_else(|| (0..self.tabs.len()).find(|ix| in_it(*ix)))
    }

    /// Whether `Next project` and `Previous project` have a project to go to: a project of an unpinned tab that is not the one in front and is not folded. It reads the groups of the tabs and builds no
    /// row of the list, so that the palette can ask it each time it is drawn.
    pub(super) fn can_walk_to_another_project(&self) -> bool {
        let own = self.tabs.get(self.active).and_then(|tab| self.tab_group(tab));
        self.tabs
            .iter()
            .filter(|tab| !tab.pinned && self.list.section_of(tab.id).is_none())
            .filter_map(|tab| self.tab_group(tab))
            .any(|root| Some(root) != own && !self.folded.contains(root))
    }

    /// `Next project` and `Previous project`: the project after or before the one in front, passing over the ones that are folded, comes to the front on the tab it was left on. With no other
    /// project to go to a line says so and nothing moves.
    pub(super) fn go_to_project_beside(&mut self, way: Beside, window: &mut Window, cx: &mut Context<Self>) {
        let Some(own) = self.tabs.get(self.active).map(|tab| self.tab_group(tab).map(Path::to_path_buf)) else { return };
        let order: Vec<PathBuf> = self.tab_projects(cx).into_iter().map(|(root, _)| root).collect();
        let found = round(&order, own.as_deref(), way, |root| self.folded.contains(root)).and_then(|root| self.tab_to_land_in(root));
        match found {
            Some(ix) => self.select_tab_at(ix, window, cx),
            None => self.say_here(tr!("No other project to go to").to_string(), false, cx),
        }
    }

    /// The tab, as its place in `tabs`, that `Go to recent project` goes to from the tab `front`: the one that was in front last of those that are in another project than `front` is in.
    pub(super) fn tab_in_another_project(&self, front: u64) -> Option<usize> {
        let own = self.tabs.iter().find(|tab| tab.id == front).map(|tab| self.tab_group(tab))?;
        let in_another = |id: u64| self.tabs.iter().find(|tab| tab.id == id).is_some_and(|tab| self.tab_group(tab) != own);
        let id = super::tab_history::came_from(self.goto.visited(), front, in_another)?;
        self.tabs.iter().position(|tab| tab.id == id)
    }

    /// `Go to recent project`: the tab that was in front last of another project comes to the front. It is in front now, so the next press finds the tab that was left as the one that was in front
    /// last of another project: two presses toggle between the last two projects.
    pub(super) fn go_to_recent_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(front) = self.tabs.get(self.active).map(|tab| tab.id) else { return };
        match self.tab_in_another_project(front) {
            Some(ix) => self.select_tab_at(ix, window, cx),
            None => self.say_here(tr!("No other project to go back to").to_string(), false, cx),
        }
    }

    /// The tab, as its id, that `Go to recent tab in project` goes to from the tab at `ix`: the one that was in front last of the other tabs of the project that the tab at `ix` is in. None when it is
    /// in no project, or the person has been in no other tab of it.
    pub(super) fn tab_to_return_to_in_project(&self, ix: usize) -> Option<u64> {
        let front = self.tabs.get(ix)?;
        let root = self.tab_group(front)?;
        super::tab_history::came_from(self.goto.visited(), front.id, |id| self.tabs.iter().any(|tab| tab.id == id && self.tab_group(tab) == Some(root)))
    }

    /// `Go to recent tab in project`: `Go to recent tab`, held to the project of the tab in front. The tab that was left is the one that was in front last of the project, so two presses toggle between the last
    /// two tabs of it. With none to go to a line says so and nothing moves.
    pub(super) fn go_to_recent_tab_in_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.tab_to_return_to_in_project(self.active).and_then(|id| self.tabs.iter().position(|tab| tab.id == id));
        match at {
            Some(ix) => self.select_tab_at(ix, window, cx),
            None => self.say_here(tr!("No other tab in this project to go back to").to_string(), false, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn projects(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    /// Where a walk that began in `began_in` goes among `order`, as the name of the project, with the projects in `folded` passed over.
    fn walked(order: &[PathBuf], began_in: Option<&str>, way: Beside, folded: &[&str]) -> Option<String> {
        let folded: Vec<PathBuf> = projects(folded);
        round(order, began_in.map(Path::new), way, |root| folded.iter().any(|each| each == root)).map(|root| root.to_string_lossy().into_owned())
    }

    #[test]
    fn a_walk_goes_one_heading_and_goes_round_at_the_ends() {
        let order = projects(&["a", "b", "c"]);
        assert_eq!(walked(&order, Some("a"), Beside::After, &[]).as_deref(), Some("b"));
        assert_eq!(walked(&order, Some("b"), Beside::After, &[]).as_deref(), Some("c"));
        assert_eq!(walked(&order, Some("c"), Beside::After, &[]).as_deref(), Some("a"), "past the last is the first");
        assert_eq!(walked(&order, Some("c"), Beside::Before, &[]).as_deref(), Some("b"));
        assert_eq!(walked(&order, Some("a"), Beside::Before, &[]).as_deref(), Some("c"), "before the first is the last");
    }

    #[test]
    fn a_project_that_is_folded_is_passed_over_and_the_walk_goes_on_to_the_next() {
        let order = projects(&["a", "b", "c", "d"]);
        assert_eq!(walked(&order, Some("a"), Beside::After, &["b"]).as_deref(), Some("c"));
        assert_eq!(walked(&order, Some("a"), Beside::After, &["b", "c"]).as_deref(), Some("d"));
        assert_eq!(walked(&order, Some("a"), Beside::Before, &["d"]).as_deref(), Some("c"));
        assert_eq!(walked(&order, Some("c"), Beside::After, &["d"]).as_deref(), Some("a"), "the walk goes round the folded last one");
        assert_eq!(walked(&order, Some("a"), Beside::After, &["b", "c", "d"]), None, "every other project is folded: there is none to go to");
    }

    #[test]
    fn the_project_the_walk_began_in_is_never_the_answer_even_when_it_is_folded() {
        let order = projects(&["a", "b"]);
        assert_eq!(walked(&order, Some("a"), Beside::After, &["a"]).as_deref(), Some("b"), "the fold of the project in front does not make it a place to go");
        assert_eq!(walked(&projects(&["a"]), Some("a"), Beside::After, &[]), None, "one project has no other");
        assert_eq!(walked(&projects(&["a"]), Some("a"), Beside::Before, &[]), None);
    }

    #[test]
    fn a_tab_in_no_project_stands_after_the_last_heading() {
        let order = projects(&["a", "b", "c"]);
        assert_eq!(walked(&order, None, Beside::After, &[]).as_deref(), Some("a"), "going on from it is the first project");
        assert_eq!(walked(&order, None, Beside::Before, &[]).as_deref(), Some("c"), "going back is the last");
        assert_eq!(walked(&order, Some("elsewhere"), Beside::After, &[]).as_deref(), Some("a"), "a project the list does not hold is the same");
        assert_eq!(walked(&order, None, Beside::After, &["a"]).as_deref(), Some("b"));
        assert_eq!(walked(&order, None, Beside::Before, &["a", "b", "c"]), None);
    }

    #[test]
    fn a_list_with_no_project_has_nowhere_to_go() {
        assert_eq!(walked(&[], None, Beside::After, &[]), None);
        assert_eq!(walked(&[], Some("a"), Beside::Before, &[]), None);
    }
}
