//! When the mode leaves a mark on the chip of the model (the owner's A1399), as data with no window: the mode that the agent begins in leaves nothing, a mode that a person chose leaves a
//! quiet mark, one that lets the agent do what it likes a warm one, and the mark is gone when the mode is set back. The omp approval mode, which the window reads from omp's own config, is
//! the same rule. Every agent of `chat_options::fixtures` that has a mode is here.

use super::form_calm_rule::{agents, footer_of, with_option};
use crate::chat_ui::access::{self, Mark};
use crate::chat_ui::cards::ModeTone;
use crate::chat_ui::omp_approval;
use crate::testkit::chat_options::fixtures;
use serde_json::{Value, json};

/// The mark that the chip of the model wears for an agent called `who` that said `said`, none where it has no mode or the mode is the one it begins in.
fn mark(who: &str, said: &Value) -> Option<Mark> {
    let footer = footer_of(who, said);
    let plan = access::plan_of(who, &footer, None)?;
    access::mark_of(who, &plan, footer.mode.as_ref()?)
}

#[test]
fn an_agent_in_the_mode_that_it_begins_in_leaves_no_mark_whichever_agent_it_is() {
    for (case, who, said) in agents() {
        assert_eq!(mark(who, &said), None, "{case}: the mode the fixture begins in leaves nothing on the chip");
    }
}

#[test]
fn a_mode_that_a_person_chose_leaves_a_quiet_mark_and_one_that_asks_about_nothing_a_warm_one() {
    let claude = |value: &str| mark("Claude", &with_option(fixtures::claude_code(), "mode", json!(value)));
    let plan = claude("plan").expect("Plan is a mark");
    assert_eq!(plan.tone, ModeTone::Quiet, "a plan is no warning");
    assert!(plan.picture.is_some(), "and it has a picture of what it is");
    assert_eq!(claude("acceptEdits").map(|mark| mark.tone), Some(ModeTone::Quiet), "edits that go through are a mark, quiet");
    assert_eq!(claude("bypassPermissions").map(|mark| mark.tone), Some(ModeTone::Free), "the mode that asks about nothing is the one that is warm");
    let codex = |value: &str| mark("Codex", &with_option(fixtures::codex(), "mode", json!(value)));
    assert_eq!(codex("full-access").map(|mark| mark.tone), Some(ModeTone::Free));
    assert_eq!(codex("read-only").map(|mark| mark.tone), Some(ModeTone::Quiet));
    assert_eq!(codex("auto"), None, "the preset that Codex begins in is no mark");
}

#[test]
fn the_mark_is_gone_when_the_mode_is_set_back() {
    let begins = with_option(fixtures::claude_code(), "mode", json!("default"));
    assert_eq!(mark("Claude", &begins), None);
    let planning = with_option(fixtures::claude_code(), "mode", json!("plan"));
    assert!(mark("Claude", &planning).is_some());
    assert_eq!(mark("Claude", &with_option(planning, "mode", json!("default"))), None, "put back, it leaves nothing");
}

#[test]
fn an_agent_that_has_no_mode_has_no_mark_and_no_row_of_one() {
    let pi = fixtures::pi();
    let footer = footer_of("Pi", &pi);
    assert!(footer.mode.is_none(), "pi has no mode in the fixture");
    assert_eq!(mark("Pi", &pi), None);
}

#[test]
fn the_approval_mode_of_omp_leaves_a_mark_unless_it_is_the_one_omp_begins_in() {
    let omp = fixtures::omp_non_reasoning();
    let mark_of_approval = |value: &str| {
        let mut footer = footer_of("omp", &omp);
        footer.mode = Some(omp_approval::control(value));
        let plan = access::plan_of("omp", &footer, None)?;
        access::mark_of("omp", &plan, footer.mode.as_ref()?)
    };
    assert_eq!(mark_of_approval("yolo"), None, "omp asks about nothing until it is told to: that is its start and no mark");
    assert_eq!(mark_of_approval("always-ask").map(|mark| mark.tone), Some(ModeTone::Quiet), "a person who asked it to ask first sees that on the chip");
    assert_eq!(mark_of_approval("write").map(|mark| mark.tone), Some(ModeTone::Quiet));
}
