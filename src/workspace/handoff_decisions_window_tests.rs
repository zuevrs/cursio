//! What the assistant of a Project decided, on the card of a switch and in the words that the switch sends, as the window's own keeper tells it (`assistant_memory::keeper`, `handoff::recall`): the file that
//! the card of the assistant keeps, read again at every look and at every go, so that what was taken back a moment ago is not sent and what was approved is not what is sent when it changed; the account that the
//! next agent starts with, which is part of what the card is a card of and which of the Project's decisions go is no business of it. The assistants, their decisions and the accounts are files of the test's
//! own, and no agent is started. (`handoff_records_window_tests.rs` is the same card with keepers that a test holds.)

use super::assistant_notes::View;
use super::assistants_tests::with;
use super::handoff_preview_window_tests::{after_two_asks, chat_of, continued_with, look_at, press_go, shown, stands, written_with};
use super::limit_continue_window_tests::{Scene, controls, no_accounts, thread_now};
use crate::assistant_memory::id::DecisionId;
use crate::assistant_memory::keeper::Decided;
use crate::assistant_memory::record::Reach;
use crate::assistant_memory::scope::Anchor;
use crate::assistant_memory::store::Memory;
use crate::assistants::agent::Part;
use crate::assistants::binding::Identity;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::Draft;
use crate::assistants::store::Store;
use crate::handoff::recall::{Ask, Keeper, NONE_RECORDED, Record, Unread};
use crate::sessions::Product;
use crate::testkit::assistants::{of_project, place, seat, store_at};
use gpui_kit::TestAppContext;
use std::sync::{Arc, Mutex};

/// The assistant of the Project that the Thread works in, and the file of what was decided for it: this test's own, and what the window's keeper reads.
pub(super) struct Mira {
    pub(super) store: Store,
    pub(super) memory: Memory,
    pub(super) owner: AssistantId,
    pub(super) project: ProjectId,
    /// The folder of the Project, as the disk names it: where a second assistant of the Project is made.
    root: String,
}

/// The window is told to answer a hand-off from the decisions of an assistant that is this Project's own, as a window is made to (`keep_decisions_for_hand_offs`). The Project is the one that the window
/// asks a hand-off about: what was found for the Thread's pane, else the folder that the Thread works in.
pub(super) fn mira_of(cx: &mut TestAppContext, scene: &Scene, tag: &str) -> Mira {
    let pane = thread_now(cx, scene).0;
    let root = cx
        .update(|cx| {
            let held = &scene.ws.read(cx).panes[&pane];
            held.project.as_ref().map(|found| found.root.clone()).or_else(|| held.terminal.read(cx).cwd.clone())
        })
        .expect("the Thread works in a folder");
    let root = crate::os_fs::canonical(&root).unwrap_or(root);
    let store = store_at(&place(tag));
    let owner = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root.to_string_lossy()) }).expect("Mira is made");
    let memory = Memory::at(crate::assistant_memory::file::place_in(&crate::testkit::scratch::fresh(&format!("decided-{tag}")))).with_clock(|| 1_000);
    let (people, decisions) = (store.clone(), memory.clone());
    cx.update(|cx| {
        scene.ws.update(cx, |ws, _| {
            ws.assistants.store = people;
            ws.assistants.notes.memory = decisions;
            ws.keep_decisions_for_hand_offs();
        })
    });
    Mira { project: ProjectId::of("", &root), root: root.to_string_lossy().into_owned(), store, memory, owner }
}

impl Mira {
    fn anchor(&self) -> Anchor {
        Anchor::check(&self.store.read(), &self.owner, &self.project).expect("the assistant is allowed in its Project")
    }

    /// A decision that the person said yes to.
    pub(super) fn keep(&self, words: &str) -> DecisionId {
        let at = self.anchor();
        self.memory.change(|book, moment| book.save(&at, words, None, moment)).expect("kept")
    }

    /// A decision that was put forward and not said yes to.
    fn propose(&self, words: &str) {
        let at = self.anchor();
        self.memory.change(|book, moment| book.put_forward(&at, words, None, moment)).expect("put forward");
    }

    pub(super) fn revision(&self, id: &DecisionId) -> u64 {
        self.memory.read().get(id).map(|one| one.revision).expect("the decision is kept")
    }

    pub(super) fn require(&self, id: &DecisionId) {
        let (at, seen) = (self.anchor(), self.revision(id));
        self.memory.change(|book, moment| book.require(&at, id, seen, true, moment)).expect("marked as a rule");
    }

    pub(super) fn narrow(&self, id: &DecisionId, agent: &str) {
        let (at, seen) = (self.anchor(), self.revision(id));
        self.memory.change(|book, moment| book.narrow(&at, id, seen, Reach::Agent { agent: agent.to_string() }, moment)).expect("made narrower");
    }

    /// The decision is taken away, as the card of the assistant does.
    pub(super) fn remove(&self, id: &DecisionId) {
        let seen = self.revision(id);
        self.memory.change(|book, _| book.remove(id, seen)).expect("removed");
    }

    /// How a row of the card of the switch names a record that carries no place it was said.
    fn row(&self, kind: &str, id: &DecisionId, carried: bool) -> String {
        format!("{kind}:{}={}/none", id.as_str(), if carried { "in" } else { "out" })
    }

    /// A second assistant of the Project, with a role that its person gave it.
    fn another(&self, name: &str, role: &str) -> AssistantId {
        self.store.create(Draft { talks: seat("claude"), role: role.to_string(), ..of_project(name, &self.root) }).expect("the second assistant is made")
    }

    /// The assistant has this conversation in a binding that is in use: a Thread that says it is the assistant's.
    fn tie(&self, who: &AssistantId, conversation: &str) {
        let claude = Identity { host: String::new(), agent: "claude".into(), account: "work".into() };
        let binding = self.store.bind(who, Part::Talks, &self.project, &claude).expect("bound");
        self.store.attach_conversation(who, &binding, conversation).expect("tied to its conversation");
    }

    /// A decision of another assistant of the Project that the person said yes to, and the same made a rule.
    fn keep_rule_for(&self, who: &AssistantId, words: &str) -> DecisionId {
        let at = Anchor::check(&self.store.read(), who, &self.project).expect("the assistant is allowed in its Project");
        let id = self.memory.change(|book, moment| book.save(&at, words, None, moment)).expect("kept");
        let seen = self.revision(&id);
        self.memory.change(|book, moment| book.require(&at, &id, seen, true, moment)).expect("marked as a rule");
        id
    }
}

fn records_on_the_card(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    let chat = chat_of(cx, scene);
    cx.update(|cx| chat.read(cx).handoff_card_records())
}

/// What the window asked of the keeper, and what the decisions said: the real keeper, listened to.
struct Heard {
    decided: Decided,
    asked: Mutex<Vec<Ask>>,
}

impl Heard {
    fn last(&self) -> Option<Ask> {
        self.asked.lock().unwrap_or_else(|held| held.into_inner()).last().cloned()
    }
}

impl Keeper for Heard {
    fn read(&self, ask: &Ask) -> Result<Vec<Record>, Unread> {
        self.asked.lock().unwrap_or_else(|held| held.into_inner()).push(ask.clone());
        self.decided.read(ask)
    }
}

#[gpui_kit::test]
fn what_the_assistant_of_the_project_decided_is_on_the_card_and_in_the_words_and_nothing_else_is(cx: &mut TestAppContext) {
    let _accounts = no_accounts("decided-apply");
    let marker = "Marker decided-apply: split the parser";
    let scene = after_two_asks(cx, "decided-apply", marker);
    let mira = mira_of(cx, &scene, "decided-apply");
    let rule = mira.keep("Never force-push DECA-RULE to main.");
    mira.require(&rule);
    let note = mira.keep("Prefer small commits DECA-NOTE.");
    mira.propose("Use tabs DECA-PROPOSAL.");
    let narrowed = mira.keep("Only the work of Claude Code DECA-NARROWED.");
    mira.narrow(&narrowed, "claude");

    look_at(cx, &scene, "Codex");
    assert_eq!(records_on_the_card(cx, &scene), [mira.row("constraint", &rule, true), mira.row("memory", &note, true)], "the rule, then the note: not a proposal and not what is for one agent's work");
    let words = shown(cx, &scene).expect("the card has the words");
    assert!(words.contains("DECA-RULE") && words.contains("DECA-NOTE"), "what was decided is in what would be sent:\n{words}");
    assert!(!words.contains("DECA-PROPOSAL") && !words.contains("DECA-NARROWED"), "what was not is not:\n{words}");

    press_go(cx, &scene);
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"), "the switch went on");
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed");
    assert!(written_with("DECA-PROPOSAL").is_empty() && written_with("DECA-NARROWED").is_empty(), "no file has what was not to go");
    assert_eq!(mira.memory.read().of(&mira.owner, &mira.project).count(), 4, "and the switch took nothing from what the assistant keeps");
}

#[gpui_kit::test]
fn a_decision_taken_back_between_the_look_and_the_press_is_not_sent_and_the_card_says_what_is_so_now(cx: &mut TestAppContext) {
    let _accounts = no_accounts("decided-back");
    let marker = "Marker decided-back: split the parser";
    let scene = after_two_asks(cx, "decided-back", marker);
    let mira = mira_of(cx, &scene, "decided-back");
    let rule = mira.keep("Never force-push DECB-RULE to main.");
    mira.require(&rule);
    let note = mira.keep("Prefer small commits DECB-NOTE.");

    look_at(cx, &scene, "Codex");
    assert!(shown(cx, &scene).is_some_and(|words| words.contains("DECB-RULE") && words.contains("DECB-NOTE")));

    // The card of the assistant takes the note back, in this window or another, after the look.
    mira.remove(&note);
    press_go(cx, &scene);
    assert!(!continued_with(&thread_now(cx, &scene).1, "Codex"), "what was approved is not what would be sent now, so nothing was switched");
    assert!(written_with(marker).is_empty(), "and nothing was written");
    assert!(stands(cx, &scene), "the card stands again, with what is so now");
    let chat = chat_of(cx, &scene);
    assert!(cx.update(|cx| chat.read(cx).handoff_card_notice()).is_some_and(|notice| notice.contains("Something changed")), "and says that something changed");
    assert_eq!(records_on_the_card(cx, &scene), [mira.row("constraint", &rule, true)], "the rule is still there, the note is not");
    let words = shown(cx, &scene).expect("the card has the words");
    assert!(words.contains("DECB-RULE") && !words.contains("DECB-NOTE"), "it says what is true now:\n{words}");

    // The rule goes as well, between the second look and the press that follows: again another payload, and a third is the one that is for what was seen.
    mira.remove(&rule);
    press_go(cx, &scene);
    assert!(written_with(marker).is_empty(), "nothing was written for a card that was not what is so");
    assert!(stands(cx, &scene));
    assert!(records_on_the_card(cx, &scene).is_empty(), "nothing is decided now");
    let words = shown(cx, &scene).expect("the card has the words");
    assert!(!words.contains("DECB-RULE") && !words.contains("DECB-NOTE"), "{words}");
    press_go(cx, &scene);
    assert_eq!(written_with(marker), vec![words], "the press that follows is for what was seen");
    assert!(written_with("DECB-RULE").is_empty() && written_with("DECB-NOTE").is_empty(), "what was taken back is in no file");
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"));
}

#[gpui_kit::test]
fn an_assistant_put_away_between_the_look_and_the_press_tells_nothing_more_and_keeps_its_decisions(cx: &mut TestAppContext) {
    let _accounts = no_accounts("decided-away");
    let marker = "Marker decided-away: split the parser";
    let scene = after_two_asks(cx, "decided-away", marker);
    let mira = mira_of(cx, &scene, "decided-away");
    let rule = mira.keep("Never force-push DECC-RULE to main.");
    mira.require(&rule);

    look_at(cx, &scene, "Codex");
    assert_eq!(records_on_the_card(cx, &scene), [mira.row("constraint", &rule, true)]);

    let seen = mira.store.read().get(&mira.owner).map(|one| one.revision).expect("Mira is kept");
    mira.store.archive(&mira.owner, seen).expect("Mira is put away");
    press_go(cx, &scene);
    assert!(!continued_with(&thread_now(cx, &scene).1, "Codex"), "the assistant is not asked any more, so what was approved is not what would be sent");
    assert!(written_with(marker).is_empty(), "and nothing was written");
    assert!(stands(cx, &scene) && records_on_the_card(cx, &scene).is_empty(), "the card stands again, and carries nothing of hers");
    assert_eq!(mira.memory.read().of(&mira.owner, &mira.project).count(), 1, "the decision waits for the assistant to be back: it was not taken away");

    press_go(cx, &scene);
    let written = written_with(marker);
    assert_eq!(written.len(), 1);
    assert!(!written[0].contains("DECC-RULE"), "the switch that went on is without it:\n{}", written[0]);
}

/// The one brief that a switch wrote for `marker`, as the agent would read it now.
fn the_brief(marker: &str) -> String {
    let mut found = written_with(marker);
    assert_eq!(found.len(), 1, "one brief was written: {found:?}");
    found.remove(0)
}

#[gpui_kit::test]
fn a_decision_taken_back_after_the_go_is_taken_out_of_the_brief_that_the_agent_has_not_read_and_nothing_is_added_to_it(cx: &mut TestAppContext) {
    let _accounts = no_accounts("decided-after");
    let marker = "Marker decided-after: split the parser";
    let scene = after_two_asks(cx, "decided-after", marker);
    let mira = mira_of(cx, &scene, "decided-after");
    let rule = mira.keep("Never force-push DECD-RULE to main.");
    mira.require(&rule);
    let note = mira.keep("Prefer small commits DECD-NOTE.");
    look_at(cx, &scene, "Codex");
    press_go(cx, &scene);
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"), "the switch went on");
    let made = the_brief(marker);
    assert!(made.contains("DECD-RULE") && made.contains("DECD-NOTE"), "the brief carries what was decided at the go:\n{made}");

    // The person opens the card of the assistant and takes the note back, before the agent has read the brief. Another decision was kept after the go.
    mira.keep("Run the linter DECD-LATE.");
    with(cx, scene.handle, &scene.ws, |ws, window, cx| ws.open_assistant_notes(mira.owner.clone(), View::Decisions, window, cx));
    let seen = mira.revision(&note);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_remove(note.clone(), seen, cx));
    let now = the_brief(marker);
    assert!(now.contains("DECD-RULE") && !now.contains("DECD-NOTE"), "the rule stays and the note that was taken back is not read:\n{now}");
    assert!(!now.contains("DECD-LATE"), "what was kept after the go is not added to what was shown at it:\n{now}");
    let gone: Vec<&str> = made.lines().filter(|line| !now.lines().any(|other| other == *line)).collect();
    assert!(gone.iter().any(|line| line.contains("DECD-NOTE")) && gone.len() <= 2, "only the decision and the line over it are gone: {gone:?}");
    assert!(now.lines().all(|line| made.lines().any(|other| other == line)), "and nothing is new in it:\n{now}");

    // The rule is taken back as well: the brief says what it says where nobody wrote anything down.
    let seen = mira.revision(&rule);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_remove(rule.clone(), seen, cx));
    let none = the_brief(marker);
    assert!(none.contains(&format!("## Decisions\n\n{NONE_RECORDED}")) && !none.contains("DECD-RULE"), "{none}");
    assert_eq!(mira.memory.read().of(&mira.owner, &mira.project).count(), 1, "and the decision that was kept after the go is still kept");
}

#[gpui_kit::test]
fn an_assistant_put_away_after_the_go_takes_its_decisions_out_of_the_brief_and_brought_back_puts_them_in_again(cx: &mut TestAppContext) {
    let _accounts = no_accounts("decided-gone");
    let marker = "Marker decided-gone: split the parser";
    let scene = after_two_asks(cx, "decided-gone", marker);
    let mira = mira_of(cx, &scene, "decided-gone");
    let rule = mira.keep("Never force-push DECE-RULE to main.");
    mira.require(&rule);
    look_at(cx, &scene, "Codex");
    press_go(cx, &scene);
    assert!(the_brief(marker).contains("DECE-RULE"), "the brief carries the rule at the go");

    let seen = mira.store.read().get(&mira.owner).map(|one| one.revision).expect("Mira is kept");
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.archive_assistant(&mira.owner, seen, cx));
    let away = the_brief(marker);
    assert!(away.contains(&format!("## Decisions\n\n{NONE_RECORDED}")) && !away.contains("DECE-RULE"), "an assistant that is put away tells nothing more:\n{away}");
    assert_eq!(mira.memory.read().of(&mira.owner, &mira.project).count(), 1, "and keeps what it decided");

    let seen = mira.store.read().get(&mira.owner).map(|one| one.revision).expect("Mira is kept");
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.restore_assistant(&mira.owner, seen, cx));
    assert!(the_brief(marker).contains("DECE-RULE"), "brought back, it tells what the hand-off was shown to carry, as the keeper has it now");
}

#[gpui_kit::test]
fn the_account_that_the_next_agent_starts_with_is_asked_and_changes_the_card_and_not_what_the_project_decided(cx: &mut TestAppContext) {
    let store = crate::testkit::scratch::fresh("decided-account");
    let _accounts = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    crate::accounts::add_in(&store, Product::Codex, "work", now).unwrap();
    crate::accounts::add_in(&store, Product::Codex, "home", now).unwrap();
    crate::accounts::use_profile_in(&store, Product::Codex, "work", now).unwrap();
    let marker = "Marker decided-account: split the parser";
    let scene = after_two_asks(cx, "decided-account", marker);
    let mira = mira_of(cx, &scene, "decided-account");
    let note = mira.keep("Prefer small commits DECD-NOTE.");
    let heard = Arc::new(Heard { decided: Decided::new(mira.memory.clone(), mira.store.clone()), asked: Mutex::new(Vec::new()) });
    let listening = heard.clone();
    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.assistants.keeper = listening));

    // What the Project decided is the person's own, and it is told whatever account the next agent starts with.
    let said = |account: &str| heard.decided.read(&Ask { project: Some(mira.project.clone()), account: account.to_string(), ..Ask::default() });
    assert_eq!(said("work"), said("home"), "another account is not another Project");
    assert_eq!(said("work"), said(""), "nor is the agent's own account");
    assert_eq!(said("work").expect("read").len(), 1);

    look_at(cx, &scene, "Codex");
    let ask = heard.last().expect("the window asked what was decided");
    assert_eq!((ask.project.as_ref(), ask.account.as_str()), (Some(&mira.project), "work"), "for the Project of the Thread and the account that Codex would start with");
    assert_eq!(records_on_the_card(cx, &scene), [mira.row("memory", &note, true)]);

    // The account in use is another one when the person presses Switch: the card is another card, and nothing goes with the old one.
    crate::accounts::use_profile_in(&store, Product::Codex, "home", now).unwrap();
    press_go(cx, &scene);
    assert!(!continued_with(&thread_now(cx, &scene).1, "Codex"), "what was approved was for another account, so nothing was switched");
    assert!(written_with(marker).is_empty(), "and nothing was written");
    assert!(stands(cx, &scene), "the card stands again");
    assert_eq!(heard.last().map(|ask| ask.account), Some("home".to_string()), "now asked for the account that is in use");
    assert_eq!(records_on_the_card(cx, &scene), [mira.row("memory", &note, true)], "and the Project's decisions are the same ones");
    let words = shown(cx, &scene).expect("the card has the words");

    press_go(cx, &scene);
    assert_eq!(written_with(marker), vec![words], "the press that follows is for what was seen");
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"));
}

/// The conversation that the Thread of the scene names (the agent says one by its hooks where the Thread has not said any yet): the id that an assistant has in a binding when this Thread is its own.
fn the_conversation(cx: &mut TestAppContext, scene: &Scene) -> String {
    let pane = thread_now(cx, scene).0;
    let terminal = cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.agent_says_session("conv-mira")));
    cx.update(|cx| terminal.read(cx).session().map(str::to_string)).expect("the Thread names its conversation")
}

#[gpui_kit::test]
fn a_thread_that_is_the_work_of_none_of_two_assistants_of_its_project_is_held_back_and_goes_on_when_one_is_put_away(cx: &mut TestAppContext) {
    let _accounts = no_accounts("decided-two");
    let marker = "Marker decided-two: split the parser";
    let scene = after_two_asks(cx, "decided-two", marker);
    let mira = mira_of(cx, &scene, "decided-two");
    let rule = mira.keep("Never force-push DECF-RULE to main.");
    mira.require(&rule);
    let nika = mira.another("Nika", "writes release notes");

    // The Project has two assistants of its own and the Thread is the work of neither: which one's rules bind this work is not known, so nothing is sent, and no rule of either is told in its place.
    look_at(cx, &scene, "Codex");
    let chat = chat_of(cx, &scene);
    assert!(cx.update(|cx| chat.read(cx).handoff_card_blocked()), "what must be kept cannot be told, so nothing may be sent");
    let ways = controls(cx, &scene);
    assert!(!ways.contains("chat-handoff-go:") && ways.contains("chat-handoff-cancel:"), "no way to switch with it:\n{ways}");
    assert!(records_on_the_card(cx, &scene).is_empty(), "and none of their rules is on the card");
    assert!(cx.update(|cx| chat.read(cx).handoff_card_whose()).is_none(), "which is not said to be anyone's");
    assert!(written_with(marker).is_empty(), "nothing was written");

    // The other one is put away: the Project has one assistant of its own again, and the same switch goes with its rule.
    let seen = mira.store.read().get(&nika).map(|one| one.revision).expect("Nika is kept");
    mira.store.archive(&nika, seen).expect("Nika is put away");
    look_at(cx, &scene, "Codex");
    assert!(!cx.update(|cx| chat.read(cx).handoff_card_blocked()), "the hand-off is what it was with one assistant");
    assert_eq!(records_on_the_card(cx, &scene), [mira.row("constraint", &rule, true)]);
    press_go(cx, &scene);
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"), "the switch went on");
    assert!(the_brief(marker).contains("DECF-RULE"));
}

#[gpui_kit::test]
fn the_thread_of_one_of_two_assistants_is_told_that_ones_words_only_and_the_card_says_whose_they_are_and_says_when_there_are_none(cx: &mut TestAppContext) {
    let _accounts = no_accounts("decided-whose");
    let marker = "Marker decided-whose: split the parser";
    let scene = after_two_asks(cx, "decided-whose", marker);
    let mira = mira_of(cx, &scene, "decided-whose");
    let nika = mira.another("Nika", "writes release notes");
    mira.tie(&mira.owner, &the_conversation(cx, &scene));
    mira.tie(&nika, "conv-nika");
    mira.keep_rule_for(&nika, "Never touch the installer DECG-NIKA.");

    // The Thread is Mira's and nothing was written down for her: the card says so, and what Nika kept is not told in her place.
    look_at(cx, &scene, "Codex");
    let chat = chat_of(cx, &scene);
    assert!(!cx.update(|cx| chat.read(cx).handoff_card_blocked()), "whose work this is is known, so the switch is not held back");
    assert!(records_on_the_card(cx, &scene).is_empty(), "nothing of Nika's is on the card");
    let whose = cx.update(|cx| chat.read(cx).handoff_card_whose()).expect("the card says whose the words are, and that there are none");
    assert!(whose.contains("Nothing was written down for Mira") && whose.contains("What another assistant kept is not told in its place"), "{whose}");
    assert!(shown(cx, &scene).is_some_and(|words| !words.contains("DECG-NIKA")), "and none of Nika's words is in what would be sent");

    // She writes a rule down: it is told, and the card says that the rules and notes are hers.
    let rule = mira.keep("Never force-push DECG-RULE to main.");
    mira.require(&rule);
    look_at(cx, &scene, "Codex");
    assert_eq!(records_on_the_card(cx, &scene), [mira.row("constraint", &rule, true)], "only her rule, and not the one that cannot be left out of Nika's work");
    let whose = cx.update(|cx| chat.read(cx).handoff_card_whose()).expect("the card says whose the words are");
    assert!(whose.contains("were written down for Mira") && !whose.contains("Nothing was written"), "{whose}");
    press_go(cx, &scene);
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"), "the switch went on");
    let brief = the_brief(marker);
    assert!(brief.contains("DECG-RULE") && !brief.contains("DECG-NIKA"), "what the agent reads is hers only:\n{brief}");
}
