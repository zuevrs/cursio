//! The model list of dsh as its router worded it (fix370): six models of ONE group whose values are JSON text, `[provider, model]`, and three of them under one name.
//! The owner's picture showed the second text of those rows as the raw value, which took the room of the name (`DeepSe…`, `De…`, `…`). These tests read the very
//! options, copied here word for word (no wire is read), through the way the window reads them: what each row says under its name, how the room is cut for the
//! name and for that text, and what the row's tooltip holds. Pure: no window and no agent. What the window DRAWS of them is `window_tests/dsh_rows_window.rs`.

use super::name_room;
use super::repeats::{Told, id_note, repeating, second_ink, second_of, told};
use crate::chat_ui::MODEL_MENU_MAX;
use crate::theme::Theme;
use crate::vendors::{self, VendorAcpQuirks};
use crate::chat_options::{self, ModelRow};
use crate::testkit::chat_options::fixtures;
use serde_json::{Value, json};

/// What dsh answered to `session/new` (deepseek-harness-acp 0.0.1): the `model` option with its six values, and the levels of effort.
fn dsh_said() -> Value {
    json!({
        "sessionId": "dsh-s1",
        "configOptions": [
            {
                "id": "model", "name": "Model", "category": "model", "type": "select",
                "currentValue": "[\"deepseek-official\",\"deepseek-v4-flash\"]",
                "options": [{
                    "group": "deepseek-official", "name": "DeepSeek",
                    "options": [
                        {"value": "[\"deepseek-official\",\"deepseek-v4-flash\"]", "name": "deepseek-v4-flash"},
                        {"value": "[\"deepseek-official\",\"deepseek\"]", "name": "DeepSeek-V4.1-Flash (official API)",
                         "description": "The official DeepSeek API through llm-router. Ollama, the second route the router used to pick between, was removed on 2026-10-20."},
                        {"value": "[\"deepseek-official\",\"deepseek-flash\"]", "name": "DeepSeek-V4.1-Flash (official API)",
                         "description": "Same route as `deepseek`; spelling kept for existing configs."},
                        {"value": "[\"deepseek-official\",\"deepseek-official\"]", "name": "DeepSeek-V4.1-Flash (official API)",
                         "description": "Pinned to the official DeepSeek API through llm-router."},
                        {"value": "[\"deepseek-official\",\"glm-5.3\"]", "name": "GLM-5.3 (z.ai)",
                         "description": "The larger GLM through llm-router. z.ai limits concurrency per model, so this and Flash have separate budgets."},
                        {"value": "[\"deepseek-official\",\"glm-5.3-flash\"]", "name": "GLM-5.3-Flash (z.ai)",
                         "description": "Pinned to the z.ai Coding Plan through llm-router. Native multimodal."}
                    ]
                }]
            },
            {
                "id": "reasoning_effort", "name": "Reasoning effort", "category": "thought_level", "type": "select", "currentValue": "high",
                "options": [
                    {"value": "off", "name": "Off", "description": "Use for simple tasks that do not need reasoning."},
                    {"value": "low", "name": "Low", "description": "Prefer for routine or latency-sensitive tasks."},
                    {"value": "high", "name": "High", "description": "The default balance for most tasks."},
                    {"value": "max", "name": "Max", "description": "Reserve for the hardest quality-first tasks."}
                ]
            }
        ]
    })
}

/// The rows of the model list that the window makes of what dsh said.
fn dsh_rows() -> Vec<ModelRow> {
    let footer = chat_options::footer("dsh", &fixtures::learned(&dsh_said()));
    footer.model.expect("dsh has a model to choose").rows
}

fn row(value: &str, title: &str) -> ModelRow {
    ModelRow { value: value.into(), title: title.into(), tip: None, thinks: false, group: String::new(), current: false }
}

/// What each row says after its name, read over all the rows as the menu reads them.
fn said(rows: &[ModelRow]) -> Vec<Option<String>> {
    let repeats = repeating(rows);
    rows.iter().map(|row| id_note(&repeats, row).map(|words| words.to_string())).collect()
}

fn some(words: &str) -> Option<String> {
    Some(words.to_string())
}

#[test]
fn the_list_of_dsh_is_six_rows_and_three_of_them_have_one_name() {
    let rows = dsh_rows();
    let titles: Vec<&str> = rows.iter().map(|row| row.title.as_str()).collect();
    assert_eq!(
        titles,
        ["deepseek-v4-flash", "DeepSeek-V4.1-Flash (official API)", "DeepSeek-V4.1-Flash (official API)", "DeepSeek-V4.1-Flash (official API)", "GLM-5.3 (z.ai)", "GLM-5.3-Flash (z.ai)"]
    );
    assert!(rows[1].value.starts_with("[\"deepseek-official\","), "the value of a row is JSON text: {:?}", rows[1].value);
}

#[test]
fn the_three_rows_of_one_name_say_the_part_of_their_value_that_tells_them_apart_and_never_the_json() {
    let said = said(&dsh_rows());
    assert_eq!(said, [None, some("deepseek"), some("deepseek-flash"), some("deepseek-official"), None, None]);
    for words in said.iter().flatten() {
        assert!(!words.contains(['[', ']', '"', ',']), "a raw value is never the second text: {words:?}");
    }
}

#[test]
fn the_provider_is_said_only_where_the_rows_do_not_all_have_the_same_one() {
    // Two providers of one name, and a third model that is there once: the provider is what tells the first two apart, and it stays in front of the model.
    let mixed = [row("[\"openai\",\"gpt-5\"]", "GPT-5"), row("[\"azure\",\"gpt-5\"]", "GPT-5"), row("[\"openai\",\"o3\"]", "o3")];
    assert_eq!(said(&mixed), [some("openai / gpt-5"), some("azure / gpt-5"), None]);
    // The same two names of ONE provider: the provider tells nothing, so it is not said.
    let one = [row("[\"openai\",\"gpt-5\"]", "GPT-5"), row("[\"openai\",\"gpt-5-high\"]", "GPT-5"), row("[\"openai\",\"o3\"]", "o3")];
    assert_eq!(said(&one), [some("gpt-5"), some("gpt-5-high"), None]);
}

#[test]
fn a_value_that_is_json_but_not_a_pair_is_still_never_shown_as_it_is() {
    // An array of three words is read as its words; an object, numbers or an array with more than words say nothing; text that only looks like JSON is a plain value.
    let rows = [
        row("[\"a\",\"b\",\"c\"]", "Same"),
        row("{\"model\":\"x\"}", "Same"),
        row("[1,2]", "Same"),
        row("[unclosed", "Same"),
    ];
    assert_eq!(said(&rows), [some("a / b / c"), None, None, some("[unclosed")]);
}

#[test]
fn a_model_part_that_is_the_name_says_nothing_and_a_value_that_is_not_json_is_said_as_it_always_was() {
    // One provider, and the model of the first row is its name: the same words twice tell nothing.
    let rows = [row("[\"p\",\"GPT-5\"]", "GPT-5"), row("[\"p\",\"gpt-5-high\"]", "GPT-5")];
    assert_eq!(said(&rows), [None, some("gpt-5-high")]);
    // A value that is not JSON text is said as it is, provider and all (omp's `provider/id`).
    let plain = [row("openai/gpt-5", "Other"), row("azure/gpt-5", "Other")];
    assert_eq!(said(&plain), [some("openai/gpt-5"), some("azure/gpt-5")]);
}

// ---- the room of the name and of the second text (fix370, change 2; b1889: each has a line of its own) ----

/// A stand-in for the width of a text in the face of the name (12.5 points): six points for each `char`.
fn six(text: &str) -> f32 {
    text.chars().count() as f32 * 6.0
}

/// The same for the second text (11 points): five points for each `char`.
fn five(text: &str) -> f32 {
    text.chars().count() as f32 * 5.0
}

/// The room that the real list gives a row that has no mark, no brain and no star (`MODEL_MENU_MAX` less what stands round the words).
fn the_room() -> f32 {
    name_room(MODEL_MENU_MAX, false, false, false)
}

/// What the row at `at` of dsh's list says in `room` points, as the menu makes it.
fn told_of(at: usize, room: f32) -> Told {
    let rows = dsh_rows();
    let repeats = repeating(&rows);
    let second = id_note(&repeats, &rows[at]);
    told(&rows[at].title, rows[at].tip.as_deref(), &rows[at].value, second.as_deref(), room, &six, &five)
}

const WHOLE: &str = "DeepSeek-V4.1-Flash (official API)";

// Mended to the new fact in b1889: the second text has a line of its own under the name, so it is cut to the room of the row and not to what the name leaves of
// it (the name that took the row left it nothing, and the three rows of one long name had nothing to tell them apart). The two tests below were "the second text
// takes only what the name leaves" and "the second text gives way where the name only just fits"; the second one now says the opposite of its old name.
#[test]
fn in_the_room_the_real_list_has_the_three_names_are_whole_and_each_second_text_is_whole_on_the_line_under_its_name() {
    let room = the_room();
    for at in 1..=3 {
        let told = told_of(at, room);
        assert_eq!((told.name.text.as_str(), told.name.whole), (WHOLE, true), "row {at}: the name is whole");
        let second = told.second.as_deref().expect("the row has a second text");
        assert!(five(second) <= room, "row {at}: the second text fits the room of its own line: {second:?}");
    }
    // All three are whole: none of them is cut for the name that is over it.
    assert_eq!(told_of(1, room).second.as_deref(), Some("deepseek"));
    assert_eq!(told_of(2, room).second.as_deref(), Some("deepseek-flash"));
    assert_eq!(told_of(3, room).second.as_deref(), Some("deepseek-official"));
}

#[test]
fn a_name_that_only_just_fits_leaves_the_second_text_its_own_line_and_a_stub_of_it_is_still_not_drawn() {
    // The name is 34 chars, 204 points. Where little more than that is left the second text still has all of it, on a line of its own.
    for room in [205.0, 210.0, 230.0] {
        let told = told_of(2, room);
        assert_eq!((told.name.text.as_str(), told.name.whole), (WHOLE, true), "{room}: the name is whole");
        assert_eq!(told.second.as_deref(), Some("deepseek-flash"), "{room}: the second text is said whole under the name");
    }
    // It is cut at its END with the ellipsis where the room is less than its own, and a stub of a letter or two (it was a name cut to a few letters and a raw
    // value) is not drawn: the tooltip holds the value that was not.
    let cut = told_of(2, 30.0).second.expect("six chars of it fit");
    assert!(cut.ends_with('\u{2026}') && "deepseek-flash".starts_with(cut.trim_end_matches('\u{2026}')), "cut at its end: {cut:?}");
    for room in [0.0, 10.0, 15.0] {
        let told = told_of(2, room);
        assert_eq!(told.second, None, "{room}: a second text with no room is not drawn as a stub");
        let tip = told.tip.expect("a row that has a second text has a tooltip");
        assert!(tip.contains("[\"deepseek-official\",\"deepseek-flash\"]"), "{room}: the value that was not drawn is in the tooltip: {tip:?}");
    }
}

#[test]
fn a_name_is_cut_only_when_it_alone_is_wider_than_the_row_and_then_in_its_middle_and_never_to_a_letter() {
    // 120 points hold twenty of the six-point chars: the start and the end stay and the ellipsis stands between them.
    let told = told_of(2, 120.0);
    let cut = told.name.text.as_str();
    assert!(!told.name.whole, "{cut:?}");
    let (start, end) = cut.split_once('\u{2026}').expect("the ellipsis stands in the middle");
    assert!(WHOLE.starts_with(start) && WHOLE.ends_with(end) && !start.is_empty() && !end.is_empty(), "both ends of the name stay: {cut:?}");
    assert!(end.ends_with("API)"), "the end is what tells the routes apart: {cut:?}");
    assert!(six(cut) <= 120.0 && six(cut) > 108.0, "the most that fits: {cut:?}");
    assert_eq!(told.second.as_deref(), Some("deepseek-flash"), "the name took the row and the second text has its own line (b1889)");
    // However small the room, a cut leaves some of both ends and never a letter or two: the row clips at its own edge instead.
    for room in [0.0, 12.0, 30.0, 50.0] {
        let cut = told_of(2, room).name.text;
        let (start, end) = cut.split_once('\u{2026}').expect("a cut name has its ellipsis");
        assert!(start.chars().count() >= 3 && end.chars().count() >= 3, "{room}: {cut:?}");
    }
}

#[test]
fn the_cut_of_a_name_never_tears_a_family_of_emoji_and_a_short_name_is_never_cut() {
    // Five `char`s each (three people and two joiners): a cut keeps whole families on both sides of the ellipsis, or none.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let name = format!("{family}-model-{family}-{family}-big-{family}");
    let persons = |text: &str| text.chars().filter(|c| matches!(c, '\u{1f468}' | '\u{1f469}' | '\u{1f467}')).count();
    let joiners = |text: &str| text.chars().filter(|c| *c == '\u{200d}').count();
    for room in [60.0, 66.0, 72.0, 90.0, 120.0] {
        let cut = told_name(&name, room);
        let (start, end) = cut.split_once('\u{2026}').expect("a long name is cut in its middle");
        for side in [start, end] {
            assert_eq!((persons(side) % 3, joiners(side) % 2), (0, 0), "{room}: whole families only: {cut:?}");
        }
    }
    // A name of nine chars or fewer is whole whatever the room, and one of ten is cut to the least that a cut may leave: its start, the ellipsis and its end.
    assert_eq!(told_name("GPT-5-min", 1.0), "GPT-5-min");
    assert_eq!(told_name("GPT-5-mini", 1.0), "GPT\u{2026}mini");
}

/// The name that a row of this name has in `room` points.
fn told_name(name: &str, room: f32) -> String {
    told(name, None, "v", None, room, &six, &five).name.text
}

#[test]
fn the_tooltip_of_a_row_that_has_a_second_text_holds_the_whole_name_the_value_and_what_the_agent_says() {
    let told = told_of(2, the_room());
    assert_eq!(
        told.tip.as_deref(),
        Some("DeepSeek-V4.1-Flash (official API)\n[\"deepseek-official\",\"deepseek-flash\"]\nSame route as `deepseek`; spelling kept for existing configs.")
    );
    // A row whose name is in the list once keeps what it had: the agent's words where the name is whole, and the name before them where it was cut.
    let glm = told_of(4, the_room());
    assert_eq!(glm.tip.as_deref(), Some("The larger GLM through llm-router. z.ai limits concurrency per model, so this and Flash have separate budgets."));
    assert_eq!(glm.second, None);
    let narrow = told_of(4, 50.0);
    assert!(!narrow.name.whole && narrow.tip.as_deref().is_some_and(|tip| tip.starts_with("GLM-5.3 (z.ai)\nThe larger GLM")), "{:?}", narrow.tip);
}

// ---- a row that is another spelling of a row is quiet (fix370, change 3) ----

fn dsh_card() -> &'static dyn VendorAcpQuirks {
    vendors::by_name("dsh").expect("dsh has a card").spec().acp_quirks
}

const SPELLING: &str = "Same route as `deepseek`; spelling kept for existing configs.";

#[test]
fn dshs_card_says_that_a_description_that_begins_same_route_as_is_a_spelling_of_another_row_and_no_other_card_does() {
    let card = dsh_card();
    let spelled: Vec<bool> = dsh_rows().iter().map(|row| row.tip.as_deref().is_some_and(|tip| card.is_spelling_of_another(tip))).collect();
    assert_eq!(spelled, [false, false, true, false, false, false], "only the second spelling of the route says `Same route as`");
    assert!(card.is_spelling_of_another("  Same route as `x`."), "the spaces before the words do not matter");
    assert!(!card.is_spelling_of_another("Pinned to the same route as `x`."), "it is what the description BEGINS with");
    for &id in crate::testkit::vendors::all() {
        if id != vendors::VendorId::Dsh {
            assert!(!id.spec().acp_quirks.is_spelling_of_another(SPELLING), "{}: a fact of one agent is its card's alone", id.spec().key);
        }
    }
}

#[test]
fn a_row_that_is_a_spelling_of_another_is_quiet_but_stays_a_row_with_its_second_text() {
    let rows = dsh_rows();
    let repeats = repeating(&rows);
    let seconds = |card: Option<&dyn VendorAcpQuirks>| -> Vec<Option<(String, bool)>> {
        rows.iter().map(|row| second_of(&repeats, row, card).map(|second| (second.words, second.quiet))).collect()
    };
    let with_card = seconds(Some(dsh_card()));
    let words: Vec<Option<&str>> = with_card.iter().map(|second| second.as_ref().map(|(words, _)| words.as_str())).collect();
    assert_eq!(words, [None, Some("deepseek"), Some("deepseek-flash"), Some("deepseek-official"), None, None], "nothing is hidden: the spelling keeps its second text");
    let quiet: Vec<Option<bool>> = with_card.iter().map(|second| second.as_ref().map(|(_, quiet)| *quiet)).collect();
    assert_eq!(quiet, [None, Some(false), Some(true), Some(false), None, None], "the row of `deepseek-flash` is the quiet one");
    // An agent that is none of the cards has no quiet row.
    assert!(seconds(None).iter().flatten().all(|(_, quiet)| !quiet));
}

#[test]
fn the_second_text_of_a_quiet_row_is_in_the_faintest_ink_and_the_others_are_one_step_clearer() {
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        assert_eq!(second_ink(&theme, true), theme.text_faint, "{}", scheme.name);
        assert_eq!(second_ink(&theme, false), theme.text_dim, "{}", scheme.name);
        assert_ne!(theme.text_dim, theme.text_faint, "{}: the two inks must differ for the quiet row to be quiet", scheme.name);
    }
}

#[test]
fn the_files_that_draw_the_list_name_no_agent_and_ask_the_card() {
    for (file, source) in [("model_menu.rs", include_str!("../model_menu.rs")), ("repeats.rs", include_str!("repeats.rs"))] {
        assert!(!source.to_lowercase().contains("deepseek"), "{file} names an agent: a fact of one agent is its card's");
    }
}
