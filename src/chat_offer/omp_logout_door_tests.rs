//! The window that omp's `/logout` has in a Thread of omp (`Sheet::Logout`, b2394): typed, chosen in the `/` menu, and what it leaves alone. It is the same shape as the window of `/login`: omp's
//! RPC lists the accounts it has a login for and forgets one, so the Thread draws the list itself and never says the command to the model as words.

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
fn typed_logout_in_a_thread_of_omp_is_the_window_of_its_accounts_with_the_words_after_it_for_its_search() {
    let talk = thread_of("omp", &["compact"]);
    assert_eq!(said(&talk, &[], "/logout"), Said::Sheet(Sheet::Logout, String::new()));
    assert_eq!(said(&talk, &[], "  /LogOut   work "), Said::Sheet(Sheet::Logout, "work".to_string()));
    // Words that only begin like it are not the command, and words on more than one line are a message for the agent.
    assert_eq!(said(&talk, &[], "/logouts"), Said::Agent);
    assert_eq!(said(&talk, &[], "/logout\nmore"), Said::Agent);
    assert_eq!(said(&talk, &[], "please /logout"), Said::Agent);
    // What omp or a skill says it has under that name is theirs, as for every window.
    assert_eq!(said(&thread_of("omp", &["logout"]), &[], "/logout"), Said::Agent);
    assert_eq!(said(&thread_of("omp", &[]), &[skill("logout")], "/logout"), Said::Agent);
    // The window is omp's: no other agent's Thread has it, and dsh's keeps saying where the command is.
    for who in ["Claude Code", "Codex", "Gemini", "Cursor Agent", "OpenCode", "pi", "dsh"] {
        assert_eq!(Sheet::named(&thread_of(who, &[]), "logout"), None, "{who}");
        assert_ne!(said(&thread_of(who, &[]), &[], "/logout"), Said::Sheet(Sheet::Logout, String::new()), "{who}");
    }
    assert_eq!(said(&thread_of("dsh", &[]), &[], "/logout"), Said::Away("logout"));
}

#[test]
fn the_slash_menu_lists_it_once_something_is_typed_that_it_begins_with_and_never_beside_a_row_of_the_terminal() {
    let talk = thread_of("omp", &["compact"]);
    for typed in ["logo", "logout", "LOG"] {
        let rows = offers(&talk, &[], typed, 80);
        let window: Vec<&Offer> = rows.iter().filter(|row| matches!(row, Offer::Window(Sheet::Logout))).collect();
        assert_eq!(window.len(), 1, "{typed}: {rows:?}");
        assert_eq!((window[0].title().as_str(), window[0].text().as_str()), ("/logout", "/logout "));
        assert!(!rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == "logout")), "no second row for the same word, {typed}: {rows:?}");
    }
    assert!(offers(&talk, &[], "", 80).iter().all(|row| !matches!(row, Offer::Window(_))), "nothing for a bare slash");
    // Another agent's Thread has the row of its terminal, as it had.
    let other = thread_of("Codex", &[]);
    let rows = offers(&other, &[], "logo", 80);
    assert!(rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == "logout")), "{rows:?}");
    assert!(!rows.iter().any(|row| matches!(row, Offer::Window(_))), "{rows:?}");
}

#[test]
fn choosing_the_row_of_logout_opens_the_window_in_a_thread_of_omp_and_the_terminal_in_any_other() {
    assert_eq!(tier3_action(Some(Product::Omp), "logout"), Tier3Action::Sheet(Sheet::Logout));
    for product in [Product::Claude, Product::Codex, Product::Cursor, Product::Dsh] {
        assert_eq!(tier3_action(Some(product), "logout"), Tier3Action::OpenTerminal, "{product:?}");
    }
    assert_eq!(tier3_action(None, "logout"), Tier3Action::OpenTerminal);
}

#[test]
fn the_window_of_the_accounts_is_the_last_of_the_windows_and_has_its_own_name_and_words() {
    assert_eq!(Sheet::ALL.last(), Some(&Sheet::Logout));
    assert!(!Sheet::Logout.tells(), "it lists accounts to pick from: it is no window that only tells");
    assert_eq!(Sheet::Logout.name(), "logout");
    assert_ne!(Sheet::Logout.about(), Sheet::Login.about(), "its row does not say what the row of `/login` says");
    assert!(!Sheet::Logout.about().is_empty());
}
