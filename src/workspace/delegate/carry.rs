//! What of an assistant's decisions goes along with ONE task that it hands to another agent, as a person chose it on the card of that task, and the check that it is still what was shown.
//!
//! Nothing goes along unless a person added it for this task: a task starts with none, what was chosen for one is chosen for no other, and a card that is made again after a part was left out
//! keeps the choice. Only the decisions of the assistant that hands the task over are offered (`Keeper::read_of`), in the Project that it is cleared in, so what another assistant of the Project
//! kept is never in the list, in the brief or in a check. A rule that applies is never left out of a task that takes decisions along: all the rules go together, and with any note.
//!
//! What was shown is held to what the keeper says NOW before a yes is taken and again before the work is begun (`hold`): a decision that was changed, taken back or added as a rule since is not what
//! was seen, so nothing is handed over and the card is made again with what is true now, and the notes that changed are not chosen any more. This module decides and asks nothing: the window reads.

use crate::assistant_grants::packet::Carried;
use crate::assistant_tasks::propose::MOST_PACKET;
use crate::chat_ui::{DelegateNote, DelegateStand};
use crate::handoff::recall::{Kind, Record, Unread};
use std::collections::BTreeSet;

/// What a person chose to hand over with one task.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Choice {
    /// The notes, by the name that their keeper knows them by.
    pub(super) notes: BTreeSet<String>,
    /// The rules that must be kept: all of them or none. They go together, so that a rule that applies is never the one that was left out, and they come with any note whether or not this is set.
    pub(super) rules: bool,
}

impl Choice {
    /// A person added the decision `id` (`add`) or took it back, where `rule` says it is a rule that must be kept.
    pub(super) fn apply(&mut self, rule: bool, id: &str, add: bool) {
        if rule {
            self.rules = add;
        } else if add {
            self.notes.insert(id.to_string());
        } else {
            self.notes.remove(id);
        }
    }
}

/// What a preview already carries, as a choice again: the notes that it has and, where it has no note, the rules. It is how a card that was asked before this window began is made again with
/// what was chosen on it.
pub(super) fn choice_of(carried: &[Carried]) -> Choice {
    let notes: BTreeSet<String> = carried.iter().filter(|one| !one.rule).map(|one| one.id.clone()).collect();
    let rules = notes.is_empty() && carried.iter().any(|one| one.rule);
    Choice { notes, rules }
}

/// What goes along when `choice` is made from what is offered: the rules that must be kept and the notes that were chosen, and nothing where nothing was chosen. A name that the keeper does not offer
/// (a decision that was taken back since, or never was one of this assistant's) is not among them, and a rule that was chosen where there is none carries nothing.
pub(super) fn carried(offered: &[Record], choice: &Choice) -> Vec<Carried> {
    let notes: Vec<&Record> = offered.iter().filter(|one| one.kind == Kind::Memory && choice.notes.contains(&one.id)).collect();
    let rules: Vec<&Record> = offered.iter().filter(|one| one.kind == Kind::Constraint).collect();
    if notes.is_empty() && !(choice.rules && !rules.is_empty()) {
        return Vec::new();
    }
    rules.into_iter().chain(notes).map(|one| Carried { id: one.id.clone(), revision: one.revision, rule: one.kind == Kind::Constraint, text: one.text.clone() }).collect()
}

/// Whether the decisions in `carried`, with the words of `used` bytes of the rest of the brief, still fit in it: a brief is never cut, so a choice that would make it too long is not made.
pub(super) fn fits(used: usize, carried: &[Carried]) -> bool {
    used + carried.iter().map(|one| one.text.len() + 4).sum::<usize>() + 512 <= MOST_PACKET
}

/// The decisions as the card lists them: each that the keeper offers, in the order that it offers them (rules first), as the preview stands for it, then any that the preview carries and the keeper
/// does not offer now. What a decision's words are, where it goes along, is what the PREVIEW says, since that is what would be sent.
pub(super) fn notes_of(carried: &[Carried], offered: &[Record]) -> Vec<DelegateNote> {
    let notes_go = carried.iter().any(|one| !one.rule);
    let stand_of = |one: &Carried| if one.rule && notes_go { DelegateStand::Rule } else { DelegateStand::Chosen };
    let mut rows: Vec<DelegateNote> = Vec::new();
    for record in offered {
        let from = record.origin.as_ref().map(|origin| origin.title.clone()).filter(|title| !title.is_empty());
        rows.push(match carried.iter().find(|one| one.id == record.id) {
            Some(one) => DelegateNote { id: one.id.clone(), rule: one.rule, text: one.text.clone(), from, stand: stand_of(one) },
            None => DelegateNote { id: record.id.clone(), rule: record.kind == Kind::Constraint, text: record.text.clone(), from, stand: DelegateStand::Out },
        });
    }
    for one in carried.iter().filter(|one| !offered.iter().any(|record| record.id == one.id)) {
        rows.push(DelegateNote { id: one.id.clone(), rule: one.rule, text: one.text.clone(), from: None, stand: stand_of(one) });
    }
    rows
}

/// Whether what a preview carries is still what the keeper offers: each decision with the revision and the words that were shown, and every rule that applies now among them. Where it is not the answer
/// is the notes that are still as they were, which a card made again keeps chosen; where the keeper cannot be read it is none, for nothing can be said to hold. Where nothing was carried, nothing is
/// held to anything.
pub(super) fn hold(carried: &[Carried], now: &Result<Vec<Record>, Unread>) -> Result<(), BTreeSet<String>> {
    if carried.is_empty() {
        return Ok(());
    }
    let Ok(offered) = now else { return Err(BTreeSet::new()) };
    let same = |one: &Carried| offered.iter().any(|record| record.id == one.id && record.revision == one.revision && record.text == one.text && (record.kind == Kind::Constraint) == one.rule);
    let rules_all_in = offered.iter().filter(|record| record.kind == Kind::Constraint).all(|record| carried.iter().any(|one| one.rule && one.id == record.id));
    if rules_all_in && carried.iter().all(same) {
        return Ok(());
    }
    Err(carried.iter().filter(|one| !one.rule && same(one)).map(|one| one.id.clone()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handoff::recall::{Origin, Reach, Spot};

    fn record(id: &str, kind: Kind, text: &str) -> Record {
        Record { id: id.to_string(), revision: 1, kind, text: text.to_string(), reach: Reach::default(), origin: None }
    }

    fn offered() -> Vec<Record> {
        vec![record("rule-a", Kind::Constraint, "Never push to main."), record("rule-b", Kind::Constraint, "Keep the schema as it is."), record("note-a", Kind::Memory, "Use tabs."), record("note-b", Kind::Memory, "Name tests after what they show.")]
    }

    fn ids(list: &[Carried]) -> Vec<&str> {
        list.iter().map(|one| one.id.as_str()).collect()
    }

    #[test]
    fn nothing_is_chosen_unless_a_person_chose_it() {
        assert!(carried(&offered(), &Choice::default()).is_empty(), "the default is none, rules included");
        assert!(carried(&[], &Choice { notes: ["note-a".to_string()].into(), rules: true }).is_empty(), "nothing offered, nothing to go");
    }

    #[test]
    fn a_note_brings_every_rule_with_it_and_only_the_notes_that_were_chosen() {
        let choice = Choice { notes: ["note-b".to_string()].into(), rules: false };
        let list = carried(&offered(), &choice);
        assert_eq!(ids(&list), ["rule-a", "rule-b", "note-b"], "all the rules, then the chosen note");
        assert!(list[0].rule && list[1].rule && !list[2].rule);
    }

    #[test]
    fn the_rules_may_be_chosen_without_a_note_and_all_of_them_go_together() {
        let list = carried(&offered(), &Choice { notes: BTreeSet::new(), rules: true });
        assert_eq!(ids(&list), ["rule-a", "rule-b"]);
    }

    #[test]
    fn a_name_that_is_not_offered_is_ignored_and_a_rule_cannot_be_chosen_as_a_note() {
        let choice = Choice { notes: ["note-of-bo".to_string(), "rule-a".to_string()].into(), rules: false };
        assert!(carried(&offered(), &choice).is_empty(), "a decision of another assistant, or a rule named as a note, brings nothing");
    }

    #[test]
    fn adding_and_taking_back_follow_what_the_decision_is() {
        let mut choice = Choice::default();
        choice.apply(false, "note-a", true);
        choice.apply(true, "rule-a", true);
        assert!(choice.notes.contains("note-a") && choice.rules);
        choice.apply(false, "note-a", false);
        choice.apply(true, "rule-b", false);
        assert!(choice.notes.is_empty() && !choice.rules, "a rule that is taken back takes every rule with it");
    }

    #[test]
    fn a_choice_that_a_preview_already_carries_is_made_again_the_same() {
        let first = carried(&offered(), &Choice { notes: ["note-a".to_string()].into(), rules: false });
        assert_eq!(choice_of(&first), Choice { notes: ["note-a".to_string()].into(), rules: false }, "the rules that came with a note are not a choice of their own");
        let rules = carried(&offered(), &Choice { notes: BTreeSet::new(), rules: true });
        assert_eq!(choice_of(&rules), Choice { notes: BTreeSet::new(), rules: true });
        assert_eq!(choice_of(&[]), Choice::default());
    }

    #[test]
    fn the_card_lists_what_goes_and_what_could_with_how_each_stands() {
        let list = carried(&offered(), &Choice { notes: ["note-a".to_string()].into(), rules: false });
        let rows = notes_of(&list, &offered());
        let stands: Vec<(&str, DelegateStand)> = rows.iter().map(|row| (row.id.as_str(), row.stand)).collect();
        assert_eq!(stands, [("rule-a", DelegateStand::Rule), ("rule-b", DelegateStand::Rule), ("note-a", DelegateStand::Chosen), ("note-b", DelegateStand::Out)]);
        let rows = notes_of(&[], &offered());
        assert!(rows.iter().all(|row| row.stand == DelegateStand::Out), "none goes along by default and the card says so for each");
        let alone = notes_of(&carried(&offered(), &Choice { notes: BTreeSet::new(), rules: true }), &offered());
        assert_eq!(alone[0].stand, DelegateStand::Chosen, "rules that were added alone can be taken back");
    }

    #[test]
    fn a_decision_that_was_carried_and_is_not_offered_any_more_is_still_listed_as_what_would_go() {
        let list = carried(&offered(), &Choice { notes: ["note-a".to_string(), "note-b".to_string()].into(), rules: false });
        let rows = notes_of(&list, &offered()[..3]);
        let last = rows.last().expect("the card lists it");
        assert_eq!((last.id.as_str(), last.stand, last.from.is_none()), ("note-b", DelegateStand::Chosen, true), "the preview is what is sent, so the card says it");
    }

    #[test]
    fn the_card_names_where_a_decision_was_written_and_never_puts_it_in_its_words() {
        let mut one = record("note-a", Kind::Memory, "Use tabs.");
        one.origin = Some(Origin { agent: "claude-code".to_string(), session: "s-1".to_string(), title: "Tabs or spaces".to_string(), spot: Spot { marks: Vec::new(), nth: 0, of: 0, before: 0 }, link: crate::handoff::recall::Link::Stale });
        let rows = notes_of(&[], &[one]);
        assert_eq!(rows[0].from.as_deref(), Some("Tabs or spaces"));
        assert_eq!(rows[0].text, "Use tabs.");
    }

    #[test]
    fn what_was_shown_holds_while_the_keeper_says_the_same_and_nothing_is_held_where_nothing_goes() {
        let list = carried(&offered(), &Choice { notes: ["note-a".to_string()].into(), rules: false });
        assert_eq!(hold(&list, &Ok(offered())), Ok(()));
        assert_eq!(hold(&[], &Err(Unread { why: "unreadable".to_string() })), Ok(()), "a task that carries nothing is held to nothing");
    }

    #[test]
    fn a_changed_note_a_note_taken_back_and_a_rule_added_since_are_each_not_what_was_shown() {
        let list = carried(&offered(), &Choice { notes: ["note-a".to_string(), "note-b".to_string()].into(), rules: false });

        let mut changed = offered();
        changed[2].revision = 2;
        changed[2].text = "Use spaces.".to_string();
        assert_eq!(hold(&list, &Ok(changed)), Err(["note-b".to_string()].into()), "only the note that is as it was stays chosen");

        let mut gone = offered();
        gone.remove(3);
        assert_eq!(hold(&list, &Ok(gone)), Err(["note-a".to_string()].into()));

        let mut more = offered();
        more.push(record("rule-c", Kind::Constraint, "Ask before deleting."));
        assert_eq!(hold(&list, &Ok(more)), Err(["note-a".to_string(), "note-b".to_string()].into()), "a rule that came since is not among what was shown, and nothing hands it over unseen");

        let mut worded = offered();
        worded[0].text = "Never push anywhere.".to_string();
        assert!(hold(&list, &Ok(worded)).is_err(), "a rule that was reworded is not the rule that was shown");
    }

    #[test]
    fn a_decision_with_the_same_words_under_another_name_is_not_the_one_that_was_shown() {
        let list = carried(&offered(), &Choice { notes: ["note-a".to_string()].into(), rules: false });
        let mut again = offered();
        again[2].id = "note-z".to_string();
        assert!(hold(&list, &Ok(again)).is_err(), "a note that was deleted and written again, or one that is another assistant's with the same words, was not approved for this task");
    }

    #[test]
    fn a_decision_that_is_a_rule_no_more_or_a_note_that_became_a_rule_is_not_what_was_shown() {
        let list = carried(&offered(), &Choice { notes: ["note-a".to_string()].into(), rules: false });
        let mut eased = offered();
        eased[0].kind = Kind::Memory;
        assert!(hold(&list, &Ok(eased)).is_err(), "a rule that was made optional must not ride as a rule, and is no longer among the rules that apply");
        let mut hardened = offered();
        hardened[2].kind = Kind::Constraint;
        assert!(hold(&list, &Ok(hardened)).is_err(), "a note that became a rule is a rule that was not among those shown");
    }

    #[test]
    fn a_keeper_that_cannot_be_read_holds_nothing_that_was_carried() {
        let list = carried(&offered(), &Choice { notes: ["note-a".to_string()].into(), rules: false });
        assert_eq!(hold(&list, &Err(Unread { why: "the file is held".to_string() })), Err(BTreeSet::new()));
    }

    #[test]
    fn a_choice_that_would_make_the_brief_too_long_is_not_made() {
        let list = carried(&offered(), &Choice { notes: ["note-a".to_string()].into(), rules: false });
        assert!(fits(1000, &list));
        assert!(!fits(MOST_PACKET, &list), "a brief is never cut");
    }
}
