//! The commands that only an agent's own screen has, in the `/` menu of a Thread of dsh: dsh has a screen only where the person made its `tui`
//! profile, and only on this computer as far as the window can tell, so the menu is a door to it there and says "not available" elsewhere
//! (`Talk::screen`). The window's own commands that need no screen (`/new` starts the next Thread, `/fork` a branch of it) are there either
//! way: they run the agent's Thread, never its screen. The home of dsh is a folder made for the test (`vendors::dsh::TestHome`), never the
//! home of the person who runs it.

use super::*;
use crate::vendors::dsh::TestHome;

/// The log of a Thread of `who`, ready, with one message that the agent has taken.
fn log_of(who: &str) -> ChatLog {
    let mut log = ChatLog { who: who.into(), ready: true, ..ChatLog::default() };
    log.items = vec![Item::User { text: "hello".into(), queued: false, files: Vec::new() }].into();
    log
}

/// What the rows for the agent's screen say, as `(badge, note)`, for what was typed after the `/`.
fn screen_rows(talk: &Talk, typed: &str) -> Vec<(Option<String>, String)> {
    offers(talk, &[], typed, 40)
        .iter()
        .filter(|row| matches!(row, Offer::TerminalOnly(_)))
        .map(|row| (row.badge().map(str::to_string), row.note()))
        .collect()
}

const DOOR: &str = "Open in Terminal";
/// omp's row names the Terminal it goes to (b298, `omp_door_tests`): a pin that the label of its row broke, mended to the new fact.
const OMP_DOOR: &str = "Open omp's Terminal";
const NOWHERE: &str = "Not available in a Thread";

#[test]
fn where_dsh_has_no_screen_its_menu_has_no_door_to_one_and_still_has_new_and_fork() {
    let _home = TestHome::new("menu-none");
    let talk = Talk::of(&log_of("dsh"), true);
    assert!(!talk.screen, "five profiles and none is `tui`");
    let rows = screen_rows(&talk, "set");
    assert!(!rows.is_empty(), "the commands of a screen are listed once something is typed that they begin with");
    assert!(rows.iter().all(|(badge, note)| badge.is_none() && note == NOWHERE), "no row is a door: {rows:?}");
    // Typed in full and sent, it is said where it is, and not said to the model.
    assert_eq!(said(&talk, &[], "/settings"), Said::Away("settings"));
    assert_eq!(away_words(&talk.who, "settings", talk.screen), "/settings is not available in a Thread with dsh.");
    // What needs no screen is there all the same: the next Thread and a branch are Threads of dsh.
    let own = builtins(&talk);
    assert!(own.contains(&Builtin::New) && own.contains(&Builtin::Fork), "{own:?}");
    assert_eq!(said(&talk, &[], "/new"), Said::Own(Builtin::New, String::new()));
}

#[test]
fn where_dsh_has_its_screen_the_rows_are_a_door_to_it() {
    let home = TestHome::new("menu-tui");
    home.make_the_screen();
    let talk = Talk::of(&log_of("dsh"), true);
    assert!(talk.screen);
    let rows = screen_rows(&talk, "set");
    assert!(!rows.is_empty() && rows.iter().all(|(badge, note)| badge.as_deref() == Some(DOOR) && note.is_empty()), "{rows:?}");
    assert_eq!(
        away_words(&talk.who, "settings", talk.screen),
        "/settings is a screen of dsh's terminal: type /settings and pick Open in Terminal, or use Show Terminal."
    );
    let own = builtins(&talk);
    assert!(own.contains(&Builtin::New) && own.contains(&Builtin::Fork), "{own:?}");
}

#[test]
fn a_dsh_on_another_computer_has_no_screen_from_here_whatever_this_computer_has() {
    let home = TestHome::new("menu-far");
    home.make_the_screen();
    let talk = Talk::of(&log_of("dsh"), false);
    assert!(!talk.screen, "its `profiles/` cannot be seen from here");
    let rows = screen_rows(&talk, "set");
    assert!(!rows.is_empty() && rows.iter().all(|(badge, note)| badge.is_none() && note == NOWHERE), "{rows:?}");
    assert!(builtins(&talk).contains(&Builtin::New), "its next Thread is a Thread over there, and needs no screen");
}

#[test]
fn the_other_agents_have_the_door_they_had_wherever_dsh_is_and_an_unknown_one_has_none() {
    for home_has_it in [false, true] {
        let home = TestHome::new("menu-others");
        if home_has_it {
            home.make_the_screen();
        }
        for who in ["omp", "Claude", "Codex", "pi", "OpenCode", "Cursor Agent", "Gemini CLI"] {
            for local in [true, false] {
                let talk = Talk::of(&log_of(who), local);
                assert!(talk.screen, "{who} local {local}");
                let rows = screen_rows(&talk, "set");
                let door = if who == "omp" { OMP_DOOR } else { DOOR };
                assert!(!rows.is_empty() && rows.iter().all(|(badge, _)| badge.as_deref() == Some(door)), "{who} local {local}: {rows:?}");
            }
        }
        let helper = Talk::of(&log_of("Helper"), true);
        assert!(!helper.screen && helper.terminal().is_none());
        assert!(screen_rows(&helper, "set").iter().all(|(badge, note)| badge.is_none() && note == NOWHERE));
    }
}

#[test]
fn the_fact_of_the_screen_is_the_one_that_the_menu_is_made_from_not_the_name_of_the_agent() {
    // `terminal` is the agent that Cursio knows (the next Thread and the branch are made by its own program), `screen` is where it can be gone to.
    let _home = TestHome::new("menu-names");
    let dsh = Talk::of(&log_of("dsh"), true);
    assert_eq!((dsh.terminal(), dsh.screen), (Some(Product::Dsh), false));
    let claude = Talk::of(&log_of("Claude Code"), true);
    assert_eq!((claude.terminal(), claude.screen), (Some(Product::Claude), true));
}
