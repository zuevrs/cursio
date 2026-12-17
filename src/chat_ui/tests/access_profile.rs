//! What the chip and the menu of the access say when the agent lists a permission profile as a value of its mode (Codex's adapter 2.16.1 words each profile of the person's config as a mode of its own,
//! `permission-profile:<name>`): the profile that is on is said in the agent's own title for it and no level is made up for it (the table has no row for it), it stays a value of the menu under the levels, and a
//! mode that the agent says no value of is `Unknown` in the chip, never a word that the agent did not say.

use crate::chat::{Choose, Setting};
use crate::chat_options;
use crate::chat_ui::access::{self, Plan};

const PROFILE: &str = "permission-profile:review";

fn choice(value: &str, name: &str) -> Choose {
    Choose { value: value.into(), name: name.into(), note: String::new(), group: String::new() }
}

/// The mode of Codex's newest adapter with the profile `review` among its values, and `current` on.
fn mode(current: &str) -> Setting {
    let choices = vec![
        choice("read-only", "Read-only"),
        choice("workspace-write", "Workspace access"),
        choice("agent", "Auto review"),
        choice("agent-full-access", "Full access"),
        choice(PROFILE, "review"),
    ];
    Setting { id: "mode".into(), name: "Mode".into(), category: "mode".into(), current: current.into(), choices, note: String::new() }
}

fn plan_of(setting: Setting) -> Plan {
    let footer = chat_options::footer_in("Codex", &[setting], None);
    access::plan_of("Codex", &footer, None).expect("an agent with a mode has the chip of the access")
}

#[test]
fn a_profile_that_is_on_is_said_by_the_agents_own_title_and_has_no_level_made_up_for_it() {
    let plan = plan_of(mode(PROFILE));
    assert_eq!(plan.words, "review", "the chip says what the agent calls it");
    assert_eq!(plan.level, None, "the table has no row for it, so no level is said");
    assert_eq!(plan.current, PROFILE);
    assert!(plan.rows.iter().all(|row| row.value != PROFILE), "no row of the levels is the profile: {:?}", plan.rows);
    assert!(plan.others.iter().any(|row| row.value == PROFILE && row.title == "review" && row.current), "it is a value of the menu, as the agent worded it: {:?}", plan.others);
}

#[test]
fn a_profile_that_is_not_on_is_a_value_of_the_menu_and_the_level_that_is_on_is_not_moved_to_it() {
    let plan = plan_of(mode("workspace-write"));
    assert_eq!(plan.current, "workspace-write");
    assert!(plan.others.iter().any(|row| row.value == PROFILE && !row.current), "{:?}", plan.others);
    assert!(plan.rows.iter().all(|row| row.value != PROFILE));
}

#[test]
fn a_mode_with_no_value_that_is_on_is_unknown_in_the_chip_and_a_value_that_is_not_listed_is_the_agents_own_word() {
    let plan = plan_of(mode(""));
    assert_eq!((plan.words.as_str(), plan.level), ("Unknown", None), "{plan:?}");
    let plan = plan_of(mode("p:gone"));
    assert_eq!((plan.words.as_str(), plan.level), ("p:gone", None), "the word that the agent said, and no level for it: {plan:?}");
}
