//! The key `limit_go_on` (`build137`, t3): a Thread that stopped at its agent's limit says `continue` to itself when the limit resets. Off unless
//! the file says on; a key at the top of the file (beside `agents_may_focus`, not in a table); what the switch of the Notifications page writes;
//! told in the template and in `docs/REFERENCE.md`.

use super::*;
use crate::config_edit::{Change, Pick, Setting, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_thread_goes_on_by_itself_only_where_the_file_says_so_and_the_value_is_a_yes_or_a_no() {
    assert!(!Config::default().limit_go_on);
    assert!(!Config::parse("").unwrap().limit_go_on, "a file that says nothing leaves it off");
    assert!(Config::parse("limit_go_on = true").unwrap().limit_go_on);
    assert!(!Config::parse("limit_go_on = false").unwrap().limit_go_on);
    for wrong in ["\"yes\"", "1", "\"true\"", "[]"] {
        assert!(Config::parse(&format!("limit_go_on = {wrong}")).is_err(), "{wrong} is not a yes or a no");
    }
}

#[test]
fn it_is_its_own_key_and_the_banner_of_the_same_reset_is_as_it_was() {
    let on = Config::parse("limit_go_on = true").unwrap();
    assert!(on.notifications.enabled && on.notifications.limit_reset, "turning it on does not take the banner away");
    let quiet = Config::parse("limit_go_on = true\n[notifications]\nlimit_reset = false\n").unwrap();
    assert!(quiet.limit_go_on && !quiet.notifications.limit_reset, "and the banner's key does not turn it off");
    // The key sits beside `[[agents]]`, the person's own agents, which stay what they were.
    let both = Config::parse("limit_go_on = true\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n").unwrap();
    assert!(both.limit_go_on);
    assert_eq!(both.agents.len(), 1);
}

#[test]
fn the_switch_of_the_page_writes_the_key_at_the_top_and_turning_it_off_changes_the_same_line() {
    assert_eq!(Pick::LimitGoOn(true).changes(), [Change::Set { table: "", key: "limit_go_on", value: Setting::Bool(true) }]);
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let on = apply(start, &Pick::LimitGoOn(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert!(config.limit_go_on, "{on}");
        assert!(on.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("limit_go_on = true")), "{on}");
        assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{on}");
        let off = apply(&on, &Pick::LimitGoOn(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().limit_go_on, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("limit_go_on")).count(), 1, "one key, changed and not added again:\n{off}");
    }
}

#[test]
fn the_template_names_the_key_at_its_default_before_the_first_table_and_it_parses() {
    let lines: Vec<&str> = TEMPLATE.lines().filter(|line| line.starts_with("# limit_go_on")).collect();
    assert_eq!(lines, ["# limit_go_on = false"], "the key stands once, at its default");
    let first_table = TEMPLATE.lines().position(|line| line.starts_with("# [")).unwrap();
    assert!(TEMPLATE.lines().position(|line| line.starts_with("# limit_go_on")).unwrap() < first_table, "a key at the top of the file, not one of a table");
    let line = format!("{}\n", &lines[0][2..]);
    assert!(!Config::parse(&line).unwrap().limit_go_on, "the line says what is already so");
    // What the lines above it say is what the code does: the cancelling, and the one thing it leaves alone.
    let at = TEMPLATE.lines().position(|line| line.starts_with("# limit_go_on")).unwrap();
    let about: String = TEMPLATE.lines().skip(at.saturating_sub(5)).take(5).collect::<Vec<_>>().join(" ");
    for word in ["continue", "Stop", "account", "everything without asking"] {
        assert!(about.contains(word), "the template does not say `{word}`: {about}");
    }
}

#[test]
fn the_reference_says_what_the_key_does_what_cancels_it_and_what_its_default_is() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `limit_go_on` |")).expect("REFERENCE.md has a row for limit_go_on");
    assert!(row.contains("| `false` |"), "the default: {row}");
    for word in ["`continue`", "exactly when", "everything without asking", "Stop", "another account", "closing the window", "at most six times", "`[notifications] limit_reset`"] {
        assert!(row.contains(word), "the row of limit_go_on does not say {word}: {row}");
    }
}
