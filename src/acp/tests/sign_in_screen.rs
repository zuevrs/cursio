//! The card that says an agent is not signed in, read back off the pane's screen as the rail's card reads it (`menu::find`). The screen of a pane begins with what
//! its shell echoed of the line that started the program, and that echo, or any other line that stands right above the card, is not the card's question.

use super::*;

/// The line that Windows PowerShell is typed to start Codex (`os_shell::with_bin_for` writes this form, with the `&`), after the prompt of a folder of a build.
const POWERSHELL: &str = r#"PS C:\cp\out\w1116d\0.1.0-alpha.4\stage> & "$env:CURSIO_BIN" acp --name "Codex" -- npx -y @agentclientprotocol/codex-acp"#;
/// The same start on a shell whose prompt is a plain `$ `.
const PLAIN: &str = r#"$ "$CURSIO_BIN" acp --name "Codex" -- npx -y @agentclientprotocol/codex-acp"#;

/// What a terminal of `columns` columns shows of a line that was typed into it: the rows it breaks into, as the text of a screen has them (no blanks at the end).
fn echoed(line: &str, columns: usize) -> String {
    let letters: Vec<char> = line.chars().collect();
    letters.chunks(columns).map(|row| row.iter().collect::<String>().trim_end().to_string()).collect::<Vec<_>>().join("\n")
}

/// What the engine wrote, as a terminal shows it once the moves in it are made: `ESC [ n A` goes up n rows (the engine writes it before `ESC [ J`, which clears from there
/// down), so a card that was answered is gone and what stood above it stays.
fn as_shown(written: &str) -> String {
    let mut rows = vec![String::new()];
    let mut chars = written.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\x1b' if chars.peek() == Some(&'[') => {
                chars.next();
                let mut count = String::new();
                for next in chars.by_ref() {
                    if next.is_ascii_alphabetic() {
                        if next == 'A' {
                            let at = (rows.len() - 1).saturating_sub(count.parse().unwrap_or(1));
                            rows.truncate(at + 1);
                            rows[at].clear();
                        }
                        break;
                    }
                    count.push(next);
                }
            }
            '\n' => rows.push(String::new()),
            '\r' => {}
            other => rows.last_mut().expect("a row").push(other),
        }
    }
    rows.join("\n")
}

/// What the real Codex adapter answered to `initialize` (`wires/codex-2.3.0-handshake.jsonl`): its three ways, `API Key`, `ChatGPT` and `ChatGPT (device code)`.
fn codex_hello() -> Value {
    let record: Value = serde_json::from_str(include_str!("wires/codex-2.3.0-handshake.jsonl").lines().nth(1).expect("the answer to initialize")).expect("JSON");
    serde_json::from_str(record["line"].as_str().expect("a frame")).expect("JSON")
}

/// A Thread of Codex that was refused a session for want of a login, with a person there to ask: `why` is what the agent said.
fn signed_out(why: &str) -> Talk {
    let mut talk = Talk::new(Options { name: Some("Codex".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(codex_hello());
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": why}}));
    talk
}

/// What the rail's card makes of the pane: the list on its screen, whose question must be the card's own words, the same as what the rail was told, so that it is said once.
fn read(pane: &str, talk: &Talk) -> menu::Menu {
    let menu = menu::find(pane).unwrap_or_else(|| panic!("a list to choose from in\n{pane}"));
    assert_eq!(menu.question.as_deref(), Some("Codex is not signed in"), "the pane:\n{pane}");
    assert_eq!(menu.options.len(), 3, "the pane:\n{pane}");
    assert!(menu.options[0].starts_with("API Key") && menu.options[2].starts_with("ChatGPT (device code)"), "{:?}", menu.options);
    let told = talk.told.iter().rev().find_map(|told| told.message.as_deref()).expect("the rail was told what waits");
    assert!(menu::says_the_question(told, "Codex is not signed in"), "{told}");
    menu
}

#[test]
fn the_question_of_the_sign_in_card_is_not_the_echo_of_the_line_that_started_the_agent() {
    // His screen: the prompt of PowerShell and our start line, broken at the 80th column, then what the engine wrote.
    let talk = signed_out("Authentication required");
    let pane = format!("{}\n{}", echoed(POWERSHELL, 80), as_shown(&talk.screen));
    assert!(pane.starts_with("PS C:\\cp\\out\\w1116d\\0.1.0-alpha.4\\stage> & \"$env:CURSIO_BIN\" acp --name \"Codex\"\n-- npx -y"), "the premise:\n{pane}");
    assert!(pane.contains("Authentication required"), "what the agent said stays on the screen:\n{pane}");
    let menu = read(&pane, &talk);
    assert_eq!(menu.cursor, Some(0));
    // Wider, where the line is one row; and a shell whose prompt is a plain `$ `.
    for (start, columns) in [(POWERSHELL, 120), (POWERSHELL, 100), (PLAIN, 80), (PLAIN, 40)] {
        read(&format!("{}\n{}", echoed(start, columns), as_shown(&talk.screen)), &talk);
    }
    // Nothing said of why: the card is right under the echo.
    let bare = signed_out("");
    read(&format!("{}\n{}", echoed(POWERSHELL, 80), as_shown(&bare.screen)), &bare);
}

#[test]
fn the_card_that_comes_back_after_a_way_failed_is_read_by_its_own_question() {
    let mut talk = signed_out("Authentication required");
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    assert_eq!(talk.sent.last().unwrap()["method"], "authenticate", "the way that was chosen is asked of the agent");
    let id = talk.sent.last().unwrap()["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "no key in the environment"}}));
    let pane = format!("{}\n{}", echoed(POWERSHELL, 80), as_shown(&talk.screen));
    assert!(pane.contains("signing in failed: no key in the environment"), "the premise: the note of the way that failed stands above the card:\n{pane}");
    assert_eq!(pane.matches("Codex is not signed in").count(), 1, "the premise: the first card is gone from the screen:\n{pane}");
    read(&pane, &talk);
}

#[test]
fn what_the_agent_says_of_why_stays_where_it_said_it_even_where_it_names_the_start_line() {
    // Words of its own that mention `acp --name` in the middle of a sentence are the agent's to say: they are on the screen as it said them, and the card is still its own.
    let why = r#"Authentication required: start it again with "$CURSIO_BIN" acp --name Codex once you are signed in"#;
    let talk = signed_out(why);
    let pane = format!("{}\n{}", echoed(POWERSHELL, 80), as_shown(&talk.screen));
    assert!(pane.contains("start it again with"), "{pane}");
    read(&pane, &talk);
}

#[test]
fn the_echo_of_a_shell_is_told_from_the_words_of_an_agent() {
    // His two rows as the card broke them, and the one row they are made of.
    for echo in [
        r#"PS C:\cp\out\w1116d\0.1.0-alpha.4\stage> &"#,
        r#""$env:CURSIO_BIN" acp --name "Codex""#,
        r#"PS C:\cp\out\w1116d\0.1.0-alpha.4\stage> & "$env:CURSIO_BIN" acp --name "Codex""#,
        // The prompts of other shells, and our start line with none.
        r"C:\cp\out>",
        r#"C:\cp\out> "%CURSIO_BIN%" acp --name "Codex" -- codex --acp"#,
        r#""%CURSIO_BIN%" acp --name "Codex""#,
        PLAIN,
        r#"zuevrs@mac proj % "$CURSIO_BIN" acp --name "Codex""#,
    ] {
        assert!(menu::is_shell_echo(echo), "{echo}");
    }
    // Words of an agent that name the line in the middle of a sentence stay, and so do a command that a dialog shows after a `$ `, a path, and the card's own question.
    for said in [
        "To sign in by hand run acp --name Codex yourself",
        r#"Start it again with "$CURSIO_BIN" acp --name Codex"#,
        "Cursio starts the agent with acp --name and its own name",
        "$ cargo test --lib",
        r"C:\cp\out\w1116d",
        "Codex is not signed in",
        "",
    ] {
        assert!(!menu::is_shell_echo(said), "{said}");
    }
}

#[test]
fn a_list_right_under_the_echo_has_no_title_to_read_and_one_with_a_title_of_its_own_keeps_it() {
    // A card that nothing sets apart from the echo above it, as another card on the screen of a fresh pane would be: what stands together over the list reaches back to
    // the shell, and the shell's words are not its title.
    let pane = format!("{}\n    │ Authentication required\nCodex is not signed in\n ❯ 1. API Key\n   2. ChatGPT\n   ↑/↓ to select · Enter to confirm · Esc to cancel\n", echoed(POWERSHELL, 80));
    let menu = menu::find(&pane).expect("a list");
    assert_eq!((menu.question, menu.options), (None, vec!["API Key".to_string(), "ChatGPT".to_string()]), "{pane}");
    // A title that the program drew, under a line of its own, is read as it was: the top of what stands together.
    let titled = format!("{}\n\nChoose a way\n    Use the arrows\n ❯ 1. API Key\n   2. ChatGPT\n   ↑/↓ to select\n", echoed(POWERSHELL, 80));
    assert_eq!(menu::find(&titled).expect("a list").question.as_deref(), Some("Choose a way"));
}
