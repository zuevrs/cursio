//! A Manager's power follows the mode its Thread is in NOW (build76, backlog b198; the owner's answer "Да: по текущему режиму, а где он неизвестен, по
//! словам запуска"). The server hears a Thread's `Settings` frame where it hears `Hello` and `Over` (`Server::hear_output`: the one listener, no second
//! one), keeps the id of the mode for the pane, and `check_power` reads it with the Manager's words (`server_power.rs`). What is tried is the real way in:
//! a frame as `cursio acp` writes it (`chat::event_command`, with the pane's own key) fed to a Thread's test pane, and the very requests that the command
//! line sends (`server_power_tests.rs` has the same door; `vendors/power_now_tests.rs` has the reading as arithmetic).
//!
//! The panes are the server's test panes (no program, no terminal), and what the Manager was started with is said by `set_test_words`. NO request is
//! given to `handle`: a start that the cap let through would open a terminal, so `check_power` is asked, which reads the whole request as `handle` does.

use super::power_cap::{reads, set_test_words};
use super::*;
use crate::chat::{Choose, Event, Setting};
use crate::vendors::power::Level;

/// The Manager (a Thread), the helper it started (a Thread too), a person's plain shell, and a pane that is no Thread. The numbers are unusual: a pane's
/// number is the key of stores that every test of the binary shares.
const MANAGER: u32 = 3030;
const HELPER: u32 = 3031;
const SHELL: u32 = 3032;
const OTHER: u32 = 3033;

const SAFE: &[&str] = &["claude"];
const FULL: &[&str] = &["claude", "--dangerously-skip-permissions"];
const DSH: &[&str] = &["dsh"];
const GROK: &[&str] = &["grok"];
const FULL_LINE: &str = "claude --dangerously-skip-permissions";
const EDITS_LINE: &str = "claude --permission-mode acceptEdits";

fn launch(line: &str, parent: Option<u32>) -> Request {
    Request::Launch(Launch { cwd: None, name: Some(format!("pane-{MANAGER}")), input: Some(format!("{line}\r")), parent_pane: parent, idem: None })
}

fn pane_of(line: &str, parent: Option<u32>) -> Launch {
    Launch { cwd: None, name: None, input: Some(format!("{line}\r")), parent_pane: parent, idem: None }
}

fn choose(value: &str) -> Choose {
    Choose { value: value.into(), name: value.into(), note: String::new(), group: String::new() }
}

fn setting(id: &str, category: &str, current: &str) -> Setting {
    Setting { id: id.into(), name: id.into(), category: category.into(), current: current.into(), choices: vec![choose(current)], note: String::new() }
}

/// The settings of a Claude Code Thread as `cursio acp` tells them: the mode (when it has one) and a model.
fn settings(mode: Option<&str>) -> Event {
    let mut items = Vec::new();
    if let Some(current) = mode {
        items.push(Setting {
            choices: ["default", "acceptEdits", "plan", "dontAsk", "bypassPermissions"].map(choose).to_vec(),
            ..setting("mode", "mode", current)
        });
    }
    items.push(setting("model", "model", "opus"));
    Event::Settings { items }
}

type Kept = Vec<mpsc::Receiver<Vec<u8>>>;

/// A server with the Manager (a Thread, started with `words`, or with words that cannot be read), a helper that it started, and a person's shell.
fn seat(words: Option<&[&str]>) -> (Arc<Server>, Kept) {
    let server = Server::new_test_server();
    let kept = vec![
        server.add_test_pane(MANAGER, None, "cursio", Some("chat")),
        server.add_test_pane(HELPER, Some(MANAGER), "cursio", Some("chat")),
        server.add_test_shell(SHELL),
    ];
    if let Some(words) = words {
        set_test_words(MANAGER, words);
    }
    (server, kept)
}

/// Says `event` in pane `id` as the program that runs in it does: a frame with the pane's key, which the server hears as the pane's output.
fn say(server: &Server, id: u32, event: &Event) {
    let pane = server.pane(id).expect("the pane");
    let frame = crate::chat::event_command(pane.chat.as_ref().expect("a Thread has a key"), event);
    let mut inner = lock(&pane.inner);
    server.hear_output(&pane, &mut inner, frame.as_bytes());
}

fn mode_of(server: &Server, id: u32) -> Option<String> {
    lock(&server.pane(id).expect("the pane").inner).mode.clone()
}

/// What stands of the panes: how many there are, and the helper's parent and name. Each lock is let go before the next is taken: `Server::pane` takes the
/// lock of the panes itself, so a guard of it that is kept in the same expression waits for itself (the first run of this file hung on exactly that).
fn stands(server: &Server) -> (usize, Option<u32>, Option<String>) {
    let count = lock(&server.panes).len();
    let helper = server.pane(HELPER).expect("the helper is there");
    let name = lock(&helper.inner).name.clone();
    (count, helper.parent(), name)
}

fn refused(server: &Server, line: &str) -> bool {
    match server.check_power(&launch(line, Some(MANAGER))) {
        Err(said) => {
            assert!(said.starts_with("refused: a helper does not get more power than its Manager: it asked "), "{said}");
            true
        }
        Ok(()) => false,
    }
}

#[test]
fn a_manager_started_wide_and_switched_to_plan_is_refused_a_full_helper_and_may_start_a_safe_one() {
    let (server, _kept) = seat(Some(FULL));
    // Before anything is heard, and while the mode is as wide as the words: let through, as it always was.
    assert!(!refused(&server, FULL_LINE));
    say(&server, MANAGER, &settings(Some("bypassPermissions")));
    assert!(!refused(&server, FULL_LINE));
    // The person switches the Manager to plan: a helper that starts now may only read.
    say(&server, MANAGER, &settings(Some("plan")));
    assert_eq!(mode_of(&server, MANAGER).as_deref(), Some("plan"));
    assert!(refused(&server, FULL_LINE));
    assert!(refused(&server, EDITS_LINE));
    assert!(!refused(&server, "claude"), "a helper that asks for nothing goes");
    // And back: the next helper may have it all again.
    say(&server, MANAGER, &settings(Some("bypassPermissions")));
    assert!(!refused(&server, FULL_LINE));
}

#[test]
fn a_manager_started_safe_and_switched_up_may_start_a_wider_helper_up_to_that_mode() {
    let (server, _kept) = seat(Some(SAFE));
    assert!(refused(&server, FULL_LINE), "started plain, a Full helper is refused, as it always was");
    say(&server, MANAGER, &settings(Some("acceptEdits")));
    assert!(!refused(&server, EDITS_LINE));
    assert!(refused(&server, FULL_LINE), "up to the mode and not past it");
    say(&server, MANAGER, &settings(Some("bypassPermissions")));
    assert!(!refused(&server, FULL_LINE));
    // A tab is judged the same way: every pane of it against the Manager that its first pane names.
    let tab = Request::OpenTab(wire::TabSpec { panes: vec![pane_of("claude", Some(MANAGER)), pane_of(FULL_LINE, Some(MANAGER))], ..wire::TabSpec::default() });
    assert_eq!(server.check_power(&tab), Ok(()));
    say(&server, MANAGER, &settings(Some("plan")));
    assert!(server.check_power(&tab).is_err());
}

#[test]
fn the_last_frame_is_the_mode_and_a_frame_with_no_mode_takes_it_away() {
    let (server, _kept) = seat(Some(SAFE));
    assert_eq!(mode_of(&server, MANAGER), None, "nothing is heard until a Thread says it");
    say(&server, MANAGER, &settings(Some("acceptEdits")));
    assert_eq!(mode_of(&server, MANAGER).as_deref(), Some("acceptEdits"));
    say(&server, MANAGER, &settings(Some("default")));
    assert_eq!(mode_of(&server, MANAGER).as_deref(), Some("default"));
    // The Thread says its settings again with no mode in them: it has none, and the words decide again.
    say(&server, MANAGER, &settings(None));
    assert_eq!(mode_of(&server, MANAGER), None);
    // A mode is found by its category as well as by its id (an agent that calls it by another name), and the first of two is the mode, as the Thread's
    // own menu takes it.
    let named = Event::Settings { items: vec![setting("approval_preset", "mode", "full-access"), setting("mode", "mode", "plan")] };
    say(&server, MANAGER, &named);
    assert_eq!(mode_of(&server, MANAGER).as_deref(), Some("full-access"));
    // An id that is far longer than any mode's is no mode: it is only text, in a frame that may be 64 KB.
    say(&server, MANAGER, &Event::Settings { items: vec![setting("mode", "mode", &"x".repeat(5_000))] });
    assert_eq!(mode_of(&server, MANAGER), None);
}

#[test]
fn a_helper_that_is_running_is_never_changed_by_a_switch_of_its_managers_mode() {
    let (server, mut kept) = seat(Some(FULL));
    let helper_input = kept.remove(1);
    let before = stands(&server);
    for mode in ["plan", "default", "bypassPermissions", "plan"] {
        say(&server, MANAGER, &settings(Some(mode)));
    }
    // The rule is about a START. The helper is there as it was: no pane closed or parked, nothing typed into it, its own mode and name its own.
    let helper = server.pane(HELPER).expect("the helper is still there");
    assert_eq!(before, stands(&server));
    assert!(lock(&helper.inner).exited.is_none());
    assert!(helper_input.try_recv().is_err(), "nothing was typed into the helper");
    assert_eq!(mode_of(&server, HELPER), None);
    // Only the starts that come AFTER the switch are looked at: this one is refused, and the helper still runs.
    assert!(refused(&server, FULL_LINE));
    assert!(server.pane(HELPER).is_some());
}

#[test]
fn a_persons_own_start_is_never_capped_whatever_mode_the_manager_is_in() {
    let (server, _kept) = seat(Some(SAFE));
    say(&server, MANAGER, &settings(Some("plan")));
    // No parent: the person's own `cursio agent start`. A plain shell's pane: a person typed it there.
    assert_eq!(server.check_power(&launch(FULL_LINE, None)), Ok(()));
    assert_eq!(server.check_power(&launch(FULL_LINE, Some(SHELL))), Ok(()));
    let tab = Request::OpenTab(wire::TabSpec { panes: vec![pane_of(FULL_LINE, None)], ..wire::TabSpec::default() });
    assert_eq!(server.check_power(&tab), Ok(()));
    // The same line from the Manager is refused: it is the Manager's mode that is looked at, not the line.
    assert!(refused(&server, FULL_LINE));
}

#[test]
fn a_start_that_asks_for_nothing_reads_nothing_even_when_a_mode_is_heard() {
    let (server, _kept) = seat(Some(FULL));
    say(&server, MANAGER, &settings(Some("plan")));
    let before = reads();
    assert!(!refused(&server, "claude"));
    assert!(!refused(&server, "htop"));
    assert_eq!(reads(), before, "the process tree is read only for a start that asks for more than a plain one");
    assert!(refused(&server, FULL_LINE));
    assert_eq!(reads(), before + 1);
}

#[test]
fn unknown_is_never_refused_whatever_mode_it_says_except_the_one_mode_that_its_card_knows() {
    // dsh says nothing of its start words, so it is never refused; its read-only mode is the one thing the card knows.
    let (server, _kept) = seat(Some(DSH));
    assert!(!refused(&server, FULL_LINE));
    say(&server, MANAGER, &settings(Some("agent")));
    assert!(!refused(&server, FULL_LINE), "a mode that says nothing leaves it unknown");
    say(&server, MANAGER, &settings(Some("plan")));
    assert!(refused(&server, FULL_LINE));
    // Grok has no row, and says nothing: no mode makes it a Manager that is refused.
    let (server, _kept) = seat(Some(GROK));
    for mode in ["plan", "default", "yolo"] {
        say(&server, MANAGER, &settings(Some(mode)));
        assert!(!refused(&server, FULL_LINE), "{mode}");
    }
}

#[test]
fn a_manager_that_cannot_be_read_counts_safe_whatever_mode_it_says() {
    // Its own test: what a test says of a pane's words is kept for the thread (`set_test_words`), so a pane that must have none cannot come after a pane
    // of the same number that was given some (it was a part of the test above, and read as grok: the first run of this file failed on that).
    let (server, _kept) = seat(None);
    assert!(refused(&server, FULL_LINE));
    say(&server, MANAGER, &settings(Some("bypassPermissions")));
    assert!(refused(&server, FULL_LINE), "a mode that it says cannot make it more than Safe");
    // And a start that asks for nothing known is never refused, in any mode.
    assert!(!refused(&server, "htop"));
}

#[test]
fn an_approving_thread_stays_full_and_a_mode_that_no_row_names_is_read_by_the_words() {
    let approving = &["/Users/me/cursio", "acp", "--approve", "all", "--", "npx", "-y", "@agentclientprotocol/claude-agent-acp"][..];
    let (server, _kept) = seat(Some(approving));
    say(&server, MANAGER, &settings(Some("plan")));
    assert!(!refused(&server, FULL_LINE), "`--approve all` answers every ask, and leaving plan mode is one");
    let (server, _kept) = seat(Some(FULL));
    say(&server, MANAGER, &settings(Some("auto")));
    assert!(!refused(&server, FULL_LINE), "`auto` is no row, so the words decide");
    let (server, _kept) = seat(Some(SAFE));
    say(&server, MANAGER, &settings(Some("auto")));
    assert!(refused(&server, FULL_LINE));
}

#[test]
fn only_a_frame_with_the_panes_own_key_and_a_whole_one_sets_the_mode() {
    let (server, _kept) = seat(Some(SAFE));
    let pane = server.pane(MANAGER).expect("the pane");
    let key = pane.chat.as_ref().expect("a Thread has a key").reveal().to_string();
    let json = serde_json::to_string(&settings(Some("bypassPermissions"))).expect("an event is JSON");
    let hear = |bytes: &[u8]| {
        let mut inner = lock(&pane.inner);
        server.hear_output(&pane, &mut inner, bytes);
    };
    // Another pane's key, no key, a key that is not whole, and the same words as plain output: nobody's.
    hear(format!("\u{1b}]7700;{};{json}\u{7}", "0".repeat(32)).as_bytes());
    hear(format!("\u{1b}]7700;{json}\u{7}").as_bytes());
    hear(format!("\u{1b}]7700;{};{json}\u{7}", &key[..31]).as_bytes());
    hear(json.as_bytes());
    assert_eq!(mode_of(&server, MANAGER), None);
    assert!(refused(&server, FULL_LINE));
    // With the right key, words that are not a whole Settings event are nothing either.
    for broken in [
        r#"{"t":"settings","items":"x"}"#,
        r#"{"t":"settings","items":[{"id":"mode"}]}"#,
        r#"{"t":"settings""#,
        r#"{"t":"settings","items":[]} extra"#,
        r#"{"t":"settings","items":[{"id":"mode","name":"Mode","category":"mode","current":7,"choices":[]}]}"#,
        r#"{"t":"settings"}"#,
    ] {
        hear(format!("\u{1b}]7700;{key};{broken}\u{7}").as_bytes());
        assert_eq!(mode_of(&server, MANAGER), None, "{broken}");
    }
    assert!(refused(&server, FULL_LINE));
    // The same frame with the key is heard, and the cap follows.
    hear(format!("\u{1b}]7700;{key};{json}\u{7}").as_bytes());
    assert_eq!(mode_of(&server, MANAGER).as_deref(), Some("bypassPermissions"));
    assert!(!refused(&server, FULL_LINE));
}

#[test]
fn a_pane_that_is_no_thread_hears_no_mode_whatever_it_prints() {
    let server = Server::new_test_server();
    let _kept = server.add_test_pane(OTHER, None, "claude", None);
    let pane = server.pane(OTHER).expect("the pane");
    assert!(pane.chat.is_none(), "a pane that was not started to run a Thread has no key");
    let json = serde_json::to_string(&settings(Some("bypassPermissions"))).expect("an event is JSON");
    for key in ["a".repeat(32), "0".repeat(32), String::new()] {
        let frame = format!("\u{1b}]7700;{key};{json}\u{7}");
        let mut inner = lock(&pane.inner);
        server.hear_output(&pane, &mut inner, frame.as_bytes());
        assert_eq!(inner.mode, None);
    }
}

#[test]
fn a_thread_that_is_over_has_no_mode_and_hears_none_after() {
    let (server, _kept) = seat(Some(FULL));
    say(&server, MANAGER, &settings(Some("plan")));
    assert!(refused(&server, FULL_LINE));
    say(&server, MANAGER, &Event::Over);
    assert_eq!(mode_of(&server, MANAGER), None);
    assert!(!refused(&server, FULL_LINE), "the words decide again");
    say(&server, MANAGER, &settings(Some("plan")));
    assert_eq!(mode_of(&server, MANAGER), None, "a Thread that is over says no more");
}

#[test]
fn the_command_line_reads_the_words_only_so_it_differs_from_the_door_in_one_direction_each() {
    // `control::power_verdict_among` judges `worktree new --agent` and `--machine` starts from the list of panes that the server gives it, and
    // `PaneInfo` (`wire.rs`) carries no mode. The server's door is the look that every start passes, so the difference is a worktree that is made
    // before the door refuses (a Manager switched DOWN), and a start that the command line refuses and the door would have let through (a Manager
    // switched UP). It is not mended here: the one way is a field of `PaneInfo` that says the mode, which `power_verdict_among` would pass to
    // `verdict_in`. When that comes, this test is the one to change, to `(true, true)` and `(false, false)`.
    let config = config::Config::load().0;
    let asks = |server: &Server, words: &[&str]| {
        let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        let door = server.check_power(&launch(FULL_LINE, Some(MANAGER))).is_err();
        let line = crate::control::power_verdict_among(&server.infos(), &config, MANAGER, Level::Full, |_| Some(words.clone())).is_err();
        (door, line)
    };
    let (server, _kept) = seat(Some(FULL));
    say(&server, MANAGER, &settings(Some("plan")));
    assert_eq!(asks(&server, FULL), (true, false));
    let (server, _kept) = seat(Some(SAFE));
    say(&server, MANAGER, &settings(Some("bypassPermissions")));
    assert_eq!(asks(&server, SAFE), (false, true));
}
