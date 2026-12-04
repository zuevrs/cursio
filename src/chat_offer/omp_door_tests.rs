//! What the row of a command of omp's screen says that choosing it does (b298). Choosing it sends the pane to omp's Terminal and types
//! nothing there (`run_away`), so a row that said "Open in Terminal" read as a command that is run in the Terminal and answered in the Thread.
//! Until a command has a window of its own over the Thread (`Sheet`), the row of omp names the Terminal that it opens.

use super::*;

fn thread_of(who: &str, screen: bool) -> Talk {
    let mut log = ChatLog { who: who.into(), ready: true, ..ChatLog::default() };
    log.items = vec![Item::User { text: "hello".into(), queued: false, files: Vec::new() }].into();
    Talk { screen, ..Talk::of(&log, true) }
}

fn badges(talk: &Talk, typed: &str) -> Vec<(String, Option<String>)> {
    offers(talk, &[], typed, 40)
        .iter()
        .filter(|row| matches!(row, Offer::TerminalOnly(_)))
        .map(|row| (row.title(), row.badge().map(str::to_string)))
        .collect()
}

#[test]
fn every_row_of_omps_screen_says_that_it_opens_omps_terminal() {
    let talk = thread_of("omp", true);
    // The common list (`setup`) and omp's own (`tan`, `copy`, `loop`; not `btw`, which is the window's own side since b2426): all of them go to the same place. `/hotkeys` is not in the list any
    // more: since build72_omp_windows_2 (q4) it has a window of its own over the Thread, so its row is no row of the Terminal's (r110 mend, and the line below). Mended to the new fact (b2394):
    // `/login` and `/logout` are windows of their own too, so `log` finds no row of the Terminal.
    for typed in ["set", "tan", "copy", "loop"] {
        let rows = badges(&talk, typed);
        assert!(!rows.is_empty(), "/{typed} is a command of omp's screen");
        for (title, badge) in rows {
            assert_eq!(badge.as_deref(), Some("Open omp's Terminal"), "{title}");
        }
    }
    assert!(badges(&talk, "hotkeys").is_empty(), "/hotkeys has a window of its own (build72 q4): it is no row that goes to the Terminal");
    assert!(badges(&talk, "log").is_empty(), "/login and /logout have a window of their own: no row of the Terminal is left under `log`");
}

#[test]
fn the_other_agents_rows_say_what_they_said_and_a_row_with_nowhere_to_go_has_no_door() {
    for who in ["Claude Code", "Codex", "Cursor Agent", "OpenCode", "pi", "Gemini CLI"] {
        let rows = badges(&thread_of(who, true), "set");
        assert!(!rows.is_empty() && rows.iter().all(|(_, badge)| badge.as_deref() == Some("Open in Terminal")), "{who}: {rows:?}");
    }
    // Omp on another computer: its screen cannot be gone to from here, and the row says so, with no door and no name of one.
    let far = thread_of("omp", false);
    let rows = offers(&far, &[], "loop", 40);
    let [Offer::TerminalOnly(away)] = rows.as_slice() else { panic!("one row of omp's screen: {rows:?}") };
    assert_eq!((rows[0].badge(), rows[0].note().as_str()), (None, "Not available in a Thread"));
    assert!(!away.terminal);
}

#[test]
fn the_quiet_note_and_the_row_point_to_the_same_place() {
    // The note that a typed command gets says what to type and which row of the `/` menu to pick (b2393), and the row there is the one that it names
    // and says where it goes: for the commands of every agent that has a screen to go to, whatever its row is called.
    for who in ["omp", "Codex", "Claude Code", "dsh"] {
        let talk = thread_of(who, true);
        let rows = offers(&talk, &[], "set", 40);
        let aways: Vec<Away> = rows.iter().filter_map(|row| if let Offer::TerminalOnly(away) = row { Some(*away) } else { None }).collect();
        assert!(!aways.is_empty(), "{who}: /set begins a command of its screen");
        for away in aways {
            let words = away_words(&talk.who, away.name, talk.screen);
            assert!(words.contains(&format!(": type /{} and pick {}, or use ", away.name, away.door)), "{who}: {words}");
        }
    }
    let talk = thread_of("omp", true);
    assert_eq!(
        away_words(&talk.who, "loop", talk.screen),
        "/loop is a screen of omp's terminal: type /loop and pick Open omp's Terminal, or use Show Terminal."
    );
    let rows = offers(&talk, &[], "loop", 40);
    assert_eq!(rows.iter().map(|row| row.badge()).collect::<Vec<_>>(), [Some("Open omp's Terminal")]);
    // The two words of the label are the name that the card gives the agent and what the pane goes to.
    assert!(OPEN_OMP_TERMINAL.contains(Product::Omp.spec().display_name) && OPEN_OMP_TERMINAL.ends_with("Terminal"));
}
