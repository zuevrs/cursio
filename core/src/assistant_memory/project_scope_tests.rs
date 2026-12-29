//! Whose words go into a request: the Project helper's own, in its own Project, for the work it was set up for, and nothing that was withdrawn, changed or switched to another helper, Project or
//! account between the moment the words were chosen and the moment they were sent. A helper of the person's own that goes by the same name is another helper, and nothing but the words of a decision
//! ever reaches the request.
//!
//! Two readers of the decisions exist: the hand-off (`keeper`, which `handoff::recall::pick` chooses from and the card shows) and the words for the first message of a conversation with a helper
//! (`context`, asked by the window for the Thread that says it: `workspace::assistant_told`). No request that a helper starts by itself carries a decision, so what is pinned here for `context` is its
//! choice of words and its refusals; that a Thread is told them with its first words, once, and not after they were taken away is pinned with the window (`workspace::assistant_told_tests`).
//!
//! A hand-off is made at the go and read by the agent later (a quiet switch says its pointer with the person's next message): `handoff::waiting` holds what it carried against what is written down
//! until then, and the tests at the end are for what the agent reads of a hand-off that was made and waits.

use super::Fault;
use super::context::{Context, Held, Use};
use super::fixtures::{memory_at, place as file_of, project, source};
use super::id::DecisionId;
use super::keeper::Decided;
use super::record::Reach;
use super::scope::{Anchor, Standing};
use super::store::Memory;
use crate::assistants::agent::Part;
use crate::assistants::binding::{Ended, Mismatch};
use crate::assistants::fixtures::{allowed, of_project, personal, place, store_at};
use crate::assistants::id::{AssistantId, BindingId, ProjectId};
use crate::assistants::record::Draft;
use crate::assistants::store::Store;
use crate::handoff::recall::{Ask, Keeper, Kind, NONE_RECORDED, Picked, Unread, add_to_delta, pick};
use crate::handoff::waiting::Waiting;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Three helpers that go by the name Mira: the Project helper of `/work/app` (Claude, on the account `work`), the person's own, which is allowed in that Project and in `/work/other/app`
/// (Claude, on the account `home`), and the Project helper of `/work/other/app` (another folder with the same name, on the account `work`).
struct Helpers {
    store: Store,
    memory: Memory,
    keeper: Decided,
    store_file: PathBuf,
    memory_file: PathBuf,
    app: ProjectId,
    other_app: ProjectId,
    project_mira: AssistantId,
    personal_mira: AssistantId,
    other_mira: AssistantId,
    project_binding: BindingId,
    personal_binding: BindingId,
}

fn helpers(tag: &str) -> Helpers {
    let store_file = place(&format!("scope-{tag}"));
    let memory_file = file_of(&format!("scope-{tag}"));
    let store = store_at(&store_file);
    let memory = memory_at(&memory_file);
    let project_mira = store.create(of_project("Mira", "/work/app")).unwrap();
    let other_mira = store.create(of_project("Mira", "/work/other/app")).unwrap();
    let personal_mira = store.create(Draft { allowed: vec![allowed("/work/app"), allowed("/work/other/app")], ..personal("Mira") }).unwrap();
    let app = project("/work/app");
    let on = |account: &str| crate::assistants::binding::Identity { host: String::new(), agent: "claude".into(), account: account.into() };
    let project_binding = store.bind(&project_mira, Part::Talks, &app, &on("work")).unwrap();
    store.attach_conversation(&project_mira, &project_binding, "conv-project").unwrap();
    let personal_binding = store.bind(&personal_mira, Part::Talks, &app, &on("home")).unwrap();
    store.attach_conversation(&personal_mira, &personal_binding, "conv-personal").unwrap();
    Helpers {
        keeper: Decided::new(memory.clone(), store.clone()),
        store,
        memory,
        store_file,
        memory_file,
        app,
        other_app: project("/work/other/app"),
        project_mira,
        personal_mira,
        other_mira,
        project_binding,
        personal_binding,
    }
}

impl Helpers {
    /// A decision of `who` in `project` that the person said yes to.
    fn keep(&self, who: &AssistantId, project: &ProjectId, words: &str) -> DecisionId {
        self.keep_from(who, project, words, None)
    }

    fn keep_from(&self, who: &AssistantId, project: &ProjectId, words: &str, from: Option<super::record::Source>) -> DecisionId {
        let at = Anchor::check(&self.store.read(), who, project).unwrap();
        self.memory.change(|book, now| book.save(&at, words, from, now)).unwrap()
    }

    fn revision(&self, id: &DecisionId) -> u64 {
        self.memory.read().get(id).unwrap().revision
    }

    /// The decision is a rule that must be kept.
    fn make_rule(&self, id: &DecisionId, required: bool) {
        let one = self.memory.read().get(id).cloned().unwrap();
        let at = Anchor::check(&self.store.read(), &one.owner, &one.project).unwrap();
        self.memory.change(|book, now| book.require(&at, id, one.revision, required, now)).unwrap();
    }

    fn remove(&self, id: &DecisionId) {
        let seen = self.revision(id);
        self.memory.change(|book, _| book.remove(id, seen).map(|_| ())).unwrap();
    }

    fn revision_of(&self, who: &AssistantId) -> u64 {
        self.store.read().get(who).unwrap().revision
    }

    /// The work that `who` does in `project` as `account`, for the conversation or task `key`.
    fn using<'a>(&'a self, who: &'a AssistantId, project: &'a ProjectId, account: &'a str, key: &'a str, binding: Option<&'a BindingId>) -> Use<'a> {
        Use { assistant: who, project, host: "", agent: "claude", account, key, binding }
    }

    /// What the Project helper's conversation would be told now, as the account it was made on.
    fn told(&self, key: &str) -> Context {
        let who = self.using(&self.project_mira, &self.app, "work", key, Some(&self.project_binding));
        self.memory.read().context(&self.store.read(), &who)
    }

    /// What a hand-off in the Project is shown and sent now, with nothing left out: its fingerprint and its words.
    fn look(&self, ask: &Ask) -> (String, Option<String>) {
        let picked = pick(self.keeper.read(ask), ask, &BTreeSet::new());
        (picked.key(), picked.section())
    }
}

fn ask_for(project: &ProjectId, account: &str) -> Ask {
    Ask { project: Some(project.clone()), account: account.to_string(), ..Ask::default() }
}

/// The first message of work that was started with `told` in front of it, as a stand-in for the request that would carry it.
fn request(told: &Context, first_message: &str) -> String {
    if told.text.is_empty() { first_message.to_string() } else { format!("{}\n\n{first_message}", told.text) }
}

#[test]
fn helpers_with_one_name_and_accounts_of_their_own_never_share_their_words() {
    let h = helpers("names");
    h.keep(&h.project_mira, &h.app, "Keep the ZIP");
    h.keep(&h.personal_mira, &h.app, "Answer in Russian");
    h.keep(&h.personal_mira, &h.other_app, "Use tabs");
    h.keep(&h.other_mira, &h.other_app, "Leave the vendor folder alone");
    let (all, book) = (h.store.read(), h.memory.read());

    // What a request is told is the words of the helper it is for, in the Project it is for, in the conversation that it has as the account that it was made on.
    let words_for = |who: &AssistantId, project: &ProjectId, account: &str, binding: &BindingId| {
        let told = book.context(&all, &h.using(who, project, account, "task-1", Some(binding)));
        assert_eq!(told.held_back, None);
        told.text
    };
    let project_words = words_for(&h.project_mira, &h.app, "work", &h.project_binding);
    assert!(project_words.contains("Keep the ZIP") && !project_words.contains("Russian") && !project_words.contains("vendor") && !project_words.contains("tabs"), "{project_words}");
    let personal_words = words_for(&h.personal_mira, &h.app, "home", &h.personal_binding);
    assert!(personal_words.contains("Answer in Russian") && !personal_words.contains("ZIP") && !personal_words.contains("tabs"), "{personal_words}");

    // The conversation of one is not the other's, and neither is the account.
    let held = |who: Use<'_>| book.context(&all, &who).held_back;
    assert_eq!(held(h.using(&h.project_mira, &h.app, "work", "k", Some(&h.personal_binding))), Some(Held::NoBinding));
    assert_eq!(held(h.using(&h.personal_mira, &h.app, "home", "k", Some(&h.project_binding))), Some(Held::NoBinding));
    assert_eq!(held(h.using(&h.project_mira, &h.app, "home", "k", Some(&h.project_binding))), Some(Held::Binding(Mismatch::Account)));
    assert_eq!(held(h.using(&h.personal_mira, &h.app, "work", "k", Some(&h.personal_binding))), Some(Held::Binding(Mismatch::Account)));
    // A Project helper has nothing in another Project, and the folder with the same name is another Project. The personal helper's conversation is of the Project it was made in.
    assert_eq!(held(h.using(&h.project_mira, &h.other_app, "work", "k", None)), Some(Held::Assistant(Standing::ProjectTakenBack)));
    assert_eq!(held(h.using(&h.other_mira, &h.app, "work", "k", None)), Some(Held::Assistant(Standing::ProjectTakenBack)));
    assert_eq!(held(h.using(&h.personal_mira, &h.other_app, "home", "k", Some(&h.personal_binding))), Some(Held::Binding(Mismatch::Project)));

    // A hand-off asks for the Project's own helper and for no other, whichever account the next agent starts with: the personal helper's words are not told to a Project that it is only allowed in.
    for account in ["work", "home", ""] {
        let told = h.keeper.read(&ask_for(&h.app, account)).unwrap();
        assert_eq!(told.iter().map(|record| record.text.as_str()).collect::<Vec<_>>(), ["Keep the ZIP"], "account {account:?}");
    }
    let told = h.keeper.read(&ask_for(&h.other_app, "work")).unwrap();
    assert_eq!(told.iter().map(|record| record.text.as_str()).collect::<Vec<_>>(), ["Leave the vendor folder alone"]);
    let same_place_elsewhere = Ask { project: Some(ProjectId::of("studio", std::path::Path::new("/work/app"))), account: "work".into(), ..Ask::default() };
    assert_eq!(h.keeper.read(&same_place_elsewhere), Ok(Vec::new()), "the same folder on another Computer is another Project");

    // MENDED to the new fact: a hand-off that does not say which helper it is for, in a Project that has two of its own, is still told the words of neither (one helper's words are never told in another's
    // place), and where one of them kept something it is now stopped with the reason and does not go on with an empty list, for that would leave a written rule untold. One that says (`recipient_tests`) is told its own.
    h.store.create(of_project("Rex", "/work/app")).unwrap();
    let unread = h.keeper.read(&ask_for(&h.app, "work")).expect_err("it is not known which helper the work is for, and one kept something");
    assert!(unread.why.contains("not known which of them"), "{}", unread.why);
    assert_eq!(h.told("task-9").items.len(), 1, "while the helper that is asked for by name still has its own");
}

#[test]
fn the_next_request_is_made_of_the_accepted_words_that_fit_the_work_and_leaves_out_what_was_excluded() {
    let h = helpers("request");
    let at = Anchor::check(&h.store.read(), &h.project_mira, &h.app).unwrap();
    let rule = h.keep(&h.project_mira, &h.app, "Never publish from this Project");
    h.make_rule(&rule, true);
    h.keep(&h.project_mira, &h.app, "Keep the ZIP");
    let claude_only = h.keep(&h.project_mira, &h.app, "Answer in Russian");
    let codex_only = h.keep(&h.project_mira, &h.app, "Use tabs");
    let withdrawn = h.keep(&h.project_mira, &h.app, "Run the nightly build");
    h.memory.change(|book, now| book.put_forward(&at, "Delete the old branches", None, now)).unwrap();
    h.keep(&h.personal_mira, &h.app, "Spend the budget freely");
    h.memory.change(|book, now| book.narrow(&at, &claude_only, 1, Reach::Agent { agent: "claude".into() }, now)).unwrap();
    h.memory.change(|book, now| book.narrow(&at, &codex_only, 1, Reach::Agent { agent: "codex".into() }, now)).unwrap();
    h.remove(&withdrawn);

    let told = h.told("task-1");
    let sent = request(&told, "Fix the build.");
    for words in ["Never publish from this Project", "Keep the ZIP", "Answer in Russian", "Fix the build."] {
        assert!(sent.contains(words), "{words}: {sent}");
    }
    for words in ["Delete the old branches", "Use tabs", "nightly", "budget"] {
        assert!(!sent.contains(words), "{words} is excluded: a proposal waits for a yes, a decision for another agent is not for this one, one that was taken back is gone, and another helper's is its own: {sent}");
    }
    assert!(sent.ends_with("Fix the build."), "the first message stays what it was, with the words in front of it");
    assert_eq!((told.items.len(), told.already, told.left_out), (3, 0, 0));

    // The same words go to the next request of the same work only until they are marked as given, and then only what changed since.
    h.memory.given(&h.using(&h.project_mira, &h.app, "work", h.project_binding.as_str(), Some(&h.project_binding)), &told).unwrap();
    let next = h.told("task-1");
    assert_eq!((next.text.as_str(), next.already), ("", 3));
    assert_eq!(request(&next, "Fix the build."), "Fix the build.", "nothing is put in front of a message that has nothing new to add");
}

#[test]
fn a_hand_off_is_built_from_the_chosen_words_and_a_rule_cannot_be_left_out() {
    let h = helpers("left");
    let rule = h.keep(&h.project_mira, &h.app, "Never publish from this Project");
    h.make_rule(&rule, true);
    let tabs = h.keep(&h.project_mira, &h.app, "Use tabs");
    let zip = h.keep(&h.project_mira, &h.app, "Keep the ZIP");
    h.keep(&h.personal_mira, &h.app, "Answer in Russian");
    let strangers = h.keep(&h.other_mira, &h.other_app, "Leave the vendor folder alone");
    let ask = ask_for(&h.app, "work");
    let chosen = |left: &[&DecisionId]| -> Picked {
        let left: BTreeSet<String> = left.iter().map(|id| id.as_str().to_string()).collect();
        pick(h.keeper.read(&ask), &ask, &left)
    };

    let everything = chosen(&[]);
    let section = everything.section().unwrap();
    for words in ["Never publish from this Project", "Use tabs", "Keep the ZIP"] {
        assert!(section.contains(words), "{words}: {section}");
    }
    assert!(!section.contains("Russian") && !section.contains("vendor"), "another helper's words, and another Project's, are not in it: {section}");
    assert!(section.starts_with("Rules that must be kept:\n\n- Never publish from this Project\n"), "{section}");

    let without_tabs = chosen(&[&tabs]);
    let section = without_tabs.section().unwrap();
    assert!(section.contains("Keep the ZIP") && section.contains("Never publish") && !section.contains("Use tabs"), "{section}");
    assert_ne!(without_tabs.key(), everything.key(), "what the person looked at is held against what was left out");

    let rule_named = chosen(&[&rule]);
    assert_eq!((rule_named.section(), rule_named.key()), (everything.section(), everything.key()), "a rule is not among what can be left out, whatever was pressed");

    let only_the_rule = chosen(&[&tabs, &zip]).section().unwrap();
    assert_eq!(only_the_rule, "Rules that must be kept:\n\n- Never publish from this Project\n");

    let stranger = chosen(&[&strangers]);
    assert_eq!((stranger.section(), stranger.key()), (everything.section(), everything.key()), "leaving out what is not for this Project leaves out nothing here");
    assert_eq!(chosen(&[]).section(), everything.section(), "what was left out of one hand-off is told again to the next");
}

#[test]
fn a_hand_off_that_was_looked_at_is_not_what_is_sent_once_what_it_was_made_from_has_changed() {
    /// Where a decision stands in what a hand-off carries after a change: told as a rule, told as a note, or not told.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Goes {
        AsRule,
        AsNote,
        No,
    }
    use Goes::{AsNote, AsRule, No};
    type Change = fn(&Helpers, &DecisionId, &DecisionId);
    let changes: [(&str, Change, Goes, Goes); 6] = [
        ("the rule was taken back", |h, rule, _| h.remove(rule), No, AsNote),
        ("the rule is a note again", |h, rule, _| h.make_rule(rule, false), AsNote, AsNote),
        (
            "the note was corrected",
            |h, _, note| {
                let seen = h.revision(note);
                let at = Anchor::check(&h.store.read(), &h.project_mira, &h.app).unwrap();
                h.memory.change(|book, now| book.edit(&at, note, seen, "Keep the ZIP and the checksum", now)).unwrap();
            },
            AsRule,
            AsNote,
        ),
        (
            "the note was narrowed to one agent",
            |h, _, note| {
                let seen = h.revision(note);
                let at = Anchor::check(&h.store.read(), &h.project_mira, &h.app).unwrap();
                h.memory.change(|book, now| book.narrow(&at, note, seen, Reach::Agent { agent: "codex".into() }, now)).unwrap();
            },
            AsRule,
            No,
        ),
        ("the helper was put away", |h, _, _| h.store.archive(&h.project_mira, h.revision_of(&h.project_mira)).unwrap(), No, No),
        (
            "the helper was let go of",
            |h, _, _| {
                h.store.archive(&h.project_mira, h.revision_of(&h.project_mira)).unwrap();
                h.store.let_go(&h.project_mira, h.revision_of(&h.project_mira)).unwrap();
            },
            No,
            No,
        ),
    ];
    let standing = |words: &Option<String>, text: &str| {
        let words = words.as_deref().unwrap_or("");
        let (rules, notes) = words.split_once("Decisions that were written down").unwrap_or((words, ""));
        if rules.contains(text) {
            AsRule
        } else if notes.contains(text) {
            AsNote
        } else {
            No
        }
    };
    for (number, (label, change, rule_after, note_after)) in changes.into_iter().enumerate() {
        let h = helpers(&format!("paused-{number}"));
        let rule = h.keep(&h.project_mira, &h.app, "Never publish from this Project");
        h.make_rule(&rule, true);
        let note = h.keep(&h.project_mira, &h.app, "Keep the ZIP");
        let ask = ask_for(&h.app, "work");
        let (before_key, before_words) = h.look(&ask);
        assert_eq!((standing(&before_words, "Never publish"), standing(&before_words, "Keep the ZIP")), (AsRule, AsNote), "{label}");

        change(&h, &rule, &note);
        let (after_key, after_words) = h.look(&ask);
        assert_ne!(before_key, after_key, "{label}: the card that was looked at is not what would be sent now, and the switch is not made with it");
        assert_eq!((standing(&after_words, "Never publish"), standing(&after_words, "Keep the ZIP")), (rule_after, note_after), "{label}: {after_words:?}");
    }

    // The Project that the work is in decides which decisions go, and another Project is another card. The account that the next agent starts with is asked, and the window holds a card against
    // it (the switch that was looked at for one account is not made on another), but it is not what the Project decided.
    let h = helpers("switch");
    let rule = h.keep(&h.project_mira, &h.app, "Never publish from this Project");
    h.make_rule(&rule, true);
    h.keep(&h.other_mira, &h.other_app, "Leave the vendor folder alone");
    assert_eq!(h.look(&ask_for(&h.app, "work")), h.look(&ask_for(&h.app, "home")), "another account is not another Project");
    let there = h.look(&ask_for(&h.other_app, "work"));
    assert_ne!(there.0, h.look(&ask_for(&h.app, "work")).0, "another Project is another card");
    assert!(there.1.as_deref().is_some_and(|words| words.contains("vendor") && !words.contains("publish")));
    assert_eq!(h.look(&Ask { project: None, account: "work".into(), ..Ask::default() }), (String::new(), None), "a Project that is not known is never guessed");
}

#[test]
fn a_rule_withdrawn_while_a_job_waits_is_not_what_it_is_told_and_no_later_work_inherits_it() {
    let h = helpers("withdrawn");
    let rule = h.keep(&h.project_mira, &h.app, "Never publish from this Project");
    h.make_rule(&rule, true);
    let note = h.keep(&h.project_mira, &h.app, "Keep the ZIP");
    let who = h.using(&h.project_mira, &h.app, "work", h.project_binding.as_str(), Some(&h.project_binding));

    // The words of the job were chosen, and the job waits.
    let held = h.memory.read().context(&h.store.read(), &who);
    assert!(held.text.contains("Never publish") && held.text.contains("Keep the ZIP"), "{}", held.text);

    h.remove(&rule);

    // What would be told now is not what was chosen, so the start asks again and is not made with the old words.
    let fresh = h.memory.read().context(&h.store.read(), &who);
    assert_ne!(fresh, held);
    assert!(!fresh.text.contains("Never publish") && fresh.text.contains("Keep the ZIP"), "{}", fresh.text);
    // Had the job begun with the old words all the same, nothing is marked of the rule that is gone, so that no later work and no later mark of its own refers to it.
    h.memory.given(&who, &held).unwrap();
    let book = h.memory.read();
    assert_eq!((book.given_count(&rule), book.given_count(&note)), (0, 1), "what is gone is not marked as given; what is kept and was told is");
    assert!(book.get(&rule).is_none());
    for key in ["task-2", "bind-later"] {
        let later = h.told(key);
        assert!(!later.text.contains("Never publish"), "{key}: {}", later.text);
    }
    assert!(h.keeper.read(&ask_for(&h.app, "work")).unwrap().iter().all(|record| !record.text.contains("Never publish")), "nor a hand-off");

    // A correction made while the job waits is another revision: the job is told the new words the next time, and the words that were are never told again.
    let seen = h.revision(&note);
    let at = Anchor::check(&h.store.read(), &h.project_mira, &h.app).unwrap();
    h.memory.change(|book, now| book.edit(&at, &note, seen, "Keep the ZIP and the checksum", now)).unwrap();
    let corrected = h.told("task-1");
    assert!(corrected.text.contains("checksum"), "{}", corrected.text);
    h.memory.change(|book, now| book.edit(&at, &note, seen + 1, "Keep the tarball", now)).unwrap();
    for key in ["task-1", "task-3"] {
        let told = h.told(key);
        assert!(told.text.contains("tarball") && !told.text.contains("ZIP") && !told.text.contains("checksum"), "{key}: the words that were taken back are not told: {}", told.text);
    }
}

#[test]
fn a_helper_that_loses_its_account_or_project_before_the_start_is_held_and_a_start_that_is_cancelled_marks_nothing() {
    let h = helpers("switched");
    let russian = h.keep(&h.personal_mira, &h.app, "Answer in Russian");
    let who = h.using(&h.personal_mira, &h.app, "home", "task-1", Some(&h.personal_binding));
    let chosen = h.memory.read().context(&h.store.read(), &who);
    assert_eq!((chosen.items.len(), chosen.held_back), (1, None));

    // The start is cancelled: nothing was marked, and choosing again gives the very same words.
    assert_eq!(h.memory.read().context(&h.store.read(), &who), chosen);
    assert_eq!(h.memory.read().given_count(&russian), 0);

    // The person signs in as another account between the choice and the start: the conversation is not used on it, and what was chosen is refused to what begins.
    let on_work = Use { account: "work", ..who };
    assert_eq!(h.memory.read().context(&h.store.read(), &on_work).held_back, Some(Held::Binding(Mismatch::Account)));
    assert!(matches!(h.memory.given(&on_work, &chosen), Err(Fault::Scope(_))));

    // The Project is taken back from the helper before the start: nothing is told to work in it, nothing is marked, and nothing is removed: the decision waits for the Project to be allowed again.
    h.store.revoke_project(&h.personal_mira, h.revision_of(&h.personal_mira), &h.app).unwrap();
    let after = h.memory.read().context(&h.store.read(), &who);
    assert_eq!((after.text.as_str(), after.held_back), ("", Some(Held::Assistant(Standing::ProjectTakenBack))));
    assert_ne!(after, chosen, "the start asks again, and what it asks is what is sent");
    assert_eq!(h.memory.read().given_count(&russian), 0);
    assert_eq!(h.memory.read().get(&russian).map(|one| one.text.as_str()), Some("Answer in Russian"));
}

#[test]
fn words_are_marked_as_given_only_to_the_work_that_they_were_chosen_for() {
    let h = helpers("marks");
    let zip = h.keep(&h.project_mira, &h.app, "Keep the ZIP");
    let who = h.using(&h.project_mira, &h.app, "work", h.project_binding.as_str(), Some(&h.project_binding));
    let told = h.memory.read().context(&h.store.read(), &who);
    assert_eq!(told.items.len(), 1);

    // The account, the Project, the helper, the agent, the Computer or the conversation was switched between the choice and the start: the words are not marked for what is begun.
    let switched = [
        ("another account", Use { account: "home", ..who }),
        ("another Project", Use { project: &h.other_app, ..who }),
        ("another helper", Use { assistant: &h.personal_mira, ..who }),
        ("another agent", Use { agent: "codex", ..who }),
        ("another Computer", Use { host: "studio", ..who }),
        ("another conversation", Use { binding: Some(&h.personal_binding), ..who }),
        ("a new conversation", Use { binding: None, ..who }),
    ];
    for (label, other) in switched {
        let refused = h.memory.given(&other, &told);
        assert!(matches!(refused, Err(Fault::Scope(_))), "{label}: {refused:?}");
        assert_eq!(h.memory.read().given_count(&zip), 0, "{label}: nothing was marked");
    }
    assert_eq!(h.told("task-1").items.len(), 1, "so that what was not told is told at the next start");

    // A task key can no longer consume a receipt for a bound conversation.
    assert!(matches!(h.memory.given(&Use { key: "task-2", ..who }, &told), Err(Fault::Scope(_))));
    assert_eq!(h.memory.read().given_count(&zip), 0);
    h.memory.given(&who, &told).unwrap();
    assert_eq!(h.memory.read().given_count(&zip), 1);
    h.memory.given(&Use { account: "home", ..who }, &Context::default()).unwrap();
    assert_eq!(h.memory.read().given_count(&zip), 1);
}

#[test]
fn a_new_account_is_a_new_conversation_and_is_told_afresh_while_the_old_one_is_not_told_twice() {
    let h = helpers("account");
    let zip = h.keep(&h.project_mira, &h.app, "Keep the ZIP");
    let old = h.project_binding.clone();
    let on_work = h.using(&h.project_mira, &h.app, "work", old.as_str(), Some(&old));
    let first = h.memory.read().context(&h.store.read(), &on_work);
    h.memory.given(&on_work, &first).unwrap();
    let resumed = h.memory.read().context(&h.store.read(), &on_work);
    assert_eq!((resumed.items.len(), resumed.already), (0, 1), "a conversation that is gone back to is not told the same words again");

    // The person signs in as another account: the helper is bound again, and nothing of the old binding comes along.
    let home = crate::assistants::binding::Identity { host: String::new(), agent: "claude".into(), account: "home".into() };
    let new = h.store.bind(&h.project_mira, Part::Talks, &h.app, &home).unwrap();
    assert_ne!(new, old);
    let on_home = h.using(&h.project_mira, &h.app, "home", new.as_str(), Some(&new));
    let told = h.memory.read().context(&h.store.read(), &on_home);
    assert_eq!((told.items.len(), told.already, told.held_back), (1, 0, None), "the new account's conversation starts with none of what the old one was told");
    assert_eq!(h.memory.read().given_count(&zip), 1);

    // The old conversation is not used on either account any more.
    let back_on_work = h.memory.read().context(&h.store.read(), &on_work);
    assert_eq!(back_on_work.held_back, Some(Held::Binding(Mismatch::Retired(Ended::Replaced))));
    let old_on_home = h.memory.read().context(&h.store.read(), &Use { account: "home", ..on_work });
    assert_eq!(old_on_home.held_back, Some(Held::Binding(Mismatch::Retired(Ended::Replaced))));
}

#[test]
fn only_the_words_of_a_decision_reach_a_request_and_nothing_that_came_with_them() {
    let h = helpers("hidden");
    let from = super::record::Source {
        host: String::new(),
        agent: "claude".into(),
        thread: "conv-private-77".into(),
        message: Some(4),
        task: Some("task-secret-9".into()),
        title: "Salary talks with Anna".into(),
        at: 7,
    };
    let note = h.keep_from(&h.project_mira, &h.app, "Old private wording", Some(from));
    let at = Anchor::check(&h.store.read(), &h.project_mira, &h.app).unwrap();
    h.memory.change(|book, now| book.edit(&at, &note, 1, "Keep the ZIP", now)).unwrap();
    h.memory.change(|book, now| book.put_forward(&at, "Proposed secret plan", Some(super::fixtures::source("conv-proposal")), now)).unwrap();
    h.keep(&h.other_mira, &h.other_app, "Another Project's words");
    h.keep(&h.personal_mira, &h.app, "The person's own helper's words");

    // A file that a newer build wrote may hold more in a decision than this build knows (an attachment, the text of a Thread): it is kept as it is and is never read as words.
    let mut file: Value = serde_json::from_slice(&std::fs::read(&h.memory_file).unwrap()).unwrap();
    let row = file["decisions"].as_array_mut().unwrap().iter_mut().find(|row| row["text"] == "Keep the ZIP").unwrap();
    row["attachments"] = json!([{ "name": "payroll.xlsx", "data": "ATTACHED-SECRET" }]);
    row["transcript"] = json!("UNRELATED THREAD TEXT");
    row["text_of_thread"] = json!("MORE UNRELATED THREAD TEXT");
    std::fs::write(&h.memory_file, serde_json::to_vec(&file).unwrap()).unwrap();

    let told = h.told("task-1");
    let sent = request(&told, "Fix the build.");
    let ask = ask_for(&h.app, "work");
    let picked = pick(h.keeper.read(&ask), &ask, &BTreeSet::new());
    let handed = picked.section().unwrap();
    for (what, text) in [("a request", &sent), ("a hand-off", &handed)] {
        assert!(text.contains("Keep the ZIP"), "{what}: {text}");
        for hidden in [
            "Salary talks",
            "conv-private-77",
            "task-secret-9",
            "Old private wording",
            "Proposed secret plan",
            "conv-proposal",
            "Another Project",
            "own helper",
            "ATTACHED-SECRET",
            "payroll",
            "UNRELATED",
            "claude",
        ] {
            assert!(!text.contains(hidden), "{what} carries {hidden}: {text}");
        }
    }
    assert_eq!((told.items.len(), picked.rows().len()), (1, 1));
    let record = &picked.rows()[0].record;
    assert!(record.origin.as_ref().is_some_and(|origin| origin.title == "Salary talks with Anna"), "where it came from is on the card, for the person");
    assert!(!picked.key().contains("Salary") && !picked.key().contains("conv-private"), "and not in what the card is held against: {}", picked.key());
    h.memory.change(|book, now| book.save(&at, "Run the checks first", None, now)).unwrap();
    let after: Value = serde_json::from_slice(&std::fs::read(&h.memory_file).unwrap()).unwrap();
    let row = after["decisions"].as_array().unwrap().iter().find(|row| row["text"] == "Keep the ZIP").unwrap();
    assert_eq!(row["attachments"][0]["data"], "ATTACHED-SECRET", "what this build does not know is not lost either");
}

#[test]
fn decisions_that_cannot_be_read_stop_the_hand_off_of_a_project_that_has_a_helper_and_of_no_other() {
    let h = helpers("unreadable");
    let ask = ask_for(&h.app, "work");
    assert_eq!(h.keeper.read(&ask), Ok(Vec::new()), "nothing was ever kept: nothing is told, and the hand-off is what it always was");
    let rule = h.keep(&h.project_mira, &h.app, "Never publish from this Project");
    h.make_rule(&rule, true);
    assert_eq!(h.keeper.read(&ask).unwrap().len(), 1);

    // A newer Cursio wrote the file of the decisions: what is in it cannot be read here, so it cannot be told, and a rule that cannot be told holds nowhere.
    let as_newer = |file: &std::path::Path| {
        let mut doc: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        doc["version"] = json!(99);
        std::fs::write(file, serde_json::to_vec(&doc).unwrap()).unwrap();
    };
    as_newer(&h.memory_file);
    let unread = h.keeper.read(&ask).expect_err("a file that cannot be read is not an empty one");
    assert!(unread.why.contains("newer Cursio"), "{}", unread.why);
    let picked = pick(h.keeper.read(&ask), &ask, &BTreeSet::new());
    assert_eq!((picked.section(), picked.unread().is_some()), (None, true));
    assert!(picked.key().starts_with("unread:"), "{}", picked.key());
    assert!(h.keeper.read(&ask_for(&h.other_app, "work")).is_err(), "it is not known that another Project's helper kept none");
    assert!(std::fs::read_to_string(&h.memory_file).unwrap().contains("99"), "and the file is left as it is");

    // A Project that has no helper of its own has no words in it to lose, and what cannot be read there stops nothing.
    assert_eq!(h.keeper.read(&ask_for(&project("/work/no-helper"), "work")), Ok(Vec::new()));
    h.store.archive(&h.project_mira, h.revision_of(&h.project_mira)).unwrap();
    assert_eq!(h.keeper.read(&ask), Ok(Vec::new()), "nor does it where the helper is put away: nothing of it is told while it is");
}

#[test]
fn assistants_that_cannot_be_read_stop_a_hand_off_only_where_something_is_kept_for_its_project() {
    let h = helpers("assistants-unreadable");
    h.keep(&h.other_mira, &h.other_app, "Leave the vendor folder alone");
    let mut doc: Value = serde_json::from_slice(&std::fs::read(&h.store_file).unwrap()).unwrap();
    doc["version"] = json!(99);
    std::fs::write(&h.store_file, serde_json::to_vec(&doc).unwrap()).unwrap();

    assert_eq!(h.keeper.read(&ask_for(&h.app, "work")), Ok(Vec::new()), "nothing is kept for this Project, whoever its helper is");
    let unread = h.keeper.read(&ask_for(&h.other_app, "work")).expect_err("whose the words are cannot be told from a file that cannot be read");
    assert!(unread.why.contains("assistants"), "{}", unread.why);
}

#[test]
fn a_decision_that_a_hand_off_could_not_take_whole_is_refused_when_it_is_written() {
    let h = helpers("long");
    let at = Anchor::check(&h.store.read(), &h.project_mira, &h.app).unwrap();
    // Four hundred letters on two lines are four hundred and one once the break is a space, and a hand-off takes none of that cut.
    let too_long = format!("{}\n{}", "w".repeat(200), "z".repeat(200));
    let refused = h.memory.change(|book, now| book.save(&at, &too_long, None, now));
    assert!(matches!(refused, Err(Fault::Text(_))), "{refused:?}");
    // The letters of a script that joins them are fewer as a person counts them than as a hand-off does: it counts what it carries.
    let joined = "\u{915}\u{94d}\u{937}";
    let refused = h.memory.change(|book, now| book.save(&at, &joined.repeat(150), None, now));
    assert!(matches!(&refused, Err(Fault::Text(why)) if why.contains("once they are on one line")), "{refused:?}");
    h.memory.change(|book, now| book.save(&at, &joined.repeat(100), None, now)).expect("the same words, a little shorter, are kept");
    let fits = format!("{}\n{}", "w".repeat(200), "z".repeat(199));
    let id = h.memory.change(|book, now| book.save(&at, &fits, None, now)).unwrap();
    h.make_rule(&id, true);
    let told = h.keeper.read(&ask_for(&h.app, "work")).unwrap();
    assert_eq!(told.len(), 2, "everything that was kept is what a hand-off takes: {told:?}");
    assert_eq!((told[0].kind, told[0].text.chars().count()), (Kind::Constraint, 400), "the rule whole, on the line it is told on");
    let picked = pick(Ok(told), &ask_for(&h.app, "work"), &BTreeSet::new());
    assert!(picked.unread().is_none(), "{:?}", picked.unread());
}

/// What a brief says of the decisions, written as `Brief::render` writes it, round a few lines of the rest of it: what is said of the rest is seen to be left as it was.
fn brief_of(told: &Picked) -> String {
    let words = told.section().unwrap_or_else(|| NONE_RECORDED.to_string());
    format!("# Handoff brief\n\n## Goal\n\nFix the build\n\n## Decisions\n\n{words}\n## Files\n\n- src/build.rs\n")
}

/// A hand-off made now for `app`, as the card showed it with `left` left out, and the file that holds its words.
fn waits(h: &Helpers, account: &str, left: &[&DecisionId], tag: &str) -> (Waiting, std::path::PathBuf) {
    let ask = ask_for(&h.app, account);
    let left: BTreeSet<String> = left.iter().map(|id| id.as_str().to_string()).collect();
    let told = pick(h.keeper.read(&ask), &ask, &left);
    let file = crate::testkit::scratch::fresh(&format!("waiting-{tag}")).join("brief.md");
    let text = brief_of(&told);
    std::fs::write(&file, &text).unwrap();
    let mut waiting = Waiting::new(ask, left, told);
    waiting.holds(&file, &text);
    (waiting, file)
}

fn brief_at(file: &std::path::Path) -> String {
    std::fs::read_to_string(file).unwrap()
}

/// A keeper whose files cannot be read now.
struct Locked;

impl Keeper for Locked {
    fn read(&self, _: &Ask) -> Result<Vec<crate::handoff::recall::Record>, Unread> {
        Err(Unread { why: "the decisions are held by another program".into() })
    }
}

#[test]
fn a_hand_off_that_waits_is_made_again_from_what_is_written_down_and_never_says_more_than_it_did() {
    let h = helpers("waits");
    let rule = h.keep(&h.project_mira, &h.app, "Never publish from this Project");
    h.make_rule(&rule, true);
    let zip = h.keep(&h.project_mira, &h.app, "Keep the ZIP");
    let tabs = h.keep(&h.project_mira, &h.app, "Use tabs");
    let (mut waiting, file) = waits(&h, "work", &[], "waits");
    let written = brief_at(&file);
    for words in ["- Never publish from this Project\n", "- Keep the ZIP\n", "- Use tabs\n"] {
        assert!(written.contains(words), "{words}: {written}");
    }
    assert!(waiting.carries());
    let rest = |text: &str| text.starts_with("# Handoff brief\n\n## Goal\n\nFix the build\n") && text.ends_with("## Files\n\n- src/build.rs\n");

    // Nothing was changed since: nothing is written, and the file is what it was.
    assert_eq!(waiting.mend(&h.keeper), 0);
    assert_eq!(brief_at(&file), written);

    // A note is corrected after the go: what the agent reads is the correction, and the words that were are in no line of the file.
    let at = Anchor::check(&h.store.read(), &h.project_mira, &h.app).unwrap();
    let seen = h.revision(&zip);
    h.memory.change(|book, now| book.edit(&at, &zip, seen, "Keep the ZIP and the checksum", now)).unwrap();
    assert_eq!(waiting.mend(&h.keeper), 1);
    let now = brief_at(&file);
    assert!(now.contains("- Keep the ZIP and the checksum\n") && !now.contains("- Keep the ZIP\n") && now.contains("- Use tabs\n") && now.contains("- Never publish from this Project\n"), "{now}");
    assert!(rest(&now), "the rest of the brief is as it was: {now}");
    assert_eq!(waiting.mend(&h.keeper), 0, "and a second look at what is so finds nothing to do");

    // The rule is taken back: it is not in the file, and neither is the heading that said there were rules.
    h.remove(&rule);
    assert_eq!(waiting.mend(&h.keeper), 1);
    let now = brief_at(&file);
    assert!(!now.contains("Never publish") && !now.contains("Rules that must be kept") && now.contains("- Use tabs\n") && rest(&now), "{now}");

    // A decision that was written after the go was not shown at the go, so the hand-off does not tell it.
    h.keep(&h.project_mira, &h.app, "Answer in Russian");
    assert_eq!(waiting.mend(&h.keeper), 0);
    assert!(!brief_at(&file).contains("Russian"));

    // A note that is narrowed to one agent is not for a hand-off any more.
    let (seen, at) = (h.revision(&tabs), Anchor::check(&h.store.read(), &h.project_mira, &h.app).unwrap());
    h.memory.change(|book, now| book.narrow(&at, &tabs, seen, Reach::Agent { agent: "codex".into() }, now)).unwrap();
    assert_eq!(waiting.mend(&h.keeper), 1);
    let now = brief_at(&file);
    assert!(!now.contains("Use tabs") && now.contains("- Keep the ZIP and the checksum\n") && rest(&now), "{now}");

    // The helper is put away: nothing of it is told, and the file says so in the words that a brief always says it in.
    h.store.archive(&h.project_mira, h.revision_of(&h.project_mira)).unwrap();
    assert_eq!(waiting.mend(&h.keeper), 1);
    let now = brief_at(&file);
    assert!(now.contains(&format!("## Decisions\n\n{NONE_RECORDED}")) && !now.contains("checksum") && rest(&now), "{now}");

    // It is brought back: what the hand-off carried and still holds is told again, and the rule that is gone is not.
    h.store.restore(&h.project_mira, h.revision_of(&h.project_mira), None).unwrap();
    assert_eq!(waiting.mend(&h.keeper), 1);
    let now = brief_at(&file);
    assert!(now.contains("- Keep the ZIP and the checksum\n") && !now.contains("Never publish") && !now.contains("Use tabs") && !now.contains("Russian") && rest(&now), "{now}");
}

#[test]
fn what_a_person_left_out_stays_out_and_a_hand_off_of_another_project_or_account_is_held_against_its_own() {
    let h = helpers("waits-scope");
    let rule = h.keep(&h.project_mira, &h.app, "Never publish from this Project");
    h.make_rule(&rule, true);
    let tabs = h.keep(&h.project_mira, &h.app, "Use tabs");
    let zip = h.keep(&h.project_mira, &h.app, "Keep the ZIP");
    let vendor = h.keep(&h.other_mira, &h.other_app, "Leave the vendor folder alone");
    let (mut left_out, left_file) = waits(&h, "work", &[&tabs, &rule], "left");
    let (mut on_home, home_file) = waits(&h, "home", &[], "home");
    let (mut other, other_file) = {
        let ask = ask_for(&h.other_app, "work");
        let told = pick(h.keeper.read(&ask), &ask, &BTreeSet::new());
        let file = crate::testkit::scratch::fresh("waiting-other").join("brief.md");
        let text = brief_of(&told);
        std::fs::write(&file, &text).unwrap();
        let mut waiting = Waiting::new(ask, BTreeSet::new(), told);
        waiting.holds(&file, &text);
        (waiting, file)
    };
    let before = brief_at(&left_file);
    assert!(!before.contains("Use tabs") && before.contains("- Never publish from this Project\n") && before.contains("- Keep the ZIP\n"), "a rule cannot be left out, a note can: {before}");

    // A note that was not left out is taken back: what the person left out stays out, and a rule that was pressed on stays in.
    h.remove(&zip);
    assert_eq!(left_out.mend(&h.keeper), 1);
    let now = brief_at(&left_file);
    assert!(!now.contains("Use tabs") && !now.contains("Keep the ZIP") && now.contains("- Never publish from this Project\n"), "{now}");
    // The account that the next agent starts with is no part of what the Project decided, and the other Project's hand-off is nobody's business here.
    assert_eq!(on_home.mend(&h.keeper), 1);
    assert!(brief_at(&home_file).contains("Use tabs") && !brief_at(&home_file).contains("Keep the ZIP"));
    let kept = brief_at(&other_file);
    assert_eq!(other.mend(&h.keeper), 0);
    assert_eq!((brief_at(&other_file), kept.contains("vendor")), (kept, true), "what a change in this Project did is not in the other's");
    h.remove(&vendor);
    assert_eq!(other.mend(&h.keeper), 1);
    assert!(!brief_at(&other_file).contains("vendor"));
}

#[test]
fn a_hand_off_is_left_as_it_is_where_nothing_is_known_to_be_taken_back_or_the_file_is_not_what_was_written() {
    let h = helpers("waits-left");
    let rule = h.keep(&h.project_mira, &h.app, "Never publish from this Project");
    h.make_rule(&rule, true);

    // Decisions that cannot be read now do not say that a rule was taken back.
    let (mut waiting, file) = waits(&h, "work", &[], "unread");
    let written = brief_at(&file);
    assert_eq!(waiting.mend(&Locked), 0);
    assert_eq!(brief_at(&file), written);
    h.remove(&rule);
    assert_eq!(waiting.mend(&Locked), 0, "and what cannot be read is not guessed even when the rule is gone");
    assert_eq!(brief_at(&file), written);
    assert_eq!(waiting.mend(&h.keeper), 1, "it is made again the next time the decisions can be read");
    assert!(!brief_at(&file).contains("Never publish"));

    // A file that something else wrote over is not written over again, and is tried again at the next change.
    let rule = h.keep(&h.project_mira, &h.app, "Never delete a branch");
    h.make_rule(&rule, true);
    let (mut waiting, file) = waits(&h, "work", &[], "changed");
    std::fs::write(&file, "Somebody else's notes, with Never delete a branch in them.\n").unwrap();
    h.remove(&rule);
    assert_eq!(waiting.mend(&h.keeper), 0);
    assert_eq!(brief_at(&file), "Somebody else's notes, with Never delete a branch in them.\n");

    // A text that has the block twice (a brief that was quoted in a message) is not told apart from its own, and one that has no block is not a brief to mend.
    let rule = h.keep(&h.project_mira, &h.app, "Never touch the installer");
    h.make_rule(&rule, true);
    let (mut waiting, file) = waits(&h, "work", &[], "twice");
    let twice = format!("{}\n{}", brief_at(&file), brief_at(&file));
    std::fs::write(&file, &twice).unwrap();
    let mut doubled = Waiting::new(ask_for(&h.app, "work"), BTreeSet::new(), pick(h.keeper.read(&ask_for(&h.app, "work")), &ask_for(&h.app, "work"), &BTreeSet::new()));
    doubled.holds(&file, &twice);
    h.remove(&rule);
    assert_eq!(doubled.mend(&h.keeper), 0);
    assert_eq!(brief_at(&file), twice);
    std::fs::write(&file, "A note with no decisions in it.\n").unwrap();
    let mut bare = Waiting::new(ask_for(&h.app, "work"), BTreeSet::new(), pick(Ok(Vec::new()), &ask_for(&h.app, "work"), &BTreeSet::new()));
    bare.holds(&file, "A note with no decisions in it.\n");
    assert!(!bare.carries(), "a hand-off that carried nothing has nothing to take back");
    assert_eq!(bare.mend(&h.keeper), 0);
    drop(waiting);
}

#[test]
fn the_words_that_a_returning_agent_is_told_and_those_of_a_lean_brief_are_made_again_as_well() {
    let h = helpers("waits-shapes");
    let rule = h.keep(&h.project_mira, &h.app, "Never publish from this Project");
    h.make_rule(&rule, true);
    let note = h.keep(&h.project_mira, &h.app, "Keep the ZIP");
    let ask = ask_for(&h.app, "work");
    let told = pick(h.keeper.read(&ask), &ask, &BTreeSet::new());
    let section = told.section().unwrap();

    // What a returning agent is told (`add_to_delta`) and a lean brief, which has no line for nothing recorded: the block is the same, and so is what is done to it.
    let delta = add_to_delta(Some("# Handoff brief: since you were last here\n\nThe agent changed a.rs.\n".to_string()), Some(&section)).unwrap();
    let lean = format!("# Handoff brief\n\nThe plan of it and its to-dos\n\n## Decisions\n\n{section}\n## Plan\n\n- build\n");
    let place = crate::testkit::scratch::fresh("waiting-shapes");
    let mut waiting = Waiting::new(ask.clone(), BTreeSet::new(), told);
    for (name, text) in [("delta.md", &delta), ("lean.md", &lean)] {
        std::fs::write(place.join(name), text).unwrap();
        waiting.holds(&place.join(name), text);
    }
    h.remove(&note);
    assert_eq!(waiting.mend(&h.keeper), 2);
    for name in ["delta.md", "lean.md"] {
        let now = brief_at(&place.join(name));
        assert!(now.contains("- Never publish from this Project\n") && !now.contains("Keep the ZIP"), "{name}: {now}");
    }
    assert!(brief_at(&place.join("delta.md")).starts_with("# Handoff brief: since you were last here\n\nThe agent changed a.rs.\n"));
    assert!(brief_at(&place.join("lean.md")).ends_with("## Plan\n\n- build\n"));
    h.remove(&rule);
    assert_eq!(waiting.mend(&h.keeper), 2);
    for name in ["delta.md", "lean.md"] {
        assert!(brief_at(&place.join(name)).contains(&format!("## Decisions\n\n{NONE_RECORDED}")), "{name}");
    }
}
