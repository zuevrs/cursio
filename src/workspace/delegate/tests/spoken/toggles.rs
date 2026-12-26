//! What a rule is debited when a request in speech is made again with a part left out and put back, or let go of, before one handoff: measured through the window's own path (`delegate_again`,
//! `delegate_decline`) over the Thread's real card, with a rule of the five uses that the card keeps. Stood in for here: GPUI's test platform and the `Wires` that write down what they were asked.

use super::*;

/// The one rule that stands, as the file holds it now.
fn the_rule(world: &World) -> crate::assistant_grants::record::Rule {
    let rules = world.stores.grants.read().rules().to_vec();
    assert_eq!(rules.len(), 1, "one rule stands");
    rules[0].clone()
}

#[gpui_kit::test]
fn a_request_in_speech_made_again_many_times_before_one_handoff_takes_one_use_of_a_rule_of_five(cx: &mut TestAppContext) {
    let world = world(cx, "spoken-toggles");
    open_mira(cx, &world);
    with_a_rule(cx, &world);
    let made = the_rule(&world);
    assert_eq!((made.uses, made.used, made.is_active()), (5, 0, true), "a rule of five uses, and none is taken yet");

    card_asked_aloud(cx, &world, TITLE);
    assert_eq!(the_rule(&world).used, 1, "the rule gave its yes to the request in speech: one use");
    for round in 1..=6 {
        let shown = card(cx, &world).expect("a card stands");
        assert!(shown.spoken, "round {round}: it is still a request in speech, handed over by a press only");
        press(cx, &world, DelegateAct::Choose { key: shown.key.clone(), piece: "p0".to_string(), out: round % 2 == 1 });
        assert_eq!(the_rule(&world).used, 1, "round {round}: made again, and still one use");
    }
    assert_eq!(world.wires.begun().len(), 1, "nothing was begun by making it again");

    press_control(cx, &world, "chat-delegate-go");
    assert_eq!(world.wires.begun().len(), 2, "one handoff");
    let kept = the_rule(&world);
    assert_eq!((kept.id.clone(), kept.uses, kept.used, kept.is_active()), (made.id.clone(), 5, 1, true), "one handoff took one use of the same rule, and it is not used up");
    let live = world.stores.grants.read().grants().iter().filter(|grant| grant.by == Some(By::Rule { rule: made.id.clone() }) && grant.state.is_live()).count();
    assert_eq!(live, 1, "one yes of the rule stands, for what was handed over: the others were taken back");
}

#[gpui_kit::test]
fn a_request_in_speech_that_is_let_go_of_takes_no_use_and_the_next_one_is_covered_again(cx: &mut TestAppContext) {
    let world = world(cx, "spoken-let-go");
    with_a_rule(cx, &world);
    let rule = the_rule(&world).id;

    card_asked_aloud(cx, &world, TITLE);
    let shown = card(cx, &world).expect("a card stands");
    press(cx, &world, DelegateAct::Choose { key: shown.key.clone(), piece: "p0".to_string(), out: true });
    assert_eq!(the_rule(&world).used, 1, "made again: one use");

    let now = card(cx, &world).expect("it stands again");
    press(cx, &world, DelegateAct::Decline { key: now.key.clone(), op: now.op.clone() });
    assert!(waiting(cx, &world).is_empty(), "the card is gone");
    let after = the_rule(&world);
    assert_eq!((after.id.clone(), after.used, after.is_active()), (rule.clone(), 0, true), "what was let go of took no use");
    assert_eq!(world.wires.begun().len(), 1, "nothing was begun");

    // The same rule covers the next request: nothing of it was used up by the one that was let go of.
    let next = card_asked_aloud(cx, &world, "Check the tokens");
    let grants = world.stores.grants.read();
    let given = grants.grants().iter().find(|grant| grant.operation.to_string() == next).expect("its yes is kept").clone();
    drop(grants);
    assert!(matches!(&given.by, Some(By::Rule { rule: by }) if *by == rule) && matches!(given.state, GrantState::Given), "the rule gave its yes to it again: {given:?}");
    assert_eq!(the_rule(&world).used, 1);
}

#[gpui_kit::test]
fn two_requests_in_speech_at_once_take_two_uses_and_making_one_again_leaves_the_other_its_use(cx: &mut TestAppContext) {
    let world = world(cx, "spoken-two");
    with_a_rule(cx, &world);
    let first = card_asked_aloud(cx, &world, TITLE);
    let second = card_asked_aloud(cx, &world, "Check the tokens");
    assert_eq!(the_rule(&world).used, 2, "each of the two took its own use");
    let offers = waiting(cx, &world);
    assert_eq!(offers.len(), 2, "both wait for a press: {offers:?}");
    let a_key = offers.iter().find(|offer| offer.op == first).expect("the card of the first").key.clone();
    for round in 1..=4 {
        press(cx, &world, DelegateAct::Choose { key: a_key.clone(), piece: "p0".to_string(), out: round % 2 == 1 });
        assert_eq!(the_rule(&world).used, 2, "round {round}: the first was made again, and the two still hold two uses");
    }

    let b = waiting(cx, &world).into_iter().find(|offer| offer.op == second).expect("the card of the second stands as it did");
    press(cx, &world, DelegateAct::Decline { key: b.key.clone(), op: b.op.clone() });
    assert_eq!(the_rule(&world).used, 1, "the second was let go of: its use goes back, and the first keeps its own");

    let a = waiting(cx, &world).into_iter().find(|offer| offer.key == a_key).expect("the card of the first stands");
    press(cx, &world, DelegateAct::Approve { key: a.key.clone(), op: a.op.clone(), digest: a.digest.clone() });
    assert_eq!(world.wires.begun().len(), 2, "one handoff");
    assert_eq!(the_rule(&world).used, 1, "one handoff, one use");
}
