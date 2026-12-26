//! What a banner about a pane begins with and what its press finds again (`address.rs`), and what the Notifier hands the system of it: the words and the
//! keeping are logic, so these read order, identity and what is left out, never how a word looks. Nothing here touches the system: a recorder takes its
//! place (`Poster`), and what a Mac and what Windows would be shown of the same banner is read through their two stand-ins (`picture::request_in`,
//! `toast::xml`).

use super::address::*;
use super::*;
use crate::theme::{Appearance, Theme};
use crate::vendors::VendorId;
use std::path::PathBuf;

/// What the system would have been told, in order.
#[derive(Default)]
struct Recorder {
    posted: Vec<SystemNotification>,
    dismissed: Vec<String>,
}

impl Poster for Recorder {
    fn post(&mut self, notification: SystemNotification) {
        self.posted.push(notification);
    }

    fn dismiss(&mut self, name: &str) {
        self.dismissed.push(name.to_string());
    }
}

fn anchor(project: &str, thread: &str) -> Anchor {
    Anchor { project: Some(PathBuf::from(project)), thread: Some(thread.to_string()), recipient: None }
}

fn seat(pane: u32, project: Option<&str>, thread: Option<&str>) -> Seat {
    Seat { pane, project: project.map(PathBuf::from), thread: thread.map(str::to_string), carried: Vec::new() }
}

fn told(pane: u32, kind: Kind, title: &str, body: &str, anchor: Option<Anchor>) -> Note {
    Note { machine: None, pane, kind, title: title.to_string(), body: body.to_string(), anchor }
}

fn before(line: &str, first: &str, second: &str) -> bool {
    matches!((line.find(first), line.find(second)), (Some(at), Some(later)) if at < later)
}

// ---- the words -------------------------------------------------------------------------------------------------------

#[test]
fn the_first_line_names_the_project_then_the_place_then_the_tab() {
    let line = lead(Lead { project: Some("api"), place: Some("devbox"), tab: Some("fix login") });
    assert!(before(&line, "api", "devbox") && before(&line, "devbox", "fix login"), "{line}");
    let plain = lead(Lead { project: Some("api"), place: None, tab: Some("fix login") });
    assert!(before(&plain, "api", "fix login") && !plain.contains("devbox"), "{plain}");
}

#[test]
fn a_tab_that_is_called_as_its_project_is_said_once_and_a_part_that_is_missing_is_left_out() {
    let once = lead(Lead { project: Some("api"), place: None, tab: Some(" api ") });
    assert_eq!(once.matches("api").count(), 1, "{once}");
    assert_eq!(lead(Lead { project: None, place: None, tab: Some("fix login") }), "fix login", "a tab with no project is its own first line");
    assert_eq!(lead(Lead { project: Some("api"), place: None, tab: None }), "api");
    assert_eq!(lead(Lead { project: Some("  "), place: Some(""), tab: Some("\n") }), "", "blanks name nothing");
    let remote_only = lead(Lead { project: None, place: Some("devbox"), tab: Some("fix login") });
    assert!(before(&remote_only, "devbox", "fix login"), "{remote_only}");
}

#[test]
fn the_first_line_always_fits_what_windows_cuts_a_title_at_and_the_tab_is_the_end_of_it() {
    let long = "x".repeat(200);
    let wide = "\u{436}".repeat(200);
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}".repeat(60);
    for each in [long.as_str(), wide.as_str(), family.as_str()] {
        for place in [None, Some(each)] {
            let line = lead(Lead { project: Some(each), place, tab: Some(each) });
            assert_eq!(crate::graphemes::head(&line, crate::notify_verb::TITLE_LETTERS), line, "no part is so long that the line is cut by the system");
            assert!(line.ends_with('\u{2026}'), "a tab that is cut says so, and still ends the line: {line}");
            assert_eq!(windows_lines(&line, "")[0], line, "Windows shows the line as it is, with no cut of its own");
        }
    }
    // A short tab is kept whole at the end, whatever the project and the place are.
    let line = lead(Lead { project: Some(long.as_str()), place: Some(long.as_str()), tab: Some("fix login") });
    assert!(line.ends_with("fix login"), "{line}");
}

/// Mended to the new fact: `place_of` is given the folder of the project and of each twin of its name, not the one folder, so that the place can be cut with the twins in view
/// (`place_tests.rs`). What this pins is what it always pinned: the computer, then the folder, each where there is one, and blanks name nothing.
#[test]
fn what_tells_a_project_from_another_is_the_computer_and_then_the_folder() {
    let folders = |words: &[&str]| -> Vec<String> { words.iter().map(|word| word.to_string()).collect() };
    assert_eq!(place_of(None, &[]), None);
    assert_eq!(place_of(Some("devbox"), &[]).as_deref(), Some("devbox"));
    assert_eq!(place_of(None, &folders(&["work", "oss"])).as_deref(), Some("work"));
    let both = place_of(Some("devbox"), &folders(&["work", "oss"])).expect("both are said");
    assert!(before(&both, "devbox", "work"), "{both}");
    assert_eq!(place_of(Some(" "), &folders(&[""])), None, "blanks name nothing");
}

#[test]
fn the_second_line_says_who_then_the_words_the_program_gave_and_then_what_happened() {
    let line = said(Some("Claude Code"), Some("Deploy"), "staging is up");
    assert!(before(&line, "Claude Code", "Deploy") && before(&line, "Deploy", "staging is up"), "{line}");
    assert_eq!(said(None, None, "tests are green"), "tests are green", "a program's own words are said as they are");
    assert_eq!(said(Some("Claude Code"), None, ""), "Claude Code", "an agent with nothing to add is named alone");
    // A program that ended and the agent that ran in it are one name, said once.
    let once = said(Some("Claude Code"), Some("claude code"), "Finished after 4 min");
    assert_eq!(once.matches("laude").count(), 1, "{once}");
}

#[test]
fn what_a_person_keeps_private_is_a_mask_only_while_the_window_hides_it() {
    let words = "mail me@work.com about it";
    assert_eq!(masked(false, words), words);
    let hidden = masked(true, words);
    assert!(!hidden.contains("me@work.com") && hidden.contains(crate::privacy::EMAIL_MASK), "{hidden}");
    assert_eq!(masked(true, "nothing private"), "nothing private");
}

// ---- where a press comes to --------------------------------------------------------------------------------------------

#[test]
fn a_press_with_nothing_kept_goes_to_the_number_it_has_as_it_always_did() {
    assert_eq!(arrive(7, None, &[]), Arrival::Pane(7));
    assert_eq!(arrive(7, None, &[seat(7, Some("/w/api"), Some("t-1"))]), Arrival::Pane(7));
}

#[test]
fn the_thread_is_found_where_it_went_whatever_the_number_of_its_pane_now_is() {
    let seats = [seat(7, Some("/w/api"), Some("t-other")), seat(12, Some("/w/api"), Some("t-1"))];
    assert_eq!(arrive(7, Some(&anchor("/w/api", "t-1")), &seats), Arrival::Pane(12), "the pane of that number holds another Thread now");
    // Two panes hold the Thread (a copy of it): the one the banner was told for wins, and else the first of them.
    let twice = [seat(5, None, Some("t-1")), seat(9, None, Some("t-1")), seat(3, None, Some("t-1"))];
    assert_eq!(arrive(9, Some(&anchor("/w/api", "t-1")), &twice), Arrival::Pane(9));
    assert_eq!(arrive(4, Some(&anchor("/w/api", "t-1")), &twice), Arrival::Pane(3));
}

#[test]
fn a_pane_that_holds_another_thread_is_still_the_tab_the_banner_named_while_it_is_in_the_same_project() {
    let seats = [seat(7, Some("/w/api"), Some("t-new"))];
    assert_eq!(arrive(7, Some(&anchor("/w/api", "t-1")), &seats), Arrival::Pane(7), "the Thread was replaced where it stood");
    // A number that has been given to a tab of another project is not followed.
    let given = [seat(7, Some("/w/docs"), Some("t-new")), seat(8, Some("/w/api"), Some("t-x"))];
    assert_eq!(arrive(7, Some(&anchor("/w/api", "t-1")), &given), Arrival::Project(PathBuf::from("/w/api")));
}

#[test]
fn when_the_thread_is_gone_the_projects_own_tab_is_the_way_and_when_that_is_gone_too_nothing_is() {
    let seats = [seat(8, Some("/w/api"), Some("t-x")), seat(9, Some("/w/docs"), None)];
    assert_eq!(arrive(7, Some(&anchor("/w/api", "t-1")), &seats), Arrival::Project(PathBuf::from("/w/api")));
    assert_eq!(arrive(7, Some(&anchor("/w/gone", "t-1")), &seats), Arrival::Gone);
    assert_eq!(arrive(7, Some(&Anchor::default()), &[]), Arrival::Gone, "a banner that kept nothing of a pane that is not there");
    assert_eq!(arrive(7, Some(&anchor("/w/api", "t-1")), &[]), Arrival::Gone);
}

// ---- what the notifier keeps and tells -----------------------------------------------------------------------------------

#[test]
fn a_click_gets_back_what_its_banner_was_about_even_after_a_newer_banner_took_its_place() {
    let (mut notifier, mut recorder) = (Notifier::new(true), Recorder::default());
    let (first, second) = (anchor("/w/api", "t-1"), anchor("/w/api", "t-2"));
    assert!(notifier.deliver(told(7, Kind::Told, "api", "one", Some(first.clone())), &mut recorder));
    assert!(notifier.deliver(told(7, Kind::Told, "api", "two", Some(second.clone())), &mut recorder));
    let (old, new) = (recorder.posted[0].tag.to_string(), recorder.posted[1].tag.to_string());
    assert_eq!(notifier.respond(&old, None).expect("a click always answers").anchor, Some(first));
    assert_eq!(notifier.respond(&new, None).expect("a click always answers").anchor, Some(second));
    assert_eq!(notifier.respond("cursio::7#1", None).expect("a name that was never told still opens its pane").anchor, None);
}

#[test]
fn a_banner_about_no_pane_keeps_nothing_and_the_oldest_of_many_is_let_go_of() {
    let (mut notifier, mut recorder) = (Notifier::new(true), Recorder::default());
    assert!(notifier.deliver(told(0, Kind::Told, "Cursio", "words", None), &mut recorder));
    let name = recorder.posted[0].tag.to_string();
    assert_eq!(notifier.respond(&name, None).expect("a click").anchor, None);
    for at in 0..(ANCHORS_KEPT + 3) {
        assert!(notifier.deliver(told(3, Kind::Told, "api", "again", Some(anchor("/w/api", &format!("t-{at}")))), &mut recorder));
    }
    let names: Vec<String> = recorder.posted.iter().map(|posted| posted.tag.to_string()).collect();
    assert_eq!(notifier.respond(&names[1], None).expect("a click").anchor, None, "the oldest is no longer kept");
    let last = names.last().expect("told");
    assert_eq!(notifier.respond(last, None).expect("a click").anchor, Some(anchor("/w/api", &format!("t-{}", ANCHORS_KEPT + 2))));
}

#[test]
fn an_ask_and_a_notice_of_helpers_keep_what_they_were_about_as_well() {
    let (mut notifier, mut recorder) = (Notifier::new(true), Recorder::default());
    let ask = told(4, Kind::Waiting, "api \u{b7} fix login", "Claude Code \u{b7} Permission: Run `ls`", Some(anchor("/w/api", "t-4")));
    assert!(notifier.ask(":4#1", ask, true, Some("Run `ls`"), &mut recorder));
    let name = recorder.posted[0].tag.to_string();
    assert_eq!(notifier.respond(&name, None).expect("a click").anchor, Some(anchor("/w/api", "t-4")));
    let manager = told(9, Kind::Finished, "api \u{b7} manager", "Claude Code \u{b7} 3 helpers finished", Some(anchor("/w/api", "t-9")));
    assert!(notifier.group(manager, &[10, 11], &mut recorder));
    let group = recorder.posted.last().expect("told").tag.to_string();
    assert_eq!(notifier.respond(&group, None).expect("a click").anchor, Some(anchor("/w/api", "t-9")));
}

#[test]
fn while_the_window_hides_what_is_private_every_banner_is_told_and_recorded_with_a_mask_for_an_address() {
    let mut notifier = Notifier::new(true);
    notifier.set_hidden(true);
    let mut recorder = Recorder::default();
    assert!(notifier.deliver(told(2, Kind::Finished, "api \u{b7} me@work.com", "Done \u{b7} write to ann@lab.org", None), &mut recorder));
    let said = &recorder.posted[0];
    for words in [&*said.title, &*said.body] {
        assert!(!words.contains('@') || words.contains(crate::privacy::EMAIL_MASK), "{words}");
        assert!(!words.contains("me@work.com") && !words.contains("ann@lab.org"), "{words}");
    }
    let last = notifier.last().expect("kept");
    assert_eq!((last.title.as_str(), last.body.as_str()), (&*said.title, &*said.body), "what is recorded is what the person is told");
    assert!(notifier.limit_reset(told(3, Kind::Reset, "me@work.com", "can go on", None), "t-3", 1, &mut recorder));
    assert!(!recorder.posted[1].title.contains("me@work.com"), "a limit that reset is told as the others are");
    notifier.set_hidden(false);
    assert!(notifier.deliver(told(5, Kind::Finished, "me@work.com", "Done", None), &mut recorder));
    assert_eq!(&*recorder.posted[2].title, "me@work.com", "with the switch off the words are as they are");
}

#[test]
fn a_yes_is_never_offered_for_a_line_that_the_mask_changed() {
    for (line, buttons) in [("Run `git config user.email me@work.com`", vec!["open"]), ("Run `git status`", vec!["allow", "deny", "open"])] {
        let mut notifier = Notifier::new(true);
        notifier.set_hidden(true);
        notifier.set_buttons(true);
        let mut recorder = Recorder::default();
        let ask = told(6, Kind::Waiting, "api \u{b7} fix login", &format!("Claude Code \u{b7} Permission: {line}"), None);
        assert!(notifier.ask(":6#1", ask, true, Some(line), &mut recorder));
        let ids: Vec<&str> = recorder.posted[0].actions.iter().map(|action| &*action.id).collect();
        assert_eq!(ids, buttons, "{line}");
        let said = notifier.last_banner_offer().and_then(|(_, said)| said.map(str::to_string));
        assert_eq!(said.is_some(), buttons.contains(&"allow"), "what a yes would allow is kept only when the banner says it whole: {line}");
    }
}

// ---- what a Mac and what Windows are told of the same banner ----------------------------------------------------------------

fn mac(notification: &SystemNotification, dot: Option<crate::mark::Status>) -> super::picture::Request {
    let dir = crate::testkit::scratch::fresh("banner-address-mac").join("pictures");
    let spec = VendorId::Claude.spec();
    let look = super::picture::Look {
        face: crate::widgets::Face::Logo(spec.logo),
        tint: crate::widgets::Tint { rgb: crate::mark::auto_rgb(spec.key), chosen: false },
        theme: Theme::new(Appearance::Dark),
    };
    let renderer = gpui_kit::SvgRenderer::new(std::sync::Arc::new(()));
    super::picture::request_in(&dir, notification, &look, dot, &renderer).expect("a request is made")
}

/// The lines of text that Windows shows of a title and a body, in order.
fn windows_lines(title: &str, body: &str) -> Vec<String> {
    let xml = crate::toast::xml(title, body, &[]);
    xml.split("<text>").skip(1).filter_map(|rest| rest.split_once("</text>").map(|(text, _)| text.to_string())).collect()
}

#[test]
fn both_platforms_are_told_the_project_and_the_tab_first_and_the_agent_and_what_waits_under_them() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    let line = lead(Lead { project: Some("api"), place: None, tab: Some("fix login") });
    let ask = told(4, Kind::Waiting, &line, &said(Some("Claude Code"), None, "Permission: Run `cargo test`"), Some(anchor("/w/api", "t-4")));
    assert!(notifier.ask(":4#1", ask, true, Some("Run `cargo test`"), &mut recorder));
    let posted = &recorder.posted[0];
    // Windows shows the two lines as they are, and the tab is on the first.
    let lines = windows_lines(&posted.title, &posted.body);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(before(&lines[0], "api", "fix login"), "{lines:?}");
    assert!(before(&lines[1], "Claude Code", "cargo test"), "{lines:?}");
    // A Mac that gives the banner a picture shows the project as its title and the tab under it, and the same body.
    let request = mac(posted, Some(crate::mark::Status::Needs));
    assert_eq!((request.title.as_str(), request.subtitle.as_deref()), ("api", Some("fix login")));
    assert_eq!(request.body, &*posted.body, "the body is the same words on both");
    assert_eq!(request.identifier, &*posted.tag, "and the name that a press brings back");
    assert_eq!(request.buttons.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["allow", "deny", "open"], "and the same buttons");
}

#[test]
fn a_mask_for_an_address_is_the_same_on_both_platforms_and_in_the_second_line_of_a_mac() {
    let mut notifier = Notifier::new(true);
    notifier.set_hidden(true);
    let mut recorder = Recorder::default();
    let note = told(2, Kind::Finished, &lead(Lead { project: Some("api"), place: None, tab: Some("me@work.com") }), "Claude Code \u{b7} Done", None);
    assert!(notifier.deliver(note, &mut recorder));
    let posted = &recorder.posted[0];
    let toast = windows_lines(&posted.title, &posted.body);
    let request = mac(posted, Some(crate::mark::Status::Unseen));
    assert!(toast.iter().all(|line| !line.contains("me@work.com")) && toast[0].contains(crate::privacy::EMAIL_MASK), "{toast:?}");
    assert_eq!(request.subtitle.as_deref(), Some(crate::privacy::EMAIL_MASK), "the tab, which is the Mac's second line, is a mask too");
    assert!(!request.title.contains("me@work.com") && !request.body.contains("me@work.com"));
}
