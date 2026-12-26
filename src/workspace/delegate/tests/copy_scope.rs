//! A copy of an assistant (`assistants/derive.rs`) hands work over as a new assistant and not as the example that it was made like. Where the example has a rule that a person made for a kind of work in a
//! Project, the copy that is made for that same Project is asked again: a card stands over the field of its Thread, only a press on that card hands the work over, none of what was decided for the
//! example goes along with it, no yes of the example's serves it, and a refusal on its card leaves the example's rule, its yes's, its tasks and its record as they were.
//!
//! The request comes the way the assistant's tool brings it (the file that the door reads once, `assistant_hand`), the card is the one that the Thread draws, and the presses are on its buttons by their
//! names. What stands in for the real thing: the window is GPUI's test platform, the assistants, the tasks, the yes's and the decisions are files of the test's own, the agents that do the work are `Wires`
//! (they write down what they were asked), and the Thread of the copy is a pane that says which conversation it is. Not run by these: a native pointer, a model, a real agent or account, a conversation by
//! voice, and the sheet's own controls (`assistants_copy_scope_tests.rs` presses those).

use super::*;
use crate::assistant_grants::record::{Grant, Rule};
use crate::workspace::assistants_copy_scope_tests::{decide, decisions_at, keeps_decisions_in, project_in};
use crate::workspace::assistants_tests::{changed, found_agents};
use crate::workspace::profile_tab::NoProgramsOnPath;

/// What the person decided for Mira in this Project: no hand-over carries it to anyone.
const DECISION: &str = "Name the file in every answer DELC-NOTE";
const TITLE: &str = "Check the parser";

/// What the assistant's tool leaves at the door (`cursio assistant hand`): the words of the task, a passage of the Thread and a file of the Project to read.
fn request(title: &str) -> crate::assistant_hand::Request {
    crate::assistant_hand::Request {
        title: title.to_string(),
        statement: format!("Run the parser on the odd inputs and say which of them it cannot read.\n{}Do not change the parser.", "odd input\n".repeat(30)),
        passages: vec![crate::assistant_hand::Passage { source: "the failing log".to_string(), text: "unexpected token at line 4\nunexpected token at line 9".to_string() }],
        files: vec!["src/parser.rs".to_string()],
        access: "read".to_string(),
        folder: None,
        press: None,
    }
}

/// The assistant of the Thread in `pane` asks over the door, as its tool does, and the door says what came of it.
fn ask_at_the_door(cx: &mut TestAppContext, world: &World, pane: PaneId, title: &str) -> Said {
    let key = crate::testkit::assistants::leave_offer(&request(title)).expect("the request is left at the door");
    let said = with(cx, world.handle, &world.ws, |ws, window, cx| ws.hand_asked(pane, &key, false, window, cx));
    for _ in 0..3 {
        settle(cx, world.handle);
    }
    said
}

/// The Thread in `pane` is the one in front, where its card is drawn.
pub(super) fn bring_to_front(cx: &mut TestAppContext, world: &World, pane: PaneId) {
    with(cx, world.handle, &world.ws, |ws, window, cx| {
        let at = ws.tabs.iter().position(|tab| tab.focused == pane).expect("the Thread has its tab");
        ws.select_tab_at(at, window, cx);
    });
    for _ in 0..2 {
        settle(cx, world.handle);
    }
}

/// The card that stands over the field of the Thread in `pane`, as that Thread reads it from the window.
pub(super) fn card_over(cx: &mut TestAppContext, world: &World, pane: PaneId) -> Option<DelegateOffer> {
    let chat = chat_of(cx, world, pane);
    cx.update(|cx| chat.read(cx).delegate_shown(cx))
}

/// The Overview covers the conversation until the person opens the current Thread.
fn open_copy_thread(cx: &mut TestAppContext, world: &World, op: &str) {
    let chat = chat_of(cx, world, OTHER);
    let began = world.wires.begun().len();
    assert!(spots(cx, world.handle, "chat-delegate").is_empty());
    click(cx, world.handle, "assistant-space-open-thread", "assistant-space-open-thread");
    for _ in 0..3 {
        settle(cx, world.handle);
    }
    assert!(cx.update(|cx| chat.read(cx).space_view().away));
    assert_eq!(card_over(cx, world, OTHER).unwrap().op, op);
    assert_eq!(yes_for(world, op).state, GrantState::Offered);
    assert_eq!(world.wires.begun().len(), began);
}

/// A press of the pointer on a control of the card that stands over the Thread in front, as a hand makes it, and what the window does about it.
fn press_on_card(cx: &mut TestAppContext, world: &World, name: &str) {
    click(cx, world.handle, "chat-delegate", name);
    for _ in 0..3 {
        settle(cx, world.handle);
    }
}

/// Every rule that was made, as the records hold it.
fn rules_of(world: &World) -> Vec<Rule> {
    world.stores.grants.read().rules().to_vec()
}

/// Where each yes of `who` stands: the task it is for, where it stands and who gave it.
fn yeses_of(world: &World, who: &AssistantId) -> Vec<(String, GrantState, Option<By>)> {
    world.stores.grants.read().grants().iter().filter(|grant| grant.owner == *who).map(|grant| (grant.operation.to_string(), grant.state.clone(), grant.by.clone())).collect()
}

/// The yes that was kept for the task `op`.
fn yes_for(world: &World, op: &str) -> Grant {
    world.stores.grants.read().grants().iter().find(|grant| grant.operation.to_string() == op).cloned().expect("a yes is kept for the task")
}

/// Where each task of `who` stands, oldest first: the task, its phase and how it ended.
fn tasks_of(world: &World, who: &AssistantId) -> Vec<(String, Phase, Option<Outcome>)> {
    world.stores.tasks.read().all().iter().filter(|task| task.owner == *who).map(|task| (task.id.to_string(), task.phase.clone(), task.outcome.clone())).collect()
}

/// A window where Mira, an assistant of the Project, has a decision of the person's and a rule that the person made, and where another assistant was made like her for that very Project.
struct Scene {
    world: World,
    mira: AssistantId,
    wren: AssistantId,
    _no_path: NoProgramsOnPath,
}

/// Mira's first request is said yes to, the question of a rule is answered `Allow`, and the next request of her kind is begun by the rule: it stands, and it was used once. Then the person makes another
/// like her, for the Project that she works in (the sheet that asks for it), and the Thread `OTHER` is the copy's: its agent has said which conversation it is.
fn scene(cx: &mut TestAppContext, tag: &str) -> Scene {
    let world = world(cx, tag);
    let people = world.stores.people.clone();
    let mira = people.read().active().find(|one| one.name == "Mira").map(|one| one.id.clone()).expect("Mira is kept");

    // What the person decided for Mira in this Project, kept in a file of this test's own.
    let memory = decisions_at(&crate::testkit::scratch::fresh(&format!("{tag}-decisions")));
    keeps_decisions_in(cx, &world.ws, &memory);
    decide(&people, &memory, &mira, &project_in(&people, &mira, &world.root), DECISION);

    // The first request is said yes to by a press, and the yes is kept as a rule.
    propose(cx, &world, proposal(TITLE, &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    yes(cx, &world);
    let keep = cx.update(|cx| world.ws.read(cx).delegation_of(MINE, cx)).keep.clone().expect("the question of a rule stands apart");
    press(cx, &world, DelegateAct::Keep { grant: keep.grant.clone() });
    assert_eq!(rules_of(&world).len(), 1, "a rule that a person made stands for Mira");

    // The rule serves her: the next request of the same kind is begun with no card.
    let next = propose(cx, &world, proposal("Check the lexer", &[])).expect("the proposal is taken");
    assert!(matches!(next, Proposed::Begun { .. }), "a rule that a person made covers it: {next:?}");
    settle(cx, world.handle);
    assert_eq!(world.wires.begun().len(), 2, "begun, once");
    assert!(card_over(cx, &world, MINE).is_none(), "no card stands for work that a rule covers");

    // Another assistant is made like Mira for the Project that she works in. Its agent is not found, so no Thread is begun by making it.
    let no_path = NoProgramsOnPath::new();
    found_agents(cx, &world.ws, &[]);
    let root = world.root.clone();
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.open_assistant_sheet_like(mira.clone(), window, cx));
    with(cx, world.handle, &world.ws, |ws, window, cx| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.name = "Wren".to_string();
        sheet.fields.folders = vec![root.clone()];
        ws.save_assistant_sheet(window, cx);
    });
    let wren = people.read().active().find(|one| one.name == "Wren").map(|one| one.id.clone()).expect("the copy is kept");
    assert_ne!(wren, mira, "an identity of its own");

    // The Thread that is open for the copy: its agent has said which conversation it is, and the records tie the copy to it.
    tie(&people, &wren, &world.root, "claude", &format!("{}-other", world.tag));
    changed(cx, &world.ws);
    Scene { world, mira, wren, _no_path: no_path }
}

#[gpui_kit::test]
fn a_copy_in_the_project_of_an_example_with_a_rule_asks_again_and_none_of_its_rule_or_memory_goes_to_it(cx: &mut TestAppContext) {
    let scene = scene(cx, "delegate-copy-asks");
    let (world, mira, wren) = (&scene.world, scene.mira.clone(), scene.wren.clone());
    let rules = rules_of(world);
    assert_eq!((rules[0].owner.clone(), rules[0].uses, rules[0].used), (mira.clone(), 5, 1), "the rule is Mira's, and her own request used it once");
    let (began, hers) = (world.wires.begun().len(), (yeses_of(world, &mira), tasks_of(world, &mira)));

    // The Thread of the copy asks for the very same thing over the door: the same words, in the same Project, for the same agent. A rule of the example covers it for the example alone, so a card stands.
    bring_to_front(cx, world, OTHER);
    let op = match ask_at_the_door(cx, world, OTHER, TITLE) {
        Said::Offered(op) => op,
        other => panic!("a copy asks again, whatever rule its example has: {other:?}"),
    };
    let offer = card_over(cx, world, OTHER).expect("a card stands over the field of the copy's Thread");
    assert_eq!(offer.statement.join("\n"), request(TITLE).statement, "the last constraint must be visible before approval");
    assert_eq!((offer.recipient.as_str(), offer.agent.as_str(), offer.op.as_str()), ("Wren", "Codex", op.as_str()), "who answers for the work, who does it, and which task the card is for");
    assert!(card_over(cx, world, MINE).is_none(), "and none stands over Mira's Thread");
    assert_eq!(world.wires.begun().len(), began, "nothing was begun: the rule of the example gave nothing to the copy");
    let task = task_of(world, &op);
    assert!(matches!(task.phase, Phase::Proposed | Phase::Waiting), "the task of the copy waits for a person: {:?}", task.phase);
    assert_eq!(task.owner, wren, "it is the copy's task");
    let asked = yes_for(world, &op);
    assert!(asked.owner == wren && asked.state == GrantState::Offered && asked.by.is_none(), "the yes that is asked for is the copy's own, it waits, and nobody gave it: {:?} by {:?}", asked.state, asked.by);

    // No rule, yes or word of the example is the copy's: its card of the agents lists no rule, the example's is still hers, and none of what was decided for her is on the card.
    assert_eq!(rules_of(world), rules, "the rule is the record it was: not used for the copy, not changed");
    assert!(cx.update(|cx| world.ws.read(cx).delegation_of(OTHER, cx)).rules.is_empty(), "the card of the agents lists no rule for the copy");
    assert_eq!(cx.update(|cx| world.ws.read(cx).delegation_of(MINE, cx)).rules.len(), 1, "and lists Mira's for her");
    let chat = chat_of(cx, world, OTHER);
    let said = cx.update(|cx| chat.read(cx).delegate_said(cx)).expect("the card stands over the field");
    assert!(said.contains(&ChatView::delegate_memory_sentence()), "the card says that no memory goes along: {said:?}");
    let on_the_card: Vec<&String> = said.iter().chain(&offer.statement).chain(offer.pieces.iter().flat_map(|piece| &piece.lines)).collect();
    assert!(on_the_card.iter().all(|line| !line.contains("DELC-")), "nothing that was decided for Mira is on the card: {on_the_card:?}");

    // A press on the card is what hands the work over, once: the yes is a person's, and what the other agent is given has none of Mira's decision.
    open_copy_thread(cx, world, &op);
    press_on_card(cx, world, "chat-delegate-go");
    let begun = world.wires.begun();
    assert_eq!(begun.len(), began + 1, "one more Thread, begun by the press and by nothing else");
    let one = &begun[began];
    assert_eq!((one.agent.as_str(), one.access, one.folder.as_path(), one.name.as_str()), ("codex", Access::Read, world.root.as_path(), TITLE), "the agent, the right, the folder and the name that the card showed");
    // The preview now includes the full multi-line task, including its last constraint.
    assert!(one.first_message.contains(request(TITLE).statement.as_str()) && one.first_message.contains("src/parser.rs"), "what the card said goes: {}", one.first_message);
    for memory in [DECISION, "DELC-NOTE", "Decisions that were written down", "## Decisions"] {
        assert!(!one.first_message.contains(memory), "none of what was decided for the example goes along: {}", one.first_message);
    }
    assert_eq!(yes_for(world, &op).by, Some(By::Person), "the yes is a person's: the rule of the example gave none");
    assert_eq!(task_of(world, &op).phase, Phase::Running, "the task runs in the Thread that was made");

    // The example is as it was: her rule, her yes's and her tasks. The question of a rule that follows the copy's yes is the copy's own, and no rule is made for it by being said yes to.
    assert_eq!(rules_of(world), rules, "the press did not use Mira's rule");
    assert_eq!((yeses_of(world, &mira), tasks_of(world, &mira)), hers, "her yes's and her tasks are as they were");
    assert!(cx.update(|cx| world.ws.read(cx).delegation_of(OTHER, cx)).keep.is_some(), "after its yes the copy is asked apart whether it may be kept");
    assert!(rules_of(world).iter().all(|rule| rule.owner == mira), "and no rule is made for the copy until a person answers it");
}

#[gpui_kit::test]
fn a_refusal_of_what_a_copy_asked_leaves_its_example_and_her_rule_as_they_were_and_the_copy_can_ask_again(cx: &mut TestAppContext) {
    let scene = scene(cx, "delegate-copy-no");
    let (world, mira, wren) = (&scene.world, scene.mira.clone(), scene.wren.clone());
    let people = world.stores.people.clone();
    let rules = rules_of(world);
    let (began, hers) = (world.wires.begun().len(), (yeses_of(world, &mira), tasks_of(world, &mira)));
    let revision = people.read().get(&mira).map(|one| one.revision);

    // The copy asks, and the person looks at what would go along and does not hand it over.
    bring_to_front(cx, world, OTHER);
    let Said::Offered(op) = ask_at_the_door(cx, world, OTHER, TITLE) else { panic!("a copy asks again, whatever rule its example has") };
    open_copy_thread(cx, world, &op);
    press_on_card(cx, world, "chat-delegate-details");
    assert_eq!(yes_for(world, &op).state, GrantState::Offered);
    assert_eq!(world.wires.begun().len(), began);
    press_on_card(cx, world, "chat-delegate-no");
    assert!(card_over(cx, world, OTHER).is_none(), "the card is gone");
    let task = task_of(world, &op);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "the copy's task is taken back, and it says so");
    assert!(yeses_of(world, &wren).iter().all(|(_, state, _)| !matches!(state, GrantState::Offered | GrantState::Given)), "no yes of the copy stands for it");
    assert_eq!(world.wires.begun().len(), began, "nothing was started");

    // The example is as it was: her rule is the record it was, her yes's and her tasks are as they were, and she is the revision she was. Her request of the same kind is still begun by the rule.
    assert_eq!(rules_of(world), rules, "the refusal did not touch Mira's rule");
    assert_eq!((yeses_of(world, &mira), tasks_of(world, &mira)), hers, "nor her yes's or her tasks");
    assert_eq!(people.read().get(&mira).map(|one| one.revision), revision, "nor Mira herself");
    bring_to_front(cx, world, MINE);
    let hers_again = propose(cx, world, proposal("Check the tokens", &[])).expect("the proposal is taken");
    assert!(matches!(hers_again, Proposed::Begun { .. }), "Mira's rule still covers her: {hers_again:?}");
    settle(cx, world.handle);
    assert_eq!(world.wires.begun().len(), began + 1, "begun, once");
    assert_eq!(rules_of(world)[0].used, rules[0].used + 1, "and it is used for her and for her alone");

    // Refused once, the copy can ask again, and a press on the new card still hands the work over: once, by a person, with none of the example's rule.
    bring_to_front(cx, world, OTHER);
    let Said::Offered(again) = ask_at_the_door(cx, world, OTHER, "Check the lexer") else { panic!("a copy that was refused asks again") };
    assert_ne!(again, op, "a task of its own");
    press_on_card(cx, world, "chat-delegate-go");
    let begun = world.wires.begun();
    assert_eq!(begun.len(), began + 2, "one more Thread, begun by the press");
    assert_eq!(begun[began + 1].name, "Check the lexer", "the one that was asked for the second time");
    assert_eq!(yes_for(world, &again).by, Some(By::Person), "the yes is a person's");
    assert_eq!(rules_of(world)[0].used, rules[0].used + 1, "and the press did not use Mira's rule");
}
