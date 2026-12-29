//! What the first menu's tab of an agent says where a list or a row is missing, so that nothing is left empty with no reason (the model menu of any ready agent).
//!
//! Two facts of a card, kept in this slice because only five of the thirteen cards have one and the rest say nothing:
//!
//! - the command that the agent's own help names for listing its models and that Cursio has NEVER run (`ModelList::None`): the tab of such an agent says that its models appear when a Thread
//!   opens, and names the command that was left alone, so a person sees why the list is empty and that nothing hid it. Nothing is run to find out (an agent's list is asked only by what
//!   its card says is safe, and the account of the person is never used for it);
//! - why an agent has no Effort row: how much Cursor Agent's model thinks is part of the model it is (a model and the one with `-thinking` after its id), so no level stands under its tab; Gemini CLI
//!   and Devin name no setting for it at all (their own helps have no flag, and a session of either lists no level); Droid's levels depend on the model that is chosen, and so on the account that lists
//!   the models. An agent that has levels shows the row instead, and one whose card has no reason says only that it offered none the last time (`ModelMenu::foot_words`).

use super::{VendorId, VendorSpec};

/// The words a card has for the empty places of its tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuNotes {
    /// The command of the agent's own program (as a person would type it) that its help names for listing its models and that was never run. Shown in the line of a tab with no list.
    pub list_command: Option<&'static str>,
    /// Why the tab has no Effort row where the agent has none of its own: written with `tr_const!`, shown and never typed.
    pub no_effort: Option<&'static str>,
}

/// What Cursor Agent's tab says in the place of the Effort row.
const CURSOR_NO_EFFORT: &str = tr_const!("Effort is part of the model's name.");

/// What the tabs of Gemini CLI and Devin say in the place of the Effort row: Gemini CLI's help (0.68.0, 2026-11-21) has no flag for how much a model thinks and a real `session/new` of it lists `modes` and
/// `models` and no level; Devin's help names no flag or setting for it either (its global flags are `--model`, `--permission-mode`, `--sandbox` and the like).
const NO_EFFORT_SETTING: &str = tr_const!("It has no effort setting.");

/// What Droid's tab says in the place of the Effort row: its `-r` takes the levels that the chosen model supports, and `droid exec --help` lists them model by model for the signed-in account (SEEN,
/// 2026-11-21, Droid 1.17.0: a home with no sign-in lists only `Auto Model`, which has none), so there is no one list of levels that a card could hold.
const DROID_LEVELS_BY_MODEL: &str = tr_const!("Which levels there are depends on the model.");

impl MenuNotes {
    /// A card that has nothing to say of an empty place.
    pub const NONE: MenuNotes = MenuNotes { list_command: None, no_effort: None };
}

impl VendorSpec {
    /// The notes of this card for the empty places of its tab (`MenuNotes`).
    pub fn menu_notes(&self) -> MenuNotes {
        match self.id {
            // Its help (0.68.0, 2026-11-21) names `gemini models` and `--list-models`; neither was run to see what it prints.
            VendorId::Gemini => MenuNotes { list_command: Some("gemini models"), no_effort: Some(NO_EFFORT_SETTING) },
            // `devin models list` exists and its output was never seen.
            VendorId::Devin => MenuNotes { list_command: Some("devin models list"), no_effort: Some(NO_EFFORT_SETTING) },
            // Its own `models` command prints a table that no reader here takes yet.
            VendorId::Antigravity => MenuNotes { list_command: Some("agy models"), ..MenuNotes::NONE },
            // Its page says that its help for `exec` prints the available models, and nobody has run it to see how.
            VendorId::Droid => MenuNotes { list_command: Some("droid exec --help"), no_effort: Some(DROID_LEVELS_BY_MODEL) },
            // Its own help names no flag for how much the model thinks: a thinking model is another model id.
            // The unified program that `cursor-agent` can be now has a subcommand `models` that nothing reads (`cursor::kind`); Cursor's own lists its models and has no command to name.
            VendorId::Cursor => MenuNotes { list_command: super::cursor::kind::here().words().list_command, no_effort: Some(CURSOR_NO_EFFORT) },
            _ => MenuNotes::NONE,
        }
    }
}

#[cfg(all(test, feature = "gui"))]
mod tests {
    use super::*;
    use crate::vendors::model_list::ModelList;

    /// The line of a tab says that Cursio has not run a command: that is true only while the card reads no list at all (`ModelList::None`), and the command is the agent's own program's, so a
    /// card that later gets a way to read its list is told here, by this test, to drop the note with it.
    #[test]
    fn a_card_names_a_command_it_never_ran_only_while_it_reads_no_list_and_the_command_is_its_own_programs() {
        let mut named = 0;
        for id in crate::vendors::all() {
            let spec = id.spec();
            let Some(command) = spec.menu_notes().list_command else { continue };
            named += 1;
            assert!(matches!(spec.model_list, ModelList::None { .. }), "{}: the tab says that Cursio has not run `{command}`, which holds only while the card reads no list", spec.display_name);
            let program = command.split_whitespace().next().unwrap_or_default();
            assert!(spec.binaries.contains(&program), "{}: `{command}` is a command of its own program, one of {:?}", spec.display_name, spec.binaries);
        }
        assert!(named >= 4, "Gemini CLI, Devin, Antigravity and Droid name one: {named}");
    }

    /// A card that says why its tab has no Effort row is one that offers no row of levels of its own: Antigravity and dsh, whose sessions list levels, say nothing and show the row, and a card with a
    /// reason is told here to drop it with the day it gets a way to list levels.
    #[test]
    fn the_reason_for_no_effort_row_is_said_only_by_the_cards_that_have_one() {
        let mut says: Vec<&str> = crate::vendors::all().iter().filter(|id| id.spec().menu_notes().no_effort.is_some()).map(|id| id.spec().key).collect();
        says.sort_unstable();
        assert_eq!(says, ["cursor", "devin", "droid", "gemini"], "the cards whose own helps name no setting of levels, or whose levels depend on the model");
        for key in ["antigravity", "dsh"] {
            let id = crate::vendors::by_key(key).expect("a card");
            assert_eq!(id.spec().menu_notes().no_effort, None, "{key}: its sessions list levels, so its tab shows the row and no reason");
        }
    }

    /// No row of the card is left for the cards that have nothing to say: the default is none, and the slice never makes up a command.
    #[test]
    fn a_card_that_has_nothing_to_say_of_an_empty_place_says_nothing() {
        for id in [VendorId::Claude, VendorId::Codex, VendorId::Omp, VendorId::Pi, VendorId::OpenCode, VendorId::Grok, VendorId::Dsh, VendorId::Hermes] {
            assert_eq!(id.spec().menu_notes(), MenuNotes::NONE, "{}", id.spec().display_name);
        }
    }
}
