//! A Thread that is read far back in its conversation keeps where the reader is and the words he selected while a picture comes late in one of its answers and the agent asks a question in it, and
//! the Thread beside it, where a Russian word is being made up by an input method and the method then cancels it, keeps the keyboard, the letters and its field; and the way back to the latest, pressed
//! in the Thread that is read, takes nothing from the Thread beside. One window of GPUI's test platform with two Threads side by side, with the keys of the system that runs the test. Nothing runs in
//! the panes (a Thread is a pane that was told what an agent says); the picture is a file that is written into a scratch folder after the answer that names it was drawn, and nobody tells the list that
//! the row changed; the hand is the events of the wheel, the keys and the input method are the events of the window's own input path, and the clock is stepped by hand. No real keyboard layout, input
//! method, agent or picture of a person's is used: what a real input method does with its letters when the keyboard leaves its field is for a device, and is not said here.
//! The words written in the field of the Thread that is read are kept the same way, through the late picture, a question that nobody asked and a helper's question that opens the tray of its agents by itself,
//! and through a press on the row of that helper, which goes to the helper's own question, and the way back.
use crate::chat::{AskKind, Event, How, Item};
use crate::chat_ui::reading_place::ListFacts;
use crate::testkit::{chords, steps};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::run;
use crate::workspace::popover_kit::{click_at, spots, window};
use crate::workspace::*;
use gpui_kit::base::TextSelection;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, EntityInputHandler as _, Keystroke, Modifiers, TestAppContext};
use std::path::PathBuf;
use std::time::Duration;

/// The Thread that is read, and the Thread that is written in, side by side.
const READ: PaneId = 31;
const WRITE: PaneId = 32;
/// The turns that are over before the one that is at work, and the one of them whose answer has a picture that is not on its disk yet.
const TURNS: usize = 24;
const PICTURE_TURN: usize = 6;
/// How far a row may be from where it was and still be where it was: the list works in fractions of a point.
const SAME: f32 = 0.5;
/// A frame of a screen of 60 Hz.
const FRAME: Duration = Duration::from_micros(16_700);

/// Where the reader stands when the picture comes.
#[derive(Clone, Copy, Debug)]
enum Stand {
    /// Some turns under the answer with the picture, with the card of a message that sticks over the top of the list: the row is far over the list and has not been measured since it was told.
    Above,
    /// The message of the turn before the picture's is at the top of the list, and the answer with the picture is a little way under its answer, in sight.
    InView,
}

/// A key that types text, as the system hands it to the app: the key it is on, and the text that the layout makes of it.
#[derive(Clone, Copy)]
struct Letter {
    key: &'static str,
    typed: &'static str,
}

const FIX: [Letter; 4] = [
    Letter { key: "f", typed: "f" },
    Letter { key: "i", typed: "i" },
    Letter { key: "x", typed: "x" },
    Letter { key: "space", typed: " " },
];
/// "привет": the keys that Windows names for the letters of the Russian layout are the Latin ones they are on (the text is what the layout makes of them).
const PRIVET: [Letter; 6] = [
    Letter { key: "g", typed: "п" },
    Letter { key: "h", typed: "р" },
    Letter { key: "b", typed: "и" },
    Letter { key: "d", typed: "в" },
    Letter { key: "t", typed: "е" },
    Letter { key: "n", typed: "т" },
];
const AFTER: Letter = Letter { key: "j", typed: "о" };

fn picture_path() -> PathBuf {
    crate::testkit::scratch::dir("reading-beside-composition").join("late.png")
}

fn words(count: usize) -> String {
    "word ".repeat(count)
}

/// The conversation of the Thread that is read: many turns that are over (the answer of one has a picture that is not on its disk), and a turn that is at work.
fn history() -> Vec<Event> {
    let mut told = vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: "/w/read".into(), ready: true, session: Some("reading-beside-composition".into()) },
        Event::Takes { image: true },
    ];
    for turn in 0..TURNS {
        told.push(Event::User { text: format!("Question {turn}"), queued: false, files: Vec::new() });
        told.push(Event::Started);
        let said = if turn == PICTURE_TURN {
            format!("Here is the screen:\n\n![the screen]({})\n\nAnd this is what I found in it. {}", crate::testkit::file_address(&picture_path()), words(40))
        } else {
            format!("Answer {turn}: {}", words(30))
        };
        told.push(Event::Said { text: said, fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 7 });
    }
    told.push(Event::User { text: "Please look at the screen again".into(), queued: false, files: Vec::new() });
    told.push(Event::Started);
    told.push(Event::Working { doing: None, secs: 1 });
    told.push(Event::Said { text: format!("Looking at it now. {}", words(40)), fresh: true });
    told
}

/// The Thread beside: a question and its answer, so that it has rows and a field.
fn a_short_thread() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: "/w/write".into(), ready: true, session: Some("writing-beside-reading".into()) },
        Event::Takes { image: true },
        Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

fn a_question() -> Event {
    Event::Ask { id: 7, what: AskKind::Question, title: "Which parser?".into(), details: vec![], offers: vec!["Hand-written".into(), "nom".into()], shape: crate::chat::Shape::default() }
}

/// The picture of the answer is on its disk now.
fn the_picture_lands() {
    let pixels: Vec<u8> = (0..480 * 300u32).flat_map(|at| [(at % 480 * 255 / 480) as u8, (at / 480 * 255 / 300) as u8, 90, 255]).collect();
    std::fs::write(picture_path(), crate::term_images::encode_uncompressed_png(480, 300, 6, &pixels).expect("a picture")).expect("the picture is written");
}

fn pc() -> bool {
    crate::os_words::windows_keys()
}

/// The chord that moves the keyboard to the pane at the right, as the system of the test has it.
fn pane_right() -> &'static str {
    if pc() { "alt-right" } else { "alt-cmd-right" }
}

/// A window of 1400 by 700 with two Threads side by side, drawn, the keyboard in the one that is read. The clock of the window is stepped by hand.
struct Scene {
    _clock: crate::widgets::TestStepClockGuard,
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
}

impl Scene {
    fn open(cx: &mut TestAppContext) -> Scene {
        let _ = std::fs::remove_file(picture_path());
        let clock = crate::widgets::step_clock_in_test();
        let (guard, handle, workspace) = window(cx, |window, cx| {
            crate::app::bind_keys(cx);
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[READ, WRITE], "reading", window, cx);
            ws.focus_current(window, cx);
            ws
        });
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(700.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            // The window is the one in front, as the person's is, so that a field is told when the keyboard leaves it.
            window.activate_window();
        })
        .expect("the window is open");
        let scene = Scene { _clock: clock, _guard: guard, handle, workspace };
        scene.hear(cx, READ, history());
        scene.hear(cx, WRITE, a_short_thread());
        cx.run_until_parked();
        scene.rest(cx, 600);
        scene.give(cx, READ);
        scene
    }

    /// What the agent of the pane says.
    fn hear(&self, cx: &mut TestAppContext, pane: PaneId, told: Vec<Event>) {
        let terminal = cx.update(|cx| self.workspace.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&told, cx)));
    }

    /// The clocks go on by `by` and the window draws a frame.
    fn tick(&self, cx: &mut TestAppContext, by: Duration) {
        crate::widgets::advance_clock(by);
        cx.executor().advance_clock(by);
        cx.run_until_parked();
        cx.update_window(self.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }

    fn frames(&self, cx: &mut TestAppContext, count: usize) {
        for _ in 0..count {
            self.tick(cx, FRAME);
        }
    }

    /// `ms` of the clock in frames of 50 ms, the last one drawn: what eases in has come, and what waits for a moment has had it.
    fn rest(&self, cx: &mut TestAppContext, ms: u64) {
        self.tick(cx, Duration::ZERO);
        for _ in 0..ms.div_ceil(50) {
            self.tick(cx, Duration::from_millis(50));
        }
    }

    /// The keyboard goes to `pane` as a key of the rail or a click on a disc sends it.
    fn give(&self, cx: &mut TestAppContext, pane: PaneId) {
        run(cx, self.handle, &self.workspace, |ws, window, cx| ws.focus_pane(pane, window, cx));
    }

    fn facts(&self, cx: &mut TestAppContext, pane: PaneId) -> ListFacts {
        cx.update(|cx| self.workspace.read(cx).panes[&pane].chat.as_ref().expect("the pane is a Thread").read(cx).list_facts(cx))
    }

    fn draft(&self, cx: &mut TestAppContext, pane: PaneId) -> String {
        cx.update(|cx| self.workspace.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
    }

    /// Whether the field of the Thread holds letters that an input method has marked and not ended.
    fn composing(&self, cx: &mut TestAppContext, pane: PaneId) -> bool {
        cx.update_window(self.handle, |_, window, cx| {
            let composer = self.workspace.read(cx).panes[&pane].chat.as_ref().expect("the pane is a Thread").read(cx).composer.clone();
            composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some()
        })
        .expect("the window is open")
    }

    /// The input method marks `text` in the field of the Thread `pane` as the letters it is making up; no text is a composition that it cancels (what Escape is to the method).
    fn compose(&self, cx: &mut TestAppContext, pane: PaneId, text: &str) {
        cx.update_window(self.handle, |_, window, cx| {
            let composer = self.workspace.read(cx).panes[&pane].chat.as_ref().expect("the pane is a Thread").read(cx).composer.clone();
            let end = text.encode_utf16().count();
            composer.update(cx, |input, cx| input.replace_and_mark_text_in_range(None, text, Some(end..end), window, cx));
        })
        .expect("the window is open");
        cx.run_until_parked();
        self.frames(cx, 2);
    }

    /// The person writes `text` in the field of the Thread `pane`: it is the draft of that Thread, and nothing is sent.
    fn write(&self, cx: &mut TestAppContext, pane: PaneId, text: &'static str) {
        cx.update_window(self.handle, |_, window, cx| {
            let composer = self.workspace.read(cx).panes[&pane].chat.as_ref().expect("the pane is a Thread").read(cx).composer.clone();
            composer.update(cx, |input, cx| input.set_value(text, window, cx));
        })
        .expect("the window is open");
        cx.run_until_parked();
        self.frames(cx, 2);
    }

    fn key(&self, cx: &mut TestAppContext, letter: Letter) {
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_keystroke(Keystroke { modifiers: Modifiers::none(), key: letter.key.to_string(), key_char: Some(letter.typed.to_string()) }, cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }

    /// The panes that have the keyboard in what they take it with (a Thread's field, a Terminal's screen, and the screen that a Thread has under it, which never should), and the pane that the tab says has it.
    fn keyboard(&self, cx: &mut TestAppContext) -> (Vec<PaneId>, PaneId) {
        self.frames(cx, 2);
        cx.update_window(self.handle, |_, window, cx| {
            let ws = self.workspace.read(cx);
            let mut held: Vec<PaneId> =
                ws.panes.iter().filter(|(_, pane)| pane.holds_keyboard(window, cx) || pane.view.read(cx).focus.is_focused(window)).map(|(id, _)| *id).collect();
            held.sort_unstable();
            (held, ws.tabs[ws.active].focused)
        })
        .expect("the window is open")
    }

    fn selected(&self, cx: &mut TestAppContext) -> bool {
        cx.update_window(self.handle, |_, window, cx| TextSelection::has_selection(window, cx)).expect("the window is open")
    }

    /// The hand turns the wheel over the list of the Thread by `by` points: positive takes the reader UP in the Thread.
    fn wheel(&self, cx: &mut TestAppContext, pane: PaneId, by: f32) {
        let at = self.facts(cx, pane);
        let (left, right) = at.sides.expect("the list is drawn");
        let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(gpui_kit::px((left + right) / 2.0), gpui_kit::px(at.top + at.height / 2.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(by))),
            modifiers: Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        cx.update_window(self.handle, |_, window, cx| window.dispatch_event(event, cx)).expect("the window is open");
    }

    /// The items of the Thread that are answers, in their order: one for each turn.
    fn answers(&self, cx: &mut TestAppContext, pane: PaneId) -> Vec<(usize, bool)> {
        cx.update(|cx| {
            let log = self.workspace.read(cx).panes[&pane].terminal.read(cx).chat().expect("a conversation");
            log.items.iter().enumerate().filter_map(|(at, item)| match item {
                Item::Said(text) => Some((at, text.contains("![the screen]"))),
                _ => None,
            }).collect()
        })
    }

    /// The reader puts the list of the Thread at the item, a little way into it.
    fn stand(&self, cx: &mut TestAppContext, pane: PaneId, item: usize, inset: f32) {
        let chat = cx.update(|cx| self.workspace.read(cx).panes[&pane].chat.clone().expect("the pane is a Thread"));
        cx.update(|cx| chat.update(cx, |view, cx| view.stand_at_for_test(item, inset, cx)));
    }

    /// A drag across the words of the answer `item`, which stands in sight under the card that sticks to the top of the Thread (a press on the card is the card's own and begins no selection);
    /// the press that begins it gives its pane the keyboard. It says where the drag went, for the lines that a failure gives.
    fn select(&self, cx: &mut TestAppContext, pane: PaneId, item: usize) -> String {
        let list = self.facts(cx, pane);
        let name = format!("chat-said-{item}");
        let row = spots(cx, self.handle, &name).get(&name).copied().unwrap_or_else(|| panic!("{name} is drawn"));
        let stand = spots(cx, self.handle, "chat-sticky-ground").values().next().map_or(list.top, |ground| ground[1] + ground[3]);
        let (from, to) = (row[1].max(stand) + 2.0, (row[1] + row[3]).min(list.top + list.height) - 2.0);
        let told = format!("the drag over {name} {row:?}, from {from:.0} to {to:.0}, under a stand that ends at {stand:.0} in a list at {:.0} to {:.0}", list.top, list.top + list.height);
        assert!(row[1] >= stand && to > from + 20.0, "the answer to select is not in sight under the card that sticks: {told}");
        cx.update_window(self.handle, |_, window, cx| {
            window.drag(gpui_kit::point(gpui_kit::px(row[0] + 1.0), gpui_kit::px(from)), gpui_kit::point(gpui_kit::px(row[0] + row[2] - 2.0), gpui_kit::px(to)), cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
        self.frames(cx, 3);
        told
    }

    /// The words that the window holds selected, as the kit reads them.
    fn selected_words(&self, cx: &mut TestAppContext) -> String {
        cx.update_window(self.handle, |_, window, cx| TextSelection::selected_text(window, cx).to_string()).expect("the window is open")
    }
}

/// The move of each row that is ONE row of the list in both frames and stands at `up_to` or before: how far it went, by the points that the frame says.
fn moves(then: &ListFacts, now: &ListFacts, up_to: usize) -> Vec<(usize, f32)> {
    then.rows
        .iter()
        .filter(|(item, ..)| *item <= up_to && then.single.contains(item) && now.single.contains(item))
        .filter_map(|(item, top, _)| now.rows.iter().find(|(at, ..)| at == item).map(|(_, moved, _)| (*item, moved - top)))
        .collect()
}

fn height(facts: &ListFacts, item: usize) -> Option<f32> {
    facts.rows.iter().find(|(at, ..)| *at == item).map(|(_, top, bottom)| bottom - top)
}

/// The place of the reader and the rows round it are where they were, and the list still stands where it is and does not offer to follow its end.
fn place_held(step: &str, then: &ListFacts, now: &ListFacts, up_to: usize, found: &mut Vec<String>) {
    match (then.place, now.place) {
        (Some((item, part, offset)), Some((now_item, now_part, now_offset))) if (item, part) == (now_item, now_part) && (offset - now_offset).abs() <= SAME => {}
        (was, is) => found.push(format!("{step}: the list kept the place {was:?} (item, block, points into it) and keeps {is:?}")),
    }
    let moved: Vec<(usize, f32)> = moves(then, now, up_to).into_iter().filter(|(_, by)| by.abs() > SAME).collect();
    if !moved.is_empty() {
        found.push(format!("{step}: rows at or before the item {up_to} moved (item, points): {moved:?}"));
    }
    if !now.scrolled_up || now.follows {
        found.push(format!("{step}: the list that was read stands at its end (scrolled up {}, follows {})", now.scrolled_up, now.follows));
    }
}

/// The keyboard is in `who` and in no other pane, and the tab says so.
fn keyboard_in(scene: &Scene, cx: &mut TestAppContext, step: &str, who: PaneId, found: &mut Vec<String>) {
    let (held, tab) = scene.keyboard(cx);
    if held != [who] || tab != who {
        found.push(format!("{step}: the keyboard is in {held:?} and the tab says {tab}, where it is to be in {who} and no other pane"));
    }
}

/// The Thread that is written in has `draft` in its field, with letters being composed or none, and the Thread that is read has nothing written.
fn fields_are(scene: &Scene, cx: &mut TestAppContext, step: &str, draft: &str, composing: bool, found: &mut Vec<String>) {
    let (written, marked, read) = (scene.draft(cx, WRITE), scene.composing(cx, WRITE), scene.draft(cx, READ));
    if written != draft || marked != composing {
        found.push(format!("{step}: the field beside has {written:?} (composing {marked}) where it is to have {draft:?} (composing {composing})"));
    }
    if !read.is_empty() {
        found.push(format!("{step}: the Thread that is read was given {read:?}"));
    }
}

/// The Thread that is read still has in its own field the words that were written in it.
fn words_in_the_field(scene: &Scene, cx: &mut TestAppContext, step: &str, words: &str, found: &mut Vec<String>) {
    let held = scene.draft(cx, READ);
    if held != words {
        found.push(format!("{step}: the field of the Thread that is read has {held:?} where it is to have {words:?}"));
    }
}

/// The words that the reader selected are still selected, and the Thread that is read still holds its list for them. It says so once, at the first step where they are not.
fn words_kept(scene: &Scene, cx: &mut TestAppContext, step: &str, held: bool, found: &mut Vec<String>) {
    if found.iter().any(|said| said.contains("the words are not selected")) {
        return;
    }
    let selected = scene.selected(cx);
    if !selected || !held {
        found.push(format!("{step}: the words are not selected and held (selected {selected}, held {held})"));
    }
}

/// One line of what both panes are like, for the message that a failure gives.
fn line(scene: &Scene, cx: &mut TestAppContext, step: &str) -> String {
    let read = scene.facts(cx, READ);
    let (held, tab) = scene.keyboard(cx);
    format!(
        "{step}: read place {:?} up {} follows {} below {:.0} held {} selected {} bar {}; beside {:?} composing {}; keyboard {held:?} (tab {tab})",
        read.place,
        read.scrolled_up,
        read.follows,
        read.below,
        read.held_for_words,
        scene.selected(cx),
        !spots(cx, scene.handle, "chat-selection-menu").is_empty(),
        scene.draft(cx, WRITE),
        scene.composing(cx, WRITE),
    )
}

/// The whole story, a step after another, with every way that it goes wrong said in a line so that one run tells which steps fail and how: what was found, and the lines of the steps.
fn the_story(cx: &mut TestAppContext, stand: Stand) -> (Vec<String>, Vec<String>) {
    let (mut found, mut trace): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    chords::as_the_system(|| {
        let scene = Scene::open(cx);
        let answers = scene.answers(cx, READ);
        let picture = answers.iter().find(|(_, drawn)| *drawn).map(|(item, _)| *item).expect("the answer with the picture is in the conversation");
        // The item at the top of the list where the reader stands (and how far into it), and the answer under it whose words he selects, in sight under the card that sticks where there is one.
        let (top, inset, pick, up_to) = match stand {
            Stand::Above => (answers[PICTURE_TURN + 5].0, 6.0, answers[PICTURE_TURN + 6].0, usize::MAX),
            Stand::InView => (answers[PICTURE_TURN - 1].0 - 1, 0.0, answers[PICTURE_TURN - 1].0, picture),
        };

        // The reader stands far back in the older conversation and selects some words that are in sight.
        scene.stand(cx, READ, top, inset);
        scene.rest(cx, 600);
        trace.push(scene.select(cx, READ, pick));
        scene.rest(cx, 600);
        let start = scene.facts(cx, READ);
        trace.push(line(&scene, cx, "the reader has selected words"));
        trace.push(format!("the words that are selected: {:?}", scene.selected_words(cx).chars().take(60).collect::<String>()));
        if start.place.map(|place| place.0) != Some(top) || !start.scrolled_up || start.follows {
            found.push(format!("the reader is not where the story needs him: place {:?}, scrolled up {}, follows {}", start.place, start.scrolled_up, start.follows));
        }
        if matches!(stand, Stand::InView) && height(&start, picture).is_none() {
            found.push("the answer with the picture is not in the rows that the list has laid out at the start, where the story needs it".to_string());
        }
        words_kept(&scene, cx, "the drag", start.held_for_words, &mut found);
        // The drag puts the keyboard on the words of the answer (a stop that takes no letters), which is in no field: the Thread is the pane in front, and no other pane has the keyboard.
        let (on_the_words, tab) = scene.keyboard(cx);
        if tab != READ || on_the_words.iter().any(|pane| *pane != READ) {
            found.push(format!("the drag in the Thread that is read: the keyboard is in {on_the_words:?} and the tab says {tab}, where the Thread that is read is in front and no other pane has it"));
        }

        // The keyboard goes on to the Thread beside by its key, and something is typed there, and then an input method makes up a Russian word.
        steps::press_keys(cx, scene.handle, pane_right());
        keyboard_in(&scene, cx, "the key for the pane beside", WRITE, &mut found);
        let by_key = scene.facts(cx, READ);
        words_kept(&scene, cx, "the key for the pane beside", by_key.held_for_words, &mut found);
        for letter in FIX {
            scene.key(cx, letter);
        }
        fields_are(&scene, cx, "letters typed beside", "fix ", false, &mut found);
        let typed_beside = scene.facts(cx, READ);
        words_kept(&scene, cx, "letters typed beside", typed_beside.held_for_words, &mut found);
        scene.compose(cx, WRITE, "приве");
        fields_are(&scene, cx, "a word is being made up beside", "fix приве", true, &mut found);
        scene.rest(cx, 600);
        let composing = scene.facts(cx, READ);
        trace.push(line(&scene, cx, "a word is being made up beside"));
        place_held(&format!("{stand:?}, a word is being made up beside"), &start, &composing, up_to, &mut found);
        words_kept(&scene, cx, "a word is being made up beside", composing.held_for_words, &mut found);

        // The picture comes late: it is on its disk now, and nobody tells the list.
        the_picture_lands();
        scene.rest(cx, 1500);
        let late = scene.facts(cx, READ);
        trace.push(line(&scene, cx, "the picture came"));
        place_held(&format!("{stand:?}, the picture came"), &composing, &late, up_to, &mut found);
        if matches!(stand, Stand::InView) && height(&late, picture).zip(height(&composing, picture)).is_none_or(|(now, was)| now < was + 100.0) {
            found.push(format!("the picture came and the row of its answer did not grow: {:?} before, {:?} after", height(&composing, picture), height(&late, picture)));
        }
        keyboard_in(&scene, cx, "the picture came", WRITE, &mut found);
        fields_are(&scene, cx, "the picture came", "fix приве", true, &mut found);
        words_kept(&scene, cx, "the picture came", late.held_for_words, &mut found);

        // The agent asks a question in the Thread that is read.
        scene.hear(cx, READ, vec![a_question()]);
        scene.rest(cx, 1500);
        let asked = scene.facts(cx, READ);
        trace.push(line(&scene, cx, "the question was asked"));
        if spots(cx, scene.handle, "chat-ask-7").is_empty() {
            found.push("the question was told and its card is not drawn in the Thread that is read".to_string());
        }
        place_held(&format!("{stand:?}, the question was asked"), &late, &asked, up_to, &mut found);
        keyboard_in(&scene, cx, "the question was asked", WRITE, &mut found);
        fields_are(&scene, cx, "the question was asked", "fix приве", true, &mut found);
        words_kept(&scene, cx, "the question was asked", asked.held_for_words, &mut found);

        // The input method cancels what it was making up: the field beside is as it was before the word, and still has the keyboard.
        scene.compose(cx, WRITE, "");
        fields_are(&scene, cx, "the method cancelled the word", "fix ", false, &mut found);
        keyboard_in(&scene, cx, "the method cancelled the word", WRITE, &mut found);
        scene.rest(cx, 600);
        let cancelled = scene.facts(cx, READ);
        trace.push(line(&scene, cx, "the word was cancelled"));
        place_held(&format!("{stand:?}, the word was cancelled"), &asked, &cancelled, up_to, &mut found);
        words_kept(&scene, cx, "the method cancelled the word", cancelled.held_for_words, &mut found);

        // A Russian word by the keys goes to the Thread beside alone.
        for letter in PRIVET {
            scene.key(cx, letter);
        }
        fields_are(&scene, cx, "a Russian word by the keys", "fix привет", false, &mut found);
        keyboard_in(&scene, cx, "a Russian word by the keys", WRITE, &mut found);
        scene.rest(cx, 600);
        let typed = scene.facts(cx, READ);
        place_held(&format!("{stand:?}, a Russian word by the keys"), &cancelled, &typed, up_to, &mut found);
        words_kept(&scene, cx, "a Russian word by the keys", typed.held_for_words, &mut found);

        // The reader reads on with his hand, back through the row whose picture came late: every row goes by what the hand gave and no more, in every frame.
        if matches!(stand, Stand::Above) {
            let (mut before, mut grown) = (scene.facts(cx, READ), 0.0f32);
            for step in 0..60 {
                scene.wheel(cx, READ, 20.0);
                scene.tick(cx, FRAME);
                let now = scene.facts(cx, READ);
                let by: Vec<f32> = moves(&before, &now, usize::MAX).into_iter().map(|(_, by)| by).collect();
                let (least, most) = (by.iter().copied().fold(f32::MAX, f32::min), by.iter().copied().fold(f32::MIN, f32::max));
                if !by.is_empty() && (most - least > 1.0 || most > 41.0) {
                    found.push(format!("the hand climbed (step {step}, 20 points) and the rows went by between {least:.1} and {most:.1} points in one frame"));
                    break;
                }
                grown = grown.max(height(&now, picture).unwrap_or(0.0));
                before = now;
            }
            scene.rest(cx, 600);
            trace.push(line(&scene, cx, "the hand climbed through the row of the picture"));
            if grown < 200.0 {
                found.push(format!("the hand climbed past the answer with the picture and the row was never tall (most {grown:.0} points): the picture did not come"));
            }
            keyboard_in(&scene, cx, "the hand climbed", WRITE, &mut found);
        }

        // The way back to the latest, pressed with the mouse in the Thread that is read: the Thread beside keeps the keyboard and its letters.
        let reader = scene.facts(cx, READ);
        let pill = spots(cx, scene.handle, "chat-latest").get("chat-latest").copied();
        match pill {
            None => found.push(format!("the way back to the latest is not offered to the reader (scrolled up {}, below {:.0})", reader.scrolled_up, reader.below)),
            Some(pill) => {
                click_at(cx, scene.handle, pill[0] + pill[2] / 2.0, pill[1] + pill[3] / 2.0);
                keyboard_in(&scene, cx, "the way back to the latest was pressed", WRITE, &mut found);
                fields_are(&scene, cx, "the way back to the latest was pressed", "fix привет", false, &mut found);
                scene.rest(cx, 1500);
                let end = scene.facts(cx, READ);
                trace.push(line(&scene, cx, "the way back to the latest"));
                if end.scrolled_up || !end.follows || end.held_for_words || !spots(cx, scene.handle, "chat-latest").is_empty() {
                    found.push(format!(
                        "the way back to the latest did not bring the list to its end: scrolled up {}, follows {}, held for words {}, below {:.0}, the way back still offered {}",
                        end.scrolled_up,
                        end.follows,
                        end.held_for_words,
                        end.below,
                        !spots(cx, scene.handle, "chat-latest").is_empty()
                    ));
                }
                keyboard_in(&scene, cx, "after the way back to the latest", WRITE, &mut found);
                fields_are(&scene, cx, "after the way back to the latest", "fix привет", false, &mut found);
                // What is typed next is still the Thread beside's.
                scene.key(cx, AFTER);
                fields_are(&scene, cx, "a letter after the way back to the latest", "fix привето", false, &mut found);
                keyboard_in(&scene, cx, "a letter after the way back to the latest", WRITE, &mut found);
                trace.push(line(&scene, cx, "a letter after the way back"));
            }
        }
    });
    (found, trace)
}

#[gpui_kit::test]
fn a_thread_read_far_back_keeps_its_place_and_words_through_a_late_picture_and_a_question_while_the_thread_beside_composes_in_russian_and_cancels(cx: &mut TestAppContext) {
    let (found, trace) = the_story(cx, Stand::Above);
    assert!(found.is_empty(), "{found:#?}\n{trace:#?}");
}

#[gpui_kit::test]
fn a_thread_read_with_the_picture_in_sight_keeps_its_place_and_words_through_it_and_a_question_while_the_thread_beside_composes_in_russian_and_cancels(cx: &mut TestAppContext) {
    let (found, trace) = the_story(cx, Stand::InView);
    assert!(found.is_empty(), "{found:#?}\n{trace:#?}");
}

#[gpui_kit::test]
fn a_thread_read_far_back_keeps_its_place_and_the_words_written_in_its_own_field_through_a_late_picture_and_a_question_that_nobody_asked(cx: &mut TestAppContext) {
    let mut found: Vec<String> = Vec::new();
    chords::as_the_system(|| {
        let scene = Scene::open(cx);
        let answers = scene.answers(cx, READ);
        let top = answers[PICTURE_TURN + 5].0;
        // The reader stands far back in the older conversation with words begun in the field of that Thread, and the keyboard goes on to the Thread beside.
        scene.stand(cx, READ, top, 6.0);
        scene.rest(cx, 600);
        scene.write(cx, READ, "keep the old schema");
        steps::press_keys(cx, scene.handle, pane_right());
        keyboard_in(&scene, cx, "the key for the pane beside", WRITE, &mut found);
        scene.rest(cx, 600);
        let start = scene.facts(cx, READ);
        if start.place.map(|place| place.0) != Some(top) || !start.scrolled_up || start.follows {
            found.push(format!("the reader is not where the test needs him: place {:?}, scrolled up {}, follows {}", start.place, start.scrolled_up, start.follows));
        }
        words_in_the_field(&scene, cx, "the words were written", "keep the old schema", &mut found);

        // The picture comes late: it is on its disk now, and nobody tells the list.
        the_picture_lands();
        scene.rest(cx, 1500);
        let late = scene.facts(cx, READ);
        place_held("the picture came", &start, &late, usize::MAX, &mut found);
        words_in_the_field(&scene, cx, "the picture came", "keep the old schema", &mut found);

        // The agent asks a question in the Thread that is read, and it is answered where it was asked.
        scene.hear(cx, READ, vec![a_question()]);
        scene.rest(cx, 1500);
        let asked = scene.facts(cx, READ);
        if spots(cx, scene.handle, "chat-ask-7").is_empty() {
            found.push("the question was told and its card is not drawn in the Thread that is read".to_string());
        }
        place_held("the question was asked", &late, &asked, usize::MAX, &mut found);
        words_in_the_field(&scene, cx, "the question was asked", "keep the old schema", &mut found);
        scene.hear(cx, READ, vec![Event::Answered { id: 7, label: Some("nom".into()), ok: true }]);
        scene.rest(cx, 1500);
        let answered = scene.facts(cx, READ);
        place_held("the question was answered", &asked, &answered, usize::MAX, &mut found);
        words_in_the_field(&scene, cx, "the question was answered", "keep the old schema", &mut found);
    });
    assert!(found.is_empty(), "{found:#?}");
}

#[gpui_kit::test]
fn a_thread_read_far_back_keeps_its_place_and_words_when_a_helper_it_started_asks_and_the_press_on_the_helpers_row_goes_to_the_helpers_own_question(cx: &mut TestAppContext) {
    let mut found: Vec<String> = Vec::new();
    chords::as_the_system(|| {
        let scene = Scene::open(cx);
        // The Thread beside was started by the one that is read and has a tab of its own, as a helper has: the one that is read stands alone in the tab in front.
        cx.update(|cx| scene.workspace.update(cx, |workspace, _| workspace.began_by_for_test(WRITE, READ)));
        run(cx, scene.handle, &scene.workspace, |ws, window, cx| {
            ws.break_pane_out(WRITE, window, cx);
            ws.active = 0;
            ws.focus_current(window, cx);
        });
        scene.give(cx, READ);
        let answers = scene.answers(cx, READ);
        let top = answers[PICTURE_TURN + 5].0;
        // The reader stands far back with words begun in his field, and the keyboard is in that field.
        scene.stand(cx, READ, top, 6.0);
        scene.rest(cx, 600);
        scene.write(cx, READ, "keep the old schema");
        scene.rest(cx, 600);
        let start = scene.facts(cx, READ);
        if start.place.map(|place| place.0) != Some(top) || !start.scrolled_up || start.follows {
            found.push(format!("the reader is not where the test needs him: place {:?}, scrolled up {}, follows {}", start.place, start.scrolled_up, start.follows));
        }
        if !spots(cx, scene.handle, "chat-family-card").is_empty() {
            found.push("the tray of the agents is open before the helper asks, where the test needs it shut".to_string());
        }
        words_in_the_field(&scene, cx, "the words were written", "keep the old schema", &mut found);
        keyboard_in(&scene, cx, "the words were written", READ, &mut found);

        // The helper asks, in a tab that is not in front. Nobody pressed anything in the Thread that is read: what needs the person is not left behind a chip, so the tray opens
        // in the frame of the question, and the Thread that is read goes on as it was.
        scene.hear(cx, WRITE, vec![a_question()]);
        scene.rest(cx, 1500);
        if spots(cx, scene.handle, "chat-family-card").is_empty() {
            found.push("the helper asked and the tray of the agents did not open over the field of the Thread that is read".to_string());
        }
        if !spots(cx, scene.handle, "chat-ask-7").is_empty() {
            found.push("the question of the helper is drawn before anybody went to its tab".to_string());
        }
        let asked = scene.facts(cx, READ);
        place_held("the helper asked", &start, &asked, usize::MAX, &mut found);
        words_in_the_field(&scene, cx, "the helper asked", "keep the old schema", &mut found);
        keyboard_in(&scene, cx, "the helper asked", READ, &mut found);

        // The person presses Open on the row of the helper: its tab comes in front with the question that it asks, and the keyboard goes there.
        match spots(cx, scene.handle, "chat-family-open-32").get("chat-family-open-32").copied() {
            None => found.push("the row of the helper in the tray has no Open".to_string()),
            Some(open) => {
                click_at(cx, scene.handle, open[0] + open[2] / 2.0, open[1] + open[3] / 2.0);
                scene.rest(cx, 1500);
                let (_, tab) = scene.keyboard(cx);
                if tab != WRITE {
                    found.push(format!("Open on the row of the helper did not bring its tab in front: the tab in front says {tab}"));
                }
                if spots(cx, scene.handle, "chat-ask-7").is_empty() {
                    found.push("Open on the row of the helper did not show the question that it asks".to_string());
                }
                // The person goes back to the Thread that he was reading: the place, the words and the keyboard are where he left them.
                run(cx, scene.handle, &scene.workspace, |ws, window, cx| {
                    ws.reveal(READ, window, cx);
                });
                scene.rest(cx, 1500);
                let back = scene.facts(cx, READ);
                place_held("back in the Thread that was read", &start, &back, usize::MAX, &mut found);
                words_in_the_field(&scene, cx, "back in the Thread that was read", "keep the old schema", &mut found);
                keyboard_in(&scene, cx, "back in the Thread that was read", READ, &mut found);
            }
        }
    });
    assert!(found.is_empty(), "{found:#?}");
}
