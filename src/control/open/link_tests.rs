//! `cursio ADDRESS` (b2578): the link of a page, a tracker or a notification handed to the window of this computer, by a shell or by the launcher of a PC. The window and the start of the app are
//! made up here, as in `tests`. What is pinned is who may ask (a person, never an agent), that the window is given the address whole and as ONE question, what comes back, and what the command
//! takes for a link.

use super::*;
use std::collections::VecDeque;

const LINK: &str = "cursio://prompt?text=fix%20the%20build&x=%26";

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

/// The window and the app as this test says them: the answers that the door gives in turn (none left: no window), the questions it was given, and how often the app was started.
struct FakeWindow {
    answers: VecDeque<Door>,
    asked: Vec<Asked>,
    started: usize,
    paused: Duration,
}

impl FakeWindow {
    fn new(answers: Vec<Door>) -> FakeWindow {
        FakeWindow { answers: answers.into(), asked: Vec::new(), started: 0, paused: Duration::ZERO }
    }

    fn says(text: &str) -> Door {
        Door::Answered(text.to_string())
    }
}

impl Doors for FakeWindow {
    fn ask(&mut self, asked: &Asked) -> Door {
        self.asked.push(asked.clone());
        self.answers.pop_front().unwrap_or(Door::Nobody)
    }

    fn start_app(&mut self) -> Result<(), String> {
        self.started += 1;
        Ok(())
    }

    fn pause(&mut self, how_long: Duration) {
        self.paused += how_long;
    }
}

#[test]
fn a_word_is_a_link_when_it_begins_with_the_scheme_in_any_case_and_nothing_else_is() {
    for word in [LINK, "cursio://", "CURSIO://open?folder=%2Ftmp", "Cursio://x", "cursio://\u{e9}"] {
        assert!(is_link_word(word), "{word}");
    }
    for word in [
        "", "cursio:", "cursio:/x", "cursio:x", "cursio//x", "curs", " cursio://x", "xcursio://x", "-cursio://x", "http://cursio://x", "file:///tmp", "\u{e7}ursio://x", "cursio:\u{e9}x",
        "cursio:/\u{e9}", "cursio.//x", "/tmp/cursio://x", "./cursio://x",
    ] {
        assert!(!is_link_word(word), "{word:?}");
    }
}

#[test]
fn a_link_goes_to_the_window_of_a_person_as_one_question_and_what_the_window_says_is_the_commands_end() {
    let mut window = FakeWindow::new(vec![FakeWindow::says("opened\n")]);
    assert_eq!(open_link(LINK, true, &mut window), Ok(0));
    assert_eq!(window.asked, [Asked::Link(LINK.to_string())], "the address goes whole, and once");
    assert_eq!(window.started, 0, "a window that answers is not started again");
    // What the window refuses is its own sentence, said as the command's.
    let mut window = FakeWindow::new(vec![FakeWindow::says("cursio: That link is not whole, so nothing was opened.\n")]);
    assert_eq!(open_link(LINK, true, &mut window), Err("That link is not whole, so nothing was opened.".to_string()));
    // A window that does not know the address yet is a failure of this try, and the person tries again.
    let mut window = FakeWindow::new(vec![FakeWindow::says("not yet\n")]);
    assert!(open_link(LINK, true, &mut window).is_err());
    // A window that cannot be asked says why.
    let mut window = FakeWindow::new(vec![Door::Failed("the window did not answer in time".to_string())]);
    assert_eq!(open_link(LINK, true, &mut window), Err("the window did not answer in time".to_string()));
}

#[test]
fn an_agent_never_takes_the_window_with_a_link_and_a_link_too_long_for_the_door_is_not_asked() {
    let mut window = FakeWindow::new(vec![FakeWindow::says("opened\n")]);
    let refused = open_link(LINK, false, &mut window).expect_err("a link of an agent's call is refused");
    assert!(refused.contains("agent"), "{refused}");
    assert!(window.asked.is_empty() && window.started == 0, "nothing was asked and nothing was started for an agent");
    let long = format!("cursio://prompt?text={}", "a".repeat(open_door::MOST_QUESTION));
    let refused = open_link(&long, true, &mut window).expect_err("a link that the door cannot read is refused");
    assert!(refused.contains("too long"), "{refused}");
    assert!(window.asked.is_empty() && window.started == 0, "and it is not asked either");
}

#[test]
fn with_no_window_open_the_app_is_started_once_and_the_link_is_asked_again_until_a_window_answers() {
    let mut window = FakeWindow::new(vec![Door::Nobody, Door::Nobody, FakeWindow::says("opened\n")]);
    assert_eq!(open_link(LINK, true, &mut window), Ok(0));
    assert_eq!(window.asked.len(), 3, "once before the start and twice after it");
    assert!(window.asked.iter().all(|asked| *asked == Asked::Link(LINK.to_string())), "the same address each time");
    assert_eq!(window.started, 1);
    assert_eq!(window.paused, LOOK * 2);
}

#[test]
fn a_link_is_the_one_word_of_the_command_and_a_word_after_it_is_refused_before_anything_is_asked() {
    // A link that a program hands over with another word after it (a quote in an address that ends the word early) is not opened: the command takes one word, and this is decided before any door.
    for extra in ["extra", "..", "/etc", "cursio://other"] {
        let said = open(&words(&[LINK, extra])).expect_err("two words are not one link");
        assert!(said.contains("one folder or file at a time"), "{extra}: {said}");
    }
    for extra in ["--machine=other", "-x"] {
        assert!(open(&words(&[LINK, extra])).is_err(), "{extra}: an option after the link is no option of the command");
    }
}
