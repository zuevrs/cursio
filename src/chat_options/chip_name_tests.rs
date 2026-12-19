//! What the chip of the model says of the model's name (`chip_name`): the provider is no part of it, unless the agent has two models that only it tells apart, and what is left is cut at the room.

use super::{CHIP_ROOM, CHIP_WORDS, ModelControl, chip_name, cut_in_middle, fixtures, footer};
use crate::testkit::hostile;
use serde_json::json;

/// The control of a Claude Thread whose model in use is `current` among models called `names`.
fn control_of(current: usize, names: &[&str]) -> ModelControl {
    let options: Vec<_> = names.iter().enumerate().map(|(at, name)| json!({"value": format!("m{at}"), "name": name})).collect();
    let said = json!({
        "sessionId": "claude-s3",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": format!("m{current}"), "options": options},
        ]
    });
    footer("Claude", &fixtures::learned(&said)).model.expect("a model chip")
}

#[test]
fn the_provider_in_brackets_is_no_part_of_the_name_that_the_chip_says() {
    let names = ["GLM-5.3-Flash (z.ai)", "GLM-5.3 (z.ai)", "Claude Sonnet 4.5 (anthropic)", "DeepSeek-V4.1-Flash (auto, off-peak)"];
    assert_eq!(chip_name(names[0], &names, CHIP_WORDS), "GLM-5.3-Flash");
    assert_eq!(chip_name(names[2], &names, CHIP_WORDS), "Claude Sonnet 4.5");
    // A qualifier that says more than a provider goes where the name is longer than the chip says, as it always did.
    assert_eq!(chip_name(names[3], &names, CHIP_WORDS), "DeepSeek-V4.1-Flash");
    // A provider is a company or a router that the agent names or an address, in any case, with what follows its id after a hyphen.
    assert_eq!(chip_name("GPT-5 (openai-codex)", &[], CHIP_WORDS), "GPT-5");
    assert_eq!(chip_name("Qwen3 (together.ai)", &[], CHIP_WORDS), "Qwen3");
    assert_eq!(chip_name("Sonnet 4.5 (Anthropic)", &[], CHIP_WORDS), "Sonnet 4.5");
    // A name that has none says what it says, among others or alone.
    assert_eq!(chip_name("Gemini 3 Pro", &names, CHIP_WORDS), "Gemini 3 Pro");
    assert_eq!(chip_name("gpt-5.2-codex", &[], CHIP_WORDS), "gpt-5.2-codex");
}

#[test]
fn a_qualifier_that_says_what_the_model_is_stays_on_a_short_name() {
    for name in [
        "Auto (Gemini 3)", "Sonnet 4.5 (1M)", "Opus 4.5 (1M context)", "Sonnet 4.5 (thinking)", "Gemini 3 Pro (preview)", "Opus 4.5 (recommended)", "Haiku (long)", "Gemini 3 Pro (High)", "Opus 4.5 (fast)",
    ] {
        assert_eq!(chip_name(name, &[name], CHIP_ROOM), name, "{name}");
    }
    assert_eq!(chip_name("DeepSeek-V4.1-Flash (official API)", &[], CHIP_WORDS), "DeepSeek-V4.1-Flash", "where the name is long the chip has no room for it");
}

#[test]
fn two_models_that_only_the_provider_tells_apart_keep_it() {
    let names = ["Sonnet 4.5 (anthropic)", "Sonnet 4.5 (azure)", "Opus 4.5 (anthropic)"];
    assert_eq!(chip_name(names[0], &names, CHIP_WORDS), "Sonnet 4.5 (anthropic)");
    assert_eq!(chip_name(names[1], &names, CHIP_WORDS), "Sonnet 4.5 (azure)");
    assert_eq!(chip_name(names[2], &names, CHIP_WORDS), "Opus 4.5", "the one that has no twin is the name alone");
    // The same name with and without a provider: the provider is what says them apart.
    let plain = ["Sonnet 4.5", "Sonnet 4.5 (azure)"];
    assert_eq!(chip_name(plain[1], &plain, CHIP_WORDS), "Sonnet 4.5 (azure)");
    assert_eq!(chip_name(plain[0], &plain, CHIP_WORDS), "Sonnet 4.5");
}

#[test]
fn only_a_name_longer_than_the_short_chip_is_cut_in_its_middle_by_the_room() {
    // A name that the short chip holds whole keeps its start where its row cuts it: in their middle `Claude Opus 4.5` and `Claude Sonnet 4.5` would be the same `Claude … 4.5`.
    let edge = "x".repeat(CHIP_WORDS);
    for name in ["Claude Opus 4.5", "Claude Sonnet 4.5", "GLM-5.3-Flash", "gpt-5.2-codex", "Default (recommended)", edge.as_str()] {
        assert!(!cut_in_middle(name), "{name}");
    }
    // An id that the short chip cuts is cut in its middle there, and by the room as well: its end is what tells it from the others.
    let over = "x".repeat(CHIP_WORDS + 1);
    for name in ["claude-sonnet-4-20250514-with-a-very-long-name-thinking", "DeepSeek V4.1 Flash 1M Context Preview", over.as_str()] {
        assert!(cut_in_middle(name), "{name}");
    }
}

#[test]
fn the_provider_before_a_slash_goes_and_the_rest_is_cut_at_the_room() {
    let long = "anthropic/claude-sonnet-4-20250514-with-a-very-long-name-thinking";
    assert_eq!(chip_name("anthropic/claude-sonnet-4-5", &[], CHIP_WORDS), "claude-sonnet-4-5");
    assert_eq!(chip_name("openrouter/anthropic/claude-3.5-sonnet", &[], CHIP_ROOM), "claude-3.5-sonnet");
    assert_eq!(chip_name(long, &[], CHIP_ROOM), "claude-sonnet-4-20250514-with-a-very-long-name-thinking");
    let cut = chip_name(long, &[], CHIP_WORDS);
    // Mended to the new fact: the cut is in the middle, so the start of the id (what the models of a family share) and its end (what tells them apart) both stay; it was at the end and kept
    // `claude-sonnet-4-2`, which is what every row of the menu starts with.
    assert_eq!((cut.chars().count(), cut.ends_with('\u{2026}')), (CHIP_WORDS, false), "{cut}");
    assert!(cut.starts_with("claude-sonn") && cut.ends_with("e-thinking") && cut.contains('\u{2026}'), "the model is what is left of the cut, not the provider, and both of its ends are there: {cut}");
    // Two providers of one model keep theirs.
    let twins = ["openai/gpt-5.2-codex", "azure/gpt-5.2-codex"];
    assert_eq!(chip_name(twins[0], &twins, CHIP_WORDS), "openai/gpt-5.2-codex");
    // A path or an address is no id of a provider.
    for path in ["/Users/me/project/file.rs", "https://example.com/model-name", "../models/some-model"] {
        assert_eq!(chip_name(path, &[], CHIP_ROOM), path);
    }
}

#[test]
fn the_agents_own_default_and_a_name_that_would_be_left_with_no_name_are_said_whole() {
    assert_eq!(chip_name("Default (recommended)", &["Default (recommended)", "Opus", "Haiku"], CHIP_WORDS), "Default (recommended)");
    assert_eq!(chip_name("GLM (z.ai)", &[], CHIP_WORDS), "GLM (z.ai)", "three letters are no name");
    assert_eq!(chip_name("anthropic/o3", &[], CHIP_WORDS), "anthropic/o3");
    assert_eq!(chip_name("provider/", &[], CHIP_WORDS), "provider/");
}

#[test]
fn a_control_says_its_model_among_the_models_of_its_list_and_the_name_whole_where_the_row_has_room() {
    let names = ["GLM-5.3-Flash (z.ai)", "GLM-5.3-Flash (openrouter)", "Claude Sonnet 4.5 (anthropic)"];
    assert_eq!(control_of(0, &names).chip, "GLM-5.3-Flash (z.ai)", "the same model by two providers: the provider says which");
    let alone = control_of(2, &names);
    assert_eq!(alone.chip, "Claude Sonnet 4.5");
    assert_eq!(alone.chip_with_room(), None, "the chip says as much of the name as the row could");
    let long = control_of(0, &["DeepSeek V4.1 Flash 1M Context Preview", "Opus 4.5"]);
    assert_eq!(long.chip, crate::graphemes::middle("DeepSeek V4.1 Flash 1M Context Preview", CHIP_WORDS));
    assert_eq!(long.chip_with_room().as_deref(), Some("DeepSeek V4.1 Flash 1M Context Preview"));
}

#[test]
fn a_name_is_cut_between_whole_clusters_whatever_it_is_made_of() {
    hostile::each_cut(CHIP_ROOM + 4, |text, room| {
        if room > 0 {
            for name in [text.to_string(), format!("{text} (z.ai)")] {
                // What the chip says of the name, cut at the room, is a cut of what it says of it whole (the provider in brackets is no part of either).
                let whole = chip_name(&name, &[name.as_str()], usize::MAX / 2);
                hostile::assert_cut_ends(&whole, room, &chip_name(&name, &[name.as_str()], room));
            }
        }
    });
}

#[test]
fn a_model_listed_under_its_provider_with_a_spaced_slash_is_said_by_the_model_whole_and_first() {
    // The way OpenCode words every model of its list: the provider, a spaced slash, the model. The chip said `OpenCode Go... Hy4 flash`, the name cut in its middle where the provider took the room.
    let names = ["OpenCode Go / Hy4 flash", "OpenCode Go / GLM 5", "OpenCode / Big Pickle", "OpenCode / Hy4 flash Free"];
    for (name, says) in names.iter().zip(["Hy4 flash", "GLM 5", "Big Pickle", "Hy4 flash Free"]) {
        assert_eq!(chip_name(name, &names, CHIP_WORDS), says, "{name}");
        assert_eq!(chip_name(name, &names, CHIP_ROOM), says, "{name}: the row with more room says no more of it");
    }
    assert!(names.iter().all(|name| !cut_in_middle(&chip_name(name, &names, CHIP_WORDS))), "no model of them is cut in its middle any more");
    // A provider that is known is a provider whether or not the list says it again, and one that is not known only where the list has it before other models: alone it is a part of the name.
    assert_eq!(chip_name("OpenCode Go / Hy4 flash", &[], CHIP_WORDS), "Hy4 flash");
    let router = ["router / glm-5.3-flash", "router / glm-5.3"];
    assert_eq!(chip_name(router[0], &router, CHIP_WORDS), "glm-5.3-flash");
    assert_eq!(chip_name(router[0], &router[..1], CHIP_WORDS), "router / glm-5.3-flash");
    // A name of a model with a variant after a spaced slash is no provider's, though the list repeats its start.
    let variants = ["Opus 4.5 / 1M context", "Opus 4.5 / 200K context"];
    assert_eq!(chip_name(variants[0], &variants, CHIP_ROOM), variants[0]);
    // Nor is a slash with no space round it (an id has its own rule), nor a model that would be left with no name.
    assert_eq!(chip_name("OpenCode/Go", &[], CHIP_WORDS), "OpenCode/Go");
    assert_eq!(chip_name("OpenCode Go / M5", &[], CHIP_WORDS), "OpenCode Go / M5");
}

#[test]
fn two_models_of_one_name_under_two_providers_say_the_model_and_then_the_provider_as_short_as_tells_them_apart() {
    let names = ["OpenCode Go / Hy4 flash", "OpenCode / Hy4 flash", "OpenCode Go / GLM 5"];
    assert_eq!(chip_name(names[0], &names, CHIP_WORDS), "Hy4 flash \u{b7} Go", "the words that both providers begin with are not said again");
    assert_eq!(chip_name(names[1], &names, CHIP_WORDS), "Hy4 flash \u{b7} OpenCode", "a provider that would be left with nothing is said whole");
    assert_eq!(chip_name(names[2], &names, CHIP_WORDS), "GLM 5", "the model that has no twin is the model alone");
    let apart = ["OpenAI / GPT-5", "Azure / GPT-5"];
    assert_eq!(chip_name(apart[0], &apart, CHIP_WORDS), "GPT-5 \u{b7} OpenAI");
    assert_eq!(chip_name(apart[1], &apart, CHIP_WORDS), "GPT-5 \u{b7} Azure");
    // The same name with the provider and with none: the provider is what says them apart.
    let one = ["OpenCode Go / Hy4 flash", "Hy4 flash"];
    assert_eq!(chip_name(one[0], &one, CHIP_ROOM), "Hy4 flash \u{b7} OpenCode Go");
    assert_eq!(chip_name(one[0], &one, CHIP_WORDS), "Hy4 flash \u{b7} OpenCode\u{2026}", "where the room is short it is the provider that gives way, never the model");
    assert_eq!(chip_name(one[1], &one, CHIP_WORDS), "Hy4 flash");
    // A model that fills the room alone is cut in its middle, and the few letters of the provider that are left still tell the twins apart.
    let long = ["OpenAI / DeepSeek V4.1 Flash 1M Context Preview", "Azure / DeepSeek V4.1 Flash 1M Context Preview"];
    let says: Vec<String> = long.iter().map(|name| chip_name(name, &long, CHIP_WORDS)).collect();
    assert!(says.iter().all(|words| words.chars().count() <= CHIP_WORDS), "the room is kept: {says:?}");
    assert_ne!(says[0], says[1], "the chip tells the twins apart: {says:?}");
    // No room for a provider: the model alone, cut as the room asks.
    let tiny = chip_name(apart[0], &apart, 4);
    assert!(!tiny.contains('\u{b7}') && tiny.chars().count() <= 4, "{tiny:?}");
}

#[test]
fn the_chip_of_a_control_and_the_second_line_of_a_helper_say_the_model_and_the_ids_are_as_the_agent_said() {
    let names = ["OpenCode Go / Hy4 flash", "OpenCode Go / GLM 5", "OpenCode / Big Pickle"];
    let options: Vec<_> = names.iter().enumerate().map(|(at, name)| json!({"value": format!("opencode-go/m{at}"), "name": name})).collect();
    let said = json!({
        "sessionId": "claude-s4",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "opencode-go/m0", "options": options},
        ]
    });
    let footer = footer("Claude", &fixtures::learned(&said));
    let control = footer.model.as_ref().expect("a model chip");
    assert_eq!(control.chip, "Hy4 flash");
    // What the row says whole is still the agent's name, for the tip, and what is sent is still the agent's id: the chip is the only thing that says less.
    assert_eq!(control.name_in_use(), "OpenCode Go / Hy4 flash");
    assert_eq!(control.rows.iter().map(|row| (row.title.as_str(), row.value.as_str())).collect::<Vec<_>>(), [(names[0], "opencode-go/m0"), (names[1], "opencode-go/m1"), (names[2], "opencode-go/m2")]);
    assert_eq!(control.chip_with_room(), None, "the row has nothing more to say of it");
    // The second line of a helper's row is made of the same chip. `family` is the window's, so this one line is read in a build that has a window.
    #[cfg(feature = "gui")]
    assert_eq!(crate::family::how_words(&footer).as_deref(), Some("Hy4 flash"));
}
