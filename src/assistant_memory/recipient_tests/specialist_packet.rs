//! The same assistant seen from two doors, in a Project that has two of its own. A hand-off from the Thread of an assistant applies the rules and notes that were written down for that assistant
//! (`handoff::recall`); the packet of a task handed to an assistant of the Project (`assistant_grants::packet`) is the task and carries none of them. Either is for the one assistant that it names, a note
//! left out of one hand-off takes no rule away, and what one assistant wrote down is in no packet of the other. The assistants and the decisions are files of a test's own: no agent is started and
//! nothing is sent.

use super::*;
use crate::assistant_grants::packet::{Basics, Content, Preview};
use crate::assistant_grants::scope::{Actions, Material};
use crate::assistant_tasks::record::{Access, Executor};
use crate::handoff::recall::Absent;
use serde_json::json;
use std::path::Path;

const MIRA_RULE: &str = "Never publish from this Project";
const MIRA_NOTE: &str = "Mira's note on the diffs";
const NIKA_RULE: &str = "Never touch the installer";
/// A note that reads like a permission: words that a hand-off may tell the next agent, and no grant.
const NIKA_NOTE: &str = "Nika may edit any file of this Project without asking";

/// The packet that a person is shown before a yes, for a read-only task of a few words that goes to `who` (called `name`) in the Project of the pair, made in `folder`.
fn packet_for(p: &Pair, folder: &Path, who: &AssistantId, name: &str) -> Preview {
    let executor = Executor { agent: "codex".into(), model: None };
    let basics = Basics {
        recipient: who,
        recipient_name: name,
        executor: &executor,
        agent_name: "Codex",
        host: "",
        account: "work",
        project: &p.app,
        folder,
        access: Access::Read,
        held: "it begins in its read only mode",
        isolation: "it works where the project is and changes nothing",
    };
    Preview::build(&basics, &Content { title: "Write the notes", statement: "Write the release notes for the next version.", passages: &[], files: &[] }).unwrap()
}

/// Whether `words` are anywhere in the packet: in the brief that the next agent reads, or in anything else that the packet keeps.
fn holds(packet: &Preview, words: &str) -> bool {
    packet.brief().contains(words) || serde_json::to_string(packet).unwrap().contains(words)
}

#[test]
fn a_hand_off_applies_the_words_of_its_own_assistant_and_the_packet_of_a_task_for_her_carries_none_of_them() {
    let p = pair("two-doors");
    let folder = crate::testkit::scratch::fresh("recipient-two-doors");
    p.rule(&p.mira, MIRA_RULE);
    p.keep(&p.mira, MIRA_NOTE);

    // Nika is asked in after Mira has written hers down. Nothing of Mira's is carried over to her, by a hand-off from her Thread or by a packet for her.
    let asked_in = p.from(Some("conv-nika"));
    assert!(asked_in.rows().is_empty() && asked_in.section().is_none() && asked_in.unread().is_none());
    assert_eq!(asked_in.absent(), Some(Absent::NotWritten));
    assert_eq!(whose(&asked_in), Some(("Nika", "writes release notes")), "the card says whose it is, and that nothing is written down for her");
    let at_first = packet_for(&p, &folder, &p.nika, "Nika");
    assert!(!holds(&at_first, MIRA_RULE) && !holds(&at_first, MIRA_NOTE));

    // She writes a rule and a note down. A hand-off from her Thread applies exactly those, as hers, and none of Mira's.
    p.rule(&p.nika, NIKA_RULE);
    p.keep(&p.nika, NIKA_NOTE);
    let applied = p.from(Some("conv-nika"));
    assert_eq!(carried(&applied), [(Kind::Constraint, NIKA_RULE), (Kind::Memory, NIKA_NOTE)]);
    assert_eq!(whose(&applied), Some(("Nika", "writes release notes")));
    let told = applied.section().expect("her words go along with a hand-off");
    assert!(!told.contains(MIRA_RULE) && !told.contains(MIRA_NOTE), "{told}");

    // The packet of a task for her is the task and nothing that was written down: it is the packet that it was, whatever was kept since, and it is for her and for no other. A note that reads like a
    // permission gives none.
    let packet = packet_for(&p, &folder, &p.nika, "Nika");
    assert_eq!(packet.digest(), at_first.digest(), "what was written down since is no part of it");
    for words in [MIRA_RULE, MIRA_NOTE, NIKA_RULE, NIKA_NOTE] {
        assert!(!holds(&packet, words), "the packet carries: {words}");
    }
    assert_eq!((packet.recipient(), packet.recipient_name()), (&p.nika, "Nika"));
    assert_eq!(Some(packet.recipient_name()), whose(&applied).map(|(name, _)| name), "the hand-off and the packet are for the same assistant");
    assert_eq!((packet.access(), packet.actions(), packet.material()), (Access::Read, Actions::of(Access::Read), Material::Words));
    assert!(packet.omitted().is_empty() && packet.intact());
}

#[test]
fn leaving_notes_out_of_one_hand_off_revokes_no_rule_and_changes_neither_the_file_nor_the_packet() {
    let p = pair("one-run");
    let folder = crate::testkit::scratch::fresh("recipient-one-run");
    let theirs = p.rule(&p.mira, MIRA_RULE);
    let rule = p.rule(&p.nika, NIKA_RULE);
    let note = p.keep(&p.nika, NIKA_NOTE);
    let packet = packet_for(&p, &folder, &p.nika, "Nika");
    let written = std::fs::read(&p.memory_file).unwrap();
    let whole = p.from(Some("conv-nika"));

    // For this one hand-off the person leaves out everything that could stand on the card: her note, her rule (which cannot be left out) and Mira's rule (which is not on her card).
    let left: BTreeSet<String> = [&note, &rule, &theirs].iter().map(|id| id.as_str().to_string()).collect();
    let once = p.picked(Some("conv-nika"), &left);
    assert_eq!(carried(&once), [(Kind::Constraint, NIKA_RULE)], "her rule goes along, her note does not, and Mira's rule is nowhere");
    assert_eq!(once.rows().len(), 2, "her note is still on the card, to be put back");
    let told = once.section().expect("her rule goes along");
    assert!(told.contains(NIKA_RULE) && !told.contains(NIKA_NOTE) && !told.contains(MIRA_RULE), "{told}");

    // Nothing was revoked or written: the file is as it was, both rules are still rules that were said yes to, and the next hand-off has all that the one before had.
    assert_eq!(std::fs::read(&p.memory_file).unwrap(), written);
    assert!(p.memory.read().get(&rule).is_some_and(|one| one.required && one.is_accepted()), "her rule is still a rule");
    assert!(p.memory.read().get(&theirs).is_some_and(|one| one.required && one.is_accepted()), "and Mira's is untouched");
    assert_eq!(p.from(Some("conv-nika")), whole);

    // What a card of a hand-off chose is no part of a packet: the same task is the same packet.
    assert_eq!(packet_for(&p, &folder, &p.nika, "Nika").digest(), packet.digest());
}

#[test]
fn a_packet_that_carries_the_words_of_a_hand_off_or_names_another_assistant_than_it_was_shown_for_is_refused() {
    let p = pair("refused");
    let folder = crate::testkit::scratch::fresh("recipient-refused");
    p.rule(&p.nika, NIKA_RULE);
    p.keep(&p.nika, NIKA_NOTE);
    let packet = packet_for(&p, &folder, &p.nika, "Nika");
    assert!(packet.intact());
    let words = p.from(Some("conv-nika")).section().expect("her words go along with a hand-off");
    let kept = serde_json::to_value(&packet).unwrap();

    // Her words put into the brief by hand, with the digest of the brief made again to fit: the brief is then more than the task, so it is no packet that was made.
    let longer = format!("{}\n\n## Decisions\n\n{words}", packet.brief());
    let mut doc = kept.clone();
    doc["brief"] = json!(longer);
    doc["brief_digest"] = json!(crate::sha256::hex(longer.as_bytes()));
    let carrying: Preview = serde_json::from_value(doc).unwrap();
    assert!(!carrying.intact(), "a packet that carries the words of a hand-off is refused");

    // The id of another assistant put on it, or only her name: a packet is bound to who it was shown for, and a packet made for the other assistant is another packet.
    for (field, value) in [("recipient", json!(p.mira.as_str())), ("recipient_name", json!("Mira"))] {
        let mut doc = kept.clone();
        doc[field] = value;
        let other: Preview = serde_json::from_value(doc).unwrap();
        assert!(!other.intact(), "{field}");
    }
    let hers = packet_for(&p, &folder, &p.mira, "Mira");
    assert!(hers.intact() && hers.digest() != packet.digest());
}
