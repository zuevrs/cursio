//! Whose words a hand-off is told where a Project has two assistants of its own (`keeper`, with `recall::pick_from` above it): those of the assistant whose Thread the work comes from, as the Thread says its
//! conversation and as the bindings of the assistants say it now, and of no other. Each one's rules bind the work that is its own and cannot be left out of a hand-off, its notes can be left out of that one
//! hand-off only, and what the other kept is never told in its place, a rule or a note. Work that is not the work of just one of them is stopped, with the reason, where one of them kept anything. The
//! assistants and the decisions are two files of a test's own: no agent is started and no account is read.

use super::fixtures::{memory_at, place as file_of, project};
use super::id::DecisionId;
use super::keeper::Decided;
use super::scope::Anchor;
use super::store::Memory;
use crate::assistants::agent::Part;
use crate::assistants::binding::Identity;
use crate::assistants::fixtures::{allowed, of_project, personal, place, seat, store_at};
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::Draft;
use crate::assistants::store::Store;
use crate::handoff::recall::{self, Ask, Kind, NONE_RECORDED, Picked};
use crate::handoff::waiting::Waiting;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;

mod specialist_packet;

/// Mira, who reviews diffs, and Nika, who writes release notes: the two assistants of the Project `/work/app`, each tied to a conversation of its own (`conv-mira` and `conv-nika`) on one account.
struct Pair {
    store: Store,
    memory: Memory,
    keeper: Decided,
    memory_file: PathBuf,
    app: ProjectId,
    mira: AssistantId,
    nika: AssistantId,
}

fn pair(tag: &str) -> Pair {
    let store = store_at(&place(&format!("recipient-{tag}")));
    let memory_file = file_of(&format!("recipient-{tag}"));
    let memory = memory_at(&memory_file);
    let mira = store.create(Draft { role: "reviews diffs".into(), ..of_project("Mira", "/work/app") }).unwrap();
    let nika = store.create(Draft { role: "writes release notes".into(), ..of_project("Nika", "/work/app") }).unwrap();
    let pair = Pair { keeper: Decided::new(memory.clone(), store.clone()), store, memory, memory_file, app: project("/work/app"), mira, nika };
    pair.tie(&pair.mira, "claude", "conv-mira");
    pair.tie(&pair.nika, "claude", "conv-nika");
    pair
}

fn ask_in(project: &ProjectId, thread: Option<&str>) -> Ask {
    Ask { project: Some(project.clone()), account: "work".into(), thread: thread.map(str::to_string) }
}

/// What `picked` carries: of what kind, and in what words.
fn carried(picked: &Picked) -> Vec<(Kind, &str)> {
    picked.rows().iter().filter(|row| row.carried).map(|row| (row.record.kind, row.record.text.as_str())).collect()
}

/// Whose words `picked` says they are: the name of the assistant and what it is for.
fn whose(picked: &Picked) -> Option<(&str, &str)> {
    picked.helper().map(|one| (one.name.as_str(), one.role.as_str()))
}

impl Pair {
    /// `who`, which talks with `agent`, has `conversation` in a binding that is in use: a Thread that says it is `who`'s.
    fn tie(&self, who: &AssistantId, agent: &str, conversation: &str) {
        let at = Identity { host: String::new(), agent: agent.into(), account: "work".into() };
        let binding = self.store.bind(who, Part::Talks, &self.app, &at).unwrap();
        self.store.attach_conversation(who, &binding, conversation).unwrap();
    }

    /// A decision of `who` in the Project that was said yes to.
    fn keep(&self, who: &AssistantId, words: &str) -> DecisionId {
        let at = Anchor::check(&self.store.read(), who, &self.app).unwrap();
        self.memory.change(|book, now| book.save(&at, words, None, now)).unwrap()
    }

    /// The decision, made a rule that must be kept, or a note again.
    fn mark(&self, who: &AssistantId, id: &DecisionId, required: bool) {
        let at = Anchor::check(&self.store.read(), who, &self.app).unwrap();
        let seen = self.memory.read().get(id).unwrap().revision;
        self.memory.change(|book, now| book.require(&at, id, seen, required, now)).unwrap();
    }

    /// A rule that `who` must keep.
    fn rule(&self, who: &AssistantId, words: &str) -> DecisionId {
        let id = self.keep(who, words);
        self.mark(who, &id, true);
        id
    }

    /// `who` is put away.
    fn away(&self, who: &AssistantId) {
        let seen = self.store.read().get(who).unwrap().revision;
        self.store.archive(who, seen).unwrap();
    }

    /// What a hand-off from the Thread with this conversation is shown and sent now with nothing left out (none: a Thread that has not said which conversation it is).
    fn from(&self, thread: Option<&str>) -> Picked {
        self.picked(thread, &BTreeSet::new())
    }

    fn picked(&self, thread: Option<&str>, left: &BTreeSet<String>) -> Picked {
        recall::pick_from(&self.keeper, &ask_in(&self.app, thread), left)
    }
}

#[test]
fn each_of_two_assistants_is_told_its_own_rule_and_note_and_nothing_of_the_other() {
    let p = pair("own");
    p.rule(&p.mira, "Never publish from this Project");
    p.keep(&p.mira, "Mira's note on the diffs");
    p.rule(&p.nika, "Never touch the installer");
    p.keep(&p.nika, "Nika's note on the release");

    let mira = p.from(Some("conv-mira"));
    assert_eq!(carried(&mira), [(Kind::Constraint, "Never publish from this Project"), (Kind::Memory, "Mira's note on the diffs")]);
    assert_eq!(whose(&mira), Some(("Mira", "reviews diffs")), "the card says whose they are");
    let nika = p.from(Some("conv-nika"));
    assert_eq!(carried(&nika), [(Kind::Constraint, "Never touch the installer"), (Kind::Memory, "Nika's note on the release")]);
    assert_eq!(whose(&nika), Some(("Nika", "writes release notes")));
    assert!(mira.unread().is_none() && nika.unread().is_none());
    assert_ne!(mira.key(), nika.key(), "a card made for one of them is not the card of the other");
    let brief = mira.section().expect("her words go along");
    assert!(!brief.contains("installer") && !brief.contains("Nika"), "nothing of Nika's is in what Mira's work is told: {brief}");
}

#[test]
fn a_rule_of_the_assistant_the_work_is_for_stays_whatever_is_left_out_and_a_note_is_left_out_of_one_hand_off_only() {
    let p = pair("left");
    let rule = p.rule(&p.mira, "Never publish from this Project");
    let note = p.keep(&p.mira, "Mira's note on the diffs");
    let theirs = p.rule(&p.nika, "Never touch the installer");

    // The person left out every name that could be on a card, the other assistant's rule among them.
    let left: BTreeSet<String> = [&rule, &note, &theirs].iter().map(|id| id.as_str().to_string()).collect();
    let picked = p.picked(Some("conv-mira"), &left);
    assert_eq!(carried(&picked), [(Kind::Constraint, "Never publish from this Project")], "the rule cannot be left out, and the note can");
    assert_eq!(picked.rows().len(), 2, "the note is still on the card, to be put back, and the other assistant's rule is not");
    let section = picked.section().expect("the rule goes along");
    assert!(section.contains("Never publish") && !section.contains("Mira's note") && !section.contains("installer"), "{section}");
    assert_eq!(carried(&p.from(Some("conv-mira"))).len(), 2, "and it was left out of that one hand-off: the next one has it again");
}

#[test]
fn work_that_is_the_work_of_none_of_two_assistants_is_stopped_where_something_is_kept_and_goes_on_where_nothing_is() {
    let p = pair("unsure");
    let ola = p.store.create(Draft { allowed: vec![allowed("/work/app")], ..personal("Ola") }).unwrap();
    p.tie(&ola, "claude", "conv-ola");
    let unsure = [None, Some("conv-elsewhere"), Some("conv-ola")];

    // Nothing was written down: a hand-off from any of these Threads is what it always was, and does not say that it is anybody's.
    for thread in unsure {
        let picked = p.from(thread);
        assert!(picked.unread().is_none() && picked.rows().is_empty() && picked.helper().is_none(), "{thread:?}");
    }

    // Something was, by Nika and by the person's own assistant, which is only allowed in the Project: whose the work is cannot be told, so no rule or note of either is told and the hand-off is stopped,
    // with the reason and the ways out. A Thread that is not one of the Project's assistants is not the personal assistant's either.
    p.keep(&p.nika, "Nika's note on the release");
    p.keep(&ola, "Ola's private note");
    for thread in unsure {
        let picked = p.from(thread);
        let unread = picked.unread().unwrap_or_else(|| panic!("{thread:?} is the work of none of the two, and one kept something"));
        assert!(unread.why.contains("2 assistants") && unread.why.contains("not known which of them") && unread.why.contains("put the others away"), "{}", unread.why);
        assert!(picked.rows().is_empty() && picked.section().is_none() && picked.helper().is_none(), "no words of theirs are told in its place: {thread:?}");
        assert!(picked.key().starts_with("unread:"), "{}", picked.key());
    }

    // The ways out that it names: the Thread of the assistant itself, or the other one put away.
    assert_eq!(carried(&p.from(Some("conv-nika"))), [(Kind::Memory, "Nika's note on the release")]);
    p.away(&p.mira);
    let picked = p.from(None);
    assert_eq!(carried(&picked), [(Kind::Memory, "Nika's note on the release")], "one assistant of its own is the Project's whole memory again, as it was");
    assert!(picked.unread().is_none() && picked.helper().is_none());
}

#[test]
fn a_conversation_that_two_assistants_claim_is_the_work_of_neither_and_a_third_assistant_does_not_blur_the_others() {
    let p = pair("claim");
    // Odin talks with another agent, and that agent may call one of its conversations what Claude calls one of Mira's: the store gives a conversation to one binding of an agent only.
    let odin = p.store.create(Draft { talks: seat("codex"), ..of_project("Odin", "/work/app") }).unwrap();
    p.tie(&odin, "codex", "conv-mira");
    p.rule(&p.mira, "Never publish from this Project");
    p.keep(&odin, "Odin's note on the build");

    let claimed = p.from(Some("conv-mira"));
    assert!(claimed.unread().is_some(), "two of the three have this conversation, so whose it is cannot be told");
    assert!(claimed.rows().is_empty() && claimed.helper().is_none(), "and nobody's words are told for it");

    // A conversation that has one owner is that one's, however many assistants the Project has.
    let nika = p.from(Some("conv-nika"));
    assert!(nika.unread().is_none() && nika.rows().is_empty(), "Nika wrote nothing down, and the rule of Mira and the note of Odin are not hers");
    assert_eq!(whose(&nika), Some(("Nika", "writes release notes")), "and the card says that there is nothing written down for her");
}

#[test]
fn what_changes_for_one_assistant_moves_its_own_card_only_and_a_card_made_for_one_that_was_put_away_is_stopped() {
    let p = pair("moves");
    let odin = p.store.create(of_project("Odin", "/work/app")).unwrap();
    p.tie(&odin, "claude", "conv-odin");
    let rule = p.rule(&p.mira, "Never publish from this Project");
    p.rule(&p.nika, "Never touch the installer");
    let (looked_at_mira, looked_at_nika) = (p.from(Some("conv-mira")).key(), p.from(Some("conv-nika")).key());

    // Mira's rule is made a note again after the look: her card is another card, and Nika's is the one it was.
    p.mark(&p.mira, &rule, false);
    assert_ne!(p.from(Some("conv-mira")).key(), looked_at_mira, "what was looked at is not what is told now");
    assert_eq!(p.from(Some("conv-nika")).key(), looked_at_nika, "a change in what one assistant kept is no change for the other");

    // Mira is put away after the look: the Project has two assistants of its own left and her Thread is the work of neither, so it is stopped and is not told theirs in her place.
    p.away(&p.mira);
    let stopped = p.from(Some("conv-mira"));
    assert!(stopped.unread().is_some() && stopped.rows().is_empty() && stopped.helper().is_none(), "{:?}", stopped.unread());
    assert_eq!(p.from(Some("conv-nika")).key(), looked_at_nika, "and Nika's card is still the one it was");
}

#[test]
fn decisions_that_cannot_be_read_stop_a_hand_off_of_either_assistant_and_of_a_thread_that_is_neither() {
    let p = pair("locked");
    p.rule(&p.mira, "Never publish from this Project");
    assert!(p.from(Some("conv-mira")).unread().is_none() && p.from(Some("conv-nika")).unread().is_none(), "each of the two is told what is written down for it while the file can be read");

    // A newer Cursio wrote the file of the decisions: what is in it cannot be read here, so whose it is cannot matter, and a rule that cannot be told holds nowhere.
    let mut doc: Value = serde_json::from_slice(&std::fs::read(&p.memory_file).unwrap()).unwrap();
    doc["version"] = json!(99);
    std::fs::write(&p.memory_file, serde_json::to_vec(&doc).unwrap()).unwrap();
    for thread in [Some("conv-mira"), Some("conv-nika"), None] {
        let picked = p.from(thread);
        let unread = picked.unread().unwrap_or_else(|| panic!("a file that cannot be read is not an empty one: {thread:?}"));
        assert!(unread.why.contains("newer Cursio"), "{}", unread.why);
        assert!(picked.rows().is_empty() && picked.helper().is_none(), "{thread:?}");
    }
}

#[test]
fn a_hand_off_that_waits_is_made_again_from_the_words_of_the_assistant_it_was_made_for_and_of_no_other() {
    let p = pair("waits");
    p.rule(&p.mira, "Never publish from this Project");
    let note = p.keep(&p.mira, "Mira's note on the diffs");
    let ask = ask_in(&p.app, Some("conv-mira"));
    let told = recall::pick_from(&p.keeper, &ask, &BTreeSet::new());
    let words = told.section().unwrap_or_else(|| NONE_RECORDED.to_string());
    let text = format!("# Handoff brief\n\n## Goal\n\nFix the build\n\n## Decisions\n\n{words}\n## Files\n\n- src/build.rs\n");
    let file = crate::testkit::scratch::fresh("waiting-recipient").join("brief.md");
    std::fs::write(&file, &text).unwrap();
    let mut waiting = Waiting::new(ask, BTreeSet::new(), told);
    waiting.holds(&file, &text);
    let brief = || std::fs::read_to_string(&file).unwrap();

    // The other assistant writes a rule down after the go: it was not shown at the go and it is not hers, so the file is what it was.
    p.rule(&p.nika, "Never touch the installer");
    assert_eq!(waiting.mend(&p.keeper), 0);
    assert_eq!(brief(), text, "what Nika kept is in no line of it");

    // Hers is corrected: the correction is what the agent reads, and still nothing of Nika's.
    let at = Anchor::check(&p.store.read(), &p.mira, &p.app).unwrap();
    let seen = p.memory.read().get(&note).unwrap().revision;
    p.memory.change(|book, now| book.edit(&at, &note, seen, "Mira's note on the diffs and the tests", now)).unwrap();
    assert_eq!(waiting.mend(&p.keeper), 1);
    let now = brief();
    assert!(now.contains("- Mira's note on the diffs and the tests\n") && now.contains("- Never publish from this Project\n") && !now.contains("installer"), "{now}");
}

#[test]
fn a_bound_thread_keeps_its_attribution_through_archive_restore_and_narrowing() {
    let p = pair("recipient-recovery");
    let note = p.keep(&p.mira, "Preserve the index");
    p.rule(&p.nika, "Check the checksum");
    let excluded = p.keep(&p.mira, "Keep a local copy");
    let left = BTreeSet::from([excluded.as_str().to_string()]);
    let first = p.picked(Some("conv-mira"), &left);
    assert_eq!(carried(&first), [(Kind::Memory, "Preserve the index")]);
    let file = crate::testkit::scratch::fresh("recipient-narrow").join("brief.md");
    let text = format!("## Decisions\n\n{}", first.section().unwrap());
    crate::atomic_file::write(&file, text.as_bytes(), crate::atomic_file::PRIVATE).unwrap();
    let mut waiting = Waiting::new(ask_in(&p.app, Some("conv-mira")), left.clone(), first.clone());
    waiting.holds(&file, &text);
    p.away(&p.nika);
    assert_eq!(p.picked(Some("conv-mira"), &left).key(), first.key());
    let blocked = p.from(Some("conv-nika"));
    assert!(blocked.unread().is_some() && blocked.section().is_none());
    let seen = p.store.read().get(&p.nika).unwrap().revision;
    p.store.restore(&p.nika, seen, None).unwrap();
    assert_eq!(carried(&p.from(Some("conv-nika"))), [(Kind::Constraint, "Check the checksum")]);
    let at = Anchor::check(&p.store.read(), &p.mira, &p.app).unwrap();
    let seen = p.memory.read().get(&note).unwrap().revision;
    let reach = super::record::Reach::Agent { agent: "claude".into() };
    p.memory.change(|book, now| book.narrow(&at, &note, seen, reach, now)).unwrap();
    let retry = p.picked(Some("conv-mira"), &left);
    assert_eq!(waiting.mend(&p.keeper), 1);
    assert_eq!(waiting.mend(&p.keeper), 0);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), format!("## Decisions\n\n{NONE_RECORDED}"));
    assert!(retry.unread().is_none() && retry.section().is_none());
    assert_ne!(retry.key(), first.key());
    assert_eq!(whose(&retry), whose(&first));
}

#[test]
fn sibling_threads_lose_access_when_their_folder_is_replaced_and_recover_together() {
    use crate::assistants::boundary::grant;
    use crate::assistants::opening::{remember, save_session};
    use crate::assistants::record::Scope;

    let root = crate::testkit::scratch::fresh("recipient-root");
    let folder = root.join("source");
    let moved = root.join("moved");
    std::fs::create_dir(&folder).unwrap();
    let access = grant("", &folder, 1).unwrap();
    let app = access.project.clone();
    let store = store_at(&place("recipient-siblings"));
    let owner = store.create(Draft {
        scope: Scope::Project { project: app.clone() },
        allowed: vec![access],
        ..personal("Integrator")
    }).unwrap();
    let at = store.clear(&owner, "", &folder).unwrap();
    let who = Identity { agent: "claude".into(), ..Identity::default() };
    let main = remember(&store, &owner, &at, &who, "primary-check").unwrap();
    save_session(&store, &owner, &at, &who, "secondary-check", Some(&main)).unwrap();
    let memory = memory_at(&file_of("recipient-siblings"));
    let anchor = Anchor::check(&store.read(), &owner, &app).unwrap();
    memory.change(|book, now| book.save(&anchor, "Retain the manifest", None, now)).unwrap();
    let keeper = Decided::new(memory, store);
    let read = |thread| recall::pick_from(&keeper, &ask_in(&app, Some(thread)), &BTreeSet::new());
    let first = read("primary-check");
    assert_eq!(whose(&first).unwrap().0, "Integrator");
    assert_eq!(carried(&first), [(Kind::Memory, "Retain the manifest")]);
    assert_eq!(read("secondary-check").key(), first.key());
    std::fs::rename(&folder, &moved).unwrap();
    std::fs::create_dir(&folder).unwrap();
    for thread in ["primary-check", "secondary-check"] {
        assert!(read(thread).section().is_none());
    }
    std::fs::remove_dir(&folder).unwrap();
    std::fs::rename(&moved, &folder).unwrap();
    for thread in ["secondary-check", "primary-check"] {
        assert_eq!(read(thread).key(), first.key());
    }
}
