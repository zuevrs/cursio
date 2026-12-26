//! Everything that needs the person is DRAWN (fix177, `foot_after_chips`, t3). The row of chips over the field folds what is quiet behind a chip, and
//! his rule is that what needs the person is never folded where he has to find it: the dot on a chip is a signal, not the thing. This is the one table of
//! what needs him, how a test makes each, and where it must be drawn, with the proof that it is drawn (a box in the frame, not a chip that holds it) at the
//! three widths of a narrow pane. A kind that is only a chip (a quiet fact that needs no answer) says so in the table, and the report says why.
//!
//! Where a thing is drawn:
//! - `AskDock`: the Thread's own question, permission or plan to approve, a card over the field (`ask_dock`, `chat-ask-ID`); the row is not drawn then.
//! - `RowCard`: a helper's ask, in the card of the chip `Agents`, which is open by itself since t1 (`foot_ask_opens.rs`).
//! - `Body`: a Thread that did not open, the card that is the one thing in the room (`chat-state-failed`).
//! - `Band`: an agent that stopped, the band that takes the field's place (`chat-ended`).
//! - `Chip`: a fact with nothing to answer, which the dot of a chip tells (a refused helper, a message that waits for the agent): drawn as a chip.

use super::foot_ask_opens::{asking, listen, size_to};
use super::*;
use crate::family::Bar;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Where {
    AskDock,
    RowCard,
    Body,
    Band,
    Chip,
}

/// One kind of thing that needs the person.
struct Need {
    kind: &'static str,
    /// What a test does to make it, in words (the code is `told_by` below).
    made: &'static str,
    wanted: Where,
    /// Each of these is a box in the frame, at every width.
    drawn: &'static [&'static str],
}

/// The table. A new kind of thing that asks the person something is a row here, with its own proof that it is drawn.
const NEEDS: &[Need] = &[
    Need { kind: "the Thread's question", made: "an ask of kind Question with two choices", wanted: Where::AskDock, drawn: &["chat-ask-1"] },
    Need { kind: "a permission", made: "an ask of kind Permission, Allow and Reject", wanted: Where::AskDock, drawn: &["chat-ask-2"] },
    Need { kind: "a plan to approve", made: "an ask of kind Plan", wanted: Where::AskDock, drawn: &["chat-ask-3"] },
    // Mended to the new fact (his A1116): the chip `Agents` is not drawn while its card is up (the head of the card, `chat-family-pill`, is its name), so it is the head that is drawn with the card.
    Need {
        kind: "a helper's ask with buttons",
        made: "a pane of the family looks Waiting and has offers",
        wanted: Where::RowCard,
        drawn: &["chat-family-pill", "chat-foot-card", "chat-family-choose-4-0", "chat-family-choose-4-2"],
    },
    Need {
        kind: "a helper's ask in words",
        made: "a pane of the family looks Waiting and has no offers",
        wanted: Where::RowCard,
        drawn: &["chat-family-pill", "chat-foot-card", "chat-family-field-5", "chat-family-answer-5"],
    },
    Need {
        kind: "a Thread that did not open",
        made: "Hello not ready with a session, an error note, Over",
        wanted: Where::Body,
        drawn: &["chat-state-failed", "chat-state-card", "chat-state-retry", "chat-state-terminal"],
    },
    Need {
        kind: "an agent that stopped",
        made: "a note `the agent ended (exit code 3)`, Over",
        wanted: Where::Band,
        drawn: &["chat-ended", "chat-ended-line", "chat-ended-resume", "chat-ended-terminal"],
    },
    Need { kind: "a refused helper", made: "the family tells one refused and no pane", wanted: Where::Chip, drawn: &["chat-foot-row", "chat-foot-chip-agents"] },
    Need { kind: "a message that waits", made: "words said before the agent is up are held", wanted: Where::Chip, drawn: &["chat-foot-row", "chat-foot-chip-queue"] },
];

fn ask(id: u64, what: AskKind, title: &str, offers: &[&str], ways: &[&str]) -> Event {
    Event::Ask {
        id,
        what,
        title: title.into(),
        details: vec![],
        offers: offers.iter().map(|offer| offer.to_string()).collect(),
        shape: chat::Shape { ways: ways.iter().map(|way| way.to_string()).collect(), ..chat::Shape::default() },
    }
}

fn work() -> Vec<Event> {
    vec![Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }]
}

/// What the Thread is told, for the kinds that are made of what the agent says; the others are made by `family` and `held` below.
fn told_by(kind: &str) -> Vec<Event> {
    let mut said = work();
    match kind {
        "the Thread's question" => said.push(ask(1, AskKind::Question, "Which parser?", &["Hand-written", "nom"], &[])),
        "a permission" => said.push(ask(2, AskKind::Permission, "cargo test", &["Allow", "Reject"], &["allow_once", "reject_once"])),
        "a plan to approve" => said.push(ask(3, AskKind::Plan, "Tidy the parser", &["Accept"], &[])),
        "a Thread that did not open" => {
            said = vec![
                Event::Reset,
                Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some("sess-9".into()) },
                Event::Note { text: "no session: Internal error (the session is gone)".into(), bad: true },
                Event::Over,
            ]
        }
        "an agent that stopped" => {
            said = vec![claude_settings("default")];
            said.extend(one_turn());
            said.extend([Event::Note { text: "the agent ended (exit code 3)".into(), bad: true }, Event::Over]);
        }
        "a message that waits" => said = vec![Event::Reset, Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: false, session: None }],
        _ => {}
    }
    said
}

/// The panes that the window is told of, for the kinds that are made of the family.
fn family(kind: &str) -> Option<Bar> {
    match kind {
        "a helper's ask with buttons" => Some(Bar::new(vec![asking(4, "reviewer", "Run cargo test?", &["Allow once", "Always allow", "Reject"])], None)),
        "a helper's ask in words" => Some(Bar::new(vec![asking(5, "writer", "Which name?", &[])], None)),
        "a refused helper" => Some(Bar::new(Vec::new(), Some("refused: 6 agents already; Settings, Agents".into()))),
        _ => None,
    }
}

#[gpui_kit::test]
fn what_needs_the_person_is_drawn_and_not_folded_behind_a_chip_at_300_410_and_720(cx: &mut TestAppContext) {
    // Every row is looked at before the test says anything, so that one run says which of them stand where they must and which do not.
    let mut problems: Vec<String> = Vec::new();
    for need in NEEDS {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, told_by(need.kind));
        cx.update_window(handle, |_, window, cx| {
            let told = listen(&view, cx);
            if need.kind == "a message that waits" {
                view.update(cx, |view, cx| view.hold("do the rest after".into(), Vec::new(), cx));
            }
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            for width in [300.0, 410.0, 720.0] {
                size_to(window, cx, width);
                if let Some(bar) = family(need.kind) {
                    *told.borrow_mut() = bar;
                }
                for _ in 0..3 {
                    view.update(cx, |_, cx| cx.notify());
                    window.render_frame(cx);
                }
                // The last frame alone: a box that an earlier width drew and this one does not is not a box that is drawn.
                crate::probe::forget();
                view.update(cx, |_, cx| cx.notify());
                window.render_frame(cx);
                let boxes = boxes_drawn();
                let missing: Vec<&str> = need.drawn.iter().copied().filter(|name| !boxes.contains_key(*name)).collect();
                let mut said = Vec::new();
                if !missing.is_empty() {
                    said.push(format!("{missing:?} are not drawn, and these are: {:?}", names_with(&boxes, "chat-")));
                }
                match need.wanted {
                    Where::AskDock if boxes.contains_key("chat-foot-row") => said.push("the row is drawn while the Thread's own ask is up".to_string()),
                    Where::RowCard => {
                        // Over the row where there is one, and over the field where the chip of the card was the row's only one and the row is not drawn.
                        if let (Some(card), Some(under)) = (boxes.get("chat-foot-card"), boxes.get("chat-foot-row").or_else(|| boxes.get("chat-field")))
                            && card.1 + card.3 > under.1 + 0.5
                        {
                            said.push(format!("the card does not stand over the row or the field: {card:?} over {under:?}"));
                        }
                    }
                    _ => {}
                }
                println!("{width} wide, {} ({:?}): {}", need.kind, need.wanted, if said.is_empty() { "drawn".to_string() } else { said.join("; ") });
                problems.extend(said.into_iter().map(|what| format!("{} at {width}: {what}", need.kind)));
            }
        })
        .unwrap();
    }
    assert!(problems.is_empty(), "something that needs the person is not where he sees it: {problems:#?}");
}

#[test]
fn the_table_has_no_kind_twice_and_says_where_each_is() {
    let mut kinds: Vec<_> = NEEDS.iter().map(|need| need.kind).collect();
    kinds.sort_unstable();
    kinds.dedup();
    assert_eq!(kinds.len(), NEEDS.len(), "a kind is a row once");
    for need in NEEDS {
        assert!(!need.drawn.is_empty() && !need.made.is_empty(), "{}: a row names what is drawn and how it is made", need.kind);
    }
    for place in [Where::AskDock, Where::RowCard, Where::Body, Where::Band, Where::Chip] {
        assert!(NEEDS.iter().any(|need| need.wanted == place), "{place:?} is a place that something is drawn in");
    }
}
