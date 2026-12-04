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

// Mended to the NEW fact (build224): the Manager that was started at the floor was a plain `claude`. That one begins in `auto` now (the adapter 0.101.0) and is `Edits`
// (`PowerTable::bare`), so the Manager that was started so as to ask is the one that was started in `plan`.
const SAFE: &[&str] = &["claude", "--permission-mode", "plan"];
const FULL: &[&str] = &["claude", "--dangerously-skip-permissions"];
const DSH: &[&str] = &["dsh"];
const GROK: &[&str] = &["grok"];
const FULL_LINE: &str = "claude --dangerously-skip-permissions";
const EDITS_LINE: &str = "claude --permission-mode acceptEdits";

fn launch(line: &str, parent: Option<u32>) -> Request {
    Request::Launch(Launch { cwd: None, name: Some(format!("pane-{MANAGER}")), input: Some(format!("{line}\r")), parent_pane: parent, idem: None, tab: false })
}

fn pane_of(line: &str, parent: Option<u32>) -> Launch {
    Launch { cwd: None, name: None, input: Some(format!("{line}\r")), parent_pane: parent, idem: None, tab: false }
}

fn choose(value: &str) -> Choose {
    Choose { value: value.into(), name: value.into(), note: String::new(), group: String::new() }
}

fn setting(id: &str, category: &str, current: &str) -> Setting {
    Setting { id: id.into(), name: id.into(), category: category.into(), current: current.into(), choices: vec![choose(current)], note: String::new() }
}

/// The settings of a Claude Code Thread as `cursio acp` tells them: the mode (when it has one) and a model. The five modes are the ones that
/// claude-agent-acp 0.99.0 offers (fix130, g1: it has `auto` and no `dontAsk`); the server reads only the id that is current.
fn settings(mode: Option<&str>) -> Event {
    let mut items = Vec::new();
    if let Some(current) = mode {
        items.push(Setting {
            choices: ["default", "acceptEdits", "plan", "auto", "bypassPermissions"].map(choose).to_vec(),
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

#[cfg(unix)]
fn mode_of(server: &Server, id: u32) -> Option<String> {
    lock(&server.pane(id).expect("the pane").inner).mode.clone()
}

/// What stands of the panes: how many there are, and the helper's parent and name. Each lock is let go before the next is taken: `Server::pane` takes the
/// lock of the panes itself, so a guard of it that is kept in the same expression waits for itself (the first run of this file hung on exactly that).
#[cfg(unix)]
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

#[cfg(unix)]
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
    // Mended to the NEW fact (build224): a plain `claude` is not a helper that asks for nothing any more. It begins in `auto`, so it asks to change files and is refused
    // under a Manager that is in plan; the helper that names the mode `plan` is the one that asks for nothing.
    assert!(!refused(&server, "claude --permission-mode plan"), "a helper that asks for nothing goes");
    assert!(refused(&server, "claude"), "a helper that names no mode begins in auto and is refused under plan");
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

#[cfg(unix)]
#[test]
fn a_manager_in_auto_may_start_a_helper_that_edits_and_not_one_that_bypasses() {
    // fix130, g1. Claude Code's `auto` (claude-agent-acp 0.99.0 offers it, read on 2026-10-29) is `Edits` on the card: before that the card had no row for it,
    // the server kept the id and `check_power` fell back to the words the Manager was started with, so a Manager started plain was held under what its mode
    // allows, and one started with the bypass was let start the bypass in a mode that does not give it. Whatever it was started with, the mode decides.
    for started in [SAFE, FULL] {
        let (server, _kept) = seat(Some(started));
        say(&server, MANAGER, &settings(Some("auto")));
        assert_eq!(mode_of(&server, MANAGER).as_deref(), Some("auto"));
        assert!(!refused(&server, EDITS_LINE), "a helper that edits goes, under {started:?}");
        assert!(!refused(&server, "claude --permission-mode auto"), "a helper in auto itself goes, under {started:?}");
        // (Said as "asks for nothing" before build224; a plain `claude` asks for what `auto` allows, which is exactly the Manager's mode, so it goes all the same.)
        assert!(!refused(&server, "claude"), "a helper that names no mode begins in auto itself and goes, under {started:?}");
        assert!(refused(&server, FULL_LINE), "a helper with the bypass flag does not, under {started:?}");
        assert!(refused(&server, "claude --permission-mode bypassPermissions"), "nor one with the bypass mode, under {started:?}");
        // The words of the refusal say the mode, in the agent's own word.
        let said = server.check_power(&launch(FULL_LINE, Some(MANAGER))).expect_err("refused");
        assert!(said.contains("is in auto mode, which has less"), "{said}");
    }
    // And out of `auto` the next helper is judged by the new mode: the person put the Thread in plan, and a helper that edits is held back.
    let (server, _kept) = seat(Some(SAFE));
    say(&server, MANAGER, &settings(Some("auto")));
    assert!(!refused(&server, EDITS_LINE));
    say(&server, MANAGER, &settings(Some("plan")));
    assert!(refused(&server, EDITS_LINE));
}

#[cfg(unix)]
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

#[cfg(unix)]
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
    // (Mended to the NEW fact, build224: the start that asks for nothing is the one that names `plan`; a plain `claude` asks for `Edits`.)
    assert!(!refused(&server, "claude --permission-mode plan"));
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
    // Mended to the NEW fact (pack_grok_real_look_card_m): Grok said nothing here, and nothing was refused under it. Its card has the words of its real help now but still no row for a mode (the `session/new`
    // of 1.0.89 lists none), so no mode changes what it is: a plain start of it is Safe whatever mode is said, and a Full helper is refused under it.
    let (server, _kept) = seat(Some(GROK));
    for mode in ["plan", "default", "yolo"] {
        say(&server, MANAGER, &settings(Some(mode)));
        assert!(refused(&server, FULL_LINE), "{mode}");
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
    // Mended to the NEW fact (fix130, g1): this used `auto` as the mode that no row names; it is a row now (`a_manager_in_auto_...` below), so the mode
    // here is `manual`, Claude Code's word for `default`, which the adapter does not offer and no row names.
    let (server, _kept) = seat(Some(FULL));
    say(&server, MANAGER, &settings(Some("manual")));
    assert!(!refused(&server, FULL_LINE), "`manual` is no row, so the words decide");
    let (server, _kept) = seat(Some(SAFE));
    say(&server, MANAGER, &settings(Some("manual")));
    assert!(refused(&server, FULL_LINE));
}

#[cfg(unix)]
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

#[cfg(unix)]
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
fn the_command_line_reads_the_mode_the_server_tells_of_the_manager_as_the_door_does() {
    // `control::power_verdict_among` judges `worktree new --agent` and `--machine` starts from the list of panes that the server gives it. Mended to the NEW
    // fact (build76, `PaneInfo.mode`): this test said that the list carries no mode, so that the command line read the words only and the two differed in one
    // direction each (a Manager switched DOWN to plan was let through by the command line and refused by the door, one switched UP the other way about, as
    // `(true, false)` and `(false, true)`). The list says the mode that the server heard now, and both ask the one `verdict_in` with it: the same answer
    // and the same words.
    let config = config::Config::load().0;
    let asks = |server: &Server, words: &[&str]| {
        let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        let door = server.check_power(&launch(FULL_LINE, Some(MANAGER))).err();
        let line = crate::control::power_verdict_among(&server.infos(), &config, MANAGER, Level::Full, |_| Some(words.clone())).err();
        (door, line)
    };
    let (server, _kept) = seat(Some(FULL));
    say(&server, MANAGER, &settings(Some("plan")));
    let (door, line) = asks(&server, FULL);
    assert_eq!(door, line, "the command line and the door say the same of a Manager switched down");
    assert!(door.as_deref().is_some_and(|said| said.contains("is in plan mode, which has less")), "{door:?}");
    let (server, _kept) = seat(Some(SAFE));
    say(&server, MANAGER, &settings(Some("bypassPermissions")));
    assert_eq!(asks(&server, SAFE), (None, None), "and of a Manager switched up");
}

// ---- the list of panes that the command line is given (build76, `PaneInfo.mode`) ----------------------------------------------------------
//
// `worktree new --agent` and a start with `--machine` both end in `control::check_helper_power`, which asks the local server for its panes and judges
// the start by `power_verdict_among`. The server itself cannot be asked from a test (the command connects to the computer's own socket), so each door
// is tried with what it types and the list of panes that the server would give it.

const MANAGER_NAME: &str = "lead";

/// The panes of a local server as the command line is told of them: the Manager (an agent: its foreground is a known agent's, so that it is one even where
/// its words cannot be read; it said it is in `mode`), and a person's shell.
fn listed(mode: Option<&str>) -> Vec<PaneInfo> {
    vec![
        PaneInfo { process: "claude".into(), name: Some(MANAGER_NAME.into()), mode: mode.map(str::to_string), ..crate::wire::pane_info_for_test(MANAGER) },
        crate::wire::pane_info_for_test(SHELL),
    ]
}

/// What the command line says of the start that types `lines`, from `panes`, when the Manager was started with `words`.
fn line_says(panes: &[PaneInfo], lines: &[&str], words: &[&str]) -> Result<(), String> {
    let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    let asked = crate::vendors::power::asked_by_all(lines.iter().copied());
    crate::control::power_verdict_among(panes, &config::Config::default(), MANAGER, asked, |info| (info.id == MANAGER).then(|| words.clone()))
}

fn refusal_in(mode: &str) -> String {
    format!("refused: a helper does not get more power than its Manager: it asked for full access and {MANAGER_NAME} is in {mode} mode, which has less; ask the user to start it")
}

#[cfg(unix)]
#[test]
fn worktree_new_agent_is_judged_by_the_mode_that_the_list_of_panes_gives_its_manager() {
    // The line of an `[[agents]]` entry as `worktree new --agent` has it (`worktree/power_tests.rs` has the same line), asked before the folder is made.
    let line = "sh -c 'claude --dangerously-skip-permissions'";
    // Started wide and put in plan: refused, and the words say which mode held the helper back.
    assert_eq!(line_says(&listed(Some("plan")), &[line], FULL), Err(refusal_in("plan")));
    // Before the Thread said any mode, and in a mode as wide as the words: let through, as it was.
    assert_eq!(line_says(&listed(None), &[line], FULL), Ok(()));
    assert_eq!(line_says(&listed(Some("bypassPermissions")), &[line], FULL), Ok(()));
    // Started plain and put in a wider mode: up to that mode, and not past it.
    assert_eq!(line_says(&listed(Some("bypassPermissions")), &[line], SAFE), Ok(()));
    assert_eq!(line_says(&listed(Some("default")), &[line], SAFE), Err(refusal_in("default")));
    // A mode that no row of the card names is read by the words (`manual` is Claude Code's word for `default`, and no id of the adapter).
    assert_eq!(line_says(&listed(Some("manual")), &[line], FULL), Ok(()));
    assert!(line_says(&listed(Some("manual")), &[line], SAFE).is_err());
    // `auto` is a row since fix130 (g1), and is `Edits`: it holds back a helper that asks for full access, though the Manager was started with the bypass
    // (the mode takes the place of the words), and lets through a helper that asks for edits only.
    assert_eq!(line_says(&listed(Some("auto")), &[line], FULL), Err(refusal_in("auto")));
    assert_eq!(line_says(&listed(Some("auto")), &["sh -c 'claude --permission-mode acceptEdits'"], SAFE), Ok(()));
}

#[test]
fn a_start_with_machine_is_judged_by_the_mode_that_the_list_of_panes_gives_its_manager() {
    // What `spawn --run`, `tab new` and `agent start` type for another computer's server: every line is read, the highest is asked, and the Manager is
    // the pane of THIS computer that the command runs in.
    let tab = ["claude", FULL_LINE];
    assert_eq!(line_says(&listed(Some("plan")), &tab, FULL), Err(refusal_in("plan")));
    // Mended to the NEW fact (build224): `claude` that names no mode begins in `auto` and asks for edits, which a Manager in plan does not have; the start that names
    // `plan` is the one that asks for nothing and goes, in any mode.
    assert_eq!(line_says(&listed(Some("plan")), &["claude --permission-mode plan", "htop"], FULL), Ok(()), "a start that asks for nothing goes, in any mode");
    assert!(line_says(&listed(Some("plan")), &["claude", "htop"], FULL).is_err(), "a start that names no mode begins in auto");
    assert_eq!(line_says(&listed(None), &tab, FULL), Ok(()));
    assert_eq!(line_says(&listed(Some("bypassPermissions")), &tab, SAFE), Ok(()));
    // A Manager of a card that says nothing is not refused, and its read-only mode is the one thing that its card knows.
    assert_eq!(line_says(&listed(Some("agent")), &tab, DSH), Ok(()));
    assert_eq!(line_says(&listed(Some("plan")), &tab, DSH), Err(refusal_in("plan")));
    // The words that cannot be read count Safe, whatever mode the list gives.
    let panes = listed(Some("bypassPermissions"));
    let asked = crate::vendors::power::asked_by_all(tab);
    let unread = crate::control::power_verdict_among(&panes, &config::Config::default(), MANAGER, asked, |_| None);
    assert!(unread.is_err(), "a Manager whose words are not read counts Safe, and a mode that it said cannot make it more");
}

#[test]
fn a_server_from_before_tells_no_mode_and_the_words_decide_as_they_did() {
    // The list of an older server has no `mode` key at all: it reads as none, and the command line judges by the words alone.
    let old = r#"{"id":3030,"pid":1,"cols":80,"rows":24,"scrollback":100,"process":"cursio","cwd":null,"title":null,"exited":null,"name":"lead"}"#;
    let info: PaneInfo = serde_json::from_str(old).expect("a pane as an older server tells it");
    assert_eq!(info.mode, None);
    let panes = vec![info];
    let asked = crate::vendors::power::asked_by_all([FULL_LINE]);
    let said = |words: &'static [&'static str]| {
        let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        crate::control::power_verdict_among(&panes, &config::Config::default(), MANAGER, asked, |_| Some(words.clone()))
    };
    assert_eq!(said(FULL), Ok(()));
    assert_eq!(
        said(SAFE),
        Err("refused: a helper does not get more power than its Manager: it asked for full access and lead has less; ask the user to start it".to_string())
    );
}

#[test]
fn the_list_of_panes_carries_the_mode_and_an_old_wire_still_reads() {
    let (server, _kept) = seat(Some(SAFE));
    let mode_in_list = |server: &Server, id: u32| server.infos().into_iter().find(|info| info.id == id).expect("the pane is listed").mode;
    assert_eq!(mode_in_list(&server, MANAGER), None, "nothing is said until the Thread says it");
    say(&server, MANAGER, &settings(Some("acceptEdits")));
    assert_eq!(mode_in_list(&server, MANAGER).as_deref(), Some("acceptEdits"));
    assert_eq!(mode_in_list(&server, HELPER), None, "each pane says its own");
    assert_eq!(mode_in_list(&server, SHELL), None);
    // On the wire it is a key when there is a mode and no key when there is none, so a reader from before sees the bytes that it always saw.
    let with = server.infos().into_iter().find(|info| info.id == MANAGER).expect("the Manager is listed");
    let json = serde_json::to_string(&with).expect("a pane is JSON");
    assert!(json.contains(r#""mode":"acceptEdits""#), "{json}");
    assert_eq!(serde_json::from_str::<PaneInfo>(&json).expect("it reads back"), with);
    let without = PaneInfo { mode: None, ..with.clone() };
    assert!(!serde_json::to_string(&without).expect("a pane is JSON").contains(r#""mode":"#));
    // A reader from before ignores a key that it does not know, and this reader does the same for one that a later build adds: no `deny_unknown_fields`.
    let later = json.replacen('{', r#"{"a_key_of_a_later_build":[1,2],"#, 1);
    assert_eq!(serde_json::from_str::<PaneInfo>(&later).expect("an unknown key is ignored"), with);
    // And the Thread's end takes the mode out of the list as it takes it out of the door.
    say(&server, MANAGER, &Event::Over);
    assert_eq!(mode_in_list(&server, MANAGER), None);
}

/// What dsh 0.1.5-rc.2 started as `dsh --profile acp` (`deepseek-harness-acp 0.0.1`) says of its settings on 2026-10-29 (fix130, g2): a model and four
/// levels of reasoning, and NO mode. `window_tests/real_dsh_bar.rs` has the whole `session/new` and what the window draws of it.
#[cfg(unix)]
fn dsh_today() -> Event {
    Event::Settings { items: vec![setting("model", "model", "model-a"), setting("reasoning_effort", "thought_level", "high")] }
}

#[cfg(unix)]
#[test]
fn a_dsh_that_offers_no_mode_is_read_by_its_start_words_and_is_never_refused() {
    // The card of dsh names `agent` and `plan` for the package that sent them; the dsh of today sends none, so no row is reached and what is
    // known of it is its start words, which are `unknown` (the card has no word and no floor).
    let (server, _kept) = seat(Some(DSH));
    say(&server, MANAGER, &dsh_today());
    assert_eq!(mode_of(&server, MANAGER), None, "neither the model nor the level of reasoning is a mode");
    for line in [FULL_LINE, EDITS_LINE, "claude"] {
        assert!(!refused(&server, line), "{line}: unknown is never refused");
    }
    // A frame that does name the read-only mode (the older package, or a newer dsh) still narrows it, and the frame that takes the mode away gives
    // the start words back: the rows of the card are for exactly that.
    say(&server, MANAGER, &settings(Some("plan")));
    assert_eq!(mode_of(&server, MANAGER).as_deref(), Some("plan"));
    assert!(refused(&server, FULL_LINE));
    say(&server, MANAGER, &dsh_today());
    assert_eq!(mode_of(&server, MANAGER), None);
    assert!(!refused(&server, FULL_LINE), "with no mode said, the words decide again");
}
