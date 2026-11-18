//! `/btw` and `/side` typed in a Thread (b2425, `research115` p1). They are the words of the window's own side card, and a Thread of every one of the nine agents holds them:
//! before this a typed `/btw what is this` was an ordinary full turn with the agent's tools and a row in its history for an agent whose card does not list it, and a line about
//! the agent's own screen for the four whose cards do (omp, Claude Code, Codex, Cursor Agent); `/side` was the one or the other for all nine (Codex's card lists it). Now the side
//! check comes before the card is read. One test for each card, then the line they get, the words that stay the agent's and the rows that the menu keeps.

use super::*;
use crate::vendors::VendorId;

/// A Thread of the agent as its card names it, up, with a turn behind it and nothing advertised.
fn thread_of(who: &str, commands: &[&str]) -> Talk {
    let mut log = ChatLog { who: who.into(), ready: true, ..ChatLog::default() };
    log.items = vec![Item::User { text: "hello".into(), queued: false, files: Vec::new() }];
    log.commands = commands.iter().map(|name| Command { name: (*name).into(), about: String::new(), hint: None }).collect();
    Talk::of(&log, true)
}

fn skill(name: &str) -> Skill {
    Skill { name: name.into(), about: String::new(), badge: "Claude".into(), path: PathBuf::new(), foreign: false }
}

/// The key that the window binds to `Ask on the side`, as a menu says it: in a test it is the table's own.
fn door_key() -> &'static str {
    crate::keymap::live::shown("ask-on-the-side")
}

/// The line that a typed word of the side gets, written out: the same for every agent, where the door is.
fn the_line(name: &str) -> String {
    format!("/{name} is for Ask on the side. Press {} or choose it in the palette.", door_key())
}

/// What one Thread does with the words of the side, as its card's agent: both are held (by the table's spelling), with the one line, and the agent's own words are still the agent's.
fn holds_the_words_of_the_side(vendor: VendorId) {
    let who = vendor.spec().display_name;
    let talk = thread_of(who, &[]);
    for (text, name) in [
        ("/btw", "btw"),
        ("/btw what is this", "btw"),
        ("/BTW what is this", "btw"),
        ("  /Btw  one more thing ", "btw"),
        ("/side", "side"),
        ("/side what is this", "side"),
        ("/SIDE what is this", "side"),
        ("\t/Side\twhat is this", "side"),
    ] {
        assert_eq!(said(&talk, &[], text), Said::Held(name), "{who}: {text:?} is asked on the side, and nothing of it goes to the agent");
    }
    for name in ["btw", "side"] {
        assert_eq!(away_words_by(who, name, talk.screen, ScreenWay::Button), the_line(name), "{who}: /{name}");
        // The line does not depend on how the head of the pane names the way to the agent's screen: it is not a screen.
        assert_eq!(away_words_by(who, name, talk.screen, ScreenWay::Key("\u{2318}J")), the_line(name), "{who}: /{name}, with the head's key");
        assert_eq!(away_words_by(who, name, talk.screen, ScreenWay::Palette), the_line(name), "{who}: /{name}, with the palette");
        assert_eq!(away_words_by(who, name, false, ScreenWay::Button), the_line(name), "{who}: /{name}, where the agent has no screen to go to");
    }
    // Words that only look like these, a path, and the same word in the middle of a message are for the agent, and so is more than one line.
    for text in ["/btwo what", "/sidebar", "/side-quest x", "/sides", "/beside", "look at /btw please", "btw what is this", "side", "/usr/side", "/btw\nand a second line"] {
        assert_eq!(said(&talk, &[], text), Said::Agent, "{who}: {text:?}");
    }
    // What the agent says it has under the name is its own, and so is a skill of the person's: they are answered before the window's word is.
    for name in ["btw", "side"] {
        assert_eq!(said(&thread_of(who, &[name]), &[], &format!("/{name} x")), Said::Agent, "{who}: advertises /{name}");
        assert_eq!(said(&talk, &[skill(name)], &format!("/{name} x")), Said::Agent, "{who}: a skill called {name}");
    }
    // The menu is not changed, and it is the card's: a word that the agent's card lists for its screen keeps its row, a door to that screen (`btw` on the cards of omp, Claude Code and
    // Cursor Agent, `btw` and `side` on Codex's: `omp_door_tests`, `screen_lists_tests`), and a card that does not list it has no row of it. Mended to the new fact (b2425) after the
    // lists moved to the cards: the count was read from omp's `btw` alone.
    for typed in ["btw", "side"] {
        let rows = offers(&talk, &[], typed, 80);
        let screen = rows.iter().filter(|row| matches!(row, Offer::TerminalOnly(_))).count();
        assert_eq!(screen, usize::from(vendor.spec().screen_only.contains(&typed)), "{who}: /{typed}: {rows:?}");
    }
}

macro_rules! one_test_for_each_agent {
    ($($name:ident: $vendor:ident,)*) => {
        $(
            #[test]
            fn $name() {
                holds_the_words_of_the_side(VendorId::$vendor);
            }
        )*

        const TESTED: [VendorId; 9] = [$(VendorId::$vendor),*];
    };
}

one_test_for_each_agent! {
    claude_code_holds_btw_and_side_and_says_where_the_door_is: Claude,
    codex_holds_btw_and_side_and_says_where_the_door_is: Codex,
    omp_holds_btw_and_side_and_says_where_the_door_is: Omp,
    pi_holds_btw_and_side_and_says_where_the_door_is: Pi,
    cursor_agent_holds_btw_and_side_and_says_where_the_door_is: Cursor,
    opencode_holds_btw_and_side_and_says_where_the_door_is: OpenCode,
    gemini_holds_btw_and_side_and_says_where_the_door_is: Gemini,
    grok_holds_btw_and_side_and_says_where_the_door_is: Grok,
    dsh_holds_btw_and_side_and_says_where_the_door_is: Dsh,
}

#[test]
fn every_card_has_its_test_above() {
    for vendor in VendorId::ALL {
        assert!(TESTED.contains(&vendor), "{}: no test of the typed words of the side", vendor.spec().key);
    }
}

#[test]
fn an_agent_that_no_card_knows_holds_them_too() {
    // A Manager's helper, or an agent that was started by its own program: the word is the window's, whoever the Thread is with.
    for who in ["Helper", "some-other-agent", ""] {
        assert_eq!(said(&thread_of(who, &[]), &[], "/btw what is this"), Said::Held("btw"), "{who:?}");
        assert_eq!(said(&thread_of(who, &[]), &[], "/side what is this"), Said::Held("side"), "{who:?}");
    }
}

#[test]
fn the_line_names_the_door_by_the_cards_own_words_and_the_key_when_there_is_one() {
    assert!(!door_key().is_empty(), "the key of `Ask on the side` is in the table under the id that the palette's command has");
    assert_eq!(crate::palette::Command::AskOnTheSide.key_id(), Some("ask-on-the-side"));
    assert_eq!(crate::palette::Command::AskOnTheSide.shortcut(), Some(door_key()), "the line says the key that the palette shows beside the command");
    // Mended to the new fact (b2425): no comma after the key, since `⌘;,` read as a key of three signs.
    assert_eq!(side_door_words("btw", "\u{2318};"), "/btw is for Ask on the side. Press \u{2318}; or choose it in the palette.");
    assert_eq!(side_door_words("side", "Ctrl+;"), "/side is for Ask on the side. Press Ctrl+; or choose it in the palette.");
    // A person who took the key away is told the palette alone, with no gap where the key was.
    assert_eq!(side_door_words("btw", ""), "/btw is for Ask on the side. Choose it in the palette.");
    // The name of the door that the words use is the palette's own command, and the head of the card says it too.
    assert_eq!(crate::palette::Command::AskOnTheSide.title(), "Ask on the side");
}

#[test]
fn omps_btw_is_held_by_the_same_line_and_keeps_its_row_that_opens_omps_screen() {
    // Mended to the new fact (b2425): `/btw` typed in a Thread of omp said where omp's screen is (`is a screen of omp's terminal`); it says where the door of the side is, as
    // it does for every agent, and the other names of omp's screen keep their line (`omp_screen_tests`). The row of `/btw` in the menu is still a door to omp's screen.
    let talk = thread_of("omp", &[]);
    assert_eq!(said(&talk, &[], "/btw what is this"), Said::Held("btw"));
    assert_eq!(away_words(&talk.who, "btw", talk.screen), the_line("btw"));
    assert_eq!(
        away_words(&talk.who, "queue", talk.screen),
        "/queue is a screen of omp's terminal: type /queue and pick Open omp's Terminal, or use Show Terminal."
    );
    assert!(offers(&talk, &[], "btw", 80).iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == "btw" && away.terminal)));
}
