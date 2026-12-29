//! What of an assistant's decisions goes along with ONE task that it hands to another agent, as a person chose it on the card of that task, and the check that it is still what was shown.
//!
//! Nothing goes along unless a person added it for this task: a task starts with none, what was chosen for one is chosen for no other, and a card that is made again after a part was left out
//! keeps the choice. Only the decisions of the assistant that hands the task over are offered (`Keeper::read_of`), in the Project that it is cleared in, so what another assistant of the Project
//! kept is never in the list, in the brief or in a check. A rule that applies is never left out of a task that takes decisions along: all the rules go together, and with any note.
//!
//! A choice is the choice of ONE Project and names each note at the revision that was looked at when it was added (`Choice`): a task that is made again for another Project carries nothing of it,
//! rules included, and a note that is another revision by then is not carried either, so that a person looks at the words again and adds them again (`kept_whole` says that something was dropped).
//!
//! What was shown is held to what the keeper says NOW before a yes is taken, again before the work is begun and once more as the start is made (`hold`): a decision that was changed, taken back or
//! added as a rule since is not what was seen, so nothing is handed over and the card is made again with what is true now, and the notes that changed are not chosen any more. This module decides
//! and asks nothing: the window reads.

use crate::assistant_grants::packet::{Attachment, Carried};
use crate::chat;
use crate::chat_ui::{DelegateKind, DelegatePiece};
use std::path::Path;
use crate::assistant_tasks::propose::MOST_PACKET;
use crate::assistants::id::ProjectId;
use crate::chat_ui::{DelegateNote, DelegateStand};
use crate::handoff::recall::{Kind, Record, Unread};
use std::collections::{BTreeMap, BTreeSet};

/// Never infer an upload from a path in the assistant's request. The most
/// recent submitted user turn is the only source of suggestions. No disk IO
/// is needed to draw them, and a stale row cannot select a different path.
pub(super) fn candidates(items: &[chat::Item]) -> impl Iterator<Item = &String> {
    let files = items.iter().rev().find_map(|item| match item {
        chat::Item::User { queued: false, files, .. } => Some(files.as_slice()),
        _ => None,
    }).unwrap_or_default();
    files.iter().take(chat::MOST_FILES_WITH_A_MESSAGE).filter(|path| crate::chat_ui::is_picture(Path::new(path)))
}

pub(super) fn image_id(op: &str, path: &str) -> String {
    format!("image-{op}-{}", crate::sha256::hex(path.as_bytes()))
}

pub(super) fn image_piece(op: &str, path: &str, selected: Option<&Attachment>) -> DelegatePiece {
    let label = Path::new(path).file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut lines = vec![crate::assistant_tasks::one_line(path)];
    if let Some(image) = selected {
        let fingerprint = format!("sha256:{}", image.sha256);
        lines.insert(0, format!("{} · {} · {fingerprint}", image.mime, crate::figures::size_words(image.byte_len)));
    }
    DelegatePiece { id: image_id(op, path), kind: DelegateKind::File, label, lines, out: selected.is_none() }
}

/// What a person chose to hand over with one task.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Choice {
    /// The Project that the choice was made in. What a person looked at in one Project is not looked at again by a task that is for another, so it carries nothing there.
    pub(super) project: Option<ProjectId>,
    /// The notes, by the name that their keeper knows them by, each at the revision that was looked at when it was added.
    pub(super) notes: BTreeMap<String, u64>,
    /// Keep the rules on this assignment even if its last optional decision becomes stale.
    pub(super) rules: bool,
}

impl Choice {
    /// Whether nothing was chosen: no note, and the rules not alone. The keeper is not asked for a task that chose nothing.
    pub(super) fn is_none(&self) -> bool {
        self.notes.is_empty() && !self.rules
    }

    /// A person added the decision `id` at `revision` in `project` (`add`) or took it back, where `rule` says it is a rule that must be kept. A choice that was made in another Project is let go of
    /// first, whole: it is not a choice of this one.
    pub(super) fn apply(&mut self, project: &ProjectId, rule: bool, id: &str, revision: u64, add: bool) {
        if !add && (rule || self.project.as_ref() != Some(project) || self.notes.get(id) != Some(&revision)) {
            return;
        }
        if self.project.as_ref() != Some(project) {
            *self = Choice { project: Some(project.clone()), ..Choice::default() };
        }
        if add {
            self.rules = true;
            if !rule {
                self.notes.insert(id.to_string(), revision);
            }
        } else {
            self.notes.remove(id);
        }
    }

    /// A restored preview does not say whether its rules were picked before the notes. Removing the
    /// last note must leave those rules on the card even after a restart.
    pub(super) fn leave_out(&mut self, project: &ProjectId, shown: &[Carried], id: &str, revision: u64) -> bool {
        if self.project.as_ref() != Some(project) {
            return false;
        }
        let Some(row) = shown.iter().find(|one| one.id == id && one.revision == revision) else { return false };
        if row.rule || self.notes.get(id) != Some(&revision) {
            return false;
        }
        self.apply(project, row.rule, id, revision, false);
        if self.notes.is_empty() {
            self.rules = shown.iter().any(|one| one.rule);
        }
        true
    }
}

/// What a preview already carries, as a choice again, in `project`: the notes that it has, each at its revision, and the rules that were shown. It is how a card that was asked before this
/// window began is made again with what was chosen on it.
pub(super) fn choice_of(project: &ProjectId, carried: &[Carried]) -> Choice {
    let notes: BTreeMap<String, u64> = carried.iter().filter(|one| !one.rule).map(|one| (one.id.clone(), one.revision)).collect();
    let rules = carried.iter().any(|one| one.rule);
    if notes.is_empty() && !rules {
        return Choice::default();
    }
    Choice { project: Some(project.clone()), notes, rules }
}

/// What goes along when `choice` is made from what is offered in `project`: the rules that must be kept and the notes that were chosen, and nothing where nothing was chosen. A choice that was made in
/// another Project carries nothing here, rules included. A name that the keeper does not offer (a decision that was taken back since, or never was one of this assistant's), a note that is another
/// revision than the one that was chosen, and a rule that was chosen where there is none, carry nothing.
pub(super) fn carried(offered: &[Record], project: &ProjectId, choice: &Choice) -> Vec<Carried> {
    if choice.project.as_ref() != Some(project) {
        return Vec::new();
    }
    let notes: Vec<&Record> = offered.iter().filter(|one| one.kind == Kind::Memory && choice.notes.get(&one.id) == Some(&one.revision)).collect();
    let rules: Vec<&Record> = offered.iter().filter(|one| one.kind == Kind::Constraint).collect();
    if notes.is_empty() && !(choice.rules && !rules.is_empty()) {
        return Vec::new();
    }
    rules.into_iter().chain(notes).map(|one| Carried { id: one.id.clone(), revision: one.revision, rule: one.kind == Kind::Constraint, text: one.text.clone() }).collect()
}

/// Whether a preview that carries `carried` has all of `choice`: each chosen note at the revision that was chosen, and rules where they were chosen alone. Where it does not, something that a person
/// chose is not what is offered now (another Project, another revision, taken back), and the card says so and does not choose it for them again.
pub(super) fn kept_whole(choice: &Choice, carried: &[Carried]) -> bool {
    let notes_in = choice.notes.iter().all(|(id, revision)| carried.iter().any(|one| !one.rule && &one.id == id && one.revision == *revision));
    let rules_in = !(choice.rules && choice.notes.is_empty()) || carried.iter().any(|one| one.rule);
    notes_in && rules_in
}

/// Whether the decisions in `carried`, with the words of `used` bytes of the rest of the brief, still fit in it: a brief is never cut, so a choice that would make it too long is not made.
pub(super) fn fits(used: usize, carried: &[Carried]) -> bool {
    used + carried.iter().map(|one| one.text.len() + 4).sum::<usize>() + 512 <= MOST_PACKET
}

/// The decisions as the card lists them: each that the keeper offers, in the order that it offers them (rules first), as the preview stands for it, then any that the preview carries and the keeper
/// does not offer now. What a decision's words are, where it goes along, is what the PREVIEW says, since that is what would be sent.
pub(super) fn notes_of(carried: &[Carried], offered: &[Record]) -> Vec<DelegateNote> {
    let stand_of = |one: &Carried| if one.rule { DelegateStand::Rule } else { DelegateStand::Chosen };
    let mut rows: Vec<DelegateNote> = Vec::new();
    for record in offered {
        // An untitled Thread is still a source, just as on the Decisions card. Its session ID stays private.
        let from = record.origin.as_ref().map(|origin| {
            super::super::assistant_proposal::provenance::public_title(&origin.title)
                .unwrap_or(tr!("a Thread")).to_string()
        });
        rows.push(match carried.iter().find(|one| one.id == record.id) {
            Some(one) => {
                let current = matches_record(one, record);
                DelegateNote { id: one.id.clone(), rule: one.rule, revision: one.revision, text: one.text.clone(), from: from.filter(|_| current), project_only: current.then_some(record.reach.project.is_some()), stale: !current, stand: stand_of(one) }
            }
            None => DelegateNote { id: record.id.clone(), rule: record.kind == Kind::Constraint, revision: record.revision, text: record.text.clone(), from, project_only: Some(record.reach.project.is_some()), stale: record.kind == Kind::Constraint && !carried.is_empty(), stand: DelegateStand::Out },
        });
    }
    for one in carried.iter().filter(|one| !offered.iter().any(|record| record.id == one.id)) {
        rows.push(DelegateNote { id: one.id.clone(), rule: one.rule, revision: one.revision, text: one.text.clone(), from: None, project_only: None, stale: true, stand: stand_of(one) });
    }
    rows
}

fn matches_record(one: &Carried, record: &Record) -> bool {
    record.id == one.id && record.revision == one.revision && record.text == one.text && (record.kind == Kind::Constraint) == one.rule
}

/// Whether what a preview carries is still what the keeper offers: each decision with the revision and the words that were shown, and every rule that applies now among them. Where it is not the answer
/// is the notes that are still as they were, which a card made again keeps chosen; where the keeper cannot be read it is none, for nothing can be said to hold. Where nothing was carried, nothing is
/// held to anything.
pub(super) fn hold(carried: &[Carried], now: &Result<Vec<Record>, Unread>) -> Result<(), BTreeSet<String>> {
    if carried.is_empty() {
        return Ok(());
    }
    let Ok(offered) = now else { return Err(BTreeSet::new()) };
    let same = |one: &Carried| offered.iter().any(|record| matches_record(one, record));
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
    use std::path::Path;

    #[test]
    fn only_the_latest_submitted_images_are_offered_and_none_are_preselected() {
        let user = |queued, files| chat::Item::User { queued, files, text: "other.png".into() };
        let log = [user(false, vec!["old.png".into()]), user(false, vec!["a.png".into(), "b.jpg".into(), "c.txt".into()]),
            user(true, vec!["queued.png".into()])];
        let choices = candidates(&log).map(String::as_str).collect::<Vec<_>>();
        assert_eq!(choices, ["a.png", "b.jpg"]);
        assert!(choices.iter().all(|path| image_piece("one", path, None).out));
        assert_ne!(image_id("one", choices[0]), image_id("two", choices[0]));
        assert_ne!(image_id("one", choices[0]), image_id("one", choices[1]));
    }

    fn record(id: &str, kind: Kind, text: &str) -> Record {
        Record { id: id.to_string(), revision: 1, kind, text: text.to_string(), reach: Reach::default(), origin: None }
    }

    fn offered() -> Vec<Record> {
        vec![record("rule-a", Kind::Constraint, "Never push to main."), record("rule-b", Kind::Constraint, "Keep the schema as it is."), record("note-a", Kind::Memory, "Use tabs."), record("note-b", Kind::Memory, "Name tests after what they show.")]
    }

    fn here() -> ProjectId {
        ProjectId::of("", Path::new("/project-a"))
    }

    fn elsewhere() -> ProjectId {
        ProjectId::of("", Path::new("/project-b"))
    }

    /// A choice made here, with these notes at the first revision.
    fn choice(notes: &[&str], rules: bool) -> Choice {
        Choice { project: Some(here()), notes: notes.iter().map(|id| (id.to_string(), 1)).collect(), rules }
    }

    fn ids(list: &[Carried]) -> Vec<&str> {
        list.iter().map(|one| one.id.as_str()).collect()
    }

    #[test]
    fn nothing_is_chosen_unless_a_person_chose_it() {
        assert!(carried(&offered(), &here(), &Choice::default()).is_empty(), "the default is none, rules included");
        assert!(Choice::default().is_none());
        assert!(carried(&[], &here(), &choice(&["note-a"], true)).is_empty(), "nothing offered, nothing to go");
    }

    #[test]
    fn a_note_brings_every_rule_with_it_and_only_the_notes_that_were_chosen() {
        let list = carried(&offered(), &here(), &choice(&["note-b"], false));
        assert_eq!(ids(&list), ["rule-a", "rule-b", "note-b"], "all the rules, then the chosen note");
        assert!(list[0].rule && list[1].rule && !list[2].rule);
    }

    #[test]
    fn the_rules_may_be_chosen_without_a_note_and_all_of_them_go_together() {
        let list = carried(&offered(), &here(), &choice(&[], true));
        assert_eq!(ids(&list), ["rule-a", "rule-b"]);
    }

    #[test]
    fn a_name_that_is_not_offered_is_ignored_and_a_rule_cannot_be_chosen_as_a_note() {
        assert!(carried(&offered(), &here(), &choice(&["note-of-bo", "rule-a"], false)).is_empty(), "a decision of another assistant, or a rule named as a note, brings nothing");
    }

    #[test]
    fn a_choice_made_in_one_project_carries_nothing_in_another_not_even_the_rules() {
        assert!(carried(&offered(), &elsewhere(), &choice(&["note-a"], false)).is_empty(), "a note that was chosen in another Project");
        assert!(carried(&offered(), &elsewhere(), &choice(&[], true)).is_empty(), "the rules that were chosen alone in another Project: those of this one were never looked at");
        assert!(carried(&offered(), &elsewhere(), &choice(&["note-a"], true)).is_empty());
        assert!(!carried(&offered(), &here(), &choice(&["note-a"], false)).is_empty(), "and the same choice in the Project that it was made in carries");
        let unmade = Choice { project: None, notes: [("note-a".to_string(), 1)].into(), rules: false };
        assert!(carried(&offered(), &here(), &unmade).is_empty(), "a choice that names no Project is no choice of any");
    }

    #[test]
    fn a_note_is_carried_only_at_the_revision_that_was_chosen() {
        let mut now = offered();
        now[2].revision = 2;
        now[2].text = "Use spaces.".to_string();
        assert!(carried(&now, &here(), &choice(&["note-a"], false)).is_empty(), "the words that were looked at are not these");
        let mut again = choice(&["note-a"], false);
        again.notes.insert("note-a".to_string(), 2);
        assert_eq!(ids(&carried(&now, &here(), &again)), ["rule-a", "rule-b", "note-a"], "added again, after looking at the words that stand now");
    }

    #[test]
    fn adding_and_taking_back_follow_what_the_decision_is() {
        let mut one = Choice::default();
        one.apply(&here(), false, "note-a", 1, true);
        one.apply(&here(), true, "rule-a", 1, true);
        assert!(one.notes.contains_key("note-a") && one.rules && one.project == Some(here()));
        one.apply(&here(), false, "note-a", 1, false);
        one.apply(&here(), true, "rule-b", 1, false);
        assert_eq!(ids(&carried(&offered(), &here(), &one)), ["rule-a", "rule-b"]);
    }

    #[test]
    fn adding_in_another_project_starts_a_choice_of_that_project_and_lets_go_of_the_old_one() {
        let mut one = choice(&["note-a", "note-b"], false);
        one.apply(&elsewhere(), false, "note-c", 3, true);
        assert_eq!((one.project.clone(), one.notes.keys().map(String::as_str).collect::<Vec<_>>(), one.notes["note-c"]), (Some(elsewhere()), vec!["note-c"], 3));
        let local = [record("rule-c", Kind::Constraint, "Use a branch."), record("note-c", Kind::Memory, "Run the suite.")];
        let mut rules = choice(&[], true);
        rules.apply(&elsewhere(), false, "note-c", 1, true);
        assert!(carried(&offered(), &here(), &rules).is_empty());
        assert_eq!(ids(&carried(&local, &elsewhere(), &rules)), ["rule-c", "note-c"]);
    }

    #[test]
    fn a_choice_that_a_preview_already_carries_is_made_again_the_same() {
        let first = carried(&offered(), &here(), &choice(&["note-a"], false));
        assert_eq!(choice_of(&here(), &first), choice(&["note-a"], true));
        let rules = carried(&offered(), &here(), &choice(&[], true));
        assert_eq!(choice_of(&here(), &rules), choice(&[], true));
        assert_eq!(choice_of(&here(), &[]), Choice::default());
    }

    #[test]
    fn refresh_after_restart_keeps_required_rules_when_the_last_note_changed() {
        let mut live = Choice::default();
        live.apply(&here(), false, "note-a", 1, true);
        let preview = carried(&offered(), &here(), &live);
        let mut updated = offered();
        updated[2].revision += 1;
        let kept = hold(&preview, &Ok(updated.clone())).unwrap_err();
        for mut task in [live, choice_of(&here(), &preview)] {
            task.notes.retain(|id, _| kept.contains(id));
            let next = carried(&updated, &here(), &task);
            assert_eq!(ids(&next), ["rule-a", "rule-b"]);
            assert!(hold(&next, &Ok(updated.clone())).is_ok());
            assert!(carried(&updated, &elsewhere(), &task).is_empty());
        }
    }

    #[test]
    fn leaving_out_the_last_note_keeps_the_rules_after_restoring_a_preview() {
        let list = carried(&offered(), &here(), &choice(&["note-a"], true));
        let mut picked = choice_of(&here(), &list);
        assert!(!picked.leave_out(&elsewhere(), &list, "note-a", 1));
        assert!(!picked.leave_out(&here(), &list, "note-a", 2));
        assert!(!picked.leave_out(&here(), &list, "rule-a", 1), "rules are locked while a note goes along");
        assert_eq!(carried(&offered(), &here(), &picked), list);
        assert!(picked.leave_out(&here(), &list, "note-a", 1));
        let rules = carried(&offered(), &here(), &picked);
        assert_eq!(ids(&rules), ["rule-a", "rule-b"]);
        assert!(!picked.leave_out(&here(), &rules, "rule-b", 1));
        assert_eq!(carried(&offered(), &here(), &picked), rules);
    }

    #[test]
    fn a_preview_that_dropped_what_was_chosen_is_not_whole() {
        let whole = carried(&offered(), &here(), &choice(&["note-a"], false));
        assert!(kept_whole(&choice(&["note-a"], false), &whole));
        assert!(kept_whole(&Choice::default(), &[]), "nothing chosen, nothing dropped");

        let mut now = offered();
        now[2].revision = 2;
        let revised = carried(&now, &here(), &choice(&["note-a"], false));
        assert!(!kept_whole(&choice(&["note-a"], false), &revised), "a note that is another revision by now");
        assert!(!kept_whole(&choice(&["note-a"], false), &carried(&offered(), &elsewhere(), &choice(&["note-a"], false))), "a choice that was made in another Project");
        assert!(!kept_whole(&choice(&[], true), &[]), "rules that were chosen alone, and are none now");
        assert!(kept_whole(&choice(&["note-a"], true), &whole), "rules ride with a note, so they are no part of what was chosen as notes");
    }

    #[test]
    fn the_card_lists_what_goes_and_what_could_with_how_each_stands() {
        let list = carried(&offered(), &here(), &choice(&["note-a"], false));
        let rows = notes_of(&list, &offered());
        let stands: Vec<(&str, DelegateStand)> = rows.iter().map(|row| (row.id.as_str(), row.stand)).collect();
        assert_eq!(stands, [("rule-a", DelegateStand::Rule), ("rule-b", DelegateStand::Rule), ("note-a", DelegateStand::Chosen), ("note-b", DelegateStand::Out)]);
        assert!(rows.iter().all(|row| row.revision == 1), "each row says which revision its words are of");
        let rows = notes_of(&[], &offered());
        assert!(rows.iter().all(|row| row.stand == DelegateStand::Out), "none goes along by default and the card says so for each");
        let alone = notes_of(&carried(&offered(), &here(), &choice(&[], true)), &offered());
        assert_eq!(alone[0].stand, DelegateStand::Rule);
    }

    #[test]
    fn a_decision_that_was_carried_and_is_not_offered_any_more_is_still_listed_as_what_would_go() {
        let list = carried(&offered(), &here(), &choice(&["note-a", "note-b"], false));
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
    fn an_untitled_source_stays_on_the_card_when_a_second_note_is_left_out() {
        let mut records = offered();
        records[2].origin = Some(Origin {
            agent: "claude".into(),
            session: "private-session".into(),
            title: String::new(),
            spot: Spot { marks: Vec::new(), nth: 0, of: 0, before: 0 },
            link: crate::handoff::recall::Link::Stale,
        });
        let mut picked = choice(&["note-a", "note-b"], false);
        picked.apply(&here(), false, "note-b", 1, false);
        let sent = carried(&records, &here(), &picked);
        let rows = notes_of(&sent, &records);
        let source = rows[2].from.as_deref().expect("the chosen note still has a source");
        assert!(!source.is_empty() && !source.contains("private-session"));
        assert!(rows[3].from.is_none() && rows[3].stand == DelegateStand::Out);
        assert!(rows[..2].iter().all(|row| row.stand == DelegateStand::Rule));
        assert_eq!(ids(&sent), ["rule-a", "rule-b", "note-a"]);
        assert_eq!(sent[2].text, records[2].text, "only the decision itself goes into the brief");
    }

    #[test]
    fn a_stale_press_cannot_remove_a_newer_pick_or_clear_another_project() {
        let mut picked = choice(&["note-a"], false);
        let old = carried(&offered(), &here(), &picked);
        picked.apply(&here(), false, "note-a", 2, true);
        let before = picked.clone();
        assert!(!picked.leave_out(&here(), &old, "note-a", 1));
        picked.apply(&elsewhere(), false, "note-a", 2, false);
        assert_eq!(picked, before);
    }

    #[test]
    fn source_disclosure_follows_the_preview_revision_and_hides_private_titles() {
        let mut records = offered();
        let list = carried(&records, &here(), &choice(&["note-a"], false));
        records[2].origin = Some(Origin {
            agent: "claude".into(),
            session: "private-session".into(),
            title: "sk-abcdefghijklmnopqrstuvwxyz123456".into(),
            spot: Spot { marks: Vec::new(), nth: 0, of: 0, before: 0 },
            link: crate::handoff::recall::Link::Stale,
        });
        let rows = notes_of(&list, &records);
        let title = rows[2].from.as_deref().unwrap();
        assert!(!title.contains("sk-") && !title.contains("private-session"));
        records[2].revision += 1;
        records[2].origin.as_mut().unwrap().title = "Later source".into();
        let stale = notes_of(&list, &records);
        assert!(stale[2].stale && stale[2].from.is_none());
        assert!(!stale[0].stale && !stale[3].stale);
        assert!(notes_of(&list, &[]).iter().all(|row| row.stale));
        assert!(hold(&list, &Ok(records)).is_err());
    }

    #[test]
    fn what_was_shown_holds_while_the_keeper_says_the_same_and_nothing_is_held_where_nothing_goes() {
        let list = carried(&offered(), &here(), &choice(&["note-a"], false));
        assert_eq!(hold(&list, &Ok(offered())), Ok(()));
        assert_eq!(hold(&[], &Err(Unread { why: "unreadable".to_string() })), Ok(()), "a task that carries nothing is held to nothing");
    }

    #[test]
    fn a_changed_note_a_note_taken_back_and_a_rule_added_since_are_each_not_what_was_shown() {
        let list = carried(&offered(), &here(), &choice(&["note-a", "note-b"], false));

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
        let list = carried(&offered(), &here(), &choice(&["note-a"], false));
        let mut again = offered();
        again[2].id = "note-z".to_string();
        assert!(hold(&list, &Ok(again)).is_err(), "a note that was deleted and written again, or one that is another assistant's with the same words, was not approved for this task");
    }

    #[test]
    fn a_decision_that_is_a_rule_no_more_or_a_note_that_became_a_rule_is_not_what_was_shown() {
        let list = carried(&offered(), &here(), &choice(&["note-a"], false));
        let mut eased = offered();
        eased[0].kind = Kind::Memory;
        assert!(hold(&list, &Ok(eased)).is_err(), "a rule that was made optional must not ride as a rule, and is no longer among the rules that apply");
        let mut hardened = offered();
        hardened[2].kind = Kind::Constraint;
        assert!(hold(&list, &Ok(hardened)).is_err(), "a note that became a rule is a rule that was not among those shown");
    }

    #[test]
    fn a_keeper_that_cannot_be_read_holds_nothing_that_was_carried() {
        let list = carried(&offered(), &here(), &choice(&["note-a"], false));
        assert_eq!(hold(&list, &Err(Unread { why: "the file is held".to_string() })), Err(BTreeSet::new()));
    }

    #[test]
    fn a_choice_that_would_make_the_brief_too_long_is_not_made() {
        let list = carried(&offered(), &here(), &choice(&["note-a"], false));
        assert!(fits(1000, &list));
        assert!(!fits(MOST_PACKET, &list), "a brief is never cut");
    }

    #[test]
    fn a_new_required_rule_invalidates_only_a_grant_with_memory() {
        let mut records = offered();
        let packet = carried(&records, &here(), &choice(&["note-a"], false));
        records.push(record("late", Kind::Constraint, "Stay offline."));
        assert!(notes_of(&packet, &records).last().unwrap().stale);
        assert!(hold(&packet, &Ok(records.clone())).is_err());
        assert!(notes_of(&[], &records).iter().all(|row| !row.stale && row.stand == DelegateStand::Out));
        assert!(carried(&records, &here(), &Choice::default()).is_empty());
    }

    #[test]
    fn a_replaced_rule_cannot_borrow_scope_or_authority_from_the_current_record() {
        let mut records = offered();
        records[0].reach.project = Some(here());
        let packet = carried(&records, &here(), &choice(&[], true));
        assert_eq!(notes_of(&packet, &records)[0].project_only, Some(true));
        records[0].revision += 1;
        records[0].reach.project = None;
        let rows = notes_of(&packet, &records);
        assert!(rows[0].stale && rows[0].project_only.is_none());
        assert_eq!(rows[0].stand, DelegateStand::Rule);
        assert_eq!(hold(&packet, &Ok(records)), Err(BTreeSet::new()));
    }
}
