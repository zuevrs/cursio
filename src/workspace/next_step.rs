//! The empty places that the window itself hosts (the Sessions list, the Files and Changes panels, the Board): each is its pair of the table (`empty_steps`) drawn by `controls::next_step`, and
//! its chip does what the key of the same thing does. A pair that is a command runs it through `run_command`, the one function that the keys and the palette call; a pair that is the way of a
//! door that is no command (the cross of a field, the line of the panel's menu) is given that door's own function, so that the chip and the door cannot come apart.

use super::*;
use crate::empty_steps::{self, Does, Empty};

/// The function of a door that is no command, as the window calls it.
pub(super) type Door = fn(&mut Workspace, &mut Window, &mut Context<Workspace>);

impl Workspace {
    /// The empty place `state` in a panel, with the sentence of its pair (`said` has the names that the sentence has holes for) and the one action of its pair. `door` is the function of the pair's
    /// door where it is no command (`Does::Door`), and is not asked for otherwise.
    pub(super) fn next_step(&self, state: Empty, said: &[(&str, &dyn std::fmt::Display)], door: Option<Door>, cx: &mut Context<Self>) -> controls::NextStep {
        self.next_step_says(state, empty_steps::pair(state).said(said), door, cx)
    }

    /// The same with the sentence given: for a place that decides what it says before it draws (`changes_empty`).
    pub(super) fn next_step_says(&self, state: Empty, says: String, door: Option<Door>, cx: &mut Context<Self>) -> controls::NextStep {
        let pair = empty_steps::pair(state);
        let place = controls::next_step(controls::Room::Panel, says, &self.theme).named(pair.place);
        let Some(step) = pair.step else { return place };
        debug_assert!(matches!(step.does, Does::Command(_)) == door.is_none(), "{state:?}: a door is given for a pair that has one, and for no other");
        let press = move |this: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>| match (step.does, door) {
            (Does::Command(command), _) => this.run_command(command, window, cx),
            (Does::Door(_) | Does::Alone, Some(door)) => door(this, window, cx),
            (Does::Door(_) | Does::Alone, None) => {}
        };
        place
            .action(step.name, crate::i18n::text(step.label), step.icon, pair.keys(), cx.listener(move |this, _: &ClickEvent, window, cx| press(this, window, cx)))
            .tip(step.tip.map(|tip| crate::i18n::text(tip).to_string()))
    }
}
