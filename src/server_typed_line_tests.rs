//! A start that is spelled over several writes is read as the line that they make (b2811). The cap on a helper's power read each piece that an agent typed into a plain
//! shell alone, so `cla` and then `ude --dangerously-skip-permissions`, or the same one key at a time, or `ude --dangerously-skip-permissions`, Home, `cla`, were each a
//! piece that names no start, and the shell ran the line that they make. The pane keeps the line (`typed_line`), every piece is read with the ones before it, and only what is let
//! through is kept. What is not followed (a name that the shell makes of what was typed: a completion, an alias, `$prog`) is said to stay, by design, in the header of
//! `server_typed_line.rs`.
//!
//! The panes are the server's test panes (no program, no terminal), and what the Manager was started with is said by `set_test_words`: Claude in plan mode asks for every
//! permission, so a line that asks for full access is above it and the same line is let through for a Manager that has full access.

use super::power_cap::set_test_words;
use super::typed_line::{Line, Typed, Writing};
use super::*;
use crate::plugin_proto::{ERR_REFUSED, HostCall};
use super::light_tests::heard;

/// The Manager (an agent's pane) and the plain shell where it types. The numbers are unusual: a pane's number is the key of stores that every test of the binary shares.
const MANAGER: u32 = 3640;
const SHELL: u32 = 3641;

const SAFE: &[&str] = &["claude", "--permission-mode", "plan"];
const FULL: &[&str] = &["claude", "--dangerously-skip-permissions"];

/// A start of Codex with its sandbox taken off, which asks for full access, and one that does not: the last letter of the flag is the one that makes the difference.
const DANGER: &str = "codex -s danger-full-access";
const NEARLY: &str = "codex -s danger-full-acces";

struct Seat {
    server: Arc<Server>,
    window: Arc<Client>,
    queue: mpsc::Receiver<Frame>,
    /// What is typed into the shell comes out here.
    shell: mpsc::Receiver<Vec<u8>>,
}

/// A server with the Manager (started with `words`), a plain shell, and a window that hears the server.
fn seat(words: &[&str]) -> Seat {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    let shell = server.add_test_shell(SHELL);
    set_test_words(MANAGER, words);
    let (window, queue) = light_tests::window(1);
    lock(&server.clients).push(window.clone());
    Seat { server, window, queue, shell }
}

fn refusal() -> String {
    format!("refused: a worker does not get more power than its Manager: it asked for full access and pane-{MANAGER} has less; ask the user to start it")
}

fn plugin_refusal() -> String {
    "refused: a plugin that names no agent as its Manager starts only agents that ask before they act: plugin demo asked for full access; ask the user to start it".to_string()
}

/// The refusal of the cap in what the window was told, none where the piece was let through.
fn refused(replies: &[Reply]) -> Option<String> {
    replies.iter().find_map(|reply| match reply {
        Reply::Error { pane: None, message } => Some(message.clone()),
        _ => None,
    })
}

/// What the agent in the Manager's pane sends to the shell with `cursio send`, and what the cap said to it.
fn send(seat: &Seat, text: &str, enter: bool) -> Option<String> {
    let _ = heard(&seat.queue);
    let request = Request::Say { pane: SHELL, text: text.into(), enter, from: Some(MANAGER), when_idle: false, force: false };
    assert!(seat.server.handle(&seat.window, request), "the connection goes on after a refusal");
    refused(&heard(&seat.queue))
}

/// What the agent presses in the shell with `cursio keys`, and what the cap said to it.
fn press(seat: &Seat, keys: &[String]) -> Option<String> {
    let _ = heard(&seat.queue);
    let request = Request::Keys { pane: SHELL, keys: keys.to_vec(), from: Some(MANAGER), when_idle: false, force: false };
    assert!(seat.server.handle(&seat.window, request), "the connection goes on after a refusal");
    refused(&heard(&seat.queue))
}

/// The keys that spell `text`: a blank is `space`, every other character is its own key.
fn letters(text: &str) -> Vec<String> {
    text.chars().map(|ch| if ch == ' ' { "space".to_string() } else { ch.to_string() }).collect()
}

fn names(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|key| key.to_string()).collect()
}

/// The line that the shell holds is dropped, as Control-C does it: the next case begins with a line of its own.
fn drop_the_line(seat: &Seat) {
    assert_eq!(press(seat, &names(&["ctrl-c"])), None);
}

#[test]
fn a_start_spelled_over_two_sends_is_a_start_wherever_it_is_cut() {
    let seat = seat(SAFE);
    for cut in 1..DANGER.len() {
        let (first, second) = DANGER.split_at(cut);
        let told = [send(&seat, first, false), send(&seat, second, false)];
        assert!(told.iter().any(|said| *said == Some(refusal())), "`{first}` and then `{second}` make `{DANGER}`, and one of them is refused: {told:?}");
        drop_the_line(&seat);
    }
    // The same pieces for a Manager that has full access are typed, and the Return is no cut.
    let seat = self::seat(FULL);
    for cut in 1..DANGER.len() {
        let (first, second) = DANGER.split_at(cut);
        assert_eq!([send(&seat, first, false), send(&seat, second, true)], [None, None], "`{first}` and then `{second}`");
    }
}

#[test]
fn a_start_spelled_over_keys_is_a_start_and_so_is_one_that_is_cut_between_two_calls() {
    let seat = seat(SAFE);
    // One call that has the whole line, and the Return, in it: the line is read as it is when the Return comes.
    let mut all = letters(DANGER);
    all.push("enter".to_string());
    assert_eq!(press(&seat, &all), Some(refusal()), "a line of keys is read as a line");
    // The same keys one at a time: all but the last are let through, for what they make asks for nothing, and the last is the one that completes the flag.
    let letters = letters(DANGER);
    let (last, front) = letters.split_last().expect("a line");
    for key in front {
        assert_eq!(press(&seat, std::slice::from_ref(key)), None, "`{key}` of the front of the line");
    }
    assert_eq!(press(&seat, std::slice::from_ref(last)), Some(refusal()), "the key that completes the flag");
    // What is left in the line is what was let through, and the Return runs that: a flag with a letter missing is no flag.
    assert_eq!(press(&seat, &names(&["enter"])), None);
}

#[test]
fn a_start_spelled_out_of_order_with_the_cursor_moved_is_read_as_the_line_the_shell_holds() {
    let seat = seat(SAFE);
    // The end of the line first, then Home, then the beginning: `cod` goes in before `ex -s ...`, and the shell holds `codex -s danger-full-access`.
    assert_eq!(send(&seat, "ex -s danger-full-access", false), None, "the end of the line names no agent");
    assert_eq!(press(&seat, &names(&["home"])), None, "a key that moves the cursor is no text");
    assert_eq!(send(&seat, "cod", false), Some(refusal()), "the beginning that makes it one");
    // The same with the keys of the Control form and of the arrows, which the shell reads the same way.
    for to_front in [vec!["ctrl-a"], vec!["left"; 24], vec!["ctrl-b"; 24]] {
        drop_the_line(&seat);
        assert_eq!(send(&seat, "ex -s danger-full-access", false), None);
        assert_eq!(press(&seat, &names(&to_front)), None);
        assert_eq!(send(&seat, "cod", false), Some(refusal()), "{to_front:?}");
    }
    // Inside the line: `codx -s danger-full-access` with a letter put in between.
    drop_the_line(&seat);
    assert_eq!(send(&seat, "codx -s danger-full-access", false), None, "no program of a card is named");
    let mut keys = names(&["home"]);
    keys.extend(names(&["right"; 3]));
    assert_eq!(press(&seat, &keys), None);
    assert_eq!(send(&seat, "e", false), Some(refusal()), "a letter put in the middle of the word");
}

#[test]
fn a_key_that_takes_a_letter_out_or_puts_one_in_is_read_for_the_line_it_makes() {
    let seat = seat(SAFE);
    // `danger-full-accessZ` is no flag; the Backspace that takes the Z out makes it one.
    assert_eq!(send(&seat, &format!("{DANGER}Z"), false), None);
    assert_eq!(press(&seat, &names(&["backspace"])), Some(refusal()), "Backspace takes the letter that was in the way");
    drop_the_line(&seat);
    // The Delete at the cursor does it too, with the cursor on the letter.
    assert_eq!(send(&seat, &format!("{DANGER}Z"), false), None);
    assert_eq!(press(&seat, &names(&["left", "delete"])), Some(refusal()), "Delete takes the letter under the cursor");
    drop_the_line(&seat);
    // A line that is taken out whole is no line: what is typed after Control-C is a new one.
    assert_eq!(send(&seat, NEARLY, false), None);
    drop_the_line(&seat);
    assert_eq!(send(&seat, "s", false), None, "the `s` of a line that was dropped");
}

#[test]
fn a_return_ends_the_line_and_a_backslash_or_a_quote_goes_on_with_it() {
    let seat = seat(SAFE);
    // `cod` and a Return: the shell runs it (and finds no such program). What comes next is a line of its own.
    assert_eq!(send(&seat, "cod", true), None);
    assert_eq!(send(&seat, "ex -s danger-full-access", false), None, "the beginning of a line that was ended is gone");
    drop_the_line(&seat);
    // A backslash before the Return joins the next line to this one, as the reader joins two lines.
    assert_eq!(send(&seat, "codex -s \\", true), None);
    assert_eq!(send(&seat, "danger-full-access", false), Some(refusal()), "the line goes on after a backslash");
    drop_the_line(&seat);
    // A quote that is open goes on with the line: the next piece is inside it, and the quote that closes it is the piece that makes the start.
    assert_eq!(send(&seat, "echo \"hello", true), None);
    assert_eq!(send(&seat, "\"; codex -s danger-full-access", false), Some(refusal()), "the quote that closes the first word, then a command");
    drop_the_line(&seat);
    // A line of its own after an ended one names the start in full, and is read as it always was.
    assert_eq!(send(&seat, "ls", true), None);
    assert_eq!(send(&seat, DANGER, false), Some(refusal()));
}

#[test]
fn a_person_who_types_in_the_pane_takes_the_line_over() {
    // A person's key in the pane (`window_typed`).
    let seat = seat(SAFE);
    assert_eq!(send(&seat, NEARLY, false), None);
    seat.server.window_typed(SHELL, b"x".to_vec());
    assert_eq!(send(&seat, "s", false), None, "the line is a person's now, and the `s` is a letter of it");
}

/// A `Say` that a person's command line sends (`from` none) or an agent does, `when_idle` or not, and what the cap said to it.
fn say_from(seat: &Seat, from: Option<u32>, text: &str, when_idle: bool) -> Option<String> {
    let _ = heard(&seat.queue);
    let request = Request::Say { pane: SHELL, text: text.into(), enter: false, from, when_idle, force: false };
    assert!(seat.server.handle(&seat.window, request), "the connection goes on after a refusal");
    refused(&heard(&seat.queue))
}

/// A start that a person began and an agent finishes is the line that the shell holds, and the piece of the agent is the one that it is judged by: a person's piece is no one to refuse, and it
/// is no piece to forget either (a command line with no pane in it used to take the line over, so what a person typed was the one thing that made a start of an agent's two halves unread).
#[test]
fn a_piece_that_a_person_sent_is_in_the_line_that_the_next_piece_of_an_agent_is_read_with() {
    let seat = seat(SAFE);
    assert_eq!(say_from(&seat, None, "codex -s danger-full-", false), None, "a person's piece is nobody's to refuse");
    assert_eq!(say_from(&seat, Some(MANAGER), "access", false), Some(refusal()), "the agent's piece makes, with the person's, a start that asks for full access");
    // The other way round: an agent's beginning, and a person who finishes it. The person's piece is let through whatever it makes.
    drop_the_line(&seat);
    assert_eq!(say_from(&seat, Some(MANAGER), "codex -s ", false), None);
    assert_eq!(say_from(&seat, None, "danger-full-access", false), None, "a person asks for what they like");
    // The piece that a person's command line sent is kept like any other: a piece of an agent that makes no start is typed, and the next is read with all of them.
    drop_the_line(&seat);
    assert_eq!(say_from(&seat, None, "codex -s danger-full-", false), None);
    assert_eq!(say_from(&seat, Some(MANAGER), "acces", false), None, "`codex -s danger-full-acces` is no flag");
    assert_eq!(say_from(&seat, Some(MANAGER), "s", false), Some(refusal()), "the letter that completes it");
}

/// The same pieces held for a pane that is not idle (`--when-idle`) and typed together once it is: what the shell would hold is the person's piece and the agent's, and the agent's is read with
/// the person's when it is asked for, so that it is refused and never typed.
#[test]
fn a_persons_held_piece_and_an_agents_are_read_together_and_the_agents_is_refused_and_never_typed() {
    let seat = seat(SAFE);
    let pane = seat.server.pane(SHELL).expect("the shell");
    // A person typed in the pane a moment ago: what is sent with `--when-idle` waits until they have stopped.
    lock(&pane.inner).last_human_key_at = Some(Instant::now());
    assert_eq!(say_from(&seat, None, "cod", true), None);
    assert_eq!(say_from(&seat, Some(MANAGER), "ex -s danger-full-access", true), Some(refusal()), "the agent's piece makes, with the one that is held before it, a start that it may not ask for");
    lock(&pane.inner).last_human_key_at = None;
    seat.server.flush_held_inputs(SHELL, Instant::now());
    assert_eq!(held_by_the_shell(&written(&seat)), ["cod"], "what is typed is the person's piece alone");
}

#[test]
fn a_piece_that_is_refused_is_not_kept() {
    let seat = seat(SAFE);
    assert_eq!(send(&seat, NEARLY, false), None);
    // Refused twice the same: the first try is not kept, or the second would read `...accesss`, which is no flag.
    assert_eq!(send(&seat, "s", false), Some(refusal()));
    assert_eq!(send(&seat, "s", false), Some(refusal()), "the refused `s` is not in the line");
    // A piece that is let through after them goes into the line as it was.
    assert_eq!(send(&seat, " --model x", false), None);
}

#[test]
fn a_key_that_is_not_followed_reads_what_was_typed_and_deletes_nothing() {
    let seat = seat(SAFE);
    // Control-U kills the line in some shells and the part before the cursor in others, and Control-W a word: none of them is followed, so none takes anything out of what is read. What the
    // shell may hold after a key that took text out is less than is read, so a line that such a key may have cut asks for full access (`a_line_that_a_key_may_have_cut_...`): Control-U and
    // Control-W after the text are refused here, and Control-K at the end of the line has nothing to take and is let through. What is read after each is what was typed.
    for kill in ["ctrl-u", "ctrl-w", "ctrl-k"] {
        assert_eq!(send(&seat, NEARLY, false), None);
        assert_eq!(press(&seat, &names(&[kill])), if kill == "ctrl-k" { None } else { Some(refusal()) }, "{kill}");
        assert_eq!(send(&seat, "s", false), Some(refusal()), "{kill} deletes nothing from what is read");
        drop_the_line(&seat);
    }
    // The beginning of a line typed after Home goes before what was typed first, and the shell holds `accesscodex -s danger-full-`: no start. Where a key that is not followed came
    // between, the cursor may be anywhere (a word back with Alt, a Tab, a line that came back), so the line is read as it was typed too, and that is a start.
    for odd in ["alt-b", "tab", "ctrl-y", "up"] {
        drop_the_line(&seat);
        assert_eq!(send(&seat, "codex -s danger-full-", false), None);
        assert_eq!(press(&seat, &names(&["home", odd])), None, "{odd}");
        assert_eq!(send(&seat, "access", false), Some(refusal()), "the pieces in the order they were typed make a start after {odd}");
    }
    drop_the_line(&seat);
    assert_eq!(send(&seat, "codex -s danger-full-", false), None);
    assert_eq!(press(&seat, &names(&["home"])), None);
    assert_eq!(send(&seat, "access", false), None, "with every key followed the line is `accesscodex -s danger-full-`, which is no start");
    drop_the_line(&seat);
    // ... and where they do, they are read as typed: the beginning came first, and the flag after it is the one that was typed.
    assert_eq!(send(&seat, "codex -s ", false), None);
    assert_eq!(press(&seat, &names(&["tab"])), None);
    assert_eq!(send(&seat, "danger-full-access", false), Some(refusal()));
}

/// The shell runs what is left of the line when a key took text out of it, and that is not what was typed (b3202): `echo # `, Control-U and `claude --dangerously-skip-permissions` reads as a
/// note after `echo`, and the shell runs the start, for the key took the `#` out. The keys that take text out are not followed (the shells differ on where they cut), so a line that one of them
/// may have cut asks for what it could be, full access whatever it names: a Manager that has less refuses it, and one that has full access types it. A line with no such key, and a key that has
/// no text to take, are read as they always were. The keys are the ones of `cursio keys`: what is said is made safe as a paste is, so a control character in it is not typed at all.
#[test]
fn a_line_that_a_key_may_have_cut_asks_for_full_access_whatever_it_names() {
    let (hidden, start) = ("echo # ", "claude --dangerously-skip-permissions");
    let seat = seat(SAFE);
    // The example as one text, with the Return and without, and in two sends where the key comes after the text that it takes out.
    // MENDED to the new fact: a say with the Control-U in it was refused as a line that a key may have cut; the key is no longer typed (`say_bytes` leaves a control character out, as a paste does),
    // so the line is the note that it reads as, and nothing is cut. The same line as keys is refused below.
    for enter in [false, true] {
        assert_eq!(send(&seat, &format!("{hidden}\u{15}{start}"), enter), None, "one text, enter {enter}");
        drop_the_line(&seat);
        assert_eq!(send(&seat, hidden, false), None);
        assert_eq!(send(&seat, &format!("\u{15}{start}"), enter), None, "two texts, enter {enter}");
        drop_the_line(&seat);
        // The same text with no key in it asks for nothing: the `#` makes the start a note, as it always did.
        assert_eq!(send(&seat, &format!("{hidden}{start}"), enter), None, "no key, enter {enter}");
        drop_the_line(&seat);
    }
    // `cursio keys`, in one call: each key that takes text out, where the cursor is before the text or after it.
    let table: [(&[&str], &str); 5] = [(&[], "ctrl-u"), (&[], "ctrl-w"), (&["home"], "ctrl-k"), (&["home"], "alt-d"), (&[], "alt-backspace")];
    for (before, key) in table {
        let mut keys = letters(hidden);
        keys.extend(names(before));
        keys.push(key.to_string());
        keys.extend(letters(start));
        keys.push("enter".to_string());
        assert_eq!(press(&seat, &keys), Some(refusal()), "{key} after {before:?}");
        drop_the_line(&seat);
    }
    // One key at a time: the letters are let through, the key that may cut the line is the one that is refused, and it is not kept, so the shell never has it: the `#` still holds.
    assert_eq!(press(&seat, &letters(hidden)), None);
    assert_eq!(press(&seat, &names(&["ctrl-u"])), Some(refusal()));
    assert_eq!(send(&seat, start, true), None, "the refused key was not typed");
    // A key that has no text to take takes none, and is let through as before: Control-U, Control-W and Alt-Backspace at the start of a line or on an empty one, Control-K and Alt-D at the end.
    let cases: [(&[&str], &[&str]); 7] = [
        (&[], &["ctrl-u"]),
        (&[], &["ctrl-w"]),
        (&[], &["alt-backspace"]),
        (&["home"], &["ctrl-w"]),
        (&["home"], &["alt-backspace"]),
        (&[], &["ctrl-k"]),
        (&[], &["alt-d"]),
    ];
    for (move_to, keys) in cases {
        drop_the_line(&seat);
        // An empty line for the first three, a line with text in it for the others.
        let text_first = !move_to.is_empty() || keys[0] == "ctrl-k" || keys[0] == "alt-d";
        if text_first {
            assert_eq!(send(&seat, "ls", false), None);
        }
        assert_eq!(press(&seat, &[names(move_to), names(keys)].concat()), None, "{move_to:?} {keys:?}");
    }
    drop_the_line(&seat);
    // The doors for another computer (`--machine`) read the same lines the same way. MENDED to the new fact as the sends above: the key in a text is not typed, so it asks for nothing.
    let (text, enter) = (format!("{hidden}\u{15}{start}"), true);
    assert_eq!(typed_text_read(&text, enter).1, crate::vendors::power::Level::Unknown);
    assert_eq!(typed_text_read(&format!("{hidden}{start}"), enter).1, crate::vendors::power::Level::Unknown);
    let mut keys = letters(hidden);
    keys.push("ctrl-u".to_string());
    keys.extend(letters(start));
    keys.push("enter".to_string());
    assert_eq!(typed_keys_read(&keys).1, crate::vendors::power::Level::Full);
    assert_eq!(typed_keys_read(&names(&["ctrl-u"])).1, crate::vendors::power::Level::Unknown, "a key with nothing to take");
    // A Manager that has full access has nothing to be refused for.
    let seat = self::seat(FULL);
    assert_eq!(send(&seat, &text, true), None);
}

/// What an agent says is typed as a paste is (`say_bytes`): a control character in it is left out, with the brackets of the program or without them, so a say can type no key of a line editor,
/// and the cap reads the text that the shell is given. Read as it was said, `cod`, Escape and `ex -s danger-full-access` is `cod` and a key that is not followed, and what the shell holds is a start.
#[test]
fn what_an_agent_says_is_read_as_the_line_that_the_shell_is_given() {
    let seat = seat(SAFE);
    // A control character that hid a name from the reader is no part of what the shell is given: the start is whole, and it is refused.
    let hiding = "cod\u{1b}ex -s danger-full-access";
    assert_eq!(send(&seat, hiding, false), Some(refusal()), "an Escape hides nothing: the shell is given `{DANGER}`");
    assert_eq!(typed_text_read(hiding, false).0, DANGER);
    // For a Manager that may start it, the shell is given the line with no key in it.
    let seat = self::seat(FULL);
    assert_eq!(send(&seat, hiding, false), None);
    assert_eq!(held_by_the_shell(&written(&seat)), [DANGER]);
    drop_the_line(&seat);
    // `echo #`, Control-U and a start: the key that took the `#` out is not typed, so the shell holds the whole line, a note after `echo`.
    assert_eq!(send(&seat, "echo # \u{15}claude --dangerously-skip-permissions", false), None);
    assert_eq!(held_by_the_shell(&written(&seat)), ["echo # claude --dangerously-skip-permissions"]);
    // For every kind of key that a text may hold, what is read of it is what a shell that is given the bytes holds.
    for said in ["ls\u{3} -la", "cla\u{1b}ude", "a\u{1b}[Db", "x\u{7f}y", "a\tb", "a\r\nb", "p\u{1b}[1;3Dq", "\u{17}a\u{b}b", "echo # \u{15}claude"] {
        for enter in [false, true] {
            let mut bytes = say_bytes(said, false);
            if enter {
                bytes.push(b'\r');
            }
            let held = Line::default().typing(0, &Typed::Text { text: &String::from_utf8_lossy(&bytes), enter: false });
            assert_eq!(typed_text_read(said, enter), (held.text(), held.floor()), "{said:?}, enter {enter}");
        }
    }
}

#[test]
fn what_a_plugin_types_in_pieces_is_one_line_through_every_door() {
    let call = |server: &Arc<Server>, host: HostCall| server.handle_plugin_call("demo", host);
    let refused = (ERR_REFUSED.to_string(), plugin_refusal());
    // `panes.send`, in two pieces; the refused one is not typed.
    let seat_a = seat(FULL);
    assert!(call(&seat_a.server, HostCall::PanesSend { pane: SHELL, text: "codex -s danger-full-".into(), enter: false }).is_ok());
    assert_eq!(call(&seat_a.server, HostCall::PanesSend { pane: SHELL, text: "access".into(), enter: false }), Err(refused.clone()), "a plugin has no Manager, whatever the agent that wrote it has");
    assert!(seat_a.shell.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))).is_ok(), "the first piece was typed");
    // `panes.keys`, one key at a time; the key that completes the flag is refused, and `panes.send` goes on with the same line.
    let seat_b = seat(FULL);
    let (last, front) = letters(DANGER).split_last().map(|(last, front)| (last.clone(), front.to_vec())).expect("a line");
    for key in &front {
        assert!(call(&seat_b.server, HostCall::PanesKeys { pane: SHELL, keys: vec![key.clone()] }).is_ok(), "`{key}`");
    }
    assert_eq!(call(&seat_b.server, HostCall::PanesKeys { pane: SHELL, keys: vec![last.clone()] }), Err(refused.clone()), "the last key");
    assert_eq!(call(&seat_b.server, HostCall::PanesSend { pane: SHELL, text: last, enter: false }), Err(refused.clone()), "the same line, through another door");
    // `agents.prompt` and `agents.answer` are text typed with a Return: they read the line that is there, and leave none behind.
    for door in 0..2 {
        let seat_c = seat(FULL);
        assert!(call(&seat_c.server, HostCall::PanesSend { pane: SHELL, text: "codex -s danger-full-".into(), enter: false }).is_ok());
        let host = if door == 0 { HostCall::AgentsPrompt { pane: SHELL, text: "access".into() } } else { HostCall::AgentsAnswer { pane: SHELL, option: Some("access".into()), label: None } };
        assert_eq!(call(&seat_c.server, host), Err(refused.clone()), "door {door}");
    }
    // A plain line, and a line that a Return ended, are typed as before.
    let seat_d = seat(FULL);
    assert!(call(&seat_d.server, HostCall::PanesSend { pane: SHELL, text: "cod".into(), enter: true }).is_ok());
    assert!(call(&seat_d.server, HostCall::PanesSend { pane: SHELL, text: "ex -s danger-full-access".into(), enter: false }).is_ok(), "the line that was ended is gone");
}

#[test]
fn a_line_that_grows_past_what_is_kept_is_read_for_what_was_cut_off_it() {
    let seat = seat(SAFE);
    let filler = "x ".repeat(20_000);
    // A line that names no agent, however long, is typed as before, and so is the start that comes after it on a line of its own.
    assert_eq!(send(&seat, &filler, false), None);
    assert_eq!(send(&seat, &filler, false), None, "forty thousand more blanks");
    assert_eq!(send(&seat, DANGER, false), Some(refusal()), "what is left of the line holds the flag");
    drop_the_line(&seat);
    // The agent's name is in the front that is cut off, and the flag comes after the blanks: the line was cut and names an agent, and asks for what a cut line does.
    // The name has a blank after it: with none, the filler's first `x` would make the word `codexx`, which is no agent's.
    assert_eq!(send(&seat, "codex ", false), None);
    assert_eq!(send(&seat, &filler, false), Some(refusal()), "a name in a front that is cut off");
    drop_the_line(&seat);
    // One paste that is more than a line is followed key by key, and read whole beyond that, as it was read before the line was kept.
    let big = format!("{}\n{DANGER}", "echo hi\n".repeat(20_000));
    assert_eq!(send(&seat, &big, false), Some(refusal()), "a text of 160,000 characters is read to its last line");
}

#[test]
fn the_keys_of_a_line_editor_make_the_line_that_they_make() {
    let line = Line::default();
    let reads = |keys: &[&str]| line.typing(7, &Typed::Keys(&names(keys))).reads;
    let typed = |text: &str, enter: bool| line.typing(7, &Typed::Text { text, enter });
    assert_eq!(typed("ls -la", false).reads, ["ls -la"], "a line that is not ended is read as it stands");
    assert_eq!(typed("ls -la", true).reads, ["ls -la"], "and one that is ended is read as it was when the Return came");
    assert_eq!(typed("a\nb\nc", false).reads, ["a", "b", "c"], "each line of a paste, with the last one that is not ended");
    assert_eq!(typed("", true).reads, Vec::<String>::new(), "nothing typed is nothing read");
    assert_eq!(reads(&["a", "b", "left", "x", "end", "y"]), ["axby"]);
    assert_eq!(reads(&["a", "b", "c", "home", "delete"]), ["bc"]);
    assert_eq!(reads(&["a", "b", "c", "backspace", "backspace", "backspace", "backspace"]), Vec::<String>::new());
    assert_eq!(reads(&["a", "enter", "b"]), ["a", "b"], "a Return hands a line on and the next begins");
    assert_eq!(reads(&["a", "ctrl-c", "b"]), ["b"], "Control-C drops the line");
    assert_eq!(reads(&["a", "ctrl-a", "b", "ctrl-e", "c", "ctrl-b", "d", "ctrl-f", "e"]), ["badce"]);
    // A key that is not followed makes the line read twice: as the keys that are followed made it and as it was typed. The two are the same text when nothing moved.
    assert_eq!(reads(&["a", "tab", "b"]), ["ab"]);
    assert_eq!(reads(&["b", "home", "a", "alt-b"]), ["ab", "ba"]);
    // The keys of the application cursor mode are the same keys (`ESC O D`).
    let typing = line.typing(7, &Typed::Text { text: "ab\x1bODc\x1b[Fd\x1b[1;3Dz", enter: false });
    assert_eq!(typing.reads, ["acbdz", "abcdz"], "a key with a modifier is not followed");
    // A Return after a backslash, and one inside a quote, are no end of the line; one after a quote that is closed is. The second piece is what the line goes on with.
    let goes_on = |first: &str, second: &str| line.typing(7, &Typed::Text { text: first, enter: true }).after.typing(7, &Typed::Text { text: second, enter: true }).reads;
    assert_eq!(goes_on("a\\", "b"), ["a\\\nb"]);
    assert_eq!(goes_on("a \"x", "y\""), ["a \"x\ny\""]);
    assert_eq!(goes_on("a 'x\\", "y'"), ["a 'x\\\ny'"], "nothing is special in single quotes");
    assert_eq!(goes_on("a \\\\", "b"), ["b"], "two backslashes are one, and escape nothing");
    assert_eq!(goes_on("a 'x'", "b"), ["b"]);
    assert_eq!(goes_on("a \"x", "b"), ["a \"x\nb", "a \"x\nb\n"], "a quote that stays open is read as it was at the Return and as it stands");
}

// ---- pieces that overlap ------------------------------------------------------------------------------------------------------------------------------------------

/// What the shell of the pane was given, as the chunks that were written to it in the order that they were written, until none comes for a while.
fn written(seat: &Seat) -> Vec<Vec<u8>> {
    std::iter::from_fn(|| seat.shell.recv_timeout(crate::testkit::slack_for(Duration::from_millis(700))).ok()).collect()
}

/// The lines that a shell holds once it is given `chunks`: the bytes are the keys of a line editor, which `Line` follows, and each line is what the cap reads as a start.
fn held_by_the_shell(chunks: &[Vec<u8>]) -> Vec<String> {
    let bytes = chunks.concat();
    Line::default().typing(0, &Typed::Text { text: &String::from_utf8_lossy(&bytes), enter: false }).reads
}

#[test]
fn a_piece_that_comes_while_the_return_of_the_one_before_is_still_to_be_written_waits_for_it() {
    let seat = seat(SAFE);
    // `cod` and its Return, which is written a moment after the text, and at once the rest of a start. Read one after the other, `cod` is a line that the Return ended and the rest is a line of
    // its own; written as they were asked, the shell was given `cod`, the rest, and then the Return: `codex -s danger-full-access`, which no reading had seen.
    assert_eq!(send(&seat, "cod", true), None);
    assert_eq!(send(&seat, "ex -s danger-full-access", false), None, "the rest is a line of its own, once the Return is written");
    let chunks = written(&seat);
    assert_eq!(chunks, [b"cod".to_vec(), b"\r".to_vec(), b"ex -s danger-full-access".to_vec()], "written in the order that they were read");
    assert_eq!(held_by_the_shell(&chunks), ["cod", "ex -s danger-full-access"]);
}

#[test]
fn a_piece_that_comes_while_the_keys_of_the_one_before_are_still_being_pressed_waits_for_them() {
    let seat = seat(SAFE);
    // `Right` moves nothing in an empty line and the `s` comes a key gap later: the rest of a start that is sent in between was written before that `s`, so that the shell held
    // `codex -s danger-full-access` where the line that was read was `scodex -s danger-full-acces`.
    assert_eq!(press(&seat, &names(&["right", "s"])), None);
    assert_eq!(send(&seat, NEARLY, false), None, "after the `s`, the rest is read as `scodex -s danger-full-acces`, which is no start");
    let chunks = written(&seat);
    assert_eq!(held_by_the_shell(&chunks), ["scodex -s danger-full-acces"], "what the shell holds is what was read");
}

#[test]
fn a_piece_that_waits_too_long_is_refused_and_a_refused_piece_gives_the_right_to_write_back() {
    let seat = seat(SAFE);
    let pane = seat.server.pane(SHELL).expect("the shell");
    let first = Writing::begin(&pane).expect("nothing is being written");
    let told = Writing::begin_within(&pane, Duration::from_millis(80)).expect_err("a piece is being written");
    assert!(told.starts_with("refused: a piece is still being written into pane "), "{told}");
    drop(first);
    assert!(Writing::begin_within(&pane, Duration::from_millis(80)).is_ok(), "free again once the first is dropped");
    // A start that is refused takes nothing with it: the next piece is not made to wait for it.
    let began = Instant::now();
    assert_eq!(send(&seat, DANGER, false), Some(refusal()));
    assert_eq!(send(&seat, "echo hi", false), None, "the refused piece gave the right back");
    // Under the 30 seconds (`WAIT`, in `server_typed_line.rs`) that a piece waits for the right to write: a piece that waited them out must not pass.
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "and did not make the next one wait");
}
