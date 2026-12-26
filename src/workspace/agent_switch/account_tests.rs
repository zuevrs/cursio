use super::return_trip;
use crate::{accounts, sessions::Product, testkit};

#[test]
fn returning_to_an_agent_uses_the_project_session_store() {
    // A vendor override takes priority over both scratch profiles.
    if crate::vendors::claude::SPEC.config_env_vars.iter().any(|name| std::env::var_os(name).is_some()) {
        return;
    }
    let dir = testkit::scratch::fresh("switch-agent-session");
    let _home = testkit::home::ThrowawayHome::new("switch-agent-session-home");
    let _store = testkit::accounts::accounts_dir_for_test(&dir);
    let _disk = super::super::carry_on::disk_looked_at_in_test();
    let project = dir.join("work");
    std::fs::create_dir_all(&project).unwrap();
    let now = 1_790_000_000;
    for name in ["alpha", "beta"] {
        accounts::add_in(&dir, Product::Claude, name, now).unwrap();
        let store = accounts::profile_dir_in(&dir, Product::Claude, name).join("projects").join("-app");
        std::fs::create_dir_all(&store).unwrap();
        std::fs::write(store.join(format!("of-{name}.jsonl")), "{}\n").unwrap();
    }
    accounts::use_profile_in(&dir, Product::Claude, "alpha", now).unwrap();
    let found = |session| return_trip::file_is_there("Claude Code", session, Some(&project));
    assert!(found("of-alpha"));
    accounts::use_for_project_in(&dir, Product::Claude, &project, Some("beta")).unwrap();
    assert!(!found("of-alpha"));
    assert!(found("of-beta"));
    accounts::use_for_project_in(&dir, Product::Claude, &project, None).unwrap();
    assert!(found("of-alpha"));
    assert!(!found("of-beta"));
}
