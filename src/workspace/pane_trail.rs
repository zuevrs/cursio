//! Go to recent pane and Focus back: the panes that had the keyboard, newest first, so that a key takes the keyboard back to where it was (Rex Beta's
//! `pane.focus_recent`, `pane.focus_recent.in_tab`, `pane.focus_back.in_tab` and `pane.focus_back.in_session`, whose session is this window). Each is a command of
//! the palette, a line of the Window menu and a chord of its own.
//!
//! There is ONE list, for the window. A pane goes to the front of it when it has the keyboard (`note_trail`, once for each frame and by `focus_current`, which every
//! way to a pane goes through), so the list is the order the panes were last used in, and the list of one tab is that tab's panes in the same order: no second list is
//! kept for a tab. Nothing is kept between runs, as Back and Forward (`nav_history`) keep nothing.
//!
//! `Go to recent pane` takes the keyboard to the pane that had it before this one. That pane is in front after it, so a second press is back where the first began:
//! two presses toggle between the last two panes. `Focus back` walks the same list one pane further for each press and goes on from there for as long as the keyboard is
//! moved by it only; a move by hand or by any other command ends the walk, and the pane that the walk had come to is then the second of the list, as the pane of a toggle
//! is. `in tab` leaves out the panes of the other tabs; `Focus back in project` (Rex Beta's `pane.focus_back.in_session`, a project here as `Next project` has it) leaves out the panes of the tabs of other
//! projects, as that walk reads the window's one list and holds it to the project of the tab in front. All of them pass over a pane that is closed, a float that is put away as a chip and a pane that is parked, and
//! they say so, in the corner of the pane in front, when there is no pane to go to. A pane of another tab is gone to by bringing its tab forward, and a zoom on another pane
//! of its tab is let go of, as it is when a pane is asked for from the rail (`focus_pane`).

use super::*;

/// How many panes the window remembers.
const CAP: usize = 64;

/// The panes a press may go to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    /// The panes of every tab of the window.
    Window,
    /// The panes of the tab with this id.
    Tab(u64),
    /// The panes of the tabs that are in the project the tab in front is in (`Focus back in project`). The project is the one of the tab in front each time it is asked, which a run of presses never
    /// changes: it only moves the keyboard inside the project.
    Project,
}

/// A run of `Focus back` presses: the list as it stood at the first press, so that each press goes one pane further through the same list, the place the run has
/// come to in it, the pane the last press gave the keyboard to (it tells the next press from a move by hand) and the reach the run began with (a press of the other
/// reach begins a run of its own).
struct Walk {
    from: Vec<PaneId>,
    at: usize,
    on: PaneId,
    reach: Reach,
}

/// The panes that had the keyboard, the one that has it first, and the run of `Focus back` that is going on, if one is.
#[derive(Default)]
pub(super) struct Trail {
    order: Vec<PaneId>,
    walk: Option<Walk>,
    /// How many times the keyboard has gone to another pane: the number that says whether it was moved since it was last looked at, even if it came back to where it was
    /// (a dictation that began in a pane is for that pane only while this has not moved, `dictation_target.rs`).
    moves: u64,
}

impl Trail {
    /// The panes, the one that had the keyboard last first.
    pub(super) fn order(&self) -> &[PaneId] {
        &self.order
    }

    /// How many times the keyboard has gone to another pane.
    pub(super) fn moves(&self) -> u64 {
        self.moves
    }

    /// `here` has the keyboard. It goes to the front, and is not in the list twice. While a run of `Focus back` has the keyboard on the pane it came to nothing is moved:
    /// the list stays as the run walks it. When the keyboard is put anywhere else the run is over, and the pane it had come to is put in front first, so that it is the
    /// second of the list when `here` is the first.
    pub(super) fn note(&mut self, here: PaneId) {
        if let Some(walk) = &self.walk {
            if walk.on == here {
                return;
            }
            let came_to = walk.on;
            self.walk = None;
            self.front(came_to);
        }
        self.front(here);
    }

    fn front(&mut self, pane: PaneId) {
        if self.order.first() == Some(&pane) {
            return;
        }
        self.moves += 1;
        self.order.retain(|id| *id != pane);
        self.order.insert(0, pane);
        self.order.truncate(CAP);
    }

    /// Lets go of the panes that `alive` does not know any more: a closed pane is no place to go back to.
    pub(super) fn keep_only(&mut self, alive: impl Fn(PaneId) -> bool) {
        self.order.retain(|id| alive(*id));
    }

    /// The pane that `Go to recent pane` goes to from `here`: the newest pane that is not the one that has the keyboard and that `usable` has among the panes it can be
    /// taken to. None when there is none.
    pub(super) fn recent(&self, here: PaneId, usable: &[PaneId]) -> Option<PaneId> {
        self.order.iter().copied().find(|id| *id != here && usable.contains(id))
    }

    /// The pane that a press of `Focus back` goes to from `here`: the run that is going on is taken one pane further, or a run begins if the keyboard was not put on the pane
    /// by the run's last press (or the run was of the other `reach`). None when the run has no older pane to come to; a run that was only just begun is then no run.
    pub(super) fn back(&mut self, here: PaneId, reach: Reach, usable: &[PaneId]) -> Option<PaneId> {
        let going_on = self.walk.as_ref().is_some_and(|walk| walk.on == here && walk.reach == reach);
        if !going_on {
            let mut from = self.order.clone();
            from.retain(|id| *id != here);
            from.insert(0, here);
            self.walk = Some(Walk { from, at: 0, on: here, reach });
        }
        let walk = self.walk.as_mut()?;
        let next = (walk.at + 1..walk.from.len()).find(|place| usable.contains(&walk.from[*place]));
        match next {
            Some(place) => {
                walk.at = place;
                walk.on = walk.from[place];
                Some(walk.on)
            }
            None => {
                if !going_on {
                    self.walk = None;
                }
                None
            }
        }
    }
}

impl Workspace {
    /// The pane that has the keyboard goes to the front of the trail, and the panes that are closed are let go of. Asked once for each frame and by `focus_current`.
    pub(super) fn note_trail(&mut self) {
        let Some(here) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        let panes = &self.panes;
        self.nav.trail.keep_only(|id| panes.contains_key(&id));
        if panes.contains_key(&here) {
            self.nav.trail.note(here);
        }
    }

    /// The pane that has the keyboard and what a press that asks for `in_tab` may reach, when the window has a tab.
    fn trail_reach(&self, in_tab: bool) -> Option<(PaneId, Reach)> {
        let tab = self.tabs.get(self.active)?;
        Some((tab.focused, if in_tab { Reach::Tab(tab.id) } else { Reach::Window }))
    }

    /// Whether the keyboard can be given to `pane` by a press of `reach`: it is a pane of a tab (not parked, not closed) that is drawn when its tab is in front, so a float that
    /// is put away is left out, and it is in the tab that `Reach::Tab` names.
    fn trail_can_hold(&self, pane: PaneId, reach: Reach) -> bool {
        let Some(tab) = self.tab_of_pane(pane).and_then(|ix| self.tabs.get(ix)) else { return false };
        self.panes.contains_key(&pane)
            && !self.float.is_minimized(tab.id, pane)
            && match reach {
                Reach::Window => true,
                Reach::Tab(only) => tab.id == only,
                Reach::Project => self.tab_group(tab).is_some_and(|root| self.tabs.get(self.active).and_then(|front| self.tab_group(front)) == Some(root)),
            }
    }

    /// The panes of the trail, newest first, that a press of `reach` can take the keyboard to.
    fn trail_usable(&self, reach: Reach) -> Vec<PaneId> {
        self.nav.trail.order().iter().copied().filter(|pane| self.trail_can_hold(*pane, reach)).collect()
    }

    /// Whether there is a pane for a press to go to, for the palette: the same question the commands ask, which moves nothing.
    pub(super) fn trail_has_a_place(&self, in_tab: bool) -> bool {
        let Some((here, reach)) = self.trail_reach(in_tab) else { return false };
        self.nav.trail.order().iter().any(|pane| *pane != here && self.trail_can_hold(*pane, reach))
    }

    /// The keyboard goes to `pane`: its tab comes forward first when it is not the one in front (with the keyboard already noted in the pane, so that the tab does not give
    /// it to the pane it had it in), and a zoom on another pane of the tab is let go of (`focus_pane`).
    fn go_to_trail_pane(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tab_of_pane(pane) else { return };
        if ix != self.active {
            self.tabs[ix].focused = pane;
            self.select_tab_at(ix, window, cx);
        }
        self.focus_pane(pane, window, cx);
    }

    /// `Go to recent pane` (`in_tab` false) and `Go to recent pane in tab`: the pane that had the keyboard before this one gets it. With no such pane the corner of the pane in
    /// front says so and nothing moves.
    pub(super) fn go_to_recent_pane(&mut self, in_tab: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.note_trail();
        let Some((here, reach)) = self.trail_reach(in_tab) else { return };
        let usable = self.trail_usable(reach);
        match self.nav.trail.recent(here, &usable) {
            Some(pane) => self.go_to_trail_pane(pane, window, cx),
            None => self.say_plain_here(tr!("There is no other pane to go to").to_string(), cx),
        }
    }

    /// `Focus back in tab` (`in_tab` true) and `Focus back in window`: the keyboard goes one pane further back through the panes that had it, as far as there are any.
    pub(super) fn focus_back(&mut self, in_tab: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.note_trail();
        let Some((here, reach)) = self.trail_reach(in_tab) else { return };
        let usable = self.trail_usable(reach);
        match self.nav.trail.back(here, reach, &usable) {
            Some(pane) => self.go_to_trail_pane(pane, window, cx),
            None => self.say_plain_here(tr!("There is no earlier pane to go back to").to_string(), cx),
        }
    }

    /// Whether `Focus back in project` has a pane to go to, for the palette: a pane that is not the one that has the keyboard, in a tab of the project the tab in front is in. A tab in no project has none.
    pub(super) fn trail_has_a_place_in_project(&self) -> bool {
        let Some(here) = self.tabs.get(self.active).map(|tab| tab.focused) else { return false };
        self.nav.trail.order().iter().any(|pane| *pane != here && self.trail_can_hold(*pane, Reach::Project))
    }

    /// `Focus back in project` (Rex Beta's `Go Back One Pane in Session`): `Focus back in window` with the panes of the other projects left out of the walk. The same list is walked, so the pane a press comes to is the
    /// one that `Focus back in window` would come to when no pane of another project is between.
    pub(super) fn focus_back_in_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.note_trail();
        let Some(here) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        let usable = self.trail_usable(Reach::Project);
        match self.nav.trail.back(here, Reach::Project, &usable) {
            Some(pane) => self.go_to_trail_pane(pane, window, cx),
            None => self.say_plain_here(tr!("There is no earlier pane to go back to").to_string(), cx),
        }
    }

    pub(super) fn on_go_to_recent_pane(&mut self, _: &GoToRecentPane, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::GoToRecentPane, window, cx);
    }

    pub(super) fn on_go_to_recent_pane_in_tab(&mut self, _: &GoToRecentPaneInTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::GoToRecentPaneInTab, window, cx);
    }

    pub(super) fn on_focus_back_in_tab(&mut self, _: &FocusBackInTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::FocusBackInTab, window, cx);
    }

    pub(super) fn on_focus_back_in_window(&mut self, _: &FocusBackInWindow, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::FocusBackInWindow, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A trail that has had the keyboard in these panes, one after the other.
    fn trail_of(panes: &[PaneId]) -> Trail {
        let mut trail = Trail::default();
        for pane in panes {
            trail.note(*pane);
        }
        trail
    }

    #[test]
    fn a_pane_that_has_the_keyboard_goes_to_the_front_and_is_in_the_list_once() {
        let mut trail = trail_of(&[1, 2, 3, 2, 3, 3]);
        assert_eq!(trail.order(), &[3, 2, 1]);
        trail.note(1);
        assert_eq!(trail.order(), &[1, 3, 2]);
    }

    #[test]
    fn each_time_the_keyboard_goes_to_another_pane_is_counted_and_a_return_to_the_first_is_one_more() {
        let mut trail = trail_of(&[1]);
        let began = trail.moves();
        trail.note(1);
        assert_eq!(trail.moves(), began, "a pane that has the keyboard still is no move");
        trail.note(2);
        trail.note(1);
        assert_eq!(trail.moves(), began + 2, "away and back is two moves, though the pane in front is the one it was");
    }

    #[test]
    fn the_list_holds_the_last_64_panes() {
        let trail = trail_of(&(1..=100).collect::<Vec<PaneId>>());
        assert_eq!(trail.order().len(), CAP);
        assert_eq!(trail.order().first(), Some(&100), "the newest is kept");
        assert_eq!(trail.order().last(), Some(&37), "and the oldest of the last 64");
    }

    #[test]
    fn a_pane_that_is_closed_is_let_go_of() {
        let mut trail = trail_of(&[1, 2, 3]);
        trail.keep_only(|id| id != 2);
        assert_eq!(trail.order(), &[3, 1]);
    }

    #[test]
    fn go_to_recent_is_the_pane_before_this_one_so_two_presses_toggle() {
        let mut trail = trail_of(&[1, 2, 3]);
        assert_eq!(trail.recent(3, &[1, 2, 3]), Some(2));
        trail.note(2);
        assert_eq!(trail.recent(2, &[1, 2, 3]), Some(3), "the pane that was left is the one to come back to");
        trail.note(3);
        assert_eq!(trail.recent(3, &[1, 2, 3]), Some(2));
    }

    #[test]
    fn go_to_recent_passes_over_a_pane_that_cannot_be_gone_to_and_finds_none_when_there_is_none() {
        let trail = trail_of(&[1, 2, 3]);
        assert_eq!(trail.recent(3, &[1, 3]), Some(1), "the pane between is not there to go to");
        assert_eq!(trail.recent(3, &[3]), None);
        assert_eq!(Trail::default().recent(1, &[1]), None, "nothing was ever visited");
    }

    #[test]
    fn focus_back_walks_one_pane_further_for_each_press_while_only_it_moves_the_keyboard() {
        let mut trail = trail_of(&[1, 2, 3, 4]);
        let all = [1, 2, 3, 4];
        assert_eq!(trail.back(4, Reach::Window, &all), Some(3));
        trail.note(3);
        assert_eq!(trail.order(), &[4, 3, 2, 1], "the walk leaves the list as it is");
        assert_eq!(trail.back(3, Reach::Window, &all), Some(2));
        trail.note(2);
        assert_eq!(trail.back(2, Reach::Window, &all), Some(1));
        trail.note(1);
        assert_eq!(trail.back(1, Reach::Window, &all), None, "no pane is older than the oldest");
        assert_eq!(trail.order(), &[4, 3, 2, 1]);
    }

    #[test]
    fn a_move_by_hand_ends_the_walk_and_the_pane_it_had_come_to_is_the_second_of_the_list() {
        let mut trail = trail_of(&[1, 2, 3, 4]);
        let all = [1, 2, 3, 4, 9];
        trail.back(4, Reach::Window, &all);
        trail.note(3);
        trail.back(3, Reach::Window, &all);
        trail.note(2);
        trail.note(9);
        assert_eq!(trail.order(), &[9, 2, 4, 3, 1], "the pane at the end of the walk, then the list as it stood");
        assert_eq!(trail.recent(9, &all), Some(2));
        // The next press of Focus back begins a new walk from where the keyboard is.
        assert_eq!(trail.back(9, Reach::Window, &all), Some(2));
    }

    #[test]
    fn a_walk_passes_over_what_cannot_be_gone_to_and_a_press_with_nowhere_to_go_leaves_no_walk_behind() {
        let mut trail = trail_of(&[1, 2, 3, 4]);
        assert_eq!(trail.back(4, Reach::Window, &[1, 4]), Some(1), "2 and 3 are not there to go to");
        assert_eq!(Trail::default().back(7, Reach::Window, &[7]), None);
        let mut alone = trail_of(&[5]);
        assert_eq!(alone.back(5, Reach::Window, &[5]), None);
        assert!(alone.walk.is_none(), "a walk that never moved is no walk");
    }

    #[test]
    fn a_press_of_the_other_reach_begins_a_walk_of_its_own() {
        let mut trail = trail_of(&[1, 2, 3, 4]);
        let all = [1, 2, 3, 4];
        assert_eq!(trail.back(4, Reach::Window, &all), Some(3));
        trail.note(3);
        // Pressed for the tab, the walk begins again from the pane the keyboard is in. The list was not moved by the first walk, so the first pane older than 3 in it is 4, where the
        // first walk began, and not 2, which the walk of the window would have come to.
        assert_eq!(trail.back(3, Reach::Tab(1), &all), Some(4), "the walk of the window is not carried on");
    }
}
