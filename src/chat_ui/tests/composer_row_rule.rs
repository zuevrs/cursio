//! The foot of the composer as data, with no window: the access chip and the table behind it, the ring of the context, the
//! chain of where the Thread works and the line that says its branch is not the folder's, each as a rule that is run on every agent of `chat_options::fixtures`. The window
//! tests (`window_tests::composer_row`) press what these rules say.

use crate::chat::{Cost, Usage};
use crate::chat_options::{self, Footer};
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::access::{self, Level, PLANS, TABLE};
use crate::chat_ui::branch_chip::{BranchChip, BranchTone, ChainFacts, Third, WhereNow, chain, stands};
use crate::chat_ui::branch_notice::{Record, notice};
use crate::chat_ui::calm::{self, Facts, RING_DANGER, RING_FROM, RingTone};
use crate::chat_ui::slots::{self, Item, Slot};
use crate::chat_ui::{COLUMN, S4, field};
use crate::vendors::{ModeKind, VendorId};
use serde_json::{Value, json};

/// Each agent of the fixtures: what the window calls it, the name it says in `Hello`, and what it says of itself.
fn agents() -> Vec<(&'static str, &'static str, Value)> {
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

fn footer_of(who: &str, said: &Value) -> Footer {
    chat_options::footer(who, &fixtures::learned(said))
}

/// What an agent says, with one of its options set to `value`.
fn with_option(mut said: Value, id: &str, value: Value) -> Value {
    let options = said["configOptions"].as_array_mut().expect("an agent with options");
    let option = options.iter_mut().find(|option| option["id"] == id).unwrap_or_else(|| panic!("an option `{id}`"));
    option["currentValue"] = value;
    said
}

/// The agent as the fixtures name it, set to the mode `value`: the option of its mode where it has one, its `modes` where it has those.
fn said_in(label: &str, value: &str) -> Value {
    let (_, _, said) = agents().into_iter().find(|(name, ..)| *name == label).unwrap_or_else(|| panic!("an agent `{label}`"));
    if said.get("configOptions").is_some_and(|options| options.as_array().is_some_and(|options| options.iter().any(|option| option["id"] == "mode"))) {
        with_option(said, "mode", json!(value))
    } else {
        let mut said = said;
        said["modes"]["currentModeId"] = json!(value);
        said
    }
}

fn plan_of(who: &str, said: &Value) -> Option<access::Plan> {
    access::plan_of(who, &footer_of(who, said), None)
}

// ---- the table

#[test]
fn every_agent_of_the_fixtures_has_its_chip_made_from_what_it_told() {
    // What the chip says, the level it is, the values that are rows of the menu (the agent's own) and the plan: where it is written and what it is now.
    #[allow(clippy::type_complexity)]
    let expect: Vec<(&str, Option<(&str, Option<Level>, Vec<&str>, Option<(&str, bool)>)>)> = vec![
        ("omp, a model that does not reason", Some(("Default", None, vec![], None))),
        ("omp, a model that reasons", Some(("Default", None, vec![], None))),
        ("Claude Code", Some(("Supervised", Some(Level::Supervised), vec!["default", "acceptEdits", "bypassPermissions"], Some(("mode", false))))),
        ("Codex", Some(("Auto-accept edits", Some(Level::AutoEdits), vec!["read-only", "auto", "full-access"], None))),
        ("Codex, the newest presets", Some(("Auto review", None, vec!["read-only", "workspace-write", "agent-full-access"], Some(("collaboration_mode", false))))),
        ("Cursor Agent, a select of how much it thinks", Some(("Agent", None, vec![], None))),
        ("Cursor Agent, a switch of thinking", Some(("Agent", None, vec![], None))),
        ("OpenCode", Some(("build", None, vec![], None))),
        ("Pi", None),
        ("dsh", Some(("Agent", None, vec![], None))),
        ("Gemini CLI", Some(("Supervised", Some(Level::Supervised), vec!["default", "autoEdit", "yolo"], Some(("mode", false))))),
    ];
    for (label, who, said) in agents() {
        let wanted = &expect.iter().find(|(name, _)| *name == label).unwrap_or_else(|| panic!("`{label}` has a row in the table of this test")).1;
        let got = plan_of(who, &said);
        match (wanted, &got) {
            (None, None) => {}
            (Some((words, level, values, plan)), Some(got)) => {
                assert_eq!(got.words, *words, "{label}: the words on the chip");
                assert_eq!(got.level, *level, "{label}: the level");
                assert_eq!(got.rows.iter().map(|row| row.value.as_str()).collect::<Vec<_>>(), *values, "{label}: the rows of the menu are the agent's own values");
                assert_eq!(got.plan.as_ref().map(|plan| (plan.option.as_str(), plan.on)), *plan, "{label}: the switch of the plan");
                // A chip with no level of the table to open opens the agent's own list of modes (the plan is a row of it), and only then.
                assert_eq!(got.own.is_some(), values.is_empty(), "{label}: the agent's own list stands only where the table has no level for it");
            }
            _ => panic!("{label}: wanted {wanted:?}, got {got:?}"),
        }
    }
}

#[test]
fn the_rows_are_ordered_from_the_most_careful_to_the_freest_and_one_of_each_level() {
    for (label, who, said) in agents() {
        let Some(plan) = plan_of(who, &said) else { continue };
        let levels: Vec<Level> = plan.rows.iter().map(|row| row.level).collect();
        let mut sorted = levels.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(levels, sorted, "{label}: rows by level, no level twice");
    }
}

#[test]
fn a_level_value_of_each_agent_is_its_level_and_the_row_of_it_is_the_one_that_is_on() {
    let labels = [("Claude Code", VendorId::Claude), ("Codex", VendorId::Codex), ("Codex, the newest presets", VendorId::Codex), ("Gemini CLI", VendorId::Gemini)];
    for (label, agent) in labels {
        let who = agents().into_iter().find(|(name, ..)| *name == label).unwrap().1;
        let mut tried = 0;
        for fact in TABLE.iter().filter(|fact| fact.agent == agent) {
            let said = said_in(label, fact.value);
            let footer = footer_of(who, &said);
            // A value that this agent's stand-in does not offer (Codex's newest presets have no `auto`) is not a case of it.
            if !footer.mode.as_ref().is_some_and(|mode| mode.rows.iter().any(|row| row.value == fact.value)) {
                continue;
            }
            tried += 1;
            let plan = access::plan_of(who, &footer, None).unwrap();
            assert_eq!(plan.level, Some(fact.level), "{label}: {} is {:?}", fact.value, fact.level);
            assert_eq!(plan.words, fact.level.word(), "{label}: the chip says the level's word");
            let lit: Vec<&str> = plan.rows.iter().filter(|row| row.current).map(|row| row.value.as_str()).collect();
            assert_eq!(lit, vec![fact.value], "{label}: the one row that is on is the value that is on");
        }
        assert!(tried >= 3, "{label}: the three levels were tried, not {tried}");
    }
}

#[test]
fn a_value_the_table_does_not_know_shows_its_own_words_and_no_level() {
    // Claude's `dontAsk`: the agent's words, no level, and no row of the three is lit.
    let said = with_option(fixtures::claude_code(), "mode", json!("dontAsk"));
    let plan = plan_of("Claude", &said).unwrap();
    assert_eq!((plan.words.as_str(), plan.level), ("Don't Ask", None));
    assert!(plan.rows.iter().all(|row| !row.current), "no level is lit for a value that is none of them: {:?}", plan.rows);
    assert_eq!(plan.rows.len(), 3, "the three levels are still there to choose");
    // Codex's `Auto review` is a judge's: no level either.
    let plan = plan_of("Codex", &fixtures::codex_new()).unwrap();
    assert_eq!((plan.words.as_str(), plan.level), ("Auto review", None));
    // A value that the agent's own list does not have at all (it said one in `currentValue` that it never offered): its name for the mode that is on.
    let said = with_option(fixtures::claude_code(), "mode", json!("mystery"));
    let footer = footer_of("Claude", &said);
    let plan = access::plan_of("Claude", &footer, None).unwrap();
    assert_eq!(plan.level, None);
    assert_eq!(plan.words, footer.mode.as_ref().unwrap().chip, "the agent's own words, whatever they are");
    // An agent the window has no card for gets no level and no plan, and its own list of modes is what the chip opens.
    let plan = plan_of("Mystery Agent", &fixtures::claude_code()).unwrap();
    assert_eq!(plan.level, None);
    assert!(plan.rows.is_empty() && plan.plan.is_none() && plan.own.is_some(), "{plan:?}");
    // The same for an agent that has a plan and no level: the plan is a row of its own list, not a switch beside levels there are none of.
    let plan = plan_of("omp", &fixtures::omp_reasoning()).unwrap();
    assert!(plan.plan.is_none() && plan.own.as_ref().is_some_and(|own| own.rows.iter().any(|row| row.value == "plan")), "{plan:?}");
}

#[test]
fn an_agent_with_no_mode_has_no_access_chip() {
    assert!(plan_of("Pi", &fixtures::pi()).is_none());
    assert!(!access::is_in(&footer_of("Pi", &fixtures::pi())));
    assert!(access::is_in(&footer_of("Claude", &fixtures::claude_code())));
}

#[test]
fn the_plan_is_a_switch_that_goes_back_to_what_the_mode_was() {
    let on = with_option(fixtures::claude_code(), "mode", json!("plan"));
    // On: the chip says the agent's own word (the plan is no level), the switch is on, and off goes to the agent's plain way where nothing is remembered.
    let plan = plan_of("Claude", &on).unwrap();
    let switch = plan.plan.as_ref().unwrap();
    assert!(switch.on && switch.in_mode);
    assert_eq!((plan.words.as_str(), plan.level), ("Plan Mode", None));
    assert_eq!((switch.off_value.as_str(), switch.on_value.as_str()), ("default", "plan"));
    // What was remembered is given back, where it is still one of the agent's values and is not the plan.
    let footer = footer_of("Claude", &on);
    let back = |before: &str| access::plan_of("Claude", &footer, Some(before)).unwrap().plan.unwrap().off_value;
    assert_eq!(back("acceptEdits"), "acceptEdits");
    assert_eq!(back("plan"), "default", "the plan is not what it goes back to");
    assert_eq!(back("no such mode"), "default", "a value the agent no longer has is not given back");
    // Off: pressing sends the plan.
    let off = plan_of("Claude", &fixtures::claude_code()).unwrap();
    let switch = off.plan.unwrap();
    assert!(!switch.on);
    assert_eq!((switch.on_value.as_str(), switch.off_value.as_str()), ("plan", "default"));
    // Codex's newest presets keep the plan in an option of its own, so the level stays on the chip while the plan is on.
    let on = with_option(fixtures::codex_new(), "collaboration_mode", json!("plan"));
    let plan = plan_of("Codex", &on).unwrap();
    let switch = plan.plan.as_ref().unwrap();
    assert!(switch.on && !switch.in_mode);
    assert_eq!((switch.option.as_str(), switch.on_value.as_str(), switch.off_value.as_str()), ("collaboration_mode", "plan", "default"));
    assert_eq!(plan.words, "Auto review", "the level is the mode's, and the plan did not touch it");
}

#[test]
fn the_table_never_says_what_an_agents_own_card_denies() {
    let fits = |level: Level, kind: ModeKind| match level {
        Level::Supervised => matches!(kind, ModeKind::AsksFirst | ModeKind::ReadOnly),
        Level::AutoEdits => kind == ModeKind::EditsOnly,
        Level::Full => kind == ModeKind::FullAccess,
    };
    for fact in TABLE {
        let look = fact.agent.spec().mode_look;
        let kind = look.mode_kind(fact.value).unwrap_or_else(|| panic!("{:?}'s card names no `{}`", fact.agent, fact.value));
        assert!(fits(fact.level, kind), "{:?} {}: the table says {:?}, the card says {kind:?}", fact.agent, fact.value, fact.level);
    }
    for at in PLANS {
        let look = at.agent.spec().mode_look;
        let kind = if at.option == "mode" { look.mode_kind(at.value) } else { look.other_kind(at.option, at.value) };
        assert_eq!(kind, Some(ModeKind::Plan), "{:?}: `{}` of `{}` is a plan by its card", at.agent, at.value, at.option);
    }
    // Every row of the table is for the option `mode`: the table is of the mode's values, which `chat_options::fixtures` carry.
    assert!(TABLE.iter().all(|fact| fact.option == "mode"));
}

#[test]
fn the_words_of_the_levels_are_the_three_that_a_person_reads() {
    let words: Vec<&str> = Level::ALL.iter().map(|level| level.word()).collect();
    assert_eq!(words, ["Supervised", "Auto-accept edits", "Full access"]);
    assert_eq!(Level::Supervised.allows(), "Ask before commands and file changes.");
    assert_eq!(Level::AutoEdits.allows(), "Apply edits, ask before other actions.");
    assert_eq!(Level::Full.allows(), "Run commands and edits without asking.");
    assert_eq!(access::PLAN_WORDS, "Explore and propose a plan before changing anything.");
}

// ---- the ring

#[test]
fn the_ring_is_grey_to_75_warn_from_75_and_danger_from_90() {
    assert_eq!((RING_FROM, RING_DANGER), (75, 90));
    for (percent, tone) in [(0, RingTone::Calm), (12, RingTone::Calm), (74, RingTone::Calm), (75, RingTone::Warn), (89, RingTone::Warn), (90, RingTone::Danger), (100, RingTone::Danger), (140, RingTone::Danger)] {
        assert_eq!(calm::ring_tone(percent), tone, "{percent} per cent");
    }
}

#[test]
fn the_tip_of_the_ring_says_how_much_of_how_much() {
    let usage = Usage { used: 24_000, size: 200_000, cost: None };
    assert_eq!(usage.tip_words().as_deref(), Some("Context 12% used (24k of 200k)"));
    let full = Usage { used: 190_000, size: 200_000, cost: Some(Cost { amount: 0.31, currency: "USD".into() }) };
    assert_eq!(full.tip_words().as_deref(), Some("Context 95% used (190k of 200k)"));
    // Where the agent says what it cost and not how big its window is, there is no context to say.
    assert_eq!(Usage { used: 5, size: 0, cost: Some(Cost { amount: 0.31, currency: "USD".into() }) }.tip_words(), None);
}

fn used(percent: u64) -> Usage {
    Usage { used: percent * 1_000, size: 100_000, cost: None }
}

#[test]
fn the_ring_is_always_in_the_bar_where_the_agent_says_its_context_and_nowhere_else() {
    for (label, who, said) in agents() {
        let footer = footer_of(who, &said);
        for percent in [0, 12, 74, 75, 95] {
            let usage = used(percent);
            let calm = calm::plan(&Facts { footer: &footer, usage: Some(&usage), left: None, door: None, plugins: &[], foot_behind: &[] });
            assert!(calm.has(Slot::Ring), "{label} at {percent}%: the ring stands");
        }
        let calm = calm::plan(&Facts { footer: &footer, usage: None, left: None, door: None, plugins: &[], foot_behind: &[] });
        assert!(!calm.has(Slot::Ring), "{label}: the agent says nothing of its context, so no ring");
        // What it cost, with no window size, is no context but it is the words of the ring's own button (`cursor::usage_ring`): the menu of the model has no row for the cost since the
        // owner's A870, so the ring stands for every agent that says one, and no agent loses the cost with the row.
        let cost_only = Usage { used: 5, size: 0, cost: Some(Cost { amount: 0.3, currency: "USD".into() }) };
        let calm = calm::plan(&Facts { footer: &footer, usage: Some(&cost_only), left: None, door: None, plugins: &[], foot_behind: &[] });
        assert!(calm.has(Slot::Ring), "{label}: a cost with no window is the words of the ring, so the ring stands for it");
    }
}

#[test]
fn the_access_chip_is_always_in_the_bar_for_an_agent_with_a_mode() {
    for (label, who, said) in agents() {
        let footer = footer_of(who, &said);
        let calm = calm::plan(&Facts { footer: &footer, usage: None, left: None, door: None, plugins: &[], foot_behind: &[] });
        assert_eq!(calm.has(Slot::Mode), footer.mode.is_some(), "{label}");
        // MENDED for the owner's A933d: the row of the model's menu under the second hairline said the mode a second time while the chip stood in the foot line, so it is only where
        // that line has no room for the chip (`behind`), and nothing has lost its way (`tests/mode_in_foot.rs` has the whole rule).
        assert!(!calm.lower.contains(&calm::Lower::Mode), "{label}: the chip is in the foot line, so the row of the mode in the model's menu is gone");
        let cramped = calm::plan(&Facts { footer: &footer, usage: None, left: None, door: None, plugins: &[], foot_behind: &[Slot::Mode] });
        assert_eq!(cramped.lower.contains(&calm::Lower::Mode), footer.mode.is_some() && footer.model.is_some(), "{label}: where the chip has no room, the row of the mode in the model's menu is the way to it");
    }
}

// ---- the chain

fn here(path: &str) -> ChainFacts<'static> {
    let path: &'static str = Box::leak(path.to_string().into_boxed_str());
    ChainFacts { path, computer: None, this_mac: "MacBook Roman", now: None, pull_request: None, unworked: false }
}

fn on(branch: &str) -> WhereNow {
    WhereNow { branch: Some(branch.to_string()), worktree: false }
}

#[test]
fn the_chain_is_folder_then_branch_with_the_computer_first_where_the_thread_runs_on_another() {
    let now = on("feature/chain");
    let facts = ChainFacts { now: Some(&now), ..here("~/work/alpha") };
    let made = chain(&facts).unwrap();
    assert_eq!(made.words(), "alpha > feature/chain");
    assert!(made.opens);
    let far = ChainFacts { computer: Some("build-box"), ..facts };
    assert_eq!(chain(&far).unwrap().words(), "build-box > alpha > feature/chain");
    // The tip: the whole path first, then where it runs and the branch as it is called.
    assert_eq!(made.path, "~/work/alpha");
    assert_eq!(made.more, "On MacBook Roman \u{b7} Branch feature/chain");
    assert!(chain(&far).unwrap().more.starts_with("On build-box"));
}

#[test]
fn a_worktree_says_worktree_where_the_branch_is_and_a_folder_with_no_branch_has_no_third_part() {
    let now = WhereNow { branch: Some("cursio/fix-parser".into()), worktree: true };
    let made = chain(&ChainFacts { now: Some(&now), ..here("~/work/alpha-fix") }).unwrap();
    assert_eq!(made.third, Some(Third::Worktree));
    assert_eq!(made.words(), "alpha-fix > Worktree");
    assert!(made.more.contains("Worktree on cursio/fix-parser"), "the tip has the branch: {}", made.more);
    let plain = chain(&here("~/notes")).unwrap();
    assert_eq!((plain.third.clone(), plain.words().as_str(), plain.opens), (None, "notes", false), "no repository: a label with the folder alone");
    let none = WhereNow::default();
    assert_eq!(chain(&ChainFacts { now: Some(&none), ..here("~/notes") }).unwrap().third, None);
}

#[test]
fn the_pull_request_is_the_dot_and_the_second_line_of_the_tip() {
    let now = on("feature/chain");
    let pull_request = BranchChip { words: "#13 \u{b7} 2 checks running".into(), tone: Some(BranchTone::Waiting) };
    let made = chain(&ChainFacts { now: Some(&now), pull_request: Some(&pull_request), ..here("~/work/alpha") }).unwrap();
    assert_eq!(made.tone, Some(BranchTone::Waiting));
    assert!(made.more.ends_with("#13 \u{b7} 2 checks running"), "{}", made.more);
    assert_eq!(chain(&ChainFacts { now: Some(&now), ..here("~/work/alpha") }).unwrap().tone, None);
}

#[test]
fn a_thread_that_works_in_no_folder_has_no_chain() {
    assert!(chain(&here("")).is_none());
    assert!(chain(&here("   ")).is_none());
}

#[test]
fn the_parts_are_cut_between_whole_clusters_and_the_tip_has_all_of_them() {
    let long = "x".repeat(200);
    let now = on(&long);
    let made = chain(&ChainFacts { now: Some(&now), computer: Some(&"c".repeat(60)), ..here(&format!("~/work/{}", "f".repeat(80))) }).unwrap();
    for part in [made.computer.as_deref().unwrap(), made.folder.as_str(), match made.third.as_ref().unwrap() { Third::Branch(branch) => branch.as_str(), Third::Worktree => unreachable!() }] {
        assert!(part.chars().count() <= 32 && part.ends_with('\u{2026}'), "{part}");
    }
    assert!(made.more.contains(&long), "the tip has the whole branch");
    // A name of emoji and of letters with their accents is cut at a cluster, never in the middle of one: what is left, but for the ellipsis, is whole units of it.
    let (family, accent) = ("\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "e\u{301}");
    let now = on(&family.repeat(40));
    let made = chain(&ChainFacts { now: Some(&now), ..here(&format!("~/work/{}", accent.repeat(30))) }).unwrap();
    let whole = |part: &str, unit: &str| {
        let body = part.strip_suffix('\u{2026}').unwrap_or_else(|| panic!("{part:?} was cut and says so"));
        !body.is_empty() && body.replace(unit, "").is_empty()
    };
    let Some(Third::Branch(branch)) = made.third.as_ref() else { panic!("a branch: {made:?}") };
    assert!(whole(&made.folder, accent), "the folder is whole letters with their accents: {:?}", made.folder);
    assert!(whole(branch, family), "the branch is whole families: {branch:?}");
}

/// Mended to the new fact (build305, the owner's A910, way C: an empty Thread and one with messages are one look): the chain stands at EVERY width, from the least pane up, and shrinks
/// from the right in a narrow foot line and never goes (design57 had it from 420 points, and the row over the field stood under that). Held here: `branch_chip::CHAIN_FROM` is 0.
#[test]
fn the_chain_is_there_at_every_width_and_the_row_over_the_field_is_not_what_says_the_folder_under_420() {
    assert!(stands(0.0) && stands(200.0) && stands(300.0) && stands(419.0) && stands(420.0) && stands(700.0) && stands(1_100.0));
}

// ---- the foot as data: what stands in the bar at 420, 700 and 1,100 points

/// The bar's width in a pane `pane` wide: the margin of the column on both sides, at most the column, and what the card keeps at each side of its controls.
fn bar_in(pane: f32) -> f32 {
    (pane - 2.0 * S4).min(COLUMN) - 2.0 * field::SIDE_CONTROLS
}

/// How wide a control is as wide as its words, counted as a chip is (its room at the sides, its picture, a caret, and the letters at 6.4 points each).
fn width_of(words: &str, picture: bool, caret: bool) -> f32 {
    2.0 * 8.0 + words.chars().count() as f32 * 6.4 + if picture { 16.0 } else { 0.0 } + if caret { 14.0 } else { 0.0 }
}

/// The plan of the bar for one agent in a pane `pane` wide with the chain of `chain_width` points where the pane has one.
fn foot(who: &str, footer: &Footer, usage: Option<&Usage>, pane: f32, chain_width: f32) -> slots::Plan {
    let calm = calm::plan(&Facts { footer, usage, left: None, door: None, plugins: &[], foot_behind: &[] });
    let mut items = vec![Item { slot: Slot::Attach, width: slots::HEIGHT }, Item { slot: Slot::Voice, width: slots::HEIGHT }, Item { slot: Slot::Send, width: slots::HEIGHT }];
    for slot in &calm.bar {
        let width = match slot {
            Slot::Model => width_of(&footer.model.as_ref().map_or_else(String::new, |model| model.chip.clone()), false, true) + 40.0,
            Slot::Mode => width_of(&access::plan_of(who, footer, None).map_or_else(String::new, |plan| plan.words), true, true),
            Slot::Ring => slots::HEIGHT,
            Slot::Other(place) => width_of(footer.others[*place].chip.as_deref().unwrap_or(""), false, true),
            other => panic!("a slot the foot has no width for: {other:?}"),
        };
        items.push(Item { slot: *slot, width });
    }
    if stands(pane) {
        items.push(Item { slot: Slot::Where, width: chain_width });
    }
    slots::plan_with_bare(bar_in(pane), &items, None)
}

#[test]
fn the_foot_at_420_700_and_1100_points_for_every_agent() {
    let usage = used(12);
    for (label, who, said) in agents() {
        let footer = footer_of(who, &said);
        for pane in [420.0, 700.0, 1_100.0] {
            let plan = foot(who, &footer, Some(&usage), pane, 150.0);
            let shown = plan.shown();
            // The model and the send are never given up, whatever the width.
            assert!(shown.contains(&Slot::Send), "{label} at {pane}: {shown:?}");
            assert!(shown.contains(&Slot::Model), "{label} at {pane}: {shown:?}");
            // The chain is the least of the controls: it stands only where all the others do, and it is never behind the overflow.
            assert!(!plan.behind.contains(&Slot::Where), "{label} at {pane}: the chain is never behind the overflow");
            if shown.contains(&Slot::Where) {
                assert!(plan.behind.is_empty(), "{label} at {pane}: the chain took the room of a control: {plan:?}");
                assert!(pane >= 420.0);
            }
            if pane == 420.0 {
                assert!(!shown.contains(&Slot::Where) || plan.chain.is_some(), "{label}: at 420 the chain is cut to what is left or not there");
            }
            if pane >= 700.0 {
                assert!(shown.contains(&Slot::Where), "{label} at {pane}: the chain stands: {plan:?}");
                assert_eq!(shown.contains(&Slot::Mode), footer.mode.is_some(), "{label} at {pane}: the access chip stands");
                assert!(shown.contains(&Slot::Ring), "{label} at {pane}: the ring stands");
                assert!(plan.behind.is_empty(), "{label} at {pane}: nothing is behind the overflow: {:?}", plan.behind);
            }
            // The order of the bar: the `+`, the chain, the model, the access, then the ring, the voice and the send at the right.
            let order: Vec<Slot> = shown.iter().copied().filter(|slot| !matches!(slot, Slot::More)).collect();
            let mut sorted = order.clone();
            sorted.sort();
            assert_eq!(order, sorted, "{label} at {pane}");
            if let (Some(chain_at), Some(model_at)) = (order.iter().position(|slot| *slot == Slot::Where), order.iter().position(|slot| *slot == Slot::Model)) {
                assert_eq!(order[0], Slot::Attach, "{label} at {pane}");
                assert!(chain_at == 1 && chain_at < model_at, "{label} at {pane}: the chain is right after the `+`: {order:?}");
            }
        }
    }
}

#[test]
fn a_long_chain_is_cut_to_what_the_others_leave_and_not_under_its_least() {
    let footer = footer_of("Claude", &fixtures::claude_code());
    let usage = used(12);
    let wide = foot("Claude", &footer, Some(&usage), 900.0, 700.0);
    let cut = wide.chain.expect("a chain of 700 points is cut in a bar of 900");
    assert!((slots::WHERE_LEAST..700.0).contains(&cut), "{cut}");
    // The room it is given is exactly what the others leave, so the row never overflows.
    let bar = bar_in(900.0);
    let none = foot("Claude", &footer, Some(&usage), 419.0, 700.0);
    assert!(!none.shown().contains(&Slot::Where));
    assert!(bar > cut);
}

// ---- the access chip with its picture alone

/// What a Thread of an agent with a mode has in its bar: the `+`, the model, the access chip (`whole` points wide with its words), the ring, the voice and the send.
fn the_controls(whole: f32) -> Vec<Item> {
    vec![
        Item { slot: Slot::Attach, width: slots::HEIGHT },
        Item { slot: Slot::Model, width: 185.0 },
        Item { slot: Slot::Mode, width: whole },
        Item { slot: Slot::Ring, width: slots::HEIGHT },
        Item { slot: Slot::Voice, width: slots::HEIGHT },
        Item { slot: Slot::Send, width: slots::HEIGHT },
    ]
}

/// What the bar draws in `width` points: whether the access chip is the picture alone (`small` points wide), and the plan that follows.
fn drawn_in(width: f32, whole: f32, small: f32) -> (bool, slots::Plan) {
    let items = the_controls(whole);
    let narrow = slots::compact_helps(width, &items, small, None);
    let planned: Vec<Item> = items.iter().map(|item| Item { slot: item.slot, width: if narrow && item.slot == Slot::Mode { small } else { item.width } }).collect();
    (narrow, slots::plan_with_bare(width, &planned, None))
}

/// The controls a plan keeps in the bar, not counting the overflow, the chain or the chip of the plan that is left.
fn kept(plan: &slots::Plan) -> Vec<Slot> {
    plan.shown().into_iter().filter(|slot| !matches!(slot, Slot::More | Slot::Where | Slot::Left)).collect()
}

#[test]
fn the_access_chip_is_the_picture_alone_only_where_that_keeps_more_of_the_bar() {
    let (whole, small) = (112.0, 42.0);
    // The room of every control with the words of the access, and with its picture alone: the six controls and the five gaps between them.
    // Mended to the new fact: the round controls are `slots::HEIGHT` wide (24; they were the 28 that stood here).
    let need = |access: f32| slots::HEIGHT * 4.0 + 185.0 + access + slots::GAP * 5.0;
    let (narrow, plan) = drawn_in(need(whole) + 1.0, whole, small);
    assert!(!narrow && plan.behind.is_empty() && kept(&plan).len() == 6, "room for every word: the chip is whole: {plan:?}");
    let (narrow, plan) = drawn_in(need(whole) - 1.0, whole, small);
    assert!(narrow && plan.behind.is_empty() && kept(&plan).len() == 6, "room for every picture and not for every word: the picture alone and nothing lost: {plan:?}");
    let (narrow, plan) = drawn_in(need(small) - 1.0, whole, small);
    assert!(narrow && kept(&plan).contains(&Slot::Mode), "room for the picture and not for the ring and the voice too: the picture stays: {plan:?}");
    assert!(plan.behind.contains(&Slot::Ring) && plan.behind.contains(&Slot::Voice), "the others are behind the overflow: {plan:?}");
    let (narrow, plan) = drawn_in(need(small) - 40.0, whole, small);
    assert!(!narrow && !kept(&plan).contains(&Slot::Mode), "no room for the picture: the access is behind the overflow: {plan:?}");
    assert!(kept(&plan).contains(&Slot::Send) && kept(&plan).contains(&Slot::Model));
}

#[test]
fn a_bar_that_is_widened_never_has_fewer_controls_and_never_a_chip_that_says_less_than_it_could() {
    let (whole, small) = (112.0, 42.0);
    let mut before: Option<(f32, Vec<Slot>, bool)> = None;
    // From a bar that cannot hold the model to one that holds everything, a point at a time.
    for step in 0..=420 {
        let width = 200.0 + step as f32;
        let (narrow, plan) = drawn_in(width, whole, small);
        let now = kept(&plan);
        if let Some((was, held, was_narrow)) = &before {
            assert!(held.iter().all(|slot| now.contains(slot)), "{was} -> {width}: a control was lost by widening the bar: {held:?} -> {now:?}");
            // The words are given back only when nothing is lost by it: the same controls stand when the chip turns from the picture to its words.
            if *was_narrow && !narrow {
                assert_eq!(held, &now, "{was} -> {width}: the chip turned whole and the controls changed");
            }
        }
        before = Some((width, now, narrow));
    }
    // In a bar that holds all of it the words are on.
    assert!(!before.is_some_and(|(_, _, narrow)| narrow));
}

#[test]
fn a_bar_with_no_access_chip_and_a_chip_that_is_no_narrower_have_nothing_to_say_small() {
    let without: Vec<Item> = the_controls(112.0).into_iter().filter(|item| item.slot != Slot::Mode).collect();
    assert!(!slots::compact_helps(300.0, &without, 42.0, None));
    assert!(!slots::compact_helps(300.0, &the_controls(40.0), 42.0, None), "a picture that is not narrower than the words saves nothing");
}

// ---- the line that says the branch is not the folder's

#[test]
fn the_notice_is_due_only_where_the_threads_branch_is_not_the_folders() {
    let main = on("main");
    assert_eq!(notice(Some("main"), Some(&main)), None, "the same branch: nothing to say");
    let said = notice(Some("feature/x"), Some(&main)).unwrap();
    assert_eq!((said.from.as_str(), said.to.as_str()), ("feature/x", "main"));
    assert_eq!(said.words(), "Sending a message will move this Thread to main");
    assert_eq!(said.code(), "feature/x -> main");
    // No source, no repository, nothing remembered yet: nothing.
    assert_eq!(notice(Some("feature/x"), None), None);
    assert_eq!(notice(Some("feature/x"), Some(&WhereNow::default())), None);
    assert_eq!(notice(None, Some(&main)), None);
    // A Worktree has its own branch that nobody switches under it.
    let tree = WhereNow { branch: Some("cursio/fix".into()), worktree: true };
    assert_eq!(notice(Some("main"), Some(&tree)), None);
}

#[test]
fn the_notice_survives_the_names_that_are_hostile() {
    // A detached HEAD is the first letters of a commit: a name like any other.
    let detached = on("0123456");
    assert_eq!(notice(Some("main"), Some(&detached)).unwrap().to, "0123456");
    assert_eq!(notice(Some("0123456"), Some(&on("main"))).unwrap().code(), "0123456 -> main");
    // Two hundred letters, and a name of emoji: cut between clusters, the whole of it is the Branch view's.
    let long = "y".repeat(200);
    let said = notice(Some("main"), Some(&on(&long))).unwrap();
    assert!(said.words().chars().count() < 100 && said.code().chars().count() < 100, "{} / {}", said.words(), said.code());
    assert!(said.words().contains('\u{2026}'));
    let emoji = "\u{1f9d1}\u{200d}\u{1f4bb}".repeat(60);
    let said = notice(Some(&emoji), Some(&on("main"))).unwrap();
    assert!(said.code().chars().count() < 100);
    assert_eq!(notice(Some("main"), Some(&on("  "))), None, "a blank name is no branch");
}

#[test]
fn the_thread_records_its_branch_and_follows_its_agent_and_its_own_messages() {
    let (main, other) = (on("main"), on("feature/x"));
    let mut record = Record::default();
    // The first sight takes the branch: nothing differs.
    record.see("~/work/alpha", Some(&main), false, 0);
    assert_eq!(record.branch(), Some("main"));
    assert_eq!(notice(record.branch(), Some(&main)), None);
    // Somebody switched the folder while the Thread stood still: it differs, and it goes on differing frame after frame.
    for _ in 0..3 {
        record.see("~/work/alpha", Some(&other), false, 0);
        assert_eq!(record.branch(), Some("main"));
        assert!(notice(record.branch(), Some(&other)).is_some());
    }
    // A message was sent: the Thread moved, so it is on the folder's branch and the line goes.
    record.see("~/work/alpha", Some(&other), false, 1);
    assert_eq!(record.branch(), Some("feature/x"));
    assert_eq!(notice(record.branch(), Some(&other)), None);
    // The agent switched the branch itself while it worked: it follows, and says nothing.
    record.see("~/work/alpha", Some(&main), true, 1);
    assert_eq!(record.branch(), Some("main"));
    assert_eq!(notice(record.branch(), Some(&main)), None);
    // Another folder is a new Thread's start; no repository, or a Worktree, forgets the branch (and it is taken again at the next sight).
    record.see("~/work/beta", Some(&other), false, 1);
    assert_eq!(record.branch(), Some("feature/x"));
    record.see("~/work/beta", Some(&WhereNow::default()), false, 1);
    assert_eq!(record.branch(), None);
    record.see("~/work/beta", Some(&WhereNow { branch: Some("cursio/t".into()), worktree: true }), false, 1);
    assert_eq!(record.branch(), None);
    record.see("~/work/beta", None, false, 1);
    assert_eq!(record.branch(), None);
}
