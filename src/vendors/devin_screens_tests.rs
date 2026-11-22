//! The screens that the real Devin CLI drew (3000.14.30821, 2026-11-21, with no account of anybody's), as the capture of each kept them: the words, the marks and the order of the lines
//! (the paths are those of a made-up home, `/Users/ann`, and nothing else is changed), and what the card and the screen reader of Cursio make of them. The WALL, the TRUST question that comes
//! after a login, the READY screen, and the theme question that its own screen asked first in a window of Cursio (its words are what that window's picture showed: the capture of it is a picture
//! and not text, so its marks are not here).

use super::VendorId;
use crate::agent_sense::{self, Seen};

/// What it draws until it is signed in (the WALL): the title over its mark, then a choice of three ways to log in with a line under each, and the keys.
const WALL: &str = "
⠀⣴⣾⣶⡄⠀⠀⠀⠀
⠀⠛⠿⠟⠻⣶⣾⣶⡄  Devin CLI
⠀⣤⣶⣦⣴⠿⢿⠿⠃  v3000.14.30821
⠀⠻⢿⠿⠃⠀⠀⠀⠀

 How would you like to log in?

 ❭ 1 Log in with browser
     Recommended for most users
   2 Paste a token manually
     For SSH or remote sessions without browser access
   3 Log in with Windsurf for Enterprise
     For enterprise customers only

 ↑↓ select · ↵ confirm · esc cancel
";

/// What it drew right after a login, and the TRUST question of the folder under it (the same question as when the program is started at once in a folder that it has not met).
const TRUST: &str = "
 ✓ Logged in.
 ▲ Restart your shell or run: source /Users/ann/.zshrc. Then run devin to get started.

 ✱ Do you trust the authors of this directory?
   For security, devin should not be run in directories with untrusted content.

 /private/tmp/ann_work/devin_tui

 ❭ 1 Yes, trust
   2 No, exit

 ↑↓ select · ↵ confirm · esc cancel
";

/// The first question that its own screen asked in a window of Cursio, from the picture of it: a preview of a change in two colours, the question, four answers and the keys (the line of the
/// keys there has no `esc cancel`).
const THEME: &str = "
Preview:
1   fn main() {
2 -     println!(\"Hello\");
2 +     println!(\"Hello, world!\");
3   }

Detected light theme but configured for dark. Switch?

❭ 1 Yes, switch theme
  2 No, keep current
  3 Yes, always auto-detect
  4 No, don't ask again

↑↓ select · ↵ confirm
";

/// What it draws when it is READY, after a turn: the title over its mark, the line that was typed, the answer, the folder, a rule that carries the last prompt, the line where a message is typed
/// and the foot with the model's name (`SWE-1.6 Fast`, a setting of that account and not a fact of the program) and the keys.
const READY: &str = "
 ✓ Trust /private/tmp/ann_work/devin_tui?

⠀⣴⣾⣶⡄⠀⠀⠀⠀
⠀⠛⠿⠟⠻⣶⣾⣶⡄  Devin CLI
⠀⣤⣶⣦⣴⠿⢿⠿⠃  v3000.14.30821
⠀⠻⢿⠿⠃⠀⠀⠀⠀

❭ reply with the single word PONG

 PONG

 ⏺ /private/tmp/ann_work/devin_tui
────────────────────────────────────────────────────────────────────────────────────── reply with the single word PONG ─
❭ Ask Devin to build features, fix bugs, or work on your code
────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
SWE-1.6 Fast                              Use Shift+Tab to cycle permission modes, and /plan and /ask to switch profiles
";

fn card() -> &'static super::VendorSpec {
    VendorId::Devin.spec()
}

#[test]
fn the_wall_is_what_the_card_tells_a_person_to_sign_in_past_and_it_names_the_same_login() {
    // The line that the card gives for signing in is the program's own command, and the wall offers that login in its first way (a browser opens).
    assert_eq!(card().sign_in, "devin auth login");
    assert!(WALL.contains("How would you like to log in?") && WALL.contains("1 Log in with browser"), "the wall offers the browser way first");
    // Its other way over ssh, where no browser can open, is on its page (`--force-manual-token-flow`), and the wall offers it as pasting a token, saying what it is for.
    assert!(WALL.contains("2 Paste a token manually") && WALL.contains("For SSH or remote sessions without browser access"));
    // What says it is signed in, once the wall is past: a key in the environment, or the file that the program keeps (a run with that file in its home said `Logged in (via Devin)`).
    assert!(card().first_screen.signed_in.vars.contains(&"WINDSURF_API_KEY"), "a key in the environment says it is signed in");
    assert_eq!(card().first_screen.signed_in.files, [".local/share/devin/credentials.toml"], "and so does its credentials file, which is not opened");
}

#[test]
fn what_setting_it_up_gives_is_what_every_agent_with_hooks_gives_and_its_program_must_be_here() {
    let first = card().first_screen;
    assert_eq!(first.gives, "Shows when it works, waits for you or asks");
    assert!(!first.tells_by_itself, "a pane of its own screen is told by its hooks, and not by itself");
    assert!(first.needs_its_program, "the folder `~/.config/devin` stays when the program is gone");
    // `PermissionRequest` is the event that says it asks, and no run made one: the card says it on its docs' word, and this is the one place that says it was not seen.
    assert!(first.tells_when_it_asks, "STANDARD's true, resting on the docs and not on a run");
    assert!(super::devin::DEVIN_EVENTS.contains(&"PermissionRequest"));
}

#[test]
fn the_wall_and_the_ready_screen_are_not_guessed_to_be_at_work_or_asking() {
    // `agent_sense::seen` is what Cursio goes by for an agent that says nothing (its hooks are not set up yet): neither says "esc to interrupt" or one of the words of a permission,
    // so neither is read as work or as an ask.
    for (name, screen) in [("the wall", WALL), ("the ready screen", READY)] {
        assert_eq!(agent_sense::seen(screen), None::<Seen>, "{name}");
    }
}

/// Mended to the new fact (the question is read now): the TRUST question is a question for the person, and the window of Cursio showed no `Needs you` while it was up (the pane's head had no
/// badge in the picture of it); `agent_sense` has its words now, and the screen after the answer is the READY one, which asks nothing.
#[test]
fn the_trust_question_needs_the_person_until_it_is_answered() {
    assert_eq!(agent_sense::seen(TRUST), Some(Seen::Asking));
    assert_eq!(agent_sense::seen(READY), None::<Seen>, "the screen after the answer");
}

/// Numbers that no other test of the binary uses (the stores that every test shares are read by pane number).
const MANAGER: u32 = 2350;
const HELPER: u32 = 2360;

fn seat(screen: &str) -> std::sync::Arc<crate::server::Server> {
    let server = crate::server::Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    let _helper = server.add_test_pane(HELPER, None, "devin", None);
    show(&server, screen);
    server
}

fn show(server: &crate::server::Server, screen: &str) {
    server.feed_test_pane(HELPER, &format!("\x1b[2J\x1b[H{}", screen.replace('\n', "\r\n")));
}

/// What the typing guard decides for the Manager's first prompt, as `agent start --prompt` sends it.
fn first_prompt(server: &crate::server::Server) -> crate::server::InputDecision {
    let text = "fix the failing build".to_string();
    server.gate_input(HELPER, Some(MANAGER), false, false, crate::server::HeldInput::Say { text, enter: true }, std::time::Instant::now())
}

#[test]
fn a_first_prompt_waits_at_the_trust_question_and_goes_once_the_ready_screen_is_there() {
    use crate::server::InputDecision;
    // Typed into the question, the first letters of a prompt would be read by a screen whose answers are numbers and keys, and its last answer is to exit.
    let server = seat(TRUST);
    let held = first_prompt(&server);
    assert!(matches!(&held, InputDecision::Refuse(words) if words.starts_with("refused: ") && words.contains("the user's to allow")), "{held:?}");
    show(&server, READY);
    assert_eq!(first_prompt(&server), InputDecision::Send, "the question is answered and the prompt is still held");
}

#[test]
fn the_trust_question_is_a_menu_of_its_two_answers_that_no_key_of_cursio_answers() {
    let menu = crate::menu::find(TRUST).expect("the guard reads the question");
    assert_eq!(menu.question.as_deref(), Some("Do you trust the authors of this directory?"));
    assert_eq!(menu.options, ["Yes, trust", "No, exit"]);
    for option in 0..menu.options.len() {
        assert!(crate::menu::answer(&menu, option).is_empty(), "the answer is the person's: offer {option}");
    }
    assert_eq!(crate::menu::find(READY), None, "the screen after the answer asks nothing");
}

#[test]
fn the_theme_question_that_its_own_screen_asks_first_is_read_as_a_question_by_one_of_its_answers() {
    // The window showed `Needs you` while it was up, and the word that did it is the fourth answer: "don't ask again" is one of the phrases that a permission is asked with (`agent_sense::ASK`).
    // That the badge shows is the effect that was seen; that it is for THIS reason is read from the lists and not from a change that was made to them.
    assert_eq!(agent_sense::seen(THEME), Some(Seen::Asking));
    assert_eq!(agent_sense::seen(&THEME.replace("No, don't ask again", "No, stop asking")), None, "without that answer the question would not have been seen");
}

// The head of a pane is the window's (`rail`), which the headless build has not.
#[cfg(feature = "gui")]
#[test]
fn the_head_of_a_devin_pane_offers_to_set_it_up_until_the_hooks_are_in_then_asks_for_a_restart_and_then_says_nothing() {
    use crate::rail::{Silence, silence_of};
    use crate::welcome::{Agent, Standing};
    let devin = Agent::from(VendorId::Devin);
    // Nothing of Cursio's in its `config.json`, some of it, or a part of it not trusted: the head says `Can't see its state` and has the button that puts the hooks there.
    for standing in [Standing::Open, Standing::Some(2, 6), Standing::Untrusted, Standing::Old] {
        for seen in [false, true] {
            assert_eq!(silence_of(devin, &standing, seen), Some(Silence::SetUp(devin)), "{standing:?}");
        }
    }
    // The hooks are in and this one began before them: it says how it is from its next start. One that began after them has nothing to say of its silence.
    assert_eq!(silence_of(devin, &Standing::Done, true), Some(Silence::Restart(devin)));
    assert_eq!(silence_of(devin, &Standing::Done, false), None);
    // Before its hooks existed the card told Cursio how it was by itself, and the head said nothing at all: now it is a card like Claude Code's.
    assert_eq!(silence_of(devin, &Standing::Itself, true), None, "a card that tells by itself is never silent");
}
