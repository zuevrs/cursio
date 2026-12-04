//! Which company made a model (`model_marks::provider_of`), and which lists show the company of each row (`model_marks::marks_for`): a row of the
//! table for each company and each way a row says it, the rows that are NOT told (so that no mark is a wrong one), names made to break the
//! reading, and the lists of the agents of `chat_options::fixtures`. No window and no agent.

use crate::chat_options::{self, ModelRow};
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::model_marks::{Lead, Provider, any_mark, lead_of, marks_for, provider_of, provider_of_row};
use gpui_kit::AssetSource as _;
use serde_json::Value;

fn row(group: &str, value: &str, title: &str) -> ModelRow {
    ModelRow { value: value.into(), title: title.into(), tip: None, thinks: false, group: group.into(), current: false }
}

/// The models of an agent of the fixtures, as its list has them.
fn models_of(who: &str, said: &Value) -> Vec<ModelRow> {
    chat_options::footer(who, &fixtures::learned(said)).model.expect("a chip of the model").rows
}

/// What each way of saying a company reads as: (group, value, title, company).
const KNOWN: &[(&str, &str, &str, Provider)] = &[
    // Anthropic: the family's name, the maker's name, a bare family word, a router's `provider/id`, a router that is only a prefix.
    ("", "claude-sonnet-4-5", "Claude Sonnet 4.5", Provider::Anthropic),
    ("Anthropic", "default", "Default (recommended)", Provider::Anthropic),
    ("", "opus", "Opus", Provider::Anthropic),
    ("", "haiku", "Haiku", Provider::Anthropic),
    ("", "anthropic/claude-opus-4", "Opus 4", Provider::Anthropic),
    ("", "openrouter/anthropic/claude-3.5-haiku", "Claude 3.5 Haiku", Provider::Anthropic),
    // OpenAI: GPT in every spelling, the `o` models as one word and as two, Codex, the maker's name.
    ("", "gpt-5.2", "GPT-5.2", Provider::OpenAi),
    ("", "gpt5", "GPT5", Provider::OpenAi),
    ("OpenAI", "o3", "o3", Provider::OpenAi),
    ("", "o4-mini", "o4-mini", Provider::OpenAi),
    ("", "o3mini", "o3mini", Provider::OpenAi),
    ("", "o1preview", "o1 preview", Provider::OpenAi),
    ("", "gpt-5-codex", "GPT-5 Codex", Provider::OpenAi),
    ("", "openai/gpt-4o", "GPT-4o", Provider::OpenAi),
    ("", "chatgpt-4o-latest", "ChatGPT-4o", Provider::OpenAi),
    // Google.
    ("Google", "gemini-3-pro", "Gemini 3 Pro", Provider::Google),
    ("", "google/gemma-3-27b", "Gemma 3 27B", Provider::Google),
    ("", "gemini-2.5-flash", "Gemini 2.5 Flash", Provider::Google),
    // xAI: the router writes it `x-ai`.
    ("", "x-ai/grok-4", "Grok 4", Provider::Xai),
    ("xAI", "grok-code-fast-1", "Grok Code Fast 1", Provider::Xai),
    // DeepSeek.
    ("", "deepseek-chat", "DeepSeek V3.2", Provider::DeepSeek),
    ("", "deepseek/deepseek-r1", "R1", Provider::DeepSeek),
    ("", "llm-router/deepseek", "DeepSeek-V4.1-Flash (auto, off-peak)", Provider::DeepSeek),
    // Moonshot.
    ("", "moonshotai/kimi-k2", "Kimi K2", Provider::Moonshot),
    ("Moonshot", "kimi-k2-thinking", "Kimi K2 Thinking", Provider::Moonshot),
    // Mistral: the family words of its own models.
    ("", "mistralai/mistral-large", "Mistral Large", Provider::Mistral),
    ("", "codestral-latest", "Codestral", Provider::Mistral),
    ("", "devstral-small", "Devstral Small", Provider::Mistral),
    ("", "open-mixtral-8x22b", "Mixtral 8x22B", Provider::Mistral),
    // Qwen: `qwen3` is one word, `qwq` is its reasoning line, Alibaba its maker.
    ("", "qwen/qwen3-coder", "Qwen3 Coder", Provider::Qwen),
    ("Alibaba", "qwq-32b", "QwQ 32B", Provider::Qwen),
    // Companies that are known and have no logo in the set.
    ("", "meta-llama/llama-3.3-70b", "Llama 3.3 70B", Provider::Meta),
    ("Meta", "llama4", "Llama 4", Provider::Meta),
    ("", "z-ai/glm-4.6", "GLM-4.6", Provider::Zhipu),
    ("Zhipu", "glm-4.5", "GLM 4.5", Provider::Zhipu),
    ("", "llm-router/glm-5.3-flashx", "GLM-5.3-FlashX (llm-router)", Provider::Zhipu),
];

#[test]
fn every_way_that_a_row_says_a_company_reads_as_that_company() {
    for (group, value, title, who) in KNOWN {
        assert_eq!(provider_of(group, value, title), Some(*who), "{group:?} {value:?} {title:?}");
        assert_eq!(provider_of_row(&row(group, value, title)), Some(*who), "{value}");
    }
}

#[test]
fn every_company_has_a_row_and_the_logo_of_one_that_has_one_is_in_the_assets() {
    for provider in Provider::ALL {
        assert!(KNOWN.iter().any(|(_, _, _, who)| *who == provider), "{provider:?} has no row above");
        assert!(!provider.name().is_empty() && !provider.key().is_empty());
        let Some(logo) = provider.logo() else { continue };
        let svg = crate::assets::Assets.load(logo).unwrap().unwrap_or_else(|| panic!("{logo} is not in the assets"));
        assert!(svg.starts_with(b"<svg"), "{logo}");
    }
    // The ones that have no logo are the ones the set has no mark for, and each is in the notice that says where the marks come from.
    let none: Vec<&str> = Provider::ALL.iter().filter(|provider| provider.logo().is_none()).map(|provider| provider.key()).collect();
    assert_eq!(none, ["meta", "zhipu"]);
    let keys: std::collections::HashSet<&str> = Provider::ALL.iter().map(|provider| provider.key()).collect();
    assert_eq!(keys.len(), Provider::ALL.len(), "a mark is named by its company, so no two share a name");
}

#[test]
fn a_model_that_no_word_tells_has_no_company() {
    for (group, value, title) in [
        ("", "", ""),
        ("", "default", "Default"),
        ("", "auto", "Auto"),
        ("Recommended", "composer-1", "Composer 1"),
        ("", "cursor-small", "Cursor Small"),
        ("", "llm-router/fast", "Fast"),
        // Words that only look like a family's: the `o` of a word that is not a model, a `gpt` that is a `gpu`, a poem.
        ("", "o3d", "O3D viewer"),
        ("", "o10", "o10"),
        ("", "gpu", "GPU mode"),
        ("", "haikus", "Haikus"),
        ("", "opuscule", "Opuscule"),
        ("", "grokking", "Grokking"),
        ("", "gemin", "Gemin"),
        // A router says nothing of who made what it carries.
        ("OpenRouter", "openrouter/auto", "Auto"),
        ("Together", "together/fast", "Fast"),
    ] {
        assert_eq!(provider_of(group, value, title), None, "{group:?} {value:?} {title:?}");
    }
}

#[test]
fn a_row_whose_sources_name_two_companies_has_no_company_at_all() {
    for (group, value, title) in [
        // The group says one and the name another: a router that renamed a model.
        ("OpenAI", "claude-sonnet-4", "Claude Sonnet 4"),
        ("", "anthropic/gpt-5", "GPT-5"),
        ("Google", "grok-4", "Grok 4"),
        // A model that is made of two.
        ("", "deepseek-r1-distill-llama-70b", "DeepSeek R1 Distill Llama 70B"),
        ("", "deepseek-r1-distill-qwen-32b", "DeepSeek R1 Distill Qwen 32B"),
        // Everything at once.
        ("Anthropic OpenAI Google", "xai/deepseek/kimi/qwen/mistral/llama/glm", "Claude GPT Gemini Grok DeepSeek Kimi Qwen Mistral Llama GLM o3"),
    ] {
        assert_eq!(provider_of(group, value, title), None, "{group:?} {value:?} {title:?}");
    }
}

#[test]
fn names_made_to_break_the_reading_break_nothing() {
    let long = "claude ".repeat(20_000);
    let slashes = "/".repeat(50_000);
    let deep = "anthropic/".repeat(5_000);
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let emoji = family.repeat(500);
    let combining = format!("cla{}ude", "\u{0301}".repeat(5_000));
    let upper = "\u{130}".repeat(10_000);
    let zero_width = "gpt\u{200B}5";
    let control = "\u{0}\u{1}\u{7}claude\u{1b}[31m";
    let right_to_left = "\u{627}\u{644}\u{646}\u{645}\u{648}\u{630}\u{62C}";
    for text in [
        "", " ", "/", "//", "-", "\n", long.as_str(), slashes.as_str(), deep.as_str(), emoji.as_str(), combining.as_str(), upper.as_str(), zero_width, control,
        right_to_left, family,
    ] {
        // None of them is allowed to panic, whatever it says, and none of them is a company that nothing said.
        let _ = provider_of(text, text, text);
        let _ = provider_of("", text, "");
        let _ = provider_of(text, "", "");
        let _ = provider_of("", "", text);
    }
    // What the reading keeps of a long text is the first part of it: a name that is the same word twenty thousand times is still that word,
    // and a company that is only said far past the part that is read is not said.
    assert_eq!(provider_of("", "", &long), Some(Provider::Anthropic));
    assert_eq!(provider_of("", "", &format!("{} claude", "x ".repeat(5_000))), None);
    assert_eq!(provider_of("", &deep, ""), Some(Provider::Anthropic));
    assert_eq!(provider_of("", &slashes, &emoji), None);
    assert_eq!(provider_of("", "", control), Some(Provider::Anthropic), "control characters are breaks between words");
    assert_eq!(provider_of("", "", zero_width), Some(Provider::OpenAi), "a zero-width space is a break between words: `gpt` and `5`");
    assert_eq!(provider_of("", "", &combining), None, "a mark that is not a letter breaks the word: `cla` and `ude`");
}

#[test]
fn a_list_of_one_company_has_no_mark_and_a_list_of_two_has_each_models() {
    // Claude Code lists Sonnet, Opus and Haiku, all of Anthropic's: the name of the agent says it, and no row repeats it.
    let claude = models_of("Claude Code", &fixtures::claude_code());
    assert!(claude.len() >= 3);
    assert!(marks_for(&claude).iter().all(Option::is_none), "{claude:?}");
    // Pi lists one model, and a single row is of one company.
    let pi = models_of("Pi", &fixtures::pi());
    assert!(marks_for(&pi).iter().all(Option::is_none));
    // OpenCode lists a model of Anthropic and one of OpenAI: each has its mark.
    let opencode = models_of("OpenCode", &fixtures::opencode());
    let marks = marks_for(&opencode);
    assert_eq!(marks, [Some(Provider::Anthropic), Some(Provider::OpenAi)], "{opencode:?}");
    assert!(any_mark(&marks));
    // omp's router lists a model of DeepSeek, one of Zhipu (which the set has no logo of) and one of Anthropic.
    let omp = models_of("omp", &fixtures::omp_non_reasoning());
    let marks = marks_for(&omp);
    assert_eq!(marks, [Some(Provider::DeepSeek), Some(Provider::Zhipu), Some(Provider::Anthropic)], "{omp:?}");
    assert!(any_mark(&marks), "two have a logo");
}

#[test]
fn what_a_list_does_with_models_that_are_not_told() {
    let rows = |list: &[(&str, &str, &str)]| -> Vec<ModelRow> { list.iter().map(|(group, value, title)| row(group, value, title)).collect() };
    assert!(marks_for(&[]).is_empty());
    assert!(!any_mark(&[]));
    // Models that nothing tells are no company, so a list of them is one that shows nothing.
    let unknown = rows(&[("", "default", "Default"), ("", "auto", "Auto")]);
    assert_eq!(marks_for(&unknown), [None, None]);
    // One that is told among the ones that are not: the list has one company only, and shows none.
    let one_told = rows(&[("", "default", "Default"), ("", "gpt-5.2", "GPT-5.2")]);
    assert_eq!(marks_for(&one_told), [None, None]);
    // Two told, and one that is not: the one that is not keeps its place with no mark.
    let mixed = rows(&[("", "auto", "Auto"), ("", "gpt-5.2", "GPT-5.2"), ("", "claude-opus-4", "Claude Opus 4")]);
    assert_eq!(marks_for(&mixed), [None, Some(Provider::OpenAi), Some(Provider::Anthropic)]);
    // Two companies that the set has no logo of: they are two, and there is nothing to draw.
    let no_logos = rows(&[("", "llama4", "Llama 4"), ("", "glm-4.5", "GLM 4.5")]);
    let marks = marks_for(&no_logos);
    assert_eq!(marks, [Some(Provider::Meta), Some(Provider::Zhipu)]);
    assert!(!any_mark(&marks));
}

#[test]
fn a_row_starts_with_its_mark_or_the_empty_place_of_one_so_that_the_names_stand_in_one_column() {
    assert_eq!(lead_of(Some(Provider::Anthropic), true), Lead::Mark(Provider::Anthropic, "cursio/logo-claude.svg"));
    assert_eq!(lead_of(Some(Provider::Zhipu), true), Lead::Place, "a company the set has no logo of keeps the place in a list that has marks");
    assert_eq!(lead_of(None, true), Lead::Place, "so does a model that no word tells");
    assert_eq!(lead_of(None, false), Lead::Nothing, "a list with no marks has no places");
    assert_eq!(lead_of(Some(Provider::Meta), false), Lead::Nothing);
    // omp's router lists a model of DeepSeek, one of Zhipu (no logo) and one of Anthropic: the second keeps the place.
    let omp = models_of("omp", &fixtures::omp_non_reasoning());
    let marks = marks_for(&omp);
    let has_marks = any_mark(&marks);
    let leads: Vec<Lead> = marks.iter().map(|mark| lead_of(*mark, has_marks)).collect();
    assert!(matches!(leads.as_slice(), [Lead::Mark(Provider::DeepSeek, _), Lead::Place, Lead::Mark(Provider::Anthropic, _)]), "{leads:?}");
    // Claude Code's models are all of one company: nothing at all.
    let claude = models_of("Claude Code", &fixtures::claude_code());
    let marks = marks_for(&claude);
    assert!(marks.iter().all(|mark| lead_of(*mark, any_mark(&marks)) == Lead::Nothing));
}
