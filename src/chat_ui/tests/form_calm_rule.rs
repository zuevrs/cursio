//! The rule of the bar under the field as data, with no window (`build16_form_calm`): at rest the bar shows what a person DOES (add, choose the
//! model, speak, send), and what the agent is set to only when it is not the usual, except the access chip and the context ring, which are there
//! always where the agent has a mode or says its context. Every agent of `chat_options::fixtures`
//! is here, and so is the invariant that nothing the old bar had is left with no way to it: each control is either in the bar or a row of the
//! model's first menu.

use crate::chat::{self, Cost, Usage};
use crate::chat_options::{self, Footer};
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::ComposerAction;
use crate::chat_ui::calm::{self, Calm, Facts, Lower, RING_FROM};
use crate::chat_ui::cards::LeftChip;
use crate::chat_ui::slots::Slot;
use serde_json::{Value, json};

/// Each agent of the fixtures: what the window calls it, the name it says in `Hello`, and what it says of itself.
pub(super) fn agents() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("omp, a model that does not reason", "omp", fixtures::omp_non_reasoning()),
        ("omp, a model that reasons", "omp", fixtures::omp_reasoning()),
        ("Claude Code", "Claude", fixtures::claude_code()),
        ("Codex", "Codex", fixtures::codex()),
        ("Codex, the newest presets", "Codex", fixtures::codex_new()),
        ("Cursor Agent, a select of how much it thinks", "Cursor", fixtures::cursor_select()),
        ("Cursor Agent, a switch of thinking", "Cursor", fixtures::cursor_boolean()),
        ("OpenCode", "OpenCode", fixtures::opencode()),
        ("Pi", "Pi", fixtures::pi()),
        ("dsh", "dsh", fixtures::dsh()),
        ("Gemini CLI", "Gemini CLI", fixtures::gemini()),
    ]
}

pub(super) fn footer_of(who: &str, said: &Value) -> Footer {
    chat_options::footer(who, &fixtures::learned(said))
}

/// What an agent says, with one of its options set to `value`.
fn with_option(mut said: Value, id: &str, value: Value) -> Value {
    let options = said["configOptions"].as_array_mut().expect("an agent with options");
    let option = options.iter_mut().find(|option| option["id"] == id).unwrap_or_else(|| panic!("an option `{id}`"));
    option["currentValue"] = value;
    said
}

/// What the rule says of a Thread that has told nothing of its context and its plan, and has no door and no plugins.
fn at_rest(footer: &Footer) -> Calm {
    calm::plan(&Facts { footer, usage: None, left: None, door: None, plugins: &[], behind: &[] })
}

/// The same, for a foot line that has no room for the chip of the mode: it left the chip behind its overflow (`slots::Plan::behind`), so the menu of the model is the way to the mode.
fn cramped(footer: &Footer) -> Calm {
    calm::plan(&Facts { footer, usage: None, left: None, door: None, plugins: &[], behind: &[Slot::Mode] })
}

fn used(percent: u64) -> Usage {
    Usage { used: percent * 1_000, size: 100_000, cost: None }
}

/// What the rule is given of a plan: the words and the tone. The windows are not what these tests read (the card that a press opens is drawn in `window_tests::plan_card`), so none is told.
fn left_of(words: &str, tip: &str, danger: bool) -> LeftChip {
    LeftChip { words: words.into(), tip: tip.into(), danger, said: crate::limits::Said { five: None, week: None, month: None, resets: None, old: None }, who: String::new(), updated: None, plan: None }
}

fn calm_left() -> LeftChip {
    left_of("92% left", "5-hour: 92% left, resets in 31m (13:29)", false)
}

fn nearly_gone() -> LeftChip {
    left_of("5% left", "5-hour: 5% left, resets in 31m (13:29)", true)
}

fn two_plugins() -> Vec<ComposerAction> {
    ["review", "ship"]
        .into_iter()
        .map(|action| ComposerAction {
            plugin: "demo".into(),
            plugin_name: "Demo".into(),
            action: action.into(),
            title: action.to_uppercase(),
            icon: "assets/icons/plus.svg",
            probe: format!("composer-plugin-demo-{action}"),
        })
        .collect()
}

fn sorted(mut slots: Vec<Slot>) -> Vec<Slot> {
    slots.sort();
    slots
}

#[test]
fn at_rest_the_bar_of_every_agent_of_the_fixtures_has_the_model_and_the_access_chip_and_nothing_else_that_depends_on_the_agent() {
    for (case, who, said) in agents() {
        let footer = footer_of(who, &said);
        assert!(footer.model.is_some(), "{case}: an agent that is named has the chip of the model, the menu that holds the rest");
        let plan = at_rest(&footer);
        // MENDED: the access chip is there at the usual too, for every agent that has a mode (it was only where the mode differed). MENDED to the new fact: the bar is in the order of the card's
        // row (`Slot::bar_order`), where the access stands before the model.
        let wanted = if footer.mode.is_some() { vec![Slot::Mode, Slot::Model] } else { vec![Slot::Model] };
        assert_eq!(plan.bar, wanted, "{case}: every setting of these agents is at its usual, so the bar has the access where the agent has a mode, and the model");
        assert!(!plan.has(Slot::Ring) && !plan.has(Slot::Left), "{case}: no ring (nothing of the context was said) and no plan: {:?}", plan.bar);
    }
}

// MENDED for the owner's A933d: the mode was the first row below the second hairline for every agent that has one, and the chip of the foot line said it a second time. The chip is the
// one door to it now, and the row stays only where the foot line has no room for the chip (`mode_in_foot.rs` pins that for every agent; here it is the order of the rows).
#[test]
fn the_rows_under_the_second_hairline_are_the_other_options_of_the_agent_and_the_mode_first_only_where_its_chip_has_no_room_and_never_fast_mode_which_has_its_own_row_above() {
    for (case, who, said) in agents() {
        let footer = footer_of(who, &said);
        let mut wanted = Vec::new();
        for (place, other) in footer.others.iter().enumerate() {
            if !footer.in_model_menu(other) {
                wanted.push(Lower::Other(place));
            }
        }
        assert_eq!(at_rest(&footer).lower, wanted, "{case}: each option that is not Fast mode, in the agent's order, and no mode: its chip is in the foot line");
        let mut with_the_mode = if footer.mode.is_some() { vec![Lower::Mode] } else { Vec::new() };
        with_the_mode.extend(wanted);
        assert_eq!(cramped(&footer).lower, with_the_mode, "{case}: where the chip has no room, the mode is the first row, then each option");
    }
    // Written out for three of them, so that the table is not only the rule read back: omp has a mode and nothing else; Pi has no mode (its
    // levels are how much it thinks); the newest Codex has a mode and a Collaboration mode, and its Fast mode is the row of the model's list.
    let rows = |who: &str, said: Value| at_rest(&footer_of(who, &said)).lower;
    let narrow = |who: &str, said: Value| cramped(&footer_of(who, &said)).lower;
    assert_eq!(rows("omp", fixtures::omp_reasoning()), Vec::<Lower>::new());
    assert_eq!(narrow("omp", fixtures::omp_reasoning()), vec![Lower::Mode]);
    assert_eq!(rows("Pi", fixtures::pi()), Vec::<Lower>::new());
    assert_eq!(narrow("Pi", fixtures::pi()), Vec::<Lower>::new());
    let codex = rows("Codex", fixtures::codex_new());
    assert_eq!(codex.len(), 1, "the collaboration mode: {codex:?}");
    let codex = narrow("Codex", fixtures::codex_new());
    assert_eq!(codex.len(), 2, "the mode and the collaboration mode: {codex:?}");
    assert_eq!(codex[0], Lower::Mode);
}

#[test]
fn a_thread_that_has_told_everything_has_three_chips_in_the_bar_and_every_other_control_as_a_row_in_the_order_of_the_old_bar() {
    // The busiest Thread: omp, with its context a tenth full, the plan told and plenty left, the door to its sheet and two plugins.
    let footer = footer_of("omp", &fixtures::omp_reasoning());
    let (usage, left, plugins) = (used(12), calm_left(), two_plugins());
    let plan = calm::plan(&Facts { footer: &footer, usage: Some(&usage), left: Some(&left), door: Some("omp settings"), plugins: &plugins, behind: &[] });
    // MENDED: the access chip and the ring are in the bar too (the plan, the gear and the buttons are rows of the menu still). MENDED to the new fact: the access stands before the model, as the
    // card's row has it (`Slot::bar_order`).
    assert_eq!(plan.bar, vec![Slot::Mode, Slot::Model, Slot::Ring], "the access, the model and the ring, where the old bar had those, the plan, the gear and two buttons");
    assert_eq!(
        plan.lower,
        vec![Lower::Left, Lower::Door, Lower::Plugin(0), Lower::Plugin(1)],
        "the plan, the door and the plugins, in the order that the bar had them: the context has no row, the ring is its one door (the owner's A870), and the mode has none either while its chip is in the foot line (A933d)"
    );
    // MENDED for the owner's A933d: where the foot line has no room for the access chip the row of the mode comes back, first, where it stood.
    let narrow = calm::plan(&Facts { footer: &footer, usage: Some(&usage), left: Some(&left), door: Some("omp settings"), plugins: &plugins, behind: &[Slot::Mode] });
    assert_eq!(narrow.lower, vec![Lower::Mode, Lower::Left, Lower::Door, Lower::Plugin(0), Lower::Plugin(1)], "the mode first, as it was, where its chip has no room");
}

#[test]
fn what_differs_from_the_usual_is_in_the_bar_and_only_that() {
    // omp in Plan: its mode is a chip, as in Default (MENDED: the access chip is always there).
    let plan_mode = footer_of("omp", &with_option(fixtures::omp_reasoning(), "mode", json!("plan")));
    assert_eq!(at_rest(&plan_mode).bar, sorted(vec![Slot::Model, Slot::Mode]), "a mode that a person chose is told");
    assert!(plan_mode.mode.as_ref().is_some_and(|mode| !mode.usual));
    let usual_mode = footer_of("omp", &fixtures::omp_reasoning());
    assert_eq!(at_rest(&usual_mode).bar, sorted(vec![Slot::Model, Slot::Mode]), "and the mode at its usual is told as well");
    // What the access chip adds to the bar of an agent, so that the options are read for what they alone put there.
    let access = |footer: &Footer| if footer.mode.is_some() { vec![Slot::Mode] } else { Vec::new() };
    // Cursor Agent with Fast mode on: the chip of the option stays while it is on, the model's menu has the switch.
    let fast = footer_of("Cursor", &with_option(fixtures::cursor_boolean(), "fast_mode", json!(true)));
    let place = fast.others.iter().position(|other| other.chip.is_some()).expect("Fast mode on has a chip");
    assert_eq!(at_rest(&fast).bar, sorted([vec![Slot::Model, Slot::Other(place)], access(&fast)].concat()), "an option that is on is told");
    assert!(at_rest(&fast).lower.iter().all(|row| *row != Lower::Other(place)), "Fast mode is the row of the model's list and not of the lower part");
    // The same Cursor Agent with it off: nothing of it.
    let off = footer_of("Cursor", &fixtures::cursor_boolean());
    assert_eq!(at_rest(&off).bar, sorted([vec![Slot::Model], access(&off)].concat()));
    // Codex in Full Access (not the usual) and in Read Only (not either): both are told.
    for mode in ["full-access", "read-only"] {
        let footer = footer_of("Codex", &with_option(fixtures::codex(), "mode", json!(mode)));
        assert!(at_rest(&footer).has(Slot::Mode), "Codex in {mode} has its mode in the bar");
    }
}

#[test]
fn the_ring_is_in_the_bar_at_every_figure_and_the_menu_has_no_row_of_the_context_at_any_figure() {
    // MENDED: the ring was in the bar only from three in four full; it is there from the first per cent now (grey to RING_FROM,
    // a warning from there, red from nine in ten: `the_ring_is_grey_to_75_warn_from_75_and_danger_from_90`).
    assert_eq!(RING_FROM, 75, "the number of the rule, as the doc comment says it");
    let footer = footer_of("Claude", &fixtures::claude_code());
    for percent in [0, 12, 74, 75, 80, 95, 100, 140] {
        let usage = used(percent);
        let plan = calm::plan(&Facts { footer: &footer, usage: Some(&usage), left: None, door: None, plugins: &[], behind: &[] });
        // The owner's A870: the card of the context opens from the ring, so the menu has no second door to it (`Lower` has no row of the context).
        assert!(plan.has(Slot::Ring), "{percent} per cent full");
    }
    // An agent that says only what it cost (no size to be a part of): the ring stands for it, as words, and the menu has no row of its cost either.
    let cost = Usage { used: 0, size: 0, cost: Some(Cost { amount: 0.31, currency: "USD".into() }) };
    let plan = calm::plan(&Facts { footer: &footer, usage: Some(&cost), left: None, door: None, plugins: &[], behind: &[] });
    assert!(plan.has(Slot::Ring), "{plan:?}");
    // And an agent that said nothing of either has neither.
    let nothing = Usage { used: 0, size: 0, cost: None };
    let plan = calm::plan(&Facts { footer: &footer, usage: Some(&nothing), left: None, door: None, plugins: &[], behind: &[] });
    assert!(!plan.has(Slot::Ring), "{plan:?}");
}

#[test]
fn how_much_of_the_plan_is_left_is_in_the_bar_only_where_it_is_nearly_gone() {
    let footer = footer_of("Claude", &fixtures::claude_code());
    let (calm_one, danger) = (calm_left(), nearly_gone());
    let plan = calm::plan(&Facts { footer: &footer, usage: None, left: Some(&calm_one), door: None, plugins: &[], behind: &[] });
    assert!(!plan.has(Slot::Left) && plan.lower.contains(&Lower::Left), "plenty left is a row: {plan:?}");
    let plan = calm::plan(&Facts { footer: &footer, usage: None, left: Some(&danger), door: None, plugins: &[], behind: &[] });
    assert!(plan.has(Slot::Left) && plan.lower.contains(&Lower::Left), "nearly gone is a chip, and the row has the words too: {plan:?}");
}

#[test]
fn an_agent_that_has_no_chip_of_the_model_has_nothing_taken_out_of_its_bar() {
    // A Thread whose agent has said nothing of itself (no name, no model) has no menu to hold the rest, so the bar is what it was: the mode,
    // each option as a menu behind the overflow, the ring at any figure, the plan, and the buttons of plugins.
    let setting = |id: &str, name: &str, category: &str, current: &str, choices: &[(&str, &str)]| chat::Setting {
        id: id.into(),
        name: name.into(),
        category: category.into(),
        current: current.into(),
        choices: choices.iter().map(|(value, name)| chat::Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }).collect(),
        note: String::new(),
    };
    let items = vec![
        setting("mode", "Mode", "mode", "default", &[("default", "Default"), ("plan", "Plan")]),
        setting("sandbox", "Sandbox", "other", "default", &[("default", "Default"), ("ws", "Workspace")]),
    ];
    let footer = chat_options::footer("", &items);
    assert!(footer.model.is_none(), "no name and no model: no chip of the model");
    let (usage, left, plugins) = (used(12), calm_left(), two_plugins());
    let plan = calm::plan(&Facts { footer: &footer, usage: Some(&usage), left: Some(&left), door: None, plugins: &plugins, behind: &[] });
    assert!(plan.lower.is_empty(), "no menu of the model, no lower rows: {plan:?}");
    for slot in [Slot::Mode, Slot::Menu(0), Slot::Ring, Slot::Left, Slot::Plugin(0), Slot::Plugin(1)] {
        assert!(plan.has(slot), "{slot:?} stays where it was: {:?}", plan.bar);
    }
}

#[test]
fn no_control_that_the_old_bar_had_is_left_without_a_way_to_it_for_any_agent_in_any_state() {
    let usages = [None, Some(used(12)), Some(used(75)), Some(used(100)), Some(Usage { used: 0, size: 0, cost: Some(Cost { amount: 1.5, currency: "USD".into() }) })];
    let lefts = [None, Some(calm_left()), Some(nearly_gone())];
    let doors = [None, Some("omp settings")];
    let plugin_sets = [Vec::new(), two_plugins()];
    let mut seen = 0;
    for (case, who, said) in agents() {
        for mode_on in [false, true] {
            // Once as the agent begins and once with its mode and its first option moved off the usual, as far as the agent has them.
            let said = if mode_on { moved_off_the_usual(said.clone()) } else { said.clone() };
            let footer = footer_of(who, &said);
            for usage in &usages {
                for left in &lefts {
                    for door in doors {
                        for plugins in &plugin_sets {
                            let plan = calm::plan(&Facts { footer: &footer, usage: usage.as_ref(), left: left.as_ref(), door, plugins, behind: &[] });
                            let reachable = |slot: Slot, row: Lower| plan.has(slot) || plan.lower.contains(&row);
                            let state = format!("{case}, moved off the usual: {mode_on}, usage {usage:?}, left {left:?}, door {door:?}, {} plugins", plugins.len());
                            seen += 1;
                            assert!(plan.has(Slot::Model), "{state}: the model is always in the bar");
                            if footer.mode.is_some() {
                                assert!(reachable(Slot::Mode, Lower::Mode), "{state}: the mode");
                                // The chip is the one door to it while the foot line holds the chip (the owner's A933d); where that line has no room, the row is the way, and the fact is never lost.
                                let behind = calm::plan(&Facts { footer: &footer, usage: usage.as_ref(), left: left.as_ref(), door, plugins, behind: &[Slot::Mode] });
                                assert!(behind.lower.contains(&Lower::Mode), "{state}: the mode, where its chip has no room");
                                assert!(!plan.lower.contains(&Lower::Mode), "{state}: and no second door to it where the chip is");
                            }
                            for (place, other) in footer.others.iter().enumerate() {
                                if footer.in_model_menu(other) {
                                    assert!(footer.model.as_ref().is_some_and(|model| model.fast.is_some()), "{state}: Fast mode is a row of the model's list");
                                } else {
                                    assert!(reachable(Slot::Other(place), Lower::Other(place)), "{state}: option {place}");
                                }
                            }
                            if usage.as_ref().is_some_and(|usage| usage.words().is_some()) {
                                assert!(plan.has(Slot::Ring), "{state}: the context (the ring is its one door)");
                            }
                            if left.is_some() {
                                assert!(reachable(Slot::Left, Lower::Left), "{state}: the plan");
                            }
                            if door.is_some() {
                                assert!(plan.lower.contains(&Lower::Door), "{state}: the door to the sheet is a row, and not a gear of the bar");
                            }
                            for place in 0..plugins.len() {
                                assert!(plan.lower.contains(&Lower::Plugin(place)), "{state}: plugin {place}");
                            }
                            // And a row says the same words whichever way it is asked: the key of each row is its own.
                            let facts = Facts { footer: &footer, usage: usage.as_ref(), left: left.as_ref(), door, plugins, behind: &[] };
                            let keys: Vec<String> = plan.lower.iter().filter_map(|row| calm::row_words(*row, &facts)).map(|words| words.key).collect();
                            let mut once = keys.clone();
                            once.sort();
                            once.dedup();
                            assert_eq!(once.len(), keys.len(), "{state}: every row has a name of its own: {keys:?}");
                            assert_eq!(keys.len(), plan.lower.len(), "{state}: every row of the plan has words");
                        }
                    }
                }
            }
        }
    }
    assert!(seen > 1000, "the table was walked: {seen}");
}

/// What an agent says, with its mode set to one that is not the usual and its Fast mode (where it has one) on.
fn moved_off_the_usual(mut said: Value) -> Value {
    if let Some(options) = said["configOptions"].as_array_mut() {
        for option in options {
            let id = option["id"].as_str().unwrap_or_default().to_string();
            match id.as_str() {
                "mode" => {
                    let moved = option["options"]
                        .as_array()
                        .and_then(|values| values.iter().map(|value| value["value"].clone()).find(|value| value.as_str().is_some_and(|value| !matches!(value, "default" | "agent" | "build" | "auto"))));
                    if let Some(value) = moved {
                        option["currentValue"] = value;
                    }
                }
                "fast_mode" | "fast-mode" => option["currentValue"] = json!(true),
                _ => {}
            }
        }
    }
    said
}

#[test]
fn the_words_of_a_row_are_the_agents_own_and_each_is_known_by_the_name_of_the_control_that_it_took_the_place_of() {
    let footer = footer_of("omp", &fixtures::omp_reasoning());
    let (usage, left, plugins) = (used(42), calm_left(), two_plugins());
    let facts = Facts { footer: &footer, usage: Some(&usage), left: Some(&left), door: Some("omp settings"), plugins: &plugins, behind: &[] };
    let words = |row: Lower| calm::row_words(row, &facts).unwrap_or_else(|| panic!("words for {row:?}"));
    let mode = words(Lower::Mode);
    assert_eq!((mode.key.as_str(), mode.also.as_deref(), mode.label.as_str()), ("mode", Some("chat-opt-mode"), "Mode"), "{mode:?}");
    assert_eq!(mode.value, "Default", "the agent's own word for the mode that is on");
    let plan = words(Lower::Left);
    assert_eq!((plan.key.as_str(), plan.also.as_deref(), plan.value.as_str()), ("left", Some("chat-plan-left"), "92% left"), "{plan:?}");
    let door = words(Lower::Door);
    assert_eq!((door.key.as_str(), door.also.as_deref(), door.label.as_str()), ("omp-settings", Some("chat-omp-settings"), "omp settings"), "{door:?}");
    let review = words(Lower::Plugin(0));
    assert_eq!((review.key.as_str(), review.also.as_deref(), review.label.as_str()), ("plugin-demo-review", Some("composer-plugin-demo-review"), "REVIEW"), "{review:?}");
    // A place that the facts do not have has no words, and so no row.
    assert_eq!(calm::row_words(Lower::Plugin(5), &facts), None);
    assert_eq!(calm::row_words(Lower::Other(9), &facts), None);
}
