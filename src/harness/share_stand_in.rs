//! The screen share in a scripted run, where no station stands (an offscreen build only: the steps `share`, `shareevent`, `sharepress`, `sharepanel` and `sharelog` of `harness.rs`). What it
//! reaches of the window's side is only what `chat_ui/screen_script.rs` lets it: the strip's press, a redraw and the two panels.
//!
//! The app that a person runs connects the station of window control and nothing else, and a scripted run never starts it, so no controller is there and the screen's button is not drawn. The
//! step `share on` connects a controller of the run's own in its place. It answers a press as the station's bridge does and says nothing of its own: a Go is granted (a whole screen is first
//! answered with a made-up picture of it, as the station answers, and the press that names that picture is granted), a Resume is resumed, the right to work the window is given, the microphone is
//! told shut, and a Pause, a Stop and an answer ask nothing back, since the strip took them at once. What the lease would say (a pause for the
//! person's hands, a mark, a question, a window that is gone) is said by the script, one event to a line, and the strip's own presses are made by the script as the strip makes them. The button,
//! the list, the card, the strip and the marks are the app's own and are pressed and drawn through its window and panels: nothing here goes round them, and none of it is in the app that ships.
//!
//! `shareevent` takes `granted [X Y W H]`, `moved X Y W H`, `paused person|typing|speaking|away|changed|agent`, `resumed`, `reach look|work`, `marked X Y W H LABEL SAYS [doing]`, `unmarked`,
//! `asks ID KIND LABEL ACTION X Y W H` (KIND is `target`, `send`, `delete`, `permission`, `payment`, `password`, `protected` or `work`), `unasked ID`, `listening yes|no` and
//! `ended person|escape|window_gone|thread_closed|quit|agent|refused:WORDS|lost:WORDS`. Rectangles are in the points of the one screen that a scripted run is told of (1440 by 900).
//! What the agent saw and did, for the Voice screen of a Thread: `seen ID [X Y W H]` is a made-up picture of the window handed to the agent (the rectangle is where the window stood),
//! `pointed ID X Y W H LABEL SAYS [doing]` a place in the picture of that name, and `worked LABEL ACTION [changed|unchanged|gone|unseen]` a step that the platform confirmed, with what the
//! window came to after it where that is said.
//! `sharepress` takes `pause`, `resume`, `stop`, `escape`, `allow ID`, `refuse ID` and `listen yes|no`.

use crate::chat_ui::screen_script::{self as windows, Panel};
use crate::screen::attended_ui as share;
use gpui_kit::{AnyWindowHandle, App};
use std::sync::{Arc, Mutex};

/// What the person's presses asked of the controller, oldest first.
static ASKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A made-up picture of a screen: a PNG of 16 by 10 pixels with a band along its top, and nobody's screen.
const MADE_UP: [u8; 84] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x0a, 0x08, 0x02, 0x00, 0x00, 0x00, 0x32, 0xdc, 0x49, 0xcb,
    0x00, 0x00, 0x00, 0x1b, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xd0, 0x88, 0x5a, 0x40, 0x12, 0x62, 0x20, 0x59, 0xc3, 0xb3, 0x67, 0xaf, 0x49, 0x42, 0xa3, 0x1a, 0x68, 0xa2, 0x01, 0x00, 0x83, 0xe2,
    0x7f, 0xd0, 0x21, 0x9c, 0xa1, 0x26, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The controller of the run: the station's answers to a press, and no more.
struct Desk;

impl share::Controller for Desk {
    // Offer the same single screen that the script draws on. Its preview always comes from MADE_UP.
    fn displays(&self) -> Vec<share::Scope> {
        vec![share::Scope::Display { id: 1, name: "Sample display".into() }]
    }

    fn request(&self, request: share::Request) {
        if let Ok(mut asked) = ASKED.lock() {
            asked.push(describe(&request));
        }
        let said = match request {
            share::Request::Grant { scope: share::Scope::Display { .. }, picture: None, .. } => {
                Some(share::Event::Pictured(share::Picture { id: "p1.0000".to_string(), width: 16, height: 10, png: Arc::new(MADE_UP.to_vec()) }))
            }
            share::Request::Grant { .. } => Some(share::Event::Granted { frame: None }),
            share::Request::WorkAndFront { owner, scope, epoch } => {
                share::with(|ui| {
                    if ui.access_matches(&owner, &scope, epoch, share::Reach::Look) {
                        ui.apply(share::Event::Reach(share::Reach::Work));
                        if ui.intend(share::Intent::Front).is_some() {
                            ui.apply(share::Event::Handed(true));
                        }
                    }
                });
                None
            }
            share::Request::Work { .. } => Some(share::Event::Reach(share::Reach::Work)),
            share::Request::Look { .. } => Some(share::Event::Reach(share::Reach::Look)),
            share::Request::Resume | share::Request::FrontAndResume { .. } => Some(share::Event::Resumed),
            share::Request::Listen(_) => Some(share::Event::Listening(false)),
            share::Request::Pause | share::Request::Stop(_) | share::Request::Answer { .. } | share::Request::Front | share::Request::Back => None,
        };
        if let Some(said) = said {
            share::with(|ui| ui.apply(said));
        }
    }
}

fn describe(request: &share::Request) -> String {
    match request {
        share::Request::Grant { recipient, scope, picture, .. } => {
            let shown = picture.as_ref().map(|id| format!(" for picture {id}")).unwrap_or_default();
            format!("grant {} to {}{shown}", scope_words(scope), recipient.agent)
        }
        share::Request::WorkAndFront { scope, .. } => format!("work and front {}", scope_words(scope)),
        share::Request::Work { scope } => format!("work {}", scope_words(scope)),
        share::Request::Look { scope } => format!("look {}", scope_words(scope)),
        share::Request::Pause => "pause".to_string(),
        share::Request::Resume => "resume".to_string(),
        share::Request::FrontAndResume { scope, .. } => format!("front and resume {}", scope_words(scope)),
        share::Request::Stop(why) => format!("stop {why:?}"),
        share::Request::Answer { ask, allow } => format!("answer {ask} {}", if *allow { "allow" } else { "refuse" }),
        share::Request::Listen(on) => format!("listen {}", if *on { "yes" } else { "no" }),
        share::Request::Front => "front".to_string(),
        share::Request::Back => "back".to_string(),
    }
}

fn scope_words(scope: &share::Scope) -> String {
    match scope {
        share::Scope::Window { id, app, title } => format!("window {id} ({app}: {title})"),
        share::Scope::Display { id, name } => format!("display {id} ({name})"),
    }
}

/// The controller of the run is connected, and the windows draw the screen's button.
pub(super) fn on(cx: &mut App) {
    share::connect(Arc::new(Desk));
    windows::changed(cx);
}

/// It is taken away: a share that goes on is over, and the person is told so.
pub(super) fn off(cx: &mut App) {
    share::disconnect();
    windows::changed(cx);
}

/// What the controller was asked, a line to a request.
pub(super) fn log() -> String {
    let asked = ASKED.lock().map(|asked| asked.clone()).unwrap_or_default();
    asked.iter().map(|line| format!("{line}\n")).collect()
}

/// The controller says one thing of the share, and the windows draw it.
pub(super) fn say(words: &[String], cx: &mut App) -> Result<(), String> {
    let event = event_of(words)?;
    share::with(|ui| ui.apply(event));
    windows::changed(cx);
    Ok(())
}

/// The person presses one control of the strip, as the strip's own button does.
pub(super) fn press(words: &[String], cx: &mut App) -> Result<(), String> {
    windows::press(intent_of(words)?, cx);
    Ok(())
}

/// The window of the strip or of the marks, while it is open.
pub(super) fn panel(which: &str, cx: &App) -> Option<AnyWindowHandle> {
    match which {
        "strip" => windows::panel(Panel::Strip, cx),
        "marks" => windows::panel(Panel::Marks, cx),
        _ => None,
    }
}

fn word<'a>(words: &'a [String], at: usize, what: &str) -> Result<&'a str, String> {
    words.get(at).map(String::as_str).ok_or_else(|| format!("`{}` is short of {what}", words.join(" ")))
}

fn number(words: &[String], at: usize, what: &str) -> Result<f64, String> {
    let text = word(words, at, what)?;
    text.parse().map_err(|_| format!("`{text}` is not a number, and {what} is one"))
}

fn id(words: &[String], at: usize) -> Result<u64, String> {
    let text = word(words, at, "the number of the question")?;
    text.parse().map_err(|_| format!("`{text}` is not the number of a question"))
}

fn rect(words: &[String], at: usize) -> Result<share::Rect, String> {
    Ok(share::Rect::new(number(words, at, "x")?, number(words, at + 1, "y")?, number(words, at + 2, "the width")?, number(words, at + 3, "the height")?))
}

fn yes_no(words: &[String], at: usize) -> Result<bool, String> {
    match word(words, at, "yes or no")? {
        "yes" => Ok(true),
        "no" => Ok(false),
        other => Err(format!("`{other}` is neither yes nor no")),
    }
}

fn pause_of(name: &str) -> Result<share::PauseWhy, String> {
    Ok(match name {
        "person" => share::PauseWhy::Person,
        "typing" => share::PauseWhy::Typing,
        "speaking" => share::PauseWhy::Speaking,
        "away" => share::PauseWhy::Away,
        "changed" => share::PauseWhy::Changed,
        "agent" => share::PauseWhy::Agent,
        other => return Err(format!("`{other}` is no reason for a pause")),
    })
}

fn end_of(name: &str) -> Result<share::EndWhy, String> {
    if let Some(said) = name.strip_prefix("refused:") {
        return Ok(share::EndWhy::Refused(said.to_string()));
    }
    if let Some(said) = name.strip_prefix("lost:") {
        return Ok(share::EndWhy::Lost(said.to_string()));
    }
    Ok(match name {
        "person" => share::EndWhy::Person,
        "escape" => share::EndWhy::DoubleEscape,
        "window_gone" => share::EndWhy::WindowGone,
        "thread_closed" => share::EndWhy::ThreadClosed,
        "quit" => share::EndWhy::Quit,
        "agent" => share::EndWhy::Agent,
        other => return Err(format!("`{other}` is no way for a share to end")),
    })
}

/// What the window came to after a step that a line says was done.
fn came_of(name: &str) -> Result<share::Came, String> {
    Ok(match name {
        "changed" => share::Came::Changed,
        "unchanged" => share::Came::Unchanged,
        "gone" => share::Came::Gone,
        "unseen" => share::Came::Unseen,
        other => return Err(format!("`{other}` is no word for what a window came to")),
    })
}

fn kind_of(name: &str) -> Result<share::AskKind, String> {
    Ok(match name {
        "target" => share::AskKind::Target,
        "send" => share::AskKind::Risky(share::Risk::Send),
        "delete" => share::AskKind::Risky(share::Risk::Delete),
        "permission" => share::AskKind::Risky(share::Risk::Permission),
        "payment" => share::AskKind::Risky(share::Risk::Payment),
        "password" => share::AskKind::Manual(share::Manual::Password),
        "protected" => share::AskKind::Manual(share::Manual::Protected),
        "work" => share::AskKind::Work,
        other => return Err(format!("`{other}` is no kind of question")),
    })
}

/// A line of `shareevent`, as what the controller says.
fn event_of(words: &[String]) -> Result<share::Event, String> {
    Ok(match word(words, 0, "an event")? {
        "granted" => share::Event::Granted { frame: if words.len() > 1 { Some(rect(words, 1)?) } else { None } },
        "moved" => share::Event::Moved(rect(words, 1)?),
        "paused" => share::Event::Paused(pause_of(word(words, 1, "the reason")?)?),
        "resumed" => share::Event::Resumed,
        "reach" => share::Event::Reach(match word(words, 1, "look or work")? {
            "look" => share::Reach::Look,
            "work" => share::Reach::Work,
            other => return Err(format!("`{other}` is neither look nor work")),
        }),
        "marked" => share::Event::Marked(share::Highlight {
            rect: rect(words, 1)?,
            label: word(words, 5, "the name of the element")?.to_string(),
            says: word(words, 6, "what is said of it")?.to_string(),
            doing: words.get(7).is_some_and(|last| last == "doing"),
        }),
        "unmarked" => share::Event::Unmarked,
        "seen" => share::Event::Seen(share::Frame {
            id: word(words, 1, "the name of the picture")?.to_string(),
            width: 16,
            height: 10,
            png: Arc::new(MADE_UP.to_vec()),
            at: if words.len() > 2 { Some(rect(words, 2)?) } else { None },
        }),
        "pointed" => share::Event::Pointed {
            frame: Some(word(words, 1, "the name of the picture")?.to_string()),
            highlight: share::Highlight {
                rect: rect(words, 2)?,
                label: word(words, 6, "the name of the element")?.to_string(),
                says: word(words, 7, "what is said of it")?.to_string(),
                doing: words.get(8).is_some_and(|last| last == "doing"),
            },
        },
        "covered" => share::Event::Covered,
        "worked" => share::Event::Worked(share::Done {
            label: word(words, 1, "the name of the element")?.to_string(),
            action: word(words, 2, "the action")?.to_string(),
            came: words.get(3).map(|came| came_of(came)).transpose()?,
        }),
        "asks" => {
            let ask = id(words, 1)?;
            share::Event::Asks(share::Ask {
                id: ask,
                kind: kind_of(word(words, 2, "the kind of question")?)?,
                target: share::Target {
                    selector: format!("scripted-{ask}"),
                    label: word(words, 3, "the name of the element")?.to_string(),
                    action: word(words, 4, "the action")?.to_string(),
                    rect: rect(words, 5)?,
                },
            })
        }
        "unasked" => share::Event::Unasked(id(words, 1)?),
        "listening" => share::Event::Listening(yes_no(words, 1)?),
        "ended" => share::Event::Ended(end_of(word(words, 1, "how it ended")?)?),
        other => return Err(format!("the controller says no `{other}`")),
    })
}

/// A line of `sharepress`, as what the strip asks.
fn intent_of(words: &[String]) -> Result<share::Intent, String> {
    Ok(match word(words, 0, "a control of the strip")? {
        "pause" => share::Intent::Pause,
        "resume" => share::Intent::Resume,
        "stop" => share::Intent::Stop,
        "escape" => share::Intent::DoubleEscape,
        "allow" => share::Intent::Allow(id(words, 1)?),
        "refuse" => share::Intent::Refuse(id(words, 1)?),
        "listen" => share::Intent::Listen(yes_no(words, 1)?),
        other => return Err(format!("the strip has no control called `{other}`")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn what_the_script_says_of_the_lease_is_what_the_controller_would_say() {
        let rect = share::Rect::new(10.0, 20.0, 300.0, 40.0);
        let table = [
            ("granted", share::Event::Granted { frame: None }),
            ("granted 10 20 300 40", share::Event::Granted { frame: Some(rect) }),
            ("moved 10 20 300 40", share::Event::Moved(rect)),
            ("paused typing", share::Event::Paused(share::PauseWhy::Typing)),
            ("resumed", share::Event::Resumed),
            ("reach work", share::Event::Reach(share::Reach::Work)),
            ("unmarked", share::Event::Unmarked),
            ("unasked 7", share::Event::Unasked(7)),
            ("listening yes", share::Event::Listening(true)),
            ("ended window_gone", share::Event::Ended(share::EndWhy::WindowGone)),
            ("ended refused:not ready", share::Event::Ended(share::EndWhy::Refused("not".to_string()))),
        ];
        for (text, wanted) in table {
            assert_eq!(event_of(&line(text)).unwrap(), wanted, "{text}");
        }
        let marked = event_of(&line("marked 10 20 300 40 Save saves doing")).unwrap();
        assert_eq!(marked, share::Event::Marked(share::Highlight { rect, label: "Save".to_string(), says: "saves".to_string(), doing: true }));
        let asked = event_of(&line("asks 4 send Send click 10 20 300 40")).unwrap();
        let share::Event::Asks(ask) = asked else { panic!("not a question") };
        assert_eq!((ask.id, ask.kind, ask.target.label.as_str(), ask.target.action.as_str(), ask.target.rect), (4, share::AskKind::Risky(share::Risk::Send), "Send", "click", rect));
    }

    #[test]
    fn what_the_script_says_of_what_the_agent_saw_and_did_is_what_the_controller_would_say() {
        let at = share::Rect::new(100.0, 100.0, 320.0, 200.0);
        let share::Event::Seen(frame) = event_of(&line("seen f1 100 100 320 200")).unwrap() else { panic!("not a picture") };
        assert_eq!((frame.id.as_str(), frame.at), ("f1", Some(at)), "the picture is named, and the window stood where it is said");
        assert_eq!(frame.png.as_slice(), MADE_UP.as_slice(), "the picture is the made-up one, nobody's screen");
        let share::Event::Seen(unplaced) = event_of(&line("seen f2")).unwrap() else { panic!("not a picture") };
        assert_eq!(unplaced.at, None, "a picture may be handed with no place to stand in");
        let place = share::Rect::new(160.0, 140.0, 80.0, 24.0);
        let pointed = event_of(&line("pointed f1 160 140 80 24 Add this")).unwrap();
        assert_eq!(pointed, share::Event::Pointed { frame: Some("f1".to_string()), highlight: share::Highlight { rect: place, label: "Add".to_string(), says: "this".to_string(), doing: false } });
        let share::Event::Pointed { highlight, .. } = event_of(&line("pointed f1 160 140 80 24 Add click doing")).unwrap() else { panic!("not a point") };
        assert!(highlight.doing, "a point that says doing is a step that is on its way");
        let worked = event_of(&line("worked Add click")).unwrap();
        assert_eq!(worked, share::Event::Worked(share::Done { label: "Add".to_string(), action: "click".to_string(), came: None }));
        let checked = event_of(&line("worked Add click unchanged")).unwrap();
        assert_eq!(checked, share::Event::Worked(share::Done { label: "Add".to_string(), action: "click".to_string(), came: Some(share::Came::Unchanged) }), "what the window came to may be said after the action");
        assert!(event_of(&line("worked Add click sideways")).unwrap_err().contains("sideways"), "a word that is none of the four is said back");
        for (text, inside) in [("seen", "the name of the picture"), ("pointed f1 1 2 3", "the height"), ("pointed f1 1 2 3 4 Add", "what is said"), ("worked Add", "the action")] {
            let said = event_of(&line(text)).unwrap_err();
            assert!(said.contains(inside), "{text:?} said {said:?}");
        }
    }

    #[test]
    fn a_line_that_is_no_event_says_what_is_wrong_with_it() {
        for (text, inside) in [
            ("", "an event"),
            ("sings", "no `sings`"),
            ("paused sulking", "no reason"),
            ("moved 1 2 3", "the height"),
            ("moved 1 2 3 many", "not a number"),
            ("ended somehow", "no way"),
            ("asks x send A B 1 2 3 4", "not the number"),
            ("asks 1 chat A B 1 2 3 4", "no kind"),
            ("listening maybe", "neither"),
        ] {
            let said = event_of(&line(text)).unwrap_err();
            assert!(said.contains(inside), "{text:?} said {said:?}");
        }
    }

    #[test]
    fn the_presses_of_the_strip_are_its_controls() {
        let table = [
            ("pause", share::Intent::Pause),
            ("resume", share::Intent::Resume),
            ("stop", share::Intent::Stop),
            ("escape", share::Intent::DoubleEscape),
            ("allow 3", share::Intent::Allow(3)),
            ("refuse 3", share::Intent::Refuse(3)),
            ("listen no", share::Intent::Listen(false)),
        ];
        for (text, wanted) in table {
            assert_eq!(intent_of(&line(text)).unwrap(), wanted, "{text}");
        }
        assert!(intent_of(&line("allow")).is_err() && intent_of(&line("share")).is_err());
    }

    #[test]
    fn the_controller_of_the_run_keeps_what_it_was_asked_and_answers_a_resume_and_nothing_of_a_stop() {
        crate::testkit::screen::attended_ui::reset();
        ASKED.lock().unwrap().clear();
        share::connect(Arc::new(Desk));
        assert!(share::connected());
        assert!(matches!(share::displays().as_slice(), [share::Scope::Display { id: 1, .. }]));
        assert!(log().is_empty(), "listing the sample screen never asks for a picture");
        share::send(share::Request::Pause);
        share::send(share::Request::Stop(share::EndWhy::Person));
        share::send(share::Request::Answer { ask: 2, allow: false });
        share::send(share::Request::Listen(true));
        assert_eq!(log(), "pause\nstop Person\nanswer 2 refuse\nlisten yes\n");
        share::disconnect();
        assert!(!share::connected());
        crate::testkit::screen::attended_ui::reset();
    }
}
