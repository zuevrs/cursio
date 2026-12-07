//! What ssh asks while a Computer is reached, as the shell shows it (b4036): a card over the window for the question, the answer that goes to ssh and nowhere else, the card put
//! away with its question left open and brought back by the Computer's menu, and a question that goes with its attempt or with its Computer. The shell is GPUI's test platform
//! over sessions that are closed (as `start_on_tests`); the program of ssh is a thread that asks the hub's socket as Cursio's own program does.

use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::ssh_ask::Kind;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// The computer as the shell has it while ssh is asked: its chip and its slot, with no window yet. It is the second of the list.
fn being_reached(cx: &mut TestAppContext, o: &Opened, name: &str) {
    o.handle
        .update(cx, |_, _, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.machines.update(cx, |machines, cx| {
                    machines.push(Chip { name: name.to_string().into(), host: Some(format!("{name}.example.org").into()), status: Status::Connecting, attention: 0 }, cx);
                });
                shell.list.push(Machine { name: name.to_string(), spec: None, slot: Slot::Connecting { _task: Task::ready(()) } });
            });
        })
        .expect("the window is open");
}

/// The window hears of a question from a thread that is not its own. A test scheduler is woken from its own thread only, so the shell does not listen to the hub in a test
/// (`listen_for_questions`) and each look here is the wake: the window looks at the questions, and the executor is let run, until what the test waits for is so.
fn until(cx: &mut TestAppContext, o: &Opened, what: &str, ready: impl Fn(&Shell, &App) -> bool) {
    let deadline = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    loop {
        o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.questions_changed(window, cx))).expect("the window is open");
        cx.run_until_parked();
        if o.shell.read_with(cx, |shell, cx| ready(shell, cx)) {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn card_of(cx: &mut TestAppContext, o: &Opened) -> Entity<crate::ssh_ask_ui::AskView> {
    o.shell.read_with(cx, |shell, _| shell.ask_card().cloned()).expect("a card is over the window")
}

const PASSPHRASE: &str = "Enter passphrase for key '/Users/me/.ssh/id_ed25519': ";
const HOST_KEY: &str = "The authenticity of host 'devbox (10.0.0.4)' can't be established.\nED25519 key fingerprint is SHA256:abc.\n\
                        Are you sure you want to continue connecting (yes/no/[fingerprint])? ";

/// An attempt of ssh to reach `name`, whose program asks `prompt`: the attempt, and the thread that waits for the answer.
fn asks(cx: &mut TestAppContext, o: &Opened, name: &str, prompt: &str) -> (crate::ssh_ask::Ticket, std::thread::JoinHandle<Option<String>>) {
    let ticket = o.shell.read_with(cx, |shell, _| shell.questions().ticket(name)).expect("the hub has a place for its socket");
    let program = ticket.asking_on_a_thread(prompt, None);
    (ticket, program)
}

#[gpui_kit::test]
fn a_question_of_ssh_gets_a_card_over_the_window_and_what_is_typed_goes_to_ssh(cx: &mut TestAppContext) {
    let o = opened(cx);
    being_reached(cx, &o, "devbox");
    let (_attempt, program) = asks(cx, &o, "devbox", PASSPHRASE);
    until(cx, &o, "the card is over the window", |shell, _| shell.ask_card().is_some());
    assert!(o.shell.read_with(cx, |shell, cx| shell.machines.read(cx).is_asking("devbox")), "the heading of the computer says that it waits");
    let card = card_of(cx, &o);
    assert_eq!(card.read_with(cx, |card, _| (card.question().machine.clone(), card.question().kind)), ("devbox".to_string(), Kind::Secret));
    assert_eq!(card.read_with(cx, |card, _| card.question().text.clone()), PASSPHRASE.trim_end(), "the card has the words of ssh without the blank that ends its prompt");

    o.handle.update(cx, |_, window, cx| card.update(cx, |card, cx| card.type_text("hunter2", window, cx))).expect("the window is open");
    cx.run_until_parked();
    // Nothing is given to ssh before the person answers.
    assert!(!program.is_finished());
    card.update(cx, |card, cx| card.submit(cx));
    cx.run_until_parked();
    assert_eq!(program.join().unwrap().as_deref(), Some("hunter2"), "ssh is given what was typed");
    until(cx, &o, "the card goes", |shell, _| shell.ask_card().is_none());
    assert!(!o.shell.read_with(cx, |shell, cx| shell.machines.read(cx).is_asking("devbox")));
}

#[gpui_kit::test]
fn a_card_that_is_put_away_leaves_the_question_open_and_the_menu_of_the_computer_brings_it_back(cx: &mut TestAppContext) {
    let o = opened(cx);
    being_reached(cx, &o, "devbox");
    let (_attempt, program) = asks(cx, &o, "devbox", HOST_KEY);
    until(cx, &o, "the card is over the window", |shell, _| shell.ask_card().is_some());
    let card = card_of(cx, &o);
    assert_eq!(card.read_with(cx, |card, _| card.question().kind), Kind::Confirm, "a host's key is a yes or a no");

    card.update(cx, |card, cx| card.put_away(cx));
    until(cx, &o, "the card is put away", |shell, _| shell.ask_card().is_none());
    assert!(o.shell.read_with(cx, |shell, _| shell.questions().is_asking("devbox")), "ssh still waits");
    assert!(o.shell.read_with(cx, |shell, cx| shell.machines.read(cx).is_asking("devbox")), "and the heading still says so");
    assert!(!program.is_finished());
    // It is not put up again by the next look at the questions.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.questions_changed(window, cx))).expect("the window is open");
    assert!(o.shell.read_with(cx, |shell, _| shell.ask_card().is_none()));

    // The row of the heading's menu asks the machines model for it, as the page's button does.
    let machines = o.shell.read_with(cx, |shell, _| shell.machines.clone());
    machines.update(cx, |machines, cx| machines.answer(1, cx));
    until(cx, &o, "the card comes back", |shell, _| shell.ask_card().is_some());
    let card = card_of(cx, &o);
    card.update(cx, |card, cx| card.say(true, cx));
    assert_eq!(program.join().unwrap().as_deref(), Some(crate::ssh_ask::YES));
    until(cx, &o, "the card goes", |shell, _| shell.ask_card().is_none());
}

#[gpui_kit::test]
fn the_card_of_a_hosts_first_key_copies_its_fingerprint_and_answers_as_a_yes_does_and_no_other_question_is_one(cx: &mut TestAppContext) {
    let o = opened(cx);
    being_reached(cx, &o, "devbox");
    let (_attempt, program) = asks(cx, &o, "devbox", HOST_KEY);
    until(cx, &o, "the card is over the window", |shell, _| shell.ask_card().is_some());
    let card = card_of(cx, &o);
    let key = card.read_with(cx, |card, _| card.host_key().cloned()).expect("a yes or a no that is a host's first key is the card of a key");
    assert_eq!((key.host.as_str(), key.kind.as_str(), key.fingerprint.as_str()), ("devbox (10.0.0.4)", "ED25519", "SHA256:abc"));
    // Copying takes the fingerprint alone, and answers nothing: ssh goes on waiting.
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string())));
    assert!(card.update(cx, |card, cx| card.copy_fingerprint(cx)));
    assert_eq!(cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).as_deref(), Some("SHA256:abc"));
    assert!(!program.is_finished(), "a copy is no answer");
    // Trust and Connect is the yes that ssh reads.
    card.update(cx, |card, cx| card.say(true, cx));
    assert_eq!(program.join().unwrap().as_deref(), Some(crate::ssh_ask::YES));
    until(cx, &o, "the card goes", |shell, _| shell.ask_card().is_none());

    // A yes or a no that is not a host's key, and a secret, are cards of their own kind: no key, nothing to copy.
    for prompt in ["Are you sure you want to continue connecting (yes/no)? ", PASSPHRASE] {
        let (_attempt, program) = asks(cx, &o, "devbox", prompt);
        until(cx, &o, "the card is over the window", |shell, _| shell.ask_card().is_some());
        let card = card_of(cx, &o);
        assert!(card.read_with(cx, |card, _| card.host_key().is_none()), "{prompt:?}");
        cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("kept".to_string())));
        assert!(!card.update(cx, |card, cx| card.copy_fingerprint(cx)), "{prompt:?}");
        assert_eq!(cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).as_deref(), Some("kept"), "nothing was copied for {prompt:?}");
        card.update(cx, |card, cx| card.refuse(cx));
        assert_eq!(program.join().unwrap(), None);
        until(cx, &o, "the card goes", |shell, _| shell.ask_card().is_none());
    }
}

#[gpui_kit::test]
fn a_no_that_is_refused_is_told_to_ssh_as_no_answer_and_the_attempt_is_not_asked_again(cx: &mut TestAppContext) {
    let o = opened(cx);
    being_reached(cx, &o, "devbox");
    let (attempt, program) = asks(cx, &o, "devbox", PASSPHRASE);
    until(cx, &o, "the card is over the window", |shell, _| shell.ask_card().is_some());
    card_of(cx, &o).update(cx, |card, cx| card.refuse(cx));
    assert_eq!(program.join().unwrap(), None, "ssh is told that there is no answer");
    until(cx, &o, "the card goes", |shell, _| shell.ask_card().is_none());
    assert!(attempt.is_refused());
    let again = attempt.asking_on_a_thread(PASSPHRASE, None);
    assert_eq!(again.join().unwrap(), None, "the next question of the attempt is not put to the person");
    o.shell.read_with(cx, |shell, _| assert!(shell.ask_card().is_none()));
}

#[gpui_kit::test]
fn a_question_goes_with_its_attempt_and_with_its_computer(cx: &mut TestAppContext) {
    let o = opened(cx);
    being_reached(cx, &o, "devbox");
    // ssh gave up: the attempt is dropped, and the card of its question goes with it.
    let (attempt, program) = asks(cx, &o, "devbox", PASSPHRASE);
    until(cx, &o, "the card is over the window", |shell, _| shell.ask_card().is_some());
    drop(attempt);
    assert_eq!(program.join().unwrap(), None);
    until(cx, &o, "the card goes with the attempt", |shell, _| shell.ask_card().is_none());
    assert!(!o.shell.read_with(cx, |shell, cx| shell.machines.read(cx).is_asking("devbox")));

    // The person lets go of the computer while ssh waits: what waits is refused and its card goes.
    let (_attempt, program) = asks(cx, &o, "devbox", PASSPHRASE);
    until(cx, &o, "the card is over the window", |shell, _| shell.ask_card().is_some());
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.close_machine(1, window, cx))).expect("the window is open");
    assert_eq!(program.join().unwrap(), None, "ssh is told that there is no answer");
    until(cx, &o, "the card goes with the computer", |shell, _| shell.ask_card().is_none());
}
