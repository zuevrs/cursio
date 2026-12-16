//! Option and a key that makes a letter on the layout, in the field of a Thread (`field_keys::option_types_a_letter`). Option-O, Option-P and Option-T are the Thread's keys for fast mode, the model
//! and how much the agent thinks (`key_steps`) where it lists them; on a US keyboard they type `ø`, `π` and `†`, which no one writes. On another keyboard Option-O types `ó` (Irish, Polish Pro),
//! `œ` (French), `ō` (Māori) or `ö` (Turkish QWERTY), and Option-T the `þ` of US Extended: a letter of a person's words, which the field takes and the agent is asked nothing of. Each press is told as a
//! Mac tells it, the key by the character of its place on the keyboard and what the layout types in `key_char`. No agent runs: its settings are told by hand.

use super::key_steps::{agent_says, hello, in_the_field, key, set};
use super::model_keys::{claude_with, codex_with_fast};
use super::*;

/// What the field of the Thread holds.
fn written(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).composer.read(cx).value().to_string())
}

#[gpui_kit::test]
fn option_o_types_the_letter_of_the_layout_where_the_agent_has_fast_mode_and_asks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = in_the_field(cx, codex_with_fast(false));
    for letter in ["ó", "œ", "ō", "ö"] {
        key(cx, handle, &format!("alt-o->{letter}"));
    }
    assert_eq!(said_so(), Vec::<chat::Input>::new(), "a letter is no key to switch fast mode with: the agent is asked nothing");
    assert_eq!(written(cx, &view), "óœōö", "and the field has the letters that the layouts type there");
}

#[gpui_kit::test]
fn option_p_and_option_t_type_the_letter_of_the_layout_where_the_agent_lists_models_and_levels(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = in_the_field(cx, vec![hello(), claude_with("sonnet", "high")]);
    key(cx, handle, "alt-p->þ");
    key(cx, handle, "alt-t->þ");
    assert_eq!(said_so(), Vec::<chat::Input>::new(), "a letter asks the agent for no other model, and for no other level of thinking");
    assert_eq!(written(cx, &view), "þþ", "the field has the letters");
}

#[gpui_kit::test]
fn option_p_and_option_t_stay_the_keys_where_the_layout_types_what_a_us_keyboard_types(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_the_field(cx, vec![hello(), claude_with("sonnet", "high")]);
    key(cx, handle, "alt-p->π");
    assert_eq!(said_so(), vec![set("model", "opus")], "Option-P of a US keyboard asks for the next model");
    agent_says(cx, &terminal, &view, claude_with("opus", "high"));
    forget_told();
    key(cx, handle, "alt-t->†");
    assert_eq!(said_so(), vec![set("effort", "low")], "Option-T of a US keyboard asks for the next level, going round to the first");
    assert_eq!(written(cx, &view), "", "and neither types");
}

#[gpui_kit::test]
fn option_o_stays_the_key_where_the_layout_types_what_a_us_keyboard_types(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_the_field(cx, codex_with_fast(false));
    key(cx, handle, "alt-o->ø");
    assert_eq!(said_so(), vec![set("fast-mode", "true")], "Option-O of a US keyboard turns fast mode on");
    agent_says(cx, &terminal, &view, codex_with_fast(true).remove(1));
    forget_told();
    key(cx, handle, "alt-o->ø");
    assert_eq!(said_so(), vec![set("fast-mode", "false")], "and the next press turns it off");
    assert_eq!(written(cx, &view), "", "neither types");
}

#[gpui_kit::test]
fn option_p_and_option_t_stay_the_keys_on_a_russian_keyboard_where_option_types_a_sign(cx: &mut TestAppContext) {
    // A Mac names the keys of a Russian keyboard by the layout of Command: the key of the `з` is `p` and Option makes `‘` of it, and the key of the `е` is `t` and Option makes `†`.
    let (_guard, handle, _terminal, view) = in_the_field(cx, vec![hello(), claude_with("sonnet", "high")]);
    key(cx, handle, "alt-p->‘");
    key(cx, handle, "alt-t->†");
    assert_eq!(said_so(), vec![set("model", "opus"), set("effort", "low")], "Option-P and Option-T ask the agent as they did");
    assert_eq!(written(cx, &view), "", "and the field has nothing");
}

#[gpui_kit::test]
fn option_o_stays_the_key_where_option_types_the_keys_own_letter_as_it_does_on_a_korean_or_a_bulgarian_keyboard(cx: &mut TestAppContext) {
    // Option makes the Latin letter of the key there, for a person who writes in the other alphabet and keeps the Latin one at hand; it is no letter of his words.
    let (_guard, handle, _terminal, view) = in_the_field(cx, codex_with_fast(false));
    key(cx, handle, "alt-o->o");
    assert_eq!(said_so(), vec![set("fast-mode", "true")], "Option-O turns fast mode on, as it did");
    assert_eq!(written(cx, &view), "", "and the field has nothing");
}

#[gpui_kit::test]
fn option_o_stays_the_key_on_a_russian_keyboard_where_option_types_a_letter_of_cyrillic(cx: &mut TestAppContext) {
    // The key of the `щ` is `o` and Option makes the `ў` of Belarusian of it: a letter of another alphabet than the Latin does not take the key from the Thread.
    let (_guard, handle, _terminal, view) = in_the_field(cx, codex_with_fast(false));
    key(cx, handle, "alt-o->ў");
    assert_eq!(said_so(), vec![set("fast-mode", "true")], "Option-O turns fast mode on, as it did");
    assert_eq!(written(cx, &view), "", "and the field has nothing");
}
