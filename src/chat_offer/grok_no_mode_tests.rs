//! A Thread of Grok Build whose `session/new` lists the model and no mode (Grok 1.0.x: `src/vendors/traces/grok/grok_helper.jsonl`; the table `vendors::thread_caps` says `no` for its plan cells
//! from that start). The Thread offers no `/plan` of its own and no Mode to change, and `/plan` typed there says in one line that there is no plan mode to switch: it never promises a chip or a
//! plan that the wire does not give. Where a Grok program lists a mode that plans (2.x, `--permission-mode plan`), `/plan` is the window's own, as it is for any agent that says it.

use super::*;
use crate::chat::{Choose, Setting};

fn setting(id: &str, category: &str, current: &str, choices: &[(&str, &str)]) -> Setting {
    Setting {
        id: id.into(),
        name: id.into(),
        category: category.into(),
        current: current.into(),
        choices: choices.iter().map(|(value, name)| Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }).collect(),
        note: String::new(),
    }
}

fn model() -> Setting {
    setting("model", "model", "grok-build", &[("grok-build", "Grok Build")])
}

fn mode() -> Setting {
    setting("mode", "mode", "default", &[("default", "Default"), ("plan", "Plan")])
}

fn thread_of(settings: Vec<Setting>) -> Talk {
    Talk { who: "Grok Build".into(), ready: true, settings, commands: Vec::new(), last_user: Some(1), working: false, screen: true, git: false, side: false }
}

#[test]
fn a_thread_of_grok_that_lists_the_model_alone_has_no_plan_to_switch_and_no_mode_to_change() {
    let talk = thread_of(vec![model()]);
    assert_eq!(said(&talk, &[], "/plan"), Said::Cannot("Grok Build has no plan mode to switch.".to_string()));
    assert!(!builtins(&talk).contains(&Builtin::Plan), "there is no switch for it");
    assert!(offers(&talk, &[], "pl", 40).iter().all(|row| !matches!(row, Offer::Builtin(own) if own.which == Builtin::Plan)), "and no row of the list");
    assert!(chat_options::footer(&talk.who, &talk.settings).mode.is_none(), "and no Mode, so no chip and no row of it");
}

#[test]
fn a_grok_that_lists_a_mode_that_plans_has_the_windows_own_plan() {
    let talk = thread_of(vec![model(), mode()]);
    assert_eq!(said(&talk, &[], "/plan"), Said::Own(Builtin::Plan, String::new()));
    assert!(chat_options::footer(&talk.who, &talk.settings).mode.is_some());
}
