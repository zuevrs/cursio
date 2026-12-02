//! How tall the place over the field is (build125, `foot_stack_calm`; the owner's words of 2026-11-02: "the place by the field fills up fast with
//! offers, agents, plans and the rest"). Everything that can stand between the last row of the Thread and the card of the field is measured by the
//! boxes it is drawn in, on the busiest feet that a Thread can have, at three widths in a pane 600 points high: it was ONE row (40 points) from 700
//! points up, and two rows (80) under it. Since fix206 (the owner's way A of 2026-11-05) the working line and the chips are ONE line on the card's top edge, half
//! over it, so what stood over the card was half the line, `CHIP / 2` (13 points). Mended to the new fact (build326, his A948e of 2026-11-17): the line is ONE strip that
//! stands on the field's top edge, with none of it across the edge, so what stands over the card is the strip, `STRIP` (27 points since A1013c, it was 28), at every width and whatever it holds:
//! the bound is that, and the strip has no height of its own in the flow.
//!
//! The foot of a Thread that is at work and the foot of one that is at rest are not the same thing (the pills over the field of a Thread at rest
//! are not drawn while it works, and the plan, the roster and the queued lines are for its turn), so the busiest of each is drawn: each has what the
//! other has not.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::*;
use crate::acp::plan::{AgentStatus, Glance, Subagent};
use crate::chat_ui::branch_chip::{BranchChip, BranchTone};
use std::rc::Rc;

/// The names of everything that can be drawn over the card of the field, as a script knows each: the names of the strips and pills of today and of
/// the row that takes their place. A piece counts when its top is over the card's top (the strip, which stands on the edge, counts by its whole height).
const OVER_THE_CARD: [&str; 14] = [
    "chat-subagents-card",
    "chat-subagents-pill",
    "chat-family-card",
    "plan-strip",
    "chat-queued-strip",
    "chat-suggest-file-",
    "chat-suggest-error",
    "chat-above-commit",
    "chat-above-branch",
    "chat-above-localhost",
    "chat-git-bar",
    "chat-edge",
    "chat-foot-row",
    "chat-foot-chip-",
];

/// The widths at which the foot is looked at, and how tall everything over the card may be at each (the pane is 600 high). Mended to the new fact (fix206): it was
/// 80 points at 410 and 40 from 700; the line stood half over the card, so it was half of the line at every width. Mended again (build326, his A948e): the strip stands on
/// the card, so it is the strip's height (`MOST`) at every width.
pub(super) const WIDTHS: [(f32, f32); 3] = [(410.0, MOST), (700.0, MOST), (1100.0, MOST)];

/// How far over the card the strip of the working line and the chips reaches: its height, for it stands on the card's top edge and none of it is over the card, and half a
/// point for the rounding of a box. Mended to the new fact (build326, his A948e): it was half of the line, `CHIP / 2`, while the line lay across the edge.
const MOST: f32 = super::files_strip_docked::STRIP + 0.5;

/// The window `width` wide and `height` high, drawn until it settles, and the boxes of what is named in it.
pub(super) fn drawn_in(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    // A card that was the one row and is the stacked card now (a file is attached) goes there over a glide (`field_row`): the clock goes past it.
    super::field_glide::settle(window, cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// How far the card of the field is under the top of the highest piece that stands over it: what the foot takes of the pane, in points. The
/// room round the pieces counts only where a piece is (the card's own gap under the last piece is none of it).
pub(super) fn height_over_the_card(boxes: &Boxes) -> f32 {
    let card = boxes["chat-field"];
    let top = boxes
        .iter()
        .filter(|(name, _)| OVER_THE_CARD.iter().any(|piece| name.starts_with(piece)))
        .filter(|(_, at)| at.1 < card.1 && at.3 > 0.0)
        .map(|(_, at)| at.1)
        .fold(card.1, f32::min);
    card.1 - top
}

/// The window at this width with the card of a chip open over the row: drawn, the chip pressed as a hand presses it (unless its card is up already: a
/// second press would shut it), and drawn again. The plan, the helpers, the queued lines and the offered files are in a card that a chip opens
/// (build125), so a test that looks into one opens it first, and a chip that is not in the row is the fault it says.
pub(in crate::chat_ui) fn drawn_with_card(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, chip: &str, width: f32) -> Boxes {
    let boxes = drawn_at(window, cx, width);
    // Mended to the new fact (his A1116): the chip of a card that stands is not drawn while the card stands (the head of the card is its name: `Agents 1` and `1 agent started`), so the chip is looked for
    // where the card is shut, and pressed there; a card that is up already is looked at as it is.
    if view.read(cx).foot_open() != Some(chip) {
        assert!(boxes.contains_key(chip), "{chip} is in the row at {width}: {:?}", names_with(&boxes, "chat-foot"));
        click_named(window, cx, chip);
    }
    drawn_at(window, cx, width)
}

/// The same where the window is the size that the test gave it (no resize): the frames drawn with the card of the chip open, which is pressed if it is not up.
pub(in crate::chat_ui) fn frames_with_card(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, chip: &str) -> Boxes {
    let boxes = frames_of(window, cx);
    // Mended to the new fact (his A1116), as `drawn_with_card`: the chip of a card that is up is not in the row.
    if view.read(cx).foot_open() != Some(chip) {
        assert!(boxes.contains_key(chip), "{chip} is in the row: {:?}", names_with(&boxes, "chat-foot"));
        click_named(window, cx, chip);
    }
    frames_of(window, cx)
}

fn helper(id: &str, what: &str, status: AgentStatus) -> Subagent {
    Subagent {
        id: id.into(),
        index: 0,
        agent: "explore".into(),
        source: "bundled".into(),
        description: what.into(),
        status,
        task: "look".into(),
        assignment: String::new(),
        session_file: None,
        parent_call: None,
        detached: false,
        glance: Some(Glance { tool_count: 2, tokens: 900, millis: 600, tool: None, intent: None, ..Default::default() }),
        ..Subagent::default()
    }
}

/// A turn that is at work with a plan of seven steps of which three are done, six helpers of which two run, and two messages that wait: what may
/// stand over the card of a Thread at work, short of what asks something of the person.
pub(super) fn busiest_at_work() -> Vec<Event> {
    let step = |what: &str, status: StepStatus| Step { what: what.into(), status };
    vec![
        Event::User { text: "dock it".into(), queued: false, files: Vec::new() },
        Event::Plan {
            steps: vec![
                step("Look at the code", StepStatus::Done),
                step("Read the tests", StepStatus::Done),
                step("Write the plan", StepStatus::Done),
                step("Change the parser", StepStatus::Doing),
                step("Change the printer", StepStatus::Pending),
                step("Run the tests", StepStatus::Pending),
                step("Write the notes", StepStatus::Pending),
            ],
        },
        // The agent has gone on with a long answer since: the card of the plan is out of sight, which is when the plan is over the field.
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Subagents {
            items: vec![
                helper("a-1", "Read the parser", AgentStatus::Running),
                helper("a-2", "Write the tests", AgentStatus::Running),
                helper("a-3", "Read the printer", AgentStatus::Completed),
                helper("a-4", "Read the lexer", AgentStatus::Completed),
                helper("a-5", "Read the docs", AgentStatus::Completed),
                helper("a-6", "Read the config", AgentStatus::Failed),
            ],
        },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
        Event::User { text: "a message that waits".into(), queued: true, files: Vec::new() },
        Event::User { text: "and a second one".into(), queued: true, files: Vec::new() },
    ]
}

/// A turn that is over: two files changed, a server that the answer names, and a long answer after them, so that the card of the changes is
/// out of sight and the commit is over the field instead.
pub(super) fn busiest_at_rest() -> Vec<Event> {
    let edit = |id: &str, path: &str| {
        [
            Event::ToolBegan { id: id.into(), title: format!("Editing {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded {
                id: id.into(),
                title: format!("Edited {path}"),
                ok: true,
                details: vec![Detail::File(path.into()), Detail::Removed("old".into()), Detail::Added("new".into())],
                stopped: false,
            },
        ]
    };
    let mut said = vec![Event::User { text: "fix it".into(), queued: false, files: Vec::new() }];
    said.extend(edit("t1", "src/app.rs"));
    said.extend(edit("t2", "web/app.tsx"));
    said.extend([
        Event::Said { text: "Done. The page is up on http://localhost:3000/ now.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
        Event::User { text: "and now tell me about it".into(), queued: false, files: Vec::new() },
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]);
    said
}

/// Three files that the agent read, offered over the field, and one that the person attached to the message: what the window of the Thread is told,
/// as it is told it. The branch chip is the window's to say, so a source says it.
pub(super) fn offer_and_attach(cx: &mut TestAppContext, view: &Entity<ChatView>, branch: bool) {
    let offered: Vec<String> = ["offer_a.rs", "offer_b.rs", "offer_c.rs"].iter().map(|name| a_file(name).to_string_lossy().into_owned()).collect();
    let attached = a_file("attached.txt");
    view.update(cx, |view, cx| {
        view.set_suggested_files(offered, cx);
        view.attach(std::slice::from_ref(&attached), cx);
        if branch {
            view.set_branch_source(Rc::new(|_: &gpui_kit::App| Some(BranchChip { words: "#13 \u{b7} 2 checks running".into(), tone: Some(BranchTone::Waiting) })));
        }
    });
}

/// Draws the busiest foot of each kind at the three widths, and says how tall everything over the card is: `(state, width, height, most)`.
fn measured(cx: &mut TestAppContext) -> Vec<(&'static str, f32, f32, f32)> {
    // The words of the busiest foot name a server on port 3000 that nothing runs here: it stands for one that listens, so that its chip is in the foot that is measured (b2653).
    let _pretending = crate::chat_ui::port_watch::pretend_listening(3000);
    let mut measured = Vec::new();
    for (state, events) in [("at work", busiest_at_work()), ("at rest", busiest_at_rest())] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
        offer_and_attach(cx, &view, state == "at rest");
        cx.update_window(handle, |_, window, cx| {
            for (width, most) in WIDTHS {
                let boxes = drawn_in(window, cx, width, 600.0);
                let height = height_over_the_card(&boxes);
                let pieces: Vec<String> = boxes.iter().filter(|(name, at)| OVER_THE_CARD.iter().any(|piece| name.starts_with(piece)) && at.1 < boxes["chat-field"].1).map(|(name, at)| format!("{name} y={:.0} h={:.0}", at.1, at.3)).collect();
                println!("foot {state} at {width}: {height:.0} points over the card (at most {most}); pieces: {}", pieces.join(", "));
                measured.push((state, width, height, most));
            }
        })
        .unwrap();
    }
    measured
}

#[gpui_kit::test]
fn foot_height_is_bounded(cx: &mut TestAppContext) {
    let measured = measured(cx);
    let too_tall: Vec<String> = measured.iter().filter(|(_, _, height, most)| height > most).map(|(state, width, height, most)| format!("{state} at {width}: {height:.0} > {most}")).collect();
    assert!(too_tall.is_empty(), "the foot reaches further over the card than the one strip that it is is high: {too_tall:?}");
}

/// A small generator for the table of states: the same seed gives the same state on every run and on every machine (three shifts, no multiplication, no
/// clock, nothing read from the machine).
struct Seed(u32);

impl Seed {
    fn below(&mut self, count: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % count
    }

    fn yes(&mut self) -> bool {
        self.below(2) == 1
    }
}

/// What one state of the table holds: each field is a count or a switch of something that can stand over the card.
#[derive(Debug)]
struct State {
    at_work: bool,
    /// 0: no plan, 1: a goal alone, 2: a plan of seven steps of which `done` are done.
    plan: u32,
    done: usize,
    running: usize,
    ended: usize,
    queued: usize,
    offered: usize,
    attached: bool,
    failed: bool,
    changes: bool,
    server: bool,
    branch: bool,
    width: f32,
}

/// Fifteen states of a Thread that look as if they were drawn by chance: the seed of each is its number, so the table is the same on every run. Widths run from
/// the narrowest pane that Cursio draws a Thread in to a wide one, so both bounds (two rows under 700 points, one from there) are read.
fn the_states() -> Vec<State> {
    const WIDTHS_OF_THE_TABLE: [f32; 7] = [300.0, 360.0, 410.0, 520.0, 700.0, 860.0, 1100.0];
    (1u32..=15)
        .map(|number| {
            let mut seed = Seed(number.wrapping_mul(0x9E37_79B9) | 1);
            // The first draws of a xorshift are alike for seeds that are near each other: let them go.
            for _ in 0..4 {
                seed.below(2);
            }
            let at_work = seed.yes();
            State {
                at_work,
                plan: if at_work { seed.below(3) } else { 0 },
                done: seed.below(7) as usize,
                running: if at_work { seed.below(5) as usize } else { 0 },
                ended: if at_work { seed.below(4) as usize } else { 0 },
                queued: if at_work { seed.below(4) as usize } else { 0 },
                offered: seed.below(4) as usize,
                attached: seed.yes(),
                failed: seed.yes(),
                changes: !at_work && seed.yes(),
                server: !at_work && seed.yes(),
                branch: !at_work && seed.yes(),
                width: WIDTHS_OF_THE_TABLE[seed.below(WIDTHS_OF_THE_TABLE.len() as u32) as usize],
            }
        })
        .collect()
}

/// What the window is told for a state: the same pieces as the busiest feet, in the counts that the state says.
fn told_for(state: &State) -> Vec<Event> {
    let step = |what: &str, status: StepStatus| Step { what: what.into(), status };
    let mut told = vec![Event::User { text: "do it".into(), queued: false, files: Vec::new() }];
    if state.failed {
        told.extend([
            Event::ToolBegan { id: "t-exec".into(), title: "cargo test --locked".into(), kind: "execute".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: "t-exec".into(), title: "cargo test --locked".into(), ok: false, details: vec![Detail::Exit(101)], stopped: false },
        ]);
    }
    if state.changes {
        for (id, path) in [("t1", "src/app.rs"), ("t2", "web/app.tsx")] {
            told.extend([
                Event::ToolBegan { id: id.into(), title: format!("Editing {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
                Event::ToolEnded {
                    id: id.into(),
                    title: format!("Edited {path}"),
                    ok: true,
                    details: vec![Detail::File(path.into()), Detail::Removed("old".into()), Detail::Added("new".into())],
                    stopped: false,
                },
            ]);
        }
    }
    match state.plan {
        1 => told.push(super::follow_idle::the_goal()),
        2 => told.push(Event::Plan {
            steps: (0..7)
                .map(|at| {
                    let status = if at < state.done.min(6) {
                        StepStatus::Done
                    } else if at == state.done.min(6) {
                        StepStatus::Doing
                    } else {
                        StepStatus::Pending
                    };
                    step(&format!("Step number {at}"), status)
                })
                .collect(),
        }),
        _ => {}
    }
    if state.server {
        told.push(Event::Said { text: "The page is up on http://localhost:3000/ now.".into(), fresh: true });
    }
    // A long answer, so that the card of the changes and of the plan are out of sight and what stands over the field is the row.
    told.push(Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true });
    if state.running + state.ended > 0 {
        let items = (0..state.running)
            .map(|at| helper(&format!("r-{at}"), "Read a part", AgentStatus::Running))
            .chain((0..state.ended).map(|at| helper(&format!("e-{at}"), "Read another part", AgentStatus::Completed)))
            .collect();
        told.push(Event::Subagents { items });
    }
    if state.at_work {
        told.push(Event::Working { doing: Some("Editing".into()), secs: 2 });
        told.extend((0..state.queued).map(|at| Event::User { text: format!("message {at} that waits"), queued: true, files: Vec::new() }));
    } else {
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
    }
    told
}

#[gpui_kit::test]
fn foot_height_never_exceeds_one_row(cx: &mut TestAppContext) {
    // The pieces of today that are now the bodies of a card: with no chip pressed none of them is drawn over the card.
    const BODIES: [&str; 6] = ["plan-strip", "chat-queued-strip", "chat-subagents-card", "chat-family-card", "chat-suggest-file-", "chat-suggest-error"];
    // The server that the words of some states name stands for one that listens, so that its chip is among the pieces that are measured (b2653).
    let _pretending = crate::chat_ui::port_watch::pretend_listening(3000);
    let mut too_tall = Vec::new();
    let mut strips = Vec::new();
    let mut rows = 0;
    for (number, state) in the_states().iter().enumerate() {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, told_for(state));
        let offered: Vec<String> = ["offer_a.rs", "offer_b.rs", "offer_c.rs"][..state.offered].iter().map(|name| a_file(name).to_string_lossy().into_owned()).collect();
        view.update(cx, |view, cx| {
            view.set_suggested_files(offered, cx);
            if state.attached {
                view.attach(std::slice::from_ref(&a_file("attached.txt")), cx);
            }
            if state.branch {
                view.set_branch_source(Rc::new(|_: &gpui_kit::App| Some(BranchChip { words: "#13 \u{b7} 2 checks running".into(), tone: Some(BranchTone::Waiting) })));
            }
        });
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_in(window, cx, state.width, 600.0);
            let height = height_over_the_card(&boxes);
            // Mended to the new fact (fix206): it was 40 points from 700 and 80 under it; the line was half over the card at every width. Mended again (build326, his
            // A948e): the strip is `STRIP` over the card at every width.
            let most = MOST;
            if height > most {
                too_tall.push(format!("state {}: {height:.0} > {most} {state:?}", number + 1));
            }
            let card = boxes["chat-field"];
            for body in BODIES {
                if boxes.iter().any(|(name, at)| name.starts_with(body) && at.1 < card.1) {
                    strips.push(format!("state {}: {body} is drawn over the card with no chip pressed", number + 1));
                }
            }
            rows += usize::from(boxes.contains_key("chat-foot-row"));
        })
        .unwrap();
    }
    assert!(too_tall.is_empty(), "the foot reaches further over the card than the one strip that it is is high: {too_tall:#?}");
    assert!(strips.is_empty(), "a strip of today is drawn over the card: {strips:#?}");
    assert!(rows >= 5, "the table has feet that are a row, or it proves nothing: {rows} of 15");
}

/// A Manager whose helpers are all over (one done, one failed) keeps the chip `Agents`, with no count and no dot: the card that it opens is where the
/// Open of each helper and the sum of what they cost are (`family_cost.rs`), and a card that cannot be reached when nothing runs would hide them at the
/// time that a person looks for them most, which is when the helpers are done.
#[gpui_kit::test]
fn a_family_whose_helpers_are_all_over_keeps_the_chip_of_the_agents_and_its_card_with_open_for_each(cx: &mut TestAppContext) {
    use crate::family::{Bar, Kin};
    use crate::rail::Look;
    let kin = |pane: u32, name: &str, look: Look, said: &str| Kin { pane, name: name.into(), look, said: Some(said.into()), offers: None, how: None, mark: None, held: None };
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let bar = Bar::new(vec![kin(4, "builder", Look::Done, "Settings page written"), kin(5, "fixer", Look::Error, "Build failed: missing semicolon")], None);
        view.update(cx, |view, cx| {
            view.set_family_source(Rc::new(move |_| bar.clone()));
            cx.notify();
        });
        let shut = drawn_at(window, cx, 860.0);
        assert!(shut.contains_key("chat-foot-chip-agents"), "none is at work, yet the chip of the agents is in the row: {:?}", names_with(&shut, "chat-foot"));
        assert!(!names_with(&shut, "chat-family-").iter().any(|name| name.starts_with("chat-family-open")), "the card is shut: no Open is drawn until the chip is pressed");
        let open = drawn_with_card(window, cx, &view, "chat-foot-chip-agents", 860.0);
        for pane in [4u32, 5] {
            assert!(open.contains_key(&format!("chat-family-open-{pane}")), "the card has Open for the helper {pane}: {:?}", names_with(&open, "chat-family-"));
        }
    })
    .unwrap();
}

/// Where the row is too short for its chips, the last of them stand behind one chip that says how many (`+2`), whose card lists them as the chips they are:
/// a press on one of them is what it is in the row, its own card opens in the place of the card of `+2` (one card at a time), and Escape shuts it.
#[gpui_kit::test]
fn the_chips_that_do_not_fit_stand_behind_a_chip_that_says_how_many_and_its_card_lists_them_and_opens_each(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    // The pill keeps its share of the line while the agent waits for its provider (A933a); without it the three chips fit at 360.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, super::pill_goes::with_the_pill(super::edit_and_revert::at_work_with_everything_over_the_card()));
    cx.update_window(handle, |_, window, cx| {
        let narrow = drawn_at(window, cx, 360.0);
        assert!(
            narrow.contains_key("chat-foot-chip-plan") && narrow.contains_key("chat-foot-chip-more"),
            "the plan stays in the row and what does not fit is `+N`: {:?}",
            names_with(&narrow, "chat-foot")
        );
        for folded in ["chat-foot-chip-agents", "chat-foot-chip-queue"] {
            assert!(!narrow.contains_key(folded), "{folded} is behind `+N` at 360 points and not in the row: {:?}", names_with(&narrow, "chat-foot"));
        }
        let (row, more) = (narrow["chat-foot-row"], narrow["chat-foot-chip-more"]);
        assert!(more.0 >= row.0 - 0.5 && more.0 + more.2 <= row.0 + row.2 + 0.5, "`+N` is inside the row: {more:?} in {row:?}");
        assert!(height_over_the_card(&narrow) <= MOST, "the strip is as high over the card at 360 points as at any width: {} over the card", height_over_the_card(&narrow));
        // A press on `+N` opens its card, and the chips that were folded are in it as the chips they are.
        let listed = drawn_with_card(window, cx, &view, "chat-foot-chip-more", 360.0);
        assert_eq!(view.read(cx).foot_open(), Some("chat-foot-chip-more"), "the card of `+N` is open");
        let (card, row) = (listed["chat-foot-card"], listed["chat-foot-row"]);
        assert!(card.1 + card.3 <= row.1 + 0.5, "the card is over the row: {card:?} over {row:?}");
        for folded in ["chat-foot-chip-agents", "chat-foot-chip-queue"] {
            let chip = *listed.get(folded).unwrap_or_else(|| panic!("{folded} is a chip in the card of `+N`: {:?}", names_with(&listed, "chat-foot")));
            assert!(chip.0 >= card.0 - 0.5 && chip.0 + chip.2 <= card.0 + card.2 + 0.5 && chip.1 >= card.1 - 0.5 && chip.1 + chip.3 <= card.1 + card.3 + 0.5, "{folded} stands in the card: {chip:?} in {card:?}");
        }
        // A press on the chip of the agents in it: its own card takes the place of the card of `+N`, and nothing else is open.
        click_named(window, cx, "chat-foot-chip-agents");
        let agents = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), Some("chat-foot-chip-agents"), "the chip of the agents opens its card from the card of `+N`");
        assert!(agents.contains_key("chat-subagents-card") && !agents.contains_key("chat-queued-strip"), "the card of the agents is the one open: {:?}", names_with(&agents, "chat-"));
        // Escape shuts it, and the row is as it was. The keyboard is in the field, as it is when a person has been writing there.
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        window.press("escape", cx);
        let shut = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), None, "Escape shuts the card");
        assert!(!shut.contains_key("chat-foot-card") && shut.contains_key("chat-foot-chip-more"), "no card is drawn and `+N` is in the row: {:?}", names_with(&shut, "chat-foot"));
    })
    .unwrap();
}

/// What is not drawn is not named. A script draws frame after frame and never clears what it knows (a test does, between its frames), so a card that was
/// shut, and the chips that stood in the card of `+N`, must be taken out of what is known where they are not drawn: `ctl chat-foot-chip-agents` would press
/// an empty place where the card was.
#[gpui_kit::test]
fn a_card_that_is_shut_and_the_chips_that_stood_in_it_are_no_longer_named(cx: &mut TestAppContext) {
    // The pill keeps its share of the line while the agent waits for its provider (A933a); without it the three chips fit at 360.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, super::pill_goes::with_the_pill(super::edit_and_revert::at_work_with_everything_over_the_card()));
    cx.update_window(handle, |_, window, cx| {
        let listed = drawn_with_card(window, cx, &view, "chat-foot-chip-more", 360.0);
        for name in ["chat-foot-card", "chat-foot-chip-agents", "chat-foot-chip-queue"] {
            assert!(listed.contains_key(name), "{name} is drawn while the card of `+N` is open: {:?}", names_with(&listed, "chat-foot"));
        }
        // A second press on `+N` shuts the card. The frames that follow are drawn as a script draws them: nothing is cleared between them.
        click_named(window, cx, "chat-foot-chip-more");
        for _ in 0..3 {
            window.render_frame(cx);
        }
        assert_eq!(view.read(cx).foot_open(), None, "a second press on `+N` shuts its card");
        for gone in ["chat-foot-card", "chat-foot-chip-agents", "chat-foot-chip-queue"] {
            assert!(crate::probe::drawn_of(gone).is_none(), "{gone} is not drawn now, and a script must not find it where it was");
        }
        assert!(crate::probe::drawn_of("chat-foot-chip-more").is_some(), "`+N` is in the row");
    })
    .unwrap();
}
