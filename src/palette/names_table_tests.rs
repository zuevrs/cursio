//! The names table of the window. Each thing that a person has made or can open has a row of the palette that is its door, and the row is found by the words that a person types for it: its
//! name, the older names it had (Chat for Thread, Schedule for Automation, Copy for Worktree, Workspace for Project, Machine for Computer, Preferences for Settings, Upgrade for Update), and, in a
//! Russian window, the Russian words and the English ones still. A cell is a word and the row that must be found by it, asked of the palette's own matcher (`rank`).
//!
//! Cells that failed before this table was written: the list of the automations had no row at all (an agent made an automation and nothing a person typed found the list), `обновить` did not find
//! `Check for updates`, `расписание` did not find `New standing agent`, and the plural `accounts` (`аккаунты`) did not find the page of usage and limits.
use super::*;
use crate::i18n::Lang;
use crate::testkit::i18n::forced::speak;

/// One thing and the words for it.
struct Thing {
    name: &'static str,
    /// The row that is the thing's door.
    door: Command,
    /// What the window calls it, in English: single words that begin a word of its title or of its keywords.
    english: &'static [&'static str],
    /// What it was called before, or what a person who knows another program says for it.
    older: &'static [&'static str],
    /// The words of a Russian window for it.
    russian: &'static [&'static str],
}

const THINGS: &[Thing] = &[
    Thing {
        name: "the list of the automations",
        door: Command::ShowAutomations,
        english: &["automations", "automation"],
        older: &["schedules", "schedule", "cron", "timer", "job"],
        russian: &["автоматизации", "автоматизация", "расписание", "таймер", "задание"],
    },
    Thing { name: "the runs of the automations", door: Command::ShowScheduleRuns, english: &["runs", "automation"], older: &["schedule", "inbox", "history"], russian: &["запуски", "автоматизация"] },
    Thing { name: "running an automation now", door: Command::RunSchedule, english: &["automation", "run"], older: &["schedule", "cron", "timer"], russian: &["запустить", "расписание", "таймер"] },
    Thing { name: "a new automation", door: Command::NewStandingAgent, english: &["standing", "automation"], older: &["schedule", "cron", "timer", "recurring"], russian: &["постоянный", "автоматизация", "расписание", "таймер"] },
    Thing { name: "a Worktree", door: Command::NewTask, english: &["worktree", "task"], older: &["copy", "checkout", "branch"], russian: &["рабочее", "ветка", "копия", "задача"] },
    Thing { name: "a Project", door: Command::Projects, english: &["project", "folder"], older: &["workspace", "repo"], russian: &["проект", "папка"] },
    Thing { name: "a Thread", door: Command::NewChat, english: &["thread"], older: &["chat", "conversation"], russian: &["тред", "чат", "диалог"] },
    Thing { name: "a Computer", door: Command::AddComputer, english: &["computer"], older: &["machine", "remote", "ssh", "server"], russian: &["компьютер", "сервер"] },
    Thing { name: "Settings", door: Command::OpenSettings, english: &["settings"], older: &["preferences", "config"], russian: &["настройки"] },
    Thing { name: "Updates", door: Command::CheckForUpdates, english: &["update", "updates"], older: &["upgrade", "version", "newer"], russian: &["обновления", "обновить", "версия"] },
    Thing {
        name: "Usage and limits",
        door: Command::OpenSubscriptions,
        english: &["usage", "limits", "account", "accounts", "login", "logout"],
        older: &["subscriptions", "plan", "billing"],
        russian: &["лимиты", "тариф", "аккаунт", "аккаунты", "логин", "вход"],
    },
    Thing {
        name: "the model of a Thread",
        door: Command::ChangeModel,
        english: &["model", "effort", "mode"],
        older: &["thinking", "reasoning"],
        russian: &["модель", "усилие", "режим"],
    },
    Thing {
        name: "going on after a limit",
        door: Command::ResumeAtReset,
        english: &["resume", "limit", "reset"],
        older: &["continue"],
        russian: &["продолжить", "лимит", "сброс"],
    },
    Thing { name: "compacting the context", door: Command::CompactContext, english: &["compact", "context"], older: &["compress", "summarize"], russian: &["сжать", "контекст"] },
    Thing { name: "Plugins", door: Command::OpenPlugins, english: &["plugins", "plugin"], older: &["extensions"], russian: &["плагины", "расширения"] },
    Thing { name: "Diagnostics", door: Command::OpenDiagnostics, english: &["diagnostics"], older: &["doctor"], russian: &["диагностика"] },
    Thing { name: "Permissions", door: Command::OpenPermissions, english: &["permissions"], older: &["privacy"], russian: &["разрешения"] },
    Thing { name: "Customize", door: Command::OpenCustomize, english: &["customize", "skills", "mcp", "hooks", "rules"], older: &[], russian: &["настроить", "навыки"] },
    Thing { name: "Notices", door: Command::Notices, english: &["notices"], older: &["notifications", "messages"], russian: &["уведомления", "оповещения"] },
    Thing { name: "the Board", door: Command::ShowAllTabs, english: &["board"], older: &["kanban", "overview"], russian: &["доска", "обзор"] },
    Thing { name: "what happened while away", door: Command::ShowWhileAway, english: &["away", "missed"], older: &["absence", "returned"], russian: &["отсутствие", "пропущенное"] },
];

/// Where `command` stands among the commands for `query`; none when the query does not find it.
fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

/// The cells of `words` that the door of `thing` is not found by.
fn lost(thing: &Thing, words: impl Iterator<Item = &'static str>) -> Vec<String> {
    words.filter(|word| place(thing.door, word).is_none()).map(|word| format!("{word:?} does not find {} ({:?})", thing.name, thing.door)).collect()
}

#[test]
fn every_thing_is_found_by_its_name_and_by_the_older_names_it_had() {
    let lost: Vec<String> = THINGS.iter().flat_map(|thing| lost(thing, thing.english.iter().chain(thing.older).copied())).collect();
    assert!(lost.is_empty(), "a word that a person types does not find the door:\n{}", lost.join("\n"));
}

#[test]
fn in_a_russian_window_every_thing_is_found_by_the_russian_words_and_still_by_the_english_ones() {
    let _speaking = speak(Lang::Ru);
    let lost: Vec<String> = THINGS.iter().flat_map(|thing| lost(thing, thing.russian.iter().chain(thing.english).chain(thing.older).copied())).collect();
    assert!(lost.is_empty(), "a word that a person types in a Russian window does not find the door:\n{}", lost.join("\n"));
}

#[test]
fn the_list_of_the_automations_is_found_first_by_its_own_title_and_among_the_first_rows_by_the_words_for_it() {
    assert_eq!(place(Command::ShowAutomations, "show automations"), Some(0), "first for its own title");
    for word in ["automations", "automation", "schedules", "schedule", "cron", "timer", "job"] {
        let at = place(Command::ShowAutomations, word);
        assert!(at.is_some_and(|at| at < 8), "{word:?} puts the list of the automations at {at:?}");
    }
    let _speaking = speak(Lang::Ru);
    for word in ["автоматизации", "автоматизация", "расписание", "таймер"] {
        let at = place(Command::ShowAutomations, word);
        assert!(at.is_some_and(|at| at < 8), "{word:?} puts the list of the automations at {at:?} in a Russian window");
    }
}

#[test]
fn the_list_of_the_automations_is_one_row_with_no_key_of_its_own_and_is_no_list_of_its_own() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::ShowAutomations).count(), 1);
    assert_eq!(Command::ShowAutomations.key_id(), None, "no key is written for it");
    assert!(Command::ShowAutomations.has_rebindable_key(), "a row is made for it, so the Keyboard page can give it one");
    assert!(!Command::ShowAutomations.only_on_a_mac());
    assert!(Command::ShowAutomations.listed_with(true, true) && Command::ShowAutomations.listed_with(false, true), "a Mac and Windows list it");
    assert_eq!(choice_name(Command::ShowAutomations), "palette-show-automations", "a script presses it by its own name, which moves no other row's name");
}

/// The name that a script knows the row of `command` by (`ctl palette-show-automations`).
fn choice_name(command: Command) -> String {
    probe_name(&Entry::command(command).choice, &mut std::collections::HashMap::new())
}
