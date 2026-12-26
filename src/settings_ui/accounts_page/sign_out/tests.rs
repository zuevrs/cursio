//! What a press of `Sign out` does for each agent that has accounts (`plan_for`), as data: no window, no agent.

use super::*;
use std::path::Path;

fn plan(product: Product) -> Plan {
    plan_for(crate::os_shell::typed_form(), product, Path::new("/profiles/work")).expect("a way to sign out")
}

fn line_of(plan: &Plan) -> &str {
    match plan {
        Plan::Ask { typed } | Plan::Type(typed) => &typed.line,
    }
}

#[test]
fn the_agents_that_say_logout_in_their_protocol_are_asked_with_the_line_of_their_own_program_ready_for_where_they_do_not() {
    for (name, line) in [("Claude Code", "claude auth logout"), ("Codex", "codex logout")] {
        let product = accounts::PRODUCTS.iter().copied().find(|product| product.name() == name).expect(name);
        let plan = plan(product);
        assert!(matches!(plan, Plan::Ask { .. }), "{name}: {plan:?}");
        let typed = line_of(&plan);
        assert!(typed.contains(line) && typed.contains(accounts::env_var(product).expect("a variable")) && typed.contains("/profiles/work"), "{name}: {typed}");
    }
}

#[test]
fn the_agents_that_sign_out_on_their_own_screen_or_with_a_line_are_typed_in_a_new_tab_and_never_asked() {
    for (name, program, then) in [("Cursor Agent", "cursor-agent", "/logout"), ("omp", "omp", "/logout"), ("OpenCode", "opencode auth logout", "Return")] {
        let product = accounts::PRODUCTS.iter().copied().find(|product| product.name() == name).expect(name);
        let plan = plan(product);
        let Plan::Type(tab) = &plan else { panic!("{name}: {plan:?}") };
        assert!(tab.line.contains(program) && tab.line.contains("/profiles/work"), "{name}: {}", tab.line);
        assert!(tab.then.contains(then), "{name}: {}", tab.then);
    }
}

/// S09: pi's card names the variable of its folder, so `Sign out` is planned for pi by the same code as for the others: its own screen, behind that variable, with `/logout` typed there. The store lists pi
/// among its agents (`accounts::PRODUCTS`, after omp) and the Accounts page reads that list, so an account of pi is listed to carry the button. Mended to the new fact: this test said that no account of
/// pi was listed, and the last line of it pinned that the list had no pi.
#[test]
fn pi_signs_out_on_its_own_screen_behind_the_variable_of_its_folder_and_its_accounts_are_listed_to_carry_the_button() {
    let plan = plan(Product::Pi);
    let Plan::Type(tab) = &plan else { panic!("{plan:?}") };
    assert!(tab.line.contains(accounts::env_var(Product::Pi).expect("a variable")) && tab.line.contains("/profiles/work") && tab.line.trim_end().ends_with(" pi"), "{}", tab.line);
    assert!(tab.then.contains("/logout"), "{}", tab.then);
    assert!(accounts::PRODUCTS.contains(&Product::Pi), "the page reads the list of the store, so an account of pi has a row to put `Sign out` on");
}

#[test]
fn the_button_says_sign_out_until_the_agent_is_being_asked_and_each_step_has_its_own_line() {
    assert_eq!(button_words(None), button_words(Some(&Step::Sure)), "the button keeps its words until the agent is being asked");
    let (words, failed) = words(&Step::Sure, "Codex", "work");
    assert!(words.contains("work") && words.contains("Codex") && !failed, "{words}");
    let step = Step::Said { words: "It could not be asked".to_string(), failed: true };
    let (words, failed) = super::words(&step, "Codex", "work");
    assert!(words.contains("could not") && failed);
    assert_eq!(step.word(), "failed");
    assert_eq!(Step::Sure.word(), "sure");
}

#[test]
fn fallback_never_displays_agent_output_or_the_shell_line() {
    let tab = Tab { line: "private-launch-data".into(), then: "continue".into() };
    for text in [failed("Agent", "work", "private-reply", &tab), not_asked("private-error", &tab)] {
        assert!(!text.contains("private-"));
    }
}
