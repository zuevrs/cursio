//! The first menu of the model's chip as data, with no window: which rows an agent has (`model_menu::rows`), what each says it is at, what
//! the chip opens (`model_menu::opens`) and the word of effort that the chip says after the name. Every agent of `chat_options::fixtures`
//! is here; what they say is the agent's own, so a row that an agent has no choice for is not made up.

use crate::chat_options;
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::model_menu::{self, Opens, Part};
use crate::chat_ui::slots::{self, Item, Slot};
use serde_json::{Value, json};

fn control(who: &str, said: &Value) -> chat_options::ModelControl {
    chat_options::footer(who, &fixtures::learned(said)).model.expect("a chip of the model")
}

/// The rows of the first menu of an agent, as (row, what it says is on).
fn plan(who: &str, said: &Value) -> Vec<(Part, String)> {
    model_menu::rows(&control(who, said)).into_iter().map(|row| (row.part, row.value)).collect()
}

fn row(part: Part, value: &str) -> (Part, String) {
    (part, value.to_string())
}

/// An agent of the fixtures: its name, what it says of itself, and the rows its first menu is wanted to have.
type Agent = (&'static str, Value, Vec<(Part, String)>);

#[test]
fn every_agent_of_the_fixtures_has_the_rows_that_it_has_something_to_choose_for_and_none_has_context() {
    // What each says of itself: how much it thinks where it has levels, and always its model. The window of what it reads is the first row
    // where the agent says it has a choice of it (below), and none of these says so.
    let agents: Vec<Agent> = vec![
        ("omp", fixtures::omp_non_reasoning(), vec![row(Part::Effort, "Off"), row(Part::Model, "DeepSeek-V4.1-Flash (auto, off-peak)")]),
        ("omp", fixtures::omp_reasoning(), vec![row(Part::Effort, "High"), row(Part::Model, "GLM-5.3-FlashX (llm-router)")]),
        ("Claude Code", fixtures::claude_code(), vec![row(Part::Effort, "Default"), row(Part::Model, "Default (recommended)")]),
        ("Codex", fixtures::codex(), vec![row(Part::Effort, "Medium"), row(Part::Model, "gpt-5.4")]),
        // Cursor Agent says its thinking as a switch or as a model listed twice: the row is an Off and an On either way.
        ("Cursor Agent", fixtures::cursor_select(), vec![row(Part::Effort, "High"), row(Part::Model, "Claude 4.5 Sonnet")]),
        ("Cursor Agent", fixtures::cursor_boolean(), vec![row(Part::Effort, "On"), row(Part::Model, "Claude 4.5 Sonnet")]),
        ("OpenCode", fixtures::opencode(), vec![row(Part::Effort, "Default"), row(Part::Model, "Claude Sonnet 4.5")]),
        ("Pi", fixtures::pi(), vec![row(Part::Effort, "Medium"), row(Part::Model, "Claude Sonnet 4.5")]),
        ("dsh", fixtures::dsh(), vec![row(Part::Effort, "Provider default"), row(Part::Model, "DeepSeek V3")]),
        ("Codex", fixtures::codex_new(), vec![row(Part::Effort, "Xhigh"), row(Part::Model, "6.1 Sol")]),
        // Gemini CLI has models and no levels: the one agent of these that has one row.
        ("Gemini CLI", fixtures::gemini(), vec![row(Part::Model, "Auto (Gemini 3)")]),
    ];
    for (who, said, wanted) in agents {
        let got = plan(who, &said);
        assert_eq!(got, wanted, "{who}");
        assert!(got.iter().all(|(part, _)| *part != Part::Context), "{who}: no agent of the fixtures has a choice of the window");
    }
}

#[test]
fn the_rows_are_in_the_order_of_the_menu_context_then_effort_then_model() {
    // An agent that says it has all three: its own option for the size of the window, how much it thinks and the models.
    let said = json!({
        "sessionId": "all-s1",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "opus", "options": [
                {"value": "opus", "name": "Opus 4.5"}, {"value": "sonnet", "name": "Sonnet 4.5"}
            ]},
            {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "high", "options": [
                {"value": "low", "name": "Low"}, {"value": "high", "name": "High"}
            ]},
            {"id": "context", "name": "Context", "type": "select", "currentValue": "1m", "options": [
                {"value": "200k", "name": "200K"}, {"value": "1m", "name": "1M"}
            ]},
        ]
    });
    let rows = plan("Claude Code", &said);
    assert_eq!(rows, [row(Part::Context, "1M"), row(Part::Effort, "High"), row(Part::Model, "Opus 4.5")]);
    assert_eq!(model_menu::opens(&model_menu::rows(&control("Claude Code", &said))), Opens::Menu);
}

#[test]
fn a_model_that_is_listed_with_a_long_window_as_well_gives_the_first_row_in_the_words_of_the_ids() {
    // Claude Code's way: `sonnet` and `sonnet[1m]` are two ids of one model; the window is the row, and the usual one is called Standard.
    let said = json!({
        "sessionId": "claude-s3",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "sonnet[1m]", "options": [
                {"value": "sonnet", "name": "Sonnet"}, {"value": "sonnet[1m]", "name": "Sonnet (1M context)"}, {"value": "opus", "name": "Opus"}
            ]},
        ]
    });
    assert_eq!(plan("Claude Code", &said), [row(Part::Context, "1M"), row(Part::Model, "Sonnet")]);
}

#[test]
fn an_agent_with_one_row_has_no_menu_of_one_row_the_chip_opens_that_list_at_once() {
    let models_only = json!({
        "sessionId": "m-s1",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "a", "options": [
                {"value": "a", "name": "A"}, {"value": "b", "name": "B"}
            ]},
        ]
    });
    for (who, said) in [("Gemini CLI", fixtures::gemini()), ("Some Agent", models_only)] {
        let rows = model_menu::rows(&control(who, &said));
        assert_eq!(rows.len(), 1, "{who}: {rows:?}");
        assert_eq!(model_menu::opens(&rows), Opens::List(Part::Model), "{who}");
    }
    // Two or more rows are a menu; none is nothing to open.
    let two = model_menu::rows(&control("Claude Code", &fixtures::claude_code()));
    assert_eq!(model_menu::opens(&two), Opens::Menu);
    assert_eq!(model_menu::opens(&[]), Opens::Nothing);
}

#[test]
fn the_chip_says_how_much_it_thinks_after_the_name_where_the_agent_says_it_and_nothing_where_it_does_not() {
    // (who, agent, the word after the name): a level that is the agent's way of saying nothing (Default) says nothing, and the note under the
    // two levels of an omp model that does not reason is the whole of what omp says, so the chip must not say `Thinking off` of it.
    let agents: Vec<(&str, Value, Option<&str>)> = vec![
        ("omp", fixtures::omp_non_reasoning(), None),
        ("omp", fixtures::omp_reasoning(), Some("High")),
        ("Claude Code", fixtures::claude_code(), None),
        ("Codex", fixtures::codex(), Some("Medium")),
        ("Cursor Agent", fixtures::cursor_select(), Some("High")),
        ("Cursor Agent", fixtures::cursor_boolean(), Some("Thinking on")),
        ("OpenCode", fixtures::opencode(), None),
        ("Pi", fixtures::pi(), Some("Medium")),
        ("dsh", fixtures::dsh(), None),
        ("Codex", fixtures::codex_new(), Some("Xhigh")),
        ("Gemini CLI", fixtures::gemini(), None),
    ];
    for (who, said, wanted) in agents {
        assert_eq!(crate::chat_ui::cards::level_words(&control(who, &said)).as_deref(), wanted, "{who}");
    }
}

// ---- the bar: the word of how much it thinks is the first thing the chip gives up -------------------------------------------------

/// A bar of a send, a model with its word, the plus, a mode and the overflow, as wide as the controls are in a pane (a real font's numbers).
fn bar() -> Vec<Item> {
    [(Slot::Attach, 28.0), (Slot::Model, 235.0), (Slot::Mode, 100.0), (Slot::More, 28.0), (Slot::Ring, 28.0), (Slot::Voice, 28.0), (Slot::Send, 28.0)]
        .into_iter()
        .map(|(slot, width)| Item { slot, width })
        .collect()
}

#[test]
fn where_the_bar_has_room_the_chip_is_whole_and_where_it_has_none_the_word_goes_before_the_name_is_cut() {
    // The chip is 235 whole and 187 without its word; the send, the overflow and two gaps are 28 + 28 + 2 * GAP.
    let items = bar();
    let (whole, bare) = (235.0, 187.0);
    let others = 28.0 + 28.0 + 2.0 * slots::GAP;
    let wide = slots::plan_with_bare(900.0, &items, Some(bare));
    assert!(!wide.bare && wide.model.is_none(), "a wide bar says the chip whole: {wide:?}");
    // Room for the chip whole and nothing else, the others gone behind the overflow: still whole.
    let tight = slots::plan_with_bare(others + whole, &items, Some(bare));
    assert!(!tight.bare && tight.model.is_none(), "there is room for the whole chip: {tight:?}");
    // A little less than that: the word goes, the name is as it was.
    let less = slots::plan_with_bare(others + whole - 1.0, &items, Some(bare));
    assert!(less.bare && less.model.is_none(), "the word goes first and the name is whole: {less:?}");
    // As little as the chip without its word needs: still the word gone and the name whole.
    let edge = slots::plan_with_bare(others + bare, &items, Some(bare));
    assert!(edge.bare && edge.model.is_none(), "{edge:?}");
    // Less than that: the name is cut to what is left, and the word is gone with it.
    let cut = slots::plan_with_bare(others + bare - 30.0, &items, Some(bare));
    assert!(cut.bare, "{cut:?}");
    assert!(cut.model.is_some_and(|width| width < bare && width >= slots::MODEL_LEAST), "the name is cut to what is left: {cut:?}");
}

#[test]
fn a_chip_that_has_no_word_has_nothing_to_give_up_and_the_name_is_cut_as_it_always_was() {
    let items = bar();
    let others = 28.0 + 28.0 + 2.0 * slots::GAP;
    // No shorter form is given, or one that is not shorter: the plan is the one of before.
    for bare in [None, Some(235.0), Some(300.0)] {
        let plan = slots::plan_with_bare(others + 200.0, &items, bare);
        assert!(!plan.bare, "{bare:?}: {plan:?}");
        assert!(plan.model.is_some_and(|width| width < 235.0), "{bare:?}: the name is cut: {plan:?}");
    }
}

#[test]
fn narrowing_the_bar_only_takes_away_never_brings_back_the_word_or_a_control() {
    let items = bar();
    let mut before: Option<(bool, usize, bool)> = None;
    // From a wide bar down to the narrowest: what is shown is never more than it was at the width before it.
    for width in (200..=900).rev().step_by(4) {
        let plan = slots::plan_with_bare(width as f32, &items, Some(187.0));
        let now = (plan.bare, plan.shown().len(), plan.model.is_some());
        if let Some((bare, shown, cut)) = before {
            assert!(!bare || now.0, "the word came back at {width}: {plan:?}");
            assert!(now.1 <= shown, "a control came back at {width}: {plan:?}");
            assert!(!cut || now.2, "the name was whole again at {width}: {plan:?}");
        }
        before = Some(now);
    }
}
