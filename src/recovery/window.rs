//! The window of the offer (`recovery`): the one sentence that a place that failed says, with the reason under it and the buttons that mend it (`controls::StateBlock`), in the look of the window of
//! Cursio. It is the only thing that this process does: it ends with what the person chose (`Chosen::code`), and the start that made it goes on from there.
//!
//! What it says (`words`) is plain text and is made in every shape of the program, so that a build with no window holds it too; the card that draws it (`view`) needs the window's libraries and
//! stands only in a build that has them.

#[cfg(feature = "gui")]
mod view;

use super::choice::Facts;
#[cfg(feature = "gui")]
pub(crate) use view::run;

/// What the view says and offers, from what the offer is about. The words are the window's own; the first button is always there, and the second only where a build was verified.
pub(crate) struct Words {
    pub(crate) title: String,
    pub(crate) why: String,
    pub(crate) hint: String,
    pub(crate) safe: &'static str,
    pub(crate) back: Option<&'static str>,
}

/// What the offer says for these facts.
pub(crate) fn words(facts: &Facts) -> Words {
    let why = match &facts.note {
        Some(note) => tr_f!("That did not work: {why}.", why = note.trim_end_matches('.')),
        None => tr!("A plugin, or the tabs that were put back, may be the cause. Nothing that you saved has been changed.").to_string(),
    };
    let hint = match &facts.back {
        Some(version) => tr_f!("Cursio {version} is kept on this computer and can read what you saved. Close this window to start as usual.", version = version),
        None => tr!("Close this window to start as usual.").to_string(),
    };
    Words {
        title: tr!("Cursio did not finish starting the last times").to_string(),
        why,
        hint,
        safe: tr!("Start without plugins or tabs"),
        back: facts.back.is_some().then(|| tr!("Go back to the earlier version")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offer_says_what_may_be_the_cause_and_that_nothing_saved_was_changed() {
        let said = words(&Facts { failed: 2, back: None, note: None });
        assert!(said.why.contains("Nothing that you saved has been changed"), "{}", said.why);
        assert_eq!(said.back, None, "no way back without a build that was verified");
        assert!(said.hint.contains("Close this window to start as usual"), "{}", said.hint);
    }

    #[test]
    fn a_verified_build_is_a_second_button_and_is_named_with_its_version_in_the_line_under() {
        let said = words(&Facts { failed: 3, back: Some("0.1.0-alpha.12".into()), note: None });
        assert!(said.back.is_some());
        assert!(said.hint.contains("0.1.0-alpha.12"), "{}", said.hint);
        assert!(said.hint.contains("Close this window to start as usual"), "{}", said.hint);
    }

    #[test]
    fn what_the_last_choice_came_to_is_said_in_place_of_the_cause() {
        let said = words(&Facts { failed: 2, back: None, note: Some("the old Cursio could not be put back.".into()) });
        assert!(said.why.starts_with("That did not work: the old Cursio could not be put back"), "{}", said.why);
        assert!(!said.why.ends_with(".."), "{}", said.why);
    }
}
