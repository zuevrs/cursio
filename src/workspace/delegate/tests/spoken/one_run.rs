//! A part that a person leaves out of one request in speech is left out of that one only. The rule that covers the request is not taken back by it and still covers the next one, the press on the card hands
//! over what the card shows to the assistant that it names, once, and nothing is begun by leaving a part out. Every agent here is a stand-in that writes down what it was asked.

use super::*;

/// The rules that a person made, as the records say they stand now.
fn rules_now(world: &World) -> Vec<crate::assistant_grants::record::Rule> {
    world.stores.grants.read().rules().to_vec()
}

#[gpui_kit::test]
fn a_part_left_out_of_one_spoken_request_takes_no_rule_back_and_the_next_request_has_the_part_again(cx: &mut TestAppContext) {
    let world = world(cx, "spoken-one-run");
    open_mira(cx, &world);
    with_a_rule(cx, &world);
    let kept = rules_now(&world);
    assert_eq!(kept.len(), 1, "one rule stands");
    let rule = kept[0].id.clone();

    // A request in speech that the rule covers waits for a press. The person leaves the passage out of it: the card is made again, nothing is begun and the rule stands, the only one.
    card_asked_aloud(cx, &world, TITLE);
    press_control(cx, &world, "chat-delegate-details");
    press_control(cx, &world, "chat-delegate-leave-p0");
    let once = card(cx, &world).expect("the card stands again, made from what is chosen");
    assert!(once.spoken && once.pieces.iter().any(|piece| piece.id == "p0" && piece.out), "the passage is left out of this request");
    assert_eq!(world.wires.begun().len(), 1, "nothing was begun by leaving a part out");
    let now = rules_now(&world);
    assert!(now.len() == 1 && now[0].id == rule && now[0].is_active(), "the rule that covered the request was not taken back, and none was made: {now:?}");

    // The press hands over what the card shows, once. The rule still stands.
    press_control(cx, &world, "chat-delegate-go");
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 2, "one more Thread, begun by the press");
    assert!(!begun[1].first_message.contains(LEFT_OUT), "what was left out does not go: {}", begun[1].first_message);
    let now = rules_now(&world);
    assert!(now.len() == 1 && now[0].id == rule && now[0].is_active(), "a hand-over without a part takes no rule back: {now:?}");

    // The next request is a card of its own: the passage that was left out of the one before is part of it again, it names the same assistant, and the same rule gives its yes to it, so that it waits for a
    // press all the same and nothing is begun for it.
    let op = card_asked_aloud(cx, &world, "Check the tokens");
    let next = card(cx, &world).expect("the card of the next request stands");
    assert_eq!(next.recipient, "Mira", "it names the assistant that it is for");
    assert!(next.spoken && next.pieces.iter().all(|piece| !piece.out), "nothing is left out of it: {:?}", next.pieces);
    let grants = world.stores.grants.read();
    let covered = grants.grants().iter().find(|grant| grant.operation.to_string() == op).expect("a yes is kept for it").clone();
    drop(grants);
    assert!(matches!(covered.state, GrantState::Given) && matches!(&covered.by, Some(By::Rule { rule: given }) if *given == rule), "the rule that stood gave it: {:?} by {:?}", covered.state, covered.by);
    assert_eq!(world.wires.begun().len(), 2, "and nothing was begun for it: only its press does");
    let now = rules_now(&world);
    assert!(now.len() == 1 && now[0].id == rule && now[0].is_active(), "the one rule still stands: {now:?}");
}
