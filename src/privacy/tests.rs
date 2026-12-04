//! What the words of a screen share are: an address is taken out and the words around it stay, what is no address is left alone, a model that is the person's own is told apart from the models
//! the window knows, and the chip of a Thread says the mask only for a model it has.

use super::*;
use crate::chat_options;
use crate::testkit::chat_options::fixtures;

#[test]
fn an_address_is_taken_out_and_the_words_around_it_stay() {
    for (text, want) in [
        ("roman@example.com", EMAIL_MASK.to_string()),
        ("write to roman@example.com, please", format!("write to {EMAIL_MASK}, please")),
        ("<first.last+tag@mail.example.co.uk>", format!("<{EMAIL_MASK}>")),
        ("a@b.com and c@d.org", format!("{EMAIL_MASK} and {EMAIL_MASK}")),
        ("mail me: x_y%z@host-name.io.", format!("mail me: {EMAIL_MASK}.")),
        ("\u{3c0} roman@example.com \u{e9}", format!("\u{3c0} {EMAIL_MASK} \u{e9}")),
    ] {
        assert_eq!(hide_emails(text), want, "{text:?}");
    }
}

#[test]
fn what_is_no_address_stays_as_it_was() {
    for text in ["", "nothing here", "user@host", "ssh root@192.168.1.5", "@handle", "name@", "a@b.c", "x@.com", "1@2.3", "at @ sign"] {
        assert_eq!(hide_emails(text), text, "{text:?}");
        assert!(matches!(hide_emails(text), Cow::Borrowed(_)) || text.contains('@'), "a text with no at-sign is not copied: {text:?}");
    }
}

#[test]
fn an_address_that_runs_into_another_is_taken_out_once_and_nothing_is_cut_twice() {
    // The second at-sign has no local part of its own: the host of the first address was taken out whole, and what follows it stays.
    assert_eq!(hide_emails("a@b.com@c.org"), format!("{EMAIL_MASK}@c.org"));
    assert_eq!(hide_emails("@@a@b.com"), format!("@@{EMAIL_MASK}"));
}

#[test]
fn a_model_is_the_persons_own_when_neither_its_id_nor_its_name_is_a_family_the_window_knows() {
    for (id, name, own) in [
        ("llm-router/glm-5.3-flashx", "GLM-5.3-FlashX (llm-router)", true),
        ("llm-router/deepseek", "DeepSeek-V4.1-Flash (auto, off-peak)", true),
        ("custom:Claude-Opus-4.1-[Proxy]-0", "Claude Opus 4.1 [Proxy]", true),
        ("  CUSTOM:mine", "", true),
        ("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5", false),
        ("default", "Default (recommended)", false),
        ("gpt-5-codex", "", false),
        ("", "Gemini 2.5 Pro", false),
        ("some-id", "Grok 4", false),
    ] {
        assert_eq!(custom(id, name), own, "{id:?} {name:?}");
    }
}

#[test]
fn a_name_is_said_as_it_is_unless_it_is_hidden_and_then_a_model_of_his_own_has_the_one_word_and_any_other_has_no_address() {
    for (id, name) in [("llm-router/glm", "GLM (llm-router)"), ("claude-opus-5", "Claude Opus 5"), ("x", "")] {
        assert_eq!(model_words(false, id, name), name, "not hidden: {id:?} {name:?}");
    }
    assert_eq!(model_words(true, "llm-router/glm", "GLM (llm-router)"), custom_word());
    assert_eq!(model_words(true, "custom:a", "Claude Mine"), custom_word());
    assert_eq!(model_words(true, "claude-opus-5", "Claude Opus 5"), "Claude Opus 5");
    assert_eq!(model_words(true, "claude-opus-5", "Claude for roman@example.com"), format!("Claude for {EMAIL_MASK}"));
    assert_eq!(model_words(true, "x", "   "), "   ", "a name with nothing in it says nothing");
    assert!(!custom_word().is_empty() && !custom_word().contains("llm-router"), "the word hints at no name");
}

#[test]
fn the_chip_of_a_thread_says_the_mask_for_a_model_of_his_own_and_never_for_the_agent_itself() {
    let router = chat_options::footer("omp", &fixtures::learned(&fixtures::omp_non_reasoning())).model.expect("a model control");
    assert!(!router.id.is_empty(), "the agent lists its models");
    let chip = router.chip.clone();
    assert_eq!(chip_words(false, &router, chip.clone()), chip, "not hidden");
    assert_eq!(chip_words(true, &router, chip.clone()), custom_word(), "the model in use is a router's");
    // The same list with a model of a family that the window knows in use: shown.
    let said = fixtures::omp_non_reasoning().to_string().replace("\"currentValue\":\"llm-router/deepseek\"", "\"currentValue\":\"anthropic/claude-sonnet-4-5\"");
    let known = chat_options::footer("omp", &fixtures::learned(&serde_json::from_str(&said).unwrap())).model.expect("a model control");
    assert_eq!(chip_words(true, &known, known.chip.clone()), known.chip, "a model that the window knows is shown");
    // An agent that lists no model has itself in the chip, whatever it is called.
    let bare = chat_options::footer("Droid", &[]).model.expect("a chip with the agent's name");
    assert!(bare.id.is_empty(), "no model setting");
    assert_eq!(chip_words(true, &bare, bare.chip.clone()), bare.chip, "the agent's own name is no model's");
}
