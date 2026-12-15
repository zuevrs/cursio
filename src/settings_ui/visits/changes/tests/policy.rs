//! What the list may hold: preferences only, by a table that says so, and never what is a permission, an action, a credential or a deletion.

use super::*;
use crate::config::project::{ALLOWED, Key, Power};
use crate::config::{ChatTools, RailShow, TabsLayout, ToolsSet};

#[test]
fn nothing_that_is_not_a_preference_is_listed() {
    let mut visit = Visit::opened_on("");
    let others = [
        Pick::RemoteControl(true),
        Pick::AgentsMayFocus(true),
        Pick::AgentsMaySwitchMode(true),
        Pick::Tools(ToolsSet::Screen),
        Pick::ChatTools(ChatTools::None),
        Pick::UpdateAutomation { check: true, download: Some(true), install: Some(true) },
        Pick::Track("my-agent".to_string()),
        Pick::Forget("my-agent".to_string()),
        Pick::AddProjectRoot("~/code".to_string()),
        Pick::ForgetProjectRoot("~/code".to_string()),
        Pick::Editor("zed".to_string()),
        Pick::HistoryFile("~/.cache/zsh/history".to_string()),
        Pick::Scrollback(5000),
        Pick::AddAcpAgent { name: "mine".to_string(), command: "mine".to_string(), args: vec!["--acp".to_string()], env: vec!["TOKEN".to_string()] },
    ];
    for pick in others {
        visit.pick(pick).unwrap();
    }
    assert!(!visit.file.is_empty());
    assert!(visit.list.is_empty());
}

#[test]
fn a_save_of_a_preference_and_of_something_else_lists_the_preference_only() {
    let mut visit = Visit::opened_on("");
    visit
        .save(vec![
            Change::Set { table: "", key: "theme", value: Setting::Text("dark".to_string()) },
            Change::Set { table: "", key: "remote_control", value: Setting::Bool(true) },
            Change::AddProgram("my-agent".to_string()),
        ])
        .unwrap();
    assert_eq!(visit.list.entries().len(), 1);
    assert_eq!(visit.moved(&general("", "theme")), Some((None, text("dark"))));
    assert!(visit.file.contains("remote_control"));
}

#[test]
fn what_must_never_be_listed_is_not() {
    let never: &[(&str, &str)] = &[
        ("", "remote_control"),
        ("", "agents_may_focus"),
        ("", "agents_may_switch_mode"),
        ("", "agents_name_tabs"),
        ("", "tell_agents"),
        ("", "chat_tools"),
        ("", "client_prompt"),
        ("", "clipboard_osc52"),
        ("", "check_updates"),
        ("", "download_updates"),
        ("", "install_updates"),
        ("", "update_channel"),
        ("", "ssh_agent"),
        ("", "ssh_agent_path"),
        ("", "secure_keyboard_entry"),
        ("", "fence_agents"),
        ("", "editor"),
        ("", "terminal_command"),
        ("", "browser_path"),
        ("", "scratch_threads"),
        ("", "search_threads_mb"),
        ("", "worktree_dir"),
        ("", "worktree_clean_days"),
        ("", "worktree_made_command"),
        ("", "resume_agents"),
        ("", "custom_instructions"),
        ("", "switch_carries"),
        ("tools", "set"),
        ("tools", "agent_programs"),
        ("hotkey", "key"),
        ("voice", "enabled"),
        ("rail", "key"),
        ("terminal", "scrollback"),
        ("terminal", "paste_confirm"),
        ("terminal", "history_file"),
        ("notifications", "banner_buttons"),
        ("prompts", "git_commit"),
        ("orchestration", "enabled"),
    ];
    for &(table, key) in never {
        let id = SettingId { scope: Scope::General, table, key };
        assert!(!allowed::may_hold(&id), "{table}.{key} is not a preference");
    }
}

/// The table names the keys that the rows of Settings write, where they write them: a real row of each table, and of the settings at the top of the file, is held.
#[test]
fn what_a_row_of_each_table_writes_is_held() {
    let rows = [
        Pick::Theme(ThemeChoice::Dark),
        Pick::InterfaceStyle(InterfaceStyle::Glass),
        Pick::Density(Density::Compact),
        Pick::Tabs(TabsLayout::Vertical),
        Pick::DockBadge(false),
        Pick::ThinkingSummaries(false),
        Pick::Checkpoints(true),
        Pick::DefaultChatAgent("alpha".to_string()),
        Pick::FontSize(14.5),
        Pick::FontLigatures(true),
        Pick::MenuBarIcon(false),
        Pick::Notifications(false),
        Pick::NotifyBell(false),
        Pick::RailShow(RailShow::Always),
        Pick::RailOutside(true),
        Pick::CopyOnSelect(true),
        Pick::QuickHideOnBlur(false),
        Pick::AgentMenuHidden(vec!["alpha".to_string()]),
    ];
    for row in rows {
        for change in row.changes() {
            let id = SettingId::of(&change).expect("a row of Settings writes one plain value");
            assert!(allowed::may_hold(&id), "{}.{} is written by a row of Settings", id.table, id.key);
        }
    }
}

#[test]
fn a_project_lists_only_what_its_own_list_says_is_free() {
    for row in ALLOWED.iter() {
        let listed = allowed::may_hold(&project("/work/a", row.table, row.name));
        if row.power != Power::Free {
            assert!(!listed, "{} says what an agent may do", row.name);
        }
        if matches!(row.key, Key::WorktreeCleanDays | Key::WorktreeIdleDays) {
            assert!(!listed, "{} takes files away", row.name);
        }
    }
    assert!(allowed::may_hold(&project("/work/a", "", "checkpoints")));
    assert!(allowed::may_hold(&project("/work/a", "notifications", "bell")));
    // A project has no word to say about what only the window as a whole has.
    assert!(!allowed::may_hold(&project("/work/a", "", "theme")));
    assert!(!allowed::may_hold(&project("/work/a", "", "chat_tools")));
}
