//! What the window says to the file connection and the forwards of its Computer when something happens that concerns them: the session is up again (a person may have signed in), the Computer is let go of.
//! The file connection is a far end in this process that counts how often it was dialled, and refuses the login as ssh does, so that what is told is the dials that were made and the questions' answers;
//! a forward is a stand-in that nothing supervises, which says whether it was asked to try again. The window hears of its session as the session tells it (`Workspace::on_news`). What the Threads
//! of the Computer hear of its link coming back is not told by the window at all: the session counts it at the moment that it says it (`returns`), and the window gets to the news later.

use super::*;
use crate::far::{Dial, Far, Question};
use crate::forward::{was_asked_to_try_again, StandIn, State as ForwardState};
use crate::machines::{MachinesEvent, Status};
use crate::returns;
use crate::session::{stand_in_condition, stand_in_session, was_asked_to_reconnect, Condition};
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::workspace::agent_door_tests::window_of;
use crate::workspace::sidebar::computers_tests::add;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// A file connection whose login is refused each time it is dialled, and the count of the dials.
fn refused() -> (Arc<Far>, Arc<AtomicUsize>) {
    let dials = Arc::new(AtomicUsize::new(0));
    let counted = dials.clone();
    let dial: Dial = Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        Err(std::io::Error::other("me@build-box: Permission denied (publickey)."))
    });
    (Far::over("build-box".into(), std::time::Duration::from_secs(60), dial), dials)
}

#[gpui_kit::test]
fn a_session_that_is_up_again_lets_the_file_connection_that_was_refused_try_once_and_no_more(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-after-link");
    let home = TestHome::new("channels-after-link");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let (far, dials) = refused();
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some("build-box".to_string());
            ws.far = Some(far.clone());
        })
    });
    assert!(far.ask(Question::Home).unwrap_err().contains("Permission denied"));
    assert!(far.ask(Question::Home).unwrap_err().contains("Permission denied"), "told why, and not dialled again");
    assert_eq!(dials.load(Ordering::SeqCst), 1);
    // The session of the Computer came up: that is the only thing that is said to the file connection, and it is let to try on the next question.
    cx.update(|cx| ws.update(cx, |ws, _| ws.channels_after_link()));
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "one try");
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "and the refusal waits for a person again, however often the session comes up");
}

#[gpui_kit::test]
fn a_computer_that_is_let_go_of_does_not_dial_its_file_connection_again(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-let-go");
    let home = TestHome::new("channels-let-go");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let (far, dials) = refused();
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some("build-box".to_string());
            ws.far = Some(far.clone());
        })
    });
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 1);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.disconnect(cx)));
    // A question of a thread that was already on its way, a press of Try again and the session coming up: none of them reaches the computer.
    cx.update(|cx| ws.update(cx, |ws, _| ws.channels_after_link()));
    assert!(far.ask(Question::Home).unwrap_err().contains("let go of"));
    assert_eq!(dials.load(Ordering::SeqCst), 1, "nothing was dialled after the disconnect");
}

/// The window is told `news`, as its session tells it.
fn news(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>, news: News) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.on_news(news, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_link_coming_up_asks_each_service_that_broke_to_try_again_by_itself_and_leaves_what_is_up_alone(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-apart");
    let home = TestHome::new("channels-apart");
    let (_guard, handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let (far, dials) = refused();
    let (this, other) = ("channels-apart-box", "channels-apart-other");
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some(this.to_string());
            ws.far = Some(far.clone());
        })
    });
    // The services of one Computer, each of its own: its files are refused as a login is, a forward is out for a pause after it was lost, one gave up, one is listening; and a forward of another
    // Computer is out for a pause too.
    let _lost = StandIn::standing(this, 4311, 4311, false, ForwardState::Lost("connection reset".into()));
    let _failed = StandIn::standing(this, 4312, 4312, false, ForwardState::Failed("Permission denied (publickey).".into()));
    let _listening = StandIn::open(this, 4313, 4313, false);
    let _elsewhere = StandIn::standing(other, 4314, 4314, false, ForwardState::Lost("connection reset".into()));
    assert!(far.ask(Question::Home).unwrap_err().contains("Permission denied"));
    assert_eq!(dials.load(Ordering::SeqCst), 1);
    // The conversation with the Computer is picked up again: the window hears it as news, and what it does is ask each service for a try of its own.
    news(cx, handle, &ws, News::Link(Condition::Up));
    assert!(was_asked_to_try_again(this, 4311), "a forward that waits out a pause tries now");
    assert!(was_asked_to_try_again(this, 4312), "one that gave up tries once more");
    assert!(!was_asked_to_try_again(this, 4313), "one that is listening is not touched: what is up is not made twice");
    assert!(!was_asked_to_try_again(other, 4314), "and the forwards of another Computer are none of its business");
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "the file connection that was refused tries once");
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "and waits for a person again");
}

#[gpui_kit::test]
fn what_is_told_of_a_link_that_is_not_up_asks_nothing_of_the_other_services(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-not-up");
    let home = TestHome::new("channels-not-up");
    let (_guard, handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let (far, dials) = refused();
    let this = "channels-not-up-box";
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some(this.to_string());
            ws.far = Some(far.clone());
        })
    });
    let _lost = StandIn::standing(this, 4321, 4321, false, ForwardState::Lost("connection reset".into()));
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 1);
    // A link that is being mended, one that waits for a person, and a Computer that does not answer or does again are none of them the link coming up: nothing is asked of the other services, and
    // a login that was refused is not knocked at because the Thread's link had a bad moment.
    for told in [
        News::Link(Condition::Mending { tries: 1 }),
        News::Link(Condition::Stuck { short: "needs a login", said: "No key.".into() }),
        News::Quiet(true),
        News::Quiet(false),
    ] {
        news(cx, handle, &ws, told);
    }
    assert!(!was_asked_to_try_again(this, 4321));
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 1, "no connection was made for any of them");
}

/// How long the window is busy before it gets to news that its session has told: short, and still a stretch that the clock tells apart.
const LATE: Duration = Duration::from_millis(25);

/// The session of the window, which is that of the Computer `computer` and says what its link does as its own threads say it.
fn session_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, computer: &str) -> crate::session::Session {
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some(computer.to_string());
            ws.session.set_machine_for_test(computer);
            ws.session.clone()
        })
    })
}

#[gpui_kit::test]
fn a_link_that_comes_back_is_a_return_from_the_moment_its_session_says_so_and_not_from_the_news(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-link-dated");
    let home = TestHome::new("channels-link-dated");
    let (_guard, handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let this = "channels-link-dated-box";
    returns::start_over();
    let session = session_of(cx, &ws, this);
    stand_in_condition(&session, Condition::Mending { tries: 1 });
    news(cx, handle, &ws, News::Link(Condition::Mending { tries: 1 }));
    // The link is up: the session says so now, and the window, which was busy, gets to the news a moment later. A turn that begins in between began after the return.
    let said = Instant::now();
    stand_in_condition(&session, Condition::Up);
    let after = Instant::now();
    std::thread::sleep(LATE);
    news(cx, handle, &ws, News::Link(Condition::Up));
    let back = returns::back_for(this).expect("a link that was mended is a return of that Computer");
    assert!(said <= back.at && back.at <= after, "the return is dated at the word of the session and not {:?} later, when the window got to the news", back.at.saturating_duration_since(after));
    assert_eq!(returns::back().map(|back| back.number), Some(1), "the news that came later is no second return");
}

#[gpui_kit::test]
fn a_computer_that_answers_again_is_a_return_from_the_moment_its_session_says_so_and_not_from_the_news(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-answer-dated");
    let home = TestHome::new("channels-answer-dated");
    let (_guard, handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let this = "channels-answer-dated-box";
    returns::start_over();
    let session = session_of(cx, &ws, this);
    session.set_no_answer_for_test(true);
    news(cx, handle, &ws, News::Quiet(true));
    let said = Instant::now();
    session.set_no_answer_for_test(false);
    let after = Instant::now();
    std::thread::sleep(LATE);
    news(cx, handle, &ws, News::Quiet(false));
    let back = returns::back_for(this).expect("a Computer that answers again, on a link that is up, is a return of its own");
    assert!(said <= back.at && back.at <= after, "the return is dated at the word of the session and not {:?} later, when the window got to the news", back.at.saturating_duration_since(after));
    assert_eq!(returns::back().map(|back| back.number), Some(1), "the news that came later is no second return");
}

#[test]
fn a_session_counts_the_return_of_its_link_for_its_own_computer_at_the_moment_it_says_so() {
    let this = "session-counts-box";
    returns::start_over();
    let session = stand_in_session(this);
    // A Computer that stopped answering and then has its link cut to be mended: the "it does not wait" that comes with the cut is nothing coming back, and the link coming up is.
    session.set_no_answer_for_test(true);
    stand_in_condition(&session, Condition::Mending { tries: 1 });
    assert_eq!(returns::back_for(this), None, "a link that is cut is no return, and the Computer is not heard from by the word that ends its quiet while its link is cut");
    let before = Instant::now();
    stand_in_condition(&session, Condition::Up);
    let after = Instant::now();
    let back = returns::back_for(this).expect("the link came back");
    assert!(before <= back.at && back.at <= after, "dated at the word of the session");
    assert_eq!((back.number, back.first), (1, returns::Signal::Online));
    assert_eq!(returns::back_for("another-box"), None, "it is the return of that Computer and of no other");
    stand_in_condition(&session, Condition::Up);
    assert_eq!(returns::back().map(|back| back.number), Some(1), "the same word again is no change and no return");
    // A session that is of no Computer is this Mac's own server, which has no link to lose.
    let own = crate::session::Session::from_panes_for_test(1, Vec::new());
    stand_in_condition(&own, Condition::Mending { tries: 1 });
    stand_in_condition(&own, Condition::Up);
    assert_eq!(returns::back().map(|back| back.number), Some(1), "a session of no Computer counts nothing");
}

/// What the file lists for a Computer: its host and nothing else.
fn a_computer(name: &str, host: &str) -> crate::config::MachineConfig {
    crate::config::MachineConfig { name: name.to_string(), host: host.to_string(), command: None, ssh_args: Vec::new(), watch: false }
}

/// The window of the Computer takes up the file with `entry` as its only Computer, as it does when the settings are saved.
fn take_up(cx: &mut TestAppContext, ws: &Entity<Workspace>, entry: crate::config::MachineConfig) {
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            let mut config = ws.config.clone();
            config.machines = vec![entry];
            ws.apply_config(&config, cx);
        })
    });
}

/// The host that the file connection of the window asks, none where it has none.
fn far_host(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    ws.read_with(cx, |ws, _| ws.far_host())
}

#[test]
fn a_file_connection_is_made_again_for_another_way_in_and_for_nothing_else() {
    let one = a_computer("box", "me@one.example.org");
    assert!(!Workspace::far_is_stale(Some(&one), Some(&one)));
    let watched = crate::config::MachineConfig { watch: true, ..one.clone() };
    assert!(!Workspace::far_is_stale(Some(&one), Some(&watched)), "a watch is not a way in");
    let (host, program, key) = (
        a_computer("box", "me@two.example.org"),
        crate::config::MachineConfig { command: Some("/opt/cursio".to_string()), ..one.clone() },
        crate::config::MachineConfig { ssh_args: vec!["-i".to_string(), "key".to_string()], ..one.clone() },
    );
    for other in [&host, &program, &key] {
        assert!(Workspace::far_is_stale(Some(&one), Some(other)), "dialled with the host, the program there and the options of ssh");
    }
    assert!(Workspace::far_is_stale(Some(&one), None), "a Computer that the file lost has nothing to ask");
    assert!(Workspace::far_is_stale(None, Some(&one)), "and one that it gained is asked over a connection that is made for it");
    assert!(!Workspace::far_is_stale(None, None));
}

#[gpui_kit::test]
fn a_computer_that_is_only_watched_or_not_keeps_its_file_connection_and_one_reached_another_way_gets_a_new_one(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-rebind");
    let home = TestHome::new("channels-rebind");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let (far, dials) = refused();
    let this = "channels-rebind-box";
    let before = a_computer(this, "me@one.example.org");
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some(this.to_string());
            ws.config.machines = vec![before.clone()];
            ws.far = Some(far.clone());
        })
    });
    // Its files are refused, as a login is: the connection waits for a person.
    assert!(far.ask(Question::Home).unwrap_err().contains("Permission denied"));
    assert_eq!(dials.load(Ordering::SeqCst), 1);

    // The settings turn the watch on. That is no other way in, so the connection that waits for a person stays as it is.
    take_up(cx, &ws, crate::config::MachineConfig { watch: true, ..before.clone() });
    assert!(ws.read_with(cx, |ws, _| ws.far.as_ref().is_some_and(|now| Arc::ptr_eq(now, &far))), "a watch is no other way in");

    // A key is added. The connection that was refused went in without it, so the Computer is asked over a new one that nothing has dialled yet.
    take_up(cx, &ws, crate::config::MachineConfig { ssh_args: vec!["-i".to_string(), "key".to_string()], ..before.clone() });
    assert!(!ws.read_with(cx, |ws, _| ws.far.as_ref().is_some_and(|now| Arc::ptr_eq(now, &far))), "another way in is another connection");
    assert_eq!(far_host(cx, &ws).as_deref(), Some("me@one.example.org"));

    // Another host has the name, and the files are asked of that one. A file that no longer lists the Computer leaves nothing to ask.
    take_up(cx, &ws, a_computer(this, "me@two.example.org"));
    assert_eq!(far_host(cx, &ws).as_deref(), Some("me@two.example.org"));
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            let mut config = ws.config.clone();
            config.machines.clear();
            ws.apply_config(&config, cx);
        })
    });
    assert_eq!(far_host(cx, &ws), None);
    assert_eq!(dials.load(Ordering::SeqCst), 1, "nothing was dialled by any of it");
}

#[gpui_kit::test]
fn the_try_again_of_the_files_dials_the_refused_connection_once_and_rings_none_of_the_forwards(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-files-again");
    let home = TestHome::new("channels-files-again");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let (far, dials) = refused();
    let this = "channels-files-again-box";
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some(this.to_string());
            ws.far = Some(far.clone());
        })
    });
    // Two forwards of the Computer are down, one cut and waiting out a pause and one that gave up, and its files are refused as a login is.
    let _lost = StandIn::standing(this, 4331, 4331, false, ForwardState::Lost("connection reset".into()));
    let _failed = StandIn::standing(this, 4332, 4332, false, ForwardState::Failed("Permission denied (publickey).".into()));
    assert!(far.ask(Question::Home).unwrap_err().contains("Permission denied"));
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 1, "told why, and not dialled again");

    // The press on the trouble of the files lets that connection try, once, at the next question. It asks nothing of the forwards: each of them tries by itself.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.files_again(cx)));
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "one try");
    assert!(!was_asked_to_try_again(this, 4331), "a forward that waits out a pause is not rung by the files");
    assert!(!was_asked_to_try_again(this, 4332), "nor is one that gave up");
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "and the refusal waits for a person again");
}

/// What the file connection of a window is told, as the answer to a question, when its login is refused: the words that the block of the files is made from.
fn refusal_of(far: &Far) -> String {
    far.ask(Question::Home).expect_err("the login is refused")
}

#[gpui_kit::test]
fn the_files_offer_the_login_by_hand_for_what_a_login_mends_and_only_with_a_line_to_type(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-files-ask-login");
    let home = TestHome::new("channels-files-ask-login");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let this = "channels-files-ask-login-box";
    let (far, _dials) = refused();
    // What the refused connection tells of itself is what the block of the files is made from.
    let refusal = refusal_of(&far);
    let set = |cx: &mut TestAppContext, machine: Option<&str>, host: &str| {
        cx.update(|cx| {
            ws.update(cx, |ws, _| {
                ws.machine = machine.map(str::to_string);
                ws.config.machines = vec![a_computer(this, host)];
            })
        })
    };
    let asks = |cx: &mut TestAppContext, said: &str| ws.read_with(cx, |ws, _| ws.files_ask_a_login(said));

    set(cx, Some(this), "me@one.example.org");
    assert!(asks(cx, &refusal), "a login that is refused to the files: {refusal}");
    assert!(asks(cx, "Host key verification failed."), "a host key that was never trusted is said yes to in a terminal");
    // What no login mends: a key that changed is looked into first and not answered with a yes, a Cursio that is older or not there is put there, and a computer that did not answer is asked again.
    for said in [
        "WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!",
        "Cursio on build-box is older than this one, and cannot show its files yet. Put this one there (Settings, Computers).",
        "bash: cursio: command not found",
        "no route to the computer",
    ] {
        assert!(!asks(cx, said), "{said}");
    }
    // A place that ssh would read as an option has no line to type, and a window that is no Computer's has nobody to sign in to.
    set(cx, Some(this), "-oProxyCommand=x");
    assert!(!asks(cx, &refusal), "no line to type, so nothing to offer");
    set(cx, None, "me@one.example.org");
    assert!(!asks(cx, &refusal), "the files of this Mac are not refused a login");
}

#[gpui_kit::test]
fn the_press_on_the_sign_in_of_the_files_asks_for_the_line_of_its_own_computer_and_nothing_more(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-files-sign-in");
    let home = TestHome::new("channels-files-sign-in");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let this = "channels-files-sign-in-box";
    let (far, dials) = refused();
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some(this.to_string());
            ws.config.machines = vec![a_computer(this, "me@one.example.org")];
            ws.far = Some(far.clone());
        })
    });
    // Two Computers are open beside This Mac and both are well: the Thread of this one is up, and it is its files alone that are refused.
    add(cx, &ws, "channels-files-sign-in-other", Status::Ready, Vec::new());
    add(cx, &ws, this, Status::Ready, Vec::new());
    let machines = cx.update(|cx| ws.read(cx).machines.clone());
    let ix = machines.read_with(cx, |machines, _| machines.position(this)).expect("the chip of the Computer");
    let asked: Rc<RefCell<Vec<String>>> = Rc::default();
    let seen = asked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&machines, move |_, event: &MachinesEvent, _| {
            seen.borrow_mut().push(match event {
                MachinesEvent::SetUp(ix) => format!("set up {ix}"),
                _ => "something else".to_string(),
            });
        })
    });
    assert!(refusal_of(&far).contains("Permission denied"));
    assert_eq!(dials.load(Ordering::SeqCst), 1);

    cx.update(|cx| ws.update(cx, |ws, cx| ws.files_sign_in(cx)));
    assert_eq!(*asked.borrow(), [format!("set up {ix}")], "what the row of the heading's menu asks, for the chip of this Computer: no reconnect and no try of the files");
    assert_eq!(dials.load(Ordering::SeqCst), 1, "nothing is dialled by the press: the line is typed, and the Return is the person's");
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 1, "the refused connection waits for the end of the command");
}

#[gpui_kit::test]
fn the_end_of_the_sign_in_lets_what_waited_for_the_login_try_once_and_leaves_what_is_up_alone(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-files-signed-in");
    let home = TestHome::new("channels-files-signed-in");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let (far, dials) = refused();
    let (this, other) = ("channels-files-signed-in-box", "channels-files-signed-in-other");
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some(this.to_string());
            ws.far = Some(far.clone());
        })
    });
    // The forwards of the Computer: one cut and waiting out a pause, one that gave up, one that listens; a forward of another Computer is cut too. Its files are refused as a login is, and the panel shows why.
    let _lost = StandIn::standing(this, 4351, 4351, false, ForwardState::Lost("connection reset".into()));
    let _failed = StandIn::standing(this, 4352, 4352, false, ForwardState::Failed("Permission denied (publickey).".into()));
    let _listening = StandIn::open(this, 4353, 4353, false);
    let _elsewhere = StandIn::standing(other, 4354, 4354, false, ForwardState::Lost("connection reset".into()));
    let refusal = refusal_of(&far);
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 1, "told why, and not dialled again");
    cx.update(|cx| ws.update(cx, |ws, _| ws.files.trouble = Some(refusal.clone())));

    cx.update(|cx| ws.update(cx, |ws, cx| ws.computer_signed_in(cx)));
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "the files that were refused try once");
    assert!(was_asked_to_try_again(this, 4351), "a forward that waits out a pause tries now");
    assert!(was_asked_to_try_again(this, 4352), "one that gave up tries once more");
    assert!(!was_asked_to_try_again(this, 4353), "one that is listening is not touched: what is up is not made twice");
    assert!(!was_asked_to_try_again(other, 4354), "and the forwards of another Computer are none of its business");
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "a login that is refused again waits for a person again");

    // The panel was not showing the files (nothing was asked of them, so there is no trouble to show): a connection that was refused is let to try all the same.
    cx.update(|cx| ws.update(cx, |ws, _| ws.files.trouble = None));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.computer_signed_in(cx)));
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 3);
}

#[gpui_kit::test]
fn the_try_again_of_the_search_lets_a_refused_file_connection_try_as_that_of_the_files_does(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-search-again");
    let home = TestHome::new("channels-search-again");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let (far, dials) = refused();
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some("channels-search-again-box".to_string());
            ws.far = Some(far.clone());
        })
    });
    assert!(refusal_of(&far).contains("Permission denied"));
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 1, "told why, and not dialled again: the search would be told the same refusal for ever");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.files_try_again(cx)));
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "the press of the search is a person asking for a try, once");
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2);
}

#[gpui_kit::test]
fn the_file_connection_that_a_name_has_left_is_let_go_of_and_the_old_host_is_not_dialled_again(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-left-host");
    let home = TestHome::new("channels-left-host");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let (far, dials) = refused();
    let this = "channels-left-host-box";
    let one = a_computer(this, "me@one.example.org");
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some(this.to_string());
            ws.config.machines = vec![one.clone()];
            ws.far = Some(far.clone());
        })
    });
    assert!(refusal_of(&far).contains("Permission denied"));
    assert_eq!(dials.load(Ordering::SeqCst), 1);

    // A watch is no other way in: the connection that waits for a person is the window's own still, and is not let go of.
    take_up(cx, &ws, crate::config::MachineConfig { watch: true, ..one.clone() });
    assert!(far.ask(Question::Home).unwrap_err().contains("Permission denied"), "still the connection that was refused, told why");
    assert_eq!(dials.load(Ordering::SeqCst), 1);

    // The person pressed `Try again` and the file gave the name another host before the next question was asked: what holds the old connection is not let to dial the host that the name left.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.files_again(cx)));
    take_up(cx, &ws, a_computer(this, "me@two.example.org"));
    assert!(far.ask(Question::Home).unwrap_err().contains("let go of"), "the old connection is closed");
    assert_eq!(dials.load(Ordering::SeqCst), 1, "and nothing was dialled at the old host after the file said another");
    assert_eq!(far_host(cx, &ws).as_deref(), Some("me@two.example.org"), "the window asks the host that has the name now");
}

#[gpui_kit::test]
fn a_forward_offers_the_login_by_hand_only_while_it_waits_for_a_person_and_the_file_has_a_line_to_type(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-forward-ask-login");
    let home = TestHome::new("channels-forward-ask-login");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let this = "channels-forward-ask-login-box";
    let held = a_computer(this, "me@one.example.org");
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some(this.to_string());
            ws.config.machines = vec![held.clone()];
        })
    });
    // Five forwards of the Computer, each in a state of its own: one that gave up for a login, one that gave up for a port here that is taken, one that gave up for a key that changed,
    // one that was cut and waits out a pause to ask again by itself (with the same words) and one that is up.
    let _refused = StandIn::made_for(&held, 4361, 3000, true, ForwardState::Failed("me@one.example.org: Permission denied (publickey).".into()));
    let _taken = StandIn::made_for(&held, 4362, 3001, true, ForwardState::Failed("Port 4362 could not be listened on.".into()));
    let _changed = StandIn::made_for(&held, 4363, 3002, true, ForwardState::Failed("WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!".into()));
    let _cut = StandIn::made_for(&held, 4364, 3003, true, ForwardState::Lost("me@one.example.org: Permission denied (publickey).".into()));
    let _up = StandIn::made_for(&held, 4365, 3004, true, ForwardState::Listening);
    let offer = |cx: &mut TestAppContext, local: u16| ws.read_with(cx, |ws, _| ws.forward_asking_a_login(local).map(|(remote, _)| remote));
    assert_eq!(offer(cx, 4361), Some(3000), "the forward that was refused the login offers it, and says which port there it is");
    for local in [4362, 4363, 4364, 4365, 4366] {
        assert_eq!(offer(cx, local), None, "{local}: a sign-in mends neither a port that is taken nor a key that changed, and what tries by itself or is up is not waiting for a person, and a port with no forward has none");
    }
    let said = ws.read_with(cx, |ws, _| ws.forward_asking_a_login(4361).map(|(_, said)| said)).expect("offered");
    assert!(said.contains("Permission denied"), "what ssh said is what the offer shows as its reason: {said}");

    // The page that did not load is a forward's when its address is the port here of a forward that waits for a login, whichever way the address is written, and no other page is.
    let page = |cx: &mut TestAppContext, url: &str| ws.read_with(cx, |ws, _| ws.forward_refused_for(url).map(|(local, remote, _)| (local, remote)));
    for url in ["http://127.0.0.1:4361", "http://127.0.0.1:4361/app?x=1", "http://localhost:4361/", "localhost:4361"] {
        assert_eq!(page(cx, url), Some((4361, 3000)), "{url}");
    }
    for url in ["http://127.0.0.1:4362/", "http://127.0.0.1:4364/", "http://127.0.0.1:4365/", "http://127.0.0.1:4366/", "https://example.com/", "https://127.0.0.1:4361/", ""] {
        assert_eq!(page(cx, url), None, "{url}: not a page that a sign-in is for");
    }

    // Nothing to type: a place that ssh would read as an option has no line, and a window that is no Computer's has nobody to sign in to.
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.machines = vec![a_computer(this, "-oProxyCommand=x")]));
    assert_eq!(offer(cx, 4361), None, "no line to type, so nothing to offer");
    assert_eq!(page(cx, "http://127.0.0.1:4361/"), None);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.config.machines = vec![held.clone()];
            ws.machine = None;
        })
    });
    assert_eq!(offer(cx, 4361), None, "the forwards of a Computer are none of the first window's: it has no Computer to sign in to");
}

#[gpui_kit::test]
fn the_press_on_the_sign_in_of_a_forward_asks_for_the_line_of_its_own_computer_for_that_forward_and_nothing_more(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-forward-sign-in");
    let home = TestHome::new("channels-forward-sign-in");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let this = "channels-forward-sign-in-box";
    let held = a_computer(this, "me@one.example.org");
    let (far, dials) = refused();
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some(this.to_string());
            ws.config.machines = vec![held.clone()];
            ws.far = Some(far.clone());
        })
    });
    let _refused = StandIn::made_for(&held, 4371, 3000, true, ForwardState::Failed("me@one.example.org: Permission denied (publickey).".into()));
    let _other = StandIn::made_for(&held, 4372, 8080, true, ForwardState::Failed("me@one.example.org: Permission denied (publickey).".into()));
    // Two Computers are open beside This Mac and both are well: the Thread of this one is up, and it is one forward that is refused.
    add(cx, &ws, "channels-forward-sign-in-other", Status::Ready, Vec::new());
    add(cx, &ws, this, Status::Ready, Vec::new());
    let machines = cx.update(|cx| ws.read(cx).machines.clone());
    let ix = machines.read_with(cx, |machines, _| machines.position(this)).expect("the chip of the Computer");
    let asked: Rc<RefCell<Vec<String>>> = Rc::default();
    let seen = asked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&machines, move |_, event: &MachinesEvent, _| {
            seen.borrow_mut().push(match event {
                MachinesEvent::SetUpForward { ix, local, remote } => format!("set up {ix} for {local}:{remote}"),
                MachinesEvent::SetUp(ix) => format!("set up {ix}"),
                _ => "something else".to_string(),
            });
        })
    });

    // The files of this Computer were dialled while the window was set up, or are dialled by the question below, whichever comes first, and a refused login is dialled once and then waits for a person:
    // that dial belongs to the fixture. What was asked of the window is let run, and the dial is made certain and counted here, before the press, so that what the press itself does to the files is
    // the difference.
    cx.run_until_parked();
    assert!(refusal_of(&far).contains("Permission denied"));
    let before_the_press = dials.load(Ordering::SeqCst);
    assert!(before_the_press >= 1, "the files were dialled before the press, by the fixture, and the refusal waits for a person");

    cx.update(|cx| ws.update(cx, |ws, cx| ws.forward_sign_in(4371, 3000, cx)));
    cx.run_until_parked();
    assert_eq!(
        *asked.borrow(),
        [format!("set up {ix} for 4371:3000")],
        "what the row of the heading's menu asks, for the chip of this Computer, with the one forward: no reconnect, no try of the files, and not the sign-in of the whole Computer"
    );
    assert!(!was_asked_to_try_again(this, 4371), "the press only types the line: the forward is asked when the command that the person runs ends");
    assert!(!was_asked_to_try_again(this, 4372), "and no other forward is");
    assert_eq!(dials.load(Ordering::SeqCst), before_the_press, "the press dialled nothing of the files");
    // Nothing rang the files either: the next question of them is refused as before, from the refusal that waits, and is no new dial.
    assert!(refusal_of(&far).contains("Permission denied"));
    assert_eq!(dials.load(Ordering::SeqCst), before_the_press, "the refused files still wait for a person: the sign-in of a forward is none of theirs");

    // The Computer is not on the list of the shell any more (its chip is gone): there is nobody to ask, and nothing is told.
    asked.borrow_mut().clear();
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = Some("channels-forward-sign-in-gone".to_string())));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.forward_sign_in(4371, 3000, cx)));
    assert!(asked.borrow().is_empty(), "a Computer with no chip is not signed in to");
}

#[gpui_kit::test]
fn what_the_old_host_said_of_the_changes_is_asked_again_when_another_host_has_the_name(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-rebind-changes");
    let home = TestHome::new("channels-rebind-changes");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let this = "channels-rebind-changes-box";
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some(this.to_string());
            ws.config.machines = vec![a_computer(this, "me@one.example.org")];
        })
    });
    // The Changes were read from the first host and are believed: nothing says that they are old.
    cx.update(|cx| ws.update(cx, |ws, _| ws.files.card.ship.stale = false));
    take_up(cx, &ws, a_computer(this, "me@two.example.org"));
    assert_eq!(far_host(cx, &ws).as_deref(), Some("me@two.example.org"));
    assert!(
        ws.read_with(cx, |ws, _| ws.files.card.ship.stale && ws.files.card.ship.failed_at.is_none()),
        "the project's changes are not those of the host that had the name: they are asked of the new one at the next look"
    );
}

#[gpui_kit::test]
fn the_end_of_a_sign_in_asks_a_session_that_gave_up_for_a_login_to_try_once_and_touches_no_other(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("channels-session-signed-in");
    let home = TestHome::new("channels-session-signed-in");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    // Use a fresh connected session. The initial window fixture closes its temporary link, which also rings the retry bell.
    let session = stand_in_session("channels-session-signed-in-box");
    cx.update(|cx| ws.update(cx, |ws, _| {
        ws.machine = Some("channels-session-signed-in-box".to_string());
        ws.session = session.clone();
    }));
    assert!(!was_asked_to_reconnect(&session));
    // A session that is up has nothing waiting for a person: the sign-in of its files or forwards does not ask it to reconnect.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.computer_signed_in(cx)));
    assert!(!was_asked_to_reconnect(&session), "a session that is up is left as it is");
    // One that is being mended by itself is not asked either: its own pause runs out.
    stand_in_condition(&session, Condition::Mending { tries: 2 });
    cx.update(|cx| ws.update(cx, |ws, cx| ws.computer_signed_in(cx)));
    assert!(!was_asked_to_reconnect(&session), "a session that is being mended is left to its pause");
    // One that gave up for a login waits for a person, and the sign-in that was just made is the person's word: it tries once.
    stand_in_condition(&session, Condition::Stuck { short: "needs a login", said: "No key.".into() });
    cx.update(|cx| ws.update(cx, |ws, cx| ws.computer_signed_in(cx)));
    assert!(was_asked_to_reconnect(&session), "a session that gave up for a login tries again when the sign-in ends");
}
