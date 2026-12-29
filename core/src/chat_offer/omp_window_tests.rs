//! The window that omp's `/resume` has in a Thread of omp (`Sheet`, `build66_omp_overlays` o2): typed, chosen in the `/` menu, and what it
//! leaves alone. The agent's screen opens a window for the command; the Thread draws the same window instead of sending the person to the
//! terminal, and never says the command to the model as words.

use super::*;

fn thread_of(who: &str, commands: &[&str]) -> Talk {
    let mut log = ChatLog { who: who.into(), ready: true, ..ChatLog::default() };
    log.items = vec![Item::User { text: "hello".into(), queued: false, files: Vec::new() }].into();
    log.commands = commands.iter().map(|name| Command { name: (*name).into(), about: String::new(), hint: None }).collect();
    Talk::of(&log, true)
}

fn skill(name: &str) -> Skill {
    Skill { name: name.into(), about: String::new(), badge: "omp".into(), path: PathBuf::new(), foreign: false }
}

#[test]
fn typed_resume_in_a_thread_of_omp_is_its_window_with_the_words_after_it() {
    let talk = thread_of("omp", &["compact"]);
    assert_eq!(said(&talk, &[], "/resume"), Said::Sheet(Sheet::Resume, String::new()));
    assert_eq!(said(&talk, &[], "  /resume   fix the build  "), Said::Sheet(Sheet::Resume, "fix the build".to_string()));
    assert_eq!(said(&talk, &[], "/RESUME"), Said::Sheet(Sheet::Resume, String::new()), "a command is no matter of case");
    // A path or words that only begin like it are not the command.
    assert_eq!(said(&talk, &[], "/resumes"), Said::Agent);
    assert_eq!(said(&talk, &[], "/resume/now"), Said::Agent);
    assert_eq!(said(&talk, &[], "look at /resume please"), Said::Agent);
    // Words on more than one line are a message for the agent that happens to begin with a slash.
    assert_eq!(said(&talk, &[], "/resume\nand then"), Said::Agent);
}

#[test]
fn typed_settings_in_a_thread_of_omp_is_the_sheet_of_its_settings_in_any_case_and_with_words_after_it() {
    let talk = thread_of("omp", &["compact"]);
    assert_eq!(said(&talk, &[], "/settings"), Said::Sheet(Sheet::Settings, String::new()));
    assert_eq!(said(&talk, &[], "/Settings"), Said::Sheet(Sheet::Settings, String::new()));
    assert_eq!(said(&talk, &[], "  /settings   theme "), Said::Sheet(Sheet::Settings, "theme".to_string()));
    assert_eq!(said(&talk, &[], "/settingsx"), Said::Agent);
    assert_eq!(said(&talk, &[], "/settings\nand then"), Said::Agent);
    // The `/` menu lists it once, as its own row (`with_settings`): it is not among the windows that the menu lists as rows.
    assert!(!Sheet::ALL.contains(&Sheet::Settings));
    assert_eq!(Sheet::listed(&talk, "settings"), None);
    assert_eq!(Sheet::named(&talk, "settings"), Some(Sheet::Settings));
    let raw = offers(&talk, &[], "settings", 8);
    assert!(raw.iter().all(|row| !matches!(row, Offer::Window(_))), "{raw:?}");
    // What the agent says it has under that name is the agent's, as for every window.
    assert_eq!(said(&thread_of("omp", &["settings"]), &[], "/settings"), Said::Agent);
    assert_eq!(tier3_action(Some(Product::Omp), "settings"), Tier3Action::OpenTerminal, "the row of the screen's commands still goes to the screen");
    // Another agent keeps the way it had.
    for who in ["Claude Code", "Codex", "Gemini", "Cursor Agent", "OpenCode", "pi", "dsh"] {
        assert!(!matches!(said(&thread_of(who, &[]), &[], "/settings"), Said::Sheet(..)), "{who}");
        assert_eq!(Sheet::named(&thread_of(who, &[]), "settings"), None, "{who}");
    }
}

#[test]
fn a_thread_that_is_not_omps_keeps_the_way_to_the_terminal_it_had() {
    for who in ["Claude Code", "Codex", "Gemini", "Cursor Agent", "OpenCode", "pi"] {
        let talk = thread_of(who, &[]);
        assert!(!matches!(said(&talk, &[], "/resume"), Said::Sheet(..)), "{who}");
        assert_eq!(Sheet::named(&talk, "resume"), None, "{who}");
    }
    assert_eq!(said(&thread_of("Claude Code", &[]), &[], "/resume"), Said::Away("resume"));
}

#[test]
fn a_resume_that_the_agent_or_a_skill_advertises_is_theirs_as_every_screen_name_is() {
    assert_eq!(said(&thread_of("omp", &["resume"]), &[], "/resume"), Said::Agent, "omp says it has one");
    assert_eq!(said(&thread_of("omp", &[]), &[skill("resume")], "/resume"), Said::Agent, "a skill of that name");
}

#[test]
fn the_row_of_the_menu_is_the_window_and_stands_with_the_commands_of_the_thread() {
    let talk = thread_of("omp", &["compact"]);
    for typed in ["res", "resume", "RES", "sum"] {
        let rows = offers(&talk, &[], typed, 80);
        let window: Vec<&Offer> = rows.iter().filter(|row| matches!(row, Offer::Window(_))).collect();
        assert_eq!(window.len(), 1, "/{typed}: {rows:?}");
        assert!(
            !rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == "resume")),
            "/{typed}: the way to the terminal is not offered beside the window: {rows:?}"
        );
        let row = window[0];
        assert_eq!((row.title().as_str(), row.text().as_str()), ("/resume", "/resume "));
        assert_eq!(row.note(), "Look through the sessions and go back to one");
        assert_eq!(row.badge(), None, "it opens no terminal");
        assert_eq!(row.section(), Some(Section::Thread));
    }
    // Nothing is listed for a bare slash (the commands of the screen are listed once something is typed), nor for words that do not go with it.
    assert!(offers(&talk, &[], "", 80).iter().all(|row| !matches!(row, Offer::Window(_))));
    assert!(offers(&talk, &[], "zzz", 80).iter().all(|row| !matches!(row, Offer::Window(_))));
    // The agent's own command of that name wins, and so does a thread of another agent: its row says it is a screen of the terminal.
    assert!(offers(&thread_of("omp", &["resume"]), &[], "res", 80).iter().all(|row| !matches!(row, Offer::Window(_))));
    let claude = offers(&thread_of("Claude Code", &[]), &[], "res", 80);
    assert!(claude.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == "resume")), "{claude:?}");
}

#[test]
fn the_rows_of_res_that_begin_as_typed_stand_before_a_command_whose_letters_only_stand_apart() {
    // Enter runs the first row: `/res` ran `/fireworks` (r, e and s stand apart in it) because the window's own commands were listed before the windows of the agent's screen.
    // Mended to the new fact: `/restart` is the window's own and begins as typed too, so it stands first as the window's own commands do where they go alike, and the window of
    // `/resume` is the next row; `/fireworks` stands after both.
    let rows = offers(&thread_of("omp", &["compact"]), &[], "res", 80);
    let titles: Vec<String> = rows.iter().map(Offer::title).collect();
    let at = |title: &str| titles.iter().position(|row| row == title);
    assert_eq!(titles.first().map(String::as_str), Some("/restart"), "{titles:?}");
    assert_eq!(titles.get(1).map(String::as_str), Some("/resume"), "{titles:?}");
    assert!(at("/resume") < at("/fireworks"), "{titles:?}");
}

#[test]
fn choosing_the_row_runs_the_window_and_what_is_typed_is_never_all_there_is_to_complete() {
    let window = Offer::Window(Sheet::Resume);
    assert!(!is_all_typed(std::slice::from_ref(&window), "/resume"), "Enter on it chooses it: it is not sent");
    assert_eq!(tier3_action(Some(Product::Omp), "resume"), Tier3Action::Sheet(Sheet::Resume));
    assert_eq!(tier3_action(Some(Product::Omp), "RESUME"), Tier3Action::Sheet(Sheet::Resume));
    // `/tree` and `/branch` were omp's screen's (`TERMINAL_ONLY`); they have their windows now (`build72_omp_windows_2` q3), and the rest are as they were.
    assert_eq!(tier3_action(Some(Product::Omp), "tree"), Tier3Action::Sheet(Sheet::Tree));
    assert_eq!(tier3_action(Some(Product::Omp), "branch"), Tier3Action::Sheet(Sheet::Branch));
    assert_eq!(tier3_action(Some(Product::Omp), "mcp"), Tier3Action::OpenTerminal, "the others of omp's screen are as they were");
    assert_eq!(tier3_action(Some(Product::Claude), "resume"), Tier3Action::OpenTerminal);
    assert_eq!(tier3_action(None, "resume"), Tier3Action::OpenTerminal);
}

#[test]
fn typed_history_in_a_thread_of_omp_is_the_window_of_its_prompts_and_another_agents_thread_sends_it_on() {
    let talk = thread_of("omp", &["compact"]);
    assert_eq!(said(&talk, &[], "/history"), Said::Sheet(Sheet::History, String::new()));
    assert_eq!(said(&talk, &[], "  /History  flaky build "), Said::Sheet(Sheet::History, "flaky build".to_string()));
    assert_eq!(said(&talk, &[], "/historyx"), Said::Agent);
    assert_eq!(said(&talk, &[], "/history\nand then"), Said::Agent);
    // What the agent says it has under that name is the agent's, as for every window.
    assert_eq!(said(&thread_of("omp", &["history"]), &[], "/history"), Said::Agent);
    assert_eq!(said(&thread_of("omp", &[]), &[skill("history")], "/history"), Said::Agent);
    // The window is omp's: another agent's Thread keeps what it did (the words go on to the agent).
    for who in ["Claude Code", "Codex", "Gemini", "Cursor Agent", "OpenCode", "pi", "dsh"] {
        // Mended to the new fact (b2598): `history` is one of the names that Cursor Agent's own screen answers to (it is an alias of its `/resume`), so its Thread says where the command is
        // and does not send the word to the model. It is no window of omp's there all the same (`Sheet::named` below).
        let said_so = if who == "Cursor Agent" { Said::Away("history") } else { Said::Agent };
        assert_eq!(said(&thread_of(who, &[]), &[], "/history"), said_so, "{who}");
        assert_eq!(Sheet::named(&thread_of(who, &[]), "history"), None, "{who}");
    }
    // The `/` menu lists it once something is typed that it begins with, with the words that say what it is; the other windows are as they were.
    let rows = offers(&talk, &[], "hist", 80);
    let window: Vec<&Offer> = rows.iter().filter(|row| matches!(row, Offer::Window(Sheet::History))).collect();
    assert_eq!(window.len(), 1, "{rows:?}");
    assert_eq!((window[0].title().as_str(), window[0].text().as_str()), ("/history", "/history "));
    assert_eq!(window[0].note(), "Look through your past prompts and put one in the field");
    assert!(offers(&talk, &[], "", 80).iter().all(|row| !matches!(row, Offer::Window(_))), "nothing for a bare slash");
    assert_eq!(tier3_action(Some(Product::Omp), "history"), Tier3Action::Sheet(Sheet::History));
    assert_eq!(tier3_action(Some(Product::Codex), "history"), Tier3Action::OpenTerminal);
    // The windows that tell came after (`build72_omp_windows_2` q4): the four of omp's information, listed after the two lists of turns. Mended to the new fact: the
    // window of the providers that omp signs in to (`/login`) is the ninth, and the window of the accounts it signs out (`/logout`, b2394) the tenth, last.
    assert_eq!(
        Sheet::ALL,
        [Sheet::Resume, Sheet::History, Sheet::Tree, Sheet::Branch, Sheet::Session, Sheet::Usage, Sheet::Jobs, Sheet::Hotkeys, Sheet::Login, Sheet::Logout]
    );
}

#[test]
fn typed_session_usage_jobs_and_hotkeys_in_a_thread_of_omp_are_windows_that_tell_even_where_omp_advertises_the_name() {
    let plain = thread_of("omp", &["compact"]);
    let advertised = thread_of("omp", &["compact", "session", "usage", "jobs", "hotkeys"]);
    for (name, sheet) in [("session", Sheet::Session), ("usage", Sheet::Usage), ("jobs", Sheet::Jobs), ("hotkeys", Sheet::Hotkeys)] {
        assert!(sheet.tells(), "{name}");
        assert_eq!(sheet.name(), name);
        assert_eq!(said(&plain, &[], &format!("/{name}")), Said::Sheet(sheet, String::new()), "{name}");
        assert_eq!(said(&plain, &[], &format!("  /{}  ", name.to_uppercase())), Said::Sheet(sheet, String::new()), "any case");
        // omp has the name as a note of its own: the exact word is the window all the same, and omp's own words are a button of it.
        assert_eq!(said(&advertised, &[], &format!("/{name}")), Said::Sheet(sheet, String::new()), "{name} advertised");
        // Words after the name are omp's command, as they always were; a name that only begins with it is not it.
        assert_eq!(said(&advertised, &[], &format!("/{name} now")), Said::Agent, "{name} with words");
        assert_eq!(said(&advertised, &[], &format!("/{name}s")), Said::Agent, "{name}s");
        assert_eq!(said(&advertised, &[], &format!("/{name}\nmore")), Said::Agent, "{name} on two lines");
        // A skill of the person's under the name is theirs.
        assert_eq!(said(&plain, &[skill(name)], &format!("/{name}")), Said::Agent, "{name} as a skill");
        // The window is omp's: another agent's Thread keeps what it did with the name.
        for who in ["Claude Code", "Codex", "Gemini", "Cursor Agent", "OpenCode", "pi", "dsh"] {
            assert_eq!(Sheet::named(&thread_of(who, &[]), name), None, "{who} {name}");
            assert_ne!(said(&thread_of(who, &["session", "usage", "jobs"]), &[], &format!("/{name}")), Said::Sheet(sheet, String::new()), "{who} {name}");
        }
        assert_eq!(tier3_action(Some(Product::Omp), name), Tier3Action::Sheet(sheet), "{name}");
        assert_eq!(tier3_action(Some(Product::Claude), name), Tier3Action::OpenTerminal, "{name}");
    }
    // The windows of omp's lists are not ones that tell.
    assert!([Sheet::Resume, Sheet::History, Sheet::Tree, Sheet::Branch].iter().all(|sheet| !sheet.tells()));
    // `/hotkeys` was a screen of omp's terminal: it is a window now, and there is no second row for the same word.
    let rows = offers(&plain, &[], "hotk", 80);
    assert!(rows.iter().any(|row| matches!(row, Offer::Window(Sheet::Hotkeys))), "{rows:?}");
    assert!(!rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == "hotkeys")), "{rows:?}");
    // Where omp advertises `/jobs`, the row of its own stands, and the window has none beside it (the exact word opens the window all the same).
    let rows = offers(&advertised, &[], "job", 80);
    assert!(!rows.iter().any(|row| matches!(row, Offer::Window(Sheet::Jobs))), "{rows:?}");
}

#[test]
fn typed_tree_and_branch_in_a_thread_of_omp_are_the_window_of_its_turns_and_another_agents_thread_keeps_what_it_did() {
    let talk = thread_of("omp", &["compact"]);
    assert_eq!(said(&talk, &[], "/tree"), Said::Sheet(Sheet::Tree, String::new()));
    assert_eq!(said(&talk, &[], "/branch"), Said::Sheet(Sheet::Branch, String::new()));
    assert_eq!(said(&talk, &[], "  /Tree  fix "), Said::Sheet(Sheet::Tree, "fix".to_string()));
    assert_eq!(said(&talk, &[], "/treehouse"), Said::Agent);
    // What omp or a skill says it has under that name is theirs, as for every window.
    assert_eq!(said(&thread_of("omp", &["tree"]), &[], "/tree"), Said::Agent);
    assert_eq!(said(&thread_of("omp", &[]), &[skill("branch")], "/branch"), Said::Agent);
    // The words of the rows, and that each is listed once something is typed that it begins with.
    let rows = offers(&talk, &[], "br", 80);
    let window: Vec<&Offer> = rows.iter().filter(|row| matches!(row, Offer::Window(Sheet::Branch))).collect();
    assert_eq!(window.len(), 1, "{rows:?}");
    assert_eq!(window[0].title().as_str(), "/branch");
    assert_eq!(window[0].note(), "Go back to an earlier turn of this session");
    assert!(!rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == "branch")), "no second row for the same word: {rows:?}");
    let tree_rows = offers(&talk, &[], "tre", 80);
    assert!(tree_rows.iter().any(|row| matches!(row, Offer::Window(Sheet::Tree))), "{tree_rows:?}");
    // Another agent has no such window: the words are what they were, a screen of its own.
    for who in ["Claude Code", "Codex", "Gemini", "Cursor Agent", "OpenCode", "pi", "dsh"] {
        assert_eq!(Sheet::named(&thread_of(who, &[]), "tree"), None, "{who}");
        assert_eq!(Sheet::named(&thread_of(who, &[]), "branch"), None, "{who}");
        assert!(matches!(said(&thread_of(who, &[]), &[], "/tree"), Said::Away("tree")), "{who}");
    }
    assert_eq!(tier3_action(Some(Product::Claude), "tree"), Tier3Action::OpenTerminal);
}
